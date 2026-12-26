//! FFT and inverse FFT of real and complex signals (T765) against mpmath (tools/fft-ref.py), and the properties that
//! need no reference: the inverse gives the signal back, Parseval's theorem, phases of rounding noise.

use argos_calc::fft::*;

#[path = "../fixtures/fft_reference.rs"]
mod fx;

const WINDOWS: [FftWindow; 7] = [
    FftWindow::Rectangle,
    FftWindow::Welch,
    FftWindow::Triangular,
    FftWindow::Bartlett,
    FftWindow::Hanning,
    FftWindow::Hamming,
    FftWindow::Blackman,
];

fn window(name: &str) -> FftWindow {
    WINDOWS.into_iter().find(|w| format!("{w:?}") == name).unwrap()
}

fn correction(name: &str) -> WindowCorrection {
    use WindowCorrection::*;
    [None, Amplitude, Power].into_iter().find(|c| format!("{c:?}") == name).unwrap()
}

/// Every value within `tol` of the largest in `want` (both parts together).
fn close(got: (&[f64], &[f64]), want: (&[f64], &[f64]), tol: f64) {
    let scale = want.0.iter().chain(want.1).fold(0.0_f64, |a, v| a.max(v.abs()));
    assert_eq!((got.0.len(), got.1.len()), (want.0.len(), want.1.len()));
    for (g, w) in got.0.iter().chain(got.1).zip(want.0.iter().chain(want.1)) {
        assert!((g - w).abs() <= tol * scale, "{got:?}\nvs {want:?}");
    }
}

#[test]
fn complex_signals_match_mpmath() {
    for &(re, im, w, c, science, want_re, want_im) in fx::FFT {
        let o =
            FftOptions { window: window(w), correction: correction(c), science, shift: false, ..Default::default() };
        let r = fft_spectrum_complex(re, Some(im), &o);
        close((&r.real, &r.imaginary), (want_re, want_im), 1e-14);
        let n = re.len() as f64;
        for (k, (a, b)) in want_re.iter().zip(want_im).enumerate() {
            let mag = a.hypot(*b);
            assert!((r.frequency[k] - k as f64 / n).abs() < 1e-15);
            assert!((r.amplitude[k] - mag / n).abs() <= 1e-14 * r.amplitude[0].max(mag));
        }
    }
    for &(re, im, w, c, want_re, want_im) in fx::IFFT {
        let o = IfftOptions { window: window(w), correction: correction(c), shift: false, ..Default::default() };
        let r = ifft_spectrum(re, Some(im), &o);
        close((&r.real, &r.imaginary), (want_re, want_im), 1e-14);
    }
}

#[test]
fn the_inverse_gives_the_signal_back() {
    let mut u = 0.37_f64;
    let mut next = || {
        u = (u * 997.0 + 0.123).fract();
        u - 0.5
    };
    for n in [1usize, 2, 3, 5, 8, 17, 64, 101] {
        for (unit, level) in [(1.0, 0.0), (1e-12, 0.0), (1e12, 0.0), (1.0, 1e6)] {
            let re: Vec<f64> = (0..n).map(|_| level + next() * unit).collect();
            // The second half padded with zeros.
            let im: Vec<f64> = (0..n).map(|i| if i > n / 2 { 0.0 } else { next() * unit }).collect();
            let largest = re.iter().zip(&im).fold(0.0_f64, |a, (x, y)| a.max(x.hypot(*y)));
            for (k, window) in WINDOWS.into_iter().enumerate() {
                for im in [None, Some(im.as_slice())] {
                    let correction =
                        [WindowCorrection::None, WindowCorrection::Amplitude, WindowCorrection::Power][k % 3];
                    let (shift, science) = (n % 3 == 0, k % 2 == 0);
                    let o = FftOptions {
                        window,
                        correction,
                        shift,
                        science,
                        two_sided: true,
                        interval: 0.1,
                        ..Default::default()
                    };
                    let s = fft_spectrum_complex(&re, im, &o);
                    let back = IfftOptions {
                        window,
                        correction,
                        shift,
                        science,
                        undo_window: true,
                        interval: 1.0 / (n as f64 * 0.1),
                        ..Default::default()
                    };
                    let r = ifft_spectrum(&s.real, Some(&s.imaginary), &back);
                    let w = fft_window(window, n);
                    if w.iter().all(|v| *v == 0.0) {
                        assert_eq!(n, 2, "only two points at the ends of the window");
                        continue;
                    }
                    for i in 0..n {
                        assert!((r.time[i] - i as f64 * 0.1).abs() < 1e-12 * n as f64);
                        let ends = matches!(window, FftWindow::Bartlett | FftWindow::Hanning | FftWindow::Blackman);
                        if ends && n > 1 && (i == 0 || i == n - 1) {
                            assert!(r.real[i].is_nan() && r.imaginary[i].is_nan() && r.phase[i].is_nan());
                            continue;
                        }
                        let e = (r.real[i] - re[i]).hypot(r.imaginary[i] - im.map_or(0.0, |v| v[i]));
                        assert!(e <= 1e-15 * 10.0 / w[i].min(1.0) * largest, "{window:?} {n} row {i}: {e}");
                    }
                }
            }
        }
    }
}

#[test]
fn parsevals_theorem_holds_for_complex_signals_in_any_unit() {
    for unit in [1e-12, 1.0, 1e12] {
        for n in [6usize, 7] {
            let re: Vec<f64> = (0..n).map(|i| (i as f64 * 1.7).sin() * unit).collect();
            let im: Vec<f64> = (0..n).map(|i| (i as f64 * 0.9).cos() * unit).collect();
            let r = fft_spectrum_complex(&re, Some(&im), &FftOptions::default());
            assert_eq!(r.power.len(), n, "a complex signal has a two-sided spectrum");
            let mean = re.iter().zip(&im).map(|(a, b)| a * a + b * b).sum::<f64>() / n as f64;
            assert!((r.power.iter().sum::<f64>() - mean).abs() < 1e-14 * mean);
        }
    }
}

#[test]
fn the_phase_of_rounding_noise_is_zero() {
    // A pure cosine: every row but its own is noise, which used to unwrap to hundreds of degrees.
    let n = 40;
    let y: Vec<f64> = (0..n).map(|i| -1e3 * (std::f64::consts::TAU * 3.0 * i as f64 / n as f64).cos()).collect();
    for unwrap in [false, true] {
        let r = fft_spectrum(&y, &FftOptions { unwrap, ..Default::default() });
        for (k, p) in r.phase.iter().enumerate() {
            let want = if k == 3 { 180.0 } else { 0.0 };
            assert!((p.rem_euclid(360.0) - want).abs() < 1e-9 && (0.0..=360.0).contains(p), "row {k}: {p}");
        }
    }
    // A negative real value has the phase 180, whatever the sign of the noise in its imaginary part.
    let r = fft_spectrum(&[-1.0, -2.0, -4.0], &FftOptions { science: true, unwrap: false, ..Default::default() });
    assert_eq!(r.phase[0], 180.0);
}

#[test]
fn an_imaginary_part_of_zeros_is_a_real_signal() {
    let y = [1.0, 3.0, -2.0, 4.0, 0.0, 5.0, 2.0];
    let o = FftOptions::default();
    assert_eq!(fft_spectrum_complex(&y, Some(&[0.0; 7]), &o), fft_spectrum(&y, &o));
}

#[test]
fn unwrapping_adds_whole_turns_only() {
    // The phases -26.57, 0, 26.57 of a level: adding up the steps left 3.6e-15 at the level itself.
    let o = FftOptions { two_sided: true, ..Default::default() };
    let r = fft_spectrum(&[1.0, 3.0, -1.0, 2.0], &o);
    assert_eq!((r.frequency[1], r.phase[1]), (0.0, 0.0));
}

/// The documented triangular window is `1 - |i - c| / ((N + 1) / 2)` for an odd N (scipy's triang).
#[test]
fn windows_at_the_ends() {
    for (got, thirds) in fft_window(FftWindow::Triangular, 5).iter().zip([1.0, 2.0, 3.0, 2.0, 1.0]) {
        assert!((got - thirds / 3.0).abs() < 1e-15);
    }
    for w in WINDOWS {
        assert_eq!(fft_window(w, 1), [1.0]);
        assert!(fft_window(w, 9).iter().all(|v| (0.0..=1.0).contains(v)), "{w:?}");
    }
}

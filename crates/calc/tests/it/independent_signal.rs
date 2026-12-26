//! Independent check of the signal and data tools (T748). References are numpy 2 / scipy 1.18 computations from
//! the definitions in docs/spec (analysis-tools.md 1, 2, 3, 11.6, 12 to 14, 19.6, 20; matrices.md 7e), or hand
//! calculations. Nothing here comes from Origin. Synthetic data only.

#[path = "../fixtures/independent_signal.rs"]
mod fx;

use argos_calc::fft::FftWindow;
use argos_calc::manip::{LinePoint, subtract_line_through};
use argos_calc::risetime::{RiseOptions, rise_time};
use argos_calc::*;

/// Equal within `tol`, a missing value only where one is expected.
#[track_caller]
fn close(what: &str, got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len(), "{what}: length, got {got:?}");
    for (i, (&g, &w)) in got.iter().zip(want).enumerate() {
        assert!(if w.is_nan() { g.is_nan() } else { (g - w).abs() <= tol }, "{what}[{i}]: {g} vs {w}");
    }
}

/// scipy.signal.csd / welch with `detrend=False`; offset 1e6, unequal lengths, odd FFT length; 1e-9 absolute.
#[test]
fn coherence_matches_scipy_welch() {
    let run = |x: &[f64], win_len, overlap, fft_len, window, interval| {
        coherence(x, fx::COH_Y, &CoherenceOptions { fft_len, win_len, overlap, window, interval }).unwrap()
    };
    for (name, r, f, c) in [
        ("hann", run(fx::COH_X, 20, 7, 31, CoherenceWindow::Hanning, 2.0), fx::COH_F_HANN, fx::COH_HANN),
        (
            "kaiser",
            run(fx::COH_X, 17, 16, 32, CoherenceWindow::Kaiser { beta: 6.5 }, 0.25),
            fx::COH_F_KAISER,
            fx::COH_KAISER,
        ),
        (
            "gauss",
            run(fx::COH_X, 24, 0, 24, CoherenceWindow::Gaussian { alpha: 2.5 }, 1.0),
            fx::COH_F_GAUSS,
            fx::COH_GAUSS,
        ),
        ("blackman", run(fx::COH_X, 21, 10, 21, CoherenceWindow::Blackman, 1.0), fx::COH_F_BLACK, fx::COH_BLACK),
    ] {
        close(name, &r.frequency, f, 1e-12);
        close(name, &r.coherence, c, 1e-9);
    }
    let mut x = fx::COH_X.to_vec();
    x[17] = f64::NAN;
    close("missing", &run(&x, 20, 7, 31, CoherenceWindow::Hanning, 2.0).coherence, fx::COH_MISS, 1e-9);
}

/// numpy rfft of windowed segments (scipy windows), one-sided with the Nyquist bin of an even length single; 1e-12.
#[test]
fn stft_matches_numpy() {
    let run = |window, window_len, overlap, fft_len, output| {
        let r = stft(fx::STFT_Y, &StftOptions { interval: 1.0, window, window_len, fft_len, overlap, output }).unwrap();
        r.spectra.concat()
    };
    close("odd", &run(FftWindow::Hamming, 11, 4, 15, StftOutput::Amplitude), fx::STFT_ODD, 1e-12);
    close("even", &run(FftWindow::Bartlett, 12, 11, 16, StftOutput::Amplitude), fx::STFT_EVEN, 1e-12);
    close("db", &run(FftWindow::Hanning, 9, 0, 9, StftOutput::Db), fx::STFT_DB, 1e-9);
}

/// numpy fft quotient, zero padded to 2N - 1 (linear) or N (circular), a signal that is no exact convolution; 1e-9.
#[test]
fn deconvolution_matches_numpy() {
    let run = |norm, circ| deconvolve(fx::DEC_S, fx::DEC_H, norm, circ).unwrap();
    close("linear", &run(false, false), fx::DEC_LIN, 1e-9);
    close("normalized", &run(true, false), fx::DEC_LIN_N, 1e-9);
    close("circular", &run(false, true), fx::DEC_CIRC, 1e-9);
}

/// numpy fft2 / ifft2 of a 3 x 5 complex matrix; 1e-12.
#[test]
fn fft2_matches_numpy() {
    let (re, im) = argos_calc::fft2::fft2(fx::F2_RE, fx::F2_IM, 3, 5, false);
    close("re", &re, fx::F2_FR, 1e-12);
    close("im", &im, fx::F2_FI, 1e-12);
    let (re, im) = argos_calc::fft2::fft2(fx::F2_RE, fx::F2_IM, 3, 5, true);
    close("ire", &re, fx::F2_IR, 1e-12);
    close("iim", &im, fx::F2_II, 1e-12);
}

/// Extremes by the rule of 13.2, scipy CubicSpline(bc_type="natural") with its end pieces continued; 1e-8.
#[test]
fn envelope_matches_scipy_natural_spline() {
    let both = |x, y, npts| envelope(x, y, &EnvelopeOptions { kind: EnvelopeType::Both, npts }).unwrap();
    let e = both(fx::ENV_X, fx::ENV_Y, 1.0);
    close("upper 1", &e.upper.unwrap(), fx::ENV_U1, 1e-8);
    close("lower 1", &e.lower.unwrap(), fx::ENV_L1, 1e-8);
    let e = both(fx::ENV_X, fx::ENV_Y, 3.0);
    close("upper 3", &e.upper.unwrap(), fx::ENV_U3, 1e-8);
    close("lower 3", &e.lower.unwrap(), fx::ENV_L3, 1e-8);
    let e = envelope(fx::ENVU_X, fx::ENVU_Y, &EnvelopeOptions { kind: EnvelopeType::Upper, npts: 2.0 }).unwrap();
    close("unsorted", &e.upper.unwrap(), fx::ENVU_U, 1e-8);
}

/// Hand calculation: uneven X, plateaus 2 and 12, levels 3 and 11 at x = 2.25 and 6; also falling on 1e6.
#[test]
fn rise_time_by_hand() {
    let x = [0.0, 1.0, 1.5, 3.0, 4.0, 7.0, 8.0, 10.0];
    let y = [2.0, 2.0, 2.0, 4.0, 9.0, 12.0, 12.0, 12.0];
    let r = rise_time(&x, &y, (0, 7), &RiseOptions::default()).unwrap();
    close("rise", &[r.x_low, r.x_high, r.time], &[2.25, 6.0, 3.75], 1e-12);
    let down: Vec<f64> = y.iter().map(|v| 1e6 - v).collect();
    let f = rise_time(&x, &down, (0, 7), &RiseOptions::default()).unwrap();
    assert!(!f.rising);
    close("fall", &[f.time], &[3.75], 1e-9);
}

/// Hand calculation of analysis-tools.md 14: a point on the level, a missing value inside a crossing, ties.
#[test]
fn level_crossings_by_hand() {
    let x = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let y = [-2.0, 2.0, 0.0, -3.0, f64::NAN, 5.0, 1.0, -1.0];
    let y: Vec<f64> = y.iter().map(|v| v - 7.5).collect();
    let got = level_crossings(&x, &y, -7.5, CrossingIndex::Nearest, 1);
    close("x", &got.iter().map(|c| c.x).collect::<Vec<_>>(), &[0.5, 2.0, 3.75, 6.5], 1e-12);
    assert_eq!(got.iter().map(|c| c.direction).collect::<Vec<_>>(), [1, -1, 1, -1]);
    assert_eq!(got.iter().map(|c| c.row).collect::<Vec<_>>(), [1, 3, 5, 7]);
    assert_eq!(level_crossings(&x, &y, -7.5, CrossingIndex::Nearest, 3).len(), 0);
    assert_eq!(level_crossings(&x, &y, -7.5, CrossingIndex::Nearest, 2).len(), 4);
}

/// numpy from the definition of 13.4: the triangle filters (starting and end rules) and plain picking; 1e-10.
#[test]
fn decimation_matches_the_definition() {
    let run =
        |factor, filter, order| decimate(fx::DEC_X, fx::DEC_Y, &DecimateOptions { factor, filter, order }).unwrap().1;
    close("none 7", &run(7, DecimateFilter::None, 30), fx::DECI_NONE, 0.0);
    close("ave 2", &run(2, DecimateFilter::MovingAverage, 30), fx::DECI_AVE2, 1e-10);
    close("ave 7", &run(7, DecimateFilter::MovingAverage, 30), fx::DECI_AVE7, 1e-10);
    close("fir 9", &run(4, DecimateFilter::Fir, 9), fx::DECI_FIR9, 1e-10);
    close("fir 60", &run(3, DecimateFilter::Fir, 60), fx::DECI_FIR60, 1e-10);
}

/// The percentile rule of 3 and 12.3 written out in numpy: even windows, missing values, every edge; exact.
#[test]
fn median_and_percentile_filters_match_the_definition() {
    for (edge, b, want4, want7) in [
        (MedianEdge::Shrink, Boundary::None, fx::MED_NONE_4, fx::MED_NONE_7),
        (MedianEdge::Repeat, Boundary::Repeat, fx::MED_REPEAT_4, fx::MED_REPEAT_7),
        (MedianEdge::Reflect, Boundary::Reflect, fx::MED_REFLECT_4, fx::MED_REFLECT_7),
    ] {
        for (npts, want) in [(4, want4), (7, want7)] {
            close(&format!("median {edge:?} {npts}"), &median_filter(fx::MED_Y, npts, edge).unwrap(), want, 0.0);
            let o = SmoothOptions { method: SmoothMethod::Percentile { percent: 50.0 }, npts, boundary: b };
            close(&format!("percentile 50 {b:?} {npts}"), &smooth(fx::MED_Y, &o), want, 0.0);
        }
    }
    for (percent, want) in [(0.0, fx::PCT_0), (10.0, fx::PCT_10), (75.0, fx::PCT_75), (100.0, fx::PCT_100)] {
        let o = SmoothOptions { method: SmoothMethod::Percentile { percent }, npts: 6, boundary: Boundary::None };
        close(&format!("percentile {percent}"), &smooth(fx::MED_Y, &o), want, 0.0);
    }
}

/// scipy.sparse solution (with iterative refinement) of the Eilers system with the weights of 11.6; 1e-7.
#[test]
fn als_baseline_matches_scipy_sparse() {
    let run = |y: &[f64], asymmetric, threshold, smoothing, iterations| {
        als_baseline(y, &AlsOptions { asymmetric, threshold, smoothing, iterations })
    };
    close("default", &als_baseline(fx::ALS_Y, &AlsOptions::default()), fx::ALS_DEFAULT, 1e-7);
    close("smoothing 5", &run(fx::ALS_Y, 0.001, 0.05, 5.0, 10), fx::ALS_A, 1e-7);
    close("rough", &run(fx::ALS_Y, 0.05, 0.0, 2.0, 4), fx::ALS_B, 1e-7);
    let neg: Vec<f64> = fx::ALS_Y.iter().map(|v| -v).collect();
    close("negative peaks", &run(&neg, 0.99, 0.2, 3.0, 6), fx::ALS_NEG, 1e-7);
    let off: Vec<f64> = fx::ALS_Y.iter().map(|v| v + 1e6).collect();
    let z: Vec<f64> = run(&off, 0.001, 0.05, 5.0, 10).iter().map(|v| v - 1e6).collect();
    close("offset 1e6", &z, fx::ALS_OFF, 1e-4);
}

/// Hand calculation: unsorted X, offset 1e6; the line runs through (1, 3) and (7, 5.5) read off the curve.
#[test]
fn subtract_line_by_hand() {
    let x = [4.0, 0.0, 10.0, 2.0];
    let y = [1e6 + 8.0, 1e6 + 1.0, 1e6 + 3.0, 1e6 + 5.0];
    let p = |x| LinePoint { x, y: None };
    let got = subtract_line_through(&x, &y, p(1.0), p(7.0)).unwrap();
    let want: Vec<f64> = x.iter().zip([8.0, 1.0, 3.0, 5.0]).map(|(x, y)| y - (3.0 + 2.5 / 6.0 * (x - 1.0))).collect();
    close("line", &got, &want, 1e-9);
}

/// Hand calculation of 12.2: unsorted X in intervals (an empty one, a point at X End), uneven X regridded.
#[test]
fn reduce_to_evenly_spaced_x_by_hand() {
    let x = [3.0, -1.0, 0.0, 2.0, 5.0, 4.0, -0.5];
    let y = [1.0, -2.0, 4.0, 8.0, 100.0, 3.0, 7.0];
    let run = |group, method| {
        let o = ReduceOptions { group, method, range: None, tolerance_pct: 5.0 };
        reduce_evenly(&x, &y, &o).unwrap()
    };
    let (rx, ry) = run(ReduceGroup::Interval(2.0), ReduceMethod::Mean);
    close("x", &rx, &[0.0, 2.0, 4.0], 1e-12);
    close("y", &ry, &[3.0, 8.0, 2.0], 1e-12);
    let (rx, ry) = run(ReduceGroup::Intervals(4), ReduceMethod::First);
    close("x", &rx, &[-1.0, 0.5, 2.0, 3.5], 1e-12);
    close("y", &ry, &[-2.0, f64::NAN, 8.0, 3.0], 0.0);
    let o =
        ReduceOptions { group: ReduceGroup::EveryN(2), method: ReduceMethod::Mean, range: None, tolerance_pct: 5.0 };
    let (rx, ry) = reduce_evenly(&[9.0, 0.0, 4.0, 1.0], &[81.0, 0.0, 16.0, 1.0], &o).unwrap();
    close("x", &rx, &[1.5, 7.5], 1e-12);
    close("y", &ry, &[5.5, 61.5], 1e-12);
}

/// numpy trapezoids, exact zero crossings and mean-of-slopes (sections 1 and 2) on uneven, unsorted X; 1e-12.
#[test]
fn integration_and_differentiation_on_unsorted_x() {
    for (area_type, want) in [(AreaType::Mathematical, fx::IG_CUM), (AreaType::Absolute, fx::IG_ABS)] {
        let o = IntegrateOptions { area_type, ..IntegrateOptions::default() };
        let r = integrate(fx::IG_X, fx::IG_Y, &o).unwrap();
        close("cumulative", &r.cumulative, want, 1e-12);
        close("area", &[r.area], &want[want.len() - 1..], 1e-12);
    }
    for (order, want) in [(1, fx::DF1), (2, fx::DF2)] {
        let o = DiffOptions { order, smooth: false, poly: 2, npts: 20 };
        close("derivative", &differentiate(fx::IG_X, fx::IG_Y, &o), want, 1e-12);
    }
}

/// scipy savgol_filter(mode="interp") and savgol_coeffs + ndimage.correlate1d for the padded edges; 1e-9.
#[test]
fn savitzky_golay_matches_scipy() {
    for (b, npts, poly_order, want) in [
        (Boundary::None, 9, 4, fx::SG_INTERP_9_4),
        (Boundary::None, 10, 3, fx::SG_INTERP_11_3),
        (Boundary::Reflect, 9, 2, fx::SG_REFLECT_9_2),
        (Boundary::Repeat, 11, 5, fx::SG_REPEAT_11_5),
        (Boundary::Periodic, 7, 3, fx::SG_PERIODIC_7_3),
    ] {
        let o = SmoothOptions { method: SmoothMethod::SavitzkyGolay { poly_order }, npts, boundary: b };
        close(&format!("{b:?} {npts} {poly_order}"), &smooth(fx::SG_Y, &o), want, 1e-9);
    }
}

/// The formula of 19.6 in numpy, offset 1000 and a scale whose filter is far longer than the signal; 1e-8.
#[test]
fn cwt_matches_the_formula_for_long_filters() {
    let got = argos_calc::cwt::cwt(fx::CWT_Y, &[3.0, 40.0], CwtWavelet::Morlet, 5.0).unwrap();
    close("scale 3", &got[0], fx::CWT_3, 1e-8);
    close("scale 40", &got[1], fx::CWT_40, 1e-8);
}

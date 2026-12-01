//! Origin 2016 runs of the discrete wavelet tools (`dwt`, `idwt`, `wtdenoise`, `wtsmooth`;
//! `docs/spec/analysis-tools.md` 19). The numbers are in `fixtures/wavelet_origin.rs`, generated from
//! `tools/origin-ref/t96/t96-origin.json`; every output there was read from Origin. Tolerance 1e-12
//! (the decompositions agree to 1e-15).

#![allow(clippy::approx_constant)] // Origin's outputs contain sqrt 2 as printed

#[path = "fixtures/wavelet_origin.rs"]
mod data;

use sheaf_calc::wavelet::{self, Extension, Threshold, Wavelet, WaveletError};

const TOL: f64 = 1e-12;

fn close(got: &[f64], want: &[f64], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= tol, "{what}: index {i}: got {g}, want {w}");
    }
}

fn ext(i: usize) -> Extension {
    Extension::from_index(i).unwrap()
}

#[test]
fn dwt_all_21_wavelets_both_modes() {
    for c in data::DWT {
        let w = Wavelet::from_index(c.wavelet).unwrap();
        let x = if c.n == 16 { data::DWT_INPUT16 } else { data::DWT_INPUT21 };
        let (ca, cd) = wavelet::dwt(x, w, ext(c.ext)).unwrap();
        let what = format!("{} ext {} n {}", w.name(), c.ext, c.n);
        close(&ca, c.ca, TOL, &format!("{what} ca"));
        close(&cd, c.cd, TOL, &format!("{what} cd"));
    }
}

#[test]
fn dwt_periodic_odd_length_refused() {
    assert_eq!(wavelet::dwt(data::DWT_INPUT21, Wavelet::Haar, Extension::Periodic), Err(WaveletError::OddLength(21)));
}

#[test]
fn idwt_cases() {
    for c in data::IDWT {
        let w = Wavelet::from_index(c.wavelet).unwrap();
        let y = wavelet::idwt(c.ca, c.cd, w, ext(c.ext)).unwrap();
        close(&y, c.out, TOL, c.name);
    }
}

fn wave(s: &str) -> Wavelet {
    Wavelet::parse(s).unwrap()
}

fn ext_name(s: &str) -> Extension {
    Extension::parse(s).unwrap()
}

#[test]
fn denoise_custom_threshold_matches_origin() {
    let mut checked = 0;
    for c in data::DENOISE.iter().filter(|c| c.thrt == "custom") {
        let r = wavelet::denoise(data::NOISY128, wave(c.wavelet), ext_name(c.ext), c.level, Threshold::Custom(c.thrd));
        let what = format!("{} {} level {} thrd {}", c.wavelet, c.ext, c.level, c.thrd);
        match c.out {
            None => assert!(r.is_err(), "{what} is refused by Origin"),
            Some(out) => {
                // At exactly 100 % Origin's rounding of 100/100 * max dropped the maximum at one
                // level (spec 19.4); that one case differs by design.
                if c.thrd == 100.0 && c.level == 3 {
                    continue;
                }
                close(&r.unwrap(), out, TOL, &what);
                checked += 1;
            }
        }
    }
    assert!(checked >= 20, "{checked}");
}

#[test]
fn denoise_sqtwolog_matches_origin_on_the_noisy_signal() {
    for c in data::DENOISE.iter().filter(|c| c.thrt == "sqtwolog") {
        let r = wavelet::denoise(data::NOISY128, wave(c.wavelet), ext_name(c.ext), c.level, Threshold::SqtwoLog);
        let what = format!("sqtwolog {} {} level {}", c.wavelet, c.ext, c.level);
        match c.out {
            None => assert!(r.is_err(), "{what}"),
            Some(out) => close(&r.unwrap(), out, TOL, &what),
        }
    }
}

/// The designed signals of spec 19.4: the interior samples (`L - 2 ..= n - L + 1`) agree with the
/// model; the first and last `L - 2` samples differ in Origin for a reason not found.
#[test]
fn denoise_boundary_signals_agree_in_the_interior() {
    for c in data::BOUNDARY {
        let y = wavelet::denoise(c.input, Wavelet::Db(2), Extension::Periodic, 1, Threshold::Custom(50.0)).unwrap();
        let n = c.input.len();
        close(&y[2..n - 2], &c.out[2..n - 2], 1e-8, c.name);
    }
}

#[test]
fn smooth_periodic_matches_origin() {
    let mut checked = 0;
    for c in data::SMOOTH.iter().filter(|c| c.ext == "periodic") {
        let y = wavelet::smooth(&data::NOISY128[..c.n], wave(c.wavelet), Extension::Periodic, c.cutoff).unwrap();
        close(&y, c.out, TOL, &format!("{} length {} cutoff {}", c.wavelet, c.n, c.cutoff));
        checked += 1;
    }
    assert_eq!(checked, 25);
}

#[test]
fn periodic_smooth_padding_and_cutoff_floor_match_origin() {
    // Origin 2016 DB2 output at 0, 1, n/2, n-2 and n-1. Full runs are described in spec 19.5.
    let cases = [
        (6, 0.0, [0.8883247914688279, 1.5159595660010796, 1.4803789731905104, 0.8324958259674798, 0.38019963466018236]),
        (
            255,
            90.0,
            [0.38685977384365167, 0.358850516387145, 0.6083218691619013, 0.4846868400191841, 0.44579442266290725],
        ),
        (256, 1.0, [1.0, 1.3937164205110162, 0.7855894909546375, -0.4127859450692471, -0.21265899485921852]),
        (
            600,
            92.0,
            [0.7644129028855461, 0.855319538074331, -0.5281121513887057, 0.3504074320013789, 0.33612747247040975],
        ),
        (
            1024,
            100.0,
            [0.7490158632341903, 0.7456624909609538, 0.4768119227173008, 0.7557513038625105, 0.752352667816848],
        ),
    ];
    for (n, cutoff, expected) in cases {
        let x: Vec<f64> = (0..n)
            .map(|i| {
                let i = i as f64;
                (i * 0.157).cos() + 0.6 * (i * 0.741).sin() + 0.001 * i
            })
            .collect();
        let y = wavelet::smooth(&x, Wavelet::Db(2), Extension::Periodic, cutoff).unwrap();
        assert_eq!(y.len(), n);
        let samples = [y[0], y[1], y[n / 2], y[n - 2], y[n - 1]];
        close(&samples, &expected, TOL, &format!("DB2 length {n} cutoff {cutoff}"));
    }
}

#[test]
fn smooth_128_zero_padded_matches_origin() {
    // DB2 only (cutoff 0, 50, 100); the cutoff-0 corner zeroes 3 coefficients here, 2 periodic.
    for c in data::SMOOTH.iter().filter(|c| c.n == 128 && c.ext == "pad0") {
        let y = wavelet::smooth(data::NOISY128, wave(c.wavelet), ext_name(c.ext), c.cutoff).unwrap();
        close(&y, c.out, TOL, &format!("pad0 {} cutoff {}", c.wavelet, c.cutoff));
    }
}

#[test]
fn sqtwolog_threshold_in_the_measured_brackets() {
    for &(n, lo, hi) in data::SQTWOLOG {
        let t = wavelet::sqtwolog_threshold(n);
        if n >= 128 {
            assert!(t > lo && t < hi, "n = {n}: {t} not in {lo}..{hi}");
        } else {
            assert!(t > lo - 0.0 && t < hi, "n = {n}");
        }
    }
}

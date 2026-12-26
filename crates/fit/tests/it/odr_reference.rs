//! Fits with errors in x and y (T764) against ODRPACK, made by `tools/odr-ref.py` (none of these numbers come from
//! Origin), and against the other fits where they answer the same question.

#[path = "../fixtures/odr_reference.rs"]
mod fixtures;

use argos_fit::nlsf::{Algorithm, FitFunction, FitOptions, fit};
use argos_fit::odr::fit_odr;
use argos_fit::xerr::{XErrOptions, fit_linear_xerr};
use argos_fit::{FitReport, FitStatus, Weighting};

fn function(c: &fixtures::Case) -> FitFunction {
    let mut f = FitFunction::from_formula("Test", c.formula, c.params).unwrap();
    for (i, p) in f.params.iter_mut().enumerate() {
        p.initial = c.start[i];
        p.fixed = c.fixed.contains(&i);
    }
    f
}

fn options(sy: &[f64]) -> FitOptions {
    FitOptions { weighting: Weighting::Instrumental(sy.to_vec()), ..Default::default() }
}

/// Parameters within `tol` standard errors, standard errors and sum of squares within `tol` of their size.
fn agree(name: &str, r: &FitReport, beta: &[f64], sd: &[f64], ss: f64, tol: f64) {
    assert_eq!(r.status, FitStatus::Converged, "{name}");
    assert!((r.stats.rss / ss - 1.0).abs() < tol, "{name}: {} vs {ss}", r.stats.rss);
    for ((p, b), s) in r.params.iter().zip(beta).zip(sd) {
        if p.fixed {
            assert_eq!((p.value, p.std_error), (*b, 0.0), "{name} {}", p.name);
            continue;
        }
        assert!((p.value - b).abs() < tol * s, "{name} {}: {} vs {b}", p.name, p.value);
        assert!((p.std_error / s - 1.0).abs() < 10.0 * tol, "{name} error of {}: {} vs {s}", p.name, p.std_error);
    }
}

#[test]
fn the_fits_match_odrpack() {
    for c in fixtures::CASES {
        let r = fit_odr(&function(c), c.x, c.y, Some(c.sx), &options(c.sy)).unwrap();
        agree(c.name, &r, c.beta, c.sd, c.sum_square, 1e-5);
        assert_eq!(r.stats.dof, c.x.len() - (c.params.len() - c.fixed.len()), "{}", c.name);
        // Not scaled by the reduced chi-square.
        let raw = FitOptions { scale_errors: Some(false), ..options(c.sy) };
        let u = fit_odr(&function(c), c.x, c.y, Some(c.sx), &raw).unwrap();
        let k = r.stats.reduced_chi_sqr.sqrt();
        for (a, b) in u.params.iter().zip(&r.params) {
            assert!((a.std_error * k - b.std_error).abs() <= 1e-9 * b.std_error, "{} {}", c.name, a.name);
        }
    }
}

#[test]
fn the_straight_line_is_that_of_the_linear_fit_with_x_error() {
    let c = &fixtures::CASES[0];
    let odr = fit_odr(&function(c), c.x, c.y, Some(c.sx), &options(c.sy)).unwrap();
    let york = fit_linear_xerr(c.x, c.y, c.sx, c.sy, &XErrOptions::default()).unwrap();
    for (a, b) in odr.params.iter().zip(&york.params) {
        assert!((a.value - b.value).abs() < 1e-8 * b.std_error, "{}: {} vs {}", a.name, a.value, b.value);
        assert!((a.std_error / b.std_error - 1.0).abs() < 1e-7);
    }
    assert!((odr.stats.rss / york.stats.rss - 1.0).abs() < 1e-12);
}

#[test]
fn without_x_errors_it_is_the_ordinary_fit() {
    for c in fixtures::CASES {
        let (f, opts) = (function(c), FitOptions { tolerance: 1e-14, ..options(c.sy) });
        let odr = fit_odr(&f, c.x, c.y, Some(&vec![0.0; c.x.len()]), &opts).unwrap();
        let ordinary = fit(&f, c.x, c.y, &opts).unwrap();
        let beta: Vec<f64> = ordinary.params.iter().map(|p| p.value).collect();
        let sd: Vec<f64> = ordinary.params.iter().map(|p| p.std_error).collect();
        agree(c.name, &odr, &beta, &sd, ordinary.stats.rss, 1e-5);
        assert!((odr.stats.r_squared - ordinary.stats.r_squared).abs() < 1e-10, "{}", c.name);
        let (a, b) = (odr.anova.unwrap().f_value, ordinary.anova.unwrap().f_value);
        assert!((a / b - 1.0).abs() < 1e-9, "{}", c.name);
    }
}

/// The unit of x and y changes nothing. Powers of two, so that the data are the same to the last digit.
#[test]
fn the_units_do_not_matter() {
    let c = &fixtures::CASES[1];
    let plain = fit_odr(&function(c), c.x, c.y, Some(c.sx), &options(c.sy)).unwrap();
    for (kx, ky) in [(-40, 40), (40, -40), (40, 40), (-40, -40), (0, -120)] {
        let (ux, uy) = (2f64.powi(kx), 2f64.powi(ky));
        let scaled = |v: &[f64], u: f64| v.iter().map(|v| v * u).collect::<Vec<f64>>();
        let mut f = function(c);
        for (p, u) in f.params.iter_mut().zip([uy, uy, ux]) {
            p.initial *= u;
        }
        let r = fit_odr(&f, &scaled(c.x, ux), &scaled(c.y, uy), Some(&scaled(c.sx, ux)), &options(&scaled(c.sy, uy)))
            .unwrap();
        let beta: Vec<f64> = plain.params.iter().zip([uy, uy, ux]).map(|(p, u)| p.value * u).collect();
        let sd: Vec<f64> = plain.params.iter().zip([uy, uy, ux]).map(|(p, u)| p.std_error * u).collect();
        agree(&format!("2^{kx}, 2^{ky}"), &r, &beta, &sd, plain.stats.rss, 1e-7);
        assert!((r.stats.r_squared - plain.stats.r_squared).abs() < 1e-12);
    }
}

#[test]
fn a_bound_holds_and_the_others_reach_their_best_value() {
    let c = &fixtures::CASES[1];
    let mut f = function(c);
    // The free fit gives t near 1.5; with t held at the bound the rest is the fit with t fixed there.
    f.params[2].upper = Some(1.4);
    f.params[2].initial = 1.0;
    let r = fit_odr(&f, c.x, c.y, Some(c.sx), &options(c.sy)).unwrap();
    assert_eq!(r.params[2].value, 1.4);
    assert!(r.warnings.iter().any(|w| w.contains("parameter t reached its upper bound")), "{:?}", r.warnings);
    let fixed = &fixtures::CASES[2];
    assert!((r.stats.rss / fixed.sum_square - 1.0).abs() < 1e-9);
    for k in 0..2 {
        assert!((r.params[k].value - fixed.beta[k]).abs() < 1e-5 * fixed.sd[k]);
    }
}

#[test]
fn points_without_an_error_are_left_out_and_a_zero_y_error_is_refused() {
    let c = &fixtures::CASES[1];
    let f = function(c);
    let (mut sx, mut sy, mut y) = (c.sx.to_vec(), c.sy.to_vec(), c.y.to_vec());
    (sx[3], sy[7], y[9]) = (f64::NAN, f64::NAN, f64::NAN);
    let r = fit_odr(&f, c.x, &y, Some(&sx), &options(&sy)).unwrap();
    assert_eq!(r.stats.n_points, c.x.len() - 3);
    assert!(r.fitted[3].is_nan() && r.residuals[7].is_nan() && r.fitted[4].is_finite());
    let keep = |v: &[f64]| {
        let left: Vec<f64> = v.iter().enumerate().filter(|(i, _)| ![3, 7, 9].contains(i)).map(|(_, v)| *v).collect();
        left
    };
    let same = fit_odr(&f, &keep(c.x), &keep(c.y), Some(&keep(c.sx)), &options(&keep(c.sy))).unwrap();
    assert_eq!(r.params, same.params);

    sy[4] = 0.0;
    let e = fit_odr(&f, c.x, c.y, Some(c.sx), &options(&sy)).unwrap_err().to_string();
    assert!(e.contains("errors other than zero"), "{e}");
    let e = fit_odr(&f, c.x, c.y, Some(&c.sx[1..]), &options(c.sy)).unwrap_err();
    assert!(matches!(e, argos_fit::FitError::LengthMismatch { .. }));
}

/// Two humps of the curve lie near a point: the nearer one counts, also when the start is nearer to the other.
#[test]
fn the_nearest_of_several_places_on_the_curve_is_taken() {
    let f = FitFunction::from_formula("Wave", "a*sin(6*x) + b", &["a", "b"]).unwrap();
    let x: Vec<f64> = (0..40).map(|i| 0.2 * f64::from(i)).collect();
    let shift: Vec<f64> = (0..40).map(|i| 0.4 * (2.3 * f64::from(i)).sin()).collect();
    let y: Vec<f64> = x.iter().zip(&shift).map(|(x, d)| 2.0 * (6.0 * (x + d)).sin() + 0.5).collect();
    let r = fit_odr(&f, &x, &y, Some(&[0.4; 40]), &options(&[0.05; 40])).unwrap();
    let p: Vec<f64> = r.params.iter().map(|p| p.value).collect();
    // Brute force: for each point the best of 400001 places within 1 (nearer than the sum of squares allows).
    let brute: f64 = x
        .iter()
        .zip(&y)
        .map(|(x, y)| {
            (0..=400_000)
                .map(|k| {
                    let d = -1.0 + 5e-6 * f64::from(k);
                    ((p[0] * (6.0 * (x + d)).sin() + p[1] - y) / 0.05).powi(2) + (d / 0.4).powi(2)
                })
                .fold(f64::INFINITY, f64::min)
        })
        .sum();
    assert!((r.stats.rss - brute).abs() < 3e-4 * brute, "{} vs {brute}", r.stats.rss);
}

#[test]
fn the_ordinary_entry_points_refuse_the_algorithm() {
    let c = &fixtures::CASES[1];
    let opts = FitOptions { algorithm: Algorithm::OrthogonalDistance, ..options(c.sy) };
    let e = fit(&function(c), c.x, c.y, &opts).unwrap_err().to_string();
    assert!(e.contains("one curve y = f(x) at a time"), "{e}");
}

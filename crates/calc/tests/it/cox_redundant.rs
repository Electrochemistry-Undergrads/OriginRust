//! Cox regression with covariates close to redundant (T830). Each fit is compared with the same model written with
//! covariates that are far from each other, which the plain iteration fits to the last digits.

use argos_calc::cox::{Cox, CoxError, ORIGIN_TOLERANCE, Ties, cox_to_tolerance};

/// Uniform numbers in (0, 1) from a fixed seed.
fn uniform(seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((state >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
}

struct Cases {
    t: Vec<f64>,
    failed: Vec<bool>,
}

/// Exponential failure times with log rate `eta`, censored by an exponential time.
fn cases(eta: &[f64], unit: &mut impl FnMut() -> f64) -> Cases {
    let (mut t, mut failed) = (Vec::new(), Vec::new());
    for e in eta {
        let (time, cut) = (-unit().ln() / e.exp(), -unit().ln() / 0.3);
        t.push(time.min(cut));
        failed.push(time <= cut);
    }
    Cases { t, failed }
}

fn fit(x: &[Vec<f64>], c: &Cases, strata: &[usize], tolerance: f64) -> Cox {
    cox_to_tolerance(x, &c.t, &c.failed, strata, 0.95, Ties::Breslow, tolerance).expect("a fit")
}

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{what}: {a} instead of {b}");
}

/// What does not depend on how the covariates are written.
fn same_model(a: &Cox, b: &Cox) {
    close(a.log_likelihood, b.log_likelihood, "log-likelihood");
    close(a.lr.0, b.lr.0, "likelihood ratio");
    close(a.wald.0, b.wald.0, "Wald");
    close(a.score.0, b.score.0, "score");
    for (u, v) in a.martingale.iter().zip(&b.martingale) {
        close(*u, *v, "martingale");
    }
    close(a.ph_test().global.0, b.ph_test().global.0, "proportional hazards");
}

#[test]
fn a_year_its_square_and_its_cube_reach_the_maximum() {
    let mut unit = uniform(830);
    for set in 0..20 {
        let years: Vec<f64> = (0..100).map(|_| 2000.0 + (unit() * 25.0).floor()).collect();
        let eta: Vec<f64> = years.iter().map(|y| (y - 2012.0) / 8.0).collect();
        let c = cases(&eta, &mut unit);
        let raw: Vec<Vec<f64>> = years.iter().map(|&y| vec![y, y * y, y * y * y]).collect();
        let centred: Vec<Vec<f64>> = years.iter().map(|y| y - 2012.0).map(|y| vec![y, y * y, y * y * y]).collect();
        for tolerance in [0.0, ORIGIN_TOLERANCE] {
            let (a, b) = (fit(&raw, &c, &[0; 100], tolerance), fit(&centred, &c, &[0; 100], tolerance));
            same_model(&a, &b);
            // The coefficient of the highest power and its error are the same in both.
            close(a.coefficients[2] / b.se[2], b.coefficients[2] / b.se[2], &format!("set {set}: cube"));
            close(a.se[2] / b.se[2], 1.0, "its standard error");
            for (u, v) in a.survival.iter().zip(&b.survival) {
                close(*u, *v, "survival");
            }
        }
    }
}

#[test]
fn start_and_end_in_unix_microseconds_beside_a_third_covariate() {
    let mut unit = uniform(8300);
    for _ in 0..20 {
        let start: Vec<f64> = (0..100).map(|_| 1.7e15 + (unit() * 3e13).floor()).collect();
        let part: Vec<f64> = (0..100).map(|_| unit()).collect();
        let z: Vec<f64> = (0..100).map(|_| unit() * 4.0 - 2.0).collect();
        let end: Vec<f64> = start.iter().zip(&part).map(|(s, u)| s + (u * 3e9).floor()).collect();
        let eta: Vec<f64> = part.iter().zip(&z).map(|(u, z)| 2.0 * u + 0.5 * z).collect();
        let c = cases(&eta, &mut unit);
        let raw: Vec<Vec<f64>> = (0..100).map(|i| vec![start[i], end[i], z[i]]).collect();
        let apart: Vec<Vec<f64>> = (0..100).map(|i| vec![start[i] - 1.7e15, end[i] - start[i], z[i]]).collect();
        for tolerance in [0.0, ORIGIN_TOLERANCE] {
            let (a, b) = (fit(&raw, &c, &[0; 100], tolerance), fit(&apart, &c, &[0; 100], tolerance));
            same_model(&a, &b);
            // The end's coefficient is the duration's; the third covariate's is its own.
            for j in [1, 2] {
                close(a.coefficients[j] / b.se[j], b.coefficients[j] / b.se[j], "coefficient");
                close(a.se[j] / b.se[j], 1.0, "standard error");
            }
        }
    }
}

#[test]
fn levels_far_apart_between_strata_leave_nothing_missing() {
    // Each stratum has its own level of the first covariate, some thousand million apart, and the second is close to the
    // first: the predictors about the overall means are beyond any exponential. The values are multiples of small
    // powers of two, so that the levels add to them without rounding.
    let mut unit = uniform(83);
    let grid = |v: f64, by: f64| (v * by).round() / by;
    let a: Vec<f64> = (0..90).map(|_| grid(unit() * 4.0 - 2.0, 1024.0)).collect();
    let b: Vec<f64> = a.iter().map(|a| a + grid(unit() - 0.5, 1024.0) / 1024.0).collect();
    let strata: Vec<usize> = (0..90).map(|i| i % 3).collect();
    let c = cases(&a, &mut unit);
    let shifted: Vec<Vec<f64>> = (0..90).map(|i| vec![a[i] + f64::from(1u32 << 30) * strata[i] as f64, b[i]]).collect();
    let near: Vec<Vec<f64>> = (0..90).map(|i| vec![a[i], b[i]]).collect();
    let (s, n) = (fit(&shifted, &c, &strata, 0.0), fit(&near, &c, &strata, 0.0));
    close(s.log_likelihood, n.log_likelihood, "log-likelihood");
    for (u, v) in s.martingale.iter().zip(&n.martingale) {
        close(*u, *v, "martingale");
    }
    close(s.ph_test().global.0, n.ph_test().global.0, "proportional hazards");
    assert!(s.curves.iter().flat_map(|c| &c.1).all(|v| (0.0..=1.0).contains(v)));
}

#[test]
fn what_cannot_be_fitted_is_refused_with_advice() {
    // Three shares of a whole that add to 100 but for a part in a thousand million.
    let mut unit = uniform(8);
    let x: Vec<Vec<f64>> = (0..100)
        .map(|_| {
            let (a, b) = (10.0 + 40.0 * unit(), 10.0 + 30.0 * unit());
            vec![a, b, 100.0 - a - b + 1e-9 * (unit() - 0.5)]
        })
        .collect();
    let eta: Vec<f64> = x.iter().map(|r| 0.05 * (r[0] - 30.0)).collect();
    let c = cases(&eta, &mut unit);
    let r = cox_to_tolerance(&x, &c.t, &c.failed, &[0; 100], 0.95, Ties::Breslow, ORIGIN_TOLERANCE);
    let error = r.expect_err("refused");
    assert_eq!(error, CoxError::Redundant);
    let message = error.to_string();
    assert!(message.contains("combination of the others") && message.contains("subtract a constant"), "{message}");
}

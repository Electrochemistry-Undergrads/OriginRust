//! Life regression with covariates close to redundant (T830). Each fit is compared with the same model written with
//! covariates that are far from each other (years about 2012 instead of years about 0), which the fit reaches to the
//! last digits. The cube of the year is the covariate that goes wrong.

use argos_calc::lifedata::LifeDist;
use argos_calc::lifereg::{LifeRegError, life_regression};

/// Uniform numbers in (0, 1) from a fixed seed.
fn uniform(seed: u64) -> impl FnMut() -> f64 {
    let mut state = seed;
    move || {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((state >> 11) as f64 + 0.5) / (1u64 << 53) as f64
    }
}

/// One set: years in 2000 to 2024, times from a log-linear model with extreme-value noise, about a fifth
/// right-censored.
fn set(unit: &mut impl FnMut() -> f64) -> (Vec<f64>, Vec<f64>, Vec<bool>) {
    let years: Vec<f64> = (0..100).map(|_| 2000.0 + (unit() * 25.0).floor()).collect();
    let (mut t, mut failed) = (Vec::new(), Vec::new());
    for y in &years {
        let eta = (y - 2012.0) / 8.0;
        let noise = 0.5 * (-(1.0 - unit()).ln()).ln();
        let mut time = (eta + noise).exp();
        let cut = unit() < 0.2;
        if cut {
            time *= 0.6;
        }
        t.push(time);
        failed.push(!cut);
    }
    (years, t, failed)
}

fn close(a: f64, b: f64, rel: f64, what: &str) {
    assert!((a - b).abs() <= rel * b.abs().max(1e-12), "{what}: {a} instead of {b}");
}

#[test]
fn a_year_its_square_and_its_cube_reach_the_maximum() {
    let mut unit = uniform(830);
    for dist in [LifeDist::Weibull, LifeDist::Exponential, LifeDist::Lognormal] {
        for set_no in 0..20 {
            let (years, t, failed) = set(&mut unit);
            let raw: Vec<Vec<f64>> = years.iter().map(|&y| vec![y, y * y, y * y * y]).collect();
            let centred: Vec<Vec<f64>> = years.iter().map(|y| y - 2012.0).map(|d| vec![d, d * d, d * d * d]).collect();
            let a = life_regression(&raw, &t, &failed, dist).expect("a fit in years");
            let b = life_regression(&centred, &t, &failed, dist).expect("a fit in centred years");
            let what = format!("{dist:?} set {set_no}");
            close(a.log_likelihood, b.log_likelihood, 1e-6, &format!("{what}: log-likelihood"));
            // The cube's coefficient is the same in both frames, and so is its error.
            close(a.coefficients[3], b.coefficients[3], 1e-5, &format!("{what}: cube"));
            close(a.se[3], b.se[3], 1e-5, &format!("{what}: its standard error"));
            // The intercept: the centred intercept is the raw fit's prediction at 2012 (the cancellation of the raw
            // terms is why the tolerance is absolute).
            let map = [1.0, 2012.0, 2012.0 * 2012.0, 2012.0f64.powi(3)];
            let intercept: f64 = (0..4).map(|i| map[i] * a.coefficients[i]).sum();
            assert!(
                (intercept - b.coefficients[0]).abs() <= 1e-6 * b.coefficients[0].abs().max(1.0),
                "{what}: intercept {intercept} instead of {}",
                b.coefficients[0]
            );
            // The errors of the year and its square, from the centred covariance: with c the centred coefficients the
            // square's is c2 - 3 * 2012 c3 and the year's c1 - 2 * 2012 c2 + 3 * 2012^2 c3. (The intercept's variance
            // cannot be turned from one frame to the other like this: its terms are far larger than their sum.)
            let error = |w: [f64; 4]| {
                let var: f64 = (0..4).map(|i| (0..4).map(|j| w[i] * w[j] * b.cov[i][j]).sum::<f64>()).sum();
                var.sqrt()
            };
            close(a.se[1], error([0.0, 1.0, -2.0 * 2012.0, 3.0 * 2012.0 * 2012.0]), 1e-5, &format!("{what}: se year"));
            close(a.se[2], error([0.0, 0.0, 1.0, -3.0 * 2012.0]), 1e-5, &format!("{what}: se square"));
            // Predictions inside the data. At 2012 the centred row is 0, so the location's error is the centred
            // intercept's.
            for year in [2010.0f64, 2012.0] {
                let d = year - 2012.0;
                let pa = a.percentile(&[year, year * year, year.powi(3)], 0.5, 0.95);
                let pb = b.percentile(&[d, d * d, d * d * d], 0.5, 0.95);
                close(pa.estimate, pb.estimate, 1e-6, &format!("{what}: median at {year}"));
                close(pa.se_log, pb.se_log, 1e-6, &format!("{what}: error of the log median at {year}"));
                close(pa.lower, pb.lower, 1e-6, &format!("{what}: lower limit at {year}"));
                close(pa.upper, pb.upper, 1e-6, &format!("{what}: upper limit at {year}"));
            }
            for (i, (ra, rb)) in a.residuals(&raw, &t).iter().zip(b.residuals(&centred, &t)).enumerate() {
                assert!((ra.0 - rb.0).abs() <= 1e-6, "{what}: residual {i}: {} instead of {}", ra.0, rb.0);
                close(ra.1, rb.1, 1e-6, &format!("{what}: Cox-Snell residual {i}"));
            }
        }
    }
}

#[test]
fn a_covariate_that_is_a_sum_of_two_others_is_refused() {
    let mut unit = uniform(8301);
    for _ in 0..5 {
        let (years, t, failed) = set(&mut unit);
        let x: Vec<Vec<f64>> = years.iter().map(|&y| vec![y, y * y, y + y * y]).collect();
        assert_eq!(life_regression(&x, &t, &failed, LifeDist::Weibull).unwrap_err(), LifeRegError::Redundant);
    }
}

#[test]
fn too_few_failures_is_reported_before_redundancy() {
    // With no more rows than covariates the columns about their means are always dependent: the failures are what is
    // wrong, and that is what is reported.
    let two = vec![vec![1.0, 2.0], vec![3.0, 5.0]];
    assert_eq!(
        life_regression(&two, &[1.0, 2.0], &[true, true], LifeDist::Weibull).unwrap_err(),
        LifeRegError::TooFewFailures(2)
    );
    let three = vec![vec![1.0, 2.0, 5.0], vec![2.0, 1.0, 7.0], vec![4.0, 3.0, 1.0]];
    assert_eq!(
        life_regression(&three, &[1.0, 2.0, 3.0], &[true, true, true], LifeDist::Weibull).unwrap_err(),
        LifeRegError::TooFewFailures(3)
    );
    // One row, or a covariate that is constant in the few rows there are: every such column is flat.
    for x in [vec![vec![5.0]], vec![vec![1.0, 2.0]]] {
        assert_eq!(
            life_regression(&x, &[1.0], &[true], LifeDist::Weibull).unwrap_err(),
            LifeRegError::TooFewFailures(1)
        );
    }
    assert_eq!(
        life_regression(&[vec![7.0, 1.0], vec![7.0, 2.0]], &[1.0, 2.0], &[true, true], LifeDist::Weibull).unwrap_err(),
        LifeRegError::TooFewFailures(2)
    );
}

#[test]
fn a_constant_covariate_is_refused_as_redundant() {
    let mut unit = uniform(8302);
    let (years, t, failed) = set(&mut unit);
    let x: Vec<Vec<f64>> = years.iter().map(|&y| vec![7.0, y]).collect();
    assert_eq!(life_regression(&x, &t, &failed, LifeDist::Weibull).unwrap_err(), LifeRegError::Redundant);
}

//! Data far from zero, in very small or very large units, and columns without spread (T748). A shift or a change of
//! unit must move the answers by the same rule and nothing else; each base value is checked against scipy 1.18,
//! statsmodels 0.15 or mpmath. None of these numbers come from Origin.

#[path = "../fixtures/independent_offsets.rs"]
mod data;

use argos_calc::arima::{self, ArimaOrder, Method};
use argos_calc::binscatter::{BinRule, binned_scatter};
use argos_calc::capability::{CapModel, CapOptions, capability_with};
use argos_calc::changepoint::{ChangeKind, Penalty, change_points};
use argos_calc::cox::{CoxError, cox};
use argos_calc::lifedata::LifeDist;
use argos_calc::lifereg::life_regression;
use argos_calc::quantreg::quantile_regression;
use argos_calc::stability::{StabilityOptions, stability};
use argos_calc::stationarity::{AdfTerms, adf};
use argos_calc::{CorrKind, PcaOptions, RmTerm, correlation, pca, rm_anova};
use data::*;

#[track_caller]
fn close(got: f64, want: f64, rel: f64, what: &str) {
    assert!((got - want).abs() <= rel * want.abs(), "{what}: got {got}, want {want}");
}

/// The covariate column `i % 10` times `factor` plus `offset`, and the failure flags.
fn cases(offset: f64, factor: f64) -> (Vec<Vec<f64>>, Vec<bool>) {
    (0..30).map(|i| (vec![offset + factor * f64::from(i % 10)], i % 7 != 3)).unzip()
}

#[test]
fn life_regression_does_not_depend_on_the_origin_of_a_covariate() {
    // The Weibull likelihood maximised with scipy BFGS: 0.064484, standard error 0.044218.
    let (x, failed) = cases(0.0, 1.0);
    let base = life_regression(&x, &LIFE_T, &failed, LifeDist::Weibull).unwrap();
    close(base.coefficients[1], 0.064484, 1e-5, "coefficient");
    close(base.se[1], 0.044218, 1e-4, "standard error");
    for (offset, factor) in [(2015.0, 1.0), (102_015.0, 1.0), (1e9, 1.0), (0.0, 1e-9), (2015e6, 1e6)] {
        let (x, _) = cases(offset, factor);
        let r = life_regression(&x, &LIFE_T, &failed, LifeDist::Weibull).unwrap();
        let what = format!("offset {offset}, factor {factor}");
        close(r.coefficients[1] * factor, base.coefficients[1], 1e-6, &what);
        close(r.se[1] * factor, base.se[1], 1e-6, &what);
        close(r.scale_se, base.scale_se, 1e-6, &what);
        // The error of the fitted log time at the middle covariate, from the whole covariance.
        let at = |c: &[Vec<f64>], z: f64| c[0][0] + 2.0 * z * c[0][1] + z * z * c[1][1];
        if offset.abs() < 1e4 && factor == 1.0 {
            close(at(&r.cov, offset + 4.5), at(&base.cov, 4.5), 1e-6, &what);
        }
    }
}

#[test]
fn cox_does_not_depend_on_the_origin_of_a_covariate() {
    // statsmodels PHReg (Breslow): -0.11844111, 0.08836738.
    for (offset, factor) in [(0.0, 1.0), (2015.0, 1.0), (102_015.0, 1.0), (1e9, 1.0), (0.0, 1e-12), (0.0, 1e12)] {
        let (x, failed) = cases(offset, factor);
        let r = cox(&x, &LIFE_T, &failed, 0.95).unwrap();
        let what = format!("offset {offset}, factor {factor}");
        close(r.coefficients[0] * factor, -0.11844111, 1e-6, &what);
        close(r.se[0] * factor, 0.08836738, 1e-6, &what);
        close(r.cov[0][0].sqrt() * factor, 0.08836738, 1e-6, &what);
        assert!((r.martingale.iter().sum::<f64>()).abs() < 1e-9, "{what}: the martingale residuals add up to 0");
    }
    let (_, failed) = cases(0.0, 1.0);
    let constant = vec![vec![0.1]; 30];
    assert_eq!(cox(&constant, &LIFE_T, &failed, 0.95).unwrap_err(), CoxError::Constant(0));
}

#[test]
fn unit_root_test_of_a_series_far_from_zero_and_in_any_unit() {
    // statsmodels adfuller(maxlag=3, autolag=None) and a 50-digit least squares: -5.84882341613.
    for (offset, factor) in [(0.0, 1.0), (1000.0, 1.0), (1e6, 1.0), (0.0, 1e9), (0.0, 1e-12)] {
        let y: Vec<f64> = SERIES.iter().map(|v| offset + factor * v).collect();
        let r = adf(&y, AdfTerms::Constant, Some(3)).unwrap();
        close(r.statistic, -5.84882341613, 1e-7, &format!("offset {offset}, factor {factor}"));
    }
    assert!(adf(&[0.1; 30], AdfTerms::Constant, Some(1)).is_err());
}

#[test]
fn arima_errors_go_with_the_unit() {
    let order = ArimaOrder { p: 1, constant: true, ..Default::default() };
    for method in [Method::Css, Method::Ml] {
        let base = arima::fit_with(&SERIES, order, 1, method).unwrap();
        for factor in [1e-9, 1e-6, 1e6] {
            let y: Vec<f64> = SERIES.iter().map(|v| factor * v).collect();
            let r = arima::fit_with(&y, order, 1, method).unwrap();
            close(r.se[0], base.se[0] * factor, 1e-3, &format!("{method:?} mean, factor {factor}"));
            close(r.se[1], base.se[1], 1e-3, &format!("{method:?} AR 1, factor {factor}"));
        }
    }
}

#[test]
fn columns_without_spread_have_no_correlation() {
    // 0.1 and 0.7 are not exact in binary: the mean of twelve of them is not the value itself when summed.
    let (a, b) = ([0.1; 12], [0.7; 12]);
    let c = [1.0, 4.0, 2.0, 8.0, 5.0, 7.0, 3.0, 9.0, 6.0, 2.0, 5.0, 1.0];
    assert!(correlation(&a, &b, CorrKind::Pearson).r.is_nan());
    assert!(correlation(&a, &c, CorrKind::Pearson).r.is_nan());
    let p = pca(&[a.to_vec(), b.to_vec(), c.to_vec()], &PcaOptions::default()).unwrap();
    assert_eq!(p.eigenvalues, [1.0, 0.0, 0.0]);
}

/// The cheapest split of `x` by trying every one: normal costs with mean and variance per segment.
fn best_split(x: &[f64], min: usize) -> Vec<usize> {
    let n = x.len();
    let penalty = 4.0 * (n as f64).ln();
    let cost = |s: &[f64]| {
        let m = s.iter().sum::<f64>() / s.len() as f64;
        let v = s.iter().map(|v| (v - m).powi(2)).sum::<f64>() / s.len() as f64;
        s.len() as f64 * ((2.0 * std::f64::consts::PI * v).ln() + 1.0)
    };
    let (mut best, mut from) = (vec![f64::INFINITY; n + 1], vec![0; n + 1]);
    best[0] = -penalty;
    for end in min..=n {
        for start in (0..=end - min).filter(|&s| s == 0 || s >= min) {
            let v = best[start] + cost(&x[start..end]) + penalty;
            if v < best[end] {
                (best[end], from[end]) = (v, start);
            }
        }
    }
    let (mut out, mut at) = (Vec::new(), from[n]);
    while at > 0 {
        out.insert(0, at);
        at = from[at];
    }
    out
}

#[test]
fn change_points_far_from_zero_are_the_exact_optimum() {
    for min in [2, 3] {
        let want = best_split(&REGIMES, min);
        for offset in [0.0, 1e6, 1e9] {
            let y: Vec<f64> = REGIMES.iter().map(|v| v + offset).collect();
            let r = change_points(&y, ChangeKind::MeanVariance, Penalty::Mbic, min).unwrap();
            assert_eq!(r.changes, want, "offset {offset}, segments of {min} or more");
            assert!(r.segments.iter().all(|s| s.sd > 0.0));
        }
    }
    for kind in [ChangeKind::Mean, ChangeKind::Variance, ChangeKind::MeanVariance] {
        assert!(change_points(&[0.1; 90], kind, Penalty::Mbic, 2).is_err(), "{kind:?}");
    }
}

#[test]
fn box_cox_capability_does_not_depend_on_the_unit() {
    // The least mean moving range of the standardized values (numpy, `tools/capability-definitions-ref.py`), at 5 as at
    // 50000.
    for unit in [1.0, 1e4, 1e-6] {
        let x: Vec<f64> = PARTS.iter().map(|v| v * unit).collect();
        let o = CapOptions { round_lambda: false, ..Default::default() };
        let r = capability_with(&x, Some(2.0 * unit), Some(8.0 * unit), 1, CapModel::BoxCox, o).unwrap();
        close(r.lambda, 2.2135053, 1e-6, &format!("lambda, unit {unit}"));
        close(r.pp, 1.7575452, 1e-6, &format!("Pp, unit {unit}"));
        close(r.ppk, 1.1544459, 1e-6, &format!("Ppk, unit {unit}"));
        // The mean of the transformed values themselves.
        let mean = x.iter().map(|v| v.powf(r.lambda)).sum::<f64>() / x.len() as f64;
        close(r.mean, mean, 1e-9, &format!("mean, unit {unit}"));
    }
}

#[test]
fn quantile_regression_does_not_depend_on_the_origin_of_x() {
    // scipy linprog (HiGHS) on the check loss: slope 0.587273, intercept 1.32890 about x = 0.
    let base = quantile_regression(&[&QR_X], &QR_Y, 0.5, true).unwrap();
    close(base.coefficients[1], 0.587273, 1e-5, "slope");
    for (offset, factor, y_offset) in [(1e4, 1.0, 0.0), (1e9, 1.0, 0.0), (0.0, 1e-9, 0.0), (0.0, 1.0, 1e6)] {
        let x: Vec<f64> = QR_X.iter().map(|v| offset + factor * v).collect();
        let y: Vec<f64> = QR_Y.iter().map(|v| y_offset + v).collect();
        let r = quantile_regression(&[&x], &y, 0.5, true).unwrap();
        let what = format!("x offset {offset}, factor {factor}, y offset {y_offset}");
        close(r.coefficients[1] * factor, base.coefficients[1], 1e-6, &what);
        close(r.se[1] * factor, base.se[1], 1e-6, &what);
        close(r.loss, base.loss, 1e-6, &what);
    }
}

#[test]
fn stability_with_dates_for_times() {
    // statsmodels OLS and brentq on the one-sided 95 % bound: 90 is reached 33.9845 after the first sample.
    let times = [0.0, 3.0, 6.0, 9.0, 12.0, 18.0, 24.0];
    for (offset, unit) in [(0.0, 1.0), (45_000.0, 1.0), (0.0, 1e-9)] {
        let data: Vec<(usize, f64, f64)> =
            STABILITY.iter().enumerate().map(|(i, y)| (0, offset + unit * times[i % 7], *y)).collect();
        let r = stability(&data, StabilityOptions { lower: Some(90.0), ..Default::default() }).unwrap();
        close((r.shelf_life - offset) / unit, 33.9845, 1e-5, &format!("offset {offset}, unit {unit}"));
    }
}

#[test]
fn mauchly_with_many_levels_and_a_tiny_w() {
    // Twelve levels whose spread grows as 1.6^j: W is far below the rounding of 1, and still right.
    let data: Vec<Vec<f64>> = (1..=30)
        .map(|s| {
            let phase = 0.7 * f64::from(s * s);
            (0..12).map(|j| 10.0 + 1.6f64.powi(j) * (phase * f64::from(j + 1) + f64::from(j)).sin()).collect()
        })
        .collect();
    let r = rm_anova(&data, &[12], false).unwrap();
    let s = r.effect(RmTerm::A).unwrap().sphericity.unwrap();
    // mpmath, 60 digits.
    close(s.w, 8.3322786406223e-15, 1e-6, "W");
    close(s.chi_sq, 814.88670930476, 1e-8, "chi-square");
}

#[test]
fn bins_of_large_values_take_the_values_inside_them() {
    // 1.7e9 is a time in seconds; 0.001 below an edge belongs to the bin before it.
    let x = [1.7e9 - 0.001, 1.7e9, 1.7e9 + 0.5];
    let bins = binned_scatter(&x, &[1.0, 2.0, 3.0], BinRule::Width(1.0)).unwrap();
    assert_eq!(bins.iter().map(|b| b.n).collect::<Vec<_>>(), [1, 2]);
}

#[test]
fn life_percentiles_do_not_depend_on_the_origin_of_a_covariate() {
    let (x, failed) = cases(0.0, 1.0);
    let base = life_regression(&x, &LIFE_T, &failed, LifeDist::Weibull).unwrap();
    for offset in [2015.0, 1.7e9, 1e12] {
        let (x, _) = cases(offset, 1.0);
        let r = life_regression(&x, &LIFE_T, &failed, LifeDist::Weibull).unwrap();
        for p in [0.1, 0.5, 0.9] {
            let (near, far) = (base.percentile(&[4.0], p, 0.95), r.percentile(&[offset + 4.0], p, 0.95));
            close(far.estimate, near.estimate, 1e-6, &format!("life, offset {offset}"));
            close(far.lower, near.lower, 1e-6, &format!("lower limit, offset {offset}"));
            close(far.upper, near.upper, 1e-6, &format!("upper limit, offset {offset}"));
        }
    }
}

#[test]
fn life_regression_with_one_far_out_covariate() {
    // The likelihood maximised with scipy (Nelder-Mead, six starts).
    let (mut x, failed) = cases(0.0, 1.0);
    x[3][0] = 1000.0;
    let r = life_regression(&x, &LIFE_T, &failed, LifeDist::Weibull).unwrap();
    close(r.log_likelihood, -70.71268743123775, 1e-9, "log-likelihood");
    close(r.coefficients[1], 0.06970960828694, 1e-5, "coefficient");
}

/// The smallest sum of check losses of a straight line, by trying the line through every two points and every level
/// line: one of them is always an optimum.
fn best_loss(x: &[f64], y: &[f64], tau: f64) -> f64 {
    let loss = |a: f64, b: f64| -> f64 {
        x.iter().zip(y).map(|(x, y)| y - a - b * x).map(|r| if r > 0.0 { tau * r } else { (tau - 1.0) * r }).sum()
    };
    let mut best = f64::INFINITY;
    for i in 0..x.len() {
        for j in 0..i {
            if x[i] != x[j] {
                let b = (y[i] - y[j]) / (x[i] - x[j]);
                best = best.min(loss(y[i] - b * x[i], b));
            }
        }
    }
    best
}

#[test]
fn quantile_regression_of_tied_and_grouped_data_is_the_exact_optimum() {
    let mut state = 7u64;
    let mut whole = |n: u64| {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((state >> 33) % n) as f64
    };
    for case in 0..600 {
        let (n, levels) = (5 + case % 14, 2 + case as u64 % 4);
        let mut x: Vec<f64> = (0..n).map(|_| whole(levels)).collect();
        (x[0], x[1]) = (0.0, 1.0);
        let y: Vec<f64> = (0..n).map(|_| whole(8)).collect();
        for tau in [0.25, 0.5, 0.75] {
            let want = best_loss(&x, &y, tau);
            let r = quantile_regression(&[&x], &y, tau, true)
                .unwrap_or_else(|e| panic!("case {case}, tau {tau}: {e}; x {x:?}, y {y:?}"));
            assert!((r.loss - want).abs() <= 1e-9 * want.max(1.0), "case {case}, tau {tau}: {} vs {want}", r.loss);
        }
    }
    // One value far out among ordinary ones.
    let x: Vec<f64> = (0..20).map(|i| if i == 5 { 1e8 } else { (f64::from(i) * 1.7).sin() }).collect();
    let y: Vec<f64> = (0..20).map(|i| (f64::from(i) * 2.9).cos()).collect();
    let r = quantile_regression(&[&x], &y, 0.5, true).unwrap();
    close(r.loss, best_loss(&x, &y, 0.5), 1e-6, "loss with an outlier");
}

#[test]
fn exact_arima_of_a_series_with_a_trend_keeps_its_mean() {
    // statsmodels ARIMA(1, 0, 0) with a constant.
    let y: Vec<f64> = (0..150).map(|i| f64::from(i) + f64::from(i * i).sin()).collect();
    let order = ArimaOrder { p: 1, constant: true, ..Default::default() };
    let r = arima::fit_with(&y, order, 1, Method::Ml).unwrap();
    assert!((r.params[0] - 74.5).abs() < 2.0 && r.params[1] < 1.0, "{:?}", r.params);
    assert!((r.loglik + 271.80457).abs() < 0.05, "{}", r.loglik);
}

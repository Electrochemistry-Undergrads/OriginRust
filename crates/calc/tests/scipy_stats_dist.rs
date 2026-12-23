//! Distribution fit and probability plot against numbers from scipy (scipy-checked; none of these numbers come
//! from Origin; `origin_distfit.rs` has the Origin ones).
//!
//! `dist_fit` follows Origin's Distribution Fit, which differs from scipy's maximum likelihood fit in the sigma of
//! the normal and the lognormal (divisor n - 1, scipy: n) and so in what depends on it: the K-S distance and the
//! Anderson-Darling A2 of those two families (spec 16.1). The expectations are converted accordingly:
//! `argos_params` turns scipy's parameters into the fit's `params`; `DistFit::ml_params`, the log-likelihood, AIC
//! and BIC are scipy's (maximum likelihood) for every family; D of the normal and lognormal is checked at scipy's
//! own parameters through `dist_cdf`, and at the fit's parameters for self-consistency. The Weibull keeps
//! scipy's order (shape, scale) in `params`; Origin's report order is `Family::report_order`.
//!
//! The inputs and the scipy numbers are in `fixtures/scipy_stats_dist.rs`, made by `tools/stats-dist-ref.py`.
//!
//! Tolerances:
//! - closed forms (normal, lognormal and exponential estimates, log-likelihood from the estimates, AIC, BIC,
//!   probability plot quantiles and line, the Anderson-Darling sum): 1e-9 relative;
//! - the gamma and Weibull shapes are the root of one equation. scipy's gamma fit solves it too and agrees to
//!   1e-9; scipy's Weibull fit is a general optimizer that stops 1e-5 to 2.5e-5 (relative) away from the maximum
//!   (its log-likelihood is lower by a hair, never higher than ours), so against it the Weibull parameters are
//!   compared with 1e-4. Against the same equation solved with `scipy.optimize.brentq` to machine precision (the
//!   `params` of the fixture) they agree to 1e-9, and everything computed from the parameters (log-likelihood,
//!   AIC, BIC, D, A2) is compared with the numbers scipy gives for those parameters;
//! - the Kolmogorov-Smirnov p-value is compared to 1e-7 (the matrix method of Marsaglia, Tsang and Wang
//!   against scipy's exact Simard-L'Ecuyer algorithm).

#[path = "fixtures/scipy_stats_dist.rs"]
mod fixtures;

use argos_calc::*;
use fixtures::*;

fn family(code: usize) -> Family {
    [Family::Normal, Family::Lognormal, Family::Exponential, Family::Gamma, Family::Weibull][code]
}

fn near(what: &str, got: f64, want: f64, rel: f64, abs: f64) {
    assert!((got - want).abs() <= rel * want.abs() + abs, "{what}: got {got:?}, scipy gave {want:?}");
}

/// scipy's parameters in the definition of `DistFit::params`: the normal and lognormal SD with divisor n - 1
/// (scipy: n).
fn argos_params(fam: Family, p: &[f64], n: usize) -> Vec<f64> {
    match fam {
        Family::Normal | Family::Lognormal => vec![p[0], p[1] * (n as f64 / (n as f64 - 1.0)).sqrt()],
        _ => p.to_vec(),
    }
}

/// The Kolmogorov-Smirnov distance of the numbers to the distribution with these parameters.
fn ks_at(fam: Family, params: &[f64], data: &[f64]) -> f64 {
    let mut x = data.to_vec();
    x.sort_by(|a, b| a.total_cmp(b));
    let n = x.len() as f64;
    let mut d: f64 = 0.0;
    for (i, v) in x.iter().enumerate() {
        let f = dist_cdf(fam, params, *v);
        d = d.max((i as f64 + 1.0) / n - f).max(f - i as f64 / n);
    }
    d
}

#[test]
fn fits_match_scipy() {
    assert!(FITS.len() >= 25);
    for c in FITS {
        let fam = family(c.family);
        let what = |s: &str| format!("{} {} {s}", c.name, fam.name());
        let r = dist_fit(fam, c.data).unwrap_or_else(|e| panic!("{}: {e}", what("fit")));
        assert_eq!(r.n, c.data.len());
        assert_eq!(r.params.len(), c.params.len());
        let scipy_rel = if fam == Family::Weibull { 1e-4 } else { 1e-9 };
        let want = argos_params(fam, c.params, c.data.len());
        let want_scipy = argos_params(fam, c.params_scipy, c.data.len());
        for ((got, want), scipy) in r.params.iter().zip(&want).zip(&want_scipy) {
            near(&what("parameter"), *got, *want, 1e-9, 0.0);
            near(&what("parameter (scipy fit)"), *got, *scipy, scipy_rel, 0.0);
        }
        // The maximum likelihood point is scipy's for every family, and so are the criteria taken there.
        for (got, want) in r.ml_params.iter().zip(c.params) {
            near(&what("ML parameter"), *got, *want, 1e-9, 0.0);
        }
        near(&what("log-likelihood"), r.log_likelihood, c.log_likelihood, 1e-9, 1e-9);
        near(&what("AIC"), r.aic, c.aic, 1e-9, 1e-9);
        near(&what("BIC"), r.bic, c.bic, 1e-9, 1e-9);
        if matches!(fam, Family::Exponential | Family::Gamma | Family::Weibull) {
            // Same parameters as scipy's: D, its p and A2 are scipy's.
            near(&what("KS D"), r.ks_d, c.ks_d, 1e-9, 1e-12);
            near(&what("KS p"), r.ks_p, c.ks_p, 1e-7, 1e-9);
            near(&what("A2"), r.ad, c.ad, 1e-9, 1e-9);
        } else {
            // Normal and lognormal: scipy's D is at the divisor-n SD (checked there, the formula), the fit's own
            // at its n - 1 SD for consistency.
            near(&what("KS D at the ML SD"), ks_at(fam, c.params, c.data), c.ks_d, 1e-9, 1e-12);
            near(&what("KS D"), r.ks_d, ks_at(fam, &r.params, c.data), 1e-12, 1e-12);
            near(&what("KS p"), r.ks_p, 1.0 - kolmogorov_cdf(c.data.len(), r.ks_d), 1e-12, 1e-12);
        }
        match fam {
            Family::Normal | Family::Lognormal => {
                assert!(matches!(r.ad_p, Some(GofP::Value(p)) if (0.0..=1.0).contains(&p)), "{}", what("AD p"));
            }
            _ => assert!(r.ad_p.is_some()),
        }
    }
}

#[test]
fn kolmogorov_p_above_140_matches_scipy() {
    assert!(KS_P.len() >= 60);
    for c in KS_P {
        let got = 1.0 - kolmogorov_cdf(c.n, c.d);
        if c.n <= KS_EXACT_MAX_N {
            // exact (or below 1e-7, where the series is used). scipy itself uses the Pelz-Good approximation
            // in part of this range (about five digits), hence 1e-5.
            near(&format!("KS p (n={}, d={})", c.n, c.d), got, c.p, 1e-5, 1e-5);
        } else {
            // the asymptotic series (scanned against scipy over sqrt(n) d from 0.2 to 3): off by up to 0.0042
            // at n = 1001, 0.0030 at n = 2000 and 0.0014 at n = 10000, worst near sqrt(n) d = 0.67
            let bound = if c.n < 2000 {
                0.0045
            } else if c.n == 2000 {
                0.0031
            } else {
                0.0015
            };
            assert!((got - c.p).abs() < bound, "KS p (n={}, d={}): got {got}, scipy gave {}", c.n, c.d, c.p);
        }
    }
    // the case of the review: n = 141, D = 0.05 (the old series gave 0.864 against scipy's 0.855)
    near("n=141, d=0.05", 1.0 - kolmogorov_cdf(141, 0.05), 0.854845693009663, 1e-5, 1e-5);
    near("n=200, d=0.05", 1.0 - kolmogorov_cdf(200, 0.05), 0.6802625495871704, 1e-5, 1e-5);
}

#[test]
fn gamma_quantiles_for_a_small_shape_reach_the_lower_tail() {
    // statrs' inverse_cdf returns a floor of about 9.3e-10 for these; the quantile must give back p.
    for (shape, p) in [(0.1, 0.01), (0.095, 0.001), (0.3, 0.001), (0.05, 0.0035), (0.5, 0.01), (2.0, 0.001), (0.1, 0.9)]
    {
        let x = standard_quantile(Family::Gamma, shape, p);
        let back = dist_cdf(Family::Gamma, &[shape, 1.0], x);
        assert!((back - p).abs() <= 1e-8 * p, "shape {shape}, p {p}: x = {x:e}, cdf = {back}");
    }
    // the closed form of the lower tail: (p Gamma(a + 1))^(1 / a); Gamma(1.1) = 0.9513507698668732
    let x = standard_quantile(Family::Gamma, 0.1, 0.01);
    assert!((x / (0.01_f64 * 0.9513507698668732).powf(10.0) - 1.0).abs() < 1e-6, "{x:e}");
    // the quantiles stay increasing (no flat floor) for a right-skewed column
    let data: Vec<f64> = (1..=200).map(|i| (-(1.0 - (i as f64 - 0.5) / 200.0).ln()).powi(6)).collect();
    let r = probplot(Family::Gamma, &data, None).unwrap();
    assert!(r.shape.unwrap() < 0.3, "{:?}", r.shape);
    assert!(r.theoretical.windows(2).all(|w| w[0] < w[1]), "{:?}", &r.theoretical[..4]);
}

#[test]
fn an_exponential_fit_leaves_the_zeros_out_of_a2() {
    // 58 numbers above 0.5 and two zeros: the sum over the 58, and the scale of the data is free.
    let mut x: Vec<f64> = (0..58).map(|i| 0.5 - (1.0 - (i as f64 + 0.5) / 58.0).ln()).collect();
    x.extend([0.0, 0.0]);
    let r = dist_fit(Family::Exponential, &x).unwrap();
    x.sort_by(|a, b| a.total_cmp(b));
    let u: Vec<f64> = x.iter().map(|v| v / r.params[0]).collect();
    let sum: f64 = (2..60).map(|i| (2 * i + 1) as f64 * ((-(-u[i]).exp_m1()).ln() - u[59 - i])).sum();
    near("A2", r.ad, -60.0 - sum / 60.0, 1e-12, 1e-12);
    let scaled = dist_fit(Family::Exponential, &x.iter().map(|v| v * 1e-9).collect::<Vec<_>>()).unwrap();
    near("A2 of scaled data", scaled.ad, r.ad, 1e-10, 1e-10);
    assert!(r.ad > 0.0 && r.ad_p.is_some());
    // Nothing above 0 is left for mostly zeros: no statistic and no p, but still a fit.
    let r = dist_fit(Family::Exponential, &[0.0, 0.0, 1.0, 2.0, 0.5]).unwrap();
    assert!(r.ad.is_nan() && r.ad_p.is_none());
    assert!(r.log_likelihood.is_finite() && r.aic.is_finite() && r.ks_d > 0.0);
    assert!(dist_fit(Family::Exponential, &[0.1, 1.0, 2.0, 0.5]).unwrap().ad.is_finite());
}

#[test]
fn the_estimates_solve_the_likelihood_equations() {
    // The maximum: the score of both parameters is zero, and no neighbouring shape has a higher likelihood.
    for c in FITS.iter().filter(|c| matches!(family(c.family), Family::Gamma | Family::Weibull)) {
        let fam = family(c.family);
        let r = dist_fit(fam, c.data).unwrap();
        for factor in [0.999_999, 1.000_001] {
            let p = [r.params[0] * factor, r.params[1]];
            assert!(dist_log_likelihood(fam, &p, c.data) <= r.log_likelihood + 1e-12, "{} {}", c.name, fam.name());
        }
        // The scipy estimate is never better than ours.
        assert!(
            dist_log_likelihood(fam, &argos_params(fam, c.params_scipy, c.data.len()), c.data)
                <= r.log_likelihood + 1e-9
        );
    }
}

#[test]
fn probability_plots_match_scipy() {
    assert!(PROBPLOTS.len() >= 6);
    for c in PROBPLOTS {
        let fam = family(c.family);
        let shape = if c.shape.is_nan() { None } else { Some(c.shape) };
        let r = probplot(fam, c.data, shape).unwrap();
        assert_eq!(r.theoretical.len(), c.theoretical.len());
        for (i, ((a, b), (o, w))) in
            r.theoretical.iter().zip(c.theoretical).zip(r.ordered.iter().zip(c.ordered)).enumerate()
        {
            near(&format!("{} quantile {i}", c.name), *a, *b, 1e-9, 1e-12);
            assert_eq!(o, w, "{} ordered {i}", c.name);
        }
        near(&format!("{} slope", c.name), r.slope, c.slope, 1e-9, 1e-12);
        near(&format!("{} intercept", c.name), r.intercept, c.intercept, 1e-9, 1e-9);
        near(&format!("{} r", c.name), r.r, c.r, 1e-9, 1e-12);
    }
}

#[test]
fn a_probability_plot_without_a_shape_uses_the_fitted_one() {
    let c = PROBPLOTS.iter().find(|c| c.name == "gamma25").unwrap();
    let r = probplot(Family::Gamma, c.data, None).unwrap();
    let fitted = dist_fit(Family::Gamma, c.data).unwrap().params[0];
    assert_eq!(r.shape, Some(fitted));
    // scipy's shape differs from ours by 1e-8 at most, so the quantiles agree to 1e-6.
    for (a, b) in r.theoretical.iter().zip(c.theoretical) {
        near("gamma quantile", *a, *b, 1e-6, 0.0);
    }
}

#[test]
fn fits_refuse_data_the_family_cannot_take() {
    assert!(matches!(dist_fit(Family::Normal, &[1.0]), Err(FitError::TooFew { .. })));
    assert!(matches!(dist_fit(Family::Normal, &[2.0, 2.0, 2.0]), Err(FitError::NoSpread)));
    assert!(matches!(dist_fit(Family::Lognormal, &[1.0, -2.0, 3.0]), Err(FitError::NotPositive(_))));
    assert!(matches!(dist_fit(Family::Gamma, &[1.0, 0.0, 3.0]), Err(FitError::NotPositive(_))));
    assert!(dist_fit(Family::Exponential, &[0.0, 1.0, 3.0]).is_ok());
    assert!(matches!(dist_fit(Family::Weibull, &[4.0, 4.0]), Err(FitError::NoSpread)));
    // Missing values are ignored.
    let r = dist_fit(Family::Normal, &[1.0, f64::NAN, 3.0, 5.0]).unwrap();
    assert_eq!(r.n, 3);
}

/// Runs `fit` on a thread and fails (instead of hanging the test run) if it does not return in 20 seconds.
fn fit_with_timeout(fam: Family, data: Vec<f64>) -> Result<DistFit, FitError> {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(dist_fit(fam, &data));
    });
    rx.recv_timeout(std::time::Duration::from_secs(20)).expect("the fit did not return")
}

#[test]
fn numbers_that_differ_by_rounding_only_have_no_spread() {
    // The gamma statistic ln(mean) - mean(ln x) is zero or slightly negative here; the shape equation used to
    // loop for ever (first two) or the fit panicked in statrs (third).
    let cases: [Vec<f64>; 4] = [
        vec![1.0, 1.0000000000000002, 1.0],
        vec![0.1 + 0.2, 0.3, 0.3],
        vec![1.0, 1.0 + 1e-12, 1.0, 1.0 + 2e-12],
        vec![5.0, 5.0 + 1e-9, 5.0, 5.0 + 3e-9, 5.0],
    ];
    for data in cases {
        assert_eq!(fit_with_timeout(Family::Gamma, data.clone()), Err(FitError::NoSpread), "{data:?}");
        // the other families neither hang nor panic
        for fam in Family::ALL {
            let _ = fit_with_timeout(fam, data.clone());
        }
    }
    assert!(dist_estimate(Family::Gamma, &[1.0, 1.0000000000000002, 1.0]).is_err());
}

#[test]
fn a_gamma_with_a_modest_spread_is_still_fitted() {
    // A coefficient of variation of 1e-3: shape about 1e6, well inside the accepted range.
    let data: Vec<f64> = (0..20).map(|i| 100.0 * (1.0 + 1e-3 * ((i % 5) as f64 - 2.0))).collect();
    let r = fit_with_timeout(Family::Gamma, data).unwrap();
    assert!(r.params[0] > 1e5 && r.params[0] < 1e8, "{:?}", r.params);
    assert!(r.log_likelihood.is_finite() && r.ks_d.is_finite());
}

#[test]
fn extreme_magnitudes_give_a_result_or_an_error_never_a_panic() {
    let cases: [Vec<f64>; 6] = [
        vec![0.0, 1e-200],
        vec![1e-200, 2e-200, 3e-200],
        vec![1e300, 1e-300, 5.0],
        vec![1e200, 2e200, 3e200],
        vec![1e308, 1.7e308, 1.2e308],
        vec![f64::MIN_POSITIVE, 2.0 * f64::MIN_POSITIVE, 5e-324],
    ];
    for data in cases {
        for fam in Family::ALL {
            // an error is fine (no spread, degenerate); a fit must be finite
            if let Ok(r) = fit_with_timeout(fam, data.clone()) {
                assert!(r.params.iter().all(|p| p.is_finite()), "{} {data:?}: {:?}", fam.name(), r.params);
                assert!(r.log_likelihood.is_finite() && r.ks_d.is_finite());
                // A2 is missing only for an exponential fit to data that contain 0 (F(0) = 0)
                let zero = fam == Family::Exponential && data.contains(&0.0);
                assert!(r.ad.is_finite() || (zero && r.ad.is_nan()), "{} {data:?}: A2 {}", fam.name(), r.ad);
            }
        }
    }
    // The ones with a sensible answer are fitted: the normal SD no longer underflows or overflows (divisor n - 1:
    // the SD of 1, 2, 3 is 1).
    let r = dist_fit(Family::Normal, &[1e-200, 2e-200, 3e-200]).unwrap();
    assert!((r.params[1] / 1e-200 - 1.0).abs() < 1e-12, "{:?}", r.params);
    let r = dist_fit(Family::Normal, &[1e200, 2e200, 3e200]).unwrap();
    assert!((r.params[1] / 1e200 - 1.0).abs() < 1e-12, "{:?}", r.params);
    // cdf with a bad SD is NaN, not a panic
    assert!(dist_cdf(Family::Normal, &[0.0, 0.0], 1.0).is_nan());
    assert!(dist_cdf(Family::Gamma, &[2.0, 0.0], 1.0).is_nan());
}

#[test]
fn the_anderson_darling_p_is_the_p_of_the_normality_test() {
    // Origin's A2 of the normal and lognormal uses the sample SD (divisor n - 1), which is the Normality Test's, so
    // the fit's A2 and its p-value are the Normality Test's too.
    for c in FITS.iter().filter(|c| matches!(family(c.family), Family::Normal | Family::Lognormal) && c.data.len() >= 8)
    {
        let fam = family(c.family);
        let r = dist_fit(fam, c.data).unwrap();
        let x: Vec<f64> =
            if fam == Family::Lognormal { c.data.iter().map(|v| v.ln()).collect() } else { c.data.to_vec() };
        let t = anderson_darling(&x).unwrap();
        near(&format!("{} {} AD p", c.name, fam.name()), r.ad_p.unwrap().parts().1, t.p, 1e-9, 1e-12);
        near(&format!("{} {} A2", c.name, fam.name()), r.ad, t.statistic, 1e-9, 1e-12);
    }
}

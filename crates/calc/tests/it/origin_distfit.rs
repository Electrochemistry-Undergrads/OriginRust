//! Distribution Fit against numbers from Origin 2016 (the X-function `distfit` through the menu form;
//! docs/spec/statistics.md section 16.1 lists every case and what was not measured). Our own synthetic data; the
//! numbers are in `fixtures/origin_distfit.rs` (made by `tools/origin-distfit-fixtures.py`). The probability plot
//! and the Q-Q plot are tested in `origin_probplot.rs` and `origin_qqplot.rs`.
//!
//! Origin's report text carries 5 decimals, so every number is compared to 6e-6 absolute plus 2e-7 relative (the
//! rounding of the text); that is as tight as the data allow.

#[path = "../fixtures/origin_distfit.rs"]
mod fixtures_df;

use argos_calc::*;

fn family(name: &str) -> Family {
    match name {
        "Normal" => Family::Normal,
        "Lognormal" => Family::Lognormal,
        "Exponential" => Family::Exponential,
        "Gamma" => Family::Gamma,
        "Weibull" => Family::Weibull,
        other => panic!("family {other}"),
    }
}

/// Origin's text of a number is within its 5 printed decimals.
#[track_caller]
fn text5(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() <= 6e-6 + 2e-7 * want.abs(), "{what}: got {got:?}, Origin printed {want:?}");
}

#[test]
fn parameter_estimates_and_their_limits_match_origin() {
    for c in fixtures_df::CASES {
        for p in c.params {
            let fam = family(p.family);
            let r = dist_fit(fam, c.data).unwrap_or_else(|e| panic!("{} {}: {e}", c.name, p.family));
            let names = fam.param_names();
            let i = names.iter().position(|n| *n == p.name).unwrap_or_else(|| panic!("{} {}", p.family, p.name));
            let what = format!("{} {} {}", c.name, p.family, p.name);
            text5(&format!("{what} estimate"), r.params[i], p.est);
            text5(&format!("{what} lower"), r.limits[i].0, p.lo);
            text5(&format!("{what} upper"), r.limits[i].1, p.hi);
        }
    }
}

#[test]
fn the_parameter_names_and_their_order_are_origins() {
    assert_eq!(Family::Normal.param_names(), ["Location mu", "Scale sigma"]);
    assert_eq!(Family::Lognormal.param_names(), ["Location mu", "Scale sigma"]);
    assert_eq!(Family::Exponential.param_names(), ["Mean theta"]);
    assert_eq!(Family::Gamma.param_names(), ["Shape alpha", "Scale theta"]);
    // `param_names` and `DistFit::params` are in the order of `dist_estimate` (the Weibull shape first, which the
    // probability plot relies on); Origin's report lists the Weibull scale first, which `report_order` gives.
    assert_eq!(Family::Weibull.param_names(), ["Shape beta", "Scale alpha"]);
    let listed = |f: Family| f.report_order().iter().map(|&i| f.param_names()[i]).collect::<Vec<_>>();
    assert_eq!(listed(Family::Weibull), ["Scale alpha", "Shape beta"]);
    assert_eq!(listed(Family::Gamma), ["Shape alpha", "Scale theta"]);
    assert_eq!(listed(Family::Normal), ["Location mu", "Scale sigma"]);
    assert_eq!(listed(Family::Exponential), ["Mean theta"]);
}

#[test]
fn the_fit_keeps_the_estimate_order_and_differs_from_it_only_in_the_sigma_divisor() {
    let c = fixtures_df::CASES.iter().find(|c| c.name == "A_all").unwrap();
    let n = c.data.len() as f64;
    for fam in Family::ALL {
        let r = dist_fit(fam, c.data).unwrap();
        let ml = dist_estimate(fam, c.data).unwrap();
        assert_eq!(r.ml_params, ml, "{fam:?}");
        for (i, (p, m)) in r.params.iter().zip(&ml).enumerate() {
            let sigma = matches!(fam, Family::Normal | Family::Lognormal) && i == 1;
            let want = if sigma { m * (n / (n - 1.0)).sqrt() } else { *m };
            assert!((p - want).abs() <= 1e-12 * want.abs(), "{fam:?} {i}: {p} against {want}");
        }
    }
}

#[test]
fn the_log_likelihood_is_the_maximum_one() {
    // At the ML sigma (divisor n), not at the n - 1 one of the report.
    let c = fixtures_df::CASES.iter().find(|c| c.name == "A_all").unwrap();
    let r = dist_fit(Family::Normal, c.data).unwrap();
    let at_ml = dist_log_likelihood(Family::Normal, &r.ml_params, c.data);
    assert!((r.log_likelihood - at_ml).abs() < 1e-12 * at_ml.abs());
    assert!(at_ml > dist_log_likelihood(Family::Normal, &r.params, c.data));
}

#[test]
fn every_goodness_of_fit_row_matches_origin() {
    let mut checked = 0;
    for c in fixtures_df::CASES {
        for g in c.gof {
            let fam = family(g.family);
            let what = format!("{} {} {}", c.name, g.family, g.test);
            let r = dist_fit(fam, c.data).unwrap_or_else(|e| panic!("{what}: {e}"));
            match g.test {
                "K-S test" => {
                    if g.stat.is_nan() {
                        assert!(r.ks_plain.is_none(), "{what}: Origin prints -- below three numbers");
                        continue;
                    }
                    let (d, p) = r.ks_plain.unwrap_or_else(|| panic!("{what}: no plain K-S"));
                    text5(&format!("{what} D"), d, g.stat);
                    // Origin's Kolmogorov-Smirnov p (twice the one-sided probability, at most 1; above 100 numbers
                    // `2 exp(-2 (n + 2) D^2)`), compared with the five digits Origin prints (D is printed
                    // rounded too, which moves p by up to 2e-4 for n = 200).
                    let origin_p: f64 = g.p.parse().unwrap();
                    let tol = 2e-4;
                    assert!((p - origin_p).abs() <= tol, "{what}: p {p}, Origin {origin_p}");
                    assert_eq!(p < 0.05, origin_p < 0.05, "{what}: decision");
                    // The Weibull has no plain K-S row in Origin.
                    assert_ne!(fam, Family::Weibull);
                }
                "K-S modified test" => {
                    let (d, p) = r.ks_modified.expect("every family has the modified statistic");
                    text5(&format!("{what} D"), d, g.stat);
                    shown(&format!("{what} modified p"), p, g.p);
                }
                "A-D test" => {
                    if g.stat.is_nan() {
                        continue;
                    }
                    text5(&format!("{what} A2"), r.ad, g.stat);
                    shown(&format!("{what} A-D p"), r.ad_p.expect("a p with a statistic"), g.p);
                }
                other => panic!("{other}"),
            };
            checked += 1;
        }
    }
    assert!(checked > 40, "{checked}");
}

#[test]
fn the_standard_errors_are_the_ones_of_the_limits() {
    // Origin's limits are est -+ z se for a location and est exp(-+ z se / est) for the others; the tutorial's table
    // has both, with se in the column SD of Estimate.
    let z = 1.959963984540054;
    for (est, hi, se) in [(0.35614, 0.37661, 0.01015), (61.47763, 63.24259, 0.88782), (8.18942, 9.13611, 0.45707)] {
        assert!((est * f64::exp(z * se / est) - hi).abs() < 2e-5, "{est}");
    }
    for c in fixtures_df::CASES {
        for p in c.params {
            let fam = family(p.family);
            let r = dist_fit(fam, c.data).unwrap();
            let i = fam.param_names().iter().position(|n| *n == p.name).unwrap();
            let hi = if p.name == "Location mu" {
                r.params[i] + z * r.se[i]
            } else {
                r.params[i] * (z * r.se[i] / r.params[i]).exp()
            };
            text5(&format!("{} {} {}", c.name, p.family, p.name), hi, p.hi);
        }
    }
}

/// A p against Origin's cell: the same bound, or the number to what the five printed digits of the statistic give.
fn shown(what: &str, p: GofP, origin: &str) {
    match p {
        GofP::Value(v) => {
            let want: f64 = origin.parse().unwrap_or_else(|_| panic!("{what}: p {v}, Origin {origin}"));
            assert!((v - want).abs() <= 2e-5 + 1e-4 * want, "{what}: p {v} Origin {want}");
        }
        bound => assert_eq!(format!("{}{}", bound.sign(), bound.value()), origin, "{what}"),
    }
}

#[test]
fn the_plain_ks_of_the_gamma_is_against_the_method_of_moments_gamma() {
    // data A: Origin's plain D 0.07849 is the one of the moment gamma, its modified D 0.08344 the one of the
    // maximum likelihood gamma.
    let c = fixtures_df::CASES.iter().find(|c| c.name == "A_all").unwrap();
    let r = dist_fit(Family::Gamma, c.data).unwrap();
    text5("plain", r.ks_plain.unwrap().0, 0.07849);
    text5("modified", r.ks_modified.unwrap().0, 0.08344);
}

#[test]
fn weibull_has_no_plain_ks_and_is_reported_scale_then_shape() {
    let c = fixtures_df::CASES.iter().find(|c| c.name == "A_wb").unwrap();
    let r = dist_fit(Family::Weibull, c.data).unwrap();
    assert!(r.ks_plain.is_none());
    // `params` has the shape first; the report lists the scale first (`report_order`).
    assert_eq!(Family::Weibull.report_order(), [1, 0]);
    text5("scale", r.params[1], 10.80622);
    text5("shape", r.params[0], 10.84075);
    text5("modified D", r.ks_modified.unwrap().0, 0.1184);
}

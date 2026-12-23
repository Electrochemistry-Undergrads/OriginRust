//! Distribution Fit against numbers from Origin 2016 (the X-function `distfit` through the menu form;
//! docs/spec/statistics.md section 16.1 lists every case and what was not measured). Our own synthetic data; the
//! numbers are in `fixtures/origin_distfit.rs` (made by `tools/origin-distfit-fixtures.py`). The probability plot
//! and the Q-Q plot are tested in `origin_probplot.rs` and `origin_qqplot.rs`.
//!
//! Origin's report text carries 5 decimals, so every number is compared to 6e-6 absolute plus 2e-7 relative (the
//! rounding of the text); that is as tight as the data allow.

#[path = "fixtures/origin_distfit.rs"]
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

/// A p-value against Origin's text: the same bound, or a number within the 5 decimals (6 digits for a small number)
/// of the text.
#[track_caller]
fn p_text(what: &str, got: GofP, want: &str) {
    let (sign, p) = got.parts();
    let bound = want.trim_start_matches(['<', '>', '=']);
    let origin: f64 = bound.parse().unwrap();
    assert_eq!(sign, &want[..want.len() - bound.len()], "{what}: p {p}, Origin printed {want}");
    let digits = if want.contains('E') { 1e-5 * origin } else { 6e-6 };
    assert!((p - origin).abs() <= digits, "{what}: p {p}, Origin printed {want}");
}

#[test]
fn every_goodness_of_fit_row_matches_origin() {
    let mut checked = 0;
    for c in fixtures_df::CASES {
        for g in c.gof {
            let fam = family(g.family);
            let what = format!("{} {} {}", c.name, g.family, g.test);
            let r = dist_fit(fam, c.data).unwrap_or_else(|e| panic!("{what}: {e}"));
            let row = match g.test {
                "K-S test" => r.ks_plain.map(|(d, p)| (d, GofP::Value(p))),
                "K-S modified test" => Some(r.ks_modified),
                "A-D test" => r.ad_p.map(|p| (r.ad, p)),
                other => panic!("{other}"),
            };
            checked += 1;
            if g.stat.is_nan() {
                assert!(row.is_none() && g.p == "--", "{what}: Origin prints -- below three numbers");
                continue;
            }
            let (stat, p) = row.unwrap_or_else(|| panic!("{what}: no such test"));
            text5(&format!("{what} statistic"), stat, g.stat);
            p_text(&what, p, g.p);
            let decision = format!("{} {}", if p.rejects() { "Reject" } else { "Can't reject" }, fam.name());
            assert_eq!(decision, g.decision, "{what}");
        }
    }
    assert_eq!(checked, 84);
}

#[test]
fn the_rows_printed_in_originlabs_tutorial_are_reproduced() {
    // The two report tables in the pictures of OriginLab's published tutorial "Distribution Fit" (617 numbers: the
    // size that gives its SD of Estimate). The data are Origin's sample file, so only the printed statistics are
    // used here; the tolerance of a p is what the 5 decimals of its statistic allow.
    use argos_calc::distfit_gof::{ad_p, ks_modified_p, ks_p};
    const N: usize = 617;
    for (d, p) in [(0.03457, 0.45539), (0.02828, 0.74285)] {
        assert!((ks_p(N, d) - p).abs() < 3e-4, "K-S {d}: {} against {p}", ks_p(N, d));
    }
    let near = |what: &str, got: GofP, want: f64, tol: f64| {
        assert!(matches!(got, GofP::Value(p) if (p - want).abs() < tol), "{what}: {got:?}, Origin printed {want}");
    };
    near("lognormal K-S modified", ks_modified_p(Family::Lognormal, N, 0.03295), 0.0998, 1e-4);
    assert_eq!(ks_modified_p(Family::Weibull, N, 0.06783), GofP::AtMost(0.01));
    assert_eq!(ks_modified_p(Family::Gamma, N, 0.02797), GofP::Above(0.25));
    near("lognormal A-D", ad_p(Family::Lognormal, &[3.94262, 0.35614], N, 0.68316).unwrap(), 0.07408, 1e-5);
    assert_eq!(ad_p(Family::Weibull, &[2.95464, 61.47763], N, 4.90331), Some(GofP::Below(0.01)));
    // the shape is above 8: the third gamma table (the second one gives 0.18606)
    near("gamma A-D", ad_p(Family::Gamma, &[8.18942, 6.69975], N, 0.54291).unwrap(), 0.18207, 1e-5);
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

#[test]
fn the_plain_ks_of_the_gamma_is_against_the_method_of_moments_gamma() {
    // data A: Origin's plain D 0.07849 is the one of the moment gamma, its modified D 0.08344 the one of the
    // maximum likelihood gamma.
    let c = fixtures_df::CASES.iter().find(|c| c.name == "A_all").unwrap();
    let r = dist_fit(Family::Gamma, c.data).unwrap();
    text5("plain", r.ks_plain.unwrap().0, 0.07849);
    text5("modified", r.ks_modified.0, 0.08344);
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
    text5("modified D", r.ks_modified.0, 0.1184);
}

//! The pooled within standard deviation (T523) and the Cp and Cpk it gives, with their intervals, against numpy and
//! scipy, made by `tools/capability-pooled-ref.py` (none of these numbers come from Origin). To 1e-9.

#[path = "../fixtures/capability_pooled_reference.rs"]
mod fixtures;

use argos_calc::capability::{CapModel, CapOptions, WithinSigma, capability_with};

fn close(a: f64, b: f64, what: &str) {
    if b.is_nan() {
        assert!(a.is_nan(), "{what}: {a} vs NaN");
    } else {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{what}: {a} vs {b}");
    }
}

#[test]
fn the_pooled_within_deviation_matches_scipy() {
    for (name, x, lsl, usl, subgroup, level, lambda, r) in fixtures::CASES {
        let model = if lambda.is_some() { CapModel::BoxCox } else { CapModel::Normal };
        let opts =
            CapOptions { lambda: *lambda, confidence: *level, within: WithinSigma::Pooled, ..Default::default() };
        let c = capability_with(x, *lsl, *usl, *subgroup, model, opts).unwrap();
        for (got, want, what) in [
            (c.sd_within, r[0], "within sd"),
            (c.within_df, r[1], "df"),
            (c.cp, r[2], "Cp"),
            (c.cp_ci.0, r[3], "Cp lower"),
            (c.cp_ci.1, r[4], "Cp upper"),
            (c.cpk, r[5], "Cpk"),
            (c.cpk_ci.0, r[6], "Cpk lower"),
            (c.cpk_ci.1, r[7], "Cpk upper"),
        ] {
            close(got, want, &format!("{name} {what}"));
        }
    }
}

#[test]
fn the_pooled_deviation_needs_subgroups() {
    let x = [1.0, 2.0, 1.5, 1.7];
    let opts = CapOptions { within: WithinSigma::Pooled, ..Default::default() };
    assert!(capability_with(&x, Some(0.0), Some(3.0), 1, CapModel::Normal, opts).is_err());
}

//! Confidence intervals of Cp, Cpk and Cpm against numpy and scipy, made by `tools/capability-cp-ci-ref.py` (T522;
//! none of these numbers come from Origin). The script checks the within degrees of freedom by integration and by
//! simulation; the intervals agree to 1e-9.

#[path = "../fixtures/capability_cp_ci_reference.rs"]
mod fixtures;

use argos_calc::capability::{CapModel, CapOptions, capability_with};

fn close(a: f64, b: f64, what: &str) {
    if b.is_nan() {
        assert!(a.is_nan(), "{what}: {a} vs NaN");
    } else {
        assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{what}: {a} vs {b}");
    }
}

#[test]
fn cp_cpk_and_cpm_intervals_match_scipy() {
    for (name, x, lsl, usl, subgroup, level, target, lambda, r) in fixtures::CASES {
        let model = if lambda.is_some() { CapModel::BoxCox } else { CapModel::Normal };
        let opts = CapOptions { lambda: *lambda, target: *target, confidence: *level, ..Default::default() };
        let c = capability_with(x, *lsl, *usl, *subgroup, model, opts).unwrap();
        for (got, want, what) in [
            (c.within_df, r[0], "within df"),
            (c.cp, r[1], "Cp"),
            (c.cp_ci.0, r[2], "Cp lower"),
            (c.cp_ci.1, r[3], "Cp upper"),
            (c.cpk, r[4], "Cpk"),
            (c.cpk_ci.0, r[5], "Cpk lower"),
            (c.cpk_ci.1, r[6], "Cpk upper"),
            (c.cpm, r[7], "Cpm"),
            (c.cpm_ci.0, r[8], "Cpm lower"),
            (c.cpm_ci.1, r[9], "Cpm upper"),
        ] {
            close(got, want, &format!("{name} {what}"));
        }
    }
}

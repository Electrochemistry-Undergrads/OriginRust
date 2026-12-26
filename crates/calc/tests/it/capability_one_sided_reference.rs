//! One-sided lower confidence bounds of the capability indices (T525) against numpy and scipy, made by
//! `tools/capability-one-sided-ref.py` (none of these numbers come from Origin). To 1e-9; the upper ends are empty.

#[path = "../fixtures/capability_one_sided_reference.rs"]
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
fn lower_bounds_match_scipy() {
    for (name, x, lsl, usl, subgroup, level, target, lambda, pooled, r) in fixtures::CASES {
        let model = if lambda.is_some() { CapModel::BoxCox } else { CapModel::Normal };
        let within = if *pooled { WithinSigma::Pooled } else { WithinSigma::Ranges };
        let opts = CapOptions { lambda: *lambda, target: *target, confidence: *level, within, one_sided: true };
        let c = capability_with(x, *lsl, *usl, *subgroup, model, opts).unwrap();
        for (ci, want, what) in [
            (c.pp_ci, r[0], "Pp"),
            (c.ppk_ci, r[1], "Ppk"),
            (c.cp_ci, r[2], "Cp"),
            (c.cpk_ci, r[3], "Cpk"),
            (c.cpm_ci, r[4], "Cpm"),
        ] {
            close(ci.0, want, &format!("{name} {what} bound"));
            assert!(ci.1.is_nan(), "{name} {what}: no upper end");
        }
    }
}

#[test]
fn one_sided_bounds_need_a_level_above_one_half() {
    let x = [10.0, 12.0, 11.0, 13.0, 12.0, 14.0];
    let opts = CapOptions { confidence: 0.5, one_sided: true, ..Default::default() };
    assert!(capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::Normal, opts).is_err());
}

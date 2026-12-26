//! Process Capability with subgroups of unequal sizes (T587) against numpy and scipy, made by
//! `tools/capability-groups-ref.py` (none of these numbers come from Origin). To 1e-9.

#[path = "../fixtures/capability_groups_reference.rs"]
mod fixtures;

use argos_calc::capability::{CapModel, CapOptions, WithinSigma, capability_grouped};

#[test]
fn unequal_subgroups_match_numpy() {
    for (method, level, r) in fixtures::CASES {
        let within = [WithinSigma::Ranges, WithinSigma::Pooled, WithinSigma::Sbar][*method as usize];
        let opts = CapOptions { confidence: *level, within, ..Default::default() };
        let c =
            capability_grouped(fixtures::X, Some(9.0), Some(11.2), fixtures::SIZES, CapModel::Normal, opts).unwrap();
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
            assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "method {method} {what}: {got} vs {want}");
        }
    }
}

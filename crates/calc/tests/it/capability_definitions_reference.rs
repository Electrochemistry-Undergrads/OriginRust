//! Process capability by OriginLab's published formulas (T775) against numpy and scipy, made by
//! `tools/capability-definitions-ref.py` (none of these numbers come from Origin). To 1e-9, or 1e-7 where a fitted
//! parameter goes into the number.

#[path = "../fixtures/capability_definitions_reference.rs"]
mod fixtures;

use argos_calc::capability::{
    Bench, CapModel, CapOptions, Capability, CapabilityError, NonnormalMethod, WithinSigma, c4_successive,
    capability_grouped, capability_with, subgroup_sd, successive_sd,
};

fn close(a: f64, b: f64, tol: f64, what: &str) {
    if b.is_nan() {
        assert!(a.is_nan(), "{what}: {a} vs NaN");
    } else {
        // Parts per million may be tiny: 1e-6 of a part is nothing.
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} vs {b}");
    }
}

fn bench_values(name: &str, b: &Bench) -> Vec<(String, f64)> {
    [
        ("Z.LSL", b.z_lsl),
        ("Z.USL", b.z_usl),
        ("Z.Bench", b.z_bench),
        ("Z.Bench lower", b.z_bench_ci.0),
        ("Z.Bench upper", b.z_bench_ci.1),
        ("PPM below lower", b.below_ci.0),
        ("PPM below upper", b.below_ci.1),
        ("PPM above lower", b.above_ci.0),
        ("PPM above upper", b.above_ci.1),
        ("PPM total lower", b.total_ci.0),
        ("PPM total upper", b.total_ci.1),
    ]
    .map(|(what, v)| (format!("{name} {what}"), v))
    .to_vec()
}

/// Every number of a result in the order of the script.
fn values(c: &Capability) -> Vec<(String, f64)> {
    let mut out: Vec<(String, f64)> = [
        ("mean", c.mean),
        ("sd overall", c.sd_overall),
        ("sd within", c.sd_within),
        ("sd between", c.sd_between),
        ("sd potential", c.sd_potential),
        ("within df", c.within_df),
        ("Cp", c.cp),
        ("CPL", c.cpl),
        ("CPU", c.cpu),
        ("Cpk", c.cpk),
        ("CCpk", c.ccpk),
        ("Pp", c.pp),
        ("PPL", c.ppl),
        ("PPU", c.ppu),
        ("Ppk", c.ppk),
        ("Cpm", c.cpm),
        ("Cp lower", c.cp_ci.0),
        ("Cp upper", c.cp_ci.1),
        ("Cpk lower", c.cpk_ci.0),
        ("Cpk upper", c.cpk_ci.1),
        ("Pp lower", c.pp_ci.0),
        ("Pp upper", c.pp_ci.1),
        ("Ppk lower", c.ppk_ci.0),
        ("Ppk upper", c.ppk_ci.1),
        ("Cpm lower", c.cpm_ci.0),
        ("Cpm upper", c.cpm_ci.1),
        ("p of the target", c.p_target),
        ("PPM below within", c.expected_within.below),
        ("PPM above within", c.expected_within.above),
        ("PPM within", c.expected_within.total),
        ("PPM below overall", c.expected_overall.below),
        ("PPM above overall", c.expected_overall.above),
        ("PPM overall", c.expected_overall.total),
    ]
    .map(|(what, v)| (what.to_string(), v))
    .to_vec();
    out.extend(bench_values("within", &c.bench_within));
    out.extend(bench_values("overall", &c.bench_overall));
    out
}

fn compare(name: &str, c: &Capability, want: &[f64], tol: f64) {
    let got = values(c);
    assert_eq!(got.len(), want.len());
    for ((what, a), b) in got.iter().zip(want) {
        close(*a, *b, tol, &format!("{name}: {what}"));
    }
}

#[test]
fn the_normal_model_with_every_option_matches_scipy() {
    for (name, x, (lsl, usl), sizes, options, r) in fixtures::normal_cases() {
        let c = capability_grouped(x, lsl, usl, sizes, CapModel::Normal, options).unwrap();
        compare(name, &c, r, 1e-9);
    }
}

#[test]
fn box_cox_matches_scipy() {
    for (name, (lsl, usl), sizes, given, round_lambda, target, lambda, r) in fixtures::BOXCOX {
        let x = fixtures::C;
        let o = CapOptions { lambda: *given, round_lambda: *round_lambda, target: *target, ..Default::default() };
        let c = capability_grouped(x, *lsl, *usl, sizes, CapModel::BoxCox, o).unwrap();
        // The deviation is flat at its least value, so that a search finds the lambda to about 1e-7.
        close(c.lambda, *lambda, 1e-6, &format!("{name}: lambda"));
        let at = CapOptions { lambda: Some(*lambda), ..o };
        let c = capability_grouped(x, *lsl, *usl, sizes, CapModel::BoxCox, at).unwrap();
        compare(name, &c, r, 1e-8);
    }
}

#[test]
fn lognormal_and_weibull_by_both_methods_match_scipy() {
    for (weibull, (lsl, usl), iso, r) in fixtures::NONNORMAL {
        let model = if *weibull { CapModel::Weibull } else { CapModel::Lognormal };
        let nonnormal = if *iso { NonnormalMethod::Iso } else { NonnormalMethod::ZScore };
        let o = CapOptions { nonnormal, ..Default::default() };
        let c = capability_with(fixtures::C, *lsl, *usl, 1, model, o).unwrap();
        let (e, b) = (c.expected_overall, c.bench_overall);
        let got = [
            c.params[0],
            c.params[1],
            c.pp,
            c.ppl,
            c.ppu,
            c.ppk,
            e.below,
            e.above,
            e.total,
            b.z_lsl,
            b.z_usl,
            b.z_bench,
        ];
        assert_eq!(got.len(), r.len());
        for (i, (a, b)) in got.iter().zip(*r).enumerate() {
            close(*a, *b, 1e-7, &format!("{model:?} {lsl:?} {usl:?} {nonnormal:?}: value {i}"));
        }
        assert!(c.cpk.is_nan() && c.sd_within.is_nan() && c.bench_within.z_bench.is_nan());
    }
}

#[test]
fn the_constants_match_their_integrals() {
    for (n, want) in fixtures::C4_SUCCESSIVE {
        close(c4_successive(*n), *want, 1e-12, &format!("c4' of {n}"));
    }
    for (i, (d2, d3, d4)) in fixtures::RANGE_CONSTANTS.iter().enumerate() {
        let m = i + 2;
        // One range of 1 over m values.
        let mut x = vec![0.0; m];
        x[m - 1] = 1.0;
        let one = |how| 1.0 / successive_sd(&x, how, m, true).unwrap().0;
        close(one(WithinSigma::Ranges), *d2, 1e-12, &format!("d2 of {m}"));
        close(one(WithinSigma::MedianRange), *d4, 1e-12, &format!("d4 of {m}"));
        // With a subgroup of two equal values only the weight (d2 / d3)^2 is left.
        x.extend([5.0, 5.0]);
        let (f, g) = ((d2 / d3).powi(2), (1.128f64 / 0.8525).powi(2));
        let got = subgroup_sd(&x, &[m, 2], WithinSigma::Ranges, true).unwrap().0;
        close(got, f / d2 / (f + g), 1e-12, &format!("d3 of {m}"));
    }
}

#[test]
fn choices_that_do_not_go_together_are_refused() {
    let x = [1.0, 2.0, 1.5, 1.7];
    let at = |subgroup, o| capability_with(&x, Some(0.0), Some(3.0), subgroup, CapModel::Normal, o).unwrap_err();
    let with = |within| CapOptions { within, ..Default::default() };
    assert_eq!(at(1, with(WithinSigma::Pooled)), CapabilityError::PooledNeedsSubgroups);
    assert_eq!(at(1, with(WithinSigma::Sbar)), CapabilityError::PooledNeedsSubgroups);
    assert_eq!(at(2, with(WithinSigma::Mssd)), CapabilityError::NeedsSingleValues);
    let half = CapOptions { confidence: 0.5, one_sided: true, ..Default::default() };
    assert_eq!(at(1, half), CapabilityError::BadConfidence);
}

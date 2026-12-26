//! Johnson transformations and capability on their scale against numpy and scipy, made by
//! `tools/capability-johnson-ref.py` (T461; none of these numbers come from Origin). The chosen family and `z` exactly,
//! the parameters, the Anderson-Darling p-value and the overall indices to 1e-7 (statrs' and scipy's normal distribution
//! functions differ in the last digits, which moves the quantile positions a little), the within deviation to 1e-6
//! (Argos's six-decimal d2 table).

#[path = "../fixtures/capability_johnson_reference.rs"]
mod fixtures;

use argos_calc::capability::{CapModel, capability, johnson_fit};

fn close(a: f64, b: f64, tol: f64, what: &str) {
    if b.is_nan() {
        assert!(a.is_nan(), "{what}: {a} vs NaN");
    } else {
        assert!((a - b).abs() <= tol * b.abs().max(1.0), "{what}: {a} vs {b}");
    }
}

#[test]
fn johnson_capability_matches_numpy_and_scipy() {
    for (name, x, lsl, usl, family, f, r) in fixtures::CASES {
        let fit = johnson_fit(x).unwrap();
        assert_eq!(fit.family.name(), *family, "{name}");
        close(fit.z, f[0], 1e-12, &format!("{name} z"));
        for (got, want, what) in [
            (fit.gamma, f[1], "gamma"),
            (fit.eta, f[2], "eta"),
            (fit.epsilon, f[3], "epsilon"),
            (fit.lambda, f[4], "lambda"),
        ] {
            close(got, want, 1e-7, &format!("{name} {what}"));
        }
        close(fit.ad_p, f[5], 1e-7, &format!("{name} AD p"));
        let c = capability(x, *lsl, *usl, 1, CapModel::Johnson).unwrap();
        for (got, want, what) in [(c.pp, r[0], "Pp"), (c.ppl, r[1], "PPL"), (c.ppu, r[2], "PPU"), (c.ppk, r[3], "Ppk")]
        {
            close(got, want, 1e-7, &format!("{name} {what}"));
        }
        close(c.sd_within, r[4], 1e-6, &format!("{name} sd within"));
    }
}

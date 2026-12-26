//! ROUT (T535) against numpy and scipy, made by `tools/rout-ref.py` (none of these numbers come from Origin): the
//! robust fit and its RSDR to 1e-6 relative, the same outliers, the final least-squares parameters to 1e-6.

#[path = "../fixtures/rout_reference.rs"]
mod fixtures;

use argos_fit::nlsf::{FitFunction, FitOptions};
use argos_fit::rout::rout;

fn close(a: f64, b: f64, what: &str) {
    assert!((a - b).abs() <= 1e-6 * b.abs().max(1.0), "{what}: {a} vs {b}");
}

#[test]
fn rout_matches_scipy() {
    for c in fixtures::CASES {
        let mut func = if c.model == "doseresp" {
            FitFunction::from_formula(
                "doseresp",
                "A1 + (A2 - A1)/(1 + 10^((LOGx0 - x)*p))",
                &["A1", "A2", "LOGx0", "p"],
            )
            .unwrap()
        } else {
            FitFunction::from_formula("line", "a + b*x", &["a", "b"]).unwrap()
        };
        for (p, v) in func.params.iter_mut().zip(c.start) {
            p.initial = *v;
        }
        let opts = FitOptions { tolerance: 1e-15, max_iterations: 2000, ..Default::default() };
        let (report, info) = rout(&func, c.x, c.y, &opts, c.q).unwrap();
        assert_eq!(info.outliers, c.outliers, "{}", c.name);
        close(info.rsdr, c.rsdr, &format!("{} RSDR", c.name));
        for (a, b) in info.robust_params.iter().zip(c.robust) {
            close(*a, *b, &format!("{} robust", c.name));
        }
        for (p, b) in report.params.iter().zip(c.final_params) {
            close(p.value, *b, &format!("{} final {}", c.name, p.name));
        }
    }
}

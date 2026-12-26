//! Origin's "one iteration at a time" paths: pressed one by one, the damping (lambda) is carried from
//! one press to the next, and it restarts when a parameter is written in between
//! (`docs/spec/fitting.md` section 3).

use argos_fit::library;
use argos_fit::nlsf::{FitOptions, fit};
use argos_fit::report::FitReport;
use serde_json::Value;

/// Origin's printed numbers have 15 digits and our engine takes the same steps; 1e-9 leaves room
/// for the last digits of the derivatives. A restarted lambda differs from a carried one by 1e-4
/// or more in these cases.
const TOLERANCE: f64 = 1e-9;

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap()).collect()
}

/// One press from `values` with the damping `lambda`.
fn press(c: &Value, values: &[f64], lambda: Option<f64>) -> FitReport {
    let mut f = library::get(c["function"].as_str().unwrap()).unwrap();
    f.init = None;
    let names: Vec<String> = f.params.iter().map(|p| p.name.clone()).collect();
    for (name, v) in names.iter().zip(values) {
        f = f.with_initial(name, *v);
    }
    let opts = FitOptions { max_iterations: 1, damping: lambda, ..FitOptions::default() };
    fit(&f, &numbers(&c["x"]), &numbers(&c["y"]), &opts).unwrap()
}

fn values(r: &FitReport) -> Vec<f64> {
    r.params.iter().map(|p| p.value).collect()
}

fn close(got: &[f64], want: &[f64], what: &str) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= TOLERANCE * w.abs().max(1.0), "{what}: {got:?} against {want:?}");
    }
}

#[test]
fn presses_carry_the_damping_and_an_edit_restarts_it() {
    let file: Value = serde_json::from_str(include_str!("../data/nlfit_iterations.json")).unwrap();
    for c in file["cases"].as_array().unwrap() {
        let name = c["name"].as_str().unwrap();
        // Origin's own starting values: Argos's automatic ones differ on data with two peaks.
        let mut now = numbers(&c["start"]);
        let mut lambda = None;
        let mut after_two = Vec::new();
        for (k, want) in c["presses"].as_array().unwrap().iter().enumerate() {
            let r = press(c, &now, lambda);
            (now, lambda) = (values(&r), r.damping);
            close(&now, &numbers(want), &format!("{name} press {}", k + 1));
            if k == 1 {
                after_two = now.clone();
            }
        }
        // A parameter written after press 2: press 3 starts at 1e-3 again, press 4 carries from there.
        let edited = c["after_two_then_edit"].as_array().unwrap();
        let third = press(c, &after_two, None);
        close(&values(&third), &numbers(&edited[0]), &format!("{name} press 3 after an edit"));
        let fourth = press(c, &values(&third), third.damping);
        close(&values(&fourth), &numbers(&edited[1]), &format!("{name} press 4 after an edit"));
    }
}

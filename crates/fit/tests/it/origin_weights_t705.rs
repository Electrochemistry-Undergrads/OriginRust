//! Instrumental weights with an error of 0 or below, against Origin 2016 (T705, `nlbegin iy:=(1,2,3) func:=Line
//! weight:=ins; nlfit`, scratch run `re-workspace/scratch/t705`). Tolerance 1e-7 relative, as the other Origin fit tests (Origin stops its iteration a few digits short; values read
//! with 15 digits.

use argos_fit::library;
use argos_fit::nlsf::{FitOptions, fit};
use argos_fit::report::Weighting;

const X: [f64; 8] = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
const Y: [f64; 8] = [2.1, 3.9, 6.3, 7.8, 10.4, 11.9, 14.2, 15.8];

fn errors(fourth: f64) -> Vec<f64> {
    vec![0.2, 0.3, 0.25, fourth, 0.2, 0.3, 0.35, 0.25]
}

fn close(what: &str, got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-7 * want.abs().max(1.0), "{what}: {got} against Origin's {want}");
}

#[test]
fn a_negative_error_weighs_as_its_size_and_an_error_of_zero_stops_the_fit() {
    let line = library::get("Line").unwrap();
    let run = |fourth: f64| {
        let opts = FitOptions { weighting: Weighting::Instrumental(errors(fourth)), ..FitOptions::default() };
        fit(&line, &X, &Y, &opts)
    };
    // Origin gave the same fit for -0.4 and 0.4: A, B, their errors, dof 6 and the reduced chi-square.
    for fourth in [-0.4, 0.4] {
        let r = run(fourth).unwrap();
        close("A", r.params[0].value, 0.18051056598212);
        close("B", r.params[1].value, 1.98158160271781);
        close("A error", r.params[0].std_error, 0.179254923122113);
        close("B error", r.params[1].std_error, 0.0371476739851508);
        assert_eq!((r.stats.n_points, r.stats.dof), (8, 6));
        close("reduced chi-square", r.stats.reduced_chi_sqr, 0.9384967046454644);
    }
    // With an error of 0 Origin's fit does not run; Argos refuses it with the reason.
    let err = run(0.0).unwrap_err().to_string();
    assert!(err.contains("error of 0"), "{err}");
    // A 0 error on a row that does not take part (its y is missing, as for a masked row) is no reason to stop.
    let mut y = Y;
    y[3] = f64::NAN;
    let opts = FitOptions { weighting: Weighting::Instrumental(errors(0.0)), ..FitOptions::default() };
    assert_eq!(fit(&line, &X, &y, &opts).unwrap().stats.n_points, 7);
    // A missing error leaves the point out (Argos's choice), the same fit as without the fourth row in Origin.
    let r = run(f64::NAN).unwrap();
    assert_eq!((r.stats.n_points, r.stats.dof), (7, 5));
    close("A without the row", r.params[0].value, 0.199945293756368);
    close("B without the row", r.params[1].value, 1.98101712744119);
    close("reduced chi-square without the row", r.stats.reduced_chi_sqr, 1.001921775661484);
}

//! A project with the outputs of the Continuous Wavelet window (T803) can always be opened again: JSON has no NaN
//! and no infinity, so a matrix range that is not finite would be written as `null` and refused on opening.

use argos_core::analysis::{CwtSpec, CwtWavelet, Request, RowRange, Tool};
use argos_core::cwt_outputs::CwtOutputs;
use argos_core::{ColumnData, Designation, Project};
use argos_io::project_file::{load, save};

const NAN: f64 = f64::NAN;

/// Runs Continuous Wavelet with both outputs on `x`, `signal` and `scales`, saves the project, opens it and compares.
/// Returns the project and the X range of its matrix.
fn run_and_reopen(tag: &str, x: Vec<f64>, signal: Vec<f64>, scales: &[f64]) -> (Project, (f64, f64)) {
    let mut p = Project::new();
    let book = p.add_workbook("cwt");
    p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(signal)).unwrap();
    let s = p.add_column(book, 0, Designation::Y, ColumnData::numeric(scales.to_vec())).unwrap();
    let outputs = CwtOutputs { pseudo_frequency: true, coefficient_matrix: true };
    let tool = Tool::ContinuousWavelet(CwtSpec { scales: s, wavelet: CwtWavelet::Morlet, param: 5.0, outputs });
    p.analyze(&Request { columns: vec![y], rows: RowRange::All, tool }).unwrap();
    let path = std::env::temp_dir().join(format!("argos-cwt-outputs-{tag}-{}.argos", std::process::id()));
    save(&p, &path).unwrap();
    let back = load(&path);
    std::fs::remove_file(&path).unwrap();
    let back = back.unwrap_or_else(|e| panic!("{tag}: {e}"));
    assert!(back == p, "{tag}: the opened project is the saved one");
    let m = &back.matrix_books().next().unwrap().sheets[0];
    let range = (m.x_from, m.x_to);
    (back, range)
}

fn signal(n: usize) -> Vec<f64> {
    (0..n).map(|i| (i as f64 * 0.4).sin()).collect()
}

#[test]
fn a_blank_x_in_the_first_or_last_row_gives_a_project_that_opens_again() {
    let x = |blank: &[usize]| -> Vec<f64> {
        (0..32).map(|i| if blank.contains(&i) { NAN } else { 10.0 + 0.5 * i as f64 }).collect()
    };
    for (tag, blank) in [("first", &[0][..]), ("last", &[31]), ("both", &[0, 1, 31])] {
        let (_, range) = run_and_reopen(tag, x(blank), signal(32), &[1.0, 2.0, 4.0]);
        assert_eq!(range, (10.0, 25.5), "{tag}");
    }
}

#[test]
fn numbers_at_the_ends_of_the_range_of_a_double_still_give_a_project_that_opens_again() {
    // Steps of 1e307 (scale times step is beyond the largest number, Fa is 0) and of 1e-320 (Fa is infinite).
    let wide: Vec<f64> = (0..16).map(|i| 1e307 * i as f64).collect();
    run_and_reopen("wide", wide, signal(16), &[1.0, 9999.0]);
    let tiny: Vec<f64> = (0..16).map(|i| 1e-320 * i as f64).collect();
    run_and_reopen("tiny", tiny, signal(16), &[1.0, 9999.0]);
    // A signal so large that its coefficients overflow, and one whose coefficients are all 0.
    let large: Vec<f64> = (0..16).map(|i| if i % 2 == 0 { 1.7e308 } else { -1.7e308 }).collect();
    let rows = |v: Vec<f64>| run_and_reopen("signal", (0..16).map(f64::from).collect(), v, &[4.0, 4.0]).1;
    assert_eq!(rows(large), (0.0, 15.0));
    assert_eq!(rows(vec![0.0; 16]), (0.0, 15.0));
}

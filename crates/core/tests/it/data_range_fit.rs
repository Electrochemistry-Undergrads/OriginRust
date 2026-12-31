//! Curve fits read only the rows inside a column's data range (Set As Begin / Set As End, T87; workbook-model 13f):
//! the rows outside it are left out of the fit, its statistics, its fitted and residual columns.

use argos_core::analysis::RowRange;
use argos_core::data_range::RangeEnd;
use argos_core::fitting::{FitModel, FitRequest, ImplicitRequest, MultiRegRequest};
use argos_core::{ColumnData, ColumnId, Designation, Project, WindowId};

/// x = 1..6 and y = 2x + 1, except that the first and the last y are far off.
fn project(off_the_line: bool) -> (Project, WindowId, ColumnId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("fit");
    let x = p.add_column(book, 0, Designation::X, ColumnData::numeric((1..=6).map(f64::from).collect())).unwrap();
    let mut y: Vec<f64> = (1..=6).map(|v| 2.0 * f64::from(v) + 1.0).collect();
    if off_the_line {
        y[0] = 100.0;
        y[5] = -50.0;
    }
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    (p, book, x, y)
}

fn value(params: &[argos_fit::Parameter], name: &str) -> f64 {
    params.iter().find(|q| q.name == name).unwrap().value
}

/// The data range of rows 1 to 4 (0-based, both included), as Set As Begin and Set As End give it.
fn set_range(p: &mut Project, column: ColumnId) {
    p.set_data_range_end(&[column], RangeEnd::Begin, 1).unwrap();
    p.set_data_range_end(&[column], RangeEnd::End, 4).unwrap();
}

#[test]
fn a_linear_fit_uses_only_the_rows_inside_the_data_range() {
    let (mut p, _, _, y) = project(true);
    set_range(&mut p, y);
    let o = p.fit(&FitRequest::new(y, FitModel::Linear)).unwrap();
    assert!((value(&o.report.params, "Slope") - 2.0).abs() < 1e-12);
    assert!((value(&o.report.params, "Intercept") - 1.0).abs() < 1e-12);
    assert_eq!(o.report.stats.n_points, 4);
}

#[test]
fn a_fit_of_the_x_column_range_uses_the_same_rows() {
    let (mut p, _, x, y) = project(true);
    set_range(&mut p, x);
    let o = p.fit(&FitRequest::new(y, FitModel::Linear)).unwrap();
    assert!((value(&o.report.params, "Slope") - 2.0).abs() < 1e-12);
    assert!((value(&o.report.params, "Intercept") - 1.0).abs() < 1e-12);
    assert_eq!(o.report.stats.n_points, 4);
}

#[test]
fn a_multiple_regression_uses_only_the_rows_inside_the_data_range() {
    let (mut p, _, x, y) = project(true);
    set_range(&mut p, y);
    let o = p.fit_multiple_regression(&MultiRegRequest::new(y, vec![x])).unwrap();
    // The intercept, then the slope of the one independent variable.
    assert_eq!(o.report.params.len(), 2);
    assert!((o.report.params[1].value - 2.0).abs() < 1e-12);
    assert!((value(&o.report.params, "Intercept") - 1.0).abs() < 1e-12);
    assert_eq!(o.report.stats.n_points, 4);
}

#[test]
fn rows_asked_for_outside_the_data_range_are_refused_without_a_new_sheet() {
    let (mut p, book, _, y) = project(true);
    set_range(&mut p, y);
    let sheets = p.workbook(book).unwrap().sheets.len();
    let mut r = FitRequest::new(y, FitModel::Linear);
    r.rows = RowRange::Rows(1, 1);
    let err = p.fit(&r).unwrap_err().to_string();
    assert!(err.contains("Set As Begin / Set As End") && err.contains("no row"), "{err}");
    assert_eq!(p.workbook(book).unwrap().sheets.len(), sheets);
}

#[test]
fn without_a_range_the_fit_uses_every_row() {
    let (mut p, _, _, y) = project(true);
    let o = p.fit(&FitRequest::new(y, FitModel::Linear)).unwrap();
    // Least squares over all six points, worked out here from the sums.
    let xs: Vec<f64> = (1..=6).map(f64::from).collect();
    let ys = [100.0, 5.0, 7.0, 9.0, 11.0, -50.0];
    let n = xs.len() as f64;
    let (mx, my) = (xs.iter().sum::<f64>() / n, ys.iter().sum::<f64>() / n);
    let sxy: f64 = xs.iter().zip(&ys).map(|(x, y)| (x - mx) * (y - my)).sum();
    let sxx: f64 = xs.iter().map(|x| (x - mx).powi(2)).sum();
    let slope = sxy / sxx;
    assert!((value(&o.report.params, "Slope") - slope).abs() < 1e-9);
    assert!((value(&o.report.params, "Intercept") - (my - slope * mx)).abs() < 1e-9);
    assert_eq!(o.report.stats.n_points, 6);
}

/// x = 1, 2, 3, 10, 1, 2, 3 with y = 2x + 1 in the second pass only.
fn two_passes() -> (Project, WindowId, ColumnId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("fit");
    let x = vec![1.0, 2.0, 3.0, 10.0, 1.0, 2.0, 3.0];
    let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let y = vec![50.0, -7.0, 90.0, 0.0, 3.0, 5.0, 7.0];
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    (p, book, x, y)
}

#[test]
fn an_x_interval_is_looked_for_inside_the_data_range_where_x_repeats() {
    // The range of Y, then the range of X, begins at row 5.
    for of_x in [false, true] {
        let (mut p, _, x, y) = two_passes();
        p.set_data_range_end(&[if of_x { x } else { y }], RangeEnd::Begin, 4).unwrap();
        let mut r = FitRequest::new(y, FitModel::Linear);
        r.rows = RowRange::XBetween(0.0, 4.0);
        assert!(p.fit_data_stamp(&r).is_some());
        let o = p.fit(&r).unwrap();
        assert!((value(&o.report.params, "Slope") - 2.0).abs() < 1e-12);
        assert!((value(&o.report.params, "Intercept") - 1.0).abs() < 1e-12);
        assert_eq!(o.report.stats.n_points, 3);
    }
}

#[test]
fn an_x_interval_with_rows_outside_the_data_range_only_is_refused() {
    let (mut p, book, _, y) = two_passes();
    p.set_data_range_end(&[y], RangeEnd::Begin, 4).unwrap();
    let sheets = p.workbook(book).unwrap().sheets.len();
    let mut r = FitRequest::new(y, FitModel::Linear);
    r.rows = RowRange::XBetween(9.0, 11.0);
    let err = p.fit(&r).unwrap_err().to_string();
    assert!(err.contains("Set As Begin / Set As End") && err.contains("no row"), "{err}");
    assert_eq!(p.workbook(book).unwrap().sheets.len(), sheets);
}

#[test]
fn an_implicit_fit_looks_for_its_x_interval_inside_the_data_range() {
    // The first pass is no circle; the second, inside the range of Y, is the circle of radius 5 about zero.
    let mut p = Project::new();
    let book = p.add_workbook("circle");
    let x = vec![3.0, 4.0, 5.0, 100.0, 3.0, 4.0, 5.0, 4.0, 3.0];
    let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let y = vec![40.0, -9.0, 70.0, 0.0, 4.0, 3.0, 0.0, -3.0, -4.0];
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    p.set_data_range_end(&[y], RangeEnd::Begin, 4).unwrap();
    let mut r = ImplicitRequest::new(x, y, "Circle");
    r.rows = RowRange::XBetween(0.0, 6.0);
    let o = p.fit_implicit(&r).unwrap();
    assert!(o.report.params.iter().any(|q| (q.value - 5.0).abs() < 1e-9), "{:?}", o.report.params);
}

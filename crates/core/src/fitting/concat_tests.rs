//! Tests of the concatenated fit (T836): several Y columns of one sheet fitted as one data set.
//!
//! The reference numbers are from an independent program (statsmodels and scipy, run outside Argos) for the three
//! examples of `docs/tasks/T836-concatenate-fit.md`; they are not Argos output.

use super::*;
use crate::history::Document;
use crate::worksheet::Worksheet;

fn close(actual: f64, expected: f64, rel: f64) {
    let scale = expected.abs().max(1e-300);
    assert!((actual - expected).abs() <= rel * scale, "{actual} is not {expected} (relative tolerance {rel})");
}

fn numbers(values: &[f64]) -> ColumnData {
    ColumnData::numeric(values.to_vec())
}

/// Example 1 (linear, no weights): X = 1..5 shared by two Y columns of one sheet.
fn example1() -> (Project, WindowId, ColumnId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("concat");
    p.add_column(book, 0, Designation::X, numbers(&[1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
    let a = p.add_column(book, 0, Designation::Y, numbers(&[2.1, 3.9, 6.2, 7.8, 10.1])).unwrap();
    let b = p.add_column(book, 0, Designation::Y, numbers(&[2.4, 4.3, 5.9, 8.4, 9.8])).unwrap();
    (p, book, a, b)
}

/// Example 2 (polynomial order 2, instrumental weights): one sheet X Y Yerr X Y Yerr with different lengths.
fn example2() -> (Project, WindowId, ColumnId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("poly");
    p.add_column(book, 0, Designation::X, numbers(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
    let a = p.add_column(book, 0, Designation::Y, numbers(&[1.2, 2.8, 7.1, 12.9, 21.2, 30.8])).unwrap();
    p.add_column(book, 0, Designation::YError, numbers(&[0.2, 0.3, 0.4, 0.5, 0.6, 0.8])).unwrap();
    p.add_column(book, 0, Designation::X, numbers(&[0.5, 1.5, 2.5, 3.5, 4.5])).unwrap();
    let b = p.add_column(book, 0, Designation::Y, numbers(&[1.9, 4.4, 9.6, 17.1, 25.7])).unwrap();
    p.add_column(book, 0, Designation::YError, numbers(&[0.3, 0.3, 0.5, 0.7, 0.9])).unwrap();
    (p, book, a, b)
}

/// Example 3 (ExpDec1, no weights): two columns with their own X columns.
fn example3() -> (Project, WindowId, ColumnId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("decay");
    p.add_column(book, 0, Designation::X, numbers(&(0..10).map(f64::from).collect::<Vec<_>>())).unwrap();
    let a =
        p.add_column(book, 0, Designation::Y, numbers(&[12.1, 8.3, 5.9, 4.4, 3.2, 2.7, 2.0, 1.8, 1.5, 1.45])).unwrap();
    p.add_column(book, 0, Designation::X, numbers(&[0.5, 1.5, 2.5, 3.5, 4.5, 6.5, 8.5])).unwrap();
    let b = p.add_column(book, 0, Designation::Y, numbers(&[10.2, 6.8, 5.2, 3.6, 3.1, 2.1, 1.6])).unwrap();
    (p, book, a, b)
}

fn linear(y: ColumnId) -> FitRequest {
    FitRequest::new(y, FitModel::Linear)
}

fn param(out: &FitOutcome, name: &str) -> argos_fit::Parameter {
    out.report.param(name).unwrap_or_else(|| panic!("no parameter {name}")).clone()
}

fn sheet_names(p: &Project, book: WindowId) -> Vec<String> {
    p.workbook(book).unwrap().sheets.iter().map(|s| s.name.clone()).collect()
}

#[test]
fn example1_linear_concatenated_matches_the_reference_numbers() {
    let (mut p, _, a, b) = example1();
    let out = p.fit_concatenated(&[linear(a), linear(b)]).unwrap();
    // Reference (statsmodels OLS on the ten stacked points). Not Origin output.
    close(param(&out, "Intercept").value, 0.27, 1e-8);
    close(param(&out, "Intercept").std_error, 0.1693184869, 1e-8);
    close(param(&out, "Intercept").t_value, 1.594627999, 1e-8);
    close(param(&out, "Intercept").prob_t, 0.1494615976, 1e-8);
    close(param(&out, "Intercept").lcl, -0.1204491309, 1e-8);
    close(param(&out, "Intercept").ucl, 0.6604491309, 1e-8);
    close(param(&out, "Slope").value, 1.94, 1e-8);
    close(param(&out, "Slope").std_error, 0.05105144464, 1e-8);
    close(param(&out, "Slope").t_value, 38.00088349, 1e-8);
    close(param(&out, "Slope").prob_t, 2.524820756e-10, 1e-7);
    close(param(&out, "Slope").lcl, 1.822275158, 1e-8);
    close(param(&out, "Slope").ucl, 2.057724842, 1e-8);
    let s = &out.report.stats;
    assert_eq!(s.n_points, 10);
    assert_eq!(s.dof, 8);
    close(s.rss, 0.417, 1e-9);
    close(s.reduced_chi_sqr, 0.052125, 1e-9);
    close(s.r_squared, 0.9944906129, 1e-8);
    close(s.adj_r_squared, 0.9938019395, 1e-8);
    let a_tab = out.report.anova.as_ref().expect("a linear fit has an ANOVA table");
    close(a_tab.model_ss, 75.272, 1e-9);
    close(a_tab.total_ss, 75.689, 1e-9);
    close(a_tab.f_value, 1444.067146, 1e-8);
    close(a_tab.prob_f, 2.524820756e-10, 1e-7);
}

#[test]
fn example1_is_not_the_two_separate_fits() {
    // The separate fits give intercept 0.05 and 0.49 (slopes 1.99 and 1.89): a joined fit must not match them.
    let (mut p, _, a, b) = example1();
    let joined = p.fit_concatenated(&[linear(a), linear(b)]).unwrap();
    let alone = p.fit(&linear(a)).unwrap();
    assert!((param(&joined, "Intercept").value - param(&alone, "Intercept").value).abs() > 0.1);
}

#[test]
fn example1_lack_of_fit_uses_the_replicate_x_values_of_both_columns() {
    let (mut p, _, a, b) = example1();
    let mut req = linear(a);
    req.residuals.lack_of_fit = true;
    let mut req2 = linear(b);
    req2.residuals.lack_of_fit = true;
    let out = p.fit_concatenated(&[req, req2]).unwrap();
    let lof = out.residuals.as_ref().and_then(|r| r.lack_of_fit).expect("the lack-of-fit test was asked for");
    // Reference: pure error from the five repeated X values, lack of fit from the means (not Origin output).
    assert_eq!((lof.lack_df, lof.pure_df), (3, 5));
    close(lof.lack_ss, 0.022, 1e-9);
    close(lof.pure_ss, 0.395, 1e-9);
    close(lof.f_value, 0.09282700422, 1e-8);
    close(lof.prob_f, 0.9607908614, 1e-8);
}

#[test]
fn example1_residuals_and_fitted_values_sit_beside_each_column() {
    let (mut p, book, a, b) = example1();
    p.fit_concatenated(&[linear(a), linear(b)]).unwrap();
    let ws = &p.workbook(book).unwrap().sheets[0];
    let names: Vec<String> = ws.columns.iter().map(|c| c.display_name().to_string()).collect();
    // Columns: X (A), Y (B), its fitted and residual columns, Y (C), its fitted and residual columns.
    assert_eq!(names, ["A", "B", "Fitted B", "Residual of B", "C", "Fitted C", "Residual of C"], "{names:?}");
    let res = |label: &str| ws.columns.iter().find(|c| c.display_name() == label).unwrap().numeric().unwrap().to_vec();
    let r_a = res("Residual of B");
    let r_b = res("Residual of C");
    let expect_a = [-0.11, -0.25, 0.11, -0.23, 0.13];
    let expect_b = [0.19, 0.15, -0.19, 0.37, -0.17];
    for i in 0..5 {
        close(r_a[i], expect_a[i], 1e-8);
        close(r_b[i], expect_b[i], 1e-8);
    }
}

#[test]
fn example2_polynomial_with_instrumental_weights_and_two_x_columns() {
    let (mut p, _, a, b) = example2();
    let weighted = |y| FitRequest {
        weighting: FitWeighting::Instrumental,
        ..FitRequest::new(y, FitModel::Polynomial { order: 2 })
    };
    let out = p.fit_concatenated(&[weighted(a), weighted(b)]).unwrap();
    close(param(&out, "Intercept").value, 1.17334509, 1e-7);
    close(param(&out, "Intercept").std_error, 0.09561193132, 1e-7);
    close(param(&out, "B1").value, 0.7157881776, 1e-7);
    close(param(&out, "B1").std_error, 0.1290784302, 1e-7);
    close(param(&out, "B2").value, 1.059755045, 1e-7);
    close(param(&out, "B2").std_error, 0.03117121779, 1e-7);
    let s = &out.report.stats;
    assert_eq!((s.n_points, s.dof), (11, 8));
    close(s.reduced_chi_sqr, 0.281327042, 1e-7);
    close(s.r_squared, 0.9993506826, 1e-7);
    close(s.adj_r_squared, 0.9991883532, 1e-7);
    close(s.rss, 2.250616336, 1e-7);
    let a_tab = out.report.anova.as_ref().unwrap();
    close(a_tab.f_value, 6156.315273, 1e-7);
    close(a_tab.prob_f, 1.777576127e-13, 1e-6);
}

#[test]
fn example2_fitted_values_are_placed_by_row_in_each_column() {
    let (mut p, book, a, b) = example2();
    let weighted = |y| FitRequest {
        weighting: FitWeighting::Instrumental,
        ..FitRequest::new(y, FitModel::Polynomial { order: 2 })
    };
    p.fit_concatenated(&[weighted(a), weighted(b)]).unwrap();
    let ws = &p.workbook(book).unwrap().sheets[0];
    let fa = ws.columns.iter().find(|c| c.display_name() == "Fitted B").unwrap().numeric().unwrap().to_vec();
    let fb = ws.columns.iter().find(|c| c.display_name() == "Fitted E").unwrap().numeric().unwrap().to_vec();
    close(fa[1], 2.948888313, 1e-7);
    close(fb[0], 1.79617794, 1e-7);
    // Each column's fitted column has that column's rows: six for A, five for B.
    assert_eq!((fa.len(), fb.len()), (6, 5));
    assert!(fa.iter().all(|v| v.is_finite()) && fb.iter().all(|v| v.is_finite()));
}

#[test]
fn example3_nonlinear_expdec1_matches_the_reference_numbers() {
    let (mut p, _, a, b) = example3();
    let decay = |y| FitRequest::new(y, FitModel::BuiltIn("ExpDec1".into()));
    let out = p.fit_concatenated(&[decay(a), decay(b)]).unwrap();
    close(param(&out, "y0").value, 1.256793623, 1e-6);
    close(param(&out, "y0").std_error, 0.08364219978, 1e-6);
    close(param(&out, "A1").value, 10.84934921, 1e-6);
    close(param(&out, "A1").std_error, 0.1134972569, 1e-6);
    close(param(&out, "t1").value, 2.375781773, 1e-6);
    close(param(&out, "t1").std_error, 0.0652444164, 1e-6);
    let s = &out.report.stats;
    assert_eq!((s.n_points, s.dof), (17, 14));
    close(s.rss, 0.2539320929, 1e-6);
    close(s.reduced_chi_sqr, 0.01813800664, 1e-6);
    close(s.r_squared, 0.9984715289, 1e-6);
    close(s.adj_r_squared, 0.9982531759, 1e-6);
    close(param(&out, "y0").dependency, 0.8474930124, 1e-6);
    close(param(&out, "A1").dependency, 0.5141648466, 1e-6);
    close(param(&out, "t1").dependency, 0.8139525044, 1e-6);
}

#[test]
fn one_column_concatenated_is_the_same_as_a_single_fit() {
    let (mut p, _, a, _) = example1();
    let joined = p.fit_concatenated(&[linear(a)]).unwrap();
    let (mut q, _, a2, _) = example1();
    let single = q.fit(&linear(a2)).unwrap();
    // Parameters carry NaN for the dependency of a line, so compare their text.
    assert_eq!(format!("{:?}", joined.report.params), format!("{:?}", single.report.params));
    assert_eq!(format!("{:?}", joined.report.stats), format!("{:?}", single.report.stats));
    assert_eq!(joined.message, single.message);
    // The same sheets, with the same column names, in the same order.
    let layout = |p: &Project, book| {
        p.workbook(book)
            .unwrap()
            .sheets
            .iter()
            .map(|s| (s.name.clone(), s.columns.iter().map(|c| c.display_name().to_string()).collect::<Vec<_>>()))
            .collect::<Vec<_>>()
    };
    assert_eq!(layout(&p, joined.book), layout(&q, single.book));
    // The statistics sheet: the same Data and Rows, and the Rows note says all five rows.
    let text = |p: &Project, out: &FitOutcome| {
        p.workbook(out.book).unwrap().sheets[out.stats_sheet].columns[2].text().unwrap().to_vec()
    };
    assert_eq!(text(&p, &joined), text(&q, &single));
    assert!(text(&p, &joined).iter().any(|t| t == "all 5 rows"), "{:?}", text(&p, &joined));
}

#[test]
fn the_row_range_applies_to_each_column_alone() {
    let (mut p, _, a, b) = example1();
    let mut ra = linear(a);
    ra.rows = RowRange::Rows(2, 5);
    let mut rb = linear(b);
    rb.rows = RowRange::Rows(1, 4);
    let out = p.fit_concatenated(&[ra, rb]).unwrap();
    assert_eq!(out.report.stats.n_points, 8, "four rows of each column");
    assert_eq!(out.report.stats.dof, 6);
    let sheet = &p.workbook(out.book).unwrap().sheets[out.stats_sheet];
    let text = sheet.columns[2].text().unwrap().to_vec();
    // Each column has its own range; the note says which.
    assert_eq!(text[3], "B 2 to 5; C 1 to 4", "{text:?}");
}

#[test]
fn columns_of_two_sheets_are_refused_and_nothing_changes() {
    let (mut p, book, a, _) = example1();
    p.workbook_mut(book).unwrap().sheets.push(Worksheet::new("Second"));
    let other = p.add_column(book, 1, Designation::Y, numbers(&[2.4, 4.3, 5.9, 8.4, 9.8])).unwrap();
    let before = sheet_names(&p, book);
    let err = p.fit_concatenated(&[linear(a), linear(other)]).unwrap_err().to_string();
    assert!(err.contains("one sheet"), "{err}");
    assert_eq!(sheet_names(&p, book), before, "no sheet was added");
}

#[test]
fn rout_residual_columns_outliers_and_plots_are_refused_with_nothing_changed() {
    let (mut p, book, a, b) = example1();
    let before = sheet_names(&p, book);
    let mut rout = linear(a);
    rout.rout = Some(0.01);
    let e = p.fit_concatenated(&[rout, linear(b)]).unwrap_err().to_string();
    assert!(e.contains("ROUT"), "{e}");
    let mut cols = linear(a);
    cols.residuals.columns = vec![ResidualColumn::Standardized];
    let e = p.fit_concatenated(&[cols, linear(b)]).unwrap_err().to_string();
    assert!(e.contains("not available for a concatenated fit"), "{e}");
    let mut outl = linear(a);
    outl.residuals.outliers = true;
    let e = p.fit_concatenated(&[outl, linear(b)]).unwrap_err().to_string();
    assert!(e.contains("not available for a concatenated fit"), "{e}");
    let mut plots = linear(a);
    plots.residuals.plots = vec![ResidualPlot::Independent];
    let e = p.fit_concatenated(&[plots, linear(b)]).unwrap_err().to_string();
    assert!(e.contains("not available for a concatenated fit"), "{e}");
    assert_eq!(sheet_names(&p, book), before);
    assert!(p.workbook(book).unwrap().sheets[0].columns.iter().all(|c| !c.display_name().starts_with("Fitted")));
}

#[test]
fn empty_and_repeated_requests_are_errors_not_panics() {
    let (mut p, _, a, _) = example1();
    assert!(p.fit_concatenated(&[]).unwrap_err().to_string().contains("no column"));
    let e = p.fit_concatenated(&[linear(a), linear(a)]).unwrap_err().to_string();
    assert!(e.contains("listed twice"), "{e}");
    let other_model = FitRequest::new(a, FitModel::Polynomial { order: 2 });
    let e = p.fit_concatenated(&[linear(a), other_model]).unwrap_err().to_string();
    assert!(e.contains("same model"), "{e}");
}

#[test]
fn two_joined_points_give_the_exact_line_and_a_warning() {
    let mut p = Project::new();
    let book = p.add_workbook("tiny");
    p.add_column(book, 0, Designation::X, numbers(&[1.0, 2.0, 3.0, 4.0])).unwrap();
    // One valid point in each column: two points in all, the line through them, and no degree of freedom left.
    let a = p.add_column(book, 0, Designation::Y, numbers(&[f64::NAN, 2.0, f64::NAN, f64::NAN])).unwrap();
    let b = p.add_column(book, 0, Designation::Y, numbers(&[f64::NAN, f64::NAN, 3.0, f64::NAN])).unwrap();
    // The one expected result (T836): the fit succeeds, the line through (2, 2) and (3, 3) is exact, the standard
    // errors are undefined (NaN) and a warning says so. Nothing panics and no error is raised.
    let out = p.fit_concatenated(&[linear(a), linear(b)]).expect("two points make a fit with no degree of freedom");
    assert_eq!(out.report.stats.n_points, 2);
    assert_eq!(out.report.stats.dof, 0);
    close(param(&out, "Intercept").value, 0.0, 1e-12);
    close(param(&out, "Slope").value, 1.0, 1e-12);
    assert!(param(&out, "Slope").std_error.is_nan(), "the errors are undefined");
    assert!(
        out.report.warnings.iter().any(|w| w.contains("as many free parameters as points")),
        "{:?}",
        out.report.warnings
    );
}

#[test]
fn missing_values_are_left_out_of_the_joined_fit() {
    let (mut p, book, a, _) = example1();
    let b = p.add_column(book, 0, Designation::Y, numbers(&[2.4, f64::NAN, 5.9, 8.4, 9.8])).unwrap();
    let out = p.fit_concatenated(&[linear(a), linear(b)]).unwrap();
    assert_eq!(out.report.stats.n_points, 9);
    assert_eq!(out.report.stats.dof, 7);
}

#[test]
fn a_graph_of_both_columns_gets_one_curve_and_no_second_one() {
    let (mut p, book, a, b) = example1();
    let g = p.plot_columns(crate::template::Template::Scatter, &[a, b]).unwrap();
    let out = p.fit_concatenated(&[linear(a), linear(b)]).unwrap();
    assert_eq!(out.graphs, vec![g]);
    let graph = p.graph(g).unwrap();
    let curves = graph.layers[0].plots.iter().filter(|pl| pl.y == out.curve_y).count();
    assert_eq!(curves, 1, "one curve for the joined fit");
    assert_eq!(graph.layers[0].plots.iter().filter(|pl| pl.kind == PlotKind::Line).count(), 1);
    let _ = book;
}

#[test]
fn plot_fit_columns_draws_every_column_and_one_curve() {
    let (mut p, _, a, b) = example1();
    let out = p.fit_concatenated(&[linear(a), linear(b)]).unwrap();
    let g = p.plot_fit_columns(&out, &[a, b]).unwrap();
    let graph = p.graph(g).unwrap();
    let data = graph.layers[0].plots.iter().filter(|pl| pl.kind != PlotKind::Line).count();
    assert_eq!(data, 2, "one symbol plot per column");
    let curve = graph.layers[0].plots.iter().filter(|pl| pl.kind == PlotKind::Line).count();
    assert_eq!(curve, 1);
    // The curve differs in colour from every data set, not only from the first one.
    let color = |pl: &Plot| (pl.line.color.r, pl.line.color.g, pl.line.color.b);
    let curve_plot = graph.layers[0].plots.iter().find(|pl| pl.kind == PlotKind::Line).unwrap();
    for data in graph.layers[0].plots.iter().filter(|pl| pl.kind != PlotKind::Line) {
        assert!(
            color_distance(curve_plot.line.color, data.line.color) > 120,
            "curve {:?} is too close to a data set {:?}",
            color(curve_plot),
            color(data)
        );
    }
}

#[test]
fn one_undo_removes_the_whole_joined_fit() {
    let (p, book, a, b) = example1();
    let mut doc = Document::new(p);
    let before = sheet_names(doc.project(), book);
    let out = doc.apply("Concatenate fit", |p| p.fit_concatenated(&[linear(a), linear(b)])).unwrap();
    assert!(sheet_names(doc.project(), book).len() > before.len());
    assert!(out.param_sheet > 0);
    doc.undo().expect("one step to undo");
    assert_eq!(sheet_names(doc.project(), book), before);
    assert!(
        doc.project().workbook(book).unwrap().sheets[0].columns.iter().all(|c| !c.display_name().starts_with("Fitted"))
    );
}

#[test]
fn the_statistics_sheet_names_the_columns_and_the_joined_rows() {
    let (mut p, book, a, b) = example1();
    let out = p.fit_concatenated(&[linear(a), linear(b)]).unwrap();
    let ws = &p.workbook(book).unwrap().sheets[out.stats_sheet];
    let quantity = ws.columns[0].text().unwrap().to_vec();
    let text = ws.columns[2].text().unwrap().to_vec();
    let row = |name: &str| quantity.iter().position(|q| q == name).unwrap_or_else(|| panic!("no row {name}"));
    assert_eq!(text[row("Data")], "B; C", "the column labels joined");
    assert_eq!(text[row("Rows")], "all rows of each column");
    assert_eq!(text[row("Multiple datasets")], "Concatenate Fit");
    let curve = &p.workbook(book).unwrap().sheets[out.curve_sheet];
    assert_eq!(curve.columns[1].display_name(), "Fit of B, C");
}

/// Two data sets with their own X-error and Y-error columns (T836): X(A) Y(B) Yerr(C) Xerr(D), X(E) Y(F) Yerr(G)
/// Xerr(H). The first set is the York sheet of the straight-line tests, the second another small set.
fn xerr_sheet() -> (Project, WindowId, ColumnId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("xerr");
    let wx1 = [1000.0, 1000.0, 500.0, 800.0, 200.0, 80.0, 60.0, 20.0, 1.8, 1.0];
    let wy1 = [1.0, 1.8, 4.0, 8.0, 20.0, 20.0, 70.0, 70.0, 100.0, 500.0];
    let error = |w: &[f64]| w.iter().map(|w| 1.0 / w.sqrt()).collect::<Vec<f64>>();
    p.add_column(book, 0, Designation::X, numbers(&[0.0, 0.9, 1.8, 2.6, 3.3, 4.4, 5.2, 6.1, 6.5, 7.4])).unwrap();
    let b =
        p.add_column(book, 0, Designation::Y, numbers(&[5.9, 5.4, 4.4, 4.6, 3.5, 3.7, 2.8, 2.8, 2.4, 1.5])).unwrap();
    p.add_column(book, 0, Designation::YError, numbers(&error(&wy1))).unwrap();
    p.add_column(book, 0, Designation::XError, numbers(&error(&wx1))).unwrap();
    p.add_column(book, 0, Designation::X, numbers(&[0.5, 1.3, 2.2, 3.1, 4.0, 5.5, 6.0, 7.2])).unwrap();
    let f = p.add_column(book, 0, Designation::Y, numbers(&[4.1, 3.6, 3.9, 2.7, 2.5, 1.4, 1.9, 0.8])).unwrap();
    p.add_column(book, 0, Designation::YError, numbers(&[0.4, 0.3, 0.5, 0.2, 0.3, 0.4, 0.2, 0.3])).unwrap();
    p.add_column(book, 0, Designation::XError, numbers(&[0.2, 0.1, 0.15, 0.3, 0.2, 0.1, 0.25, 0.2])).unwrap();
    (p, book, b, f)
}

/// Reference (T836, not Argos output): York 2004 with correlation 0 on the stacked points, written out in a
/// script and confirmed by minimising the sum of squares with 40 digits (mpmath). The orthogonal distance regression has
/// the same minimum. Deming in closed form with sd_x = 1, sd_y = 1.5.
#[test]
fn a_joined_fit_with_x_errors_takes_the_x_errors_of_each_column() {
    let (mut p, _, b, f) = xerr_sheet();
    let york = |y| FitRequest { weighting: FitWeighting::Instrumental, ..FitRequest::new(y, FitModel::LinearXError) };
    let out = p.fit_concatenated(&[york(b), york(f)]).unwrap();
    close(param(&out, "Intercept").value, 4.839139905835, 1e-8);
    close(param(&out, "Slope").value, -0.420379760587, 1e-8);
    assert_eq!(out.report.stats.n_points, 18);

    let odr = |y| FitRequest {
        weighting: FitWeighting::Instrumental,
        algorithm: Algorithm::OrthogonalDistance,
        ..FitRequest::new(y, FitModel::Formula { formula: "a + b*x".into(), params: vec!["a".into(), "b".into()] })
    };
    let out = p.fit_concatenated(&[odr(b), odr(f)]).unwrap();
    // The same line as York's; this fit iterates, so the tolerance is wider.
    close(param(&out, "a").value, 4.839139905835, 1e-7);
    close(param(&out, "b").value, -0.420379760587, 1e-7);
    // The X-error column of each data set is named on the statistics sheet, once per column (T836).
    let ws = &p.workbook(out.book).unwrap().sheets[out.stats_sheet];
    let quantity = ws.columns[0].text().unwrap().to_vec();
    let text = ws.columns[2].text().unwrap().to_vec();
    let row = quantity.iter().position(|q| q == "X errors").expect("an X errors row");
    assert!(text[row].contains("; ") && text[row].contains('D') && text[row].contains('H'), "{}", text[row]);

    let deming = |y| FitRequest {
        xerr: XErrSettings { method: XErrMethod::Deming, correlation: 0.0, sd_x: 1.0, sd_y: 1.5 },
        ..FitRequest::new(y, FitModel::LinearXError)
    };
    let out = p.fit_concatenated(&[deming(b), deming(f)]).unwrap();
    close(param(&out, "Intercept").value, 5.218093965477, 1e-8);
    close(param(&out, "Slope").value, -0.529789579097, 1e-8);
}

/// X errors for one data set and none for the other: refused, and nothing is written (T836).
#[test]
fn x_errors_on_one_column_only_are_refused_and_nothing_changes() {
    let (mut p, book, b, _) = xerr_sheet();
    // A third data set without an X-error column, in the same sheet.
    p.add_column(book, 0, Designation::X, numbers(&[1.0, 2.0, 3.0, 4.0])).unwrap();
    let g = p.add_column(book, 0, Designation::Y, numbers(&[2.0, 4.1, 5.9, 8.2])).unwrap();
    let before = sheet_names(&p, book);
    let cols_before = p.workbook(book).unwrap().sheets[0].columns.len();
    let line = FitRequest::new(b, FitModel::LinearXError);
    let e = p.fit_concatenated(&[line.clone(), FitRequest::new(g, FitModel::LinearXError)]).unwrap_err().to_string();
    assert!(e.contains("X-error column"), "{e}");
    assert_eq!(sheet_names(&p, book), before, "no sheet was added");
    assert_eq!(p.workbook(book).unwrap().sheets[0].columns.len(), cols_before, "no column was added");

    // ODR with the same columns: the one without X errors cannot be joined with the other.
    let odr = |y| FitRequest {
        algorithm: Algorithm::OrthogonalDistance,
        ..FitRequest::new(y, FitModel::Formula { formula: "a + b*x".into(), params: vec!["a".into(), "b".into()] })
    };
    let e = p.fit_concatenated(&[odr(b), odr(g)]).unwrap_err().to_string();
    assert!(e.contains("for every column of a concatenated fit or for none"), "{e}");
    assert_eq!(sheet_names(&p, book), before);
}

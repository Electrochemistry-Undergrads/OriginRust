//! Residual analysis and residual plots of a fit (T799, `docs/spec/fitting-residuals.md`): what a request adds to the
//! project. The numbers are compared with statsmodels in `crates/fit/tests/it/residuals.rs`; here a few of them show that
//! each one reaches its own cell.

use argos_core::fitting::{
    FitModel, FitOutcome, FitRequest, FitWeighting, MultiRegRequest, ResidualColumn, ResidualOptions, ResidualPlot,
    ResidualType,
};
use argos_core::graph::{Graph, PlotKind, ScaleKind};
use argos_core::{ColumnData, ColumnId, Designation, Project, WindowId};

const X: [f64; 12] = [1.0, 1.0, 2.0, 2.0, 2.0, 3.5, 3.5, 5.0, 5.0, 6.25, 7.0, 8.0];
const Y: [f64; 12] = [2.31, 2.02, 2.95, 3.3, 3.11, 4.6, 5.9, 5.52, 5.21, 6.6, 6.93, 9.4];
const Z: [f64; 12] = [0.3, 1.9, -0.7, 2.2, 0.4, 1.1, -1.3, 0.8, 2.6, -0.2, 1.5, 0.1];

/// The rows 3 to 14 of a sheet hold the data; the two above are empty.
fn project() -> (Project, WindowId, [ColumnId; 3]) {
    let mut p = Project::new();
    let book = p.add_workbook("runs");
    let mut add = |d, name: &str, units: &str, v: &[f64]| {
        let v: Vec<f64> = [f64::NAN; 2].into_iter().chain(v.iter().copied()).collect();
        let id = p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
        let c = p.column_mut(id).unwrap();
        (c.long_name, c.units) = (name.into(), units.into());
        id
    };
    let ids = [
        add(Designation::X, "Dose", "mg", &X),
        add(Designation::Y, "Signal", "mV", &Y),
        add(Designation::Y, "Age", "", &Z),
    ];
    (p, book, ids)
}

fn everything() -> ResidualOptions {
    ResidualOptions {
        columns: ResidualColumn::ALL.to_vec(),
        outliers: true,
        lack_of_fit: true,
        r_value: true,
        root_mse: true,
        norm: true,
        plot_type: ResidualType::Regular,
        plots: ResidualPlot::ALL.to_vec(),
        separate_graphs: false,
    }
}

fn sheet(p: &Project, book: WindowId, index: usize) -> (String, Vec<String>, Vec<Vec<f64>>) {
    let s = &p.workbook(book).unwrap().sheets[index];
    (
        s.name.clone(),
        s.columns.iter().map(|c| c.long_name.clone()).collect(),
        s.columns.iter().filter_map(|c| c.numeric()).map(<[f64]>::to_vec).collect(),
    )
}

/// The rows of the statistics sheet.
fn statistics(p: &Project, book: WindowId, index: usize) -> Vec<(String, f64)> {
    let s = &p.workbook(book).unwrap().sheets[index];
    let names = s.columns[0].text().unwrap();
    names.iter().cloned().zip(s.columns[1].numeric().unwrap().iter().copied()).collect()
}

fn value(rows: &[(String, f64)], name: &str) -> f64 {
    rows.iter().find(|r| r.0 == name).unwrap_or_else(|| panic!("no row {name}: {rows:?}")).1
}

#[track_caller]
fn near(got: f64, want: f64) {
    assert!((got - want).abs() <= 1e-9 * want.abs().max(1e-3), "got {got}, expected {want}");
}

fn reference() -> serde_json::Value {
    let f = concat!(env!("CARGO_MANIFEST_DIR"), "/../fit/tests/data/residuals_ref.json");
    serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap()
}

fn fit(p: &mut Project, y: ColumnId, model: FitModel, options: ResidualOptions) -> FitOutcome {
    let mut r = FitRequest::new(y, model);
    r.residuals = options;
    p.fit(&r).unwrap()
}

#[test]
fn a_fit_without_the_options_makes_what_it_always_made() {
    let (mut p, book, [_, y, _]) = project();
    let o = p.fit(&FitRequest::new(y, FitModel::Linear)).unwrap();
    assert!(o.residuals.is_none());
    let b = p.workbook(book).unwrap();
    assert_eq!(b.sheets.len(), 4, "the data, parameters, statistics and curve");
    assert_eq!(b.sheets[0].columns.len(), 5);
    assert!(!statistics(&p, book, o.stats_sheet).iter().any(|r| r.0.contains("Lack") || r.0.contains("MSE")));
}

#[test]
fn every_result_reaches_its_place() {
    let reference = reference();
    let case = &reference["cases"]["line"];
    let lack = &reference["lack_of_fit"]["line"];
    let (mut p, book, [_, y, _]) = project();
    let o = fit(&mut p, y, FitModel::Linear, everything());
    let r = o.residuals.as_ref().unwrap();

    // The columns stand right of the residuals, on the rows of their points.
    let (_, names, columns) = sheet(&p, book, 0);
    assert_eq!(
        names[..10],
        [
            "Dose",
            "Signal",
            "Fitted Signal",
            "Residual of Signal",
            "Standardized Residual of Signal",
            "Studentized Residual of Signal",
            "Studentized Deleted Residual of Signal",
            "Leverage of Signal",
            "Cook's Distance of Signal",
            "Atkinson's T of Signal",
        ]
    );
    for (k, name) in
        ["residual", "standardized", "studentized", "deleted", "leverage", "cook", "atkinson"].into_iter().enumerate()
    {
        let c = &columns[3 + k];
        assert!(c.len() == 14 && c[0].is_nan() && c[1].is_nan(), "{name}: {c:?}");
        for (i, want) in case[name].as_array().unwrap().iter().enumerate() {
            near(c[2 + i], want.as_f64().unwrap());
        }
    }
    assert!(r.columns.iter().all(|(_, id)| p.column(*id).unwrap().fit_result));

    let rows = statistics(&p, book, o.stats_sheet);
    let s = &o.report.stats;
    near(value(&rows, "R value"), s.pearson_r.unwrap());
    near(value(&rows, "Root-MSE (SD)"), (s.rss / 10.0).sqrt());
    near(value(&rows, "Norm of residuals"), s.rss.sqrt());
    for (name, key) in [
        ("Lack of fit DF", "lack_df"),
        ("Lack of fit sum of squares", "lack_ss"),
        ("Pure error DF", "pure_df"),
        ("Pure error sum of squares", "pure_ss"),
        ("Lack of fit F value", "f"),
        ("Lack of fit Prob>F", "prob"),
    ] {
        near(value(&rows, name), lack[key].as_f64().unwrap());
    }
    // Rows 9 and 14 of the worksheet are beyond 2.
    let found = r.outliers.as_ref().unwrap();
    let beyond: Vec<usize> = case["studentized"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .filter(|(_, v)| v.as_f64().unwrap().abs() > 2.0)
        .map(|(i, _)| i + 3)
        .collect();
    assert!(!beyond.is_empty());
    assert_eq!(found.iter().map(|o| o.row).collect::<Vec<_>>(), beyond);
    near(value(&rows, "Outliers (|studentized residual| > 2)"), beyond.len() as f64);
    let (name, names, columns) = sheet(&p, book, r.outlier_sheet.unwrap());
    assert_eq!(name, "FitOutliers1");
    assert_eq!(
        names,
        ["Row", "Dose", "Signal", "Fitted Signal", "Regular Residual", "Standardized Residual", "Studentized Residual"]
    );
    near(columns[1][0], X[beyond[0] - 3]);
    near(columns[2][0], Y[beyond[0] - 3]);
    near(columns[2][0] - columns[3][0], columns[4][0]);
    near(columns[6][0], found[0].studentized);
}

#[test]
fn the_plots_share_one_graph_or_have_one_each() {
    let (mut p, book, [_, y, _]) = project();
    let o = fit(&mut p, y, FitModel::Linear, everything());
    let r = o.residuals.as_ref().unwrap();
    let (name, names, columns) = sheet(&p, book, r.plot_sheet.unwrap());
    assert_eq!(name, "FitResidual1");
    assert_eq!(
        names,
        [
            "Dose",
            "Fitted Signal",
            "Order of the Data",
            "Previous Regular Residual",
            "Regular Residual",
            "Ordered Regular Residual",
            "Percentiles",
            "Reference Line",
            "Reference Percentiles",
        ]
    );
    assert_eq!(columns[2][..3], [3.0, 4.0, 5.0], "the order is the worksheet row");
    assert!(columns[3][0].is_nan());
    assert_eq!(columns[3][1..], columns[4][..11], "each residual against the one before it");
    assert!(columns[5].is_sorted());
    near(columns[6][0], 100.0 * 0.625 / 12.25);
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    near(mean(&columns[7]), mean(&columns[4]));
    near(columns[8][0] + columns[8][1], 100.0);

    assert_eq!(r.graphs.len(), 1);
    let check = |g: &Graph, layer: usize, x: &str, y: &str| {
        let l = &g.layers[layer];
        assert_eq!(l.x_axis.title.as_deref(), Some(x));
        assert_eq!(l.y_axis.title.as_deref(), Some(y));
        l.clone()
    };
    let g = p.graph(r.graphs[0]).unwrap().clone();
    assert_eq!(g.layers.len(), 6);
    let res = "Regular Residual (mV)";
    // The line at residual 0 is a line across the X axis, not one at X = 0.
    let against_x = check(&g, 0, "Dose (mg)", res);
    assert_eq!((against_x.x_axis.additional_line, against_x.y_axis.additional_line), (Some(0.0), None));
    assert_eq!(check(&g, 1, res, "Counts").plots[0].kind, PlotKind::Histogram);
    check(&g, 2, "Fitted Signal (mV)", res);
    check(&g, 3, "Order of the Data", res);
    check(&g, 4, "Previous Regular Residual (mV)", res);
    let normal = check(&g, 5, res, "Percentiles");
    assert_eq!((normal.y_axis.scale, normal.plots.len()), (ScaleKind::Probability, 2));
    assert_eq!(normal.plots[1].kind, PlotKind::Line);

    let mut options = everything();
    options.separate_graphs = true;
    options.plot_type = ResidualType::Deleted;
    let o = fit(&mut p, y, FitModel::Linear, options);
    let r = o.residuals.unwrap();
    assert_eq!(r.graphs.len(), 6);
    let g = p.graph(r.graphs[2]).unwrap();
    assert_eq!(g.layers.len(), 1);
    assert_eq!(g.long_name, "Residual vs. Predicted Values Plot, Linear fit of Signal");
    // A transformed residual has no unit.
    check(g, 0, "Fitted Signal (mV)", "Studentized Deleted Residual");
}

#[test]
fn a_nonlinear_weighted_fit_and_a_global_fit_have_the_same_options() {
    let (mut p, book, [x, y, z]) = project();
    let weights = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.5; 14])).unwrap();
    let mut line = FitRequest::new(y, FitModel::Linear);
    let mut same = FitRequest::new(y, FitModel::BuiltIn("Line".into()));
    for r in [&mut line, &mut same] {
        (r.weighting, r.y_error, r.residuals) = (FitWeighting::Direct, Some(weights), everything());
    }
    let (a, b) = (p.fit(&line).unwrap(), p.fit(&same).unwrap());
    let (a, b) = (a.residuals.unwrap(), b.residuals.unwrap());
    for i in 2..14 {
        let (g, w) = (b.analysis.deleted[i], a.analysis.deleted[i]);
        assert!((g - w).abs() < 1e-5, "{i}: {g} {w}");
        assert!((a.analysis.leverage[i] - b.analysis.leverage[i]).abs() < 1e-9);
    }
    assert!((a.lack_of_fit.unwrap().prob_f - b.lack_of_fit.unwrap().prob_f).abs() < 1e-6);

    let mut requests: Vec<FitRequest> =
        [y, z].into_iter().map(|c| FitRequest::new(c, FitModel::BuiltIn("Line".into()))).collect();
    for r in &mut requests {
        r.residuals = ResidualOptions { lack_of_fit: false, ..everything() };
    }
    let shared = ["B".to_string()];
    let o = p.fit_multi(&requests, Some(&shared)).unwrap();
    // Three parameters for the 24 points.
    let sum: f64 = o
        .outcomes
        .iter()
        .flat_map(|o| &o.residuals.as_ref().unwrap().analysis.leverage)
        .filter(|v| v.is_finite())
        .sum();
    assert!((sum - 3.0).abs() < 1e-9, "{sum}");
    requests[0].residuals.lack_of_fit = true;
    let e = p.fit_multi(&requests, Some(&shared)).unwrap_err().to_string();
    assert!(e.contains("not for a global fit"), "{e}");
    let _ = x;
}

#[test]
fn a_multiple_regression_has_a_panel_per_variable() {
    let reference = reference();
    let (mut p, book, [x, y, z]) = project();
    let mut r = MultiRegRequest::new(y, vec![x, z]);
    r.residuals = everything();
    let o = p.fit_multiple_regression(&r).unwrap();
    let a = o.residuals.as_ref().unwrap();
    let want = &reference["cases"]["two_variables"]["deleted"];
    let (_, id) = a.columns.iter().find(|c| c.0 == ResidualColumn::Deleted).unwrap();
    let got = p.numeric(*id).unwrap();
    for i in 0..12 {
        near(got[2 + i], want[i].as_f64().unwrap());
    }
    let g = p.graph(a.graphs[0]).unwrap();
    assert_eq!(g.layers.len(), 7);
    assert_eq!(g.layers[1].x_axis.title.as_deref(), Some("Age"));
    // No two rows have the same dose and age: the reason stands with the other results.
    assert!(a.lack_of_fit.is_none());
    let sheet = &p.workbook(book).unwrap().sheets[o.stats_sheet];
    let notes = sheet.columns[2].text().unwrap().join("\n");
    assert!(notes.contains("occurs more than once"), "{notes}");
}

#[test]
fn fits_that_cannot_have_it_say_so_and_change_nothing() {
    let (mut p, book, [x, y, z]) = project();
    let before = p.workbook(book).unwrap().sheets.len();
    let mut surface = FitRequest::new(z, FitModel::BuiltIn("Plane".into()));
    surface.surface = Some(argos_core::fitting::SurfaceColumns { x: Some(x), y: Some(y) });
    surface.residuals.root_mse = true;
    assert!(p.fit(&surface).unwrap_err().to_string().contains("not available for a surface fit"));

    let error = p.add_column(book, 0, Designation::XError, ColumnData::numeric(vec![0.1; 14])).unwrap();
    let mut r = FitRequest::new(y, FitModel::LinearXError);
    r.x_error = Some(error);
    r.residuals.outliers = true;
    assert!(p.fit(&r).unwrap_err().to_string().contains("regular residuals only"));
    assert_eq!(p.workbook(book).unwrap().sheets.len(), before);
    // Its regular residuals can be plotted.
    r.residuals = ResidualOptions { plots: vec![ResidualPlot::Predicted], root_mse: true, ..Default::default() };
    let o = p.fit(&r).unwrap();
    assert_eq!(p.graph(o.residuals.unwrap().graphs[0]).unwrap().layers.len(), 1);
}

#[test]
fn a_perfect_fit_draws_no_transformed_residuals_and_says_why() {
    let mut p = Project::new();
    let book = p.add_workbook("exact");
    let x: Vec<f64> = (0..8).map(f64::from).collect();
    let y = x.iter().map(|v| 0.1 + 0.3 * v).collect();
    p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    let mut options = everything();
    options.plot_type = ResidualType::Studentized;
    let o = fit(&mut p, y, FitModel::Linear, options);
    let r = o.residuals.unwrap();
    assert!(r.graphs.is_empty() && r.plot_sheet.is_none() && r.outlier_sheet.is_none());
    // No test was made, so there is no list: an empty one would mean that there are no outliers.
    assert!(r.outliers.is_none());
    assert!(statistics(&p, book, o.stats_sheet).iter().all(|row| !row.0.starts_with("Outliers")));
    assert!(o.report.warnings.iter().any(|w| w.contains("only rounding")), "{:?}", o.report.warnings);
}

#[test]
fn a_superfluous_parameter_gives_a_warning_and_no_outlier_list() {
    let (mut p, _, [_, y, _]) = project();
    let model = FitModel::Formula { formula: "a + b + c*x".into(), params: ["a", "b", "c"].map(String::from).to_vec() };
    let o = fit(&mut p, y, model, everything());
    let r = o.residuals.unwrap();
    assert!(r.outliers.is_none() && r.analysis.leverage.iter().all(|v| v.is_nan()));
    assert_eq!(r.graphs.len(), 1);
    assert!(
        o.report.warnings.iter().any(|w| w.contains("depend on each other so strongly")),
        "{:?}",
        o.report.warnings
    );
}

#[test]
fn points_that_rout_leaves_out_are_no_part_of_the_analysis() {
    let mut p = Project::new();
    let book = p.add_workbook("rout");
    let x: Vec<f64> = (0..15).map(f64::from).collect();
    let mut y: Vec<f64> = x.iter().map(|v| 1.0 + 0.5 * v + 0.05 * (v * 2.3).sin()).collect();
    y[4] += 9.0;
    p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    let mut r = FitRequest::new(y, FitModel::BuiltIn("Line".into()));
    (r.rout, r.residuals) = (Some(0.01), everything());
    let o = p.fit(&r).unwrap();
    assert_eq!(o.report.stats.n_points, 14);
    let a = &o.residuals.as_ref().unwrap().analysis;
    assert!(a.studentized[4].is_nan() && a.leverage[4].is_nan());
    assert!((a.leverage.iter().filter(|v| v.is_finite()).sum::<f64>() - 2.0).abs() < 1e-9);
}

#[test]
fn the_results_are_saved_and_opened() {
    let (mut p, _, [_, y, _]) = project();
    let o = fit(&mut p, y, FitModel::Linear, everything());
    let text = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&text).unwrap();
    let id = o.residuals.unwrap().graphs[0];
    assert_eq!(back.graph(id), p.graph(id));
    assert_eq!(serde_json::to_string(&back).unwrap(), text);
}

//! The residual controls of the Fit window and of Multiple Linear Regression (T799).
use super::*;
use argos_core::fitting::{ResidualColumn, ResidualPlot, ResidualType};

/// The data of `tools/fit-residuals-ref.py`: repeated doses and one point far from the line.
fn runs_file(tag: &str) -> PathBuf {
    let path = data_file(tag).with_file_name("runs.csv");
    let x = [1.0, 1.0, 2.0, 2.0, 2.0, 3.5, 3.5, 5.0, 5.0, 6.25, 7.0, 8.0];
    let y = [2.31, 2.02, 2.95, 3.3, 3.11, 4.6, 5.9, 5.52, 5.21, 6.6, 6.93, 9.4];
    let z = [0.3, 1.9, -0.7, 2.2, 0.4, 1.1, -1.3, 0.8, 2.6, -0.2, 1.5, 0.1];
    let rows: String = (0..12).map(|i| format!("{},{},{}\n", x[i], y[i], z[i])).collect();
    std::fs::write(&path, format!("dose,signal,age\n{rows}")).unwrap();
    path
}

fn open(h: &mut Harness<'static, ArgosApp>, kind: FitKind) {
    let book = project(h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind }, &ctx);
    settle(h);
}

/// Clicks a tick, scrolled into view first.
fn tick(h: &mut Harness<'static, ArgosApp>, label: &str) {
    h.get(By::new().role(egui::accesskit::Role::CheckBox).label(label)).scroll_to_me();
    settle(h);
    h.get(By::new().role(egui::accesskit::Role::CheckBox).label(label)).click();
    settle(h);
}

fn greyed(h: &Harness<'static, ArgosApp>, label: &str) -> bool {
    h.get(By::new().role(egui::accesskit::Role::CheckBox).label(label)).accesskit_node().is_disabled()
}

fn columns(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    project(h).workbooks().next().unwrap().sheets[0].columns.iter().map(|c| c.long_name.clone()).collect()
}

/// The numbers of the statistics sheet of the first fit.
fn statistic(h: &Harness<'static, ArgosApp>, sheet: &str, name: &str) -> f64 {
    let b = project(h).workbooks().next().unwrap();
    let s = b.sheets.iter().find(|s| s.name == sheet).unwrap();
    let i = s.columns[0].text().unwrap().iter().position(|n| n == name).unwrap_or_else(|| panic!("no row {name}"));
    s.columns[1].numeric().unwrap()[i]
}

#[test]
fn the_fit_window_writes_residual_columns_tests_and_plots_in_one_step() {
    let mut h = start(vec![runs_file("residuals")]);
    let before = project(&h).clone();
    open(&mut h, FitKind::Linear);
    click(&mut h, "Advanced");
    for label in ["R Value", "Root-MSE (SD)", "Norm of Residuals", "Lack of Fit Test", "Outliers", "Leverages"] {
        tick(&mut h, label);
    }
    tick(&mut h, "Studentized Deleted");
    click(&mut h, "Residual Plots");
    assert!(greyed(&h, "Arrange Residual Plots in One Graph"), "nothing to arrange yet");
    for plot in ResidualPlot::ALL {
        tick(&mut h, plot.label());
    }
    tick(&mut h, ResidualPlot::Lag.label());
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Regular")).click();
    settle(&mut h);
    click(&mut h, "Studentized");
    click(&mut h, "Fit");
    assert!(h.state().fit.is_none(), "the fit was written");
    let labels = ResidualColumn::Deleted.label();
    assert_eq!(
        columns(&h)[2..6],
        [
            "Fitted signal".to_string(),
            "Residual of signal".to_string(),
            format!("{labels} Residual of signal"),
            "Leverage of signal".to_string()
        ]
    );
    // statsmodels: crates/fit/tests/data/residuals_ref.json.
    assert!((statistic(&h, "FitLinear1Stats", "Lack of fit F value") - 2.9981944496115065).abs() < 1e-9);
    assert!((statistic(&h, "FitLinear1Stats", "Root-MSE (SD)") - 0.631205).abs() < 1e-6);
    let names = sheet_names(&h);
    assert!(names.contains(&"FitOutliers1".to_string()) && names.contains(&"FitResidual1".to_string()), "{names:?}");
    // One graph with five panels beside the graph of the data and the fit, both open and the fit in front.
    let graphs: Vec<_> = project(&h).graphs().map(|g| (g.id, g.layers.len())).collect();
    assert_eq!(graphs.len(), 2, "{graphs:?}");
    let panels = graphs.iter().find(|g| g.1 == 5).expect("five panels").0;
    let fit = graphs.iter().find(|g| g.1 == 1).expect("the fit").0;
    assert!(h.state().workspace.contains(panels));
    assert_eq!(h.state().workspace.active(), Some(fit));
    let title = project(&h).graph(panels).unwrap().layers[0].y_axis.title.clone();
    assert_eq!(title.as_deref(), Some("Studentized Residual"));
    menu(&mut h, "Edit", "Undo Fit");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets, before.workbooks().next().unwrap().sheets);
    assert_eq!(project(&h).graphs().count(), before.graphs().count());
}

#[test]
fn what_a_kind_of_fit_cannot_have_is_greyed_and_left_out() {
    let mut h = start(vec![runs_file("residuals-kind")]);
    open(&mut h, FitKind::Linear);
    click(&mut h, "Advanced");
    tick(&mut h, "Outliers");
    tick(&mut h, "Cook's Distance");
    tick(&mut h, "Lack of Fit Test");
    // The same window for a line with X errors: the regular residuals only.
    click(&mut h, "Function Selection");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Linear Fit")).click();
    settle(&mut h);
    click(&mut h, "Linear Fit with X Error");
    click(&mut h, "Advanced");
    assert!(["Outliers", "Cook's Distance", "Lack of Fit Test"].iter().all(|l| greyed(&h, l)));
    assert!(!greyed(&h, "Root-MSE (SD)"));
    click(&mut h, "Residual Plots");
    assert!(!greyed(&h, ResidualPlot::Normal.label()));
    let c = h.get(By::new().role(egui::accesskit::Role::ComboBox).value(ResidualType::Regular.label()));
    assert!(c.accesskit_node().is_disabled());
    // Back to the straight line, the ticks are still there.
    click(&mut h, "Function Selection");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Linear Fit with X Error")).click();
    settle(&mut h);
    click(&mut h, "Linear Fit");
    click(&mut h, "Fit");
    assert!(columns(&h).contains(&"Cook's Distance of signal".to_string()), "{:?}", columns(&h));
}

#[test]
fn a_global_fit_has_no_lack_of_fit_test() {
    let mut h = start(vec![decays_file("residuals-global")]);
    open(&mut h, FitKind::BuiltIn);
    let b = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("b").unwrap().id;
    let d = h.state_mut().fit.as_mut().unwrap();
    d.choose_for_test("ExpDec1");
    settle(&mut h);
    click(&mut h, "Advanced");
    tick(&mut h, "Lack of Fit Test");
    click(&mut h, "Residual Plots");
    tick(&mut h, ResidualPlot::Predicted.label());
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[b], Some(&["t1"]));
    settle(&mut h);
    click(&mut h, "Advanced");
    assert!(greyed(&h, "Lack of Fit Test") && !greyed(&h, "Outliers"));
    click(&mut h, "Fit");
    assert!(h.state().fit.is_none(), "{:?}", h.state().fit.as_ref().unwrap().problem_for_test());
    let names = sheet_names(&h);
    assert!(names.contains(&"FitResidual1".to_string()) && names.contains(&"FitResidual2".to_string()), "{names:?}");
}

#[test]
fn multiple_regression_has_the_same_controls() {
    let mut h = start(vec![runs_file("residuals-mr")]);
    menu_path(&mut h, &["Analysis", "Fitting", "Multiple Linear Regression..."]);
    let graphs = project(&h).graphs().count();
    let s = &project(&h).workbooks().next().unwrap().sheets[0];
    let x = [s.columns[0].id, s.columns[2].id];
    h.state_mut().fit_more.as_mut().unwrap().choose_x_for_test(&x);
    click(&mut h, "Quantities");
    tick(&mut h, "Root-MSE (SD)");
    click(&mut h, "Residual Analysis");
    tick(&mut h, "Standardized");
    click(&mut h, "Residual Plots");
    tick(&mut h, ResidualPlot::Independent.label());
    tick(&mut h, ResidualPlot::Normal.label());
    tick(&mut h, "Arrange Residual Plots in One Graph");
    h.get_by_label("OK").scroll_to_me();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().fit_more.is_none(), "{:?}", h.state().fit_more.as_ref().unwrap().problem_for_test());
    assert!(statistic(&h, "FitMR1Stats", "Root-MSE (SD)") > 0.0);
    assert!(columns(&h).contains(&"Standardized Residual of signal".to_string()), "{:?}", columns(&h));
    // A graph for each of the two variables and one normal probability plot.
    assert_eq!(project(&h).graphs().count(), graphs + 3);
    assert!(project(&h).graphs().all(|g| h.state().workspace.contains(g.id)));
}

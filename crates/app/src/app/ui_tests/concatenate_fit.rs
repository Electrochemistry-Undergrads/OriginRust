//! Concatenate Fit in the Fit window (T836): the three radios, one fit of the joined columns, and one undo.
use super::*;
use argos_core::fitting::ResidualPlot;

#[test]
fn the_fit_window_offers_concatenate_fit_and_fits_the_joined_columns_once() {
    let mut h = start(vec![decays_file("fitconcat")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::Linear }, &ctx);
    settle(&mut h);
    let sheet = &project(&h).workbooks().next().unwrap().sheets[0];
    let b = sheet.column_by_name("b").unwrap().id;
    settle(&mut h);
    click(&mut h, "Data Selection");
    h.state_mut().fit.as_mut().unwrap().also_concatenate_for_test(&[b]);
    settle(&mut h);
    h.get_by_label("Multiple datasets");
    h.get_by_label("Independent Fit");
    h.get_by_label("Concatenate Fit");
    h.get_by_label("Global Fit");
    click(&mut h, "Fit");
    let names = sheet_names(&h);
    assert!(names.contains(&"FitLinear1".to_string()), "{names:?}");
    assert!(!names.contains(&"FitLinear2".to_string()), "one fit of both columns: {names:?}");
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1, "one undo removes the joined fit");
}

fn greyed(h: &Harness<'static, ArgosApp>, label: &str) -> bool {
    h.get(By::new().role(egui::accesskit::Role::CheckBox).label(label)).accesskit_node().is_disabled()
}

/// The Fit window of a nonlinear function with column `b` joined to the chosen one (Concatenate Fit).
fn joined_nonlinear(h: &mut Harness<'static, ArgosApp>) {
    let book = project(h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::BuiltIn }, &ctx);
    settle(h);
    h.state_mut().fit.as_mut().unwrap().choose_for_test("ExpDec1");
    let a = project(h).workbooks().next().unwrap().sheets[0].column_by_name("a").unwrap().id;
    settle(h);
    click(h, "Data Selection");
    h.state_mut().fit.as_mut().unwrap().also_concatenate_for_test(&[a]);
    settle(h);
}

/// Residual plots are greyed in a joined fit (they need the rows of each column), and a fit with one ticked still
/// runs: it is not refused (T836).
#[test]
fn a_joined_fit_greys_the_residual_plots_and_runs_with_one_ticked() {
    let mut h = start(vec![decays_file("concat-plots")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Fit { book, column: None, kind: FitKind::Linear }, &ctx);
    settle(&mut h);
    let a = project(&h).workbooks().next().unwrap().sheets[0].column_by_name("a").unwrap().id;
    settle(&mut h);
    click(&mut h, "Data Selection");
    h.state_mut().fit.as_mut().unwrap().also_concatenate_for_test(&[a]);
    settle(&mut h);
    click(&mut h, "Residual Plots");
    for plot in ResidualPlot::ALL {
        assert!(greyed(&h, plot.label()), "{} should be greyed", plot.label());
    }
    h.state_mut().fit.as_mut().unwrap().residual_plots_for_test(vec![ResidualPlot::Normal]);
    click(&mut h, "Fit");
    let problem = h.state().fit.as_ref().and_then(|d| d.problem_for_test());
    assert!(h.state().fit.is_none(), "the joined fit ran; problem: {problem:?}");
    assert!(sheet_names(&h).contains(&"FitLinear1".to_string()), "{:?}", sheet_names(&h));
}

/// The preview of a joined fit has the points of every column, and its fit key differs from the independent one (T836).
#[test]
fn a_joined_fit_previews_every_column_and_is_keyed_apart_from_independent_fits() {
    let mut h = start(vec![decays_file("concat-preview")]);
    joined_nonlinear(&mut h);
    let joined = h.state().fit.as_ref().unwrap().preview_for_test().unwrap();
    // decays_file: 30 rows in each of a and b.
    assert_eq!(joined.0, 60, "the points of both columns: {joined:?}");
    let key = h.state().fit.as_ref().unwrap().session_key_for_test();
    let b = h.state().fit.as_ref().unwrap().extra_for_test()[0];
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[b], None);
    settle(&mut h);
    let indep = h.state().fit.as_ref().unwrap().preview_for_test().unwrap();
    assert_eq!(indep.0, 30, "an independent fit previews the chosen column only: {indep:?}");
    assert_ne!(key, h.state().fit.as_ref().unwrap().session_key_for_test(), "the key tells the modes apart");
}

/// Fit until converged in a joined fit converges, and changing the mode is not converged any more (T836).
#[test]
fn fit_until_converged_in_a_joined_fit_is_converged_until_the_mode_changes() {
    let mut h = start(vec![decays_file("concat-converge")]);
    joined_nonlinear(&mut h);
    click(&mut h, "Fit until converged");
    settle(&mut h);
    assert!(h.state().fit.as_ref().unwrap().converged_for_test(), "converged after Fit until converged");
    let b = h.state().fit.as_ref().unwrap().extra_for_test()[0];
    h.state_mut().fit.as_mut().unwrap().also_fit_for_test(&[b], None);
    settle(&mut h);
    assert!(!h.state().fit.as_ref().unwrap().converged_for_test(), "a change of mode is not converged");
}

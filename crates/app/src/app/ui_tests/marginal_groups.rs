//! Plot > Statistics > Marginal Plots > Marginal Histograms and Marginal Box Charts with a group column selected (T110).

use super::*;

/// x, y and g (text): y is split into the two values of g.
fn marginal_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sample.csv");
    std::fs::write(&path, "x,y,g\n1,2,a\n2,4,b\n3,1,a\n4,5,b\n5,3,a\n6,6,b\n").unwrap();
    path
}

#[test]
fn a_group_column_makes_the_marginal_plot_by_group_in_one_undo_step() {
    let mut h = start(vec![marginal_file("marginal-groups")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (y, g) = (column_id(&h, "B"), column_id(&h, "C"));
    let book = project(&h).workbooks().next().unwrap().id;
    let graphs = project(&h).graphs().count();
    let sheets = project(&h).workbooks().next().unwrap().sheets.len();
    let ctx = h.ctx.clone();

    h.state_mut()
        .apply(Action::PlotColumns { book, columns: vec![y, g], template: Template::MarginalHistograms }, &ctx);
    settle(&mut h);
    let graph = project(&h).graphs().last().unwrap();
    assert_eq!(graph.layers.iter().map(|l| l.plots.len()).collect::<Vec<_>>(), [2, 2, 2]);
    assert_eq!(graph.layers[0].y_axis.title.as_deref(), Some("y"), "the Y column's own name");
    let names: Vec<String> = project(&h).workbooks().next().unwrap().sheets.iter().map(|s| s.name.clone()).collect();
    assert_eq!(names.len(), sheets + 1, "{names:?}");
    assert!(names.iter().any(|n| n.starts_with("Grouped")), "{names:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Plot columns"));

    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), sheets);

    // Without the group column the plot is as before: one plot in each layer.
    h.state_mut().apply(Action::PlotColumns { book, columns: vec![y], template: Template::MarginalHistograms }, &ctx);
    settle(&mut h);
    let graph = project(&h).graphs().last().unwrap();
    assert_eq!(graph.layers.iter().map(|l| l.plots.len()).collect::<Vec<_>>(), [1, 1, 1]);
}

#[test]
fn an_x_column_is_no_data_of_the_marginal_plot_by_group() {
    let mut h = start(vec![marginal_file("marginal-groups-x")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (x, y, g) = (column_id(&h, "A"), column_id(&h, "B"), column_id(&h, "C"));
    let book = project(&h).workbooks().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::SetDesignation { columns: vec![x], designation: Designation::X }, &ctx);
    settle(&mut h);
    let graphs = project(&h).graphs().count();
    let sheets = project(&h).workbooks().next().unwrap().sheets.len();

    // x (X), y (Y) and g: the X column is no data, so y is split into the two values of g.
    h.state_mut()
        .apply(Action::PlotColumns { book, columns: vec![x, y, g], template: Template::MarginalHistograms }, &ctx);
    settle(&mut h);
    let graph = project(&h).graphs().last().unwrap();
    assert_eq!(project(&h).graphs().count(), graphs + 1);
    assert_eq!(graph.layers.iter().map(|l| l.plots.len()).collect::<Vec<_>>(), [2, 2, 2]);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), sheets + 1);
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);

    // x (X) and g alone: no Y column, so nothing is plotted and no sheet is made.
    h.state_mut()
        .apply(Action::PlotColumns { book, columns: vec![x, g], template: Template::MarginalHistograms }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs, "x is not plotted against itself");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), sheets);
}

#[test]
fn a_group_column_makes_the_density_curves_by_group_in_one_undo_step() {
    let mut h = start(vec![marginal_file("marginal-density")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (y, g) = (column_id(&h, "B"), column_id(&h, "C"));
    let book = project(&h).workbooks().next().unwrap().id;
    let graphs = project(&h).graphs().count();
    let ctx = h.ctx.clone();

    h.state_mut()
        .apply(Action::PlotColumns { book, columns: vec![y, g], template: Template::MarginalDensityCurves }, &ctx);
    settle(&mut h);
    let graph = project(&h).graphs().last().unwrap();
    assert_eq!(graph.layers.iter().map(|l| l.plots.len()).collect::<Vec<_>>(), [2, 2, 2]);
    assert!(graph.layers[1].plots.iter().all(|q| q.kind == argos_core::graph::PlotKind::MarginalDensity));
    assert_eq!(h.state().doc.undo_label(), Some("Plot columns"));

    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), graphs);
}

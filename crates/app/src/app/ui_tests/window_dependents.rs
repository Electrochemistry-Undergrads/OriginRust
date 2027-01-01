//! Window Properties includes auxiliary graph data without editing the project (T220).

use super::*;

#[test]
fn auxiliary_workbooks_are_listed_in_window_properties_without_edits() {
    let mut h = start(vec![data_file("window-auxiliary-dependents")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let graph = project(&h).graphs().next().unwrap().id;
    let mut sources = Vec::new();
    h.state_mut().doc.apply("Auxiliary dependency fixture", |p| {
        for name in ["StyleData", "ErrorData", "Unrelated"] {
            let id = p.add_workbook(name);
            p.workbook_mut(id).unwrap().long_name = format!("Long title for {name}");
            let column = p.add_column(id, 0, Designation::Y, ColumnData::numeric(vec![0.5, 1.0, 1.5, 2.0])).unwrap();
            sources.push((id, column));
        }
        let layer = &mut p.graph_mut(graph).unwrap().layers[0];
        layer.plots.truncate(1);
        let plot = &mut layer.plots[0];
        plot.kind = PlotKind::Scatter;
        plot.color_from = Some(sources[0].1);
        plot.size_from = Some(sources[0].1);
        plot.x_error = Some(sources[1].1);
    });
    settle(&mut h);
    let names: Vec<_> = [book, sources[0].0, sources[1].0]
        .into_iter()
        .map(|id| project(&h).workbook(id).unwrap().name.clone())
        .collect();
    let graph_name = project(&h).graph(graph).unwrap().name.clone();
    let before = serde_json::to_value(project(&h)).unwrap();
    let svg = argos_plot::render_svg(project(&h), graph).unwrap();
    let undo = h.state().doc.undo_label().map(str::to_string);
    let ctx = h.ctx.clone();
    // This is the same action dispatched by Window > Properties (Alt+Enter).
    h.state_mut().apply(Action::RenameWindow(graph), &ctx);
    settle(&mut h);
    assert!(h.query_by_label(&format!("Plots data of: {}", names.join(", "))).is_some());
    click(&mut h, "Cancel");
    assert!(h.state().rename.is_none());
    for (window, expected) in
        [(sources[0].0, graph_name.as_str()), (sources[1].0, graph_name.as_str()), (sources[2].0, "none")]
    {
        h.state_mut().apply(Action::RenameWindow(window), &ctx);
        settle(&mut h);
        assert!(h.query_by_label(&format!("Dependents: {expected}")).is_some());
        click(&mut h, "Cancel");
        assert!(h.state().rename.is_none());
    }
    assert_eq!(serde_json::to_value(project(&h)).unwrap(), before);
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo);
    assert_eq!(argos_plot::render_svg(project(&h), graph).unwrap(), svg);
}

#[test]
fn a_plotted_book_link_in_window_properties_shows_a_hidden_book_and_keeps_the_dialog() {
    let mut h = start(vec![data_file("window-auxiliary-dependents")]);
    let book = project(&h).workbooks().next().unwrap().id;
    let graph = project(&h).graphs().next().unwrap().id;
    let book_name = project(&h).workbook(book).unwrap().name.clone();
    let undo = h.state().doc.undo_label().map(str::to_string);
    h.state_mut().workspace.hide(book);
    settle(&mut h);
    assert!(!h.state().workspace.is_shown(book));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::RenameWindow(graph), &ctx);
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::Link, &book_name).click();
    settle(&mut h);
    assert_eq!(h.state().workspace.active(), Some(book));
    assert!(h.state().workspace.is_shown(book));
    assert!(h.state().rename.is_some(), "the Window Properties window stays open");
    assert_eq!(h.state().doc.undo_label().map(str::to_string), undo);
}

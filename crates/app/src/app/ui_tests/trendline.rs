use super::*;
use argos_core::graph::{TrendKind, Trendline};

fn trends(h: &Harness<'static, ArgosApp>, plot: usize) -> Vec<Trendline> {
    graph(h).layers[0].plots[plot].decor.trendlines.clone()
}

fn open_menu(h: &mut Harness<'static, ArgosApp>, plot: usize) {
    let at = on(h, 0, ObjectKind::Plot(plot));
    click_at(h, at);
    right_click_at(h, at);
}

#[test]
fn trendlines_are_added_edited_and_removed_from_the_plot_menu_one_undo_step_each() {
    let mut h = start(vec![data_file("trend")]);
    open_menu(&mut h, 0);
    assert!(h.query_by_label("Add Trendline...").is_some());
    assert!(h.query_by_label("Edit Trendline...").is_none(), "nothing to edit yet");
    assert!(h.query_by_label("Remove Trendline").is_none());
    click(&mut h, "Add Trendline...");
    assert!(h.state().trendline.is_some());
    // Cancel changes nothing.
    let revision = h.state().doc.revision();
    click(&mut h, "Cancel");
    assert!(h.state().trendline.is_none());
    assert_eq!(h.state().doc.revision(), revision);

    open_menu(&mut h, 0);
    click(&mut h, "Add Trendline...");
    click(&mut h, "Type");
    click(&mut h, "Polynomial");
    click(&mut h, "Show R\u{b2}");
    click(&mut h, "OK");
    assert!(h.state().trendline.is_none());
    let t = trends(&h, 0);
    assert_eq!(t.len(), 1);
    assert_eq!(t[0].kind, TrendKind::Polynomial { order: 2 });
    assert!(t[0].show_equation && !t[0].show_r2);
    assert!(t[0].color.is_none(), "Auto colour");
    assert!(trends(&h, 1).is_empty(), "only the clicked plot");
    assert_eq!(h.state().doc.undo_label(), Some("Add trendline"));

    // Edit loads the trendline and replaces it.
    open_menu(&mut h, 0);
    click(&mut h, "Edit Trendline...");
    assert!(h.query_by_label("Order").is_some(), "the loaded polynomial shows its order");
    click(&mut h, "Type");
    click(&mut h, "Moving Average");
    click(&mut h, "OK");
    assert_eq!(trends(&h, 0).len(), 1);
    assert_eq!(trends(&h, 0)[0].kind, TrendKind::MovingAverage { window: 2 });
    assert_eq!(h.state().doc.undo_label(), Some("Edit trendline"));
    menu(&mut h, "Edit", "Undo Edit trendline");
    assert_eq!(trends(&h, 0)[0].kind, TrendKind::Polynomial { order: 2 });
    menu(&mut h, "Edit", "Redo Edit trendline");
    assert_eq!(trends(&h, 0)[0].kind, TrendKind::MovingAverage { window: 2 });

    // A second trendline; Remove takes off the last one.
    open_menu(&mut h, 0);
    click(&mut h, "Add Trendline...");
    click(&mut h, "OK");
    assert_eq!(trends(&h, 0).len(), 2);
    assert_eq!(trends(&h, 0)[1].kind, TrendKind::Linear);
    open_menu(&mut h, 0);
    click(&mut h, "Remove Trendline");
    assert_eq!(trends(&h, 0).len(), 1);
    assert_eq!(trends(&h, 0)[0].kind, TrendKind::MovingAverage { window: 2 });
    assert_eq!(h.state().doc.undo_label(), Some("Remove trendline"));
    menu(&mut h, "Edit", "Undo Remove trendline");
    assert_eq!(trends(&h, 0).len(), 2);
    menu(&mut h, "Edit", "Redo Remove trendline");
    assert_eq!(trends(&h, 0).len(), 1);
    menu(&mut h, "Edit", "Undo Remove trendline");
    menu(&mut h, "Edit", "Undo Add trendline");
    menu(&mut h, "Edit", "Undo Edit trendline");
    menu(&mut h, "Edit", "Undo Add trendline");
    assert!(trends(&h, 0).is_empty());
}

pub(super) fn label_button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
}

pub(super) fn begin_label_drag(h: &mut Harness<'static, ArgosApp>, from: egui::Pos2, to: egui::Pos2) {
    pause(h);
    for event in [egui::Event::PointerMoved(from), label_button(from, true), egui::Event::PointerMoved(to)] {
        h.event(event);
        h.step();
    }
}

#[test]
fn dragging_a_trendline_label_moves_only_that_label_and_undo_restores_the_export() {
    let mut h = start(vec![data_file("trend-label-drag")]);
    edit_graph(&mut h, |g| {
        g.layers[0].legend.visible = false;
        for plot in &mut g.layers[0].plots {
            plot.decor.trendlines =
                vec![Trendline::new(TrendKind::Linear), Trendline::new(TrendKind::Polynomial { order: 2 })];
        }
    });
    // At 50%, page distances differ from screen distances.
    h.get_by_label("Standard toolbar: Zoom presets").click();
    settle(&mut h);
    h.get_by_label("50%").click();
    settle(&mut h);
    let before = graph(&h).clone();
    let svg_before = argos_plot::render_svg(project(&h), before.id).unwrap();
    let from = on(&h, 0, ObjectKind::TrendlineLabel { plot: 1, trendline: 1 });
    let page_zero = graph_ui(&h).page_point(0.0, 0.0).unwrap();
    let screen_delta = graph_ui(&h).page_point(24.0, -20.0).unwrap() - page_zero;
    let to = from + screen_delta;
    begin_label_drag(&mut h, from, to);
    assert_eq!(*graph(&h), before, "preview does not edit the document");
    h.event(label_button(to, false));
    settle(&mut h);
    let mut expected = before.clone();
    let offset = trends(&h, 1)[1].label_offset_pt;
    assert!((offset.0 - 24.0).abs() < 0.01 && (offset.1 + 20.0).abs() < 0.01, "{offset:?}");
    expected.layers[0].plots[1].decor.trendlines[1].label_offset_pt = offset;
    assert_eq!(*graph(&h), expected, "source points, fit options and every other label stay unchanged");
    assert_eq!(h.state().doc.undo_label(), Some("Move objects"));
    let svg_after = argos_plot::render_svg(project(&h), before.id).unwrap();
    assert_ne!(svg_after, svg_before);
    menu(&mut h, "Edit", "Undo Move objects");
    assert_eq!(*graph(&h), before);
    assert_eq!(argos_plot::render_svg(project(&h), before.id).unwrap(), svg_before);
    assert_eq!(h.state().doc.undo_label(), Some("Test edit"), "one history step for the complete drag");
    menu(&mut h, "Edit", "Redo Move objects");
    assert_eq!(*graph(&h), expected);
    assert_eq!(argos_plot::render_svg(project(&h), before.id).unwrap(), svg_after);
    let label = on(&h, 0, ObjectKind::TrendlineLabel { plot: 1, trendline: 1 });
    right_click_at(&mut h, label);
    assert!(h.query_by_label("Edit Trendline...").is_some(), "label context belongs to its plot");
}

#[test]
fn escape_and_document_edits_cancel_a_trendline_label_drag() {
    let mut h = start(vec![data_file("trend-label-cancel")]);
    edit_graph(&mut h, |g| {
        g.layers[0].legend.visible = false;
        g.layers[0].plots[0].decor.trendlines = vec![Trendline::new(TrendKind::Linear)];
    });
    let original = graph(&h).clone();
    let from = on(&h, 0, ObjectKind::TrendlineLabel { plot: 0, trendline: 0 });
    let to = from + egui::vec2(35.0, 25.0);
    begin_label_drag(&mut h, from, to);
    h.key_press(egui::Key::Escape);
    h.step();
    h.event(label_button(to, false));
    settle(&mut h);
    assert_eq!(*graph(&h), original);
    assert_eq!(h.state().doc.undo_label(), Some("Test edit"));
    begin_label_drag(&mut h, from, to);
    edit_graph(&mut h, |g| g.layers[0].plots[0].decor.trendlines.clear());
    let removed = graph(&h).clone();
    let revision = h.state().doc.revision();
    h.event(label_button(to, false));
    settle(&mut h);
    assert_eq!(*graph(&h), removed, "a stale drag cannot recreate a removed label");
    assert_eq!(h.state().doc.revision(), revision);
}

fn show_plot_toolbar(h: &mut Harness<'static, ArgosApp>, plot: usize) {
    pause(h);
    let at = on(h, 0, ObjectKind::Plot(plot));
    click_at(h, at);
    assert!(h.query_by_label("Add Trendline...").is_some(), "single-plot Mini Toolbar");
}

#[test]
fn mini_toolbar_adds_to_the_clicked_plot_with_cancel_and_one_undo_step() {
    let mut h = start(vec![data_file("trend-mini-toolbar")]);
    let before = graph(&h).clone();
    let page_and_content = graph_ui(&h).page_and_content().unwrap();
    let revision = h.state().doc.revision();
    show_plot_toolbar(&mut h, 1);
    assert_eq!(graph_ui(&h).page_and_content().unwrap(), page_and_content, "toolbar leaves page geometry intact");
    assert_eq!(h.state().doc.revision(), revision, "showing the toolbar does not edit the project");
    click(&mut h, "Add Trendline...");
    assert!(h.state().trendline.is_some());
    click(&mut h, "Cancel");
    assert_eq!(*graph(&h), before);
    assert_eq!(h.state().doc.revision(), revision);
    show_plot_toolbar(&mut h, 1);
    click(&mut h, "Add Trendline...");
    click(&mut h, "Type");
    click(&mut h, "Polynomial");
    click(&mut h, "OK");
    assert!(trends(&h, 0).is_empty());
    assert_eq!(trends(&h, 1), vec![Trendline::new(TrendKind::Polynomial { order: 2 })]);
    let after = graph(&h).clone();
    assert_eq!(h.state().doc.undo_label(), Some("Add trendline"));
    menu(&mut h, "Edit", "Undo Add trendline");
    assert_eq!(*graph(&h), before);
    menu(&mut h, "Edit", "Redo Add trendline");
    assert_eq!(*graph(&h), after);
}

#[test]
fn mini_toolbar_dismissal_and_stale_selection_never_add_history() {
    let mut h = start(vec![data_file("trend-mini-dismiss")]);
    let revision = h.state().doc.revision();
    show_plot_toolbar(&mut h, 0);
    key(&mut h, egui::Key::Escape);
    assert!(h.query_by_label("Add Trendline...").is_none());
    show_plot_toolbar(&mut h, 0);
    let axis = on(&h, 0, ObjectKind::XAxis);
    click_at(&mut h, axis);
    assert!(h.query_by_label("Add Trendline...").is_none());
    assert_eq!(h.state().doc.revision(), revision);
    show_plot_toolbar(&mut h, 0);
    edit_graph(&mut h, |g| g.layers[0].legend.visible = false);
    assert!(h.query_by_label("Add Trendline...").is_none(), "document edits dismiss a stale target");
    let revision = h.state().doc.revision();
    show_plot_toolbar(&mut h, 0);
    h.get_by_label("Tools toolbar: Data Reader").click();
    settle(&mut h);
    assert!(h.query_by_label("Add Trendline...").is_none());
    assert_eq!(h.state().doc.revision(), revision);
    assert!(trends(&h, 0).is_empty() && trends(&h, 1).is_empty());
}

#[test]
fn clicking_a_fitted_curve_edits_its_own_plot_last_trendline_in_one_step() {
    let mut h = start(vec![data_file("trend-curve-toolbar")]);
    edit_graph(&mut h, |g| {
        g.layers[0].legend.visible = false;
        for p in &mut g.layers[0].plots {
            p.decor.trendlines = vec![Trendline::new(TrendKind::Linear)];
        }
    });
    let from = on(&h, 0, ObjectKind::TrendlineLabel { plot: 1, trendline: 0 });
    let to = from + egui::vec2(18.0, 11.0);
    begin_label_drag(&mut h, from, to);
    h.event(label_button(to, false));
    settle(&mut h);
    assert_ne!(trends(&h, 1)[0].label_offset_pt, (0.0, 0.0));
    let before = graph(&h).clone();
    let revision = h.state().doc.revision();
    let open = |h: &mut Harness<'static, ArgosApp>| {
        pause(h);
        let page = graph_ui(h).page_and_content().unwrap();
        let at = on(h, 0, ObjectKind::TrendlineCurve { plot: 1, trendline: 0 });
        click_at(h, at);
        assert_eq!(graph_ui(h).page_and_content().unwrap(), page);
        assert!(h.query_by_label("Edit Trendline...").is_some());
        click(h, "Edit Trendline...");
    };
    open(&mut h);
    click(&mut h, "Cancel");
    assert_eq!(*graph(&h), before);
    assert_eq!(h.state().doc.revision(), revision);
    open(&mut h);
    click(&mut h, "Show R\u{b2}");
    click(&mut h, "OK");
    let mut expected = before.clone();
    expected.layers[0].plots[1].decor.trendlines[0].show_r2 = false;
    assert_eq!(*graph(&h), expected, "the other plot and all curve/style inputs remain unchanged");
    assert_eq!(h.state().doc.undo_label(), Some("Edit trendline"));
    menu(&mut h, "Edit", "Undo Edit trendline");
    assert_eq!(*graph(&h), before);
    menu(&mut h, "Edit", "Redo Edit trendline");
    assert_eq!(*graph(&h), expected);
}

fn earlier_curve_editor() -> Harness<'static, ArgosApp> {
    let path = data_file("trend-earlier-curve");
    std::fs::write(&path, "t,up,down\n0,0,3\n1,1,4\n2,4,5\n3,9,6\n4,16,7\n5,25,8\n").unwrap();
    let mut h = start(vec![path]);
    edit_graph(&mut h, |g| {
        g.layers[0].legend.visible = false;
        let mut first = Trendline::new(TrendKind::Linear);
        first.label_offset_pt = (21.0, 13.0);
        g.layers[0].plots[0].decor.trendlines = vec![first, Trendline::new(TrendKind::Polynomial { order: 2 })];
        g.layers[0].plots[1].decor.trendlines = vec![Trendline::new(TrendKind::Linear)];
    });
    h
}

fn open_earlier_curve(h: &mut Harness<'static, ArgosApp>) {
    pause(h);
    let page = graph_ui(h).page_and_content().unwrap();
    let at = on(h, 0, ObjectKind::TrendlineCurve { plot: 0, trendline: 0 });
    click_at(h, at);
    assert!(h.query_by_label("Edit Trendline...").is_some(), "the earlier fitted curve has an Edit toolbar entry");
    assert_eq!(graph_ui(h).page_and_content().unwrap(), page);
    click(h, "Edit Trendline...");
    assert!(h.state().trendline.is_some());
    assert!(h.query_by_label("Order").is_none(), "the selected linear curve is loaded, not the last polynomial");
}

#[test]
fn an_earlier_fitted_curve_edits_only_its_own_settings_with_cancel_and_undo() {
    let mut h = earlier_curve_editor();
    let before = graph(&h).clone();
    let svg_before = argos_plot::render_svg(project(&h), before.id).unwrap();
    let revision = h.state().doc.revision();
    open_earlier_curve(&mut h);
    click(&mut h, "Cancel");
    assert_eq!(*graph(&h), before);
    assert_eq!(h.state().doc.revision(), revision);
    open_earlier_curve(&mut h);
    click(&mut h, "Show R\u{b2}");
    click(&mut h, "OK");
    let mut expected = before.clone();
    expected.layers[0].plots[0].decor.trendlines[0].show_r2 = false;
    assert_eq!(*graph(&h), expected, "the last curve, other plot and dragged label offset are preserved");
    assert_eq!(h.state().doc.undo_label(), Some("Edit trendline"));
    let svg_after = argos_plot::render_svg(project(&h), before.id).unwrap();
    assert_ne!(svg_after, svg_before);
    menu(&mut h, "Edit", "Undo Edit trendline");
    assert_eq!(*graph(&h), before);
    assert_eq!(argos_plot::render_svg(project(&h), before.id).unwrap(), svg_before);
    menu(&mut h, "Edit", "Redo Edit trendline");
    assert_eq!(*graph(&h), expected);
    assert_eq!(argos_plot::render_svg(project(&h), before.id).unwrap(), svg_after);
}

#[test]
fn document_changes_cancel_specific_and_add_trendline_drafts() {
    let mut h = earlier_curve_editor();
    open_earlier_curve(&mut h);
    edit_graph(&mut h, |g| {
        g.layers[0].plots[0].decor.trendlines.remove(0);
    });
    let replacement = graph(&h).clone();
    let revision = h.state().doc.revision();
    settle(&mut h);
    assert!(h.state().trendline.is_none(), "the remaining polynomial cannot receive the removed linear curve's draft");
    assert_eq!(*graph(&h), replacement);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(h.state().doc.undo_label(), Some("Test edit"));

    show_plot_toolbar(&mut h, 1);
    click(&mut h, "Add Trendline...");
    assert!(h.state().trendline.is_some());
    edit_graph(&mut h, |g| g.layers[0].legend.visible = true);
    let changed = graph(&h).clone();
    let revision = h.state().doc.revision();
    settle(&mut h);
    assert!(h.state().trendline.is_none(), "a document edit also cancels an Add draft");
    assert_eq!(*graph(&h), changed);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(trends(&h, 1).len(), 1, "no stale addition");
}

#[test]
fn stale_or_invalid_specific_curve_actions_do_not_open_another_editor() {
    let mut h = earlier_curve_editor();
    let old_revision = h.state().doc.revision();
    edit_graph(&mut h, |g| g.layers[0].plots[0].decor.trendlines.swap(0, 1));
    let changed = graph(&h).clone();
    let revision = h.state().doc.revision();
    let ctx = egui::Context::default();
    h.state_mut().apply(
        Action::EditTrendline { graph: changed.id, layer: 0, plot: 0, trendline: 0, revision: old_revision },
        &ctx,
    );
    assert!(h.state().trendline.is_none(), "an old toolbar action cannot follow a reordered index");
    h.state_mut()
        .apply(Action::EditTrendline { graph: changed.id, layer: 0, plot: 0, trendline: usize::MAX, revision }, &ctx);
    assert!(h.state().trendline.is_none(), "an invalid index never falls back to the last curve");
    assert_eq!(*graph(&h), changed);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(h.state().doc.undo_label(), Some("Test edit"));
}

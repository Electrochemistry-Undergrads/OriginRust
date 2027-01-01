//! Graph > Add Straight Line... (T67).

use super::*;
use argos_core::straight_line::StraightLine;

fn lines(h: &Harness<'static, ArgosApp>) -> Vec<StraightLine> {
    graph(h).layers[0].straight_lines.clone()
}

/// The first layer's X and Y range.
fn ranges(h: &Harness<'static, ArgosApp>) -> ((f64, f64), (f64, f64)) {
    let g = &argos_plot::layout_geometry(project(h), graph(h).id).unwrap()[0];
    ((g.x.min, g.x.max), (g.y.min, g.y.max))
}

/// The screen position of the data point `(x, y)` of the first layer.
fn data_point(h: &Harness<'static, ArgosApp>, x: f64, y: f64) -> egui::Pos2 {
    let g = &argos_plot::layout_geometry(project(h), graph(h).id).unwrap()[0];
    let (px, py) = g.data_to_page(x, y);
    graph_ui(h).page_point(px, py).unwrap()
}

fn open_dialog(h: &mut Harness<'static, ArgosApp>) {
    menu(h, "Graph", "Add Straight Line...");
    assert!(h.state().straight_line_dialog.is_some(), "the Add Straight Line window opened");
}

#[test]
fn the_menu_opens_the_window_and_ok_adds_a_vertical_line_in_one_undo_step() {
    let mut h = start(vec![data_file("sline-add")]);
    assert!(lines(&h).is_empty());
    let ((x0, x1), (y0, y1)) = ranges(&h);
    let at = (x0 + x1) / 2.0;
    open_dialog(&mut h);
    type_into_text_window(&mut h, &format!("{at}"), true);
    click(&mut h, "OK");
    assert!(h.state().straight_line_dialog.is_none());
    let l = lines(&h);
    assert_eq!(l.len(), 1);
    assert!(l[0].vertical);
    assert!((l[0].value - at).abs() < 1e-9);
    assert_eq!(l[0].name, "vline");
    assert_eq!(l[0].span, Some((y0, y1)), "the ends are the Y range of the moment");
    assert!(l[0].show_label && l[0].selectable);
    assert_eq!(h.state().doc.undo_label(), Some("Add straight line"));
    menu(&mut h, "Edit", "Undo Add straight line");
    assert!(lines(&h).is_empty());
    menu(&mut h, "Edit", "Redo Add straight line");
    assert_eq!(lines(&h).len(), 1);
}

#[test]
fn a_horizontal_line_takes_the_x_range_and_the_next_name() {
    let mut h = start(vec![data_file("sline-h")]);
    let ((x0, x1), (y0, y1)) = ranges(&h);
    open_dialog(&mut h);
    click(&mut h, "Horizontal");
    type_into_text_window(&mut h, &format!("{}", (y0 + y1) / 2.0), true);
    click(&mut h, "OK");
    let l = lines(&h);
    assert_eq!(l.len(), 1);
    assert!(!l[0].vertical);
    assert_eq!(l[0].name, "hline");
    assert_eq!(l[0].span, Some((x0, x1)));
    // A second vertical line is named vline, a third vline1.
    for want in ["vline", "vline1"] {
        open_dialog(&mut h);
        click(&mut h, "OK");
        assert_eq!(lines(&h).last().unwrap().name, want);
    }
    assert_eq!(lines(&h).len(), 3);
}

#[test]
fn cancel_and_a_value_that_is_not_a_number_add_nothing() {
    let mut h = start(vec![data_file("sline-cancel")]);
    let before = h.state().doc.undo_label().map(str::to_string);
    open_dialog(&mut h);
    click(&mut h, "Cancel");
    assert!(h.state().straight_line_dialog.is_none());
    assert!(lines(&h).is_empty());
    open_dialog(&mut h);
    type_into_text_window(&mut h, "abc", true);
    click(&mut h, "OK");
    assert!(h.state().straight_line_dialog.is_some(), "the window stays with its message");
    assert!(lines(&h).is_empty());
    click(&mut h, "Cancel");
    assert_eq!(h.state().doc.undo_label().map(str::to_string), before);
}

#[test]
fn a_click_selects_a_line_and_delete_removes_it_in_one_undo_step() {
    let mut h = start(vec![data_file("sline-del")]);
    let ((x0, x1), (y0, y1)) = ranges(&h);
    let at = (x0 + x1) / 2.0;
    open_dialog(&mut h);
    type_into_text_window(&mut h, &format!("{at}"), true);
    click(&mut h, "OK");
    // the label above the frame (Top): nothing else is there; on the frame plots and axes come first
    let on_line = data_point(&h, at, y1 + 0.05 * (y1 - y0));
    click_at(&mut h, on_line);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::StraightLine(0))));
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(lines(&h).is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Delete straight line"));
    menu(&mut h, "Edit", "Undo Delete straight line");
    assert_eq!(lines(&h).len(), 1);
}

#[test]
fn a_line_that_is_not_selectable_takes_no_click() {
    let mut h = start(vec![data_file("sline-nosel")]);
    let ((x0, x1), (y0, y1)) = ranges(&h);
    let at = (x0 + x1) / 2.0;
    let g = graph(&h).id;
    h.state_mut().doc.apply("Add straight line", |p| {
        let l = StraightLine { selectable: false, ..StraightLine::new(true, at) };
        p.graph_mut(g).unwrap().layers[0].straight_lines.push(l);
    });
    settle(&mut h);
    // the label above the frame (Top): nothing else is there; on the frame plots and axes come first
    let on_line = data_point(&h, at, y1 + 0.05 * (y1 - y0));
    click_at(&mut h, on_line);
    assert_ne!(graph_ui(&h).selected, Some((0, ObjectKind::StraightLine(0))));
    drag(&mut h, on_line, on_line + egui::vec2(45.0, 0.0));
    assert_eq!(lines(&h)[0].value, at);
}

#[test]
fn a_moveable_vertical_line_follows_a_log_axis_in_one_undo_step() {
    let mut h = start(vec![data_file("sline-drag-log")]);
    edit_graph(&mut h, |g| {
        let x = &mut g.layers[0].x_axis;
        x.scale = argos_core::graph::ScaleKind::Log10;
        x.min = Some(1.0);
        x.max = Some(100.0);
    });
    let (_, (y0, y1)) = ranges(&h);
    open_dialog(&mut h);
    assert!(!h.get_by_label("Moveable").accesskit_node().is_disabled());
    type_into_text_window(&mut h, "2", true);
    click(&mut h, "OK");
    let original = lines(&h);
    let label_y = y1 + 0.05 * (y1 - y0);
    let from = data_point(&h, 2.0, label_y);
    let to = data_point(&h, 20.0, label_y - 0.03 * (y1 - y0));
    drag(&mut h, from, to);
    let moved = lines(&h);
    assert!((moved[0].value - 20.0).abs() < 1e-4, "{}", moved[0].value);
    assert_eq!(moved[0].span, original[0].span);
    assert_eq!(h.state().doc.undo_label(), Some("Move straight line"));
    menu(&mut h, "Edit", "Undo Move straight line");
    assert_eq!(lines(&h), original);
    menu(&mut h, "Edit", "Redo Move straight line");
    assert_eq!(lines(&h), moved);
}

#[test]
fn moveable_controls_horizontal_drag_and_escape_cancels_it() {
    let mut h = start(vec![data_file("sline-drag-h")]);
    let ((x0, x1), (y0, y1)) = ranges(&h);
    let x = x0 + 0.7 * (x1 - x0);
    let y = y0 + 0.7 * (y1 - y0);
    let gap = 0.05 * (y1 - y0);
    open_dialog(&mut h);
    type_into_text_window(&mut h, &format!("{y}"), true);
    click(&mut h, "Horizontal");
    click(&mut h, "Moveable");
    click(&mut h, "OK");
    let fixed = lines(&h);
    assert!(!fixed[0].vertical);
    assert_eq!(fixed[0].value, y);
    assert!(!fixed[0].movable);
    let from = data_point(&h, x, y);
    let to = data_point(&h, x - 0.1 * (x1 - x0), y - 2.0 * gap);
    drag(&mut h, from, to);
    assert_eq!(lines(&h), fixed);
    assert_eq!(h.state().doc.undo_label(), Some("Add straight line"));

    double_click_at(&mut h, from);
    assert!(h.state().straight_line_dialog.is_some(), "double-clicked the horizontal line");
    click(&mut h, "Moveable");
    click(&mut h, "OK");
    let moveable = lines(&h);
    assert!(moveable[0].movable);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(button(from, true));
    h.step();
    h.event(egui::Event::PointerMoved(to));
    h.step();
    assert_eq!(lines(&h), moveable, "preview keeps the model until release");
    h.key_press(egui::Key::Escape);
    h.step();
    h.event(button(to, false));
    settle(&mut h);
    assert_eq!(lines(&h), moveable);
    assert_eq!(h.state().doc.undo_label(), Some("Edit straight line"));

    drag(&mut h, from, to);
    let moved = lines(&h);
    assert!((moved[0].value - (y - 2.0 * gap)).abs() < 1e-4, "{}", moved[0].value);
    assert_eq!(moved[0].span, moveable[0].span);
    assert_eq!(h.state().doc.undo_label(), Some("Move straight line"));
}

#[test]
fn double_click_edits_the_line_in_one_undo_step() {
    let mut h = start(vec![data_file("sline-edit")]);
    let ((x0, x1), (y0, y1)) = ranges(&h);
    let at = (x0 + x1) / 2.0;
    open_dialog(&mut h);
    type_into_text_window(&mut h, &format!("{at}"), true);
    click(&mut h, "OK");
    // the label above the frame (Top): nothing else is there; on the frame plots and axes come first
    let on_line = data_point(&h, at, y1 + 0.05 * (y1 - y0));
    double_click_at(&mut h, on_line);
    assert!(h.state().straight_line_dialog.is_some(), "double click opens the window");
    let new = x0 + (x1 - x0) * 0.25;
    type_into_text_window(&mut h, &format!("{new}"), true);
    click(&mut h, "OK");
    assert!(h.state().straight_line_dialog.is_none());
    let l = lines(&h);
    assert_eq!(l.len(), 1, "OK replaces the line");
    assert!((l[0].value - new).abs() < 1e-9);
    assert_eq!(l[0].name, "vline");
    assert_eq!(h.state().doc.undo_label(), Some("Edit straight line"));
    menu(&mut h, "Edit", "Undo Edit straight line");
    assert!((lines(&h)[0].value - at).abs() < 1e-9);
}

#[test]
fn an_ec50_style_line_keeps_its_label_number_and_name_through_ok() {
    // T398: a line marked as an EC50 (its label shows the dose) opens with that label and keeps it on OK.
    let mut h = start(vec![data_file("sline-ec50")]);
    let ((x0, x1), (y0, y1)) = ranges(&h);
    let at = (x0 + x1) / 2.0;
    let id = graph(&h).id;
    let line = StraightLine {
        label_number: argos_core::straight_line::LabelNumber::PowerOfTen,
        label_name: "EC50".into(),
        ..StraightLine::new(true, at)
    };
    h.state_mut().doc.apply("Mark EC50", |p| p.graph_mut(id).unwrap().layers[0].straight_lines.push(line));
    let on_line = data_point(&h, at, y1 + 0.05 * (y1 - y0));
    double_click_at(&mut h, on_line);
    assert!(h.state().straight_line_dialog.is_some(), "double click opens the window");
    click(&mut h, "OK");
    let l = lines(&h);
    assert_eq!(l.len(), 1);
    assert_eq!(
        (l[0].label_name.as_str(), l[0].label_number),
        ("EC50", argos_core::straight_line::LabelNumber::PowerOfTen)
    );
}

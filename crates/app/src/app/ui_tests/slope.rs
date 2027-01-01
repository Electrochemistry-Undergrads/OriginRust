use super::*;
use crate::app::ui_tests::trendline::{begin_label_drag, label_button};

fn slopes(h: &Harness<'static, ArgosApp>) -> Vec<argos_core::graph::SlopeAnnotation> {
    graph(h).layers[0].slopes.clone()
}

/// The screen position of the data point `(x, y)` of the first layer.
fn data_point(h: &Harness<'static, ArgosApp>, x: f64, y: f64) -> egui::Pos2 {
    let g = &argos_plot::layout_geometry(project(h), graph(h).id).unwrap()[0];
    let (px, py) = g.data_to_page(x, y);
    graph_ui(h).page_point(px, py).unwrap()
}

#[test]
fn two_clicks_with_the_slope_tool_add_one_annotation_and_delete_and_undo_work() {
    let mut h = start(vec![data_file("slope-tool")]);
    h.get_by_label("Tools toolbar: Slope").click();
    settle(&mut h);
    assert!(graph_ui(&h).slope_tool, "the tool is on");
    // The first click picks the point (t = 1), the second a point of the same plot (t = 4).
    let a = data_point(&h, 1.0, 2.5);
    click_at(&mut h, a + egui::vec2(3.0, 2.0));
    assert!(slopes(&h).is_empty(), "one point is not an annotation yet");
    assert_eq!(graph_ui(&h).slope_first.map(|p| p.row), Some(0));
    assert!(h.state().status.contains("second point"), "{}", h.state().status);
    let b = data_point(&h, 4.0, 8.5);
    click_at(&mut h, b);
    let s = slopes(&h);
    assert_eq!(s.len(), 1);
    assert_eq!((s[0].row_a, s[0].row_b), (0, 3));
    assert_eq!(s[0].plot, graph(&h).layers[0].plots[0].y);
    assert!(s[0].show_legs && s[0].color.is_none());
    assert_eq!(s[0].decimal_places, Some(2));
    assert!(!graph_ui(&h).slope_tool, "the tool returns to the Pointer");
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Slope(0))));
    assert_eq!(h.state().doc.undo_label(), Some("Add slope annotation"));
    // Undo takes it away and Redo brings it back.
    menu(&mut h, "Edit", "Undo Add slope annotation");
    assert!(slopes(&h).is_empty());
    menu(&mut h, "Edit", "Redo Add slope annotation");
    assert_eq!(slopes(&h).len(), 1);
    // Select it with a click on its segment's middle, then Delete removes it; Undo restores it.
    let mid = data_point(&h, 2.5, 5.5);
    click_at(&mut h, mid);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Slope(0))));
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(slopes(&h).is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Delete slope annotation"));
    menu(&mut h, "Edit", "Undo Delete slope annotation");
    assert_eq!(slopes(&h).len(), 1);
}

#[test]
fn escape_cancels_the_slope_tool_and_a_click_far_from_data_picks_nothing() {
    let mut h = start(vec![data_file("slope-esc")]);
    h.get_by_label("Tools toolbar: Slope").click();
    settle(&mut h);
    let far = frame_point(&h, 0.5, 0.02);
    click_at(&mut h, far);
    assert!(graph_ui(&h).slope_first.is_none(), "no data point within reach");
    let second = data_point(&h, 2.0, 4.5);
    click_at(&mut h, second);
    assert!(graph_ui(&h).slope_first.is_some());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(!graph_ui(&h).slope_tool && graph_ui(&h).slope_first.is_none());
    assert!(slopes(&h).is_empty());
    assert_ne!(h.state().doc.undo_label(), Some("Add slope annotation"));
}

#[test]
fn double_clicking_an_annotation_opens_its_properties_and_the_change_is_one_undo_step() {
    let mut h = start(vec![data_file("slope-props")]);
    graph_mut_layer(&mut h);
    let at = data_point(&h, 2.5, 5.5);
    double_click_at(&mut h, at);
    assert!(h.state().slope_dialog.is_some(), "the properties window opened");
    click(&mut h, "Show Legs");
    click(&mut h, "OK");
    assert!(!slopes(&h)[0].show_legs);
    assert_eq!(h.state().doc.undo_label(), Some("Edit slope annotation"));
    menu(&mut h, "Edit", "Undo Edit slope annotation");
    assert!(slopes(&h)[0].show_legs);
}

#[test]
fn slope_decimal_places_apply_as_one_undo_step_and_cancel_keeps_the_applied_value() {
    let mut h = start(vec![data_file("slope-decimals")]);
    graph_mut_layer(&mut h);
    let before = graph(&h).clone();
    let at = data_point(&h, 2.5, 5.5);
    double_click_at(&mut h, at);
    h.get_by_label("Fixed decimal places");
    type_into_number(&mut h, 1, "3");
    click(&mut h, "Apply");
    let mut expected = before.clone();
    expected.layers[0].slopes[0].decimal_places = Some(3);
    assert_eq!(*graph(&h), expected);
    let svg = argos_plot::render_svg(project(&h), expected.id).unwrap();
    assert!(svg.contains("slope = 2.000"), "the exported label uses the applied precision");
    assert_eq!(h.state().doc.undo_label(), Some("Edit slope annotation"));
    let revision = h.state().doc.revision();
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.revision(), revision, "applying the same precision changes nothing");
    type_into_number(&mut h, 1, "6");
    click(&mut h, "Cancel");
    assert_eq!(*graph(&h), expected, "Cancel discards only the pending edit");
    menu(&mut h, "Edit", "Undo Edit slope annotation");
    assert_eq!(*graph(&h), before);
    menu(&mut h, "Edit", "Redo Edit slope annotation");
    assert_eq!(*graph(&h), expected);
}

#[test]
fn legacy_slope_precision_is_retained_until_fixed_decimal_places_are_chosen() {
    let mut h = start(vec![data_file("slope-legacy-decimals")]);
    graph_mut_layer(&mut h);
    let g = graph(&h).id;
    h.state_mut().doc.apply("Legacy slope", |p| {
        p.graph_mut(g).unwrap().layers[0].slopes[0].decimal_places = None;
    });
    settle(&mut h);
    let before = graph(&h).clone();
    let at = data_point(&h, 2.5, 5.5);
    double_click_at(&mut h, at);
    h.get_by_label("Fixed decimal places");
    click(&mut h, "OK");
    assert_eq!(*graph(&h), before, "opening and accepting preserves the old label format");
    double_click_at(&mut h, at);
    click(&mut h, "Fixed decimal places");
    type_into_number(&mut h, 1, "0");
    click(&mut h, "OK");
    assert_eq!(slopes(&h)[0].decimal_places, Some(0));
    menu(&mut h, "Edit", "Undo Edit slope annotation");
    assert_eq!(*graph(&h), before);
}

/// Adds a slope between rows 1 and 4 to the first graph's plot.
fn graph_mut_layer(h: &mut Harness<'static, ArgosApp>) {
    let y = graph(h).layers[0].plots[0].y;
    let g = graph(h).id;
    h.state_mut().doc.apply("Add slope annotation", |p| {
        p.graph_mut(g).unwrap().layers[0].slopes.push(argos_core::graph::SlopeAnnotation::new(y, 0, 3));
    });
    settle(h);
}

#[test]
fn the_slope_tool_ignores_unusable_plots_and_refuses_a_masked_second_point() {
    let mut h = start(vec![data_file("slope-refuse")]);
    let y = graph(&h).layers[0].plots[0].y;
    let g = graph(&h).id;
    // A plot without one point per row: the click is ignored and the status bar says why.
    h.state_mut().doc.apply("Histogram", |p| {
        p.graph_mut(g).unwrap().layers[0].plots[0].kind = argos_core::graph::PlotKind::Histogram;
    });
    settle(&mut h);
    h.get_by_label("Tools toolbar: Slope").click();
    settle(&mut h);
    let at = data_point(&h, 1.0, 2.5);
    click_at(&mut h, at);
    assert!(graph_ui(&h).slope_first.is_none(), "no first point on a histogram");
    assert!(h.state().status.contains("Slopes need a plot with one point per row"), "{}", h.state().status);
    assert!(slopes(&h).is_empty());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    // A masked second point is refused; the first point stays picked.
    h.state_mut().doc.apply("Scatter", |p| {
        p.graph_mut(g).unwrap().layers[0].plots[0].kind = argos_core::graph::PlotKind::Scatter;
        p.column_mut(y).unwrap().mask.insert(3);
    });
    settle(&mut h);
    h.get_by_label("Tools toolbar: Slope").click();
    settle(&mut h);
    let a = data_point(&h, 1.0, 2.5);
    click_at(&mut h, a);
    assert_eq!(graph_ui(&h).slope_first.map(|p| p.row), Some(0));
    let b = data_point(&h, 4.0, 8.5);
    click_at(&mut h, b);
    assert!(slopes(&h).is_empty(), "a masked point cannot end a slope");
    assert!(graph_ui(&h).slope_tool && graph_ui(&h).slope_first.is_some());
    assert!(h.state().status.contains("Row 4"), "{}", h.state().status);
}

/// The screen point of the middle of the slope's label (its drawn box, page points).
fn slope_label_point(h: &Harness<'static, ArgosApp>, slope: usize) -> egui::Pos2 {
    let scene = argos_plot::graph_scene(project(h), graph(h).id).unwrap();
    let object =
        scene.layers[0].objects.iter().find(|o| o.kind == ObjectKind::Slope(slope)).expect("the slope is drawn");
    let b = object.boxes[0];
    graph_ui(h).page_point(b.x + b.w / 2.0, b.y + b.h / 2.0).unwrap()
}

#[test]
fn dragging_a_slope_label_moves_only_the_label_and_undo_restores_the_drawing() {
    // T52: the label of a slope annotation follows a drag; the segment stays on the data.
    let mut h = start(vec![data_file("slope-label-drag")]);
    graph_mut_layer(&mut h);
    let before = graph(&h).clone();
    let svg_before = argos_plot::render_svg(project(&h), before.id).unwrap();
    let from = slope_label_point(&h, 0);
    let page_zero = graph_ui(&h).page_point(0.0, 0.0).unwrap();
    let screen_delta = graph_ui(&h).page_point(24.0, -20.0).unwrap() - page_zero;
    let to = from + screen_delta;
    begin_label_drag(&mut h, from, to);
    assert_eq!(*graph(&h), before, "the preview does not edit the document");
    h.event(label_button(to, false));
    settle(&mut h);
    let offset = slopes(&h)[0].label_offset_pt;
    assert!((offset.0 - 24.0).abs() < 0.1 && (offset.1 + 20.0).abs() < 0.1, "{offset:?}");
    let mut expected = before.clone();
    expected.layers[0].slopes[0].label_offset_pt = offset;
    assert_eq!(*graph(&h), expected, "every other field of the graph stays unchanged");
    assert_eq!(h.state().doc.undo_label(), Some("Move objects"));
    assert_ne!(argos_plot::render_svg(project(&h), before.id).unwrap(), svg_before);
    menu(&mut h, "Edit", "Undo Move objects");
    assert_eq!(*graph(&h), before);
    assert_eq!(argos_plot::render_svg(project(&h), before.id).unwrap(), svg_before);
}

#[test]
fn a_press_on_the_slope_segment_does_not_move_its_label_and_escape_cancels_a_label_drag() {
    let mut h = start(vec![data_file("slope-label-segment")]);
    graph_mut_layer(&mut h);
    let before = graph(&h).clone();
    // A drag begun on the segment, a quarter of the way along and away from the label (which sits at
    // its middle), changes nothing.
    let from = data_point(&h, 1.75, 4.0);
    let page_zero = graph_ui(&h).page_point(0.0, 0.0).unwrap();
    let to = from + (graph_ui(&h).page_point(24.0, -20.0).unwrap() - page_zero);
    begin_label_drag(&mut h, from, to);
    h.event(label_button(to, false));
    settle(&mut h);
    assert_eq!(*graph(&h), before, "the segment is not the label");
    assert_ne!(h.state().doc.undo_label(), Some("Move objects"));
    // Escape during a drag of the label cancels it.
    let from = slope_label_point(&h, 0);
    let to = from + (graph_ui(&h).page_point(24.0, -20.0).unwrap() - page_zero);
    begin_label_drag(&mut h, from, to);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    h.event(label_button(to, false));
    settle(&mut h);
    assert_eq!(*graph(&h), before, "Escape cancels the label drag");
}

#[test]
fn a_selected_layer_does_not_move_when_its_slope_label_is_dragged() {
    // T52: a press on a slope label inside a selected layer drags the label, not the layer.
    let mut h = start(vec![data_file("slope-label-layer")]);
    graph_mut_layer(&mut h);
    // A click on an empty part of the frame (bottom right, away from the data) selects the layer.
    let at = frame_point(&h, 0.9, 0.9);
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).layer_drag.selected(), Some(0), "the layer is selected");
    let before = graph(&h).clone();
    let from = slope_label_point(&h, 0);
    let page_zero = graph_ui(&h).page_point(0.0, 0.0).unwrap();
    let to = from + (graph_ui(&h).page_point(24.0, -20.0).unwrap() - page_zero);
    begin_label_drag(&mut h, from, to);
    h.event(label_button(to, false));
    settle(&mut h);
    let offset = slopes(&h)[0].label_offset_pt;
    assert!((offset.0 - 24.0).abs() < 0.1 && (offset.1 + 20.0).abs() < 0.1, "{offset:?}");
    let mut expected = before.clone();
    expected.layers[0].slopes[0].label_offset_pt = offset;
    assert_eq!(*graph(&h), expected, "the layer frame is unchanged and only the label offset changed");
    assert_eq!(h.state().doc.undo_label(), Some("Move objects"));
}

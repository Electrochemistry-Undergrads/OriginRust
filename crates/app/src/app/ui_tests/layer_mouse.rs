//! Moving and resizing a layer with the mouse, and Format > Snap Layers to Grid (T752).

use super::*;
use argos_core::graph::{Frame, Graph};
use argos_core::layers::NewLayerKind;

/// An empty spot of the frame of the sample graph: between its curves and its legend.
const BLANK: (f64, f64) = (0.45, 0.2);

/// The sample graph with its layer in a known place, where the labels have room.
fn setup(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(&format!("layer-mouse-{tag}"))]);
    edit_graph(&mut h, |g| g.layers[0].frame = PLACE);
    h
}

const PLACE: Frame = Frame { left: 0.31, top: 0.27, width: 0.45, height: 0.43 };

fn frame(h: &Harness<'static, ArgosApp>, layer: usize) -> Frame {
    graph(h).page_frame(layer)
}

fn selected(h: &Harness<'static, ArgosApp>) -> Option<usize> {
    graph_ui(h).layer_drag.selected()
}

/// The screen point of a point of the page, in page fractions.
fn page_at(h: &Harness<'static, ArgosApp>, x: f64, y: f64) -> egui::Pos2 {
    let p = &graph(h).page;
    graph_ui(h).page_point(x * p.width_pt, y * p.height_pt).unwrap()
}

/// The screen point at fractions of the frame of a layer.
fn layer_at(h: &Harness<'static, ArgosApp>, layer: usize, x: f64, y: f64) -> egui::Pos2 {
    let f = frame(h, layer);
    page_at(h, f.left + x * f.width, f.top + y * f.height)
}

/// A distance on the page, in page fractions, on the screen.
fn by(h: &Harness<'static, ArgosApp>, dx: f64, dy: f64) -> egui::Vec2 {
    page_at(h, dx, dy) - page_at(h, 0.0, 0.0)
}

fn near(a: Frame, b: Frame) {
    let d = [a.left - b.left, a.top - b.top, a.width - b.width, a.height - b.height];
    assert!(d.iter().all(|d| d.abs() < 1e-3), "{a:?} is not {b:?}");
}

fn button(pos: egui::Pos2, pressed: bool, modifiers: egui::Modifiers) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers }
}

fn click_with(h: &mut Harness<'static, ArgosApp>, at: egui::Pos2, modifiers: egui::Modifiers) {
    pause(h);
    for event in [egui::Event::PointerMoved(at), button(at, true, modifiers), button(at, false, modifiers)] {
        h.event_modifiers(event, modifiers);
        h.step();
    }
    settle(h);
}

fn drag_with(h: &mut Harness<'static, ArgosApp>, from: egui::Pos2, to: egui::Pos2, modifiers: egui::Modifiers) {
    for event in [
        egui::Event::PointerMoved(from),
        button(from, true, modifiers),
        egui::Event::PointerMoved(from.lerp(to, 0.5)),
        egui::Event::PointerMoved(to),
        button(to, false, modifiers),
    ] {
        h.event_modifiers(event, modifiers);
        h.step();
    }
    settle(h);
}

/// Selects the layer of the one-layer graph by a click on its empty part.
fn select(h: &mut Harness<'static, ArgosApp>) {
    let at = frame_point(h, BLANK.0, BLANK.1);
    click_at(h, at);
    assert_eq!(selected(h), Some(0));
}

#[test]
fn a_click_selects_the_layer_and_a_drag_moves_it_in_one_undo_step() {
    let mut h = setup("move");
    let at = frame_point(&h, BLANK.0, BLANK.1);
    let revision = h.state().doc.revision();
    // Not selected yet: a drag across the empty part does nothing, as before.
    let to = at + by(&h, 0.1, 0.1);
    drag(&mut h, at, to);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(selected(&h), None);

    select(&mut h);
    assert_eq!(h.state().doc.revision(), revision, "a click changes nothing in the project");
    let to = at + by(&h, 0.1, -0.05);
    drag(&mut h, at, to);
    near(frame(&h, 0), Frame { left: PLACE.left + 0.1, top: PLACE.top - 0.05, ..PLACE });
    assert_eq!(frame(&h, 0).width, PLACE.width, "a move keeps the size exactly");
    assert_eq!(selected(&h), Some(0), "the layer stays selected");
    assert_eq!(h.state().doc.undo_label(), Some("Move layer"));
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(frame(&h, 0), PLACE);
    assert_eq!(h.state().doc.undo_label(), Some("Test edit"));
}

#[test]
fn shift_moves_along_one_axis_and_the_page_edge_stops_the_layer() {
    let mut h = setup("shift");
    select(&mut h);
    let at = layer_at(&h, 0, BLANK.0, BLANK.1);
    let to = at + by(&h, 0.1, 0.03);
    drag_with(&mut h, at, to, egui::Modifiers::SHIFT);
    near(frame(&h, 0), Frame { left: PLACE.left + 0.1, ..PLACE });
    assert_eq!(frame(&h, 0).top, PLACE.top);
    let at = layer_at(&h, 0, BLANK.0, BLANK.1);
    let to = at + by(&h, 0.02, 0.6);
    drag_with(&mut h, at, to, egui::Modifiers::SHIFT);
    near(frame(&h, 0), Frame { left: PLACE.left + 0.1, top: 1.0 - PLACE.height, ..PLACE });
}

#[test]
fn a_corner_and_an_edge_resize_the_layer() {
    let mut h = setup("resize");
    select(&mut h);
    let from = layer_at(&h, 0, 0.0, 0.0);
    let to = from + by(&h, -0.06, 0.05);
    drag(&mut h, from, to);
    let corner = Frame { left: PLACE.left - 0.06, top: PLACE.top + 0.05, width: PLACE.width + 0.06, height: 0.38 };
    near(frame(&h, 0), corner);
    assert_eq!(h.state().doc.undo_label(), Some("Resize layer"));
    // The right edge: only the width changes, wherever the pointer goes up or down.
    let from = layer_at(&h, 0, 1.0, 0.5);
    let to = from + by(&h, 0.08, 0.1);
    drag(&mut h, from, to);
    near(frame(&h, 0), Frame { width: corner.width + 0.08, ..corner });
    ctrl(&mut h, egui::Key::Z);
    near(frame(&h, 0), corner);
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(frame(&h, 0), PLACE);
}

#[test]
fn an_edge_dragged_past_the_other_leaves_a_small_layer_and_ctrl_keeps_the_proportions() {
    let mut h = setup("small");
    select(&mut h);
    let from = layer_at(&h, 0, 1.0, 1.0);
    let to = from + by(&h, 0.09, 0.02);
    drag_with(&mut h, from, to, egui::Modifiers::COMMAND);
    let f = frame(&h, 0);
    assert!((f.width - PLACE.width - 0.09).abs() < 1e-3, "{f:?}");
    assert!((f.width / f.height - PLACE.width / PLACE.height).abs() < 1e-9, "{f:?}");
    let from = layer_at(&h, 0, 1.0, 0.5);
    let to = page_at(&h, 0.05, 0.5);
    drag(&mut h, from, to);
    near(frame(&h, 0), Frame { width: 0.04, ..f });
}

#[test]
fn esc_and_a_changed_project_cancel_the_drag() {
    let mut h = setup("esc");
    select(&mut h);
    let revision = h.state().doc.revision();
    let from = frame_point(&h, BLANK.0, BLANK.1);
    let to = from + by(&h, 0.1, 0.1);
    let none = egui::Modifiers::NONE;
    let press = |h: &mut Harness<'static, ArgosApp>| {
        for event in [egui::Event::PointerMoved(from), button(from, true, none), egui::Event::PointerMoved(to)] {
            h.event(event);
            h.step();
        }
    };
    press(&mut h);
    assert_eq!(h.state().doc.revision(), revision, "nothing changes during the drag");
    h.key_press(egui::Key::Escape);
    h.step();
    h.event(egui::Event::PointerMoved(from.lerp(to, 0.5)));
    h.step();
    h.event(button(to, false, none));
    settle(&mut h);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(selected(&h), Some(0), "the first Esc ends only the drag");

    // The project changes while the button is down: the drag ends and does not write its old place.
    pause(&mut h);
    press(&mut h);
    let other = Frame { left: 0.25, ..PLACE };
    edit_graph(&mut h, move |g| g.layers[0].frame = other);
    h.event(button(to, false, none));
    settle(&mut h);
    assert_eq!(frame(&h, 0), other);
    // The same for an action that comes late.
    let (id, ctx) = (graph(&h).id, h.ctx.clone());
    let late = Action::PlaceLayer { graph: id, layer: 0, revision, frame: PLACE, resize: false };
    h.state_mut().apply(late, &ctx);
    assert_eq!(frame(&h, 0), other);

    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert_eq!(selected(&h), None, "without a drag Esc drops the selection");
}

#[test]
fn a_click_that_makes_another_layer_active_does_only_that() {
    let mut h = setup("activate");
    edit_graph(&mut h, |g| {
        let index = g.add_layer(NewLayerKind::Normal, 0).unwrap();
        g.layers[0].frame = Frame { left: 0.15, top: 0.1, width: 0.75, height: 0.3 };
        g.layers[index].frame = Frame { left: 0.15, top: 0.6, width: 0.75, height: 0.28 };
    });
    let revision = h.state().doc.revision();
    assert_eq!(graph_ui(&h).active_layer, 0);
    let at = layer_at(&h, 1, 0.5, 0.5);
    click_at(&mut h, at);
    assert_eq!((graph_ui(&h).active_layer, selected(&h)), (1, None));
    drag(&mut h, at, at + egui::vec2(30.0, 0.0));
    assert_eq!(h.state().doc.revision(), revision, "and a drag then moves nothing");
    click_at(&mut h, at);
    assert_eq!((graph_ui(&h).active_layer, selected(&h)), (1, Some(1)));
    // A click in the other layer, on an object or beside the layers ends the selection.
    let other = layer_at(&h, 0, BLANK.0, BLANK.1);
    click_at(&mut h, other);
    assert_eq!((graph_ui(&h).active_layer, selected(&h)), (0, None));
    // Alt+click selects a layer at once, also on a plot.
    let on_plot = on(&h, 0, ObjectKind::Plot(0));
    click_with(&mut h, on_plot, egui::Modifiers::ALT);
    assert_eq!((selected(&h), graph_ui(&h).selected), (Some(0), None));
    click_at(&mut h, on_plot);
    assert_eq!((selected(&h), graph_ui(&h).selected), (None, Some((0, ObjectKind::Plot(0)))));
    // One click on the empty part drops the object and selects the active layer.
    let other = layer_at(&h, 0, BLANK.0, BLANK.1);
    click_at(&mut h, other);
    assert_eq!((selected(&h), graph_ui(&h).selected), (Some(0), None));
    click_with(&mut h, at, egui::Modifiers::ALT);
    assert_eq!((graph_ui(&h).active_layer, selected(&h)), (1, Some(1)));
    let beside = page_at(&h, 0.5, 0.99);
    click_at(&mut h, beside);
    assert_eq!(selected(&h), None);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn objects_tools_and_gadgets_keep_their_own_drags() {
    let mut h = setup("tools");
    select(&mut h);
    // The legend inside the selected layer moves, not the layer.
    // (its middle is under the corner handle here, which comes first)
    let from = on(&h, 0, ObjectKind::Legend) + egui::vec2(14.0, 0.0);
    drag(&mut h, from, from + egui::vec2(-20.0, 15.0));
    assert_eq!(frame(&h, 0), PLACE);
    assert_ne!(h.state().doc.undo_label(), Some("Move layer"));
    assert_eq!(selected(&h), None, "the legend is selected instead");

    select(&mut h);
    h.get_by_label("Tools toolbar: Rectangle").click();
    settle(&mut h);
    assert_eq!(selected(&h), None);
    drag_frame(&mut h, (0.1, 0.5), (0.3, 0.7));
    assert_eq!((shapes(&h).len(), frame(&h, 0)), (1, PLACE));

    let id = graph(&h).id;
    let ctx = h.ctx.clone();
    for tool in
        [GraphTool::Pan, GraphTool::ScaleIn, GraphTool::Reader, GraphTool::Data(crate::actions::DataTool::MarkRange)]
    {
        // (Alt: Scale In changes what lies under this point)
        let at = frame_point(&h, BLANK.0, BLANK.1);
        click_with(&mut h, at, egui::Modifiers::ALT);
        assert_eq!(selected(&h), Some(0));
        h.state_mut().apply(Action::GraphTool { graph: id, tool }, &ctx);
        settle(&mut h);
        click_at(&mut h, at);
        drag(&mut h, at, at + egui::vec2(40.0, 20.0));
        assert_eq!((selected(&h), frame(&h, 0)), (None, PLACE), "{tool:?}");
        h.state_mut().apply(Action::GraphTool { graph: id, tool: GraphTool::Pointer }, &ctx);
        h.state_mut().graphs.get_mut(&id).unwrap().whole_page();
        settle(&mut h);
        pause(&mut h);
    }

    menu(&mut h, "Gadgets", "Integrate...");
    assert!(graph_ui(&h).gadget.is_some());
    let at = frame_point(&h, 0.45, 0.02);
    click_at(&mut h, at);
    assert_eq!(selected(&h), None);
}

#[test]
fn linked_layers_follow_and_a_layer_in_the_same_frame_takes_its_parent_along() {
    let mut h = setup("linked");
    edit_graph(&mut h, |g| {
        g.add_layer(NewLayerKind::RightY, 0).unwrap();
        g.add_layer(NewLayerKind::Inset, 0).unwrap();
        g.layers[2].frame = Frame { left: 0.1, top: 0.1, width: 0.3, height: 0.25 };
    });
    let stored: Vec<Frame> = graph(&h).layers.iter().map(|l| l.frame).collect();
    // The right Y layer lies over the first one: they move as one frame, with the inset.
    let at = layer_at(&h, 1, 0.6, 0.15);
    click_with(&mut h, at, egui::Modifiers::ALT);
    assert_eq!(selected(&h), Some(1));
    let to = at + by(&h, 0.05, 0.1);
    drag(&mut h, at, to);
    let moved = Frame { left: PLACE.left + 0.05, top: PLACE.top + 0.1, ..PLACE };
    near(frame(&h, 0), moved);
    near(frame(&h, 1), moved);
    assert_eq!(graph(&h).layers[1].frame, stored[1]);
    assert_eq!(graph(&h).layers[2].frame, stored[2], "the inset keeps its place in the parent");
    // A drag that begins on the inset does not move the selected layer under it.
    let revision = h.state().doc.revision();
    let at = layer_at(&h, 2, 0.5, 0.5);
    drag(&mut h, at, at + egui::vec2(30.0, 10.0));
    assert_eq!(h.state().doc.revision(), revision);
    // The inset moves alone.
    let at = layer_at(&h, 2, 0.5, 0.5);
    let inset = frame(&h, 2);
    click_with(&mut h, at, egui::Modifiers::ALT);
    assert_eq!(selected(&h), Some(2));
    let to = at + by(&h, 0.04, 0.05);
    drag(&mut h, at, to);
    near(frame(&h, 0), moved);
    near(frame(&h, 2), Frame { left: inset.left + 0.04, top: inset.top + 0.05, ..inset });
    assert!(graph(&h).link_parent(2) == Some(0));
}

fn on_grid(v: f64) -> bool {
    (v * 25.0 - (v * 25.0).round()).abs() < 1e-9
}

#[test]
fn snap_layers_to_grid_puts_the_corner_or_the_dragged_edges_on_the_layer_grid() {
    let mut h = setup("snap");
    assert!(!graph(&h).page.style.snap_layers, "off on a new graph");
    menu(&mut h, "Format", "Snap Layers to Grid");
    assert!(graph(&h).page.style.snap_layers);
    assert_eq!(h.state().doc.undo_label(), Some("Snap Layers to Grid"));
    select(&mut h);
    let at = frame_point(&h, BLANK.0, BLANK.1);
    let to = at + by(&h, 0.1, 0.06);
    drag(&mut h, at, to);
    let f = frame(&h, 0);
    // 0.41 and 0.33 are nearest to the lines 0.40 and 0.32
    near(f, Frame { left: 0.4, top: 0.32, ..PLACE });
    assert!(on_grid(f.left) && on_grid(f.top), "{f:?}");
    let from = layer_at(&h, 0, 1.0, 0.5);
    let to = from + by(&h, 0.05, 0.0);
    drag(&mut h, from, to);
    let wide = frame(&h, 0);
    // the right edge goes from 0.85 to 0.90: the line 0.88 or 0.92
    assert!(on_grid(wide.left + wide.width), "{wide:?}");
    assert!((wide.left - f.left).abs() < 1e-9 && (wide.height - f.height).abs() < 1e-9, "the other edges stay");
    menu(&mut h, "Format", "Snap Layers to Grid");
    assert!(!graph(&h).page.style.snap_layers);
    let at = layer_at(&h, 0, BLANK.0, BLANK.1);
    let to = at + by(&h, -0.09, 0.0);
    drag(&mut h, at, to);
    near(frame(&h, 0), Frame { left: 0.31, ..wide });
}

#[test]
fn a_handle_snaps_only_the_edges_the_pointer_moved() {
    let mut h = setup("snap-edges");
    edit_graph(&mut h, |g| g.page.style.snap_layers = true);
    select(&mut h);
    let revision = h.state().doc.revision();
    // The right edge handle straight down, with a point of jitter: nothing changes.
    let from = layer_at(&h, 0, 1.0, 0.5);
    drag(&mut h, from, from + egui::vec2(1.5, 40.0));
    assert_eq!((h.state().doc.revision(), frame(&h, 0)), (revision, PLACE));
    // A corner dragged down: its side edge stays between the grid lines.
    let from = layer_at(&h, 0, 1.0, 1.0);
    let to = from + by(&h, 0.0, 0.05) + egui::vec2(-1.5, 0.0);
    drag(&mut h, from, to);
    let f = frame(&h, 0);
    near(f, Frame { height: 0.76 - PLACE.top, ..PLACE });
    assert!(on_grid(f.top + f.height), "{f:?}");
    ctrl(&mut h, egui::Key::Z);
    // The top left corner: both its edges snap and the other two stay.
    let from = layer_at(&h, 0, 0.0, 0.0);
    let to = from + by(&h, 0.06, -0.05);
    drag(&mut h, from, to);
    let f = frame(&h, 0);
    near(f, Frame { left: 0.36, top: 0.2, width: 0.76 - 0.36, height: 0.7 - 0.2 });
    assert!(on_grid(f.left) && on_grid(f.top), "{f:?}");
}

/// The frame of the first layer as it is drawn, in page fractions.
fn drawn(h: &Harness<'static, ArgosApp>) -> Frame {
    let g = graph(h);
    let f = argos_plot::layout_geometry(project(h), g.id).unwrap()[0].frame;
    let (w, t) = (g.page.width_pt, g.page.height_pt);
    Frame { left: f.x / w, top: f.y / t, width: f.w / w, height: f.h / t }
}

#[test]
fn a_layer_drawn_smaller_for_its_labels_snaps_by_the_edges_that_are_seen() {
    let mut h = setup("snap-small");
    let real = Frame { left: 0.01, ..PLACE };
    edit_graph(&mut h, move |g| {
        g.page.style.snap_layers = true;
        g.layers[0].frame = real;
    });
    let seen = drawn(&h);
    assert!(seen.left > real.left + 0.02 && seen.width < real.width - 0.02, "{seen:?}");
    select(&mut h);
    // A move puts the corner that is seen on the grid and keeps the stored size.
    let at = page_at(&h, seen.left + BLANK.0 * seen.width, seen.top + BLANK.1 * seen.height);
    let to = at + by(&h, 0.2, 0.0);
    drag(&mut h, at, to);
    let f = frame(&h, 0);
    assert!(on_grid(f.left) && (f.left - seen.left - 0.2).abs() < 0.021, "{f:?}");
    assert_eq!((f.width, f.height), (real.width, real.height));
    near(drawn(&h), f);
    ctrl(&mut h, egui::Key::Z);
    // A resize goes on from what is seen: the right edge snaps, the left one stays where it was drawn.
    let from = page_at(&h, seen.left + seen.width, seen.top + seen.height / 2.0);
    let to = from + by(&h, 0.1, 0.0);
    drag(&mut h, from, to);
    let f = frame(&h, 0);
    assert!(on_grid(f.left + f.width) && (f.left - seen.left).abs() < 1e-3, "{f:?}");
    assert!((f.left + f.width - seen.left - seen.width - 0.1).abs() < 0.021, "{f:?}");
}

#[test]
fn a_hidden_linked_layer_follows_without_stopping_the_drag_at_the_page_edge() {
    for hidden in [false, true] {
        let mut h = setup("hidden-follower");
        edit_graph(&mut h, move |g| {
            g.add_layer(NewLayerKind::Inset, 0).unwrap();
            g.layers[1].frame = Frame { left: 1.1, top: 0.4, width: 0.3, height: 0.25 };
            g.layers[1].display.hidden = hidden;
        });
        let inset = graph(&h).layers[1].frame;
        // (the group is drawn smaller to keep the labels of the inset on the page)
        let seen = drawn(&h);
        let at = page_at(&h, seen.left + BLANK.0 * seen.width, seen.top + BLANK.1 * seen.height);
        click_with(&mut h, at, egui::Modifiers::ALT);
        let to = at + by(&h, 0.2, 0.0);
        drag(&mut h, at, to);
        let gone = frame(&h, 0).left - seen.left;
        if hidden {
            assert!((gone - 0.2).abs() < 1e-3, "{gone}");
        } else {
            assert!(gone > 0.0 && gone < 0.15, "{gone}");
        }
        assert_eq!(graph(&h).layers[1].frame, inset, "it keeps its place in the parent");
    }
}

#[test]
fn the_switch_and_the_new_place_are_saved_and_an_old_page_reads_as_off() {
    let dir = save_dir("layer-mouse");
    let path = dir.join("moved.argos");
    let mut h = setup("save");
    menu(&mut h, "Format", "Snap Layers to Grid");
    select(&mut h);
    let from = layer_at(&h, 0, 0.0, 0.0);
    let to = from + by(&h, 0.05, 0.05);
    drag(&mut h, from, to);
    let want: Graph = graph(&h).clone();
    assert_ne!(want.layers[0].frame, PLACE);
    assert!(h.state_mut().save_to(path.clone()));
    let h2 = start(vec![path]);
    let again = project(&h2).graphs().next().unwrap();
    assert!(again.page.style.snap_layers);
    assert_eq!(again.layers[0].frame, want.layers[0].frame);
    let old: argos_core::graph::PageStyle = serde_json::from_str("{}").unwrap();
    assert!(!old.snap_layers);
}

#[test]
fn hidden_layers_are_not_selected_and_round_and_3d_layers_move_like_others() {
    let mut h = setup("kinds");
    select(&mut h);
    edit_graph(&mut h, |g| g.layers[0].display.hidden = true);
    assert_eq!(selected(&h), None);
    let at = page_at(&h, 0.5, 0.35);
    click_with(&mut h, at, egui::Modifiers::ALT);
    assert_eq!(selected(&h), None);
    for coords in
        [argos_core::graph::Coords::Polar(Default::default()), argos_core::graph::Coords::Space3d(Default::default())]
    {
        let mut h = setup("round");
        edit_graph(&mut h, move |g| g.layers[0].coords = coords);
        let at = page_at(&h, PLACE.left + 0.02, PLACE.top + 0.02);
        click_with(&mut h, at, egui::Modifiers::ALT);
        assert_eq!(selected(&h), Some(0));
        // The frame is taken by its edge handle, which no drawing covers.
        let from = page_at(&h, PLACE.left + PLACE.width, PLACE.top + PLACE.height / 2.0);
        let to = from + by(&h, 0.05, 0.0);
        drag(&mut h, from, to);
        near(frame(&h, 0), Frame { width: PLACE.width + 0.05, ..PLACE });
    }
}

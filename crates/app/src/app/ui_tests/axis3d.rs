use super::*;
use argos_core::graph::Space3dScale;
use argos_core::template::Template;

fn apply_cmd(h: &mut Harness<'static, ArgosApp>, cmd: menus::Cmd) {
    let action = menus::resolve(&cmd, &h.state().menu_context()).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(action, &ctx);
    settle(h);
}

#[test]
fn z_axis_opens_the_3d_axis_window_on_a_3d_layer_only_and_sets_the_scale_in_one_step() {
    // T164: Format > Axes > Z Axis... is greyed on a 2D layer.
    let mut h = start(vec![data_file("axis3d")]);
    assert!(menus::resolve(&menus::Cmd::ZAxis, &h.state().menu_context()).is_err());
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    let g = project(&h).graphs().last().unwrap().id;
    // On the 3D layer it opens the 3D Axis window on Z.
    apply_cmd(&mut h, menus::Cmd::ZAxis);
    assert_eq!(h.state().axis3d.as_ref().map(|d| d.dim), Some(2));
    assert!(h.query_by_label("Increment").is_some());
    let z = Space3dScale { from: Some(-10.0), to: Some(10.0), step: Some(5.0) };
    h.state_mut().axis3d.as_mut().unwrap().scales[2] = z;
    click(&mut h, "OK");
    assert!(h.state().axis3d.is_none());
    let scales =
        |h: &Harness<'static, ArgosApp>| project(h).graph(g).unwrap().layers[0].coords.space3d().unwrap().scales;
    assert_eq!(scales(&h)[2], z);
    assert_eq!(h.state().doc.undo_label(), Some("3D Axis"));
    menu(&mut h, "Edit", "Undo 3D Axis");
    assert_eq!(scales(&h)[2], Space3dScale::default());
    // T172: the window also turns and tilts the view, in the same undo step.
    apply_cmd(&mut h, menus::Cmd::ZAxis);
    assert!(h.query_by_label("Turn").is_some() && h.query_by_label("Tilt").is_some());
    {
        let d = h.state_mut().axis3d.as_mut().unwrap();
        (d.azimuth, d.elevation) = (-60.0, 70.0);
    }
    click(&mut h, "OK");
    let view = |h: &Harness<'static, ArgosApp>| {
        let c = *project(h).graph(g).unwrap().layers[0].coords.space3d().unwrap();
        (c.azimuth_deg, c.elevation_deg)
    };
    assert_eq!(view(&h), (-60.0, 70.0));
    menu(&mut h, "Edit", "Undo 3D Axis");
    assert_eq!(view(&h), (40.0, 25.0));
}

#[test]
fn the_3d_axis_window_sets_the_axis_titles_in_one_undo_step() {
    // T164: a title typed in the window is the Z title; Auto (no title) shows the column name again.
    let mut h = start(vec![data_file("axis3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    let g = project(&h).graphs().last().unwrap().id;
    apply_cmd(&mut h, menus::Cmd::ZAxis);
    assert!(h.query_by_label("Title").is_some());
    assert_eq!(h.state().axis3d.as_ref().unwrap().titles[2], None);
    h.state_mut().axis3d.as_mut().unwrap().titles[2] = Some("Load".into());
    click(&mut h, "OK");
    assert!(h.state().axis3d.is_none());
    let layer = |h: &Harness<'static, ArgosApp>| project(h).graph(g).unwrap().layers[0].clone();
    assert_eq!(layer(&h).z_title.as_deref(), Some("Load"));
    assert_eq!(h.state().doc.undo_label(), Some("3D Axis"));
    menu(&mut h, "Edit", "Undo 3D Axis");
    assert_eq!(layer(&h).z_title, None);
    assert_eq!((layer(&h).x_axis.title.clone(), layer(&h).y_axis.title.clone()), (None, None));
}

#[test]
fn x_and_y_axis_on_a_3d_layer_open_the_3d_axis_window() {
    let mut h = start(vec![data_file("axis3d-xy")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    menu_path(&mut h, &["Format", "Axes", "Y Axis..."]);
    assert!(h.state().graph_props.is_none(), "not the 2D axis dialog: the layer's own axes are the view's frame");
    assert_eq!(h.state().axis3d.as_ref().map(|d| d.dim), Some(1));
    // A From above To is refused.
    h.state_mut().axis3d.as_mut().unwrap().scales[1] = Space3dScale { from: Some(3.0), to: Some(1.0), step: None };
    let revision = h.state().doc.revision();
    click(&mut h, "OK");
    assert!(h.state().axis3d.is_some());
    assert_eq!(h.state().doc.revision(), revision);
    click(&mut h, "Cancel");
    assert!(h.state().axis3d.is_none());
    menu_path(&mut h, &["Format", "Axes", "X Axis..."]);
    assert_eq!(h.state().axis3d.as_ref().map(|d| d.dim), Some(0));
}

/// Presses Escape with the button still down, then lets go: the drag is given up.
fn drag_then_escape(h: &mut Harness<'static, ArgosApp>, from: egui::Pos2, to: egui::Pos2) {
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
    h.key_press(egui::Key::Escape);
    h.event(egui::Event::PointerMoved(from.lerp(to, 0.5)));
    h.step();
    h.event(button(to, false));
    h.step();
    settle(h);
}

#[test]
fn held_r_and_a_drag_turn_the_3d_view_in_one_undo_step() {
    // T172: hold R over a 3D layer and drag: right turns, down tilts; one undo step, "Rotate 3D view".
    let mut h = start(vec![data_file("axis3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    let g = project(&h).graphs().last().unwrap().id;
    let view = |h: &Harness<'static, ArgosApp>| {
        let c = *project(h).graph(g).unwrap().layers[0].coords.space3d().unwrap();
        (c.azimuth_deg, c.elevation_deg)
    };
    assert_eq!(view(&h), (40.0, 25.0));
    let frame = h.state().graphs[&g].layer_screen_rect(0).expect("the layer is drawn");
    let (w, centre) = (frame.width(), frame.center());
    // A quarter of the frame's width to the right and a tenth of it down: 45 and 18 degrees.
    h.key_down(egui::Key::R);
    h.step();
    drag(&mut h, centre, centre + egui::vec2(w * 0.25, w * 0.1));
    h.key_up(egui::Key::R);
    h.step();
    let (az, el) = view(&h);
    assert!((az - 85.0).abs() < 0.5 && (el - 43.0).abs() < 0.5, "({az}, {el})");
    assert_eq!(h.state().doc.undo_label(), Some("Rotate 3D view"));
    menu(&mut h, "Edit", "Undo Rotate 3D view");
    assert_eq!(view(&h), (40.0, 25.0));
    // A drag far down stops at the top: Tilt 90.
    h.key_down(egui::Key::R);
    h.step();
    drag(&mut h, centre, centre + egui::vec2(0.0, w * 5.0));
    h.key_up(egui::Key::R);
    assert_eq!(view(&h), (40.0, 90.0));
    menu(&mut h, "Edit", "Undo Rotate 3D view");
    // Without R the same drag changes nothing.
    let revision = h.state().doc.revision();
    drag(&mut h, centre, centre + egui::vec2(w * 0.25, w * 0.1));
    assert_eq!(view(&h), (40.0, 25.0));
    assert_eq!(h.state().doc.revision(), revision);
    // Escape while the button is down gives the drag up, with no step.
    h.key_down(egui::Key::R);
    h.step();
    drag_then_escape(&mut h, centre, centre + egui::vec2(w * 0.25, w * 0.1));
    h.key_up(egui::Key::R);
    assert_eq!(view(&h), (40.0, 25.0));
    assert_eq!(h.state().doc.revision(), revision);
    assert!(h.state().graphs[&g].rotate_drag.is_none(), "the drag is given up, not kept");
    h.step();
    assert_eq!(h.state().graphs[&g].tool(), crate::actions::GraphTool::Pointer);
}

/// A press or a release of `button` at `pos`.
fn button_at(h: &mut Harness<'static, ArgosApp>, pos: egui::Pos2, button: egui::PointerButton, pressed: bool) {
    h.event(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
    h.step();
}

#[test]
fn a_secondary_click_during_a_turn_ends_the_drag_and_nothing_stays_stuck() {
    // egui ends a drag when any button is let go. The turn must not stay on (the tool would stay Rotate 3D).
    let mut h = start(vec![data_file("axis3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    let g = project(&h).graphs().last().unwrap().id;
    let view = |h: &Harness<'static, ArgosApp>| {
        let c = *project(h).graph(g).unwrap().layers[0].coords.space3d().unwrap();
        (c.azimuth_deg, c.elevation_deg)
    };
    let frame = h.state().graphs[&g].layer_screen_rect(0).expect("the layer is drawn");
    let (w, centre) = (frame.width(), frame.center());
    let to = centre + egui::vec2(w * 0.25, w * 0.1);
    let revision = h.state().doc.revision();
    h.key_down(egui::Key::R);
    h.step();
    button_at(&mut h, centre, egui::PointerButton::Primary, true);
    h.event(egui::Event::PointerMoved(centre.lerp(to, 0.5)));
    h.step();
    h.event(egui::Event::PointerMoved(to));
    h.step();
    assert!(h.state().graphs[&g].rotate_drag.is_some(), "the turn is under way");
    // The right button goes down and up while the left one is still held.
    button_at(&mut h, to, egui::PointerButton::Secondary, true);
    button_at(&mut h, to, egui::PointerButton::Secondary, false);
    assert!(h.state().graphs[&g].rotate_drag.is_none(), "the secondary release ends the turn");
    // Letting go of the left button now finishes whatever is left: no stuck turn, and the tool is the pointer again.
    button_at(&mut h, to, egui::PointerButton::Primary, false);
    h.key_up(egui::Key::R);
    settle(&mut h);
    assert!(h.state().graphs[&g].rotate_drag.is_none());
    assert_eq!(h.state().graphs[&g].tool(), crate::actions::GraphTool::Pointer);
    // The ended turn made no step: egui does not start the drag again from the still-held left button.
    assert_eq!(view(&h), (40.0, 25.0));
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn r_does_not_turn_while_another_graph_tool_is_on() {
    // Pan (and Zoom In, Scale In and the others) take the drag: R with them over a 3D layer turns nothing.
    let mut h = start(vec![data_file("axis3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    let g = project(&h).graphs().last().unwrap().id;
    let view = |h: &Harness<'static, ArgosApp>| {
        let c = *project(h).graph(g).unwrap().layers[0].coords.space3d().unwrap();
        (c.azimuth_deg, c.elevation_deg)
    };
    let frame = h.state().graphs[&g].layer_screen_rect(0).expect("the layer is drawn");
    let (w, centre) = (frame.width(), frame.center());
    h.state_mut().graphs.get_mut(&g).unwrap().pan_tool = true;
    let revision = h.state().doc.revision();
    h.key_down(egui::Key::R);
    h.step();
    drag(&mut h, centre, centre + egui::vec2(w * 0.25, w * 0.1));
    h.key_up(egui::Key::R);
    assert_eq!(view(&h), (40.0, 25.0));
    assert_eq!(h.state().doc.revision(), revision);
    assert!(h.state().graphs[&g].rotate_drag.is_none());
}

#[test]
fn r_typed_into_a_text_field_turns_nothing() {
    // A text field has the keyboard: the R in it is text, not a turn.
    let mut h = start(vec![data_file("axis3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    let g = project(&h).graphs().last().unwrap().id;
    let view = |h: &Harness<'static, ArgosApp>| {
        let c = *project(h).graph(g).unwrap().layers[0].coords.space3d().unwrap();
        (c.azimuth_deg, c.elevation_deg)
    };
    let frame = h.state().graphs[&g].layer_screen_rect(0).expect("the layer is drawn");
    let (w, centre) = (frame.width(), frame.center());
    // The Title field of the 3D Axis window (Auto off) takes the keyboard.
    apply_cmd(&mut h, menus::Cmd::ZAxis);
    h.state_mut().axis3d.as_mut().unwrap().titles[2] = Some(String::new());
    settle(&mut h);
    // The window is moved off the layer, so that the pointer and the drag below reach the graph, not the window.
    let window = |h: &Harness<'static, ArgosApp>| {
        h.ctx.memory(|m| m.area_rect(egui::Id::new("axis3d_window"))).expect("the window is open")
    };
    let title_bar = window(&h).center_top() + egui::vec2(0.0, 12.0);
    let by = frame.right() + 10.0 - window(&h).left();
    drag(&mut h, title_bar, title_bar + egui::vec2(by, 0.0));
    assert!(!window(&h).intersects(frame), "{:?} is off {frame:?}", window(&h));
    pause(&mut h);
    h.get(By::new().role(egui::accesskit::Role::TextInput).label("Title")).click();
    settle(&mut h);
    let focused = h.ctx.memory(|m| m.focused()).expect("something has the keyboard");
    assert!(egui::TextEdit::load_state(&h.ctx, focused).is_some(), "the Title field has it, not the worksheet");
    let revision = h.state().doc.revision();
    h.event(egui::Event::PointerMoved(centre));
    h.step();
    h.key_down(egui::Key::R);
    h.step();
    h.step();
    assert_ne!(h.state().graphs[&g].tool(), GraphTool::Rotate3d, "the R is text");
    drag(&mut h, centre, centre + egui::vec2(w * 0.25, w * 0.1));
    h.key_up(egui::Key::R);
    assert_eq!(view(&h), (40.0, 25.0), "R typed in the field turns nothing");
    assert_eq!(h.state().doc.revision(), revision);
    assert!(h.state().graphs[&g].rotate_drag.is_none());
    // Once the window is closed (no field has the keyboard) the same drag over the graph turns it: the drag reaches it.
    click(&mut h, "Cancel");
    h.event(egui::Event::PointerMoved(centre));
    h.step();
    h.key_down(egui::Key::R);
    h.step();
    assert_eq!(h.state().graphs[&g].tool(), GraphTool::Rotate3d, "the pointer is over the layer");
    drag(&mut h, centre, centre + egui::vec2(w * 0.25, w * 0.1));
    h.key_up(egui::Key::R);
    assert_eq!(view(&h), (85.0, 43.0));
}

#[test]
fn a_turn_made_with_the_mouse_is_kept_by_the_open_3d_axis_window() {
    // The 3D Axis window was open with the angles it opened with; OK must keep the turn made meanwhile.
    let mut h = start(vec![data_file("axis3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    let g = project(&h).graphs().last().unwrap().id;
    apply_cmd(&mut h, menus::Cmd::ZAxis);
    assert!(h.state().axis3d.is_some());
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Rotate3d { graph: g, layer: 0, azimuth: 85.0, elevation: 43.0 }, &ctx);
    settle(&mut h);
    let d = h.state().axis3d.as_ref().unwrap();
    assert_eq!((d.azimuth, d.elevation), (85.0, 43.0), "the window follows the turn");
    click(&mut h, "OK");
    let c = *project(&h).graph(g).unwrap().layers[0].coords.space3d().unwrap();
    assert_eq!((c.azimuth_deg, c.elevation_deg), (85.0, 43.0));
}

#[test]
fn held_r_on_a_2d_graph_changes_nothing() {
    let mut h = start(vec![data_file("axis3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Line));
    let g = project(&h).graphs().last().unwrap().id;
    let frame = h.state().graphs[&g].layer_screen_rect(0).expect("the layer is drawn");
    let revision = h.state().doc.revision();
    h.key_down(egui::Key::R);
    h.step();
    drag(&mut h, frame.center(), frame.center() + egui::vec2(frame.width() * 0.25, 10.0));
    h.key_up(egui::Key::R);
    assert!(project(&h).graph(g).unwrap().layers[0].coords.space3d().is_none());
    assert_eq!(h.state().doc.revision(), revision);
}

/// A 3D Scatter of the sample, and its window.
fn scatter3d() -> (Harness<'static, ArgosApp>, WindowId) {
    let mut h = start(vec![data_file("axis3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    apply_cmd(&mut h, menus::Cmd::Plot(Template::Scatter3d));
    let g = project(&h).graphs().last().unwrap().id;
    (h, g)
}

fn view_of(h: &Harness<'static, ArgosApp>, g: WindowId, i: usize) -> (f64, f64) {
    let c = project(h).graph(g).unwrap().layers[i].coords.space3d().unwrap();
    (c.azimuth_deg, c.elevation_deg)
}

/// Holds R with the pointer at `from`, drags to `to` and lets R go.
fn turn(h: &mut Harness<'static, ArgosApp>, from: egui::Pos2, to: egui::Pos2) {
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.key_down(egui::Key::R);
    h.step();
    drag(h, from, to);
    h.key_up(egui::Key::R);
    settle(h);
}

#[test]
fn an_empty_3d_layer_on_top_leaves_the_turn_to_the_visible_one() {
    // New Layer copies the 3D coordinates of its parent, and without plots it draws no box.
    let (mut h, g) = scatter3d();
    apply_cmd(&mut h, menus::Cmd::AddLayer(argos_core::layers::NewLayerKind::Normal));
    let layers = &project(&h).graph(g).unwrap().layers;
    assert!(layers.len() == 2 && layers[1].plots.is_empty());
    assert_eq!((view_of(&h, g, 0), view_of(&h, g, 1)), ((40.0, 25.0), (40.0, 25.0)));
    let [below, top] = [0, 1].map(|i| h.state().graphs[&g].layer_screen_rect(i).expect("the layer has a place"));
    let centre = below.center();
    assert!(top.contains(centre), "{top:?} lies over {below:?}");
    let w = below.width();
    turn(&mut h, centre, centre + egui::vec2(w * 0.25, w * 0.1));
    assert_eq!(view_of(&h, g, 0), (85.0, 43.0), "the layer that shows a box turns");
    assert_eq!(view_of(&h, g, 1), (40.0, 25.0), "the empty one does not");
}

#[test]
fn a_turn_that_starts_on_the_legend_leaves_the_legend_in_place() {
    let (mut h, g) = scatter3d();
    let graph = |h: &Harness<'static, ArgosApp>| project(h).graph(g).unwrap().clone();
    let legend = |h: &Harness<'static, ArgosApp>| graph(h).layers[0].legend.position;
    let at = |h: &Harness<'static, ArgosApp>| h.state().graphs[&g].point_on(0, ObjectKind::Legend).expect("a legend");
    let before = graph(&h);
    let frame = h.state().graphs[&g].layer_screen_rect(0).expect("the layer is drawn");
    let (from, w) = (at(&h), frame.width());
    assert!(frame.contains(from), "the legend at {from:?} is inside {frame:?}");
    let by = egui::vec2(-w * 0.25, w * 0.1);
    turn(&mut h, from, from + by);
    assert_eq!(view_of(&h, g, 0), (-5.0, 43.0));
    assert_eq!(legend(&h), before.layers[0].legend.position, "the legend stays");
    assert_eq!(h.state().doc.undo_label(), Some("Rotate 3D view"));
    menu(&mut h, "Edit", "Undo Rotate 3D view");
    assert_eq!(graph(&h), before, "one undo brings the whole graph back");
    // Escape gives the turn up, and the rest of that drag moves nothing either.
    let from = at(&h);
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.key_down(egui::Key::R);
    h.step();
    drag_then_escape(&mut h, from, from + by);
    h.key_up(egui::Key::R);
    settle(&mut h);
    assert_eq!(graph(&h), before);
    // The next click and the next drag are ordinary ones again.
    pause(&mut h);
    h.event(egui::Event::PointerMoved(from));
    button_at(&mut h, from, egui::PointerButton::Primary, true);
    button_at(&mut h, from, egui::PointerButton::Primary, false);
    settle(&mut h);
    assert_eq!(h.state().graphs[&g].selected, Some((0, ObjectKind::Legend)));
    pause(&mut h);
    drag(&mut h, from, from + by);
    assert_ne!(legend(&h), before.layers[0].legend.position, "without R the legend moves");
    assert_eq!(view_of(&h, g, 0), (40.0, 25.0));
}

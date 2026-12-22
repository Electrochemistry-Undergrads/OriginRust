//! Format > Snap Objects to Grid (T750, graphing 22.16).

use super::*;
use argos_core::graph::{PageGrid, TextLabel, TrendKind, Trendline};
use argos_core::layer_scale::{LayerScale, LayerScaleKind};
use argos_core::shape::{Shape, ShapeKind};
use argos_core::straight_line::StraightLine;

type Pt = (f64, f64);
type App = Harness<'static, ArgosApp>;

/// The distance between two object grid lines, in page points.
fn step(h: &App) -> Pt {
    let page = &graph(h).page;
    (page.width_pt / 36.0, page.height_pt / 36.0)
}

/// The top-left corner of an object on the page: a drawn object's own points, else its drawn bounds.
fn corner(h: &App, layer: usize, kind: ObjectKind) -> Pt {
    let id = graph(h).id;
    if let ObjectKind::Shape(i) = kind {
        let s = &graph(h).layers[layer].shapes[i];
        let f = argos_plot::layout_geometry(project(h), id).unwrap()[layer].frame;
        return (f.x + s.x1.min(s.x2) * f.w, f.y + s.y1.min(s.y2) * f.h);
    }
    let scene = argos_plot::graph_scene(project(h), id).unwrap();
    let objects = scene.layers.iter().flat_map(|l| &l.objects).filter(|o| o.layer == layer && o.kind == kind);
    let b = objects.map(|o| o.bounds).next().unwrap_or_else(|| panic!("{kind:?} is not drawn"));
    (b.x, b.y)
}

/// How far a page position is from the nearest grid point, in page points.
fn off_grid(at: Pt, step: Pt) -> f64 {
    let far = |v: f64, s: f64| (v - (v / s).round() * s).abs();
    far(at.0, step.0).max(far(at.1, step.1))
}

/// The screen movement of a page movement.
fn on_screen(h: &App, by: Pt) -> egui::Vec2 {
    graph_ui(h).page_point(by.0, by.1).unwrap() - graph_ui(h).page_point(0.0, 0.0).unwrap()
}

fn snap(h: &mut App) {
    menu_path(h, &["Format", "Snap Objects to Grid"]);
    close_menus(h);
}

/// Drags an object by `by` page points with the switch off and then on, one undo step each. Off, it
/// goes where it was dragged; on, its corner lands on the grid point nearest to that place.
fn check(h: &mut App, layer: usize, kind: ObjectKind, by: Pt) {
    let (step, before) = (step(h), graph(h).clone());
    assert!(!before.page.style.snap_objects);
    let (start, from) = (corner(h, layer, kind), on(h, layer, kind));
    let to = from + on_screen(h, by);
    let raw = (start.0 + by.0, start.1 + by.1);
    assert!(off_grid(raw, step) > 0.5, "{kind:?}: the test must drag to a place between grid points");

    pause(h);
    drag(h, from, to);
    let free = corner(h, layer, kind);
    assert!((free.0 - raw.0).abs() < 0.1 && (free.1 - raw.1).abs() < 0.1, "{kind:?} off: {free:?}, not {raw:?}");
    ctrl(h, egui::Key::Z);
    assert_eq!(*graph(h), before, "{kind:?}: one undo step");

    snap(h);
    let on_state = graph(h).clone();
    pause(h);
    drag(h, from, to);
    let at = corner(h, layer, kind);
    assert!(off_grid(at, step) < 1e-3, "{kind:?}: {at:?} is not a grid point of {step:?}");
    let near = |a: f64, b: f64, s: f64| (a - b).abs() <= s / 2.0 + 0.1;
    assert!(near(at.0, raw.0, step.0) && near(at.1, raw.1, step.1), "{kind:?}: {at:?} is not nearest to {raw:?}");
    ctrl(h, egui::Key::Z);
    assert_eq!(*graph(h), on_state, "{kind:?}: one undo step with the switch on");
    ctrl(h, egui::Key::Z);
    assert_eq!(*graph(h), before);
}

fn filled(kind: ShapeKind, a: Pt, b: Pt) -> Shape {
    let mut s = Shape::new(kind, a, b);
    s.fill = Some(argos_core::Color::rgb(220, 20, 20));
    s
}

/// A graph with a plain and a turned label, a rectangle drawn from its lower right corner and an
/// arrow, and a second, smaller layer with a rectangle and a label.
fn setup(tag: &str) -> App {
    let mut h = start(vec![data_file(&format!("snap-{tag}"))]);
    edit_graph(&mut h, |g| {
        let mut second = g.layers[0].clone();
        second.plots.clear();
        second.legend.visible = false;
        let l = &mut g.layers[0];
        let font = l.new_label_font();
        l.legend.position = LegendPosition::Manual { x: 0.8, y: 0.15 };
        l.labels = vec![TextLabel::new("Plain", 0.13, 0.81, font.clone()), {
            let mut turned = TextLabel::new("Turned", 0.33, 0.83, font.clone());
            turned.rotation_deg = 35.0;
            turned
        }];
        l.shapes = vec![
            filled(ShapeKind::Rectangle, (0.31, 0.27), (0.12, 0.13)),
            filled(ShapeKind::Arrow, (0.5, 0.17), (0.42, 0.3)),
        ];
        second.frame.left += 0.41 * second.frame.width;
        second.frame.top += 0.43 * second.frame.height;
        second.frame.width *= 0.37;
        second.frame.height *= 0.31;
        second.labels = vec![TextLabel::new("Inner", 0.6, 0.4, font)];
        second.shapes = vec![filled(ShapeKind::Ellipse, (0.1, 0.2), (0.4, 0.7))];
        g.layers.push(second);
    });
    h
}

#[test]
fn the_switch_is_ticked_undone_and_saved_per_graph() {
    let mut h = start(vec![data_file("snap-switch")]);
    let first = graph(&h).id;
    let other = h.state_mut().doc.apply("Second graph", |p| p.add_graph(Template::Line));
    show_window(&mut h, "Graph1 - sample");
    assert!(!h.state().menu_context().snap_objects);
    let picture = argos_plot::graph_scene(project(&h), first).unwrap();
    snap(&mut h);
    assert!(h.state().menu_context().snap_objects);
    assert_eq!(h.state().doc.undo_label(), Some("Snap Objects to Grid"));
    assert!(!project(&h).graph(other).unwrap().page.style.snap_objects, "the other graph keeps its own");
    assert_eq!(graph(&h).page.style.grid, PageGrid::Off, "the grid itself is a separate switch");
    assert_eq!(argos_plot::graph_scene(project(&h), first).unwrap(), picture, "nothing on the page changes");

    let dir = save_dir("snap-switch");
    let path = dir.join("snap.argos");
    argos_io::save::save_project(project(&h), &path).unwrap();
    let read =
        |path: &Path, id| argos_io::open_project(path).unwrap().project.graph(id).unwrap().page.style.snap_objects;
    assert!(read(&path, first) && !read(&path, other));

    // An .opj has no known place for it: the companion beside it keeps the switch, a bare .opj loses it.
    h.state_mut().path = Some(dir.join("snap.opj"));
    ctrl_s(&mut h);
    let (_, text) = h.state().message.clone().expect("the save says what only the companion holds");
    assert!(text.contains("Snap Objects to Grid"), "{text}");
    h.state_mut().message = None;
    settle(&mut h);
    let snaps = |path: &Path| {
        let p = argos_io::open_project(path).unwrap().project;
        p.graphs().map(|g| g.page.style.snap_objects).collect::<Vec<_>>()
    };
    assert_eq!(snaps(&dir.join("snap.opj")).iter().filter(|on| **on).count(), 1);
    std::fs::remove_file(dir.join("snap.opj.argos")).unwrap();
    assert!(snaps(&dir.join("snap.opj")).iter().all(|on| !on));

    menu(&mut h, "Edit", "Undo");
    assert!(!h.state().menu_context().snap_objects);
    menu(&mut h, "Edit", "Redo");
    assert!(h.state().menu_context().snap_objects);
    snap(&mut h);
    assert!(!h.state().menu_context().snap_objects, "the ticked item switches it off");
}

#[test]
fn labels_shapes_the_legend_and_axis_titles_land_on_the_grid() {
    let mut h = setup("kinds");
    for (layer, kind, by) in [
        (0, ObjectKind::Label(0), (26.0, -17.0)),
        (0, ObjectKind::Label(1), (31.0, -22.0)),
        (0, ObjectKind::Shape(0), (37.0, 25.0)),
        (0, ObjectKind::Shape(1), (-33.0, 28.0)),
        (0, ObjectKind::Legend, (-45.0, 27.0)),
        (0, ObjectKind::XTitle, (28.0, -14.0)),
        (0, ObjectKind::YTitle, (17.0, 38.0)),
        (1, ObjectKind::Label(0), (-26.0, 19.0)),
        (1, ObjectKind::Shape(0), (35.0, -31.0)),
    ] {
        check(&mut h, layer, kind, by);
    }
}

/// A graph with a colour scale, a bubble scale and a trendline label.
fn with_scales(tag: &str) -> App {
    let mut h = start(vec![data_file(tag)]);
    edit_graph(&mut h, |g| {
        let l = &mut g.layers[0];
        l.legend.visible = false;
        l.plots[0].kind = PlotKind::Scatter;
        l.plots[0].color_from = Some(l.plots[0].y);
        l.plots[0].size_from = Some(l.plots[0].y);
        l.plots[1].decor.trendlines = vec![Trendline::new(TrendKind::Linear)];
        l.scales = vec![LayerScale::new(LayerScaleKind::Color), LayerScale::new(LayerScaleKind::Bubble)];
    });
    h
}

#[test]
fn scales_and_trendline_labels_land_on_the_grid() {
    let mut h = with_scales("snap-scales");
    check(&mut h, 0, ObjectKind::Scale(0), (-92.0, -13.0));
    check(&mut h, 0, ObjectKind::Scale(1), (-87.0, -16.0));
    check(&mut h, 0, ObjectKind::TrendlineLabel { plot: 1, trendline: 0 }, (27.0, -19.0));
}

#[test]
fn a_shape_dragged_by_a_handle_puts_that_corner_on_the_grid() {
    let mut h = setup("resize");
    snap(&mut h);
    let id = graph(&h).id;
    let step = step(&h);
    let f = argos_plot::layout_geometry(project(&h), id).unwrap()[0].frame;
    let page = |x: f64, y: f64| (f.x + x * f.w, f.y + y * f.h);
    // The rectangle's (x1, y2) handle, and the arrow's head.
    for (shape, handle) in [(0, (false, true)), (1, (true, true))] {
        h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Shape(shape)));
        settle(&mut h);
        let before = shapes(&h)[shape].clone();
        let ends = |s: &Shape| {
            let dragged = (if handle.0 { s.x2 } else { s.x1 }, if handle.1 { s.y2 } else { s.y1 });
            let fixed = (if handle.0 { s.x1 } else { s.x2 }, if handle.1 { s.y1 } else { s.y2 });
            (dragged, fixed)
        };
        let from = ends(&before).0;
        drag_frame(&mut h, from, (from.0 + 0.093, from.1 + 0.071));
        let after = shapes(&h)[shape].clone();
        let (at, fixed) = ends(&after);
        assert_eq!(fixed, ends(&before).1, "the other end stays where it was");
        assert!(off_grid(page(at.0, at.1), step) < 1e-6, "{at:?}");
        assert!((at.0 - from.0 - 0.093).abs() * f.w <= step.0 / 2.0 + 0.1);
        assert!((at.1 - from.1 - 0.071).abs() * f.h <= step.1 / 2.0 + 0.1);
        assert_eq!(h.state().doc.undo_label(), Some("Resize drawn object"));
        ctrl(&mut h, egui::Key::Z);
        assert_eq!(shapes(&h)[shape], before);
    }
}

#[test]
fn a_resize_that_would_snap_a_shape_flat_is_refused() {
    let mut h = setup("flat");
    let id = graph(&h).id;
    let step = step(&h);
    let f = argos_plot::layout_geometry(project(&h), id).unwrap()[0].frame;
    // From a grid point to a little less than one interval away.
    let grid = ((f.x / step.0).ceil() + 3.0, (f.y / step.1).ceil() + 3.0);
    let at = move |i: f64| (((grid.0 + i) * step.0 - f.x) / f.w, ((grid.1 + i) * step.1 - f.y) / f.h);
    edit_graph(&mut h, move |g| g.layers[0].shapes = vec![filled(ShapeKind::Rectangle, at(0.0), at(0.95))]);
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Shape(0)));
    settle(&mut h);
    let before = graph(&h).clone();
    drag_frame(&mut h, at(0.95), at(-0.1));
    assert_ne!(graph(&h).layers[0].shapes, before.layers[0].shapes, "off: a small rectangle on the other side");
    ctrl(&mut h, egui::Key::Z);
    snap(&mut h);
    let (before, revision) = (graph(&h).clone(), h.state().doc.revision());
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Shape(0)));
    settle(&mut h);
    drag_frame(&mut h, at(0.95), at(-0.1));
    assert_eq!(*graph(&h), before);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn objects_dragged_together_keep_their_layout_and_their_box_lands_on_the_grid() {
    let mut h = setup("multi");
    let id = graph(&h).id;
    let step = step(&h);
    let kinds = [(0, ObjectKind::Shape(0)), (0, ObjectKind::Label(1)), (1, ObjectKind::Shape(0))];
    let corners = |h: &App| kinds.map(|(l, k)| corner(h, l, k));
    let boxed = |c: [Pt; 3]| c.into_iter().reduce(|a, b| (a.0.min(b.0), a.1.min(b.1))).unwrap();
    snap(&mut h);
    let (before, saved) = (corners(&h), graph(&h).clone());
    let select = |h: &mut App| {
        let state = h.state_mut().graphs.get_mut(&id).unwrap();
        state.also = vec![kinds[0], kinds[1]];
        state.selected = Some(kinds[2]);
        settle(h);
    };
    select(&mut h);
    let from = on(&h, 1, ObjectKind::Shape(0));
    let to = from + on_screen(&h, (33.0, 27.0));
    drag(&mut h, from, to);
    let after = corners(&h);
    let moved = (after[0].0 - before[0].0, after[0].1 - before[0].1);
    for (a, b) in after.iter().zip(&before) {
        assert!((a.0 - b.0 - moved.0).abs() < 1e-6 && (a.1 - b.1 - moved.1).abs() < 1e-6, "{after:?} {before:?}");
    }
    assert!((moved.0 - 33.0).abs() <= step.0 / 2.0 + 0.1 && (moved.1 - 27.0).abs() <= step.1 / 2.0 + 0.1, "{moved:?}");
    assert!(off_grid(boxed(after), step) < 1e-6, "{after:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Move objects"));
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(*graph(&h), saved, "one undo step for all of them");

    // A group (T162) moves the same way when one member is dragged.
    edit_graph(&mut h, |g| {
        g.layers[0].shapes[0].group = Some(1);
        g.layers[0].labels[1].group = Some(1);
    });
    let from = on(&h, 0, ObjectKind::Shape(0));
    let to = from + on_screen(&h, (-21.0, 35.0));
    drag(&mut h, from, to);
    let after = corners(&h);
    let moved = |i: usize| (after[i].0 - before[i].0, after[i].1 - before[i].1);
    assert!((moved(0).0 - moved(1).0).abs() < 1e-6 && (moved(0).1 - moved(1).1).abs() < 1e-6);
    assert_eq!(after[2], before[2], "the object outside the group stays");
    let corner = (after[0].0.min(after[1].0), after[0].1.min(after[1].1));
    assert!(off_grid(corner, step) < 1e-6 && moved(0) != (0.0, 0.0), "{corner:?}");
}

#[test]
fn a_press_or_a_drag_back_to_the_same_grid_point_makes_no_undo_step() {
    let mut h = setup("still");
    snap(&mut h);
    let kind = ObjectKind::Label(0);
    // A press without a movement leaves the object between the grid points.
    let (revision, start) = (h.state().doc.revision(), corner(&h, 0, kind));
    assert!(off_grid(start, step(&h)) > 0.5);
    let at = on(&h, 0, kind);
    click_at(&mut h, at);
    pause(&mut h);
    drag(&mut h, at, at);
    assert_eq!((h.state().doc.revision(), corner(&h, 0, kind)), (revision, start));
    // Once on the grid, a drag of less than half an interval changes nothing.
    pause(&mut h);
    drag(&mut h, at, at + egui::vec2(40.0, 30.0));
    assert!(off_grid(corner(&h, 0, kind), step(&h)) < 2e-3);
    let revision = h.state().doc.revision();
    let from = on(&h, 0, kind);
    let around = [from, from + egui::vec2(40.0, 30.0), from + egui::vec2(3.0, 2.0)];
    let by = 3.0 / graph_ui(&h).page_point(1.0, 0.0).unwrap().distance(graph_ui(&h).page_point(0.0, 0.0).unwrap());
    assert!(f64::from(by) < step(&h).0 / 2.0, "nearest to the grid point it is on");
    drag_along(&mut h, &around);
    assert_eq!(h.state().doc.revision(), revision);
    snap(&mut h);
    let revision = h.state().doc.revision();
    drag_along(&mut h, &around);
    assert_ne!(h.state().doc.revision(), revision, "the same drag moves it when the switch is off");
}

fn button(pos: egui::Pos2, pressed: bool) -> egui::Event {
    egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE }
}

/// Presses at the first point, moves over the others and lets go at the last one.
fn drag_along(h: &mut App, points: &[egui::Pos2]) {
    pause(h);
    h.event(egui::Event::PointerMoved(points[0]));
    h.step();
    h.event(button(points[0], true));
    h.step();
    for p in &points[1..] {
        h.event(egui::Event::PointerMoved(*p));
        h.step();
    }
    h.event(button(points[points.len() - 1], false));
    settle(h);
}

#[test]
fn a_legend_without_a_box_goes_where_it_is_dragged() {
    let mut h = start(vec![data_file("snap-bare-legend")]);
    let kind = ObjectKind::Legend;
    for position in [LegendPosition::TopRight, LegendPosition::Manual { x: 0.7, y: 0.2 }] {
        edit_graph(&mut h, move |g| {
            let legend = &mut g.layers[0].legend;
            (legend.frame, legend.background, legend.position) = (false, None, position);
        });
        check(&mut h, 0, kind, (-45.0, 27.0));
        // Free drags add up to the pointer's movement.
        let start = corner(&h, 0, kind);
        for _ in 0..3 {
            let from = on(&h, 0, kind);
            let to = from + on_screen(&h, (-30.0, 20.0));
            drag_along(&mut h, &[from, to]);
        }
        let end = corner(&h, 0, kind);
        assert!((end.0 - start.0 + 90.0).abs() < 0.01 && (end.1 - start.1 - 60.0).abs() < 0.01, "{start:?} {end:?}");
        // On the grid, small drags leave it alone.
        snap(&mut h);
        let from = on(&h, 0, kind);
        drag_along(&mut h, &[from, from + egui::vec2(25.0, 20.0)]);
        let (revision, at) = (h.state().doc.revision(), corner(&h, 0, kind));
        assert!(off_grid(at, step(&h)) < 2e-3, "{at:?}");
        let from = on(&h, 0, kind);
        drag_along(&mut h, &[from, from + egui::vec2(25.0, 20.0), from + egui::vec2(3.0, 2.0)]);
        assert_eq!((h.state().doc.revision(), corner(&h, 0, kind)), (revision, at));
        snap(&mut h);
    }
}

#[test]
fn of_two_titles_of_one_axis_the_dragged_one_lands_on_the_grid() {
    let mut h = start(vec![data_file("snap-two-titles")]);
    edit_graph(&mut h, |g| {
        let l = &mut g.layers[0];
        l.x_axis.opposite_style.show_title = Some(true);
        l.y_axis.opposite_style.show_title = Some(true);
        // the two titles of an axis are no whole number of grid intervals apart
        (l.frame.width, l.frame.height) = (0.613, 0.647);
    });
    snap(&mut h);
    let titles = |h: &App, kind| -> Vec<argos_plot::Rect> {
        let scene = argos_plot::graph_scene(project(h), graph(h).id).unwrap();
        scene.layers.iter().flat_map(|l| &l.objects).filter(|o| o.kind == kind).map(|o| o.bounds).collect()
    };
    let step = step(&h);
    for kind in [ObjectKind::XTitle, ObjectKind::YTitle] {
        for grabbed in [0, 1] {
            let b = titles(&h, kind)[grabbed];
            let from = graph_ui(&h).page_point(b.x + b.w / 2.0, b.y + b.h / 2.0).unwrap();
            drag_along(&mut h, &[from, from + egui::vec2(19.0, 14.0)]);
            let after = titles(&h, kind);
            assert_eq!(after.len(), 2);
            assert!(off_grid((after[grabbed].x, after[grabbed].y), step) < 2e-3, "{kind:?} {grabbed}: {after:?}");
            let other = &after[1 - grabbed];
            assert!(off_grid((other.x, other.y), step) > 0.1, "{kind:?}: else the test shows nothing: {after:?}");
        }
    }
}

#[test]
fn a_selected_object_that_is_not_drawn_does_not_count_for_the_grid() {
    let mut h = setup("hidden");
    let id = graph(&h).id;
    // The second layer's ellipse is left of and above everything, but hidden.
    edit_graph(&mut h, |g| {
        g.layers[1].shapes[0].translate(-0.9, -0.7);
        g.layers[1].display.hidden = true;
    });
    snap(&mut h);
    let state = h.state_mut().graphs.get_mut(&id).unwrap();
    state.also = vec![(1, ObjectKind::Shape(0))];
    state.selected = Some((0, ObjectKind::Shape(0)));
    settle(&mut h);
    let from = on(&h, 0, ObjectKind::Shape(0));
    drag_along(&mut h, &[from, from + egui::vec2(21.0, 16.0)]);
    assert_eq!(h.state().doc.undo_label(), Some("Move objects"));
    assert!(off_grid(corner(&h, 0, ObjectKind::Shape(0)), step(&h)) < 1e-6);
    assert!(off_grid(corner(&h, 1, ObjectKind::Shape(0)), step(&h)) > 0.1);
}

/// The middles of the green handles of the selected object, on screen.
fn handles(h: &App) -> Vec<egui::Pos2> {
    let green = egui::Color32::from_rgb(0, 170, 0);
    let all = h.output().shapes.iter().filter_map(|c| match &c.shape {
        egui::Shape::Rect(r) if r.fill == green => Some(r.rect.center()),
        egui::Shape::Path(p) if p.fill == green => Some(egui::Rect::from_points(&p.points).center()),
        _ => None,
    });
    all.collect()
}

#[test]
fn the_preview_shows_where_the_object_will_be() {
    let mut h = setup("preview");
    snap(&mut h);
    // A move of each kind, then a resize by the first handle.
    let kinds = [
        (ObjectKind::Shape(0), false),
        (ObjectKind::Label(0), false),
        (ObjectKind::Label(1), false),
        (ObjectKind::Legend, false),
        (ObjectKind::XTitle, false),
        (ObjectKind::YTitle, false),
        (ObjectKind::Shape(0), true),
    ];
    for (kind, resize) in kinds {
        let at = on(&h, 0, kind);
        click_at(&mut h, at);
        assert_eq!(graph_ui(&h).selected, Some((0, kind)));
        pause(&mut h);
        let start = handles(&h);
        assert!(!start.is_empty());
        let from = if resize { start[0] } else { at };
        let (preview, after) = preview_and_after(&mut h, from);
        assert_ne!(preview, start);
        assert_same(&preview, &after);
    }
    // Several objects.
    let id = graph(&h).id;
    let state = h.state_mut().graphs.get_mut(&id).unwrap();
    state.also = vec![(0, ObjectKind::Label(1)), (1, ObjectKind::Shape(0))];
    state.selected = Some((0, ObjectKind::Shape(0)));
    settle(&mut h);
    let from = on(&h, 0, ObjectKind::Shape(0));
    let (preview, after) = preview_and_after(&mut h, from);
    assert_eq!(h.state().doc.undo_label(), Some("Move objects"));
    assert!(preview.len() > 12, "handles on all of them: {preview:?}");
    assert_same(&preview, &after);

    let mut h = with_scales("snap-preview-scales");
    snap(&mut h);
    for scale in [ObjectKind::Scale(0), ObjectKind::Scale(1)] {
        let from = on(&h, 0, scale) - egui::vec2(60.0, 0.0);
        let to = on(&h, 0, scale);
        drag(&mut h, to, from); // away from the page's edge
        let from = on(&h, 0, scale);
        let (preview, after) = preview_and_after(&mut h, from);
        assert_same(&preview, &after);
    }
    // A trendline label is selected as its plot, so its own handles are gone after the drag.
    let label = ObjectKind::TrendlineLabel { plot: 1, trendline: 0 };
    let from = on(&h, 0, label);
    let (preview, _) = preview_and_after(&mut h, from);
    let at = corner(&h, 0, label);
    let put = graph_ui(&h).page_point(at.0, at.1).unwrap() - egui::vec2(2.0, 2.0);
    assert!(egui::Rect::from_points(&preview).min.distance(put) < 0.05, "{preview:?} {put:?}");
}

/// Drags from a point and gives the handles just before the button is let go, and after it.
fn preview_and_after(h: &mut App, from: egui::Pos2) -> (Vec<egui::Pos2>, Vec<egui::Pos2>) {
    pause(h);
    let to = from + egui::vec2(31.0, 23.0);
    for event in [egui::Event::PointerMoved(from), button(from, true), egui::Event::PointerMoved(to)] {
        h.event(event);
        h.step();
    }
    h.step();
    let preview = handles(h);
    h.event(button(to, false));
    settle(h);
    (preview, handles(h))
}

fn assert_same(preview: &[egui::Pos2], after: &[egui::Pos2]) {
    assert!(!preview.is_empty() && preview.len() == after.len(), "{preview:?} {after:?}");
    for (a, b) in preview.iter().zip(after) {
        assert!(a.distance(*b) < 0.05, "previewed {preview:?}, put at {after:?}");
    }
}

#[test]
fn a_straight_line_keeps_to_its_axis_value_and_does_not_snap() {
    let mut h = start(vec![data_file("snap-line")]);
    edit_graph(&mut h, |g| g.layers[0].straight_lines.push(StraightLine::new(true, 2.3)));
    let from = on(&h, 0, ObjectKind::StraightLine(0));
    let to = from + egui::vec2(47.0, 0.0);
    let value = |h: &App| graph(h).layers[0].straight_lines[0].value;
    drag(&mut h, from, to);
    let free = value(&h);
    assert_ne!(free, 2.3);
    ctrl(&mut h, egui::Key::Z);
    snap(&mut h);
    pause(&mut h);
    drag(&mut h, from, to);
    assert_eq!(value(&h), free);
}

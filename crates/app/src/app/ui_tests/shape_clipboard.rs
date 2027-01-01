//! A drawn object's right-click Cut and Copy and the page's Paste at the clicked point (T125,
//! graphing 17.8).
use super::*;
use argos_core::shape::{Shape, ShapeKind};

fn context(h: &mut Harness<'static, ArgosApp>, point: (f64, f64), action: &str) {
    let at = frame_point(h, point.0, point.1);
    right_click_at(h, at);
    assert!(entry_enabled(h, action), "{action} is live");
    menu_entry(h, action).click();
    settle(h);
}

#[test]
fn copy_then_paste_puts_a_same_size_copy_at_the_clicked_point_and_cut_removes_the_source() {
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("shape-clip")]);
    let id = graph(&h).id;
    let mut rect = Shape::new(ShapeKind::Rectangle, (0.2, 0.3), (0.4, 0.5));
    rect.fill = Some(argos_core::Color::rgba(220, 20, 20, 255));
    h.state_mut().doc.apply("Shapes", |p| p.graph_mut(id).unwrap().layers[0].shapes = vec![rect.clone()]);
    settle(&mut h);
    // Nothing copied yet: the page menu has no Paste.
    let empty = frame_point(&h, 0.45, 0.72);
    right_click_at(&mut h, empty);
    assert!(h.query_by_label("Paste").is_none(), "no Paste before a copy");
    close_menus(&mut h);

    context(&mut h, (0.3, 0.4), "Copy");
    assert_eq!(shapes(&h).len(), 1, "Copy changes nothing");
    context(&mut h, (0.45, 0.72), "Paste");
    let s = shapes(&h);
    assert_eq!(s.len(), 2);
    let copy = &s[1];
    let close = |a: f64, b: f64| (a - b).abs() < 0.01;
    assert!(close(copy.x1.min(copy.x2), 0.45) && close(copy.y1.min(copy.y2), 0.72), "{copy:?}");
    assert!(close((copy.x2 - copy.x1).abs(), 0.2) && close((copy.y2 - copy.y1).abs(), 0.2), "same size");
    assert_eq!((copy.kind, copy.fill), (rect.kind, rect.fill));
    assert_eq!(h.state().doc.undo_label(), Some("Paste drawn object"));

    context(&mut h, (0.3, 0.4), "Cut");
    assert_eq!(shapes(&h).len(), 1, "the source is gone");
    assert!(close(shapes(&h)[0].x1.min(shapes(&h)[0].x2), 0.45), "the copy stays");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(shapes(&h).len(), 2, "one undo step brings the source back");
}

#[test]
fn a_text_label_is_cut_and_pasted_with_its_anchor_at_the_clicked_point() {
    // T147: a label's right-click Cut and Copy, pasted by the page's Paste.
    crate::shape_clip::clear();
    let labels = menus::graph_label_menu(0, 0);
    for want in [menus::Cmd::CutLabel { layer: 0, label: 0 }, menus::Cmd::CopyLabel { layer: 0, label: 0 }] {
        assert!(labels.iter().any(|e| matches!(e, menus::Entry::Item(i) if i.cmd.as_ref() == Some(&want))));
    }
    let mut h = start(vec![data_file("label-clip")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().doc.apply("Labels", |p| {
        let l = &mut p.graph_mut(graph).unwrap().layers[0];
        let font = l.new_label_font();
        l.labels.push(argos_core::graph::TextLabel::new("note", 0.3, 0.3, font));
    });
    let texts = |h: &Harness<'static, ArgosApp>| -> Vec<(String, f64, f64)> {
        project(h).graph(graph).unwrap().layers[0].labels.iter().map(|l| (l.text.clone(), l.x, l.y)).collect()
    };
    let n = texts(&h).len();
    h.state_mut().apply(Action::CopyLabel { graph, layer: 0, label: n - 1, cut: true }, &ctx);
    settle(&mut h);
    assert_eq!(texts(&h).len(), n - 1, "Cut deletes the label");
    // Paste at the page point of the frame's centre.
    let g = project(&h).graph(graph).unwrap();
    let f = g.absolute_frame(0).unwrap();
    let page = ((f.left + 0.5 * f.width) * g.page.width_pt, (f.top + 0.5 * f.height) * g.page.height_pt);
    h.state_mut().apply(Action::PasteShape { graph, layer: 0, page }, &ctx);
    settle(&mut h);
    let last = texts(&h).last().cloned().unwrap();
    assert_eq!(last.0, "note");
    assert!((last.1 - 0.5).abs() < 1e-9 && (last.2 - 0.5).abs() < 1e-9, "{last:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Paste text"));
}

#[test]
fn an_axis_title_is_copied_as_a_text_label_and_cut_deletes_the_title() {
    // T148: an axis title's right-click Cut and Copy.
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("title-clip")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    let shown = argos_plot::axis_title(project(&h), graph, 0, true).unwrap();
    assert!(!shown.is_empty());
    h.state_mut().apply(Action::CopyTitle { graph, layer: 0, y: true, cut: true }, &ctx);
    settle(&mut h);
    assert!(!project(&h).graph(graph).unwrap().layers[0].y_axis.show_title, "Cut deletes the title");
    assert_eq!(h.state().doc.undo_label(), Some("Delete axis title"));
    let g = project(&h).graph(graph).unwrap();
    let f = g.absolute_frame(0).unwrap();
    let page = (f.left * g.page.width_pt, f.top * g.page.height_pt);
    let before = g.layers[0].labels.len();
    h.state_mut().apply(Action::PasteShape { graph, layer: 0, page }, &ctx);
    settle(&mut h);
    let l = &project(&h).graph(graph).unwrap().layers[0];
    assert_eq!(l.labels.len(), before + 1);
    let pasted = l.labels.last().unwrap();
    assert_eq!((pasted.text.as_str(), pasted.rotation_deg), (shown.as_str(), 90.0));
    assert_eq!(pasted.font, l.y_axis.title_font);
}

#[test]
fn the_graph_edit_menu_and_ctrl_c_v_copy_and_paste_the_selected_object() {
    // T149: Edit > Cut, Copy, Paste and Clear on a graph, and Ctrl+C / Ctrl+V.
    use argos_plot::scene::ObjectKind;
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("graph-edit-clip")]);
    let id = graph(&h).id;
    let rect = Shape::new(ShapeKind::Rectangle, (0.2, 0.3), (0.4, 0.5));
    h.state_mut().doc.apply("Shapes", |p| p.graph_mut(id).unwrap().layers[0].shapes = vec![rect]);
    show_window(&mut h, "Graph1 - sample");
    // Nothing selected, nothing copied: the four items are greyed.
    h.state_mut().graphs.get_mut(&id).unwrap().selected = None;
    settle(&mut h);
    for op in [menus::GraphClip::Copy, menus::GraphClip::Paste, menus::GraphClip::Clear] {
        let r = menus::resolve(&menus::Cmd::GraphClipboard(op), &h.state().menu_context());
        assert!(r.is_err(), "{op:?} needs a selection or a copy");
    }
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Shape(0)));
    settle(&mut h);
    menu_path(&mut h, &["Edit", "Copy"]);
    // Paste goes to the last clicked point; set one in the frame's lower half.
    let g = graph(&h);
    let f = g.absolute_frame(0).unwrap();
    let at = ((f.left + 0.6 * f.width) * g.page.width_pt, (f.top + 0.7 * f.height) * g.page.height_pt);
    h.state_mut().graphs.get_mut(&id).unwrap().last_click = Some(at);
    menu_path(&mut h, &["Edit", "Paste"]);
    let s = shapes(&h);
    assert_eq!(s.len(), 2);
    assert!((s[1].x1 - 0.6).abs() < 1e-9 && (s[1].y1 - 0.7).abs() < 1e-9, "{:?}", s[1]);
    // Ctrl+V pastes once more at the same point.
    h.event(egui::Event::Paste(String::new()));
    settle(&mut h);
    assert_eq!(shapes(&h).len(), 3);
    // Clear deletes the selected object.
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Shape(0)));
    settle(&mut h);
    menu_path(&mut h, &["Edit", "Clear"]);
    assert_eq!(shapes(&h).len(), 2);
    assert_eq!(h.state().doc.undo_label(), Some("Delete drawn object"));
}

#[test]
fn format_object_properties_opens_the_selected_objects_window() {
    // T150: Format > Object Properties... on a graph.
    use argos_plot::scene::ObjectKind;
    let mut h = start(vec![data_file("object-props")]);
    let id = graph(&h).id;
    let rect = Shape::new(ShapeKind::Rectangle, (0.2, 0.3), (0.4, 0.5));
    h.state_mut().doc.apply("Shapes", |p| p.graph_mut(id).unwrap().layers[0].shapes = vec![rect]);
    show_window(&mut h, "Graph1 - sample");
    h.state_mut().graphs.get_mut(&id).unwrap().selected = None;
    settle(&mut h);
    let r = menus::resolve(&menus::Cmd::ObjectProperties, &h.state().menu_context());
    assert!(r.is_err(), "greyed without a selection");
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Shape(0)));
    settle(&mut h);
    menu_path(&mut h, &["Format", "Object Properties..."]);
    assert!(h.state().shape_dialog.is_some(), "the drawn object's window");
    h.state_mut().shape_dialog = None;
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::YAxis));
    settle(&mut h);
    menu_path(&mut h, &["Format", "Object Properties..."]);
    assert_eq!(h.state().graph_props.as_ref().map(|d| d.tab()), Some(PropsTab::YAxis));
}

#[test]
fn the_plot_menus_probability_and_qq_plot_open_their_windows() {
    // T151: Plot > Statistics > Probability Plot and Q-Q Plot run the Statistics windows.
    use crate::dialogs::analysis::AnalysisKind;
    let plot = menus::bar(menus::WindowKind::Workbook).iter().find(|m| m.name() == "Plot").unwrap();
    let mut found = Vec::new();
    menus::walk(&plot.entries, &mut |i| {
        if let Some(menus::Cmd::Analyze(k @ (AnalysisKind::ProbPlot | AnalysisKind::QQPlot))) = &i.cmd {
            found.push((menus::plain(&i.label), *k));
        }
    });
    assert_eq!(
        found,
        [("Probability Plot".to_string(), AnalysisKind::ProbPlot), ("Q-Q Plot".to_string(), AnalysisKind::QQPlot)]
    );
    let mut h = start(vec![data_file("plot-menu-prob")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let action = menus::resolve(&menus::Cmd::Analyze(AnalysisKind::QQPlot), &h.state().menu_context()).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(h.state().analysis.as_ref().map(|a| a.kind()), Some(AnalysisKind::QQPlot));
}

#[test]
fn the_3d_scatter_and_trajectory_items_make_xyz_graphs() {
    // T155: Plot > 3D Symbol/Bar/Vector > 3D Scatter and 3D Trajectory.
    use argos_core::template::Template;
    let plot = menus::bar(menus::WindowKind::Workbook).iter().find(|m| m.name() == "Plot").unwrap();
    let mut found = Vec::new();
    menus::walk(&plot.entries, &mut |i| {
        if let Some(menus::Cmd::Plot(
            t @ (Template::Scatter3d | Template::Trajectory3d | Template::Bars3d | Template::Scatter3dError),
        )) = &i.cmd
        {
            found.push(*t);
        }
    });
    // T156 added 3D Bars and 3D Scatter + Error Bar.
    assert_eq!(found, [Template::Bars3d, Template::Scatter3d, Template::Trajectory3d, Template::Scatter3dError]);
    // The sample's "up" column with "down" after it as Z.
    let mut h = start(vec![data_file("plot-3d")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    let before = project(&h).graphs().count();
    let action = menus::resolve(&menus::Cmd::Plot(Template::Scatter3d), &h.state().menu_context()).unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(action, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).graphs().count(), before + 1);
    let g = project(&h).graphs().last().unwrap();
    assert!(g.layers[0].coords.space3d().is_some());
    assert!(g.layers[0].plots[0].size_from.is_some(), "the Z column");
}

#[test]
fn the_legend_is_copied_as_a_label_that_draws_its_symbols_and_cut_hides_it() {
    // T178: the legend's right-click Cut and Copy, pasted by the page's Paste.
    crate::shape_clip::clear();
    let legend = menus::graph_legend_menu(0, false, false, Some(false));
    for want in [menus::Cmd::CopyLegend { layer: 0, cut: true }, menus::Cmd::CopyLegend { layer: 0, cut: false }] {
        assert!(legend.iter().any(|e| matches!(e, menus::Entry::Item(i) if i.cmd.as_ref() == Some(&want))));
    }
    let mut h = start(vec![data_file("legend-clip")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    let text = argos_plot::legend_text(project(&h), graph, 0).unwrap();
    assert!(text.contains(r"\l(1)"), "{text}");
    h.state_mut().apply(Action::CopyLegend { graph, layer: 0, cut: true }, &ctx);
    settle(&mut h);
    assert!(!project(&h).graph(graph).unwrap().layers[0].legend.visible, "Cut hides the legend");
    assert_eq!(h.state().doc.undo_label(), Some("Delete legend"));
    let g = project(&h).graph(graph).unwrap();
    let f = g.absolute_frame(0).unwrap();
    let page = ((f.left + 0.5 * f.width) * g.page.width_pt, (f.top + 0.5 * f.height) * g.page.height_pt);
    h.state_mut().apply(Action::PasteShape { graph, layer: 0, page }, &ctx);
    settle(&mut h);
    let l = &project(&h).graph(graph).unwrap().layers[0];
    let pasted = l.labels.last().unwrap();
    assert_eq!(pasted.text, text);
    assert_eq!(pasted.font, l.legend.font);
    // The pasted label draws the plot's line sample, as the legend did.
    let scene = argos_plot::graph_scene(project(&h), graph).unwrap();
    let k = l.labels.len() - 1;
    let obj = scene.layers[0].objects.iter().find(|o| o.kind == ObjectKind::Label(k)).expect("drawn");
    let items = &scene.layers[0].overlay[obj.items.clone()];
    assert!(items.iter().any(|i| matches!(i, argos_plot::scene::Item::Path { fill: None, .. })), "a line sample");
}

/// Selects the graph's objects as Shift+click does: the last one is the reference (layer 0).
fn select(h: &mut Harness<'static, ArgosApp>, objects: &[argos_plot::scene::ObjectKind]) {
    let id = graph(h).id;
    let state = h.state_mut().graphs.get_mut(&id).unwrap();
    state.also = objects[..objects.len() - 1].iter().map(|k| (0, *k)).collect();
    state.selected = objects.last().map(|k| (0, *k));
    settle(h);
}

#[test]
fn several_selected_objects_are_copied_cut_and_pasted_together_in_one_step_each() {
    // T125: Edit > Copy, Cut and Paste, and a right-click Copy on one of them, take every selected
    // drawn object and text label; the pasted set keeps the places the objects had.
    use argos_plot::scene::ObjectKind;
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("shape-clip-several")]);
    let id = graph(&h).id;
    let mut a = Shape::new(ShapeKind::Rectangle, (0.2, 0.3), (0.4, 0.5));
    a.fill = Some(argos_core::Color::rgba(220, 20, 20, 255));
    let b = Shape::new(ShapeKind::Ellipse, (0.6, 0.6), (0.7, 0.8));
    h.state_mut().doc.apply("Shapes", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        l.shapes = vec![a.clone(), b.clone()];
        let font = l.new_label_font();
        l.labels.push(argos_core::graph::TextLabel::new("note", 0.3, 0.85, font));
    });
    show_window(&mut h, "Graph1 - sample");
    let labels = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].labels.clone();
    let before = (shapes(&h), labels(&h));
    let all = [ObjectKind::Shape(0), ObjectKind::Shape(1), ObjectKind::Label(0)];

    select(&mut h, &all);
    menu_path(&mut h, &["Edit", "Copy"]);
    assert_eq!((shapes(&h), labels(&h)), before, "Copy changes nothing");
    let g = graph(&h);
    let f = g.absolute_frame(0).unwrap();
    let at = ((f.left + 0.6 * f.width) * g.page.width_pt, (f.top + 0.7 * f.height) * g.page.height_pt);
    h.state_mut().graphs.get_mut(&id).unwrap().last_click = Some(at);
    // Ctrl+V: the Paste entry of the Edit menu closes when the last click is set.
    h.event(egui::Event::Paste(String::new()));
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Paste objects"));
    let s = shapes(&h);
    assert_eq!((s.len(), labels(&h).len()), (4, 2), "the three objects, pasted once");
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // The copies keep their places relative to each other (in the same frame, so in fractions too).
    assert!(close(s[2].x1, 0.6) && close(s[2].y1, 0.7), "the set's top-left corner at the point: {:?}", s[2]);
    assert!(close(s[3].x1 - s[2].x1, 0.4) && close(s[3].y1 - s[2].y1, 0.3), "{:?}", s[3]);
    assert!(close(labels(&h)[1].x - s[2].x1, 0.1) && close(labels(&h)[1].y - s[2].y1, 0.55), "{:?}", labels(&h));
    ctrl(&mut h, egui::Key::Z);
    assert_eq!((shapes(&h), labels(&h)), before, "one undo step for the paste");

    select(&mut h, &all);
    menu_path(&mut h, &["Edit", "Cut"]);
    assert_eq!(h.state().doc.undo_label(), Some("Cut objects"));
    assert!(shapes(&h).is_empty() && labels(&h).is_empty(), "all three are cut");
    ctrl(&mut h, egui::Key::Z);
    assert_eq!((shapes(&h), labels(&h)), before, "one undo step brings them back");

    // A right-click Copy on one member takes all of them; the page's Paste puts them down, twice.
    // The clipboard is emptied first, so that the paste below can only hold what this Copy took.
    crate::shape_clip::clear();
    select(&mut h, &all);
    context(&mut h, (0.3, 0.4), "Copy");
    assert!(crate::shape_clip::has(), "the right-click Copy put the selection on the clipboard");
    assert_eq!(shapes(&h).len(), 2, "Copy changes nothing");
    // The page's Paste at a point, as its menu item does.
    let ctx = h.ctx.clone();
    let g = graph(&h);
    let f = g.absolute_frame(0).unwrap();
    let page = ((f.left + 0.45 * f.width) * g.page.width_pt, (f.top + 0.72 * f.height) * g.page.height_pt);
    h.state_mut().apply(Action::PasteShape { graph: id, layer: 0, page }, &ctx);
    settle(&mut h);
    h.state_mut().apply(Action::PasteShape { graph: id, layer: 0, page }, &ctx);
    settle(&mut h);
    assert_eq!((shapes(&h).len(), labels(&h).len()), (6, 3), "two pastes of three objects");
    assert_eq!(h.state().doc.undo_label(), Some("Paste objects"));
}

#[test]
fn cutting_several_objects_closes_the_properties_window_of_their_layer() {
    // T125: the window names its object by index; after the cut that index is the third rectangle.
    use argos_plot::scene::ObjectKind;
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("shape-clip-several-window")]);
    let id = graph(&h).id;
    let three: Vec<Shape> = [0.1, 0.4, 0.7]
        .map(|x| {
            let mut s = Shape::new(ShapeKind::Rectangle, (x, 0.3), (x + 0.2, 0.5));
            s.fill = Some(argos_core::Color::rgba(220, 20, 20, 255));
            s
        })
        .into();
    h.state_mut().doc.apply("Shapes", |p| p.graph_mut(id).unwrap().layers[0].shapes = three.clone());
    show_window(&mut h, "Graph1 - sample");
    select(&mut h, &[ObjectKind::Shape(0)]);
    menu_path(&mut h, &["Format", "Object Properties..."]);
    assert!(h.state().shape_dialog.is_some(), "the first rectangle's window");
    select(&mut h, &[ObjectKind::Shape(0), ObjectKind::Shape(1)]);
    menu_path(&mut h, &["Edit", "Copy"]);
    assert!(h.state().shape_dialog.is_some(), "Copy leaves the window open");
    menu_path(&mut h, &["Edit", "Cut"]);
    assert_eq!(shapes(&h), three[2..]);
    assert!(h.state().shape_dialog.is_none(), "the window would now edit the third rectangle");
}

/// A drag of the frame from fraction `a` to `b` with Ctrl held (Cmd on a Mac), as Ctrl+drag (T125).
fn ctrl_drag_frame(h: &mut Harness<'static, ArgosApp>, a: (f64, f64), b: (f64, f64)) {
    let ctrl = egui::Modifiers::COMMAND;
    let (from, to) = (frame_point(h, a.0, a.1), frame_point(h, b.0, b.1));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: ctrl,
    };
    for event in [
        egui::Event::PointerMoved(from),
        button(from, true),
        egui::Event::PointerMoved(from.lerp(to, 0.5)),
        egui::Event::PointerMoved(to),
        button(to, false),
    ] {
        h.event_modifiers(event, ctrl);
        h.step();
    }
    settle(h);
}

fn close_to(a: f64, b: f64) -> bool {
    (a - b).abs() < 0.01
}

fn filled_rect() -> Shape {
    let mut rect = Shape::new(ShapeKind::Rectangle, (0.2, 0.3), (0.4, 0.5));
    rect.fill = Some(argos_core::Color::rgba(220, 20, 20, 255));
    rect
}

#[test]
fn ctrl_drag_copies_a_drawn_object_and_the_copy_is_selected_in_one_undo_step() {
    use argos_plot::scene::ObjectKind;
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("ctrl-drag-shape")]);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Shape", |p| p.graph_mut(id).unwrap().layers[0].shapes = vec![filled_rect()]);
    settle(&mut h);
    ctrl_drag_frame(&mut h, (0.3, 0.4), (0.5, 0.6));
    let s = shapes(&h);
    assert_eq!(s.len(), 2, "the original stays and a copy is made");
    assert!(close_to(s[0].x1.min(s[0].x2), 0.2) && close_to(s[0].y1.min(s[0].y2), 0.3), "{:?}", s[0]);
    let copy = &s[1];
    assert!(close_to(copy.x1.min(copy.x2), 0.4) && close_to(copy.y1.min(copy.y2), 0.5), "{copy:?}");
    assert!(close_to(copy.x1.max(copy.x2), 0.6) && close_to(copy.y1.max(copy.y2), 0.7), "{copy:?}");
    assert_eq!(copy.group, None);
    assert_eq!(h.state().doc.undo_label(), Some("Copy objects"));
    assert_eq!(h.state().graphs[&id].selected, Some((0, ObjectKind::Shape(1))), "the copy is selected");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(shapes(&h).len(), 1, "one undo removes the copy");
}

#[test]
fn ctrl_drag_copies_a_text_label_and_leaves_the_original() {
    let mut h = start(vec![data_file("ctrl-drag-label")]);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Label", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        let font = l.new_label_font();
        l.labels.push(argos_core::graph::TextLabel::new("note", 0.3, 0.3, font));
    });
    settle(&mut h);
    let (x0, y0) =
        (project(&h).graph(id).unwrap().layers[0].labels[0].x, project(&h).graph(id).unwrap().layers[0].labels[0].y);
    ctrl_drag_frame(&mut h, (0.32, 0.28), (0.52, 0.48));
    let labels = project(&h).graph(id).unwrap().layers[0].labels.clone();
    assert_eq!(labels.len(), 2, "the label is copied");
    assert!(close_to(labels[0].x, x0) && close_to(labels[0].y, y0), "the original stays");
    assert!(close_to(labels[1].x, x0 + 0.2) && close_to(labels[1].y, y0 + 0.2), "{:?}", labels[1]);
    assert_eq!(labels[1].group, None);
    assert_eq!(h.state().doc.undo_label(), Some("Copy objects"));
}

#[test]
fn ctrl_drag_copies_several_selected_objects_in_one_undo_step() {
    use argos_plot::scene::ObjectKind;
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("ctrl-drag-several")]);
    let id = graph(&h).id;
    let ellipse = Shape::new(ShapeKind::Ellipse, (0.6, 0.6), (0.7, 0.8));
    h.state_mut().doc.apply("Objects", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        l.shapes = vec![filled_rect(), ellipse.clone()];
        l.shapes[0].group = Some(1);
        let font = l.new_label_font();
        let mut note = argos_core::graph::TextLabel::new("note", 0.3, 0.85, font);
        note.group = Some(1);
        l.labels.push(note);
    });
    settle(&mut h);
    let before_labels = project(&h).graph(id).unwrap().layers[0].labels.clone();
    select(&mut h, &[ObjectKind::Shape(0), ObjectKind::Shape(1), ObjectKind::Label(0)]);
    ctrl_drag_frame(&mut h, (0.3, 0.4), (0.4, 0.5));
    let s = shapes(&h);
    assert_eq!(s.len(), 4, "two shapes, each with a copy");
    assert!(close_to(s[2].x1.min(s[2].x2), 0.3) && close_to(s[2].y1.min(s[2].y2), 0.4), "{:?}", s[2]);
    let labels = project(&h).graph(id).unwrap().layers[0].labels.clone();
    assert_eq!(labels.len(), 2, "the label is copied too");
    assert!(close_to(labels[1].x, before_labels[0].x + 0.1) && close_to(labels[1].y, before_labels[0].y + 0.1));
    assert_eq!((s[0].group, labels[0].group), (Some(1), Some(1)), "the originals stay grouped");
    assert_eq!((s[2].group, labels[1].group), (None, None), "the copies are in no group");
    assert_eq!(h.state().doc.undo_label(), Some("Copy objects"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!((shapes(&h).len(), project(&h).graph(id).unwrap().layers[0].labels.len()), (2, 1));
}

#[test]
fn a_ctrl_click_copies_nothing_and_a_plain_drag_still_moves() {
    let mut h = start(vec![data_file("ctrl-click-move")]);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Shape", |p| p.graph_mut(id).unwrap().layers[0].shapes = vec![filled_rect()]);
    settle(&mut h);
    let at = frame_point(&h, 0.3, 0.4);
    h.event_modifiers(egui::Event::PointerMoved(at), egui::Modifiers::COMMAND);
    h.step();
    for pressed in [true, false] {
        h.event_modifiers(
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::COMMAND,
            },
            egui::Modifiers::COMMAND,
        );
        h.step();
    }
    settle(&mut h);
    assert_eq!(shapes(&h).len(), 1, "a Ctrl+click without movement makes no copy");
    drag_frame(&mut h, (0.3, 0.4), (0.5, 0.6));
    let s = shapes(&h);
    assert_eq!(s.len(), 1, "a drag without Ctrl moves the object");
    assert!(close_to(s[0].x1.min(s[0].x2), 0.4), "{:?}", s[0]);
}

#[test]
fn escape_during_a_ctrl_drag_copies_nothing_and_the_clipboard_is_kept() {
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("ctrl-drag-escape")]);
    let id = graph(&h).id;
    // The rectangle goes on the clipboard; the Ctrl+drag is of the ellipse, so a copy of the
    // dragged object would show up as a pasted Ellipse.
    let mut ellipse = Shape::new(ShapeKind::Ellipse, (0.6, 0.6), (0.7, 0.8));
    ellipse.fill = Some(argos_core::Color::rgba(20, 20, 220, 255));
    h.state_mut().doc.apply("Shapes", |p| p.graph_mut(id).unwrap().layers[0].shapes = vec![filled_rect(), ellipse]);
    settle(&mut h);
    assert!(crate::shape_clip::copy(project(&h).graph(id).unwrap(), 0, 0));
    // A Ctrl+drag of the ellipse with Escape pressed while the button is down: nothing is copied and nothing moves.
    let ctrl = egui::Modifiers::COMMAND;
    let (from, to) = (frame_point(&h, 0.65, 0.7), frame_point(&h, 0.75, 0.8));
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: ctrl,
    };
    let escape =
        egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: ctrl };
    for event in [
        egui::Event::PointerMoved(from),
        button(from, true),
        egui::Event::PointerMoved(from.lerp(to, 0.5)),
        escape,
        egui::Event::PointerMoved(to),
        button(to, false),
    ] {
        h.event_modifiers(event, ctrl);
        h.step();
    }
    settle(&mut h);
    assert_eq!(shapes(&h).len(), 2, "Escape leaves no copy");
    assert!(close_to(shapes(&h)[1].x1.min(shapes(&h)[1].x2), 0.6), "and the ellipse does not move");
    // A Ctrl+drag after that copies again, and the clipboard still holds only the rectangle.
    ctrl_drag_frame(&mut h, (0.65, 0.7), (0.75, 0.8));
    assert_eq!(shapes(&h).len(), 3, "a Ctrl+drag copies");
    let pasted = crate::shape_clip::placed_all(project(&h).graph(id).unwrap(), 0, (0.0, 0.0));
    assert!(
        matches!(pasted.as_slice(), [crate::shape_clip::Pasted::Shape(s)] if s.kind == ShapeKind::Rectangle),
        "the clipboard holds one Rectangle, not the dragged Ellipse"
    );
}

#[test]
fn escape_during_a_ctrl_drag_still_cancels_when_ctrl_is_let_go_before_the_button() {
    let mut h = start(vec![data_file("ctrl-drag-escape-release")]);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Label", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        let font = l.new_label_font();
        l.labels.push(argos_core::graph::TextLabel::new("note", 0.3, 0.3, font));
    });
    settle(&mut h);
    let x0 = project(&h).graph(id).unwrap().layers[0].labels[0].x;
    let ctrl = egui::Modifiers::COMMAND;
    let (from, to) = (frame_point(&h, 0.32, 0.28), frame_point(&h, 0.52, 0.48));
    let press = |pos, pressed, modifiers| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    let escape =
        egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: ctrl };
    // Ctrl is held for the press and the Escape, then let go; the button is let go last.
    for (event, modifiers) in [
        (egui::Event::PointerMoved(from), ctrl),
        (press(from, true, ctrl), ctrl),
        (egui::Event::PointerMoved(from.lerp(to, 0.5)), ctrl),
        (escape, ctrl),
        (egui::Event::PointerMoved(to), egui::Modifiers::NONE),
    ] {
        h.event_modifiers(event, modifiers);
        h.step();
    }
    // Frames with Ctrl up before the button is let go, so the release sees Ctrl up.
    h.step();
    h.step();
    h.event_modifiers(press(to, false, egui::Modifiers::NONE), egui::Modifiers::NONE);
    h.step();
    settle(&mut h);
    let labels = project(&h).graph(id).unwrap().layers[0].labels.clone();
    assert_eq!(labels.len(), 1, "no copy after Escape, even with Ctrl let go before the button");
    assert!(close_to(labels[0].x, x0), "and the label does not move: {:?} x0={x0}", labels[0]);
    assert_eq!(h.state().doc.undo_label(), Some("Label"), "no change was made");
}

#[test]
fn ctrl_drag_of_an_unselected_label_copies_only_that_label() {
    use argos_plot::scene::ObjectKind;
    crate::shape_clip::clear();
    let mut h = start(vec![data_file("ctrl-drag-unselected")]);
    let id = graph(&h).id;
    let ellipse = Shape::new(ShapeKind::Ellipse, (0.6, 0.6), (0.7, 0.8));
    h.state_mut().doc.apply("Objects", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        l.shapes = vec![filled_rect(), ellipse.clone()];
        let font = l.new_label_font();
        l.labels.push(argos_core::graph::TextLabel::new("note", 0.75, 0.2, font));
    });
    settle(&mut h);
    // The rectangle and the ellipse are selected; the label is not.
    select(&mut h, &[ObjectKind::Shape(0), ObjectKind::Shape(1)]);
    ctrl_drag_frame(&mut h, (0.77, 0.18), (0.97, 0.38));
    let s = shapes(&h);
    assert_eq!(s.len(), 2, "the selected objects are neither copied nor moved");
    assert!(close_to(s[0].x1.min(s[0].x2), 0.2) && close_to(s[1].x1.min(s[1].x2), 0.6), "{s:?}");
    let labels = project(&h).graph(id).unwrap().layers[0].labels.clone();
    assert_eq!(labels.len(), 2, "the dragged label is copied");
    assert!(close_to(labels[0].x, 0.75) && close_to(labels[0].y, 0.2), "the original stays");
    assert!(close_to(labels[1].x, 0.95) && close_to(labels[1].y, 0.4), "{:?}", labels[1]);
}

/// Drags from `a` to `b` with Escape pressed half way; Ctrl is as `ctrl` says before, at and after the Escape.
fn drag_with_escape(h: &mut Harness<'static, ArgosApp>, a: (f64, f64), b: (f64, f64), ctrl: [bool; 3]) {
    let (from, to) = (frame_point(h, a.0, a.1), frame_point(h, b.0, b.1));
    let [before, at, after] = ctrl.map(|c| if c { egui::Modifiers::COMMAND } else { egui::Modifiers::NONE });
    let button = |pos, pressed, modifiers| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers,
    };
    let escape =
        egui::Event::Key { key: egui::Key::Escape, physical_key: None, pressed: true, repeat: false, modifiers: at };
    for (event, modifiers) in [
        (egui::Event::PointerMoved(from), before),
        (button(from, true, before), before),
        (egui::Event::PointerMoved(from.lerp(to, 0.5)), before),
        (escape, at),
        (egui::Event::PointerMoved(to), after),
        (button(to, false, after), after),
    ] {
        h.event_modifiers(event, modifiers);
        h.step();
    }
    settle(h);
}

#[test]
fn escape_cancels_a_drag_of_objects_whatever_ctrl_is() {
    use argos_plot::scene::ObjectKind;
    let mut h = start(vec![data_file("drag-escape-ctrl")]);
    let id = graph(&h).id;
    h.state_mut().doc.apply("Objects", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        l.shapes = vec![filled_rect()];
        let font = l.new_label_font();
        l.labels.push(argos_core::graph::TextLabel::new("note", 0.7, 0.3, font));
    });
    settle(&mut h);
    let (rect, label) = (ObjectKind::Shape(0), ObjectKind::Label(0));
    let layer = |h: &Harness<'static, ArgosApp>| project(h).graph(id).unwrap().layers[0].clone();
    let original = layer(&h);
    // Ctrl let go before the Escape (the only order on Windows), Ctrl pressed after it, and no Ctrl at all.
    for ctrl in [[true, false, false], [false, false, true], [false, false, false]] {
        for (selection, from) in
            [(vec![rect], (0.3, 0.4)), (vec![label], (0.72, 0.28)), (vec![label, rect], (0.3, 0.4))]
        {
            select(&mut h, &selection);
            drag_with_escape(&mut h, from, (from.0 + 0.1, from.1 + 0.1), ctrl);
            let now = layer(&h);
            assert_eq!(now.shapes, original.shapes, "{selection:?} {ctrl:?}");
            assert_eq!(now.labels, original.labels, "{selection:?} {ctrl:?}");
            assert_eq!(h.state().doc.undo_label(), Some("Objects"), "{selection:?} {ctrl:?}");
        }
    }
    // The next drag works again.
    select(&mut h, &[label]);
    drag_frame(&mut h, (0.72, 0.28), (0.82, 0.38));
    assert!(close_to(layer(&h).labels[0].x, 0.8), "a drag without Escape moves the label");
}

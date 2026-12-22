//! The Apply Formats window (T72, graphing 26.5 and 26.20): the check boxes of an axis format, and
//! what Apply Scope and Apply To reach.
use super::*;
use argos_core::format_clip::{AxisPart, GraphPart};
use argos_core::project::Folder;
use argos_core::{Color, Graph, Project};

/// The graph of the data file with a red, 3 pt X axis from 1 to 3 on the clipboard, then plain again.
/// Three more graphs: one beside it, one in a subfolder, one in that subfolder's own subfolder.
fn setup(tag: &str, part: AxisPart) -> (Harness<'static, ArgosApp>, [WindowId; 4]) {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Graph1 - sample");
    let first = graph(&h).id;
    let ids = h.state_mut().doc.apply("more graphs", |p| {
        let mut second = || p.add_graph(argos_core::template::Template::Line);
        let ids = [first, second(), second(), second()];
        let deep = Folder { name: "Deep".into(), windows: vec![ids[3]], ..Default::default() };
        p.root.folders.push(Folder {
            name: "Sub".into(),
            windows: vec![ids[2]],
            folders: vec![deep],
            ..Default::default()
        });
        ids
    });
    let mut source = graph(&h).clone();
    let x = &mut source.layers[0].x_axis;
    (x.color, x.line_width_pt, x.min, x.max) = (Color::RED, 3.0, Some(1.0), Some(3.0));
    x.title = Some("Copied title".into());
    let mut from = Project::new();
    from.windows.push(argos_core::Window::Graph(source));
    let from = argos_core::Document::new(from);
    assert!(crate::format_clip_ui::copy_axis(&from, first, 0, false, part));
    settle(&mut h);
    // New windows come to the front.
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Focus(first), &ctx);
    settle(&mut h);
    (h, ids)
}

fn select(h: &mut Harness<'static, ArgosApp>, graph: WindowId, what: Option<(usize, ObjectKind)>) {
    h.state_mut().graphs.get_mut(&graph).unwrap().selected = what;
    settle(h);
}

fn open(h: &mut Harness<'static, ArgosApp>) {
    menu(h, "Edit", "Paste Format...");
}

fn choose_scope(h: &mut Harness<'static, ArgosApp>, scope: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Apply Scope").click();
    settle(h);
    click(h, scope);
}

fn off(h: &Harness<'static, ArgosApp>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().is_disabled()
}

/// (colour is red, line width) of the X and Y axes of a layer.
fn axes(g: &Graph, layer: usize) -> [(bool, f64); 2] {
    let l = &g.layers[layer];
    [&l.x_axis, &l.y_axis].map(|a| (a.color == Color::RED, a.line_width_pt))
}

fn x_is_red(h: &Harness<'static, ArgosApp>, id: WindowId) -> bool {
    project(h).graph(id).unwrap().layers[0].x_axis.color == Color::RED
}

#[test]
fn a_selected_axis_is_the_scope_and_takes_the_whole_format() {
    let (mut h, ids) = setup("apply-selection", AxisPart::All);
    select(&mut h, ids[0], Some((0, ObjectKind::YAxis)));
    open(&mut h);
    assert!(h.query_by_label("Bottom Axes").is_none(), "no Apply To for the selection");
    let before = project(&h).clone();
    click(&mut h, "Apply");
    let l = &graph(&h).layers[0];
    assert_eq!((l.y_axis.color, l.y_axis.min, l.y_axis.max), (Color::RED, Some(1.0), Some(3.0)));
    let mut expected = before.clone();
    expected.graph_mut(ids[0]).unwrap().layers[0].y_axis = l.y_axis.clone();
    assert_eq!(project(&h), &expected, "only the selected axis changed");
    click(&mut h, "Undo Apply");
    assert_eq!(project(&h), &before);
    // Without a selected axis the scope is the graph again, and Apply To shows.
    select(&mut h, ids[0], None);
    assert!(h.query_by_label("Bottom Axes").is_some());
}

#[test]
fn the_active_graph_scope_reaches_the_bottom_or_left_axes_of_every_layer() {
    let (mut h, ids) = setup("apply-active", AxisPart::Styles);
    h.state_mut().doc.apply("layer", |p| {
        let g = p.graph_mut(ids[0]).unwrap();
        g.layers.push(g.layers[0].clone());
    });
    select(&mut h, ids[0], None);
    let plain = axes(graph(&h), 0)[0];
    open(&mut h);
    click(&mut h, "Apply");
    for layer in 0..2 {
        assert_eq!(axes(graph(&h), layer), [(true, 3.0), plain], "layer {layer}");
    }
    click(&mut h, "Undo Apply");
    click(&mut h, "Left Axes");
    click(&mut h, "Apply");
    for layer in 0..2 {
        assert_eq!(axes(graph(&h), layer), [plain, (true, 3.0)], "layer {layer}");
    }
}

#[test]
fn all_is_ticked_and_the_groups_count_once_it_is_off() {
    let (mut h, ids) = setup("apply-groups", AxisPart::All);
    select(&mut h, ids[0], None);
    open(&mut h);
    const GROUPS: [&str; 11] = [
        "Line",
        "Colors",
        "Scales",
        "Tick Direction",
        "Tick Labels",
        "Thickness",
        "Title Dimensions",
        "Ticks",
        "Title Styles",
        "Styles",
        "Title Text",
    ];
    assert!(GROUPS.iter().all(|g| off(&h, g)), "greyed while All is ticked");
    assert!(!off(&h, "Apply"));
    click(&mut h, "All");
    assert!(GROUPS.iter().all(|g| !off(&h, g)));
    assert!(off(&h, "Apply"), "nothing is ticked");
    click(&mut h, "Thickness");
    click(&mut h, "Title Text");
    let before = graph(&h).clone();
    click(&mut h, "Apply");
    let mut expected = before.clone();
    expected.layers[0].x_axis.line_width_pt = 3.0;
    expected.layers[0].x_axis.title = Some("Copied title".into());
    assert_eq!(graph(&h), &expected);
    // The same again changes nothing and adds no undo step.
    let revision = h.state().doc.revision();
    click(&mut h, "Apply");
    assert_eq!(h.state().doc.revision(), revision);
    click(&mut h, "Undo Apply");
    assert_eq!(graph(&h), &before, "both groups are one undo step");
}

#[test]
fn a_scales_copy_offers_only_scales() {
    let (mut h, ids) = setup("apply-scales", AxisPart::Scales);
    select(&mut h, ids[0], None);
    open(&mut h);
    click(&mut h, "All");
    assert!(!off(&h, "Scales"));
    for group in ["Line", "Styles", "Title Dimensions", "Title Text"] {
        assert!(off(&h, group), "{group}");
    }
}

#[test]
fn folder_and_project_scopes_reach_other_graphs_in_one_undo_step() {
    let (mut h, ids) = setup("apply-project", AxisPart::Styles);
    select(&mut h, ids[0], None);
    let before = project(&h).clone();
    open(&mut h);
    choose_scope(&mut h, "All Graphs in this Folder");
    click(&mut h, "Apply");
    assert_eq!(ids.map(|id| x_is_red(&h, id)), [true, true, false, false], "the subfolders are left alone");
    click(&mut h, "Undo Apply");
    assert_eq!(project(&h), &before);
    choose_scope(&mut h, "All Graphs in this Project");
    click(&mut h, "Apply");
    assert_eq!(ids.map(|id| x_is_red(&h, id)), [true; 4]);
    assert_eq!(h.state().doc.undo_label(), Some("Apply Theme"));
    click(&mut h, "Undo Apply");
    assert_eq!(project(&h), &before);
}

#[test]
fn a_graph_format_goes_to_whole_graphs_even_with_an_axis_selected() {
    let (mut h, ids) = setup("apply-graph", AxisPart::Styles);
    h.state_mut().doc.apply("red", |p| p.graph_mut(ids[0]).unwrap().layers[0].x_axis.color = Color::RED);
    assert!(crate::format_clip_ui::copy_graph(&h.state().doc, ids[0], GraphPart::Colors));
    select(&mut h, ids[0], Some((0, ObjectKind::YAxis)));
    open(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Apply Scope").click();
    settle(&mut h);
    assert!(h.query_by_label("Selection").is_none(), "a graph format does not go to one axis");
    click(&mut h, "All Graphs in this Project");
    click(&mut h, "Apply");
    assert_eq!(ids.map(|id| x_is_red(&h, id)), [true; 4]);
    click(&mut h, "Colors");
    assert!(off(&h, "Apply"), "no group is ticked");
}

#[test]
fn the_open_window_works_on_the_graph_that_is_active_now() {
    let (mut h, ids) = setup("apply-follow", AxisPart::Styles);
    select(&mut h, ids[0], None);
    open(&mut h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Focus(ids[1]), &ctx);
    settle(&mut h);
    click(&mut h, "Apply");
    assert_eq!((x_is_red(&h, ids[0]), x_is_red(&h, ids[1])), (false, true));
}

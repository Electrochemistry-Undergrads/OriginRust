//! What the Format bar offers a whole graph object (graphing 7.13): the style buttons are grey, Greek sets the
//! Symbol font, and Fill Color and Line Color act on the object kinds Origin lets them act on.
use super::*;
use crate::object_format::Change;
use argos_core::Color;
use argos_core::graph::{Font, TextLabel};
use argos_core::shape::{Shape, ShapeKind};

const RED: Color = Color::rgb(255, 0, 0);
const BLUE: Color = Color::rgb(0, 0, 255);

fn setup(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    let id = graph(&h).id;
    let title = project(&h).windows.iter().find(|w| w.id() == id).unwrap().title();
    show_window(&mut h, &title);
    h.state_mut().doc.apply("Seed", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        l.labels.push(TextLabel::new("cm-2", 0.2, 0.2, Font::new("Arial", 18.0)));
        l.x_axis.title = Some("Time (s)".into());
        l.y_axis.title = None;
        let mut rect = Shape::new(ShapeKind::Rectangle, (0.2, 0.2), (0.4, 0.4));
        rect.fill = None;
        l.shapes = vec![rect, Shape::new(ShapeKind::Line, (0.5, 0.5), (0.8, 0.8))];
        l.legend.visible = true;
    });
    settle(&mut h);
    h
}

fn sel(h: &mut Harness<'static, ArgosApp>, object: ObjectKind) {
    let id = graph(h).id;
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, object));
    settle(h);
}

fn disabled(h: &Harness<'static, ArgosApp>, name: &str) -> bool {
    h.get_by_label(&format!("Format toolbar: {name}")).accesskit_node().is_disabled()
}

const STYLES: [&str; 5] = ["Bold", "Italic", "Underline", "Superscript", "Subscript"];
const TEXT_OBJECTS: [ObjectKind; 4] =
    [ObjectKind::Label(0), ObjectKind::XTitle, ObjectKind::YTitle, ObjectKind::Legend];

#[test]
fn style_buttons_are_grey_on_a_whole_text_object_and_the_rest_is_live() {
    let mut h = setup("fbr-grey");
    let before = project(&h).clone();
    for object in TEXT_OBJECTS {
        sel(&mut h, object);
        for name in STYLES {
            assert!(disabled(&h, name), "{name} on {object:?}");
        }
        for name in ["Greek", "Increase Font Size", "Decrease Font Size", "Font Color"] {
            assert!(!disabled(&h, name), "{name} on {object:?}");
        }
    }
    let id = graph(&h).id;
    h.state_mut().graphs.get_mut(&id).unwrap().selected = None;
    settle(&mut h);
    for name in STYLES.into_iter().chain(["Greek", "Fill Color", "Line Color"]) {
        assert!(disabled(&h, name), "{name} with nothing selected");
    }
    assert_eq!(project(&h), &before);
}

#[test]
fn greek_sets_the_symbol_font_of_a_whole_object_once() {
    let mut h = setup("fbr-greek");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed", |p| p.graph_mut(id).unwrap().layers[0].labels[0].text = "abg".into());
    sel(&mut h, ObjectKind::Label(0));
    let before = project(&h).clone();
    click(&mut h, "Format toolbar: Greek");
    let mut expected = before.clone();
    expected.graph_mut(id).unwrap().layers[0].labels[0].font.family = "Symbol".into();
    assert_eq!(project(&h), &expected, "the text is not rewritten");
    let svg = argos_plot::render_svg(project(&h), id).unwrap();
    assert!(svg.contains("\u{3b1}\u{3b2}\u{3b3}"), "the Symbol font draws Greek letters");
    let revision = h.state().doc.revision();
    click(&mut h, "Format toolbar: Greek");
    assert_eq!(h.state().doc.revision(), revision, "a second press changes nothing");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn fill_and_line_act_on_the_kinds_origin_lets_them() {
    let mut h = setup("fbr-kinds");
    // (object, Fill Color live, Line Color live)
    for (object, fill, line) in [
        (ObjectKind::Shape(0), true, true),
        (ObjectKind::Shape(1), false, true),
        (ObjectKind::Legend, true, true),
        (ObjectKind::Plot(0), false, true),
        (ObjectKind::XAxis, false, true),
        (ObjectKind::YAxis, false, true),
        (ObjectKind::Label(0), false, false),
    ] {
        sel(&mut h, object);
        assert_eq!(!disabled(&h, "Fill Color"), fill, "Fill Color on {object:?}");
        assert_eq!(!disabled(&h, "Line Color"), line, "Line Color on {object:?}");
    }
}

#[test]
fn line_color_colours_a_legend_frame_a_plot_and_an_axis() {
    let mut h = setup("fbr-lines");
    let id = graph(&h).id;
    let before = project(&h).clone();
    for object in [ObjectKind::Legend, ObjectKind::Plot(0), ObjectKind::XAxis] {
        sel(&mut h, object);
        click(&mut h, "Format toolbar: Line Color");
        click(&mut h, "Line Color: Red");
        assert_eq!(h.state().doc.undo_label(), Some("Format graph object"), "{object:?}");
        assert_eq!(graph_ui(&h).selected, Some((0, object)));
    }
    let layer = &graph(&h).layers[0];
    assert_eq!(layer.legend.frame_line, Some((RED, 0.75)));
    assert_eq!((layer.plots[0].line.color, layer.plots[0].symbol.color, layer.plots[0].auto_color), (RED, RED, false));
    assert_eq!((layer.x_axis.color, layer.x_axis.tick_font.color), (RED, RED));
    assert_eq!(layer.y_axis.color, before.graph(id).unwrap().layers[0].y_axis.color, "the other axis stays");
    let dir = save_dir("fbr-lines");
    let expected = layer.clone();
    let file = dir.join("lines.argos");
    h.state_mut().save_to(file.clone());
    let back = start(vec![file]);
    assert_eq!(graph(&back).layers[0], expected);
    for _ in 0..3 {
        menu(&mut h, "Edit", "Undo");
    }
    assert_eq!(project(&h), &before);
}

#[test]
fn a_stale_request_is_rejected_without_history() {
    let mut h = setup("fbr-stale");
    sel(&mut h, ObjectKind::Shape(0));
    let request = h.state().object_format().unwrap().request(Change::Line(RED));
    h.state_mut().doc.apply("Other change", |p| p.graph_mut(graph_id(&p.clone())).unwrap().name.push('x'));
    let changed = project(&h).clone();
    h.state_mut().apply(Action::FormatObject(request), &egui::Context::default());
    assert_eq!(project(&h), &changed);
    assert_eq!(h.state().doc.undo_label(), Some("Other change"));
    // The same request for a different selection is also ignored.
    let request = h.state().object_format().unwrap().request(Change::Line(RED));
    sel(&mut h, ObjectKind::Shape(1));
    h.state_mut().apply(Action::FormatObject(request), &egui::Context::default());
    assert_eq!(project(&h), &changed);
}

fn graph_id(project: &Project) -> WindowId {
    project.graphs().next().unwrap().id
}

#[test]
fn fill_color_sets_and_clears_a_rectangle_and_keeps_it_selected() {
    let mut h = setup("fbr-fill");
    sel(&mut h, ObjectKind::Shape(0));
    let before = project(&h).clone();
    click(&mut h, "Format toolbar: Fill Color");
    click(&mut h, "Fill Color: Red");
    assert_eq!(graph(&h).layers[0].shapes[0].fill, Some(RED));
    assert_eq!(h.state().doc.undo_label(), Some("Format graph object"));
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Shape(0))));
    click(&mut h, "Format toolbar: Fill Color");
    click(&mut h, "Fill Color: None");
    assert_eq!(graph(&h).layers[0].shapes[0].fill, None);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Shape(0))));
    menu(&mut h, "Edit", "Undo");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn line_color_works_on_a_line_shape_and_a_rectangle() {
    let mut h = setup("fbr-line");
    sel(&mut h, ObjectKind::Shape(1));
    click(&mut h, "Format toolbar: Line Color");
    click(&mut h, "Line Color: Blue");
    assert_eq!(graph(&h).layers[0].shapes[1].color, BLUE);
    sel(&mut h, ObjectKind::Shape(0));
    click(&mut h, "Format toolbar: Line Color");
    click(&mut h, "Line Color: Red");
    assert_eq!(graph(&h).layers[0].shapes[0].color, RED);
}

#[test]
fn legend_background_takes_fill_color() {
    let mut h = setup("fbr-legend");
    sel(&mut h, ObjectKind::Legend);
    click(&mut h, "Format toolbar: Fill Color");
    click(&mut h, "Fill Color: Blue");
    assert_eq!(graph(&h).layers[0].legend.background, Some(BLUE));
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Legend)));
}

#[test]
fn shape_colours_survive_both_file_formats() {
    let mut h = setup("fbr-save");
    sel(&mut h, ObjectKind::Shape(0));
    click(&mut h, "Format toolbar: Fill Color");
    click(&mut h, "Fill Color: Red");
    click(&mut h, "Format toolbar: Line Color");
    click(&mut h, "Line Color: Blue");
    let layer = graph(&h).layers[0].clone();
    let dir = save_dir("fbr-save");
    for extension in ["argos", "opj"] {
        let file = dir.join(format!("formatted.{extension}"));
        h.state_mut().save_to(file.clone());
        let back = start(vec![file]);
        let got = &graph(&back).layers[0];
        assert_eq!(got.shapes[0].fill, layer.shapes[0].fill, "{extension}");
        assert_eq!(got.shapes[0].color, layer.shapes[0].color, "{extension}");
    }
}

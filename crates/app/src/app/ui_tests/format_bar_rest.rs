//! Underline, Superscript, Subscript, Greek, Fill Color and Line Color on selected graph objects.
use super::*;
use crate::object_format::{Change, Markup};
use sheaf_core::Color;
use sheaf_core::graph::{Font, TextLabel};
use sheaf_core::shape::{Shape, ShapeKind};

const RED: Color = Color::rgb(255, 0, 0);
const BLUE: Color = Color::rgb(0, 0, 255);

fn setup(tag: &str) -> Harness<'static, SheafApp> {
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

fn sel(h: &mut Harness<'static, SheafApp>, object: ObjectKind) {
    let id = graph(h).id;
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, object));
    settle(h);
}

fn disabled(h: &Harness<'static, SheafApp>, name: &str) -> bool {
    h.get_by_label(&format!("Format toolbar: {name}")).accesskit_node().is_disabled()
}

const MARKUP: [(&str, &str); 4] =
    [("Underline", "\\u("), ("Superscript", "\\+("), ("Subscript", "\\-("), ("Greek", "\\g(")];

#[test]
fn each_markup_button_wraps_a_label_and_toggles_back() {
    let mut h = setup("fbr-markup");
    sel(&mut h, ObjectKind::Label(0));
    let before = project(&h).clone();
    for (name, prefix) in MARKUP {
        click(&mut h, &format!("Format toolbar: {name}"));
        assert_eq!(graph(&h).layers[0].labels[0].text, format!("{prefix}cm-2)"), "{name}");
        assert_eq!(h.state().doc.undo_label(), Some("Format graph text"));
        click(&mut h, &format!("Format toolbar: {name}"));
        assert_eq!(graph(&h).layers[0].labels[0].text, "cm-2", "{name} toggles off");
    }
    for _ in 0..8 {
        menu(&mut h, "Edit", "Undo");
    }
    assert_eq!(project(&h), &before);
}

#[test]
fn explicit_axis_titles_wrap_and_one_step_undoes() {
    let mut h = setup("fbr-title");
    sel(&mut h, ObjectKind::XTitle);
    let before = project(&h).clone();
    click(&mut h, "Format toolbar: Subscript");
    assert_eq!(graph(&h).layers[0].x_axis.title.as_deref(), Some("\\-(Time (s))"));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn markup_is_disabled_without_text_of_its_own() {
    let mut h = setup("fbr-disabled");
    for object in [ObjectKind::YTitle, ObjectKind::Legend, ObjectKind::Plot(0)] {
        sel(&mut h, object);
        for (name, _) in MARKUP {
            let font_underline = name == "Underline" && object != ObjectKind::Plot(0);
            assert_eq!(disabled(&h, name), !font_underline, "{name} on {object:?}");
        }
    }
    let id = graph(&h).id;
    h.state_mut().graphs.get_mut(&id).unwrap().selected = None;
    settle(&mut h);
    for (name, _) in MARKUP {
        assert!(disabled(&h, name), "{name} with nothing selected");
    }
    assert!(disabled(&h, "Fill Color") && disabled(&h, "Line Color"));
    h.state_mut().doc.apply("Empty", |p| p.graph_mut(id).unwrap().layers[0].x_axis.title = Some(String::new()));
    sel(&mut h, ObjectKind::XTitle);
    assert!(!disabled(&h, "Underline"), "an empty title retains its own font controls");
}

#[test]
fn a_stale_request_is_rejected_without_history() {
    let mut h = setup("fbr-stale");
    sel(&mut h, ObjectKind::Label(0));
    let request = h.state().object_format().unwrap().request(Change::Markup(Markup::Greek));
    h.state_mut().doc.apply("Other change", |p| p.graph_mut(graph_id(&p.clone())).unwrap().name.push('x'));
    let changed = project(&h).clone();
    h.state_mut().apply(Action::FormatObject(request), &egui::Context::default());
    assert_eq!(project(&h), &changed);
    assert_eq!(h.state().doc.undo_label(), Some("Other change"));
    // The same request for a different selection is also ignored.
    let request = h.state().object_format().unwrap().request(Change::Markup(Markup::Greek));
    sel(&mut h, ObjectKind::XTitle);
    h.state_mut().apply(Action::FormatObject(request), &egui::Context::default());
    assert_eq!(project(&h), &changed);
}

#[test]
fn metadata_underline_preserves_dynamic_text_and_one_step_history() {
    let mut h = setup("fbr-metadata-underline");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Automatic titles", |p| {
        let layer = &mut p.graph_mut(id).unwrap().layers[0];
        layer.x_axis.title = None;
        layer.y_axis.title = None;
        layer.x_axis.title_color_follows_plot = true;
        layer.y_axis.title_color_follows_plot = true;
    });
    for object in [ObjectKind::Legend, ObjectKind::XTitle, ObjectKind::YTitle] {
        sel(&mut h, object);
        assert!(!disabled(&h, "Underline"), "{object:?}");
        let before = project(&h).clone();
        let svg_before = sheaf_plot::render_svg(&before, id).unwrap();
        click(&mut h, "Format toolbar: Underline");
        let mut expected = before.clone();
        let layer = &mut expected.graph_mut(id).unwrap().layers[0];
        match object {
            ObjectKind::Legend => layer.legend.font.underline = true,
            ObjectKind::XTitle => layer.x_axis.title_font.underline = true,
            ObjectKind::YTitle => layer.y_axis.title_font.underline = true,
            _ => unreachable!(),
        }
        assert_eq!(project(&h), &expected, "only the selected font flag changes");
        assert_ne!(sheaf_plot::render_svg(project(&h), id).unwrap(), svg_before);
        assert_eq!(h.state().doc.undo_label(), Some("Format graph text"));
        let revision = h.state().doc.revision();
        let request = h.state().text_format().unwrap().request(crate::text_format::Change::Underline(true));
        let ctx = h.ctx.clone();
        h.state_mut().apply(Action::FormatText(request), &ctx);
        assert_eq!(h.state().doc.revision(), revision, "repeated state adds no history");
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);
        menu(&mut h, "Edit", "Redo");
        assert_eq!(project(&h), &expected);
        click(&mut h, "Format toolbar: Underline");
        assert_eq!(project(&h), &before, "pressed control toggles off without rewriting text");
    }
}

#[test]
fn metadata_underline_reopens_and_rejects_a_changed_selection() {
    let mut h = setup("fbr-metadata-underline-save");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Automatic titles and raw legend", |p| {
        let layer = &mut p.graph_mut(id).unwrap().layers[0];
        layer.x_axis.title = None;
        layer.legend.text = Some(r"\l(1) %(1,@LA) \i(tail)".into());
    });
    sel(&mut h, ObjectKind::Legend);
    let stale = h.state().text_format().unwrap().request(crate::text_format::Change::Underline(true));
    sel(&mut h, ObjectKind::YTitle);
    let before = project(&h).clone();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::FormatText(stale), &ctx);
    assert_eq!(project(&h), &before);
    for object in [ObjectKind::Legend, ObjectKind::XTitle, ObjectKind::YTitle] {
        sel(&mut h, object);
        assert!(!disabled(&h, "Underline"), "{object:?}");
        click(&mut h, "Format toolbar: Underline");
    }
    let expected = graph(&h).clone();
    let old_svg = sheaf_plot::render_svg(project(&h), id).unwrap();
    let (a, b) = (column_id(&h, "A"), column_id(&h, "B"));
    h.state_mut().doc.apply("Rename source metadata", |p| {
        p.column_mut(a).unwrap().long_name = "Renamed time".into();
        p.column_mut(b).unwrap().long_name = "Renamed signal".into();
    });
    assert_eq!(graph(&h), &expected, "metadata edits do not materialize titles or legend names");
    for (y, column) in [(false, a), (true, b)] {
        assert_eq!(
            sheaf_plot::axis_title(project(&h), id, 0, y).unwrap(),
            project(&h).column(column).unwrap().axis_title()
        );
    }
    let svg = sheaf_plot::render_svg(project(&h), id).unwrap();
    assert_ne!(svg, old_svg, "underlined dynamic text still follows source names");
    let dir = save_dir("fbr-metadata-underline-save");
    for extension in ["sheaf", "opj"] {
        let file = dir.join(format!("underlined-metadata.{extension}"));
        h.state_mut().save_to(file.clone());
        let back = start(vec![file]);
        assert_eq!(graph(&back), &expected, "{extension}");
        assert_eq!(sheaf_plot::render_svg(project(&back), id).unwrap(), svg, "{extension}");
    }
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
fn fill_is_disabled_on_a_line_shape_but_line_color_works() {
    let mut h = setup("fbr-line");
    sel(&mut h, ObjectKind::Shape(1));
    assert!(disabled(&h, "Fill Color"));
    assert!(!disabled(&h, "Line Color"));
    click(&mut h, "Format toolbar: Line Color");
    click(&mut h, "Line Color: Blue");
    assert_eq!(graph(&h).layers[0].shapes[1].color, BLUE);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Shape(1))));
    sel(&mut h, ObjectKind::Shape(0));
    click(&mut h, "Format toolbar: Line Color");
    click(&mut h, "Line Color: Red");
    assert_eq!(graph(&h).layers[0].shapes[0].color, RED);
    sel(&mut h, ObjectKind::Label(0));
    assert!(disabled(&h, "Line Color") && disabled(&h, "Fill Color"));
}

#[test]
fn legend_background_takes_fill_color_but_not_line_color() {
    let mut h = setup("fbr-legend");
    sel(&mut h, ObjectKind::Legend);
    assert!(disabled(&h, "Line Color"));
    click(&mut h, "Format toolbar: Fill Color");
    click(&mut h, "Fill Color: Blue");
    assert_eq!(graph(&h).layers[0].legend.background, Some(BLUE));
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Legend)));
}

#[test]
fn formatted_text_and_shape_colours_survive_both_file_formats() {
    let mut h = setup("fbr-save");
    sel(&mut h, ObjectKind::Label(0));
    click(&mut h, "Format toolbar: Superscript");
    sel(&mut h, ObjectKind::Shape(0));
    click(&mut h, "Format toolbar: Fill Color");
    click(&mut h, "Fill Color: Red");
    click(&mut h, "Format toolbar: Line Color");
    click(&mut h, "Line Color: Blue");
    let layer = graph(&h).layers[0].clone();
    let dir = save_dir("fbr-save");
    for extension in ["sheaf", "opj"] {
        let file = dir.join(format!("formatted.{extension}"));
        h.state_mut().save_to(file.clone());
        let back = start(vec![file]);
        let got = &graph(&back).layers[0];
        assert_eq!(got.labels[0].text, "\\+(cm-2)", "{extension}");
        assert_eq!(got.shapes[0].fill, layer.shapes[0].fill, "{extension}");
        assert_eq!(got.shapes[0].color, layer.shapes[0].color, "{extension}");
    }
}

#[test]
fn base_font_underline_is_shown_and_cleared_on_labels_and_both_titles() {
    let mut h = setup("fbr-base-underline");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed underlined fonts", |p| {
        let l = &mut p.graph_mut(id).unwrap().layers[0];
        l.labels[0].text = r"面积\+(2)".into();
        l.labels[0].font.underline = true;
        l.labels[0].font.bold = true;
        l.x_axis.title = Some(r"\u(Time (s))".into());
        l.x_axis.title_font.underline = true;
        l.y_axis.title = Some(r"\i(Current)".into());
        l.y_axis.title_font.underline = true;
    });
    for object in [ObjectKind::Label(0), ObjectKind::XTitle, ObjectKind::YTitle] {
        sel(&mut h, object);
        let before = project(&h).clone();
        assert!(h.state().object_format().unwrap().wrapped(Markup::Underline));
        let old_svg = sheaf_plot::render_svg(&before, id).unwrap();
        click(&mut h, "Format toolbar: Underline");
        let mut expected = before.clone();
        let l = &mut expected.graph_mut(id).unwrap().layers[0];
        match object {
            ObjectKind::Label(0) => l.labels[0].font.underline = false,
            ObjectKind::XTitle => {
                l.x_axis.title_font.underline = false;
                l.x_axis.title = Some("Time (s)".into());
            }
            ObjectKind::YTitle => l.y_axis.title_font.underline = false,
            _ => unreachable!(),
        }
        assert_eq!(project(&h), &expected, "only the selected underline changes");
        assert!(!h.state().object_format().unwrap().wrapped(Markup::Underline));
        assert_eq!(graph_ui(&h).selected, Some((0, object)));
        assert_eq!(h.state().doc.undo_label(), Some("Format graph text"));
        assert_ne!(sheaf_plot::render_svg(project(&h), id).unwrap(), old_svg);
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);
        menu(&mut h, "Edit", "Redo");
        assert_eq!(project(&h), &expected);
    }
    let expected = graph(&h).clone();
    let svg = sheaf_plot::render_svg(project(&h), id).unwrap();
    let dir = save_dir("fbr-base-underline");
    for extension in ["sheaf", "opj"] {
        let file = dir.join(format!("no-base-underline.{extension}"));
        h.state_mut().save_to(file.clone());
        let back = start(vec![file]);
        assert_eq!(graph(&back), &expected, "{extension}");
        assert_eq!(sheaf_plot::render_svg(project(&back), id).unwrap(), svg, "{extension}");
    }
}

#[test]
fn base_font_underline_keeps_partial_styles_and_other_markup_does_not_clear_it() {
    let mut h = setup("fbr-partial-underline");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed partial styles", |p| {
        let label = &mut p.graph_mut(id).unwrap().layers[0].labels[0];
        label.text = r"a \u(b) \i(c)".into();
        label.font.underline = true;
    });
    sel(&mut h, ObjectKind::Label(0));
    let before = project(&h).clone();
    click(&mut h, "Format toolbar: Superscript");
    assert!(graph(&h).layers[0].labels[0].font.underline);
    assert_eq!(graph(&h).layers[0].labels[0].text, r"\+(a \u(b) \i(c))");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    click(&mut h, "Format toolbar: Underline");
    let mut fixed = before.clone();
    fixed.graph_mut(id).unwrap().layers[0].labels[0].font.underline = false;
    assert_eq!(project(&h), &fixed);
    assert!(!h.state().object_format().unwrap().wrapped(Markup::Underline));
    click(&mut h, "Format toolbar: Underline");
    assert_eq!(graph(&h).layers[0].labels[0].text, r"\u(a \u(b) \i(c))");
    assert!(!graph(&h).layers[0].labels[0].font.underline);
    assert!(h.state().object_format().unwrap().wrapped(Markup::Underline));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &fixed);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

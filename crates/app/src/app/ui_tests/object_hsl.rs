//! Object HSL input retains the captured property and existing RGB/HTML boundaries.
use super::*;
use argos_core::Color;
use argos_core::shape::{Shape, ShapeKind};
use argos_core::straight_line::StraightLine;

fn setup(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    let id = graph(&h).id;
    let title = project(&h).windows.iter().find(|window| window.id() == id).unwrap().title();
    show_window(&mut h, &title);
    h.state_mut().doc.apply("Seed objects", |project| {
        let layer = &mut project.graph_mut(id).unwrap().layers[0];
        layer.shapes = vec![
            Shape::new(ShapeKind::Rectangle, (0.2, 0.2), (0.4, 0.4)),
            Shape::new(ShapeKind::Ellipse, (0.5, 0.3), (0.7, 0.5)),
            Shape::new(ShapeKind::Line, (0.5, 0.6), (0.8, 0.8)),
            Shape::new(ShapeKind::Arrow, (0.2, 0.6), (0.4, 0.8)),
        ];
        layer.straight_lines.push(StraightLine::new(true, 2.0));
        layer.legend.visible = true;
    });
    select(&mut h, ObjectKind::Shape(0));
    h
}

fn select(h: &mut Harness<'static, ArgosApp>, object: ObjectKind) {
    let id = graph(h).id;
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, object));
    settle(h);
}

fn prefix(fill: bool) -> &'static str {
    if fill { "Object fill color" } else { "Object line color" }
}

fn open(h: &mut Harness<'static, ArgosApp>, fill: bool) {
    let root = if fill { "Fill Color" } else { "Line Color" };
    click(h, &format!("Format toolbar: {root}"));
    click(h, &format!("{root}: Custom RGB..."));
}

fn channel(h: &mut Harness<'static, ArgosApp>, fill: bool, name: &str, value: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("{}: {name}", prefix(fill))).click();
    settle(h);
    ctrl(h, egui::Key::A);
    if value.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        h.event(egui::Event::Text(value.into()));
    }
    settle(h);
}

fn hsl(h: &mut Harness<'static, ArgosApp>, fill: bool, hue: &str) {
    for (name, value) in [("Hue", hue), ("Saturation", "255"), ("Luminance", "85")] {
        channel(h, fill, name, value);
    }
}

fn value(h: &Harness<'static, ArgosApp>, fill: bool, name: &str) -> Option<String> {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("{}: {name}", prefix(fill)))
        .accesskit_node()
        .value()
}

fn rendered_colors(h: &Harness<'static, ArgosApp>, object: ObjectKind, fill: bool) -> Vec<Color> {
    use argos_plot::scene::Item;
    let scene = argos_plot::graph_scene(project(h), graph(h).id).unwrap();
    let layer = &scene.layers[0];
    let target = layer.objects.iter().find(|target| target.layer == 0 && target.kind == object).unwrap();
    layer.overlay[target.items.clone()]
        .iter()
        .filter_map(|item| match item {
            Item::Rect { fill: color, stroke, .. } | Item::Path { fill: color, stroke, .. } => {
                if fill {
                    *color
                } else {
                    stroke.as_ref().map(|stroke| stroke.color)
                }
            }
            Item::Text(_) | Item::Image { .. } => None,
        })
        .collect()
}

#[test]
fn object_hsl_reaches_supported_fills_and_lines_with_one_scoped_undo() {
    let mut h = setup("object-hsl-targets");
    let id = graph(&h).id;
    for (fill, object) in [
        (true, ObjectKind::Shape(0)),
        (true, ObjectKind::Shape(1)),
        (true, ObjectKind::Legend),
        (false, ObjectKind::Shape(0)),
        (false, ObjectKind::Shape(1)),
        (false, ObjectKind::Shape(2)),
        (false, ObjectKind::Shape(3)),
        (false, ObjectKind::StraightLine(0)),
    ] {
        select(&mut h, object);
        let before = project(&h).clone();
        open(&mut h, fill);
        hsl(&mut h, fill, if fill { "85" } else { "170" });
        let color = if fill { Color::rgb(0, 171, 2) } else { Color::rgb(2, 0, 171) };
        assert_eq!(value(&h, fill, "HTML").as_deref(), Some(if fill { "#00AB02" } else { "#0200AB" }));
        assert_eq!(project(&h), &before, "HSL editing remains a draft");
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert!(h.query_by_label(&format!("{}: Hue", prefix(fill))).is_none());
        let mut expected = before.clone();
        let layer = &mut expected.graph_mut(id).unwrap().layers[0];
        match object {
            ObjectKind::Legend => layer.legend.background = Some(color),
            ObjectKind::Shape(index) => {
                if fill {
                    layer.shapes[index].fill = Some(color)
                } else {
                    layer.shapes[index].color = color
                }
            }
            ObjectKind::StraightLine(index) => layer.straight_lines[index].color = color,
            _ => unreachable!(),
        }
        assert_eq!(project(&h), &expected, "only the captured property changes");
        assert_eq!(graph_ui(&h).selected, Some((0, object)));
        let colors = rendered_colors(&h, object, fill);
        assert!(!colors.is_empty() && colors.iter().all(|actual| *actual == color), "{fill}/{object:?}: {colors:?}");
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);
    }
}

#[test]
fn object_hsl_exact_rgb_seed_and_existing_html_are_preserved() {
    let mut h = setup("object-hsl-exact-seed");
    let original = project(&h).clone();
    open(&mut h, true);
    channel(&mut h, true, "HTML", "#2080E0");
    click(&mut h, "Apply Object fill color");
    assert_eq!(graph(&h).layers[0].shapes[0].fill, Some(Color::rgb(32, 128, 224)));
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open(&mut h, true);
    assert_eq!(value(&h, true, "HTML").as_deref(), Some("#2080E0"));
    click(&mut h, "Apply Object fill color");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &original);
}

#[test]
fn object_hsl_invalid_forms_block_enter_and_add_and_recover_through_rgb_or_html() {
    for fill in [true, false] {
        let mut h = setup(&format!("object-hsl-invalid-{fill}"));
        let before = project(&h).clone();
        let revision = h.state().doc.revision();
        open(&mut h, fill);
        for name in ["Hue", "Saturation", "Luminance"] {
            for invalid in ["", "-1", "256", "1.5", "NaN"] {
                channel(&mut h, fill, name, invalid);
                assert!(h.get_by_label(&format!("Apply {}", prefix(fill))).accesskit_node().is_disabled());
                assert!(h.get_by_label(&format!("{}: Add to Custom", prefix(fill))).accesskit_node().is_disabled());
                h.key_press(egui::Key::Enter);
                settle(&mut h);
                assert!(h.query_by_label(&format!("{}: Hue", prefix(fill))).is_some());
                assert_eq!(project(&h), &before);
                assert_eq!(h.state().doc.revision(), revision);
            }
            channel(&mut h, fill, name, "0");
        }
        hsl(&mut h, fill, "85");
        channel(&mut h, fill, "HTML", "#12");
        assert!(h.get_by_label(&format!("Apply {}", prefix(fill))).accesskit_node().is_disabled());
        channel(&mut h, fill, "Hue", "170");
        assert_eq!(value(&h, fill, "HTML").as_deref(), Some("#0200AB"));
        channel(&mut h, fill, "Red", "256");
        assert!(h.get_by_label(&format!("Apply {}", prefix(fill))).accesskit_node().is_disabled());
        channel(&mut h, fill, "HTML", "#2080E0");
        for (name, expected) in [
            ("Red", "32"),
            ("Green", "128"),
            ("Blue", "224"),
            ("Hue", "149"),
            ("Saturation", "193"),
            ("Luminance", "128"),
        ] {
            assert_eq!(value(&h, fill, name).as_deref(), Some(expected));
        }
        channel(&mut h, fill, "Hue", "256");
        assert!(h.get_by_label(&format!("Apply {}", prefix(fill))).accesskit_node().is_disabled());
        channel(&mut h, fill, "Red", "31");
        channel(&mut h, fill, "Red", "32");
        assert!(!h.get_by_label(&format!("Apply {}", prefix(fill))).accesskit_node().is_disabled());
        assert_eq!(value(&h, fill, "HTML").as_deref(), Some("#2080E0"));
        click(&mut h, &format!("Cancel {}", prefix(fill)));
        assert_eq!(project(&h), &before);
        assert_eq!(h.state().doc.revision(), revision);
    }
}

#[test]
fn object_hsl_cannot_bypass_captured_selection_revision_or_generation() {
    for scenario in 0..3 {
        let mut h = setup(&format!("object-hsl-stale-{scenario}"));
        let id = graph(&h).id;
        open(&mut h, true);
        hsl(&mut h, true, "85");
        match scenario {
            0 => h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Shape(1))),
            1 => {
                h.state_mut().doc.apply("Other change", |project| project.graph_mut(id).unwrap().name.push('x'));
            }
            _ => {
                let replacement = project(&h).clone();
                h.state_mut().doc.replace(replacement);
            }
        }
        settle(&mut h);
        let before = project(&h).clone();
        let revision = h.state().doc.revision();
        if h.query_by_label("Apply Object fill color").is_some() {
            click(&mut h, "Apply Object fill color");
        }
        assert_eq!(project(&h), &before);
        assert_eq!(h.state().doc.revision(), revision);
    }
}

#[test]
fn object_hsl_wells_none_and_saved_exports_keep_preferences_and_history_independent() {
    let mut h = setup("object-hsl-save");
    let id = graph(&h).id;
    let before = project(&h).clone();
    let dir = save_dir("object-hsl-save");
    let file = dir.join("hsl-wells.json");
    crate::custom_colors::initialize(Some(file.clone()));
    let original_svg = argos_plot::render_svg(project(&h), id).unwrap();
    std::fs::write(dir.join("source.svg"), &original_svg).unwrap();
    open(&mut h, true);
    hsl(&mut h, true, "85");
    click(&mut h, "Object fill color: Add to Custom");
    let bytes = std::fs::read(&file).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let colors: Vec<Color> = serde_json::from_value(saved["colors"].clone()).unwrap();
    assert_eq!(colors, [Color::rgb(0, 171, 2)]);
    click(&mut h, "Cancel Object fill color");
    assert_eq!(project(&h), &before);
    click(&mut h, "Format toolbar: Fill Color");
    click(&mut h, "Fill Color: Custom colors");
    click(&mut h, "Fill Color: Custom 0,171,2");
    open(&mut h, true);
    for (name, expected) in [("Hue", "85"), ("Saturation", "255"), ("Luminance", "86")] {
        assert_eq!(value(&h, true, name).as_deref(), Some(expected));
    }
    click(&mut h, "Cancel Object fill color");
    select(&mut h, ObjectKind::Shape(3));
    open(&mut h, false);
    hsl(&mut h, false, "170");
    click(&mut h, "Apply Object line color");
    let mut expected = before.clone();
    let layer = &mut expected.graph_mut(id).unwrap().layers[0];
    layer.shapes[0].fill = Some(Color::rgb(0, 171, 2));
    layer.shapes[3].color = Color::rgb(2, 0, 171);
    assert_eq!(project(&h), &expected);
    for extension in ["argos", "opj"] {
        let path = dir.join(format!("object-hsl.{extension}"));
        argos_io::save::save_project(project(&h), &path).unwrap();
        let reopened = argos_io::open_project(&path).unwrap();
        let actual = &reopened.project.graphs().next().unwrap().layers[0];
        let expected = &expected.graph(id).unwrap().layers[0];
        assert_eq!(actual.shapes, expected.shapes);
        assert_eq!(actual.legend, expected.legend);
        assert_eq!(actual.straight_lines, expected.straight_lines);
    }
    let svg = argos_plot::render_svg(project(&h), id).unwrap();
    assert!(svg.contains("#00AB02") && svg.contains("#0200AB"));
    std::fs::write(dir.join("object-hsl.svg"), svg).unwrap();
    std::fs::write(dir.join("object-hsl.png"), argos_plot::render_png(project(&h), id, 96.0).unwrap()).unwrap();
    println!("OBJECT_HSL_ARTIFACTS={}", dir.display());
    assert_eq!(project(&h), &expected);
    select(&mut h, ObjectKind::Shape(0));
    open(&mut h, true);
    channel(&mut h, true, "Hue", "256");
    click(&mut h, "Fill Color: None");
    let mut no_fill = expected.clone();
    no_fill.graph_mut(id).unwrap().layers[0].shapes[0].fill = None;
    assert_eq!(project(&h), &no_fill);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &expected);
    for _ in 0..2 {
        menu(&mut h, "Edit", "Undo");
    }
    assert_eq!(project(&h), &before);
    assert_eq!(argos_plot::render_svg(project(&h), id).unwrap(), original_svg);
    for _ in 0..2 {
        menu(&mut h, "Edit", "Redo");
    }
    assert_eq!(project(&h), &expected);
    assert_eq!(std::fs::read(file).unwrap(), bytes, "apply,Cancel,None and history preserve saved preferences");
}

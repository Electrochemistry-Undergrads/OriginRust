//! Graph HSL drafts preserve the existing RGB/HTML request and font scope.
use super::*;
use argos_core::Color;

fn start_graph(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    let id = graph(&h).id;
    let title = project(&h).windows.iter().find(|w| w.id() == id).unwrap().title();
    show_window(&mut h, &title);
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Legend));
    settle(&mut h);
    h
}

fn open(h: &mut Harness<'static, ArgosApp>) {
    click(h, "Format toolbar: Font Color");
    click(h, "Font Color: Custom RGB...");
}

fn channel(h: &mut Harness<'static, ArgosApp>, name: &str, value: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("Graph font color: {name}")).click();
    settle(h);
    ctrl(h, egui::Key::A);
    if value.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        h.event(egui::Event::Text(value.to_string()));
    }
    settle(h);
}

fn rendered_colors(h: &Harness<'static, ArgosApp>, kind: ObjectKind) -> Vec<Color> {
    let scene = argos_plot::graph_scene(project(h), graph(h).id).unwrap();
    let layer = scene.layers.iter().find(|l| l.objects.iter().any(|o| o.layer == 0 && o.kind == kind)).unwrap();
    let object = layer.objects.iter().find(|o| o.layer == 0 && o.kind == kind).unwrap();
    layer.overlay[object.items.clone()]
        .iter()
        .filter_map(|item| if let argos_plot::scene::Item::Text(text) = item { Some(text.color) } else { None })
        .collect()
}

#[test]
fn graph_font_hsl_targets_all_four_fonts_and_preserves_scope_rendering_and_undo() {
    use argos_core::graph::{Font, TextLabel};
    let mut h = start_graph("graph-font-hsl-targets");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed label", |p| {
        p.graph_mut(id).unwrap().layers[0].labels.push(TextLabel::new(
            r"HSL \i(label)",
            0.2,
            0.2,
            Font::new("Arial", 18.0),
        ));
    });
    for kind in [ObjectKind::Legend, ObjectKind::XTitle, ObjectKind::YTitle, ObjectKind::Label(0)] {
        h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, kind));
        settle(&mut h);
        let before = project(&h).clone();
        open(&mut h);
        for (name, value) in [("Hue", "85"), ("Saturation", "255"), ("Luminance", "85")] {
            channel(&mut h, name, value);
        }
        assert_eq!(project(&h), &before, "editing HSL is only a draft");
        click(&mut h, "Apply font color");
        let color = Color::rgb(0, 170, 0);
        let mut expected = before.clone();
        let layer = &mut expected.graph_mut(id).unwrap().layers[0];
        match kind {
            ObjectKind::Legend => layer.legend.font.color = color,
            ObjectKind::XTitle => layer.x_axis.title_font.color = color,
            ObjectKind::YTitle => layer.y_axis.title_font.color = color,
            ObjectKind::Label(0) => layer.labels[0].font.color = color,
            _ => unreachable!(),
        }
        assert_eq!(project(&h), &expected);
        let colors = rendered_colors(&h, kind);
        assert!(!colors.is_empty() && colors.iter().all(|value| *value == color), "{kind:?}: {colors:?}");
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);
    }
}

#[test]
fn graph_font_hsl_preserves_exact_rgb_seed_and_existing_html_validation() {
    let mut h = start_graph("graph-font-hsl-html-control");
    let original = project(&h).clone();
    open(&mut h);
    for (name, value) in [("Red", "32"), ("Green", "128"), ("Blue", "224")] {
        channel(&mut h, name, value);
    }
    click(&mut h, "Apply font color");
    assert_eq!(graph(&h).layers[0].legend.font.color, Color::rgb(32, 128, 224));
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open(&mut h);
    assert_eq!(
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Graph font color: HTML")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("#2080E0")
    );
    channel(&mut h, "HTML", "not-a-color");
    assert!(h.get_by_label("Apply font color").accesskit_node().is_disabled());
    assert_eq!(project(&h), &before);
    channel(&mut h, "HTML", "#2080E0");
    click(&mut h, "Apply font color");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &original);
}

#[test]
fn graph_font_hsl_mixed_active_forms_validate_and_enter_cancel_preserve_history() {
    let mut h = start_graph("graph-font-hsl-mixed");
    let original = project(&h).clone();
    open(&mut h);
    for name in ["Hue", "Saturation", "Luminance"] {
        for value in ["", "-1", "256", "1.5", "NaN"] {
            channel(&mut h, name, value);
            assert!(h.get_by_label("Apply font color").accesskit_node().is_disabled());
            assert!(h.get_by_label("Graph font color: Add to Custom").accesskit_node().is_disabled());
            h.key_press(egui::Key::Enter);
            settle(&mut h);
            assert_eq!(project(&h), &original);
        }
        channel(&mut h, name, "0");
    }
    click(&mut h, "Cancel font color");
    assert_eq!(project(&h), &original);
    assert!(h.query_by_label("Graph font color: Hue").is_none());
    open(&mut h);
    for (name, value) in [("Hue", "85"), ("Saturation", "255"), ("Luminance", "85")] {
        channel(&mut h, name, value);
    }
    assert_eq!(
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Graph font color: HTML")
            .accesskit_node()
            .value()
            .as_deref(),
        Some("#00AA00")
    );
    channel(&mut h, "HTML", "#12");
    assert!(
        h.get_by_label("Apply font color").accesskit_node().is_disabled(),
        "valid HSL must not mask invalid active HTML"
    );
    channel(&mut h, "Red", "256");
    assert!(
        h.get_by_label("Apply font color").accesskit_node().is_disabled(),
        "valid HSL must not mask invalid active RGB"
    );
    channel(&mut h, "Red", "0");
    assert!(!h.get_by_label("Apply font color").accesskit_node().is_disabled());
    channel(&mut h, "Hue", "256");
    assert!(
        h.get_by_label("Apply font color").accesskit_node().is_disabled(),
        "valid RGB/HTML must not mask invalid active HSL"
    );
    channel(&mut h, "HTML", "#2080E0");
    for (name, expected) in
        [("Red", "32"), ("Green", "128"), ("Blue", "224"), ("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")]
    {
        assert_eq!(
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("Graph font color: {name}"))
                .accesskit_node()
                .value()
                .as_deref(),
            Some(expected)
        );
    }
    assert_eq!(project(&h), &original);
    for (name, value) in [("Hue", "170"), ("Saturation", "255"), ("Luminance", "85")] {
        channel(&mut h, name, value);
    }
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let mut expected = original.clone();
    expected.graph_mut(graph(&h).id).unwrap().layers[0].legend.font.color = Color::rgb(0, 0, 170);
    assert_eq!(project(&h), &expected);
    assert!(h.query_by_label("Apply font color").is_none());
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &original);
}

#[test]
fn graph_font_hsl_cannot_bypass_captured_selection_revision_or_generation() {
    for scenario in 0..3 {
        let mut h = start_graph(&format!("graph-font-hsl-stale-{scenario}"));
        let id = graph(&h).id;
        open(&mut h);
        for (name, value) in [("Hue", "85"), ("Saturation", "255"), ("Luminance", "85")] {
            channel(&mut h, name, value);
        }
        match scenario {
            0 => h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::XTitle)),
            1 => {
                h.state_mut().doc.apply("Other", |p| p.graph_mut(id).unwrap().name.push('x'));
            }
            _ => {
                let replacement = project(&h).clone();
                h.state_mut().doc.replace(replacement);
            }
        }
        settle(&mut h);
        let before = project(&h).clone();
        let revision = h.state().doc.revision();
        if h.query_by_label("Apply font color").is_some() {
            click(&mut h, "Apply font color");
        }
        assert_eq!(project(&h), &before);
        assert_eq!(h.state().doc.revision(), revision);
    }
}

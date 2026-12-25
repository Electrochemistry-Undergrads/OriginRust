//! HSL custom colours keep the selected-text editor's existing draft boundary.
use super::*;
use argos_core::Color;

fn open(h: &mut Harness<'static, ArgosApp>) {
    menu_path(h, &["Text color", "Custom RGB..."]);
}

fn channel(h: &mut Harness<'static, ArgosApp>, name: &str, value: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, name).click();
    settle(h);
    ctrl(h, egui::Key::A);
    if value.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        h.event(egui::Event::Text(value.into()));
    }
    settle(h);
}

fn value(h: &Harness<'static, ArgosApp>, name: &str) -> Option<String> {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, name).accesskit_node().value()
}

fn hsl(h: &mut Harness<'static, ArgosApp>, values: [&str; 3]) {
    for (name, text) in ["Hue", "Saturation", "Luminance"].into_iter().zip(values) {
        channel(h, name, text);
    }
}

#[test]
fn text_editor_hsl_preserves_unicode_script_selection_typing_focus_and_project_history() {
    let mut h = start(vec![data_file("editor-hsl-selection")]);
    let before = project(&h).clone();
    menu(&mut h, "Graph", "Add Text...");
    type_into_text_window(&mut h, "μA cm-2", false);
    for _ in 0..2 {
        h.key_press_modifiers(egui::Modifiers::SHIFT, egui::Key::ArrowLeft);
        settle(&mut h);
    }
    click(&mut h, "Superscript");
    open(&mut h);
    hsl(&mut h, ["85", "255", "85"]);
    assert_eq!(value(&h, "HTML").as_deref(), Some("#00AB02"));
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply color");
    assert_eq!(project(&h), &before);
    // The whole superscript group is the selection, so typing replaces it (graphing 7.13).
    type_into_text_window(&mut h, r"\+(-1)", false);
    assert!(h.query_by_label("Formatted text preview").is_some());
    click(&mut h, "OK");
    assert_eq!(argos_plot::markup::plain(&labels(&h)[0].text), "μA cm-1");
    let runs = argos_plot::markup::parse(&labels(&h)[0].text);
    assert!(runs.iter().any(|r| r.text == "-1" && r.scale < 1.0 && r.color == Some(Color::rgb(0, 171, 2))));
    assert_eq!(labels(&h)[0].font.color, Color::BLACK);
    let saved = project(&h).clone();
    let dir = save_dir("editor-hsl-selection");
    for extension in ["argos", "opj"] {
        let path = dir.join(format!("hsl.{extension}"));
        argos_io::save::save_project(project(&h), &path).unwrap();
        let back = argos_io::open_project(&path).unwrap();
        assert_eq!(back.project.graphs().next().unwrap().layers[0].labels, graph(&h).layers[0].labels);
    }
    let id = graph(&h).id;
    let svg = argos_plot::render_svg(project(&h), id).unwrap();
    assert!(svg.contains("#00AB02"));
    std::fs::write(dir.join("hsl.svg"), svg).unwrap();
    std::fs::write(dir.join("hsl.png"), argos_plot::render_png(project(&h), id, 96.).unwrap()).unwrap();
    println!("EDITOR_HSL_ARTIFACTS={}", dir.display());
    assert_eq!(project(&h), &saved, "saving and rendering preserve the document");
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(project(&h), &before);
}

#[test]
fn text_editor_hsl_exact_rgb_seed_control_keeps_existing_html_behavior() {
    let mut h = start(vec![data_file("editor-hsl-exact-seed")]);
    let before = project(&h).clone();
    menu(&mut h, "Graph", "Add Text...");
    type_into_text_window(&mut h, "exact", false);
    ctrl(&mut h, egui::Key::A);
    open(&mut h);
    channel(&mut h, "HTML", "#2080E0");
    click(&mut h, "Apply color");
    open(&mut h);
    assert_eq!(value(&h, "HTML").as_deref(), Some("#2080E0"));
    for (name, expected) in [("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")] {
        assert_eq!(value(&h, name).as_deref(), Some(expected));
    }
    click(&mut h, "Apply color");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");
    let saved = project(&h).clone();
    let revision = h.state().doc.revision();
    assert!(argos_plot::markup::parse(&labels(&h)[0].text).iter().all(|r| r.color == Some(Color::rgb(32, 128, 224))));
    open(&mut h);
    channel(&mut h, "HTML", "#2080E0");
    click(&mut h, "Apply color");
    click(&mut h, "Apply");
    assert_eq!(project(&h), &saved);
    assert_eq!(h.state().doc.revision(), revision);
    click(&mut h, "Cancel");
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(project(&h), &before);
}

fn texts(h: &Harness<'static, ArgosApp>, kind: ObjectKind) -> Vec<(String, Color)> {
    let scene = argos_plot::graph_scene(project(h), graph(h).id).unwrap();
    let layer = &scene.layers[0];
    let object = layer.objects.iter().find(|object| object.layer == 0 && object.kind == kind).unwrap();
    layer.overlay[object.items.clone()]
        .iter()
        .filter_map(|item| match item {
            argos_plot::scene::Item::Text(text) => Some((text.text.clone(), text.color)),
            _ => None,
        })
        .collect()
}

fn dismiss(h: &mut Harness<'static, ArgosApp>) {
    for _ in 0..2 {
        h.key_press(egui::Key::Escape);
        settle(h);
    }
}

#[test]
fn text_editor_hsl_invalid_active_forms_and_dismissal_preserve_automatic_text() {
    let mut h = start(vec![data_file("editor-hsl-invalid")]);
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    menu_path(&mut h, &["Format", "Axis Titles", "X Axis Title..."]);
    open(&mut h);
    for name in ["Hue", "Saturation", "Luminance"] {
        for invalid in ["", "-1", "256", "1.5", "NaN"] {
            channel(&mut h, name, invalid);
            assert!(h.get_by_label("Apply color").accesskit_node().is_disabled());
            assert!(h.get_by_label("Text color: Add to Custom").accesskit_node().is_disabled());
            assert_eq!(project(&h), &before);
        }
        channel(&mut h, name, "0");
    }
    hsl(&mut h, ["85", "255", "85"]);
    assert_eq!(value(&h, "HTML").as_deref(), Some("#00AB02"));
    channel(&mut h, "HTML", "#XYZ");
    assert!(h.get_by_label("Apply color").accesskit_node().is_disabled(), "valid HSL cannot mask invalid active HTML");
    channel(&mut h, "Red", "256");
    assert!(h.get_by_label("Apply color").accesskit_node().is_disabled(), "valid HSL cannot mask invalid active RGB");
    channel(&mut h, "Hue", "170");
    assert!(!h.get_by_label("Apply color").accesskit_node().is_disabled());
    channel(&mut h, "HTML", "#2080E0");
    for (name, expected) in
        [("Red", "32"), ("Green", "128"), ("Blue", "224"), ("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")]
    {
        assert_eq!(value(&h, name).as_deref(), Some(expected));
    }
    channel(&mut h, "Luminance", "256");
    assert!(
        h.get_by_label("Apply color").accesskit_node().is_disabled(),
        "valid RGB/HTML cannot mask invalid active HSL"
    );
    dismiss(&mut h);
    click(&mut h, "OK");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn text_editor_hsl_saved_and_named_choices_reset_groups_and_only_add_writes_preferences() {
    let data = data_file("editor-hsl-wells");
    let file = data.parent().unwrap().join("hsl-custom-colors.json");
    let mut h = start(vec![data.clone()]);
    crate::custom_colors::initialize(Some(file.clone()));
    let before = project(&h).clone();
    menu(&mut h, "Graph", "Add Text...");
    type_into_text_window(&mut h, "discarded", false);
    open(&mut h);
    hsl(&mut h, ["85", "255", "85"]);
    click(&mut h, "Text color: Add to Custom");
    dismiss(&mut h);
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
    let bytes = std::fs::read(&file).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let colors: Vec<Color> = serde_json::from_value(saved["colors"].clone()).unwrap();
    assert_eq!(colors, [Color::rgb(0, 171, 2)]);
    drop(h);
    let mut h = start(vec![data]);
    crate::custom_colors::initialize(Some(file.clone()));
    let before = project(&h).clone();
    menu_path(&mut h, &["Graph", "Legend", "Edit Legend Text..."]);
    ctrl(&mut h, egui::Key::A);
    open(&mut h);
    channel(&mut h, "Hue", "256");
    dismiss(&mut h);
    menu_path(&mut h, &["Text color", "Text color: Custom colors", "Text color: Custom 0,171,2"]);
    open(&mut h);
    for (name, expected) in
        [("Red", "0"), ("Green", "171"), ("Blue", "2"), ("Hue", "85"), ("Saturation", "255"), ("Luminance", "86")]
    {
        assert_eq!(value(&h, name).as_deref(), Some(expected));
    }
    click(&mut h, "Apply color");
    click(&mut h, "OK");
    assert!(texts(&h, ObjectKind::Legend).iter().all(|(_, color)| *color == Color::rgb(0, 171, 2)));
    ctrl(&mut h, egui::Key::Z);
    assert_eq!(project(&h), &before);
    menu_path(&mut h, &["Format", "Axis Titles", "Y Axis Title..."]);
    open(&mut h);
    channel(&mut h, "Hue", "256");
    dismiss(&mut h);
    menu_path(&mut h, &["Text color", "Red"]);
    open(&mut h);
    for (name, expected) in
        [("Red", "255"), ("Green", "0"), ("Blue", "0"), ("Hue", "0"), ("Saturation", "255"), ("Luminance", "128")]
    {
        assert_eq!(value(&h, name).as_deref(), Some(expected));
    }
    assert!(!h.get_by_label("Apply color").accesskit_node().is_disabled());
    dismiss(&mut h);
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
    assert_eq!(std::fs::read(file).unwrap(), bytes, "choosing,Cancel and Undo never rewrite the profile");
}

#[test]
fn text_editor_hsl_titles_and_legend_preserve_base_fonts_references_scope_and_noop_history() {
    let mut h = start(vec![data_file("editor-hsl-objects")]);
    let original = project(&h).clone();
    let id = graph(&h).id;
    for (kind, hue, color) in [
        (ObjectKind::XTitle, "0", Color::rgb(171, 2, 0)),
        (ObjectKind::YTitle, "85", Color::rgb(0, 171, 2)),
        (ObjectKind::Legend, "170", Color::rgb(2, 0, 171)),
    ] {
        let before = project(&h).clone();
        match kind {
            ObjectKind::XTitle => menu_path(&mut h, &["Format", "Axis Titles", "X Axis Title..."]),
            ObjectKind::YTitle => menu_path(&mut h, &["Format", "Axis Titles", "Y Axis Title..."]),
            _ => menu_path(&mut h, &["Graph", "Legend", "Edit Legend Text..."]),
        }
        ctrl(&mut h, egui::Key::A);
        open(&mut h);
        hsl(&mut h, [hue, "255", "85"]);
        click(&mut h, "Apply color");
        assert_eq!(project(&h), &before);
        click(&mut h, "Apply");
        let applied = project(&h).clone();
        let revision = h.state().doc.revision();
        let mut expected = before.clone();
        let layer = &mut expected.graph_mut(id).unwrap().layers[0];
        let actual = &graph(&h).layers[0];
        match kind {
            ObjectKind::XTitle => layer.x_axis.title = actual.x_axis.title.clone(),
            ObjectKind::YTitle => layer.y_axis.title = actual.y_axis.title.clone(),
            _ => layer.legend.text = actual.legend.text.clone(),
        }
        assert_eq!(project(&h), &expected, "only the selected raw text changes");
        open(&mut h);
        click(&mut h, "Apply color");
        click(&mut h, "Apply");
        assert_eq!(project(&h), &applied);
        assert_eq!(h.state().doc.revision(), revision);
        click(&mut h, "Cancel");
        let rendered = texts(&h, kind);
        assert!(!rendered.is_empty() && rendered.iter().all(|(_, actual)| *actual == color));
    }
    let raw = graph(&h).layers[0].legend.text.as_deref().unwrap();
    for token in [r"\l(1)", "%(1)", r"\l(2)", "%(2)"] {
        assert!(raw.contains(token), "{raw}");
    }
    for _ in 0..3 {
        ctrl(&mut h, egui::Key::Z);
    }
    assert_eq!(project(&h), &original);
}

#[test]
fn text_editor_hsl_cannot_apply_a_draft_to_a_replaced_project() {
    let mut h = start(vec![data_file("editor-hsl-generation")]);
    menu(&mut h, "Graph", "Add Text...");
    type_into_text_window(&mut h, "stale", false);
    ctrl(&mut h, egui::Key::A);
    open(&mut h);
    hsl(&mut h, ["85", "255", "85"]);
    click(&mut h, "Apply color");
    let replacement = project(&h).clone();
    h.state_mut().doc.replace(replacement.clone());
    settle(&mut h);
    assert!(h.query_by_label("Formatted text preview").is_none());
    assert_eq!(project(&h), &replacement);
    assert!(h.state().doc.undo_label().is_none());
}

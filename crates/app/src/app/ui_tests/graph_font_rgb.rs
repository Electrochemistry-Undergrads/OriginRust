use super::*;
use argos_core::Color;

fn start_graph(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    let id = graph(&h).id;
    let title = project(&h).windows.iter().find(|w| w.id() == id).unwrap().title();
    show_window(&mut h, &title);
    let at = on(&h, 0, ObjectKind::Legend);
    click_at(&mut h, at);
    assert_eq!(graph_ui(&h).selected, Some((0, ObjectKind::Legend)));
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

fn seed(h: &Harness<'static, ArgosApp>, values: [&str; 3]) {
    for (name, expected) in ["Red", "Green", "Blue"].into_iter().zip(values) {
        assert_eq!(
            h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("Graph font color: {name}"))
                .accesskit_node()
                .value()
                .as_deref(),
            Some(expected)
        );
    }
}

fn texts(h: &Harness<'static, ArgosApp>, kind: ObjectKind) -> Vec<(String, Color)> {
    let scene = argos_plot::graph_scene(project(h), graph(h).id).unwrap();
    let layer = scene.layers.iter().find(|l| l.objects.iter().any(|o| o.layer == 0 && o.kind == kind)).unwrap();
    let object = layer.objects.iter().find(|o| o.layer == 0 && o.kind == kind).unwrap();
    layer.overlay[object.items.clone()]
        .iter()
        .filter_map(
            |item| {
                if let argos_plot::scene::Item::Text(t) = item { Some((t.text.clone(), t.color)) } else { None }
            },
        )
        .collect()
}

fn rgb(h: &mut Harness<'static, ArgosApp>, values: [&str; 3]) {
    open(h);
    for (name, value) in ["Red", "Green", "Blue"].into_iter().zip(values) {
        channel(h, name, value);
    }
    click(h, "Apply font color");
    assert!(h.query_by_label("Graph font color: Red").is_none());
    assert!(h.query_by_label("Font Color: Black").is_none());
}

#[test]
fn custom_rgb_targets_only_the_selected_legend_font_and_has_one_undo() {
    let mut h = start_graph("graph-font-rgb-legend");
    let before = project(&h).clone();
    let id = graph(&h).id;
    rgb(&mut h, ["17", "131", "213"]);
    let mut expected = before.clone();
    expected.graph_mut(id).unwrap().layers[0].legend.font.color = Color::rgb(17, 131, 213);
    assert_eq!(project(&h), &expected);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn rgb_boundaries_target_all_four_fonts_and_reach_actual_rendered_text() {
    use argos_core::graph::{Font, TextLabel};
    let mut h = start_graph("graph-font-rgb-all");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed label", |p| {
        p.graph_mut(id).unwrap().layers[0].labels.push(TextLabel::new(
            r"label \i(a)",
            0.2,
            0.2,
            Font::new("Arial", 18.0),
        ))
    });
    for kind in [ObjectKind::Legend, ObjectKind::XTitle, ObjectKind::YTitle, ObjectKind::Label(0)] {
        for [r, g, b] in [[0, 0, 0], [255, 255, 255], [1, 2, 3], [17, 131, 213]] {
            h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, kind));
            settle(&mut h);
            let before = project(&h).clone();
            let revision = h.state().doc.revision();
            let channels = [r.to_string(), g.to_string(), b.to_string()];
            rgb(&mut h, [&channels[0], &channels[1], &channels[2]]);
            let color = Color::rgb(r, g, b);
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
            let rendered = texts(&h, kind);
            assert!(!rendered.is_empty() && rendered.iter().all(|(_, c)| *c == color), "{kind:?}: {rendered:?}");
            if before == expected {
                assert_eq!(h.state().doc.revision(), revision);
            } else {
                menu(&mut h, "Edit", "Undo");
                assert_eq!(project(&h), &before);
            }
        }
    }
}

#[test]
fn invalid_channels_and_cancel_are_inert_and_valid_enter_applies() {
    let mut h = start_graph("graph-font-rgb-invalid");
    let before = project(&h).clone();
    let id = graph(&h).id;
    open(&mut h);
    seed(&h, ["0", "0", "0"]);
    for value in ["", "256", "-1", "1.5", "NaN"] {
        channel(&mut h, "Red", value);
        assert!(h.get_by_label("Apply font color").accesskit_node().is_disabled());
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert_eq!(project(&h), &before);
        assert!(h.query_by_label("Apply font color").is_some());
    }
    channel(&mut h, "Red", "17");
    channel(&mut h, "Green", "131");
    channel(&mut h, "Blue", "213");
    click(&mut h, "Cancel font color");
    assert_eq!(project(&h), &before);
    assert!(h.query_by_label("Font Color: Black").is_none());
    open(&mut h);
    seed(&h, ["0", "0", "0"]);
    channel(&mut h, "Red", "17");
    channel(&mut h, "Green", "131");
    channel(&mut h, "Blue", "213");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let mut expected = before.clone();
    expected.graph_mut(id).unwrap().layers[0].legend.font.color = Color::rgb(17, 131, 213);
    assert_eq!(project(&h), &expected);
    assert!(h.query_by_label("Apply font color").is_none());
}

#[test]
fn reopening_seeds_the_current_font_and_unchanged_accept_has_no_history() {
    let mut h = start_graph("graph-font-rgb-reseed");
    rgb(&mut h, ["17", "131", "213"]);
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open(&mut h);
    seed(&h, ["17", "131", "213"]);
    click(&mut h, "Apply font color");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    click(&mut h, "Format toolbar: Font Color");
    click(&mut h, "Font Color: Red");
    open(&mut h);
    seed(&h, ["255", "0", "0"]);
    click(&mut h, "Cancel font color");
}

#[test]
fn rgb_requests_reject_stale_selection_revision_and_replaced_projects() {
    for scenario in 0..3 {
        let mut h = start_graph(&format!("graph-font-rgb-stale-{scenario}"));
        let id = graph(&h).id;
        open(&mut h);
        channel(&mut h, "Red", "17");
        channel(&mut h, "Green", "131");
        channel(&mut h, "Blue", "213");
        match scenario {
            0 => h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::XTitle)),
            1 => {
                h.state_mut().doc.apply("Other edit", |p| p.graph_mut(id).unwrap().name.push('x'));
            }
            _ => {
                let copy = project(&h).clone();
                h.state_mut().doc.replace(copy);
            }
        }
        settle(&mut h);
        let before = project(&h).clone();
        let revision = h.state().doc.revision();
        if h.query_by_label("Apply font color").is_some() {
            click(&mut h, "Apply font color");
        }
        assert_eq!(project(&h), &before, "scenario{scenario}");
        assert_eq!(h.state().doc.revision(), revision);
    }
}

#[test]
fn custom_rgb_keeps_styles_raw_text_svg_and_project_companion_roundtrips() {
    let mut h = start_graph("graph-font-rgb-save");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed bold italic", |p| {
        let font = &mut p.graph_mut(id).unwrap().layers[0].legend.font;
        font.bold = true;
        font.italic = true;
    });
    settle(&mut h);
    let before = graph(&h).layers[0].legend.clone();
    rgb(&mut h, ["17", "131", "213"]);
    let expected = graph(&h).layers[0].legend.clone();
    assert_eq!(expected.text, before.text);
    assert_eq!(expected.font.family, before.font.family);
    assert_eq!(expected.font.size_pt, before.font.size_pt);
    assert!(expected.font.bold && expected.font.italic);
    let svg = argos_plot::render_svg(project(&h), graph(&h).id).unwrap();
    assert!(svg.contains("#1183D5") && svg.contains("font-weight=\"bold\"") && svg.contains("font-style=\"italic\""));
    let dir = save_dir("graph-font-rgb-save");
    std::fs::write(dir.join("rgb.svg"), svg).unwrap();
    for extension in ["argos", "opj"] {
        let file = dir.join(format!("rgb.{extension}"));
        h.state_mut().save_to(file.clone());
        let back = start(vec![file]);
        assert_eq!(graph(&back).layers[0].legend, expected, "{extension}");
    }
}

#[test]
fn whole_font_rgb_preserves_explicit_inline_color_precedence() {
    use argos_core::graph::{Font, TextLabel};
    let mut h = start_graph("graph-font-rgb-inline");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed label", |p| {
        p.graph_mut(id).unwrap().layers[0].labels.push(TextLabel::new(r"a \c2(b)", 0.2, 0.2, Font::new("Arial", 18.0)))
    });
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Label(0)));
    settle(&mut h);
    let before = project(&h).clone();
    rgb(&mut h, ["17", "131", "213"]);
    let mut expected = before.clone();
    expected.graph_mut(id).unwrap().layers[0].labels[0].font.color = Color::rgb(17, 131, 213);
    assert_eq!(project(&h), &expected);
    let rendered = texts(&h, ObjectKind::Label(0));
    assert!(rendered.iter().any(|(s, c)| s == "a " && *c == Color::rgb(17, 131, 213)));
    assert!(rendered.iter().any(|(s, c)| s == "b" && *c == Color::rgb(255, 0, 0)));
}

#[test]
fn html_font_color_is_a_draft_then_changes_only_the_selected_legend_with_undo_redo() {
    let mut h = start_graph("graph-font-html-legend");
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    let id = graph(&h).id;
    open(&mut h);
    assert!(h.query_by_label("Graph font color: HTML").is_some(), "graph font custom colors need HTML entry");
    channel(&mut h, "HTML", "#1f4db4");
    seed(&h, ["31", "77", "180"]);
    assert_eq!(project(&h), &before, "typing HTML only changes the chooser draft");
    assert_eq!(h.state().doc.revision(), revision);
    click(&mut h, "Apply font color");
    let mut expected = before.clone();
    expected.graph_mut(id).unwrap().layers[0].legend.font.color = Color::rgb(31, 77, 180);
    assert_eq!(project(&h), &expected);
    assert_eq!(h.state().doc.revision(), revision + 1);
    let rendered = texts(&h, ObjectKind::Legend);
    assert!(!rendered.is_empty() && rendered.iter().all(|(_, color)| *color == Color::rgb(31, 77, 180)));
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(project(&h), &before);
    h.state_mut().doc.redo();
    settle(&mut h);
    assert_eq!(project(&h), &expected);
}

#[test]
fn html_font_validation_rgb_sync_cancel_enter_and_equivalent_spellings_are_safe() {
    let mut h = start_graph("graph-font-html-validation");
    let before = project(&h).clone();
    let id = graph(&h).id;
    open(&mut h);
    for invalid in ["", "#123", "#12345678", "GG0000", "ééé"] {
        channel(&mut h, "HTML", invalid);
        assert!(h.get_by_label("Apply font color").accesskit_node().is_disabled(), "invalid HTML {invalid:?}");
        assert!(h.get_by_label("Graph font color: Add to Custom").accesskit_node().is_disabled());
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert_eq!(project(&h), &before);
        assert!(h.query_by_label("Apply font color").is_some());
    }
    for (name, value) in [("Red", "17"), ("Green", "34"), ("Blue", "51")] {
        channel(&mut h, name, value);
    }
    assert_eq!(h.get_by_label("Graph font color: HTML").accesskit_node().value().as_deref(), Some("#112233"));
    channel(&mut h, "HTML", " #abcdef ");
    seed(&h, ["171", "205", "239"]);
    click(&mut h, "Cancel font color");
    assert_eq!(project(&h), &before);
    open(&mut h);
    channel(&mut h, "HTML", "abcdef");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let mut expected = before.clone();
    expected.graph_mut(id).unwrap().layers[0].legend.font.color = Color::rgb(171, 205, 239);
    assert_eq!(project(&h), &expected);
    let revision = h.state().doc.revision();
    open(&mut h);
    assert_eq!(h.get_by_label("Graph font color: HTML").accesskit_node().value().as_deref(), Some("#ABCDEF"));
    channel(&mut h, "HTML", "#aBcDeF");
    click(&mut h, "Apply font color");
    assert_eq!(project(&h), &expected);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn html_font_titles_and_labels_keep_raw_text_and_inline_color_precedence() {
    use argos_core::graph::{Font, TextLabel};
    let mut h = start_graph("graph-font-html-targets");
    let id = graph(&h).id;
    h.state_mut().doc.apply("Seed label", |p| {
        p.graph_mut(id).unwrap().layers[0].labels.push(TextLabel::new(r"a \c2(b)", 0.2, 0.2, Font::new("Arial", 18.0)))
    });
    let color = Color::rgb(0, 160, 255);
    for kind in [ObjectKind::XTitle, ObjectKind::YTitle, ObjectKind::Label(0)] {
        h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, kind));
        settle(&mut h);
        let before = project(&h).clone();
        open(&mut h);
        channel(&mut h, "HTML", "00A0ff");
        click(&mut h, "Apply font color");
        let mut expected = before.clone();
        let layer = &mut expected.graph_mut(id).unwrap().layers[0];
        match kind {
            ObjectKind::XTitle => layer.x_axis.title_font.color = color,
            ObjectKind::YTitle => layer.y_axis.title_font.color = color,
            ObjectKind::Label(0) => layer.labels[0].font.color = color,
            _ => unreachable!(),
        }
        assert_eq!(project(&h), &expected);
        let rendered = texts(&h, kind);
        if kind == ObjectKind::Label(0) {
            assert!(rendered.iter().any(|(text, c)| text == "a " && *c == color));
            assert!(rendered.iter().any(|(text, c)| text == "b" && *c == Color::rgb(255, 0, 0)));
        } else {
            assert!(!rendered.is_empty() && rendered.iter().all(|(_, c)| *c == color));
        }
        h.state_mut().doc.undo();
        settle(&mut h);
        assert_eq!(project(&h), &before);
    }
}

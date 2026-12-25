//! Worksheet-only HSL drafts keep the captured target and exact RGB seed.
use super::*;
use argos_core::Color;

fn start_sheet(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    h
}

fn custom(h: &mut Harness<'static, ArgosApp>, fill: bool) {
    let name = if fill { "Fill Color" } else { "Font Color" };
    click(h, &format!("Format toolbar: {name}"));
    click(h, &format!("{name}: Custom..."));
}

fn channel(h: &mut Harness<'static, ArgosApp>, label: &str, value: &str) {
    click(h, &format!("Worksheet color: {label}"));
    ctrl(h, egui::Key::A);
    h.event(egui::Event::Text(value.into()));
    settle(h);
}

#[test]
fn a_typed_rgb_value_above_255_shows_255_and_takes_the_value_mod_256() {
    // Origin (2026-12-23): 10, 20, 300 is the colour (10, 20, 44) until another field is edited.
    let mut h = start_sheet("worksheet-rgb-over");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    custom(&mut h, false);
    for (label, value) in [("Red", "10"), ("Green", "20"), ("Blue", "300")] {
        channel(&mut h, label, value);
    }
    let field = |h: &Harness<'static, ArgosApp>, label: &str| {
        h.get_by_label(&format!("Worksheet color: {label}")).accesskit_node().value().unwrap()
    };
    assert_eq!(field(&h, "Blue"), "255");
    assert_eq!(field(&h, "Luminance"), "27");
    channel(&mut h, "Green", "30");
    assert_eq!(field(&h, "Luminance"), "133", "blue is 255 again");
    // Rewriting the field puts the caret at its start, as in Origin: "007" reads as 70.
    click(&mut h, "Worksheet color: Blue");
    ctrl(&mut h, egui::Key::A);
    for digit in ["0", "0", "7"] {
        h.event(egui::Event::Text(digit.into()));
        settle(&mut h);
    }
    assert_eq!(field(&h, "Blue"), "70");
    for (label, value) in [("Green", "20"), ("Blue", "300")] {
        channel(&mut h, label, value);
    }
    click(&mut h, "OK");
    assert_eq!(sheet(&h).cell_format_at(b, 1).text_color, Some(argos_core::Color::rgb(10, 20, 44)));
}

#[test]
fn worksheet_hsl_text_draft_changes_only_the_captured_cell_and_undoes_once() {
    let mut h = start_sheet("worksheet-hsl-text");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    let before = project(&h).clone();
    custom(&mut h, false);
    for (label, value) in [("Hue", "0"), ("Saturation", "255"), ("Luminance", "85")] {
        channel(&mut h, label, value);
    }
    assert_eq!(project(&h), &before, "HSL editing is only a draft");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).cell_format_at(b, 1).text_color, Some(Color::rgb(171, 2, 0)));
    assert_eq!(sheet(&h).cell_format_at(b, 0).text_color, None);
    assert_eq!(sheet(&h).columns, before.workbooks().next().unwrap().sheets[0].columns);
    assert_eq!(h.state().doc.undo_label(), Some("Format cells"));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn worksheet_hsl_opening_and_accepting_an_rgb_seed_never_quantizes_it() {
    let mut h = start_sheet("worksheet-hsl-seed");
    let original = project(&h).clone();
    custom(&mut h, false);
    // The rounded HSL tuple 149/193/128 would turn this into RGB 32/127/224.
    for (label, value) in [("Red", "32"), ("Green", "128"), ("Blue", "224")] {
        channel(&mut h, label, value);
    }
    click(&mut h, "OK");
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    custom(&mut h, false);
    click(&mut h, "OK");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &original);
}

#[test]
fn worksheet_hsl_fill_rejects_invalid_fields_and_enter_cancel_keep_existing_styles() {
    let mut h = start_sheet("worksheet-hsl-invalid");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    click(&mut h, "Format toolbar: Bold");
    let before = project(&h).clone();
    custom(&mut h, true);
    for label in ["Hue", "Saturation", "Luminance"] {
        for invalid in ["-", "", "NaN"] {
            channel(&mut h, label, invalid);
            assert!(h.get_by_label("OK").accesskit_node().is_disabled());
            assert!(h.get_by_label("Worksheet color: Add to Custom").accesskit_node().is_disabled());
            h.key_press(egui::Key::Enter);
            settle(&mut h);
            assert!(h.state().worksheet_color.is_some());
            assert_eq!(project(&h), &before);
        }
        channel(&mut h, label, "0");
    }
    for key in [egui::Key::B, egui::Key::I, egui::Key::U] {
        ctrl(&mut h, key);
    }
    assert_eq!(project(&h), &before);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().worksheet_color.is_none());
    assert_eq!(project(&h), &before);
    custom(&mut h, true);
    for (label, value) in [("Hue", "85"), ("Saturation", "255"), ("Luminance", "85")] {
        channel(&mut h, label, value);
    }
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.state().worksheet_color.is_none());
    assert_eq!(sheet(&h).cell_format_at(b, 1).fill, Some(Color::rgb(0, 171, 2)));
    assert!(sheet(&h).cell_format_at(b, 1).bold);
    assert_eq!(sheet(&h).cell_format_at(b, 0).fill, None);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn worksheet_hsl_and_rgb_updates_share_one_draft_without_quantizing_an_unedited_seed() {
    let mut h = start_sheet("worksheet-hsl-sync");
    let before = project(&h).clone();
    custom(&mut h, false);
    for (label, value) in [("Red", "17"), ("Green", "34"), ("Blue", "51")] {
        channel(&mut h, label, value);
    }
    for (label, expected) in [("Hue", "149"), ("Saturation", "128"), ("Luminance", "34")] {
        assert_eq!(
            h.get_by_label(&format!("Worksheet color: {label}")).accesskit_node().value().as_deref(),
            Some(expected)
        );
    }
    channel(&mut h, "Hue", "-");
    assert!(h.get_by_label("OK").accesskit_node().is_disabled());
    // A new RGB edit selects a valid RGB draft and refreshes all HSL fields.
    channel(&mut h, "Red", "32");
    channel(&mut h, "Green", "128");
    channel(&mut h, "Blue", "224");
    for (label, expected) in [("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")] {
        assert_eq!(
            h.get_by_label(&format!("Worksheet color: {label}")).accesskit_node().value().as_deref(),
            Some(expected)
        );
    }
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
}

#[test]
fn worksheet_hsl_drafts_cannot_bypass_selection_revision_or_project_generation() {
    for scenario in 0..3 {
        let mut h = start_sheet(&format!("worksheet-hsl-stale-{scenario}"));
        let book = project(&h).workbooks().next().unwrap().id;
        custom(&mut h, true);
        for (label, value) in [("Hue", "170"), ("Saturation", "255"), ("Luminance", "85")] {
            channel(&mut h, label, value);
        }
        match scenario {
            0 => h.state_mut().books.get_mut(&book).unwrap().sel = Sel::Cells { anchor: (1, 2), end: (1, 2) },
            1 => {
                h.state_mut().doc.apply("Other", |p| p.workbook_mut(book).unwrap().name.push('x'));
            }
            _ => {
                let replacement = project(&h).clone();
                h.state_mut().doc.replace(replacement);
            }
        }
        settle(&mut h);
        let before = project(&h).clone();
        let revision = h.state().doc.revision();
        if h.state().worksheet_color.is_some() {
            click(&mut h, "OK");
        }
        assert_eq!(project(&h), &before);
        assert_eq!(h.state().doc.revision(), revision);
    }
}

#[test]
fn worksheet_hsl_wells_store_rgb_and_keep_cancel_save_and_one_step_history() {
    let data = data_file("worksheet-hsl-wells");
    let file = data.parent().unwrap().join("custom-colors.json");
    let startup = Startup { paths: vec![data.clone()], custom_colors_path: Some(file.clone()), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    let before = project(&h).clone();
    custom(&mut h, true);
    for (label, value) in [("Hue", "170"), ("Saturation", "255"), ("Luminance", "85")] {
        channel(&mut h, label, value);
    }
    click(&mut h, "Worksheet color: Add to Custom");
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
    let saved = std::fs::read(&file).unwrap();
    custom(&mut h, true);
    click(&mut h, "Worksheet color: Custom colors");
    click(&mut h, "Worksheet color: Custom 2,0,171");
    for (label, expected) in [("Hue", "170"), ("Saturation", "255"), ("Luminance", "86"), ("Blue", "171")] {
        assert_eq!(
            h.get_by_label(&format!("Worksheet color: {label}")).accesskit_node().value().as_deref(),
            Some(expected)
        );
    }
    click(&mut h, "OK");
    assert_eq!(std::fs::read(&file).unwrap(), saved);
    let expected = sheet(&h).clone();
    let b = expected.column_by_name("B").unwrap().id;
    assert_eq!(expected.cell_format_at(b, 1).fill, Some(Color::rgb(2, 0, 171)));
    assert_eq!(expected.columns, before.workbooks().next().unwrap().sheets[0].columns);
    for ext in ["argos", "opj"] {
        let path = data.parent().unwrap().join(format!("hsl-colors.{ext}"));
        argos_io::save::save_project(project(&h), &path).unwrap();
        let back = argos_io::open_project(&path).unwrap();
        assert_eq!(back.project.workbooks().next().unwrap().sheets[0], expected);
    }
    let applied = project(&h).clone();
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    menu(&mut h, "Edit", "Redo");
    assert_eq!(project(&h), &applied);
}

#[test]
fn worksheet_hsl_html_seed_keeps_exact_rgb_when_the_rounded_hsl_is_not_edited() {
    let mut h = start_sheet("worksheet-hsl-html-seed");
    let original = project(&h).clone();
    custom(&mut h, false);
    channel(&mut h, "HTML", "  #2080e0  ");
    for (label, expected) in [("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")] {
        assert_eq!(
            h.get_by_label(&format!("Worksheet color: {label}")).accesskit_node().value().as_deref(),
            Some(expected)
        );
    }
    click(&mut h, "OK");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    assert_eq!(sheet(&h).cell_format_at(b, 1).text_color, Some(Color::rgb(32, 128, 224)));
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    custom(&mut h, false);
    click(&mut h, "OK");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &original);
}

#[test]
fn worksheet_hsl_html_invalid_forms_recover_in_both_directions_and_enter_uses_the_last_form() {
    let mut h = start_sheet("worksheet-hsl-html-recovery");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    let before = project(&h).clone();
    custom(&mut h, true);
    channel(&mut h, "HTML", "not-hex");
    assert!(h.get_by_label("OK").accesskit_node().is_disabled());
    for (label, value) in [("Hue", "85"), ("Saturation", "255"), ("Luminance", "85")] {
        channel(&mut h, label, value);
    }
    assert_eq!(h.get_by_label("Worksheet color: HTML").accesskit_node().value().as_deref(), Some("#00AB02"));
    assert!(!h.get_by_label("OK").accesskit_node().is_disabled());
    channel(&mut h, "Hue", "-");
    assert!(h.get_by_label("OK").accesskit_node().is_disabled());
    assert!(h.get_by_label("Worksheet color: Add to Custom").accesskit_node().is_disabled());
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.state().worksheet_color.is_some());
    assert_eq!(project(&h), &before);
    channel(&mut h, "HTML", "#1f4db4");
    for (label, expected) in [("Red", "31"), ("Green", "77"), ("Blue", "180")] {
        assert_eq!(
            h.get_by_label(&format!("Worksheet color: {label}")).accesskit_node().value().as_deref(),
            Some(expected)
        );
    }
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.state().worksheet_color.is_none());
    assert_eq!(sheet(&h).cell_format_at(b, 1).fill, Some(Color::rgb(31, 77, 180)));
    assert_eq!(sheet(&h).cell_format_at(b, 0).fill, None);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn worksheet_hsl_invalid_html_can_recover_through_exact_rgb_without_quantization() {
    let mut h = start_sheet("worksheet-hsl-html-rgb");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    let before = project(&h).clone();
    custom(&mut h, false);
    for (label, value) in [("Hue", "170"), ("Saturation", "255"), ("Luminance", "85")] {
        channel(&mut h, label, value);
    }
    assert_eq!(h.get_by_label("Worksheet color: HTML").accesskit_node().value().as_deref(), Some("#0200AB"));
    channel(&mut h, "HTML", "#12");
    assert!(h.get_by_label("OK").accesskit_node().is_disabled());
    for (label, value) in [("Red", "32"), ("Green", "128"), ("Blue", "224")] {
        channel(&mut h, label, value);
    }
    assert_eq!(h.get_by_label("Worksheet color: HTML").accesskit_node().value().as_deref(), Some("#2080E0"));
    assert_eq!(project(&h), &before);
    click(&mut h, "OK");
    assert_eq!(sheet(&h).cell_format_at(b, 1).text_color, Some(Color::rgb(32, 128, 224)));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

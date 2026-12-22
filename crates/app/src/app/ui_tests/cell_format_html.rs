//! HTML drafts share the checked numeric chooser without bypassing either outer dialog.
use super::*;
use argos_core::Color;
use argos_core::cellformat::{CellFormat, FormatTarget};

fn book(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    h
}

fn open(h: &mut Harness<'static, ArgosApp>, properties: bool) {
    if properties {
        h.key_press(egui::Key::F4);
        settle(h);
        assert!(h.state().worksheet_fonts.is_some());
    } else {
        menu(h, "Format", "Cell...");
        assert!(h.state().cell_format.is_some());
    }
}

fn prefix(properties: bool, fill: bool) -> &'static str {
    match (properties, fill) {
        (false, false) => "Cell text color",
        (false, true) => "Cell fill color",
        (true, false) => "Data text color",
        (true, true) => "Data fill color",
    }
}

fn custom(h: &mut Harness<'static, ArgosApp>, prefix: &str) {
    click(h, &format!("{prefix}: RGB / HSL..."));
}

fn value(h: &Harness<'static, ArgosApp>, prefix: &str, name: &str) -> Option<String> {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("{prefix}: {name}")).accesskit_node().value()
}

fn field(h: &mut Harness<'static, ArgosApp>, prefix: &str, name: &str, value: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("{prefix}: {name}")).click();
    settle(h);
    ctrl(h, egui::Key::A);
    if value.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        h.event(egui::Event::Text(value.into()));
    }
    settle(h);
}

#[test]
fn cells_html_apply_only_after_outer_apply_preserve_opacity_captured_targets_and_save_with_one_undo() {
    for properties in [false, true] {
        let mut h = book(&format!("cells-html-apply-{properties}"));
        let book = project(&h).workbooks().next().unwrap().id;
        let b = sheet(&h).column_by_name("B").unwrap().id;
        let target = FormatTarget::Cells { columns: vec![b], rows: Some((1, Some(1))) };
        h.state_mut().doc.apply("Seed opacity", |p| {
            let ws = &mut p.workbook_mut(book).unwrap().sheets[0];
            if properties {
                ws.data_colors.text_color = Some(Color::rgba(32, 128, 224, 96));
            } else {
                ws.apply_cell_format(
                    target.clone(),
                    CellFormat { text_color: Some(Color::rgba(32, 128, 224, 96)), ..Default::default() },
                );
            }
        });
        settle(&mut h);
        let before = project(&h).clone();
        let before_png = argos_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap();
        open(&mut h, properties);
        let text = prefix(properties, false);
        custom(&mut h, text);
        assert_eq!(value(&h, text, "HTML").as_deref(), Some("#2080E0"));
        assert!(h.get_by_label(&format!("{text} draft: Add to Custom")).accesskit_node().is_disabled());
        click(&mut h, &format!("Use {text}"));
        assert!(
            h.get_by_label("Apply").accesskit_node().is_disabled(),
            "display must preserve the exact unedited RGB and alpha"
        );
        custom(&mut h, text);
        field(&mut h, text, "HTML", " 11aa33 ");
        for (name, expected) in [("Red", "17"), ("Green", "170"), ("Blue", "51")] {
            assert_eq!(value(&h, text, name).as_deref(), Some(expected));
        }
        click(&mut h, &format!("Use {text}"));
        let fill = prefix(properties, true);
        custom(&mut h, fill);
        field(&mut h, fill, "HTML", "#e0e0e0");
        h.key_press(egui::Key::Enter);
        settle(&mut h);
        assert!(h.query_by_label(&format!("Use {fill}")).is_none());
        assert_eq!(project(&h), &before);
        h.state_mut().books.get_mut(&book).unwrap().sel = Sel::Cells { anchor: (2, 2), end: (2, 2) };
        settle(&mut h);
        click(&mut h, "Apply");
        let mut expected = before.clone();
        let ws = &mut expected.workbook_mut(book).unwrap().sheets[0];
        if properties {
            ws.data_colors.text_color = Some(Color::rgba(17, 170, 51, 96));
            ws.data_colors.fill = Some(Color::rgb(224, 224, 224));
        } else {
            ws.apply_cell_format(
                target,
                CellFormat {
                    text_color: Some(Color::rgba(17, 170, 51, 96)),
                    fill: Some(Color::rgb(224, 224, 224)),
                    ..Default::default()
                },
            );
        }
        assert_eq!(project(&h), &expected);
        assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
        click(&mut h, "Cancel");
        let dir = save_dir(&format!("cells-html-apply-{properties}"));
        for extension in ["argos", "opj"] {
            let path = dir.join(format!("cells-html.{extension}"));
            argos_io::save::save_project(project(&h), &path).unwrap();
            let reopened = argos_io::open_project(&path).unwrap();
            assert_eq!(&reopened.project.workbooks().next().unwrap().sheets[0], sheet(&h));
        }
        let svg = argos_plot::sheet_image_bytes(sheet(&h), "svg", 96.).unwrap();
        assert!(String::from_utf8_lossy(&svg).contains("#11AA33"));
        std::fs::write(dir.join("cells-html.svg"), svg).unwrap();
        std::fs::write(dir.join("cells-html.png"), argos_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap())
            .unwrap();
        assert_eq!(project(&h), &expected);
        menu(&mut h, "Edit", "Undo");
        assert_eq!(project(&h), &before);
        assert_eq!(argos_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap(), before_png);
        println!("CELLS_HTML_ARTIFACTS={}", dir.display());
    }
}

#[test]
fn cells_html_invalid_active_input_blocks_use_add_and_enter_across_all_three_groups_and_both_dialogs() {
    for properties in [false, true] {
        let mut h = book(&format!("cells-html-invalid-{properties}"));
        let before = project(&h).clone();
        let revision = h.state().doc.revision();
        open(&mut h, properties);
        for fill in [false, true] {
            let prefix = prefix(properties, fill);
            custom(&mut h, prefix);
            for invalid in ["", "#12", "#12345g", "#12345678", "0x112233", "#１２３４５６", "112233ff"] {
                field(&mut h, prefix, "HTML", invalid);
                assert!(h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled());
                assert!(h.get_by_label(&format!("{prefix} draft: Add to Custom")).accesskit_node().is_disabled());
                h.key_press(egui::Key::Enter);
                settle(&mut h);
                assert!(value(&h, prefix, "HTML").is_some());
                assert_eq!(project(&h), &before);
            }
            for valid in ["#112233", "112233", "  11aa33  "] {
                field(&mut h, prefix, "HTML", valid);
                assert!(!h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled());
            }
            field(&mut h, prefix, "Red", "256");
            assert!(
                h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled(),
                "valid inactive HTML cannot mask invalid RGB"
            );
            field(&mut h, prefix, "HTML", "#112233");
            assert!(!h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled());
            field(&mut h, prefix, "Hue", "256");
            assert!(
                h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled(),
                "valid inactive HTML cannot mask invalid HSL"
            );
            field(&mut h, prefix, "HTML", "#112233");
            field(&mut h, prefix, "HTML", "#nope");
            field(&mut h, prefix, "Hue", "85");
            assert!(
                !h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled(),
                "editing valid HSL replaces invalid HTML"
            );
            field(&mut h, prefix, "HTML", "#nope");
            for (name, text) in [("Red", "32"), ("Green", "128"), ("Blue", "224")] {
                field(&mut h, prefix, name, text);
            }
            for (name, expected) in [("HTML", "#2080E0"), ("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")] {
                assert_eq!(value(&h, prefix, name).as_deref(), Some(expected));
            }
            click(&mut h, &format!("Cancel {prefix} draft"));
            assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
        }
        click(&mut h, "Cancel");
        assert_eq!(project(&h), &before);
        assert_eq!(h.state().doc.revision(), revision);
    }
}

#[test]
fn cells_html_saved_wells_survive_both_cancels_and_remain_separate_from_properties_apply_and_undo() {
    let data = data_file("cells-html-wells");
    let path = data.parent().unwrap().join("cells-html-wells.json");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    crate::custom_colors::initialize(Some(path.clone()));
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    let book = project(&h).workbooks().next().unwrap().id;
    open(&mut h, false);
    custom(&mut h, "Cell text color");
    field(&mut h, "Cell text color", "HTML", "#11aa33");
    click(&mut h, "Cell text color draft: Add to Custom");
    click(&mut h, "Cancel Cell text color draft");
    assert_eq!(h.get_by_label("Use color").accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    let bytes = std::fs::read(&path).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let colors: Vec<Color> = serde_json::from_value(saved["colors"].clone()).unwrap();
    assert_eq!(colors, [Color::rgb(17, 170, 51)]);
    open(&mut h, true);
    click(&mut h, "Data text color: Custom colors");
    click(&mut h, "Data text color: Custom 17,170,51");
    custom(&mut h, "Data text color");
    assert_eq!(value(&h, "Data text color", "HTML").as_deref(), Some("#11AA33"));
    click(&mut h, "Use Data text color");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");
    let mut expected = before.clone();
    expected.workbook_mut(book).unwrap().sheets[0].data_colors.text_color = Some(Color::rgb(17, 170, 51));
    assert_eq!(project(&h), &expected);
    custom(&mut h, "Data text color");
    field(&mut h, "Data text color", "HTML", "11aa33");
    click(&mut h, "Use Data text color");
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "OK");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(std::fs::read(path).unwrap(), bytes);
}

#[test]
fn cells_html_drafts_respect_cell_target_and_properties_revision_generation_guards() {
    for properties in [false, true] {
        for replace in [false, true] {
            let mut h = book(&format!("cells-html-stale-{properties}-{replace}"));
            let book = project(&h).workbooks().next().unwrap().id;
            open(&mut h, properties);
            let prefix = prefix(properties, false);
            custom(&mut h, prefix);
            field(&mut h, prefix, "HTML", "#11aa33");
            click(&mut h, &format!("Use {prefix}"));
            if replace {
                let replacement = if properties { project(&h).clone() } else { argos_core::Project::default() };
                h.state_mut().doc.replace(replacement);
            } else {
                h.state_mut().doc.apply("Other edit", |p| {
                    if properties {
                        p.workbook_mut(book).unwrap().name.push('x');
                    } else {
                        p.remove_window(book).unwrap();
                    }
                });
            }
            let before = project(&h).clone();
            let revision = h.state().doc.revision();
            settle(&mut h);
            assert!(h.state().worksheet_fonts.is_none());
            assert!(h.state().cell_format.is_none());
            assert_eq!(project(&h), &before);
            assert_eq!(h.state().doc.revision(), revision);
        }
    }
}

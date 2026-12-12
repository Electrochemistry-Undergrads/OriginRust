//! Numeric colour drafts preserve Format Cells' captured range and outer Apply boundary.
use super::*;
use sheaf_core::Color;
use sheaf_core::cellformat::{CellFormat, FormatTarget};

fn start_book(tag: &str) -> Harness<'static, SheafApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    h
}

fn open(h: &mut Harness<'static, SheafApp>) {
    menu(h, "Format", "Cell...");
    assert!(h.state().cell_format.is_some());
}

fn custom(h: &mut Harness<'static, SheafApp>, prefix: &str) {
    click(h, &format!("{prefix}: RGB / HSL..."));
}

fn value(h: &Harness<'static, SheafApp>, prefix: &str, name: &str) -> Option<String> {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("{prefix}: {name}")).accesskit_node().value()
}

fn channel(h: &mut Harness<'static, SheafApp>, prefix: &str, name: &str, value: &str) {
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

fn hsl(h: &mut Harness<'static, SheafApp>, prefix: &str, values: [&str; 3]) {
    for (name, value) in ["Hue", "Saturation", "Luminance"].into_iter().zip(values) {
        channel(h, prefix, name, value);
    }
}

#[test]
fn cell_format_hsl_text_and_fill_remain_drafts_then_apply_only_the_captured_cell_with_undo_and_saves() {
    let mut h = start_book("cell-format-hsl-apply");
    let before = project(&h).clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).column_by_name("B").unwrap().id;
    let before_png = sheaf_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap();
    open(&mut h);
    for (prefix, values) in [("Cell text color", ["85", "255", "85"]), ("Cell fill color", ["0", "0", "224"])] {
        custom(&mut h, prefix);
        hsl(&mut h, prefix, values);
        let rgb = if prefix == "Cell text color" { ["0", "170", "0"] } else { ["224", "224", "224"] };
        for (name, expected) in ["Red", "Green", "Blue"].into_iter().zip(rgb) {
            assert_eq!(value(&h, prefix, name).as_deref(), Some(expected));
        }
        assert_eq!(project(&h), &before);
        click(&mut h, &format!("Use {prefix}"));
        assert_eq!(project(&h), &before);
    }
    h.state_mut().books.get_mut(&book).unwrap().sel = Sel::Cells { anchor: (2, 2), end: (2, 2) };
    settle(&mut h);
    click(&mut h, "Apply");
    let mut expected = before.clone();
    expected.workbook_mut(book).unwrap().sheets[0].apply_cell_format(
        FormatTarget::Cells { columns: vec![b], rows: Some((1, Some(1))) },
        CellFormat {
            text_color: Some(Color::rgb(0, 170, 0)),
            fill: Some(Color::rgb(224, 224, 224)),
            ..Default::default()
        },
    );
    assert_eq!(project(&h), &expected);
    let revision = h.state().doc.revision();
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &expected);
    assert_eq!(h.state().doc.revision(), revision);
    let dir = save_dir("cell-format-hsl-apply");
    for extension in ["sheaf", "opj"] {
        let path = dir.join(format!("cell-hsl.{extension}"));
        sheaf_io::save::save_project(project(&h), &path).unwrap();
        let back = sheaf_io::open_project(&path).unwrap();
        assert_eq!(&back.project.workbooks().next().unwrap().sheets[0], sheet(&h));
    }
    let svg = sheaf_plot::sheet_image_bytes(sheet(&h), "svg", 96.).unwrap();
    assert!(String::from_utf8_lossy(&svg).contains("#00AA00"));
    std::fs::write(dir.join("cell-hsl.svg"), svg).unwrap();
    std::fs::write(dir.join("cell-hsl.png"), sheaf_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap()).unwrap();
    assert_eq!(project(&h), &expected);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(sheaf_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap(), before_png);
    println!("CELL_HSL_ARTIFACTS={}", dir.display());
}

#[test]
fn cell_format_hsl_existing_none_opacity_and_unchanged_ok_control_preserve_history() {
    let mut h = start_book("cell-format-hsl-control");
    let book = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).column_by_name("B").unwrap().id;
    h.state_mut().doc.apply("Seed opacity", |p| {
        p.workbook_mut(book).unwrap().sheets[0].apply_cell_format(
            FormatTarget::Cells { columns: vec![b], rows: Some((1, Some(1))) },
            CellFormat { text_color: Some(Color::rgba(32, 128, 224, 96)), ..Default::default() },
        )
    });
    settle(&mut h);
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open(&mut h);
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "OK");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    open(&mut h);
    click(&mut h, "Use fill");
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    open(&mut h);
    custom(&mut h, "Cell text color");
    for (name, expected) in
        [("Red", "32"), ("Green", "128"), ("Blue", "224"), ("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")]
    {
        assert_eq!(value(&h, "Cell text color", name).as_deref(), Some(expected));
    }
    assert!(
        h.get_by_label("Cell text color draft: Add to Custom").accesskit_node().is_disabled(),
        "partial opacity retains the existing opaque-only well rule"
    );
    click(&mut h, "Use Cell text color");
    assert!(
        h.get_by_label("Apply").accesskit_node().is_disabled(),
        "rounded HSL display cannot quantize an untouched RGB seed"
    );
    assert_eq!(project(&h), &before);
    custom(&mut h, "Cell text color");
    hsl(&mut h, "Cell text color", ["85", "255", "85"]);
    click(&mut h, "Use Cell text color");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");
    let mut expected = before.clone();
    expected.workbook_mut(book).unwrap().sheets[0].apply_cell_format(
        FormatTarget::Cells { columns: vec![b], rows: Some((1, Some(1))) },
        CellFormat { text_color: Some(Color::rgba(0, 170, 0, 96)), ..Default::default() },
    );
    assert_eq!(project(&h), &expected, "numeric edits preserve the opacity set by the existing swatch");
    click(&mut h, "Cancel");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn cell_format_hsl_invalid_active_groups_disable_use_add_and_enter_for_both_properties() {
    let mut h = start_book("cell-format-hsl-invalid");
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open(&mut h);
    for prefix in ["Cell text color", "Cell fill color"] {
        custom(&mut h, prefix);
        for name in ["Hue", "Saturation", "Luminance"] {
            for invalid in ["", "-1", "256", "1.5", "NaN"] {
                channel(&mut h, prefix, name, invalid);
                assert!(h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled());
                assert!(h.get_by_label(&format!("{prefix} draft: Add to Custom")).accesskit_node().is_disabled());
                h.key_press(egui::Key::Enter);
                settle(&mut h);
                assert!(value(&h, prefix, "Hue").is_some());
                assert_eq!(project(&h), &before);
            }
            channel(&mut h, prefix, name, "0");
        }
        hsl(&mut h, prefix, ["85", "255", "85"]);
        channel(&mut h, prefix, "Red", "256");
        assert!(
            h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled(),
            "valid HSL cannot mask invalid active RGB"
        );
        channel(&mut h, prefix, "Hue", "170");
        assert!(!h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled());
        channel(&mut h, prefix, "Hue", "256");
        assert!(
            h.get_by_label(&format!("Use {prefix}")).accesskit_node().is_disabled(),
            "valid RGB cannot mask invalid active HSL"
        );
        for (name, text) in [("Red", "32"), ("Green", "128"), ("Blue", "224")] {
            channel(&mut h, prefix, name, text);
        }
        for (name, expected) in [("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")] {
            assert_eq!(value(&h, prefix, name).as_deref(), Some(expected));
        }
        click(&mut h, &format!("Cancel {prefix} draft"));
        assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    }
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn cell_format_hsl_cancel_none_parent_cancel_and_reopen_keep_draft_lifetimes_separate() {
    let mut h = start_book("cell-format-hsl-none");
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    for (prefix, checkbox, seed) in
        [("Cell text color", "Use color", ["0", "0", "0"]), ("Cell fill color", "Use fill", ["255", "255", "153"])]
    {
        open(&mut h);
        custom(&mut h, prefix);
        hsl(&mut h, prefix, ["85", "255", "85"]);
        click(&mut h, &format!("Cancel {prefix} draft"));
        assert_eq!(h.get_by_label(checkbox).accesskit_node().toggled(), Some(egui::accesskit::Toggled::False));
        assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
        custom(&mut h, prefix);
        for (name, expected) in ["Red", "Green", "Blue"].into_iter().zip(seed) {
            assert_eq!(value(&h, prefix, name).as_deref(), Some(expected));
        }
        hsl(&mut h, prefix, ["85", "255", "85"]);
        click(&mut h, &format!("Use {prefix}"));
        assert_eq!(h.get_by_label(checkbox).accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
        assert_eq!(project(&h), &before);
        click(&mut h, "Cancel");
        assert_eq!(project(&h), &before);
        open(&mut h);
        custom(&mut h, prefix);
        for (name, expected) in ["Red", "Green", "Blue"].into_iter().zip(seed) {
            assert_eq!(value(&h, prefix, name).as_deref(), Some(expected));
        }
        click(&mut h, &format!("Cancel {prefix} draft"));
        click(&mut h, "Cancel");
    }
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn cell_format_hsl_add_cancel_and_saved_choice_preserve_preferences_and_outer_history() {
    let data = data_file("cell-format-hsl-wells");
    let file = data.parent().unwrap().join("cell-hsl-wells.json");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    crate::custom_colors::initialize(Some(file.clone()));
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open(&mut h);
    custom(&mut h, "Cell text color");
    hsl(&mut h, "Cell text color", ["85", "255", "85"]);
    click(&mut h, "Cell text color draft: Add to Custom");
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    assert_eq!(project(&h), &before);
    click(&mut h, "Cancel Cell text color draft");
    click(&mut h, "Cancel");
    assert_eq!(h.state().doc.revision(), revision);
    let bytes = std::fs::read(&file).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let colors: Vec<Color> = serde_json::from_value(saved["colors"].clone()).unwrap();
    assert_eq!(colors, [Color::rgb(0, 170, 0)]);
    click_text(&mut h, "6.5");
    open(&mut h);
    click(&mut h, "Cell text color: Custom colors");
    click(&mut h, "Cell text color: Custom 0,170,0");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");
    let book = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).column_by_name("B").unwrap().id;
    let mut expected = before.clone();
    expected.workbook_mut(book).unwrap().sheets[0].apply_cell_format(
        FormatTarget::Cells { columns: vec![b], rows: Some((2, Some(2))) },
        CellFormat { text_color: Some(Color::rgb(0, 170, 0)), ..Default::default() },
    );
    assert_eq!(project(&h), &expected);
    click(&mut h, "Cancel");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(std::fs::read(file).unwrap(), bytes);
}

#[test]
fn cell_format_hsl_whole_columns_stay_compact_and_label_colours_are_independent() {
    let mut h = start_book("cell-format-hsl-targets");
    let before = project(&h).clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).column_by_name("B").unwrap().id;
    let a = sheet(&h).column_by_name("A").unwrap().id;
    click_text(&mut h, "B(Y1)");
    open(&mut h);
    custom(&mut h, "Cell fill color");
    hsl(&mut h, "Cell fill color", ["85", "255", "85"]);
    click(&mut h, "Use Cell fill color");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).cell_formats.len(), 1);
    assert_eq!(sheet(&h).cell_formats[0].target, FormatTarget::whole_columns(vec![b]));
    assert_eq!(sheet(&h).cell_format_at(b, 1_000_000).fill, Some(Color::rgb(0, 170, 0)));
    assert_eq!(sheet(&h).cell_format_at(a, 1_000_000).fill, None);
    let state = h.state_mut().books.get_mut(&book).unwrap();
    state.sel = Sel::Label { column: b, row: LabelRow::LongName };
    state.selected = vec![b];
    settle(&mut h);
    open(&mut h);
    custom(&mut h, "Cell text color");
    hsl(&mut h, "Cell text color", ["170", "255", "85"]);
    click(&mut h, "Use Cell text color");
    click(&mut h, "OK");
    assert_eq!(
        sheet(&h).format_index().resolve_label(sheet(&h), b, &sheaf_core::cellformat::LabelKind::LongName).text_color,
        Some(Color::rgb(0, 0, 170))
    );
    assert_eq!(
        sheet(&h).format_index().resolve_label(sheet(&h), b, &sheaf_core::cellformat::LabelKind::LongName).fill,
        None
    );
    assert_eq!(sheet(&h).cell_format_at(b, 1).text_color, None);
    assert_eq!(sheet(&h).cell_formats.len(), 2);
    assert_eq!(sheet(&h).columns, before.workbook(book).unwrap().sheets[0].columns);
    menu(&mut h, "Edit", "Undo");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

//! Worksheet Properties reuses numeric colour drafts without changing category/application rules.
use super::*;
use sheaf_core::Color;
use sheaf_core::cellformat::{CategoryColors, CellFormat, FormatTarget};

fn start_sheet(tag: &str) -> Harness<'static, SheafApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    h
}

fn open(h: &mut Harness<'static, SheafApp>) {
    h.key_press(egui::Key::F4);
    settle(h);
    assert!(h.state().worksheet_fonts.is_some());
}

fn category(h: &mut Harness<'static, SheafApp>, current: &str, next: &str) {
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(current)).click();
    settle(h);
    if h.query_by_role_and_label(egui::accesskit::Role::Button, next).is_none() {
        h.get(By::new().role(egui::accesskit::Role::ComboBox).value(current)).click();
        settle(h);
    }
    h.get_by_role_and_label(egui::accesskit::Role::Button, next).click();
    settle(h);
}

fn tab(h: &mut Harness<'static, SheafApp>, name: &str) {
    h.get(By::new().role(egui::accesskit::Role::Window).label("Worksheet Properties")).get_by_label(name).click();
    settle(h);
}

fn custom(h: &mut Harness<'static, SheafApp>, prefix: &str) {
    click(h, &format!("{prefix}: RGB / HSL..."));
}

fn value(h: &Harness<'static, SheafApp>, prefix: &str, name: &str) -> Option<String> {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("{prefix}: {name}")).accesskit_node().value()
}

fn channel(h: &mut Harness<'static, SheafApp>, prefix: &str, name: &str, text: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, &format!("{prefix}: {name}")).click();
    settle(h);
    ctrl(h, egui::Key::A);
    if text.is_empty() {
        h.key_press(egui::Key::Backspace);
    } else {
        h.event(egui::Event::Text(text.into()));
    }
    settle(h);
}

fn hsl(h: &mut Harness<'static, SheafApp>, prefix: &str, values: [&str; 3]) {
    for (name, text) in ["Hue", "Saturation", "Luminance"].into_iter().zip(values) {
        channel(h, prefix, name, text);
    }
}

fn choose(h: &mut Harness<'static, SheafApp>, prefix: &str, values: [&str; 3]) {
    custom(h, prefix);
    hsl(h, prefix, values);
    click(h, &format!("Use {prefix}"));
}

#[test]
fn properties_hsl_all_nine_categories_apply_independently_preserve_manual_formats_and_save_with_one_undo() {
    let mut h = start_sheet("properties-hsl-categories");
    let book = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).column_by_name("B").unwrap().id;
    h.state_mut().doc.apply("Seed manual colours", |p| {
        p.workbook_mut(book).unwrap().sheets[0].apply_cell_format(
            FormatTarget::Cells { columns: vec![b], rows: Some((1, Some(1))) },
            CellFormat { text_color: Some(Color::RED), fill: Some(Color::rgb(255, 255, 153)), ..Default::default() },
        )
    });
    settle(&mut h);
    let before = project(&h).clone();
    let before_png = sheaf_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap();
    let mut expected = before.clone();
    open(&mut h);
    let mut current = "Data";
    for (name, coords, color, fill) in [
        ("Data", ["85", "255", "85"], Color::rgb(0, 170, 0), 224),
        ("Long Name", ["170", "255", "85"], Color::rgb(0, 0, 170), 240),
        ("Units", ["0", "255", "85"], Color::rgb(170, 0, 0), 208),
        ("Comments", ["85", "255", "51"], Color::rgb(0, 102, 0), 240),
        ("Column Labels", ["170", "255", "51"], Color::rgb(0, 0, 102), 224),
        ("Column Header", ["0", "0", "32"], Color::rgb(32, 32, 32), 224),
        ("Row Header", ["0", "255", "51"], Color::rgb(102, 0, 0), 240),
        ("Standard", ["0", "0", "64"], Color::rgb(64, 64, 64), 240),
        ("F(x)=", ["0", "0", "96"], Color::rgb(96, 96, 96), 224),
    ] {
        if current != name {
            category(&mut h, current, name);
            current = name;
        }
        choose(&mut h, &format!("{name} text color"), coords);
        let prefix = format!("{name} fill color");
        custom(&mut h, &prefix);
        hsl(&mut h, &prefix, ["0", "0", &fill.to_string()]);
        assert_eq!(value(&h, &prefix, "Red"), Some(fill.to_string()));
        click(&mut h, &format!("Use {prefix}"));
        assert_eq!(project(&h), &before);
        let colors = CategoryColors { text_color: Some(color), fill: Some(Color::rgb(fill, fill, fill)) };
        let ws = &mut expected.workbook_mut(book).unwrap().sheets[0];
        match name {
            "Data" => ws.data_colors = colors,
            "Long Name" => ws.label_colors.long_name = colors,
            "Units" => ws.label_colors.units = colors,
            "Comments" => ws.label_colors.comments = colors,
            "Column Labels" => ws.column_label_colors = colors,
            "Column Header" => ws.label_colors.column_header = colors,
            "Row Header" => ws.label_colors.row_header = colors,
            "Standard" => ws.standard_colors = colors,
            "F(x)=" => ws.label_colors.formula = colors,
            _ => unreachable!(),
        }
    }
    click(&mut h, "Apply");
    assert_eq!(project(&h), &expected);
    assert_eq!(sheet(&h).cell_format_at(b, 1).text_color, Some(Color::RED));
    assert_eq!(sheet(&h).cell_format_at(b, 1).fill, Some(Color::rgb(255, 255, 153)));
    assert_eq!(sheet(&h).cell_format_at(b, 0).text_color, Some(Color::rgb(0, 170, 0)));
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet colors"));
    let revision = h.state().doc.revision();
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "Cancel");
    assert_eq!(h.state().doc.revision(), revision);
    let dir = save_dir("properties-hsl-categories");
    for extension in ["sheaf", "opj"] {
        let path = dir.join(format!("properties-hsl.{extension}"));
        sheaf_io::save::save_project(project(&h), &path).unwrap();
        let back = sheaf_io::open_project(&path).unwrap();
        assert_eq!(&back.project.workbooks().next().unwrap().sheets[0], sheet(&h));
    }
    let svg = sheaf_plot::sheet_image_bytes(sheet(&h), "svg", 96.).unwrap();
    assert!(String::from_utf8_lossy(&svg).contains("#00AA00"));
    std::fs::write(dir.join("properties-hsl.svg"), svg).unwrap();
    std::fs::write(dir.join("properties-hsl.png"), sheaf_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap())
        .unwrap();
    assert_eq!(project(&h), &expected);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(sheaf_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap(), before_png);
    println!("PROPERTIES_HSL_ARTIFACTS={}", dir.display());
}

#[test]
fn properties_hsl_existing_none_opacity_and_unchanged_ok_control_preserve_history() {
    let mut h = start_sheet("properties-hsl-control");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed opacity", |p| {
        p.workbook_mut(book).unwrap().sheets[0].data_colors.text_color = Some(Color::rgba(32, 128, 224, 96))
    });
    settle(&mut h);
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open(&mut h);
    tab(&mut h, "View");
    tab(&mut h, "Format");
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
    custom(&mut h, "Data text color");
    for (name, expected) in
        [("Red", "32"), ("Green", "128"), ("Blue", "224"), ("Hue", "149"), ("Saturation", "193"), ("Luminance", "128")]
    {
        assert_eq!(value(&h, "Data text color", name).as_deref(), Some(expected));
    }
    assert!(h.get_by_label("Data text color draft: Add to Custom").accesskit_node().is_disabled());
    click(&mut h, "Use Data text color");
    assert!(
        h.get_by_label("Apply").accesskit_node().is_disabled(),
        "displayed HSL cannot quantize unedited RGB/opacity"
    );
    assert_eq!(project(&h), &before);
    custom(&mut h, "Data text color");
    hsl(&mut h, "Data text color", ["85", "255", "85"]);
    click(&mut h, "Use Data text color");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");
    let mut expected = before.clone();
    expected.workbook_mut(book).unwrap().sheets[0].data_colors.text_color = Some(Color::rgba(0, 170, 0, 96));
    assert_eq!(project(&h), &expected);
    click(&mut h, "Cancel");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn properties_hsl_invalid_groups_and_enter_cannot_bypass_the_outer_apply_boundary() {
    let mut h = start_sheet("properties-hsl-invalid");
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open(&mut h);
    for prefix in ["Data text color", "Data fill color"] {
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
        if prefix == "Data fill color" {
            h.key_press(egui::Key::Enter);
            settle(&mut h);
            assert!(h.query_by_label("Use Data fill color").is_none());
            assert!(!h.get_by_label("Apply").accesskit_node().is_disabled());
        } else {
            click(&mut h, &format!("Cancel {prefix} draft"));
        }
        assert_eq!(project(&h), &before);
    }
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn properties_hsl_category_and_tab_switches_discard_unselected_numeric_drafts_but_keep_chosen_colours() {
    let mut h = start_sheet("properties-hsl-context");
    let before = project(&h).clone();
    let book = project(&h).workbooks().next().unwrap().id;
    open(&mut h);
    custom(&mut h, "Data text color");
    hsl(&mut h, "Data text color", ["85", "255", "85"]);
    category(&mut h, "Data", "Standard");
    custom(&mut h, "Standard text color");
    assert_eq!(value(&h, "Standard text color", "Red").as_deref(), Some("0"));
    assert_eq!(value(&h, "Standard text color", "Green").as_deref(), Some("0"));
    hsl(&mut h, "Standard text color", ["170", "255", "85"]);
    tab(&mut h, "View");
    tab(&mut h, "Format");
    custom(&mut h, "Standard text color");
    assert_eq!(value(&h, "Standard text color", "Blue").as_deref(), Some("0"));
    click(&mut h, "Cancel Standard text color draft");
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    category(&mut h, "Standard", "Data");
    choose(&mut h, "Data text color", ["85", "255", "85"]);
    category(&mut h, "Data", "Standard");
    choose(&mut h, "Standard text color", ["170", "255", "85"]);
    category(&mut h, "Standard", "Data");
    custom(&mut h, "Data text color");
    assert_eq!(value(&h, "Data text color", "Green").as_deref(), Some("170"));
    click(&mut h, "Cancel Data text color draft");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");
    let mut expected = before.clone();
    let ws = &mut expected.workbook_mut(book).unwrap().sheets[0];
    ws.data_colors.text_color = Some(Color::rgb(0, 170, 0));
    ws.standard_colors.text_color = Some(Color::rgb(0, 0, 170));
    assert_eq!(project(&h), &expected);
    click(&mut h, "Cancel");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn properties_hsl_add_cancel_saved_choice_and_noop_apply_keep_preferences_separate() {
    let data = data_file("properties-hsl-wells");
    let file = data.parent().unwrap().join("properties-hsl-wells.json");
    let mut h = start(vec![data]);
    show_window(&mut h, "Book1 - sample.csv");
    crate::custom_colors::initialize(Some(file.clone()));
    let before = project(&h).clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let revision = h.state().doc.revision();
    open(&mut h);
    custom(&mut h, "Data text color");
    hsl(&mut h, "Data text color", ["85", "255", "85"]);
    click(&mut h, "Data text color draft: Add to Custom");
    assert_eq!(project(&h), &before);
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "Cancel Data text color draft");
    click(&mut h, "Cancel");
    assert_eq!(h.state().doc.revision(), revision);
    let bytes = std::fs::read(&file).unwrap();
    let saved: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    let colors: Vec<Color> = serde_json::from_value(saved["colors"].clone()).unwrap();
    assert_eq!(colors, [Color::rgb(0, 170, 0)]);
    open(&mut h);
    click(&mut h, "Data text color: Custom colors");
    click(&mut h, "Data text color: Custom 0,170,0");
    assert_eq!(project(&h), &before);
    custom(&mut h, "Data text color");
    assert_eq!(value(&h, "Data text color", "Hue").as_deref(), Some("85"));
    click(&mut h, "Cancel Data text color draft");
    click(&mut h, "Apply");
    let mut expected = before.clone();
    expected.workbook_mut(book).unwrap().sheets[0].data_colors.text_color = Some(Color::rgb(0, 170, 0));
    assert_eq!(project(&h), &expected);
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "Cancel");
    open(&mut h);
    custom(&mut h, "Data text color");
    click(&mut h, "Use Data text color");
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "OK");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(std::fs::read(file).unwrap(), bytes);
}

#[test]
fn properties_hsl_drafts_cannot_bypass_revision_or_generation_guards() {
    for scenario in 0..2 {
        let mut h = start_sheet(&format!("properties-hsl-stale-{scenario}"));
        let book = project(&h).workbooks().next().unwrap().id;
        open(&mut h);
        choose(&mut h, "Data text color", ["85", "255", "85"]);
        if scenario == 0 {
            h.state_mut().doc.apply("Other edit", |p| p.workbook_mut(book).unwrap().name.push('x'));
        } else {
            let replacement = project(&h).clone();
            h.state_mut().doc.replace(replacement);
        }
        let before = project(&h).clone();
        let revision = h.state().doc.revision();
        settle(&mut h);
        assert!(h.state().worksheet_fonts.is_none());
        assert_eq!(project(&h), &before);
        assert_eq!(h.state().doc.revision(), revision);
    }
}

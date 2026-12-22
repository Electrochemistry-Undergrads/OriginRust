//! A Format Cells draft belongs to the document snapshot that supplied its captured target.
use super::*;
use argos_core::cellformat::{CellFormat, FormatTarget};

fn book(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    h
}

fn open(h: &mut Harness<'static, ArgosApp>) {
    menu(h, "Format", "Cell...");
    assert!(h.state().cell_format.is_some());
}

#[test]
fn cell_lifetime_closes_external_revision_or_replaced_project_without_mutation() {
    for replace in [false, true] {
        let mut h = book(&format!("cell-lifetime-stale-{replace}"));
        let book = project(&h).workbooks().next().unwrap().id;
        open(&mut h);
        click(&mut h, "Bold");
        assert!(!h.get_by_label("Apply").accesskit_node().is_disabled());
        if replace {
            let replacement = project(&h).clone();
            h.state_mut().doc.replace(replacement);
        } else {
            h.state_mut().doc.apply("Other edit", |p| p.workbook_mut(book).unwrap().name.push('x'));
        }
        let before_close = project(&h).clone();
        let revision = h.state().doc.revision();
        let generation = h.state().doc.generation();
        let undo = h.state().doc.undo_label().map(str::to_string);
        settle(&mut h);
        assert!(h.state().cell_format.is_none(), "external revision/replacement must discard the old draft");
        assert_eq!(project(&h), &before_close);
        assert_eq!(h.state().doc.revision(), revision);
        assert_eq!(h.state().doc.generation(), generation);
        assert_eq!(h.state().doc.undo_label().map(str::to_string), undo);
    }
}

#[test]
fn cell_lifetime_own_apply_refresh_control_keeps_two_steps_and_exact_captured_target() {
    let mut h = book("cell-lifetime-apply");
    let book = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).column_by_name("B").unwrap().id;
    let target = FormatTarget::Cells { columns: vec![b], rows: Some((1, Some(1))) };
    let before = project(&h).clone();
    open(&mut h);
    h.state_mut().books.get_mut(&book).unwrap().sel = Sel::Cells { anchor: (2, 2), end: (2, 2) };
    settle(&mut h);
    click(&mut h, "Use fill");
    click(&mut h, "Apply");
    let mut first = before.clone();
    first.workbook_mut(book).unwrap().sheets[0].apply_cell_format(
        target.clone(),
        CellFormat { fill: Some(argos_core::Color::rgb(255, 255, 153)), ..Default::default() },
    );
    assert_eq!(project(&h), &first);
    assert!(h.state().cell_format.is_some(), "own Apply must refresh its revision and remain usable");
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    click(&mut h, "Cell text color: RGB / HSL...");
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Cell text color: HTML").click();
    settle(&mut h);
    ctrl(&mut h, egui::Key::A);
    h.event(egui::Event::Text("#11aa33".into()));
    settle(&mut h);
    click(&mut h, "Use Cell text color");
    click(&mut h, "Apply");
    let mut second = first.clone();
    second.workbook_mut(book).unwrap().sheets[0].apply_cell_format(
        target,
        CellFormat { text_color: Some(argos_core::Color::rgb(17, 170, 51)), ..Default::default() },
    );
    assert_eq!(project(&h), &second);
    assert!(h.state().cell_format.is_some());
    assert!(h.get_by_label("Apply").accesskit_node().is_disabled());
    let revision = h.state().doc.revision();
    click(&mut h, "OK");
    assert!(h.state().cell_format.is_none());
    assert_eq!(project(&h), &second);
    assert_eq!(h.state().doc.revision(), revision);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &first);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn cell_lifetime_external_undo_and_redo_close_drafts_without_changing_restored_content_or_history() {
    for redo in [false, true] {
        let mut h = book(&format!("cell-lifetime-history-{redo}"));
        let book = project(&h).workbooks().next().unwrap().id;
        h.state_mut().doc.apply("Other edit", |p| p.workbook_mut(book).unwrap().name.push('x'));
        if redo {
            h.state_mut().doc.undo();
        }
        settle(&mut h);
        open(&mut h);
        click(&mut h, "Italic");
        if redo {
            h.state_mut().doc.redo();
        } else {
            h.state_mut().doc.undo();
        }
        let expected = project(&h).clone();
        let revision = h.state().doc.revision();
        let undo = h.state().doc.undo_label().map(str::to_string);
        let redo = h.state().doc.redo_label().map(str::to_string);
        settle(&mut h);
        assert!(h.state().cell_format.is_none());
        assert_eq!(project(&h), &expected);
        assert_eq!(h.state().doc.revision(), revision);
        assert_eq!(h.state().doc.undo_label().map(str::to_string), undo);
        assert_eq!(h.state().doc.redo_label().map(str::to_string), redo);
    }
}

#[test]
fn cell_lifetime_numeric_draft_after_own_apply_cannot_leak_across_an_external_edit() {
    let mut h = book("cell-lifetime-numeric");
    let book = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).column_by_name("B").unwrap().id;
    let before = project(&h).clone();
    open(&mut h);
    click(&mut h, "Use fill");
    click(&mut h, "Apply");
    let mut applied = before.clone();
    applied.workbook_mut(book).unwrap().sheets[0].apply_cell_format(
        FormatTarget::Cells { columns: vec![b], rows: Some((1, Some(1))) },
        CellFormat { fill: Some(argos_core::Color::rgb(255, 255, 153)), ..Default::default() },
    );
    assert_eq!(project(&h), &applied);
    click(&mut h, "Cell text color: RGB / HSL...");
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Cell text color: HTML").click();
    settle(&mut h);
    ctrl(&mut h, egui::Key::A);
    h.event(egui::Event::Text("#11aa33".into()));
    settle(&mut h);
    click(&mut h, "Use Cell text color");
    assert_eq!(project(&h), &applied);
    h.state_mut().doc.apply("Other edit", |p| p.workbook_mut(book).unwrap().name.push('x'));
    let expected = project(&h).clone();
    let revision = h.state().doc.revision();
    let png = argos_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap();
    settle(&mut h);
    assert!(h.state().cell_format.is_none());
    assert_eq!(project(&h), &expected);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(h.state().doc.undo_label(), Some("Other edit"));
    assert_eq!(argos_plot::sheet_image_bytes(sheet(&h), "png", 96.).unwrap(), png);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &applied);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

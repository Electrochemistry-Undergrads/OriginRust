//! The sheet tab's Duplicate Without Data and Sheet Name to Show (T90, workbook-model.md "Sheet tab
//! names").

use super::*;
use sheaf_core::sheet_tab::SheetLabel;

/// T310: a parameter row's title has Rename Parameter Row... and Delete Parameter Row.
#[test]
fn a_parameter_row_is_renamed_and_deleted_from_its_title() {
    let mut h = start(vec![data_file("param-row-edit")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    h.state_mut().doc.apply("Row", |p| {
        p.workbook_mut(book).unwrap().sheets[0].add_parameter_row("Dose").unwrap();
    });
    settle(&mut h);
    h.get_by_label("Parameter row Dose").click_secondary();
    settle(&mut h);
    click(&mut h, "Rename Parameter Row...");
    assert_eq!(h.state().param_row.as_ref().map(|p| p.2.as_str()), Some("Dose"), "the window starts on the name");
    h.state_mut().param_row.as_mut().unwrap().2 = "Amount".into();
    click(&mut h, "OK");
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].parameter_names(), ["Amount"]);
    assert_eq!(h.state().doc.undo_label(), Some("Rename parameter row"));
    h.get_by_label("Parameter row Amount").click_secondary();
    settle(&mut h);
    click(&mut h, "Delete Parameter Row");
    assert!(project(&h).workbook(book).unwrap().sheets[0].parameter_names().is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Delete parameter row"));
}

/// T309: the corner menu's Add User Parameter Row... adds an empty row to every column.
#[test]
fn a_user_parameter_row_can_be_added_from_the_corner_menu() {
    assert!(crate::menus::corner_menu(&sheaf_core::Worksheet::new("Sheet1")).iter().any(|e| matches!(e,
        crate::menus::Entry::Item(i) if i.label == "Add User Parameter Row..."
            && i.cmd == Some(crate::menus::Cmd::Sheet(SheetOp::AddParamRow)))));
    let mut h = start(vec![data_file("param-row")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::AddParamRow }, &ctx);
    settle(&mut h);
    assert!(h.query_by_label("Name of the row").is_some());
    h.state_mut().param_row.as_mut().unwrap().2 = "Dose".into();
    click(&mut h, "OK");
    assert!(h.state().param_row.is_none(), "the window closes");
    let sheet = project(&h).workbook(book).unwrap().sheets[0].clone();
    assert_eq!(sheet.parameter_names(), ["Dose"]);
    assert!(h.query_by_label("Dose").is_some() || h.query_all_by_value("Dose").next().is_some(), "the row shows");
    assert_eq!(h.state().doc.undo_label(), Some("Add parameter row"));
    // A taken name keeps the window open and changes nothing.
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::AddParamRow }, &ctx);
    settle(&mut h);
    h.state_mut().param_row.as_mut().unwrap().2 = "dose".into();
    click(&mut h, "OK");
    assert!(h.state().param_row.is_some());
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].parameter_names(), ["Dose"]);
}

/// T306: dragging a sheet tab onto another tab moves the sheet there, in one undo step.
#[test]
fn dragging_a_sheet_tab_onto_another_moves_the_sheet() {
    let mut h = start(vec![data_file("sheet-drag")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    for _ in 0..2 {
        h.state_mut().apply(Action::Sheet { book, op: SheetOp::Add }, &ctx);
    }
    settle(&mut h);
    let names = |h: &Harness<'static, SheafApp>| -> Vec<String> {
        project(h).workbook(book).unwrap().sheets.iter().map(|s| s.name.clone()).collect()
    };
    let before = names(&h);
    assert_eq!(before.len(), 3);
    let from = h.get_by_label(&before[0]).rect().center();
    let to = h.get_by_label(&before[2]).rect().center();
    pause(&mut h);
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    for k in 1..=8 {
        let t = k as f32 / 8.0;
        h.event(egui::Event::PointerMoved(from + (to - from) * t));
        h.step();
    }
    h.event(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    settle(&mut h);
    let after = names(&h);
    assert_eq!(
        after,
        [before[1].clone(), before[2].clone(), before[0].clone()],
        "the first sheet went to the third place"
    );
    assert_eq!(project(&h).workbook(book).unwrap().active_sheet, 2, "the moved sheet is active");
    assert_eq!(h.state().doc.undo_label(), Some("Move worksheet"));
}

/// T277: the sheet tab's Activate This Sheet in All Books in Folder.
#[test]
fn a_sheet_becomes_active_in_the_other_books_of_the_folder() {
    let mut h = start(vec![data_file("sheet-tab")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let mut others = Vec::new();
    h.state_mut().doc.apply("Books", |p| {
        for name in ["Book2", "Book3"] {
            let b = p.add_workbook(name);
            p.workbook_mut(b).unwrap().sheets.push(sheaf_core::Worksheet::new(if name == "Book2" {
                "Fit"
            } else {
                "Other"
            }));
            others.push(b);
        }
        let wb = p.workbook_mut(book).unwrap();
        wb.sheets.push(sheaf_core::Worksheet::new("Fit"));
        wb.active_sheet = 1;
    });
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::ActivateInFolder }, &ctx);
    settle(&mut h);
    let p = project(&h);
    assert_eq!(p.workbook(others[0]).unwrap().active_sheet, 1, "Book2's Fit sheet is active");
    assert_eq!(p.workbook(others[1]).unwrap().active_sheet, 0, "Book3 has no Fit sheet");
    let entries = crate::menus::sheet_tab_menu(&p.workbook(book).unwrap().sheets[1]);
    assert!(entries.iter().any(|e| matches!(e, crate::menus::Entry::Item(i)
        if i.label == "Activate This Sheet in All Books in Folder"
            && i.cmd == Some(crate::menus::Cmd::Sheet(SheetOp::ActivateInFolder)))));
}

#[test]
fn duplicate_without_data_and_the_long_name_on_the_tab() {
    let mut h = start(vec![data_file("sheet-tab")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    h.state_mut().doc.apply("Long name", |p| p.workbook_mut(book).unwrap().sheets[0].long_name = "Scan".into());
    let ctx = h.ctx.clone();
    // Long Name: the tab shows the long name, one undo step.
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::ShowName(SheetLabel::Long) }, &ctx);
    settle(&mut h);
    assert!(h.query_by_label("Scan").is_some(), "the tab shows the long name");
    assert_eq!(h.state().doc.undo_label(), Some("Sheet name to show"));
    // Duplicate Without Data: a new last sheet with the columns and no values, active.
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::DuplicateWithoutData }, &ctx);
    settle(&mut h);
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets.len(), 2);
    assert_eq!(b.active_sheet, 1);
    let copy = &b.sheets[1];
    assert_eq!((copy.name.as_str(), copy.long_name.as_str()), ("Sheet1", "Scan 1"), "the first free SheetN");
    assert_eq!(copy.columns.len(), b.sheets[0].columns.len());
    assert!(copy.columns.iter().all(|c| c.data.is_empty()));
    assert_eq!(h.state().doc.undo_label(), Some("Duplicate sheet without data"));
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), 1);
}

/// T586: the sheet tab's Mirror Sheet adds a sheet that follows the source; Column Properties
/// shows the relationship both ways and Stop Mirroring ends it.
#[test]
fn mirror_sheet_follows_and_column_properties_shows_the_relationship() {
    let mut h = start(vec![data_file("mirror-sheet")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let entries = crate::menus::sheet_tab_menu(&project(&h).workbook(book).unwrap().sheets[0]);
    assert!(entries.iter().any(|e| matches!(e, crate::menus::Entry::Item(i)
        if i.label == "Mirror Sheet" && i.cmd == Some(crate::menus::Cmd::Sheet(SheetOp::Mirror)))));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Sheet { book, op: SheetOp::Mirror }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Mirror sheet"));
    let b = project(&h).workbook(book).unwrap();
    assert_eq!((b.sheets.len(), b.active_sheet), (2, 1));
    let source = b.sheets[0].columns[1].id;
    let mirror = b.sheets[1].columns[1].id;
    let mirror_sheet = b.sheets[1].name.clone();
    assert!(mirror_sheet.ends_with("_Mirror"));
    assert_eq!(project(&h).mirror_source(mirror), Some(source));
    let (src_line, mirrors) = crate::dialogs::column_props::mirror_lines(project(&h), mirror);
    assert_eq!(src_line, project(&h).column_place(source).map(|p| (source, p)));
    assert!(mirrors.is_empty());
    let (none, by) = crate::dialogs::column_props::mirror_lines(project(&h), source);
    assert_eq!((none, by), (None, vec![(mirror, project(&h).column_place(mirror).unwrap())]));
    // Column Properties of the mirror shows its source; Stop Mirroring ends the relationship.
    h.state_mut().apply(Action::ColumnProperties(mirror), &ctx);
    settle(&mut h);
    let place = project(&h).column_place(source).unwrap();
    assert!(h.query_by_label(&format!("Mirror of {place}")).is_some(), "the window names the source");
    // T615: Go To Source shows the source column's sheet; the window stays on the mirror.
    click(&mut h, "Go To Source");
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().active_sheet, 0, "the source sheet is shown");
    assert!(h.state().column_props.is_some());
    click(&mut h, "Stop Mirroring");
    settle(&mut h);
    assert_eq!(project(&h).mirror_source(mirror), None);
    assert_eq!(h.state().doc.undo_label(), Some("Stop mirroring"));
    assert!(h.query_by_label(&format!("Mirror of {place}")).is_none());
}

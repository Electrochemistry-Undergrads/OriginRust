//! Worksheet > Append Worksheet (T846) in the window, with clicks: the chosen sheets and their order, the options
//! that do not apply are grey, a refusal is shown and the window stays, and the new sheet is shown.
use super::*;
use argos_core::{ColumnData, Designation, Worksheet};
use egui_kittest::kittest::By;

/// Adds Sheet2 (A = 100, 200 and B = 7, 8) to the first workbook, as an edit. The setup is not what the tests check.
fn add_second_sheet(h: &mut Harness<'static, ArgosApp>) -> WindowId {
    let book = project(h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Add sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.push(Worksheet::new("Sheet2"));
        p.add_column(book, 1, Designation::Y, ColumnData::numeric(vec![100.0, 200.0])).unwrap();
        p.add_column(book, 1, Designation::Y, ColumnData::numeric(vec![7.0, 8.0])).unwrap();
    });
    book
}

fn open_window(h: &mut Harness<'static, ArgosApp>, book: WindowId) {
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::AppendSheets { book }, &ctx);
    settle(h);
    assert!(h.state().append.is_some(), "the window is open");
}

#[test]
fn the_chosen_sheets_move_and_by_row_appends_them_in_that_order() {
    let mut h = start(vec![data_file("append-order")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    // The window starts with both sheets of the workbook; Sheet2 goes first.
    click(&mut h, "2. Book1: Sheet2");
    click(&mut h, "Move Up");
    click(&mut h, "Row");
    click(&mut h, "OK");
    assert!(h.state().append.is_none(), "OK closes the window");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 3);
    assert_eq!(b.active_sheet, 2, "the new sheet is shown");
    let made = &b.sheets[2];
    assert_eq!(made.name, "Append1");
    // Sheet2 has two rows and comes first; Sheet1 (t, up, down) has four rows below it.
    assert_eq!(made.columns[0].numeric().unwrap(), [100.0, 200.0, 1.0, 2.0, 3.0, 4.0]);
    assert_eq!(made.columns[1].numeric().unwrap(), [7.0, 8.0, 2.5, 4.5, 6.5, 8.5]);
    let source = made.columns.last().unwrap();
    assert_eq!(source.data.text_cell(0), Some("Sheet2"));
    // The CSV import names its sheet after the file.
    assert_eq!(source.data.text_cell(2), Some("sample"));
    assert_eq!(h.state().doc.undo_label(), Some("Append Worksheet"));
}

#[test]
fn one_sheet_is_refused_in_the_window_and_the_window_stays() {
    let mut h = start(vec![data_file("append-one")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    click(&mut h, "2. Book1: Sheet2");
    click(&mut h, "Remove");
    click(&mut h, "OK");
    assert!(h.state().append.is_some(), "the window stays open");
    assert!(has_label(&h, "Append needs at least two sheets."), "the refusal is shown in the window");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 2, "nothing was added");
    assert_eq!(h.state().doc.undo_label(), Some("Add sheet"), "no undo step was made");
}

#[test]
fn options_that_do_not_apply_are_grey_and_end_of_each_column_drops_the_identifier() {
    let mut h = start(vec![data_file("append-grey")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    assert!(is_disabled(&h, "Match columns by name"), "by column the columns are not merged");
    assert!(!is_disabled(&h, "Common columns only"));
    click(&mut h, "Row");
    assert!(!is_disabled(&h, "Match columns by name"));
    click(&mut h, "End of each column");
    assert!(is_disabled(&h, "Common columns only"), "End of each column excludes Common columns only");
    assert!(is_disabled(&h, "Identifier before data"), "and it allows no identifier");
    click(&mut h, "OK");
    assert!(h.state().append.is_none());
    let made = &project(&h).workbooks().next().unwrap().sheets[2];
    // Without an identifier: A, B and C only. Sheet1 is first here (no Move Up), and each column's data
    // follows the same column of the sheet before.
    assert_eq!(made.columns.len(), 3);
    assert_eq!(made.columns[0].numeric().unwrap(), [1.0, 2.0, 3.0, 4.0, 100.0, 200.0]);
    assert_eq!(made.columns[2].numeric().unwrap(), [30.5, 20.5, 10.5, 0.5]);
}

/// Opens the identifier list (a combo box shows its current choice as its value).
fn combo(h: &mut Harness<'static, ArgosApp>, value: &str) {
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(value)).click();
    settle(h);
}

#[test]
fn the_menu_entry_opens_the_window_with_the_sheets_of_the_workbook() {
    let mut h = start(vec![data_file("append-menu")]);
    add_second_sheet(&mut h);
    click(&mut h, "Title Book1 - sample.csv");
    menu(&mut h, "Worksheet", "Append Worksheet...");
    assert!(h.state().append.is_some(), "the menu entry opens the window");
    assert!(has_label(&h, "2. Book1: Sheet2"), "both sheets of the workbook start chosen");
}

#[test]
fn a_chosen_sheet_keeps_its_place_when_sheets_are_inserted_in_front() {
    let mut h = start(vec![data_file("append-moved")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    h.state_mut().doc.apply("Insert sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.insert(0, Worksheet::new("Intro"));
    });
    settle(&mut h);
    assert!(has_label(&h, "1. Book1: sample") && has_label(&h, "2. Book1: Sheet2"), "the names are followed");
    click(&mut h, "OK");
    assert!(h.state().append.is_none());
    let b = project(&h).workbooks().next().unwrap();
    let made = b.sheets.last().unwrap();
    assert_eq!(made.columns[0].params["Source"], "sample", "the source is the sheet by its name, not Intro");
    // The sample has three columns (t, up, down): Sheet2's first column is the fourth.
    assert_eq!(made.columns[3].params["Source"], "Sheet2");
}

#[test]
fn the_sheet_picked_on_the_left_stays_picked_when_a_sheet_is_inserted_in_front() {
    let mut h = start(vec![data_file("append-left-pick")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    click(&mut h, "Book1: Sheet2");
    h.state_mut().doc.apply("Insert sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.insert(0, Worksheet::new("Intro"));
    });
    settle(&mut h);
    click(&mut h, "Add");
    assert!(has_label(&h, "3. Book1: Sheet2"), "the picked sheet is added, not the one now in its place");
}

#[test]
fn a_chosen_sheet_that_is_deleted_leaves_the_list_and_clears_the_picks() {
    let mut h = start(vec![data_file("append-deleted")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    click(&mut h, "2. Book1: Sheet2");
    h.state_mut().doc.apply("Delete sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.remove(1);
    });
    settle(&mut h);
    assert!(!has_label(&h, "2. Book1: Sheet2"), "the deleted sheet is gone from the list");
    assert!(has_label(&h, "1. Book1: sample"));
    assert!(is_disabled(&h, "Remove"), "the pick was cleared");
    click(&mut h, "OK");
    assert!(h.state().append.is_some(), "one sheet is left: the window stays");
    assert!(has_label(&h, "Append needs at least two sheets."));
}

#[test]
fn a_renamed_chosen_sheet_keeps_its_place_in_the_list() {
    let mut h = start(vec![data_file("append-renamed")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    h.state_mut().doc.apply("Rename sheet", |p| {
        p.workbook_mut(book).unwrap().sheets[1].name = "Renamed".into();
    });
    settle(&mut h);
    assert!(has_label(&h, "2. Book1: Renamed"), "the same position, the new name");
    assert!(!has_label(&h, "2. Book1: Sheet2"));
}

#[test]
fn the_index_is_checked_only_for_the_index_identifier() {
    let mut h = start(vec![data_file("append-index")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    combo(&mut h, "Sheet Name");
    click(&mut h, "Index");
    h.state_mut().append.as_mut().unwrap().index = "abc".into();
    settle(&mut h);
    assert!(has_label_containing(&h, "The index must be two numbers"), "red line with the index");
    click(&mut h, "OK");
    assert!(h.state().append.is_some(), "a bad index keeps the window open");
    combo(&mut h, "Index");
    click(&mut h, "Sheet Name");
    assert!(!has_label_containing(&h, "The index must be two numbers"), "the text is not read for Sheet Name");
    click(&mut h, "OK");
    assert!(h.state().append.is_none(), "and OK works");
}

#[test]
fn match_names_is_not_sent_by_column() {
    let mut h = start(vec![data_file("append-match")]);
    let book = add_second_sheet(&mut h);
    open_window(&mut h, book);
    click(&mut h, "Row");
    click(&mut h, "Match columns by name");
    click(&mut h, "Column");
    assert!(is_disabled(&h, "Match columns by name"), "greyed by column");
    click(&mut h, "OK");
    assert!(h.state().append.is_none());
    assert!(
        !h.state().status.contains("no effect"),
        "no note: match names is not sent By Column: {}",
        h.state().status
    );
}

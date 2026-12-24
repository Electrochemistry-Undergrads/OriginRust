//! Worksheet > Convert to Matrix > Expand (T818).

use super::*;
use egui::accesskit::Role;

const MENU: [&str; 3] = ["Worksheet", "Convert to Matrix", "Expand..."];
const FACTOR: &str = "Expand for Every Row/Col";

/// Types a new number into the window's box.
fn set_factor(h: &mut Harness<'static, ArgosApp>, text: &str) {
    h.get_by_role_and_label(Role::TextInput, FACTOR).click();
    settle(h);
    key_with(h, egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    settle(h);
}

fn choose_columns(h: &mut Harness<'static, ArgosApp>) {
    h.get_by_role_and_label(Role::RadioButton, "Column").click();
    settle(h);
}

fn shows(h: &Harness<'static, ArgosApp>, text: &str) -> bool {
    h.query_all_by_role(Role::Label).any(|n| n.accesskit_node().value().is_some_and(|v| v.contains(text)))
}

fn matrices(h: &Harness<'static, ArgosApp>) -> Vec<argos_core::MatrixSheet> {
    project(h).matrix_books().map(|b| b.sheets[0].clone()).collect()
}

#[test]
fn the_menu_opens_the_window_and_ok_joins_the_rows_of_the_whole_sheet() {
    let mut h = start(vec![data_file("expand-rows")]);
    show_window(&mut h, "Book1 - sample.csv");
    let before = project(&h).clone();
    menu_path(&mut h, &MENU);
    // The documented defaults: 1, by rows. That is Direct's size.
    assert_eq!(h.get_by_role_and_label(Role::TextInput, FACTOR).accesskit_node().value().as_deref(), Some("1"));
    assert!(shows(&h, "the whole sheet, 3 columns") && shows(&h, "4 rows x 3 columns"));

    // Refused factors say why, make nothing and leave the window open.
    for bad in ["0", "-1", "2.5", "abc"] {
        set_factor(&mut h, bad);
        assert!(shows(&h, "a whole number of at least 1"), "{bad}");
        click(&mut h, "OK");
        assert!(h.state().expand_to_matrix.is_some() && project(&h) == &before, "{bad}");
    }
    set_factor(&mut h, "100000000");
    assert!(shows(&h, "is too large"));

    set_factor(&mut h, "3");
    assert!(shows(&h, "2 rows x 9 columns; the last row gets 1 of 3 worksheet rows"));
    click(&mut h, "OK");
    assert!(h.state().expand_to_matrix.is_none(), "OK closes the window");
    let m = matrices(&h).pop().expect("a matrix book");
    assert_eq!((m.rows, m.cols, m.x_from, m.x_to, m.y_from, m.y_to), (2, 9, 1.0, 9.0, 1.0, 2.0));
    assert_eq!(&m.values()[..12], [1.0, 2.5, 30.5, 2.0, 4.5, 20.5, 3.0, 6.5, 10.5, 4.0, 8.5, 0.5]);
    assert!(m.values()[12..].iter().all(|v| v.is_nan()));
    assert!(h.state().status.contains("the last matrix row got only 1 of 3 worksheet rows"), "{}", h.state().status);
    assert_eq!(h.state().doc.undo_label(), Some("Convert to Matrix"));
    h.state_mut().doc.undo();
    assert_eq!(project(&h), &before, "one undo step");
}

#[test]
fn selected_columns_are_joined_in_sheet_order_and_cancel_makes_nothing() {
    let mut h = start(vec![data_file("expand-columns")]);
    show_window(&mut h, "Book1 - sample.csv");
    // C is clicked first, B second.
    click_text(&mut h, "C(Y1)");
    click_text_with(&mut h, "B(Y1)", egui::Modifiers::COMMAND);
    settle(&mut h);
    let before = project(&h).clone();
    menu_path(&mut h, &MENU);
    assert!(shows(&h, "columns B, C"));
    click(&mut h, "Cancel");
    assert!(h.state().expand_to_matrix.is_none() && project(&h) == &before);

    menu_path(&mut h, &MENU);
    set_factor(&mut h, "2");
    choose_columns(&mut h);
    assert!(shows(&h, "8 rows x 1 columns"));
    click(&mut h, "OK");
    let m = matrices(&h).pop().expect("a matrix book");
    assert_eq!((m.rows, m.cols), (8, 1));
    assert_eq!(m.values(), [2.5, 4.5, 6.5, 8.5, 30.5, 20.5, 10.5, 0.5], "C under B");
    assert_eq!(h.state().status, "Converted to a matrix", "nothing was left out");
}

#[test]
fn a_factor_of_one_is_direct_and_the_misread_entry_is_gone() {
    let mut h = start(vec![data_file("expand-direct")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Worksheet", "Convert to Matrix"]);
    assert!(h.query_by_label("Extract").is_none() && h.query_by_label("Expand...").is_some());
    menu_path(&mut h, &["Direct"]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &MENU);
    click(&mut h, "OK");
    let made = matrices(&h);
    assert_eq!(made.len(), 2);
    assert_eq!(made[0].data, made[1].data);
    assert_eq!((made[0].rows, made[0].cols), (made[1].rows, made[1].cols));
}

/// Changes the document behind the open window.
fn change(h: &mut Harness<'static, ArgosApp>, f: impl FnOnce(&mut argos_core::Workbook)) {
    let book = project(h).workbooks().next().expect("a workbook").id;
    assert!(h.state_mut().doc.apply("Test change", |p| p.workbook_mut(book).map(f).is_some()));
    settle(h);
}

#[test]
fn a_selected_column_that_disappears_is_left_out_of_the_conversion() {
    let mut h = start(vec![data_file("expand-gone")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    click_text_with(&mut h, "C(Y1)", egui::Modifiers::COMMAND);
    settle(&mut h);
    menu_path(&mut h, &MENU);
    assert!(shows(&h, "columns B, C"));
    change(&mut h, |b| drop(b.sheets[0].columns.remove(2)));
    assert!(shows(&h, "column B") && shows(&h, "4 rows x 1 columns"));
    click(&mut h, "OK");
    assert!(h.state().expand_to_matrix.is_none(), "OK does what the window shows");
    assert_eq!(matrices(&h).pop().expect("a matrix book").values(), [2.5, 4.5, 6.5, 8.5]);

    // With none left nothing is converted, and never the whole sheet instead.
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    settle(&mut h);
    menu_path(&mut h, &MENU);
    change(&mut h, |b| drop(b.sheets[0].columns.remove(1)));
    assert!(shows(&h, "the selected columns no longer exist"));
    click(&mut h, "OK");
    assert!(h.state().expand_to_matrix.is_some() && shows(&h, "there are no columns to convert"));
    assert_eq!(matrices(&h).len(), 1);
}

#[test]
fn the_window_stays_with_its_sheet_when_the_sheets_change_places() {
    let mut h = start(vec![data_file("expand-moved")]);
    let book = project(&h).workbooks().next().expect("a workbook").id;
    h.state_mut().doc.apply("Second sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.push(argos_core::Worksheet::new("Other"));
        let data = argos_core::column::ColumnData::numeric(vec![7.0; 4]);
        p.add_column(book, 1, argos_core::column::Designation::Y, data).is_ok()
    });
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &MENU);
    let first = format!("{}: the whole sheet, 3 columns", project(&h).workbook(book).unwrap().sheets[0].name);
    assert!(shows(&h, &first));

    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::MoveSheet { book, from: 1, to: 0 }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].name, "Other");
    assert!(shows(&h, &first), "still the sheet it was opened for");
    click(&mut h, "OK");
    let m = matrices(&h).pop().expect("a matrix book");
    assert_eq!((m.rows, m.cols, m.value(0, 1)), (4, 3, 2.5));

    // The sheet itself is gone: there is nothing left to ask about.
    change(&mut h, |b| b.active_sheet = 1);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &MENU);
    assert!(shows(&h, &first));
    change(&mut h, |b| {
        b.sheets.remove(1);
        b.active_sheet = 0;
    });
    assert!(h.state().expand_to_matrix.is_none(), "it does not go over to another sheet");
}

const SLOW: &str = "this many columns is slow to draw";
const LEFT_OUT: &str = "after empty rows and columns are left out";

#[test]
fn the_window_tells_the_size_without_empty_cells() {
    let mut h = start(vec![data_file("expand-size")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "B(Y1)");
    click_text_with(&mut h, "C(Y1)", egui::Modifiers::COMMAND);
    settle(&mut h);
    menu_path(&mut h, &MENU);
    assert!(!shows(&h, LEFT_OUT) && shows(&h, "so the matrix can be smaller"));
    // 4 rows: 6,000 columns are announced, but only 8 can hold a number, so the window is not slow.
    set_factor(&mut h, "3000");
    assert!(shows(&h, "1 rows x 6000 columns, at most 1 x 8 after empty rows") && !shows(&h, SLOW));
    set_factor(&mut h, "5");
    choose_columns(&mut h);
    assert!(shows(&h, "20 rows x 1 columns, at most 8 x 1 after empty rows and columns are left out; the last column"));
    click(&mut h, "OK");
    let m = matrices(&h).pop().expect("a matrix book");
    assert_eq!((m.rows, m.cols), (8, 1), "the size that was announced");
}

#[test]
fn the_window_warns_of_a_slow_matrix_window() {
    let path = data_file("expand-tall").with_file_name("tall.csv");
    let rows: String = (0..701).map(|r| format!("{r},1,2\n")).collect();
    std::fs::write(&path, format!("a,b,c\n{rows}")).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - tall.csv");
    menu_path(&mut h, &MENU);
    set_factor(&mut h, "600");
    assert!(shows(&h, "2 rows x 1800 columns") && !shows(&h, SLOW));
    set_factor(&mut h, "700");
    assert!(shows(&h, "2 rows x 2100 columns") && shows(&h, SLOW) && !shows(&h, LEFT_OUT));
    choose_columns(&mut h);
    assert!(!shows(&h, SLOW), "many rows are no trouble");
}

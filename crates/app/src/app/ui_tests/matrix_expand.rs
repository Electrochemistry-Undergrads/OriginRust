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

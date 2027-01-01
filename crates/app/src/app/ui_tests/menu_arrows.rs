//! Arrow keys and Enter in the open menus of the bar (T844): Down and Up move a highlight over the
//! enabled entries, Enter runs the highlighted one, Right and Left open and close submenus or go
//! to the next and previous menu. The keys are real key presses; the entries counted are the ones
//! the menu table lists, and the menu shows which of them are greyed.
use super::menu_letters::{alt_letter, designations, editing_text, letter_at, press};
use super::*;
use crate::menus::{Entry, WindowKind, bar, plain};
use argos_core::Designation;

/// Down or Up, once.
fn arrow(h: &mut Harness<'static, ArgosApp>, key: egui::Key) {
    press(h, egui::Modifiers::NONE, key, None);
}

/// The enabled entries before the entry with this label, found in the open menu. From no highlight
/// the first Down highlights the first of them, so the entry takes one press more than this.
fn downs_to(h: &Harness<'static, ArgosApp>, kind: WindowKind, parent: &[&str], label: &str) -> usize {
    let mut enabled_before = 0;
    for entry in super::menu_letters::entries_at(kind, parent) {
        let name = match entry {
            Entry::Item(i) => plain(&i.label),
            Entry::Submenu(s) => plain(&s.label),
            _ => continue,
        };
        if name == label {
            return enabled_before;
        }
        if !menu_entry(h, &name).accesskit_node().is_disabled() {
            enabled_before += 1;
        }
    }
    panic!("no entry {label} in {parent:?}");
}

/// Down presses that highlight the entry from no highlight in its menu.
fn downs_from_none(h: &Harness<'static, ArgosApp>, kind: WindowKind, parent: &[&str], label: &str) -> usize {
    downs_to(h, kind, parent, label) + 1
}

fn column_b(h: &Harness<'static, ArgosApp>) -> Vec<f64> {
    column(h, "B").to_vec()
}

#[test]
fn down_and_enter_run_undo_once_and_close_the_menu() {
    let mut h = start(vec![data_file("arrow_undo")]);
    show_window(&mut h, "Book1 - sample.csv");
    edit_cell(&mut h, "B", 0, "7.25");
    edit_cell(&mut h, "B", 1, "9");
    assert_eq!(column_b(&h), [7.25, 9.0, 6.5, 8.5]);
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit"]));
    for _ in 0..downs_from_none(&h, WindowKind::Workbook, &["Edit"], "Undo") {
        arrow(&mut h, egui::Key::ArrowDown);
    }
    arrow(&mut h, egui::Key::Enter);
    assert_eq!(column_b(&h), [7.25, 4.5, 6.5, 8.5], "the last change is undone, and once only");
    assert_eq!(h.state().doc.undo_label(), Some("Edit cell"), "the earlier change is still there");
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu is closed");
}

#[test]
fn right_opens_a_submenu_and_down_and_enter_choose_its_entry() {
    let mut h = start(vec![data_file("arrow_set_as")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    let before = designations(&h);
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    for _ in 0..downs_from_none(&h, WindowKind::Workbook, &["Column"], "Set As") {
        arrow(&mut h, egui::Key::ArrowDown);
    }
    arrow(&mut h, egui::Key::ArrowRight);
    assert!(has_label(&h, "Z"), "Right opens the Set As submenu");
    // Right highlights the first entry of the submenu, so Z takes Down presses from there.
    for _ in 0..downs_to(&h, WindowKind::Workbook, &["Column", "Set As"], "Z") {
        arrow(&mut h, egui::Key::ArrowDown);
    }
    arrow(&mut h, egui::Key::Enter);
    let after = designations(&h);
    let changed: Vec<usize> = (0..after.len()).filter(|&i| after[i] != before[i]).collect();
    assert_eq!(changed.len(), 1, "one column changes: {changed:?}");
    assert_eq!(after[changed[0]], Designation::Z);
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu is closed");
}

#[test]
fn up_first_takes_the_last_enabled_entry() {
    let mut h = start(vec![data_file("arrow_up")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    for _ in 0..downs_from_none(&h, WindowKind::Workbook, &["Column"], "Set As") {
        arrow(&mut h, egui::Key::ArrowDown);
    }
    arrow(&mut h, egui::Key::ArrowRight);
    // The first Up with no highlight in the submenu takes its last entry: Subject.
    arrow(&mut h, egui::Key::ArrowUp);
    arrow(&mut h, egui::Key::Enter);
    let designation = designations(&h)[2];
    assert_eq!(designation, Designation::Subject, "the last entry of Set As ran");
}

#[test]
fn left_in_a_submenu_closes_it_and_the_parent_menu_stays_open() {
    let mut h = start(vec![data_file("arrow_left_sub")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    for _ in 0..downs_from_none(&h, WindowKind::Workbook, &["Column"], "Set As") {
        arrow(&mut h, egui::Key::ArrowDown);
    }
    arrow(&mut h, egui::Key::ArrowRight);
    assert!(has_label(&h, "Z"), "the submenu is open");
    arrow(&mut h, egui::Key::ArrowLeft);
    assert!(!has_label(&h, "Z"), "Left closes the submenu");
    assert!(has_label(&h, "Set as Categorical"), "the Column menu stays open");
    assert!(egui::Popup::is_any_open(&h.ctx), "the menu is open");
}

#[test]
fn right_with_no_highlight_goes_to_the_next_menu_and_left_in_the_first_goes_to_the_last() {
    let mut h = start(vec![data_file("arrow_bar")]);
    show_window(&mut h, "Book1 - sample.csv");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["File"]));
    let first_of_edit = plain(
        &bar(WindowKind::Workbook)[1]
            .entries
            .iter()
            .find_map(|e| match e {
                Entry::Item(i) => Some(i.label.clone()),
                _ => None,
            })
            .expect("Edit has an item"),
    );
    arrow(&mut h, egui::Key::ArrowRight);
    assert!(has_label_containing(&h, &first_of_edit), "Right opens the Edit menu after File");
    let last = bar(WindowKind::Workbook).len() - 1;
    let first_of_last = plain(
        &bar(WindowKind::Workbook)[last]
            .entries
            .iter()
            .find_map(|e| match e {
                Entry::Item(i) => Some(i.label.clone()),
                _ => None,
            })
            .expect("the last menu has an item"),
    );
    // Left from Edit goes to File, and from File round to the last menu.
    arrow(&mut h, egui::Key::ArrowLeft);
    arrow(&mut h, egui::Key::ArrowLeft);
    assert!(has_label_containing(&h, &first_of_last), "Left in the first menu opens the last one");
}

#[test]
fn arrows_in_an_open_menu_do_not_move_the_selected_cell_and_enter_does_not_edit() {
    let mut h = start(vec![data_file("arrow_cell")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    let selected = book_ui(&h).sel.clone();
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit"]));
    arrow(&mut h, egui::Key::ArrowDown);
    arrow(&mut h, egui::Key::ArrowDown);
    assert_eq!(book_ui(&h).sel, selected, "the arrows go to the menu, not to the cells");
    arrow(&mut h, egui::Key::Enter);
    assert_eq!(editing_text(&h), None, "Enter does not start editing the cell");
    assert!(!egui::Popup::is_any_open(&h.ctx), "Enter ran the highlighted entry and closed the menu");
}

#[test]
fn after_escape_the_arrows_move_the_cell_again() {
    let mut h = start(vec![data_file("arrow_escape")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "4.5");
    let selected = book_ui(&h).sel.clone();
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Edit"]));
    arrow(&mut h, egui::Key::ArrowDown);
    press(&mut h, egui::Modifiers::NONE, egui::Key::Escape, None);
    assert!(!egui::Popup::is_any_open(&h.ctx), "Escape closes the menu");
    assert_eq!(book_ui(&h).sel, selected, "the cell is still selected");
    arrow(&mut h, egui::Key::ArrowDown);
    assert_ne!(book_ui(&h).sel, selected, "with no menu open the Down key moves the cell");
}

#[test]
fn a_right_click_menu_does_not_react_to_the_arrows_or_enter() {
    let mut h = start(vec![data_file("arrow_context")]);
    show_window(&mut h, "Book1 - sample.csv");
    right_click_text(&mut h, "C(Y1)");
    menu_path(&mut h, &["Set As"]);
    assert!(has_label(&h, "Z"), "the Set As submenu of the right-click menu is open");
    let before = designations(&h);
    arrow(&mut h, egui::Key::ArrowDown);
    arrow(&mut h, egui::Key::Enter);
    assert_eq!(designations(&h), before, "the arrows and Enter choose nothing in a right-click menu");
    assert!(has_label(&h, "Z"), "the right-click menu stays open");
}

/// Left while the pointer rests on the Set As entry closes its submenu, and the entry does not open
/// it again by hover on the next frames. Moving the pointer gives the hover back (T844).
#[test]
fn left_with_the_pointer_on_the_submenu_entry_keeps_it_closed() {
    let mut h = start(vec![data_file("arrow_left_hover")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    menu_entry(&h, "Set As").hover();
    settle(&mut h);
    assert!(has_label(&h, "Z"), "the pointer on Set As opens its submenu");
    arrow(&mut h, egui::Key::ArrowLeft);
    settle(&mut h);
    assert!(!has_label(&h, "Z"), "Left closes the submenu");
    assert!(has_label(&h, "Set as Categorical"), "the Column menu stays open");
    settle(&mut h);
    assert!(!has_label(&h, "Z"), "the pointer resting on the entry does not reopen the submenu");
    assert!(has_label(&h, "Set as Categorical"), "the Column menu is still open");
}

/// The Column menu with the pointer resting on Set As, whose submenu the pointer opened and Left closed.
fn left_under_a_resting_pointer(name: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(name)]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    menu_entry(&h, "Set As").hover();
    settle(&mut h);
    assert!(has_label(&h, "Z"), "the pointer on Set As opens its submenu");
    arrow(&mut h, egui::Key::ArrowLeft);
    assert!(!has_label(&h, "Z"), "Left closes the submenu");
    h
}

/// The menu still gets Down and Enter after that Left, and the worksheet behind it does not (T844).
#[test]
fn down_and_enter_work_after_left_under_a_resting_pointer() {
    let mut h = left_under_a_resting_pointer("arrow_hold_enter");
    let selected = book_ui(&h).sel.clone();
    // Set As stays highlighted, so one Down is on the entry after it: Set as Categorical.
    arrow(&mut h, egui::Key::ArrowDown);
    assert_eq!(book_ui(&h).sel, selected, "Down goes to the menu, not to the cells");
    assert!(has_label(&h, "Set as Categorical"), "the Column menu stays open");
    arrow(&mut h, egui::Key::Enter);
    assert!(!egui::Popup::is_any_open(&h.ctx), "Enter ran the entry and closed the menu");
    let sheet = project(&h).workbooks().next().unwrap().sheet();
    let set: Vec<bool> = sheet.columns.iter().map(|c| c.categorical).collect();
    assert!(set[2] && !set[0] && !set[1], "column C, and no other, is categorical: {set:?}");
    assert_eq!(book_ui(&h).sel, selected);
    assert_eq!(editing_text(&h), None, "no cell is being edited");
}

/// A second Left goes to the menu before Column, and a letter runs an entry (T844).
#[test]
fn left_and_letters_work_after_left_under_a_resting_pointer() {
    let mut h = left_under_a_resting_pointer("arrow_hold_left");
    arrow(&mut h, egui::Key::ArrowLeft);
    assert!(!has_label(&h, "Set as Categorical"), "the second Left leaves the Column menu");
    assert!(egui::Popup::is_any_open(&h.ctx), "for the menu before it");

    let mut h = left_under_a_resting_pointer("arrow_hold_letter");
    super::menu_letters::type_letter(&mut h, letter_at(WindowKind::Workbook, &["Column", "Set As"]));
    settle(&mut h);
    assert!(has_label(&h, "Z"), "the letter of Set As opens its submenu again");
    assert_eq!(editing_text(&h), None, "the letter is not typed into a cell");
}

/// With the pointer still on Set As, Right opens another submenu, which stays open; Left closes that
/// one too, and Set As does not open by hover in its place until the pointer moves (T844).
#[test]
fn another_submenu_opens_and_closes_by_key_under_a_resting_pointer() {
    let mut h = left_under_a_resting_pointer("arrow_hold_other");
    let menu = ["Column"];
    let downs = downs_to(&h, WindowKind::Workbook, &menu, "Fill Column With")
        - downs_to(&h, WindowKind::Workbook, &menu, "Set As");
    for _ in 0..downs {
        arrow(&mut h, egui::Key::ArrowDown);
    }
    arrow(&mut h, egui::Key::ArrowRight);
    settle(&mut h);
    assert!(has_label(&h, "Row Numbers"), "Right opens Fill Column With and it stays open");
    arrow(&mut h, egui::Key::ArrowLeft);
    settle(&mut h);
    assert!(!has_label(&h, "Row Numbers"), "Left closes Fill Column With");
    assert!(!has_label(&h, "Z"), "Set As does not open under the resting pointer");
    menu_entry(&h, "Fill Column With").hover();
    settle(&mut h);
    assert!(has_label(&h, "Row Numbers"), "a pointer that moves opens submenus again");
}

/// Escape closes the whole menu with its submenu open: egui's rule, which the specification names.
/// Left closes one level only (T844).
#[test]
fn escape_with_a_submenu_open_closes_the_whole_menu() {
    let mut h = start(vec![data_file("arrow_escape_sub")]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, "C(Y1)");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["Column"]));
    for _ in 0..downs_from_none(&h, WindowKind::Workbook, &["Column"], "Set As") {
        arrow(&mut h, egui::Key::ArrowDown);
    }
    arrow(&mut h, egui::Key::ArrowRight);
    assert!(has_label(&h, "Z"), "the submenu is open");
    press(&mut h, egui::Modifiers::NONE, egui::Key::Escape, None);
    assert!(!has_label(&h, "Z"), "Escape closes the submenu");
    assert!(!has_label(&h, "Set as Categorical"), "and the Column menu with it");
    assert!(!egui::Popup::is_any_open(&h.ctx), "no menu is open");
}

/// A Right or Left that opens or closes a menu does not move the keyboard focus of a widget that does not
/// take the horizontal arrows (a button reached with Tab): the arrows go to the menu (T844).
#[test]
fn right_and_left_in_an_open_menu_do_not_move_the_keyboard_focus() {
    let mut h = start(vec![data_file("arrow_focus")]);
    show_window(&mut h, "Book1 - sample.csv");
    h.key_press(egui::Key::Tab);
    settle(&mut h);
    let focused = h.ctx.memory(|m| m.focused()).expect("Tab gives the keyboard to a widget");
    alt_letter(&mut h, letter_at(WindowKind::Workbook, &["File"]));
    arrow(&mut h, egui::Key::ArrowRight);
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(focused), "Right moves the menu, not the focus");
    arrow(&mut h, egui::Key::ArrowLeft);
    assert_eq!(h.ctx.memory(|m| m.focused()), Some(focused), "Left moves the menu, not the focus");
}

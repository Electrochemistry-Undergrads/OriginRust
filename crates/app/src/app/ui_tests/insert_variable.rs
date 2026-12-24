//! A data cell's Insert Variables... (T820, workbook-model 13j0a).

use super::*;
use argos_core::RecalcMode;

/// Opens the window with a right-click on the cell that shows `text`.
fn open_on(h: &mut Harness<'static, ArgosApp>, text: &str) {
    right_click_text(h, text);
    click(h, "Insert Variables...");
    assert!(h.state().insert_variable.is_some(), "the window opened");
}

fn shown(h: &Harness<'static, ArgosApp>, column: &str) -> Vec<String> {
    let c = sheet(h).column_by_name(column).unwrap();
    (0..c.len()).map(|r| c.shown_text(r)).collect()
}

/// Presses a button of the window (the menu bar has an Insert menu).
fn press(h: &mut Harness<'static, ArgosApp>, button: &str) {
    h.get(By::new().role(egui::accesskit::Role::Window).label_contains("Insert Variables - "))
        .get_by_role_and_label(egui::accesskit::Role::Button, button)
        .click();
    settle(h);
}

fn insert_is_live(h: &Harness<'static, ArgosApp>) -> bool {
    let window = h.get(By::new().role(egui::accesskit::Role::Window).label_contains("Insert Variables - "));
    !window.get_by_role_and_label(egui::accesskit::Role::Button, "Insert").accesskit_node().is_disabled()
}

fn has_text(h: &Harness<'static, ArgosApp>, part: &str) -> bool {
    h.query_all(By::new().role(egui::accesskit::Role::Label).predicate(|n| n.value().is_some_and(|v| v.contains(part))))
        .next()
        .is_some()
}

#[test]
fn a_right_click_puts_the_file_name_into_the_cell_in_one_undo_step() {
    let mut h = start(vec![data_file("insert-variable")]);
    show_window(&mut h, "Book1 - sample.csv");
    // A numeric column, as many imports give.
    let b = column_id(&h, "B");
    let values = sheet(&h).column(b).unwrap().numeric().unwrap().to_vec();
    h.state_mut().doc.apply("numbers", |p| p.column_mut(b).unwrap().data = ColumnData::numeric(values));
    settle(&mut h);
    let before = project(&h).clone();

    open_on(&mut h, "4.5");
    assert!(has_title(&h), "the cell is named");
    assert!(has_text(&h, "Replaces: 4.5"));
    assert!(!insert_is_live(&h), "nothing is chosen yet");
    assert!(!has_text(&h, "will also hold text"));
    click(&mut h, "Column Index");
    assert!(insert_is_live(&h) && !has_text(&h, "will also hold text"), "a number fits the column");
    click(&mut h, "File Name");
    assert!(has_text(&h, "Column B holds only numbers and will also hold text"));
    assert!(project(&h) == &before, "choosing changes nothing");
    press(&mut h, "Insert");
    assert!(h.state().insert_variable.is_none(), "Insert closes the window");
    assert_eq!(shown(&h, "B"), ["2.5", "sample.csv", "6.5", "8.5"]);
    assert_eq!(h.state().doc.undo_label(), Some("Insert Variable"));
    assert_eq!(h.state().status, "File Name inserted into B2; column B now also holds text");
    grid_text(&h, "sample.csv");
    ctrl(&mut h, egui::Key::Z);
    assert!(project(&h) == &before, "one undo gives the value and the column type back");
}

/// The window's title names the clicked cell.
fn has_title(h: &Harness<'static, ArgosApp>) -> bool {
    let sheet = sheet(h).name.clone();
    let title = format!("Insert Variables - [Book1]{sheet}!B2");
    h.query(By::new().role(egui::accesskit::Role::Window).label(&title)).is_some()
}

#[test]
fn cancel_escape_and_another_project_leave_everything_as_it_is() {
    let mut h = start(vec![data_file("insert-variable-cancel")]);
    let other = data_file("insert-variable-other").with_file_name("other.argos");
    argos_io::save::save_project(project(&h), &other).unwrap();
    show_window(&mut h, "Book1 - sample.csv");
    let (before, revision) = (project(&h).clone(), h.state().doc.revision());
    open_on(&mut h, "4.5");
    click(&mut h, "File Name");
    press(&mut h, "Cancel");
    assert!(h.state().insert_variable.is_none());
    open_on(&mut h, "4.5");
    click(&mut h, "File Name");
    assert!(h.state().dialog_open(), "the sheet's keys rest while the window is open");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().insert_variable.is_none());
    assert!(project(&h) == &before && h.state().doc.revision() == revision);

    // Another project can have a column of the same id.
    open_on(&mut h, "4.5");
    assert!(h.state_mut().load_project(other));
    settle(&mut h);
    assert!(h.state().insert_variable.is_none(), "the window goes with its project");
}

#[test]
fn a_double_click_inserts_and_the_values_are_those_of_now() {
    let mut h = start(vec![data_file("insert-variable-double")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (b, c) = (column_id(&h, "B"), column_id(&h, "C"));
    open_on(&mut h, "20.5");
    assert!(h.query_by_label("Project Name").is_none(), "the project is not saved");
    // Renamed while the window is open.
    h.state_mut().doc.apply("rename", |p| p.column_mut(c).unwrap().long_name = "007".into());
    settle(&mut h);
    // The sheet's Long Name row shows it too.
    let window = h.get(By::new().role(egui::accesskit::Role::Window).label_contains("Insert Variables - "));
    let at = window.get_by_value("007").rect().center();
    double_click_at(&mut h, at);
    settle(&mut h);
    assert!(h.state().insert_variable.is_none());
    assert_eq!(shown(&h, "C"), ["30.5", "007", "10.5", "0.5"]);

    // The column goes while the window is open.
    open_on(&mut h, "4.5");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("delete", |p| p.workbook_mut(book).unwrap().sheets[0].columns.retain(|x| x.id != b));
    settle(&mut h);
    assert!(h.state().insert_variable.is_none());
    assert!(h.state().status.contains("column was deleted"), "{}", h.state().status);
}

#[test]
fn a_calculated_column_has_the_entry_grey_with_the_reason() {
    let mut h = start(vec![data_file("insert-variable-grey")]);
    show_window(&mut h, "Book1 - sample.csv");
    let c = column_id(&h, "C");
    h.state_mut().doc.edit("formula", |p| p.set_column_values_with(c, "col(B)*100", None, RecalcMode::Auto)).unwrap();
    settle(&mut h);
    right_click_text(&mut h, "450");
    assert!(!entry_enabled(&h, "Insert Variables..."));
    close_menus(&mut h);
    right_click_text(&mut h, "4.5");
    assert!(entry_enabled(&h, "Insert Variables..."));
    close_menus(&mut h);
    // It becomes one while the window is open: nothing is written, and the status line says why.
    let b = column_id(&h, "B");
    open_on(&mut h, "4.5");
    h.state_mut().doc.edit("formula", |p| p.set_column_values_with(b, "col(A)*1", None, RecalcMode::Auto)).unwrap();
    settle(&mut h);
    let before = project(&h).clone();
    click(&mut h, "File Name");
    press(&mut h, "Insert");
    assert!(project(&h) == &before);
    assert!(h.state().status.contains("Set Column Values"), "{}", h.state().status);
    let column = sheet(&h).column(c).unwrap();
    let menu = menus::cell_menu_for((c, 0), menus::CellState { calculated: column.calculated(), ..Default::default() });
    let cmd = menu.iter().find_map(|e| match e {
        menus::Entry::Item(i) if i.label == "Insert Variables..." => i.cmd.clone(),
        _ => None,
    });
    assert!(
        matches!(cmd, Some(menus::Cmd::InsertVariable { calculated: Some(reason), .. }) if reason.contains("Set Column Values"))
    );
}

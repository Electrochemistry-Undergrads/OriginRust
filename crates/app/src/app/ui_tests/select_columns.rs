//! Edit > Select... in a workbook (T756, workbook-model 13e-1).

use super::*;

/// A(X) "t", B "up", C "down", then D "Up again" and E "", with a Run parameter 1 to 5.
fn five_columns(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("More columns", |p| {
        for _ in 0..2 {
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 4])).unwrap();
        }
        let sheet = &mut p.workbook_mut(book).unwrap().sheets[0];
        sheet.columns[3].long_name = "Up again".into();
        for (i, c) in sheet.columns.iter_mut().enumerate() {
            c.params.insert("Run".into(), (i + 1).to_string());
        }
    });
    settle(&mut h);
    show_window(&mut h, "Book1 - sample.csv");
    menu(&mut h, "Edit", "Select...");
    assert!(h.state().select_columns.is_some());
    h
}

fn type_in(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    h.get_by_label(label).focus();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.into()));
    settle(h);
}

fn pick(h: &mut Harness<'static, ArgosApp>, shown: &str, choice: &str) {
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(shown)).click();
    settle(h);
    h.get_all_by_label(choice).last().unwrap().click();
    settle(h);
}

/// Presses a button of the window.
fn press(h: &mut Harness<'static, ArgosApp>, button: &str) {
    h.get_by_role_and_label(egui::accesskit::Role::Button, button).click();
    settle(h);
}

fn selected(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    let ui = book_ui(h);
    assert_eq!(ui.sel, Sel::Columns);
    let columns = ui.target(sheet(h)).unwrap().columns;
    columns.into_iter().map(|i| sheet(h).columns[i].short_name.clone()).collect()
}

#[test]
fn a_label_condition_selects_or_hides_the_columns_that_fit() {
    let mut h = five_columns("select-label");
    let revision = h.state().doc.revision();
    type_in(&mut h, "String", "up*");
    press(&mut h, "Select");
    assert_eq!(selected(&h), ["B", "D"]);
    assert!(h.query_by_value("Columns Found: 2").is_some(), "the window stays open with the count");
    assert_eq!(h.state().doc.revision(), revision, "selecting is no edit");

    // Nothing fits: the selection stays.
    type_in(&mut h, "String", "u??");
    press(&mut h, "Select");
    assert!(h.query_by_value("Columns Found: 0").is_some());
    assert_eq!(selected(&h), ["B", "D"]);

    // A user parameter row compares as numbers.
    pick(&mut h, "Long Name", "Run");
    pick(&mut h, "=", ">=");
    type_in(&mut h, "String", "4");
    press(&mut h, "Select");
    assert_eq!(selected(&h), ["D", "E"]);

    press(&mut h, "Hide");
    assert!(h.query_by_value("Columns Found: 2").is_some());
    let hidden: Vec<bool> = sheet(&h).columns.iter().map(|c| c.hidden).collect();
    assert_eq!(hidden, [false, false, false, true, true]);
    assert_eq!(h.state().doc.undo_label(), Some("Hide columns"));
    assert_eq!(h.state().status, "2 column(s) hidden", "not the selection of before");
    press(&mut h, "Select");
    assert!(h.query_by_value("Columns Found: 0").is_some(), "a hidden column cannot be selected");
    press(&mut h, "Close");
    assert!(h.state().select_columns.is_none());
    ctrl(&mut h, egui::Key::Z);
    assert!(sheet(&h).columns.iter().all(|c| !c.hidden), "one undo step");
}

#[test]
fn n_columns_are_selected_and_m_skipped_from_the_start_column() {
    let mut h = five_columns("select-skip");
    pick(&mut h, "By Column Label", "By Select N columns and Skip M columns");
    press(&mut h, "Select");
    assert_eq!(selected(&h), ["A", "C", "E"], "one of every two from the first");
    // N, M and Start.
    type_into_number(&mut h, 2, "2");
    press(&mut h, "Select");
    assert_eq!(selected(&h), ["B", "D"]);
    // The selected columns are what the menus work on.
    press(&mut h, "Close");
    let context = h.state().menu_context();
    assert_eq!(context.selected.len(), 2);
}

#[test]
fn the_window_names_its_sheet_and_its_count_belongs_to_that_sheet() {
    let mut h = five_columns("select-title");
    let book = project(&h).workbooks().next().unwrap().id;
    let (name, first) = (project(&h).workbook(book).unwrap().name.clone(), sheet(&h).name.clone());
    assert!(h.query_by_label(&format!("Select - [{name}]{first}")).is_some());
    type_in(&mut h, "String", "up*");
    press(&mut h, "Select");
    assert!(h.query_by_value("Columns Found: 2").is_some());
    let show = |h: &mut Harness<'static, ArgosApp>, at: usize| {
        h.state_mut().doc.adjust_view(|p| p.workbook_mut(book).unwrap().active_sheet = at);
        settle(h);
    };
    h.state_mut().doc.apply("Add sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.push(argos_core::Worksheet::new("Second"));
        p.add_column(book, 1, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
    });
    show(&mut h, 1);
    assert!(h.query_by_label(&format!("Select - [{name}]Second")).is_some());
    assert!(h.query_by_value("Columns Found: 2").is_none(), "the count of the other sheet");
    show(&mut h, 0);
    assert!(h.query_by_value("Columns Found: 2").is_some());
}

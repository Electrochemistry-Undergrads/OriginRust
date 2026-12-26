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
    // It becomes one while the window is open: the window says why, and nothing is written.
    let b = column_id(&h, "B");
    open_on(&mut h, "4.5");
    h.state_mut().doc.edit("formula", |p| p.set_column_values_with(b, "col(A)*1", None, RecalcMode::Auto)).unwrap();
    settle(&mut h);
    let before = project(&h).clone();
    click(&mut h, "File Name");
    assert!(has_text(&h, "change the formula in Set Column Values") && !has_text(&h, "will also hold text"));
    assert!(!insert_is_live(&h));
    press(&mut h, "Insert");
    let at = window(&h).get_by_label("File Name").rect().center();
    double_click_at(&mut h, at);
    assert!(h.state().insert_variable.is_some() && project(&h) == &before);
    // The writer refuses it as well.
    let entry = project(&h).insertable(None, b, 1).remove(0);
    h.state_mut().insert_variable_into(b, 1, &entry);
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

fn window<'a>(h: &'a Harness<'static, ArgosApp>) -> egui_kittest::Node<'a> {
    h.get(By::new().role(egui::accesskit::Role::Window).label_contains("Insert Variables - "))
}

/// Column B with numbers only.
fn only_numbers(h: &mut Harness<'static, ArgosApp>) -> argos_core::ColumnId {
    let b = column_id(h, "B");
    let values = sheet(h).column(b).unwrap().numeric().unwrap().to_vec();
    h.state_mut().doc.apply("numbers", |p| p.column_mut(b).unwrap().data = ColumnData::numeric(values));
    settle(h);
    b
}

/// Moves the window by its title.
fn move_window(h: &mut Harness<'static, ArgosApp>, by: egui::Vec2) {
    let title = window(h).rect().left_top() + egui::vec2(60.0, 14.0);
    drag(h, title, title + by);
    pause(h);
}

/// Changes something of the sheet that shows cell B2.
fn change_sheet(h: &mut Harness<'static, ArgosApp>, f: impl FnOnce(&mut argos_core::Worksheet)) {
    let book = project(h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("change", |p| f(&mut p.workbook_mut(book).unwrap().sheets[0]));
    settle(h);
}

#[test]
fn a_double_click_at_the_edge_of_the_screen_inserts_the_clicked_entry() {
    for (height, down) in [(800.0, 600.0), (540.0, 0.0), (500.0, 0.0)] {
        for entry in ["Sheet Name", "File Name", "Column Index"] {
            let mut h = start(vec![data_file("insert-variable-edge")]);
            show_window(&mut h, "Book1 - sample.csv");
            let b = only_numbers(&mut h);
            // With a format and a long comment the window has all it can say.
            h.state_mut().doc.apply("format", |p| {
                let c = p.column_mut(b).unwrap();
                c.format = argos_core::format::NumberFormat::Decimal(1);
                c.comments = "x".repeat(300);
            });
            h.set_size(egui::vec2(1280.0, height));
            settle(&mut h);
            let value = project(&h).insertable(None, b, 1).into_iter().find(|e| e.name == entry).unwrap();
            h.state_mut().open_insert_variable(b, 1);
            settle(&mut h);
            move_window(&mut h, egui::vec2(300.0, down));
            let before = window(&h).rect();
            assert!(before.bottom() > height - 20.0 && before.bottom() <= height + 1.0, "at the edge: {before:?}");
            window(&h).get_by_label(entry).scroll_to_me();
            pause(&mut h);
            let at = window(&h).get_by_label(entry).rect().center();
            click_at(&mut h, at);
            assert_eq!(h.state().insert_variable.as_ref().unwrap().chosen.as_ref().unwrap().1, entry);
            assert_eq!(window(&h).rect(), before, "the window keeps its place and size");
            assert_eq!(window(&h).get_by_label(entry).rect().center(), at);
            double_click_at(&mut h, at);
            assert!(h.state().insert_variable.is_none(), "{entry} at height {height}");
            assert!(h.state().status.starts_with(&format!("{entry} inserted into B2")), "{}", h.state().status);
            assert_eq!(sheet(&h).column(b).unwrap().shown_text(1).trim_end_matches(".0"), value.shown);
        }
    }
}

#[test]
fn a_double_click_on_an_entry_that_moved_in_between_writes_nothing() {
    let mut h = start(vec![data_file("insert-variable-moved")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = only_numbers(&mut h);
    open_on(&mut h, "4.5");
    let at = window(&h).get_by_label("Sheet Name").rect().center();
    pause(&mut h);
    h.event(egui::Event::PointerMoved(at));
    for pressed in [true, false, true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
        if h.state().insert_variable.as_ref().is_some_and(|d| d.chosen.is_some()) && !pressed {
            // The window's Long Name goes: every entry below it moves up by a line.
            let book = project(&h).workbooks().next().unwrap().id;
            h.state_mut().doc.apply("long name", |p| p.workbook_mut(book).unwrap().long_name = String::new());
            h.step();
        }
    }
    settle(&mut h);
    let chosen = h.state().insert_variable.as_ref().and_then(|d| d.chosen.clone());
    assert_eq!(chosen, Some(("Sheet", "Sheet Index".to_string())), "the second click only chooses");
    assert_eq!(sheet(&h).column(b).unwrap().shown_text(1), "4.5");
}

#[test]
fn long_names_do_not_widen_the_window() {
    let mut h = start(vec![data_file("insert-variable-long-name")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = only_numbers(&mut h);
    change_sheet(&mut h, |s| {
        s.name = "sample_run_".chars().cycle().take(160).collect();
        s.columns.iter_mut().find(|c| c.id == b).unwrap().short_name = "B".repeat(60);
    });
    h.state_mut().open_insert_variable(b, 1);
    settle(&mut h);
    let title = window(&h).accesskit_node().label().unwrap();
    assert!(title.starts_with("Insert Variables - [Book1]sample_run_") && title.contains("\u{2026}!B"), "{title}");
    assert!(title.ends_with("\u{2026}2"), "the row stays visible: {title}");
    let r = window(&h).rect();
    assert!(r.width() < 480.0 && r.left() >= 0.0, "{r:?}");
}

#[test]
fn the_tooltip_of_a_long_value_fits_the_screen() {
    let mut h = start(vec![data_file("insert-variable-long-value")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = only_numbers(&mut h);
    let lines: Vec<String> = (0..120).map(|i| format!("line {i}")).collect();
    change_sheet(&mut h, |s| s.comments = lines.join("\n"));
    h.state_mut().open_insert_variable(b, 1);
    settle(&mut h);
    let at = window(&h).get_by_value("line 0\u{2026}").rect().center();
    h.event(egui::Event::PointerMoved(at));
    h.run_steps(80);
    let tips: Vec<_> = h
        .query_all(By::new().role(egui::accesskit::Role::Label))
        .filter(|n| n.value().is_some_and(|v| v.contains("line 19")))
        .map(|n| (n.rect(), n.value().unwrap()))
        .collect();
    assert_eq!(tips.len(), 1, "one tooltip");
    assert!(tips[0].0.height() < 500.0 && tips[0].1.ends_with('\u{2026}'), "{tips:?}");
    // A tooltip is nothing that Escape would close first.
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().insert_variable.is_none());
}

#[test]
fn escape_first_leaves_a_menu_a_cell_editor_and_a_question() {
    let mut h = start(vec![data_file("insert-variable-escape")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = column_id(&h, "B");
    h.state_mut().open_insert_variable(b, 1);
    settle(&mut h);
    move_window(&mut h, egui::vec2(500.0, 100.0));
    click(&mut h, "File Name");
    let escape = |h: &mut Harness<'static, ArgosApp>| {
        h.key_press(egui::Key::Escape);
        settle(h);
    };

    click(&mut h, "Edit");
    assert!(egui::Popup::is_any_open(&h.ctx));
    escape(&mut h);
    assert!(!egui::Popup::is_any_open(&h.ctx), "the menu closes");
    assert!(h.state().insert_variable.as_ref().is_some_and(|d| d.chosen.is_some()), "the window stays");

    let at = grid_text(&h, "6.5").rect().center();
    double_click_at(&mut h, at);
    assert!(book_ui(&h).editing.is_some());
    escape(&mut h);
    assert!(book_ui(&h).editing.is_none() && h.state().insert_variable.is_some());

    h.state_mut().pending = Some(Pending::New);
    settle(&mut h);
    escape(&mut h);
    assert!(h.state().insert_variable.is_some(), "the window under the question stays");
    h.state_mut().pending = None;
    settle(&mut h);
    escape(&mut h);
    assert!(h.state().insert_variable.is_none(), "then Escape is the window's");
}

#[test]
fn the_window_says_what_an_opj_file_does_not_hold() {
    let mut h = start(vec![data_file("insert-variable-opj")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = only_numbers(&mut h);
    let dir = data_file("insert-variable-opj-file");
    let (long, format) = ("too long for an .opj file", "does not keep the number format");
    h.state_mut().path = Some(dir.with_file_name("p.opj"));
    // 252 characters, one of them of two bytes in UTF-8 and of one in the file.
    change_sheet(&mut h, |s| s.comments = format!("\u{b5}{}", "x".repeat(251)));
    h.state_mut().open_insert_variable(b, 1);
    settle(&mut h);
    let choose = |h: &mut Harness<'static, ArgosApp>| {
        h.state_mut().insert_variable.as_mut().unwrap().chosen = Some(("Sheet", "Comments".into()));
        settle(h);
    };
    choose(&mut h);
    assert!(has_text(&h, "will also hold text") && !has_text(&h, long) && !has_text(&h, format));
    change_sheet(&mut h, |s| s.comments.push('x'));
    assert!(has_text(&h, long));
    h.state_mut().doc.apply("format", |p| {
        // T825: a numeric display is written for a column with text too; a date is not.
        p.column_mut(b).unwrap().format = argos_core::format::NumberFormat::Date(Default::default());
    });
    settle(&mut h);
    assert!(has_text(&h, format));
    h.state_mut().doc.apply("format", |p| {
        p.column_mut(b).unwrap().format = argos_core::format::NumberFormat::Engineering(2);
    });
    settle(&mut h);
    assert!(has_text(&h, long) && !has_text(&h, format), "the file holds this one for text too");
    click(&mut h, "Column Index");
    assert!(!has_text(&h, long) && !has_text(&h, format), "a number changes nothing of it");
    choose(&mut h);
    // A project file of Argos holds all of it.
    h.state_mut().path = Some(dir.with_file_name("p.argos"));
    settle(&mut h);
    assert!(has_text(&h, "will also hold text") && !has_text(&h, long) && !has_text(&h, format));
}

#[test]
fn the_window_says_when_the_grid_does_not_show_the_cell() {
    let mut h = start(vec![data_file("insert-variable-hidden")]);
    show_window(&mut h, "Book1 - sample.csv");
    let (b, c) = (column_id(&h, "B"), column_id(&h, "C"));
    h.state_mut().open_insert_variable(b, 1);
    settle(&mut h);
    let (blank, covered) = ("outside the column's data range", "covers its value");
    assert!(!has_text(&h, blank) && !has_text(&h, covered));
    change_sheet(&mut h, |s| s.set_cell_sparkline(b, 1, Some(c)));
    assert!(!has_text(&h, blank) && has_text(&h, covered));
    let range = |begin: usize| serde_json::from_value(serde_json::json!({"begin": begin, "end": 3})).unwrap();
    h.state_mut().doc.apply("range", |p| p.column_mut(b).unwrap().data_range = Some(range(2)));
    settle(&mut h);
    assert!(has_text(&h, blank) && !has_text(&h, covered));
    h.state_mut().doc.apply("range", |p| p.column_mut(b).unwrap().data_range = Some(range(1)));
    change_sheet(&mut h, |s| s.set_cell_sparkline(b, 1, None));
    assert!(!has_text(&h, blank) && !has_text(&h, covered));
}

//! Column > Fill Column With patterns (T74): A set of Numbers, Date/Time values, Text&Numeric values.

use super::*;

#[test]
fn a_set_of_numbers_fills_the_selected_column_in_one_undo_step() {
    let mut h = start(vec![data_file("fill-numbers")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = column_id(&h, "B");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Column", "Fill Column With", "A set of Numbers..."]);
    assert!(h.state().fill_pattern.is_some(), "the window opened");
    // Origin's defaults: 1 to 10 by 1.
    click(&mut h, "OK");
    assert!(h.state().fill_pattern.is_none(), "OK fills and closes");
    let filled = project(&h).column(b).unwrap().numeric().unwrap().to_vec();
    assert_eq!(filled, (1..=10).map(f64::from).collect::<Vec<_>>());
    assert_eq!(h.state().doc.undo_label(), Some("Fill column"));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).column(b).unwrap().numeric().unwrap(), [2.5, 4.5, 6.5, 8.5]);
}

#[test]
fn text_pattern_requires_matching_quotes_and_keeps_spaces_inside_them() {
    let mut h = start(vec![data_file("fill-text")]);
    show_window(&mut h, "Book1 - sample.csv");
    let c = column_id(&h, "C");
    let ctx = h.ctx.clone();
    let revision = h.state().doc.revision();
    h.state_mut()
        .apply(Action::FillPattern { kind: crate::dialogs::fill_pattern::FillKind::Text, columns: vec![c] }, &ctx);
    settle(&mut h);
    h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "Text to Repeat").focus();
    settle(&mut h);
    h.event(egui::Event::Text(r#"Boston "New York"#.into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().fill_pattern.is_some());
    assert_eq!(h.state().doc.revision(), revision);
    let problem = "Close the quoted text item with a double quote.";
    assert!(h.query_by_label(problem).is_some() || h.query_by_value(problem).is_some());

    h.get_by_role_and_label(egui::accesskit::Role::MultilineTextInput, "Text to Repeat").focus();
    settle(&mut h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    settle(&mut h);
    h.event(egui::Event::Text(r#"Boston "New York""#.into()));
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().fill_pattern.is_none());
    let col = project(&h).column(c).unwrap();
    assert_eq!((col.data.text_cell(0), col.data.text_cell(1)), (Some("Boston"), Some("New York")));
    assert_eq!(&col.numeric().unwrap()[2..], [10.5, 0.5], "the rows below keep their values");
    assert_eq!(h.state().doc.undo_label(), Some("Fill column"));
}

/// Opens one of the three windows on column C (4 rows) of the sample sheet.
fn open_fill(h: &mut Harness<'static, ArgosApp>, kind: crate::dialogs::fill_pattern::FillKind) {
    show_window(h, "Book1 - sample.csv");
    let c = column_id(h, "C");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::FillPattern { kind, columns: vec![c] }, &ctx);
    settle(h);
}

fn shown(h: &Harness<'static, ArgosApp>, text: &str) -> bool {
    h.query_all_by_label(text).next().is_some() || h.query_all_by_value(text).next().is_some()
}

fn edit_node<'a>(h: &'a Harness<'static, ArgosApp>, label: &'a str) -> egui_kittest::Node<'a> {
    let role = if label == "Text to Repeat" {
        egui::accesskit::Role::MultilineTextInput
    } else {
        egui::accesskit::Role::TextInput
    };
    h.get_by_role_and_label(role, label)
}

fn type_into(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    edit_node(h, label).focus();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.into()));
    settle(h);
}

#[test]
fn numbers_window_has_origins_rows_defaults_and_enabling() {
    // Origin's patternN window (measured 2026-12-12, re-workspace/scratch/t74-windows/n1 (first, n2, n3, n4)): Dialog Theme,
    // Description, From 1, To 10, Increment 1, Mode Repeat/Random, the two repeat counts, the Total.
    use crate::dialogs::fill_pattern::FillKind;
    let mut h = start(vec![data_file("fill-window-n")]);
    open_fill(&mut h, FillKind::Numbers);
    for label in [
        "A set of Numbers: patternN",
        "Dialog Theme",
        "Description",
        "Mode",
        "Total Number of Whole Set",
        "Set column value for the selected column with numeric patterned data",
    ] {
        assert!(shown(&h, label), "{label}");
    }
    let defaults = [("From", "1"), ("To", "10"), ("Increment", "1"), ("Repeat Times for Each Value", "1")];
    for (label, value) in defaults {
        assert_eq!(edit_node(&h, label).value().as_deref(), Some(value), "{label}");
    }
    // Repeat mode: the Total is the 10 values of the run, there is no Auto box.
    assert!(shown(&h, "10"));
    assert!(h.query_by_label("Auto").is_none());
    type_into(&mut h, "Repeat Times for Each Value", "2");
    type_into(&mut h, "Repeat Times for The Sequence", "3");
    assert!(shown(&h, "60"), "10 values, twice each, three times");
    // Random mode greys the repeat counts and shows Auto, ticked, with the sheet's 4 rows as the size.
    click(&mut h, "Random");
    assert!(edit_node(&h, "Repeat Times for Each Value").accesskit_node().is_disabled());
    assert!(edit_node(&h, "Repeat Times for The Sequence").accesskit_node().is_disabled());
    assert!(h.get_by_label("Auto").accesskit_node().toggled() == Some(egui::accesskit::Toggled::True));
    assert!(shown(&h, "4"));
    // Without Auto the size is typed.
    click(&mut h, "Auto");
    type_into(&mut h, "Total Number of Whole Set", "7");
    click(&mut h, "OK");
    assert!(h.state().fill_pattern.is_none());
    let c = column_id(&h, "C");
    let v = project(&h).column(c).unwrap().numeric().unwrap().to_vec();
    assert_eq!(v.len(), 7);
    assert!(v.iter().all(|x| (1.0..=10.0).contains(x)), "{v:?}");
}

#[test]
fn date_window_starts_on_hours_and_counts_its_total() {
    // Origin's patternD window: Format Date/Time, Display, From today, To ten days on, Increment 1, Increment
    // Unit Hour, Mode, the repeat counts; 241 values (captured 2026-12-14, re-workspace/scratch/t74-windows/d1).
    use crate::dialogs::fill_pattern::FillKind;
    let mut h = start(vec![data_file("fill-window-d")]);
    open_fill(&mut h, FillKind::Dates);
    for label in [
        "A set of Date/Time Values: patternD",
        "Format",
        "Display",
        "Increment Unit",
        "Hour",
        "Total Number of Whole Set",
    ] {
        assert!(shown(&h, label), "{label}");
    }
    assert!(shown(&h, "241"));
    let today = argos_core::datetime::format_date(
        (std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() / 86_400) as f64
            + argos_core::datetime::UNIX_EPOCH_VALUE,
        argos_core::datetime::DatePattern::Mdy,
    );
    // From is today unless the test runs across midnight in a zone far from UTC.
    assert!(edit_node(&h, "From").value().is_some_and(|v| v.len() >= 8), "{today}");
    type_into(&mut h, "Increment", "12");
    assert!(shown(&h, "21"), "ten days by 12 hours is 21 values");
    // The Time format shows its own Display items and starts at 00:00.
    click(&mut h, "Time");
    assert_eq!(edit_node(&h, "From").value().as_deref(), Some("00:00"));
    assert!(shown(&h, "HH:mm"));
    type_into(&mut h, "To", "05:00");
    type_into(&mut h, "Increment", "1");
    assert!(shown(&h, "6"), "00:00 to 05:00 by an hour");
}

#[test]
fn text_window_needs_text_and_shows_origins_hint_and_total() {
    use crate::dialogs::fill_pattern::FillKind;
    let mut h = start(vec![data_file("fill-window-t")]);
    open_fill(&mut h, FillKind::Text);
    assert!(shown(&h, "Arbitrary set of Text&Numeric Values: patternT"));
    assert!(shown(&h, r#"Use whitespace as separator, eg. Boston "New York" Chicago"#));
    // Empty: Origin's red message, OK greyed, the Total 10.
    assert!(shown(&h, "Text to Repeat can not be empty."));
    assert!(h.get_by_label("OK").accesskit_node().is_disabled());
    assert!(shown(&h, "10"));
    type_into(&mut h, "Text to Repeat", r#"a b "c d""#);
    assert!(!shown(&h, "Text to Repeat can not be empty."));
    assert!(!h.get_by_label("OK").accesskit_node().is_disabled());
    assert!(shown(&h, "3"), "three items");
    click(&mut h, "Random");
    assert!(shown(&h, "4"), "Auto: the sheet's rows");
    assert!(h.get_by_label("Auto").accesskit_node().toggled() == Some(egui::accesskit::Toggled::True));
}

#[test]
fn row_numbers_and_random_numbers_fill_at_once_in_one_undo_step() {
    // Column > Fill Column With > Row Numbers / Uniform / Normal Random Numbers (T63 group H).
    let mut h = start(vec![data_file("fill-quick")]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = column_id(&h, "B");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Column", "Fill Column With", "Row Numbers"]);
    assert!(h.state().fill_pattern.is_none(), "no window");
    assert_eq!(project(&h).column(b).unwrap().numeric().unwrap(), [1.0, 2.0, 3.0, 4.0]);
    assert_eq!(h.state().doc.undo_label(), Some("Fill column"));
    menu_path(&mut h, &["Column", "Fill Column With", "Uniform Random Numbers"]);
    let u = project(&h).column(b).unwrap().numeric().unwrap().to_vec();
    assert!(u.len() == 4 && u.iter().all(|v| (0.0..1.0).contains(v)), "{u:?}");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).column(b).unwrap().numeric().unwrap(), [1.0, 2.0, 3.0, 4.0], "one step back");
    let c = column_id(&h, "C");
    h.state_mut()
        .apply(Action::QuickFill { kind: argos_core::fill_pattern::QuickFill::Normal, columns: vec![b, c] }, &ctx);
    settle(&mut h);
    for col in [b, c] {
        let v = project(&h).column(col).unwrap().numeric().unwrap().to_vec();
        assert!(v.len() == 4 && v.iter().all(|x| x.is_finite()), "{v:?}");
    }
    assert_ne!(project(&h).numeric(b).unwrap(), project(&h).numeric(c).unwrap(), "each column its own numbers");

    // A selected cell range gets only its cells, Row Numbers each cell's own row number (Origin 2016).
    let before = project(&h).numeric(c).unwrap().to_vec();
    let book = project(&h).workbooks().next().unwrap().id;
    let sheet = project(&h).workbook(book).unwrap().sheet().clone();
    let at = sheet.column_index(c).unwrap();
    h.state_mut().books.entry(book).or_default().select_cells(&sheet, (at, 1), (at, 2));
    menu_path(&mut h, &["Column", "Fill Column With", "Row Numbers"]);
    let after = project(&h).numeric(c).unwrap().to_vec();
    assert_eq!((after[0], after[1], after[2], after[3]), (before[0], 2.0, 3.0, before[3]));
}

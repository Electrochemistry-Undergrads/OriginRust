use super::*;
use argos_core::condformat::{self, Rule};

fn start_book(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    h
}

fn select_in_state(h: &mut Harness<'static, ArgosApp>, sel: Sel) {
    let book = project(h).workbooks().next().unwrap().id;
    let sheet = sheet(h).clone();
    let state = h.state_mut().books.get_mut(&book).unwrap();
    match sel {
        Sel::Cells { anchor, end } => state.select_cells(&sheet, anchor, end),
        _ => unreachable!(),
    }
}

fn rules(h: &Harness<'static, ArgosApp>) -> Vec<condformat::CondFormat> {
    sheet(h).cond_formats.clone()
}

/// Every filled rectangle the last frame painted: (rect, colour), looking into shape groups.
fn painted(h: &Harness<'static, ArgosApp>) -> Vec<(egui::Rect, egui::Color32)> {
    fn walk(shape: &egui::Shape, out: &mut Vec<(egui::Rect, egui::Color32)>) {
        match shape {
            egui::Shape::Rect(r) => out.push((r.rect, r.fill)),
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, &mut out);
    }
    out
}

fn rgb(c: argos_core::color::Color) -> egui::Color32 {
    egui::Color32::from_rgb(c.r, c.g, c.b)
}

/// The fill painted behind the cell that shows `text`, if it is one of the rule colours.
fn fill_behind(h: &Harness<'static, ArgosApp>, text: &str) -> Option<egui::Color32> {
    let centre = grid_text(h, text).rect().center();
    painted(h)
        .into_iter()
        .rev()
        .find(|(r, c)| r.contains(centre) && [condformat::MAX_FILL, condformat::MIN_FILL].map(rgb).contains(c))
        .map(|(_, c)| c)
}

/// Selects column B from its head and adds Highlight Min Max, column-wise.
fn apply_column_wise(h: &mut Harness<'static, ArgosApp>) {
    click_text(h, "B(Y1)");
    menu_path(h, &["Worksheet", "Conditional Formatting", "Highlight Min Max..."]);
    click(h, "Column-wise");
    click(h, "OK");
}

#[test]
fn min_max_column_wise_from_a_column_selection_paints_the_extremes() {
    let mut h = start_book("cf-colwise");
    apply_column_wise(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Highlight min max"));
    let r = rules(&h);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].name, "C2R1-C2R0");
    assert!(matches!(r[0].rule, Rule::MinMax { dir: condformat::Direction::ColumnWise, .. }));
    // Select another column so the black selection does not hide the colours.
    click_text(&mut h, "C(Y1)");
    assert_eq!(fill_behind(&h, "8.5"), Some(rgb(condformat::MAX_FILL)));
    assert_eq!(fill_behind(&h, "2.5"), Some(rgb(condformat::MIN_FILL)));
    assert_eq!(fill_behind(&h, "4.5"), None);
    // The other columns are untouched.
    assert_eq!(fill_behind(&h, "30.5"), None);
    assert_eq!(fill_behind(&h, "0.5"), None);
}

#[test]
fn editing_a_value_moves_the_highlight_and_undo_brings_the_rule_back() {
    let mut h = start_book("cf-edit");
    apply_column_wise(&mut h);
    click_text(&mut h, "C(Y1)");
    edit_cell(&mut h, "B", 0, "100");
    assert_eq!(fill_behind(&h, "100"), Some(rgb(condformat::MAX_FILL)));
    assert_eq!(fill_behind(&h, "8.5"), None, "the old maximum is no longer one");
    assert_eq!(fill_behind(&h, "4.5"), Some(rgb(condformat::MIN_FILL)));

    // Remove Conditional Format on the column: whole rule gone, one undo step.
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Remove Conditional Format"]);
    assert!(rules(&h).is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Remove conditional format"));
    click_text(&mut h, "C(Y1)");
    assert_eq!(fill_behind(&h, "100"), None);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    settle(&mut h);
    assert_eq!(rules(&h).len(), 1);
    assert_eq!(fill_behind(&h, "100"), Some(rgb(condformat::MAX_FILL)));
    // Redo removes it again.
    h.key_press_modifiers(egui::Modifiers::COMMAND | egui::Modifiers::SHIFT, egui::Key::Z);
    settle(&mut h);
    assert!(rules(&h).is_empty());
}

#[test]
fn remove_leaves_rules_that_do_not_touch_the_selection() {
    let mut h = start_book("cf-remove-other");
    apply_column_wise(&mut h);
    click_text(&mut h, "C(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Remove Conditional Format"]);
    assert_eq!(rules(&h).len(), 1, "column C has no rule");
    assert!(h.state().status.contains("No conditional format"), "{}", h.state().status);
}

#[test]
fn top_bottom_opens_from_the_cell_menu_and_row_wise_is_the_min_max_default() {
    let mut h = start_book("cf-topbottom");
    // A block of cells B1:C4, from the cell menu.
    select_in_state(&mut h, Sel::Cells { anchor: (1, 0), end: (2, 3) });
    right_click_text(&mut h, "4.5");
    menu_path(&mut h, &["Conditional Formatting", "Highlight Top Bottom..."]);
    click(&mut h, "OK");
    let r = rules(&h);
    assert_eq!(r.len(), 1);
    assert!(matches!(r[0].rule, Rule::TopBottom { top: true, percent: false, n, .. } if n == 10.0));
    assert_eq!(r[0].name, "C2R1-C3R0");
    // Min Max with the defaults: row-wise.
    select_in_state(&mut h, Sel::Cells { anchor: (1, 0), end: (2, 1) });
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Highlight Min Max..."]);
    click(&mut h, "OK");
    let r = rules(&h);
    assert_eq!(r.len(), 2);
    assert!(matches!(r[0].rule, Rule::MinMax { dir: condformat::Direction::RowWise, .. }), "the newest rule is first");
    assert_eq!(r[0].name, "C2R1-C3R2");
}

#[test]
fn a_selection_that_is_not_data_gives_a_message_and_no_rule() {
    let mut h = start_book("cf-none");
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().apply(Action::CondFormatDialog { book, kind: crate::dialogs::cond_format::CondKind::MinMax }, &ctx);
    settle(&mut h);
    assert!(h.state().cond_format.is_none());
    assert!(h.state().status.contains("Select"), "{}", h.state().status);
    assert!(rules(&h).is_empty());
}

#[test]
fn conditional_formats_survive_save_and_reload_through_the_companion() {
    let dir = save_dir("condformat");
    let opj = dir.join("cf.opj");
    let mut h = start_book("cf-save");
    apply_column_wise(&mut h);
    h.state_mut().path = Some(opj.clone());
    ctrl_s(&mut h);
    let (title, text) = h.state().message.clone().expect("a message says what only the companion holds");
    assert!(title.contains("companion") && text.contains("conditional formatting"), "{title}: {text}");
    let h2 = start(vec![opj]);
    let reloaded = project(&h2).workbooks().next().unwrap().sheet().cond_formats.clone();
    assert_eq!(reloaded, rules(&h));
}

#[test]
fn duplicate_sheet_keeps_the_rules_on_the_copys_own_columns() {
    let mut h = start_book("cf-dup-sheet");
    apply_column_wise(&mut h);
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().sheet_op(book, SheetOp::Duplicate);
    h.run();
    let b = project(&h).workbook(book).unwrap();
    let (orig, copy) = (&b.sheets[0], &b.sheets[1]);
    assert_eq!(copy.cond_formats.len(), orig.cond_formats.len());
    assert!(!copy.cond_formats.is_empty());
    for r in &copy.cond_formats {
        for id in &r.range.columns {
            assert!(copy.column_index(*id).is_some(), "rule column belongs to the copy");
            assert!(orig.column_index(*id).is_none());
        }
    }
}

#[test]
fn deleting_all_columns_of_a_rule_drops_it_with_the_delete() {
    let mut h = start_book("cf-del-cols");
    apply_column_wise(&mut h);
    let ids: Vec<_> = sheet(&h).cond_formats[0].range.columns.clone();
    h.state_mut().doc.apply("Delete columns", |p| delete_columns(p, &ids));
    assert!(rules(&h).is_empty());
    h.state_mut().doc.undo();
    assert_eq!(rules(&h).len(), 1, "undo brings the rule back with the columns");
}

/// The fill painted behind the cell that shows `text`, if it is `colour`.
fn painted_behind(h: &Harness<'static, ArgosApp>, text: &str, colour: argos_core::color::Color) -> bool {
    let centre = grid_text(h, text).rect().center();
    painted(h).into_iter().any(|(r, c)| r.contains(centre) && c == rgb(colour))
}

#[test]
fn conditional_heatmap_colours_a_column_from_its_minimum_to_its_maximum() {
    use argos_core::condformat::heatmap;
    let mut h = start_book("cf-heatmap");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Heatmap..."]);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional heatmap"));
    let r = rules(&h);
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].rule, Rule::heatmap(), "the defaults go into the rule unchanged");
    click_text(&mut h, "C(Y1)");
    // The minimum takes the From colour (white, so read from the evaluated styles).
    let s = sheet(&h).clone();
    let b = &s.columns[1];
    let min_row = b.numeric().unwrap().iter().position(|v| *v == 2.5).unwrap();
    let style = condformat::evaluate(&s, &s.cond_formats).get(b.id, min_row).unwrap();
    assert_eq!((style.fill, style.font), (Some(heatmap::DEFAULT_FROM), Some(argos_core::color::Color::BLACK)));
    assert!(painted_behind(&h, "8.5", heatmap::DEFAULT_TO), "the maximum takes the To colour");
    assert!(!painted_behind(&h, "30.5", heatmap::DEFAULT_TO), "other columns are untouched");
    // Undo removes the rule and its colours.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    settle(&mut h);
    assert!(rules(&h).is_empty());
    assert!(!painted_behind(&h, "8.5", heatmap::DEFAULT_TO));
}

#[test]
fn conditional_heatmap_options_reach_the_rule() {
    use argos_core::condformat::heatmap::{Mixing, Target};
    let mut h = start_book("cf-heatmap-options");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Heatmap..."]);
    click(&mut h, "3-Color Limited Mixing");
    click(&mut h, "Color Text");
    click(&mut h, "Flip");
    click(&mut h, "OK");
    let r = rules(&h);
    let Rule::Heatmap(heat) = &r[0].rule else { panic!("{:?}", r[0].rule) };
    assert!(matches!(heat.mixing, Mixing::ThreeColor { .. }));
    assert_eq!(heat.target, Target::Text);
    assert!(heat.flip);
    assert!(!heat.contrast_text, "contrast text only goes with a fill");
    // Flipped, the maximum's text takes the From colour; no cell gets a fill.
    let s = sheet(&h).clone();
    let styles = condformat::evaluate(&s, &s.cond_formats);
    let b = &s.columns[1];
    let max_row = b.numeric().unwrap().iter().position(|v| *v == 8.5).unwrap();
    let style = styles.get(b.id, max_row).unwrap();
    assert_eq!((style.fill, style.font), (None, Some(argos_core::condformat::heatmap::DEFAULT_FROM)));
}

#[test]
fn conditional_heatmap_loads_flips_and_reopens_a_palette() {
    use argos_core::condformat::heatmap::Mixing;
    use argos_core::template::color_list;

    let mut h = start_book("cf-heatmap-palette");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Heatmap..."]);
    click(&mut h, "Load Palette");
    click(&mut h, "Select Palette");
    let _ = h.get_by_label("Load JASC Palette...");
    click(&mut h, "D01 Pumpkin Patch");
    click(&mut h, "Flip");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional heatmap"));

    let stored = rules(&h);
    let Rule::Heatmap(heatmap) = &stored[0].rule else { panic!("expected a heatmap") };
    let Mixing::Palette(palette) = &heatmap.mixing else { panic!("expected a palette") };
    let (name, colors) = color_list("D01").unwrap();
    assert_eq!(palette.list.as_deref(), Some(name));
    assert_eq!(palette.colors, colors);
    assert!(heatmap.flip);
    click_text(&mut h, "C(Y1)");
    assert!(painted_behind(&h, "2.5", colors[colors.len() - 1]));
    assert!(painted_behind(&h, "8.5", colors[0]));

    let path = save_dir("cf-heatmap-palette").join("heatmap.argos");
    h.state_mut().path = Some(path.clone());
    ctrl_s(&mut h);
    let mut reopened = start(vec![path]);
    assert_eq!(rules(&reopened), stored);
    show_window(&mut reopened, "Book1 - sample.csv");
    open_manager(&mut reopened);
    click(&mut reopened, "Edit Rule");
    assert!(reopened.query_by_label(name).is_some(), "the saved palette is selected");
    click(&mut reopened, "OK");
    assert_eq!(rules(&reopened), stored);
    assert!(reopened.state().doc.undo_label().is_none(), "confirming the existing rule adds no undo step");
}

#[test]
fn conditional_heatmap_file_palette_survives_edit_flip_and_reopen_without_the_file() {
    use argos_core::color::Color;
    use argos_core::condformat::heatmap::Mixing;

    let dir = save_dir("cf-heatmap-file-palette");
    let file = dir.join("Generated.pal");
    std::fs::write(&file, "JASC-PAL\r\n0100\r\n3\r\n3 7 11\r\n73 127 193\r\n250 240 230\r\n").unwrap();
    let palette = crate::dialogs::cond_format::load_palette_file(&file).unwrap();
    let mut h = start_book("cf-heatmap-file-palette");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Heatmap..."]);
    click(&mut h, "OK");
    // The native chooser's result goes through the production reader. Exercise the saved custom
    // colors through the real Manager and heatmap controls without opening a native file picker.
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Fixture palette", |project| {
        let Rule::Heatmap(heatmap) = &mut project.workbook_mut(book).unwrap().sheet_mut().cond_formats[0].rule else {
            panic!("expected a heatmap")
        };
        heatmap.mixing = Mixing::Palette(palette.clone());
    });
    settle(&mut h);
    open_manager(&mut h);
    click(&mut h, "Edit Rule");
    let _ = h.get_by_label("Generated.pal");
    click(&mut h, "Flip");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Edit conditional format"));
    let stored = rules(&h);
    let Rule::Heatmap(heatmap) = &stored[0].rule else { panic!("expected a heatmap") };
    assert_eq!(heatmap.mixing, Mixing::Palette(palette));
    assert!(heatmap.flip);
    click(&mut h, "Close");
    click_text(&mut h, "C(Y1)");
    assert!(painted_behind(&h, "2.5", Color::rgb(250, 240, 230)));
    assert!(painted_behind(&h, "8.5", Color::rgb(3, 7, 11)));

    let path = dir.join("heatmap.argos");
    h.state_mut().path = Some(path.clone());
    ctrl_s(&mut h);
    std::fs::remove_file(file).unwrap();
    let mut reopened = start(vec![path]);
    assert_eq!(rules(&reopened), stored);
    show_window(&mut reopened, "Book1 - sample.csv");
    open_manager(&mut reopened);
    click(&mut reopened, "Edit Rule");
    let _ = reopened.get_by_label("Generated.pal");
    click(&mut reopened, "OK");
    assert_eq!(rules(&reopened), stored);
    assert!(reopened.state().doc.undo_label().is_none());
}

#[test]
fn conditional_outliers_colour_the_value_outside_the_fences() {
    let mut h = start_book("cf-outliers");
    // The box-chart probe: 30 is the one outlier of column B by Origin's quartiles.
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Set values", |p| {
        let b = p.workbook_mut(book).unwrap();
        *b.sheet_mut().columns[1].numeric_mut().unwrap() =
            vec![4.0, 4.0, 5.0, 5.0, 5.0, 6.0, 6.0, 7.0, 7.0, 8.0, 8.0, 30.0];
    });
    settle(&mut h);
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Outliers..."]);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional outliers"));
    assert_eq!(rules(&h)[0].rule, Rule::outliers(), "IQR with Coef 1.5 by default");
    click_text(&mut h, "C(Y1)");
    assert_eq!(fill_behind(&h, "30"), Some(rgb(condformat::TOP_FILL)));
    assert_eq!(fill_behind(&h, "20.5"), None);
    // SD with a large Coef finds nothing.
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Remove Conditional Format"]);
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Outliers..."]);
    click(&mut h, "SD");
    click(&mut h, "OK");
    let r = rules(&h);
    assert!(matches!(r[0].rule, Rule::Outliers { method: condformat::OutlierMethod::Sd, coef, .. } if coef == 1.5));
}

#[test]
fn conditional_pareto_takes_its_rule_and_the_least_frequent_colours() {
    let mut h = start_book("cf-pareto");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Pareto..."]);
    h.get_by_value("Most Frequent N Items").click();
    settle(&mut h);
    click(&mut h, "Least Frequent N%");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional pareto"));
    let r = rules(&h);
    let Rule::Pareto { most, n, percent, colours } = r[0].rule else { panic!("{:?}", r[0].rule) };
    assert!(!most && percent && n == condformat::DEFAULT_N);
    assert_eq!(colours.fill, Some(condformat::BOTTOM_FILL), "least frequent takes the bottom colours");
}

fn open_manager(h: &mut Harness<'static, ArgosApp>) {
    menu_path(h, &["Worksheet", "Conditional Formatting", "Conditional Format Manager..."]);
}

/// Two rules on column B: Min Max (column-wise) under Top Bottom (the newer, on top).
fn two_rules(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start_book(tag);
    apply_column_wise(&mut h);
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Highlight Top Bottom..."]);
    click(&mut h, "OK");
    h
}

#[test]
fn the_manager_lists_moves_and_removes_formats_each_as_one_undo_step() {
    let mut h = two_rules("cf-manager");
    open_manager(&mut h);
    assert!(h.state().cond_manager.is_some());
    // The rule column says what each format does, the top rule first.
    let _ = h.get_by_label("Top 10 Items");
    let _ = h.get_by_label("Highlight Min Max, column-wise");
    assert!(matches!(rules(&h)[0].rule, Rule::TopBottom { .. }));
    // The first row is selected: move it down.
    click(&mut h, "Move Down");
    assert_eq!(h.state().doc.undo_label(), Some("Move conditional format down"));
    assert!(matches!(rules(&h)[0].rule, Rule::MinMax { .. }));
    assert!(matches!(rules(&h)[1].rule, Rule::TopBottom { .. }));
    // The moved row stays selected: remove it.
    click(&mut h, "Remove");
    assert_eq!(h.state().doc.undo_label(), Some("Remove conditional format"));
    assert_eq!(rules(&h).len(), 1);
    assert!(matches!(rules(&h)[0].rule, Rule::MinMax { .. }));
    // Undo brings it back, and the list follows.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    settle(&mut h);
    assert_eq!(rules(&h).len(), 2);
    let _ = h.get_by_label("Top 10 Items");
    click(&mut h, "Close");
    assert!(h.state().cond_manager.is_none());
}

fn four_manager_rules(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = two_rules(tag);
    let book = project(&h).workbooks().next().unwrap().id;
    let two = rules(&h);
    let mut four = vec![two[0].clone(), two[1].clone(), two[0].clone(), two[1].clone()];
    for (i, rule) in four.iter_mut().enumerate() {
        rule.name = format!("Rule {}", i + 1);
    }
    h.state_mut().doc.apply("Prepare manager rules", |p| {
        p.workbook_mut(book).unwrap().sheets[0].cond_formats = four;
    });
    open_manager(&mut h);
    h
}

#[test]
fn manager_row_drag_moves_priority_and_selection_with_one_undo_step() {
    let mut h = four_manager_rules("cf-manager-row-drag");
    let original = rules(&h);
    let before = serde_json::to_value(project(&h)).unwrap();
    let revision = h.state().doc.revision();
    assert!(h.query_by_label("Move Rule 1").is_some(), "Conditional Format Manager needs a row drag handle");
    let from = h.get_by_label("Move Rule 1").rect().center();
    let to = h.get_by_label("Rule 4").rect().center();
    drag(&mut h, from, to);
    let expected = vec![original[1].clone(), original[2].clone(), original[3].clone(), original[0].clone()];
    assert_eq!(rules(&h), expected, "intervening rules retain their relative priority");
    assert_eq!(h.state().doc.revision(), revision + 1);
    assert_eq!(h.state().doc.undo_label(), Some("Move conditional format"));

    click(&mut h, "Remove");
    assert_eq!(rules(&h), expected[..3], "selection follows the moved rule");
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(rules(&h), expected);
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(serde_json::to_value(project(&h)).unwrap(), before);
    h.state_mut().doc.redo();
    settle(&mut h);
    assert_eq!(rules(&h), expected);

    let revision = h.state().doc.revision();
    let from = h.get_by_label("Move Rule 1").rect().center();
    let to = h.get_by_label("Rule 2").rect().center();
    drag(&mut h, from, to);
    assert_eq!(rules(&h), original, "a long upward move also inserts rather than swaps");
    assert_eq!(h.state().doc.revision(), revision + 1);
    assert_eq!(serde_json::to_value(project(&h)).unwrap(), before);
}

fn begin_manager_drag(h: &mut Harness<'static, ArgosApp>, from: egui::Pos2, to: egui::Pos2) {
    h.event(egui::Event::PointerMoved(from));
    h.step();
    h.event(egui::Event::PointerButton {
        pos: from,
        button: egui::PointerButton::Primary,
        pressed: true,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    h.event(egui::Event::PointerMoved(from.lerp(to, 0.5)));
    h.step();
    h.event(egui::Event::PointerMoved(to));
    h.step();
    assert!(egui::DragAndDrop::has_any_payload(&h.ctx), "the grip starts an actual drag");
}

fn release_manager_drag(h: &mut Harness<'static, ArgosApp>, to: egui::Pos2) {
    h.event(egui::Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: egui::Modifiers::NONE,
    });
    h.step();
    settle(h);
}

#[test]
fn manager_same_row_outside_and_escape_drops_preserve_project_and_history() {
    let mut h = four_manager_rules("cf-manager-drag-cancel");
    let before = serde_json::to_value(project(&h)).unwrap();
    let revision = h.state().doc.revision();
    let label = h.state().doc.undo_label().map(str::to_owned);
    for same_row in [true, false] {
        let from = h.get_by_label("Move Rule 1").rect().center();
        let to = if same_row { h.get_by_label("Rule 1").rect().center() } else { egui::pos2(-50.0, -50.0) };
        drag(&mut h, from, to);
        assert_eq!(serde_json::to_value(project(&h)).unwrap(), before);
        assert_eq!(h.state().doc.revision(), revision);
        assert_eq!(h.state().doc.undo_label(), label.as_deref());
    }
    let from = h.get_by_label("Move Rule 1").rect().center();
    let to = h.get_by_label("Rule 4").rect().center();
    begin_manager_drag(&mut h, from, to);
    h.key_press(egui::Key::Escape);
    release_manager_drag(&mut h, to);
    assert_eq!(serde_json::to_value(project(&h)).unwrap(), before);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(h.state().doc.undo_label(), label.as_deref());
}

#[test]
fn manager_discards_a_drag_after_another_edit_changes_rule_indices() {
    let mut h = four_manager_rules("cf-manager-stale-drag");
    let book = project(&h).workbooks().next().unwrap().id;
    let from = h.get_by_label("Move Rule 1").rect().center();
    let to = h.get_by_label("Rule 4").rect().center();
    begin_manager_drag(&mut h, from, to);
    h.state_mut().doc.apply("Concurrent format reorder", |p| {
        p.workbook_mut(book).unwrap().sheets[0].cond_formats.swap(0, 1);
    });
    h.step();
    let after_edit = serde_json::to_value(project(&h)).unwrap();
    let revision = h.state().doc.revision();
    release_manager_drag(&mut h, to);
    assert_eq!(serde_json::to_value(project(&h)).unwrap(), after_edit, "a stale source index cannot move another rule");
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(h.state().doc.undo_label(), Some("Concurrent format reorder"));
}

#[test]
fn the_manager_renames_a_format_by_double_click() {
    let mut h = two_rules("cf-manager-rename");
    open_manager(&mut h);
    let name = rules(&h)[0].name.clone();
    let at = h.query_all_by_label(&name).next().unwrap().rect().center();
    double_click_at(&mut h, at);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("Peaks".to_string()));
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(rules(&h)[0].name, "Peaks");
    assert_eq!(h.state().doc.undo_label(), Some("Rename conditional format"));
    assert!(matches!(rules(&h)[0].rule, Rule::TopBottom { .. }), "only the name changed");
}

fn edit_range(h: &mut Harness<'static, ArgosApp>, text: &str) {
    let at = h.get_by_label("B; rows 1 to end").rect().center();
    double_click_at(h, at);
    assert!(h.query_by_label("Conditional format range").is_some());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.into()));
    settle(h);
}

#[test]
fn the_manager_changes_a_typed_range_and_undo_restores_its_cells() {
    let mut h = start_book("cf-manager-range");
    apply_column_wise(&mut h);
    let before = rules(&h);
    let column = sheet(&h).columns[2].id;
    open_manager(&mut h);
    edit_range(&mut h, "C[2]:C[4]");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let after = rules(&h);
    assert_eq!(after[0].range, condformat::CondRange { columns: vec![column], first_row: 1, last_row: Some(3) });
    assert_eq!(after[0].name, before[0].name);
    assert_eq!(after[0].rule, before[0].rule);
    assert_eq!(h.state().doc.undo_label(), Some("Change conditional format range"));
    assert!(h.query_by_label("C; rows 2 to 4").is_some());
    click(&mut h, "Close");
    assert_eq!(fill_behind(&h, "30.5"), None);
    assert_eq!(fill_behind(&h, "20.5"), Some(rgb(condformat::MAX_FILL)));
    assert_eq!(fill_behind(&h, "0.5"), Some(rgb(condformat::MIN_FILL)));

    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    settle(&mut h);
    assert_eq!(rules(&h), before);
    assert_eq!(fill_behind(&h, "20.5"), None);
    click_text(&mut h, "C(Y1)");
    assert_eq!(fill_behind(&h, "2.5"), Some(rgb(condformat::MIN_FILL)));
}

#[test]
fn a_selection_on_the_worksheet_becomes_the_range_being_edited() {
    let mut h = start_book("cf-manager-pick");
    apply_column_wise(&mut h);
    let before = rules(&h);
    let column = sheet(&h).columns[2].id;
    open_manager(&mut h);

    // Without an open range editor a selection changes nothing, and it is not picked up later either.
    select_in_state(&mut h, Sel::Cells { anchor: (0, 0), end: (0, 1) });
    settle(&mut h);
    let at = h.get_by_label("B; rows 1 to end").rect().center();
    double_click_at(&mut h, at);
    let typed = |h: &Harness<'static, ArgosApp>| h.get_by_label("Conditional format range").value().unwrap();
    assert_eq!(typed(&h), "B");

    // A block drawn from its lower end, then a whole column from its head.
    select_in_state(&mut h, Sel::Cells { anchor: (2, 2), end: (1, 1) });
    settle(&mut h);
    assert_eq!(typed(&h), "B[2]:C[3]");
    // The window stands over the sheet: drag it aside to reach the column's head.
    let title = egui::pos2(537.0, 98.0);
    h.drag_at(title);
    settle(&mut h);
    h.hover_at(title + egui::vec2(0.0, 400.0));
    settle(&mut h);
    h.drop_at(title + egui::vec2(0.0, 400.0));
    settle(&mut h);
    click_text(&mut h, "C(Y1)");
    assert_eq!(typed(&h), "C");
    select_in_state(&mut h, Sel::Cells { anchor: (2, 1), end: (2, 2) });
    settle(&mut h);
    assert_eq!(typed(&h), "C[2]:C[3]");
    assert_eq!(rules(&h), before, "nothing is applied before Enter");

    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let after = rules(&h);
    assert_eq!(after[0].range, condformat::CondRange { columns: vec![column], first_row: 1, last_row: Some(2) });
    assert_eq!((&after[0].name, &after[0].rule), (&before[0].name, &before[0].rule));
    assert_eq!(h.state().doc.undo_label(), Some("Change conditional format range"));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    settle(&mut h);
    assert_eq!(rules(&h), before);
}

/// Releasing the mouse on a cell takes the keyboard focus from the range box; Enter must still apply the pick.
#[test]
fn a_clicked_cell_is_applied_by_enter_and_the_editor_keeps_the_keyboard() {
    let mut h = start_book("cf-manager-pick-click");
    apply_column_wise(&mut h);
    let column = sheet(&h).columns[2].id;
    open_manager(&mut h);
    let title = egui::pos2(537.0, 98.0);
    h.drag_at(title);
    settle(&mut h);
    h.hover_at(title + egui::vec2(0.0, 400.0));
    settle(&mut h);
    h.drop_at(title + egui::vec2(0.0, 400.0));
    settle(&mut h);
    let at = h.get_by_label("B; rows 1 to end").rect().center();
    double_click_at(&mut h, at);
    let typed = |h: &Harness<'static, ArgosApp>| h.get_by_label("Conditional format range").value().unwrap();

    let press_and_release = |h: &mut Harness<'static, ArgosApp>, text: &str| {
        let at = grid_text(h, text).rect().center();
        h.drag_at(at);
        settle(h);
        h.drop_at(at);
        settle(h);
    };
    press_and_release(&mut h, "20.5");
    assert_eq!(typed(&h), "C[2]");
    // The same cell again, which changes no selection, and then typing goes on in the box.
    press_and_release(&mut h, "20.5");
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("C[2]:C[3]".into()));
    settle(&mut h);
    assert_eq!(typed(&h), "C[2]:C[3]");
    press_and_release(&mut h, "20.5");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let range = &rules(&h)[0].range;
    assert_eq!(*range, condformat::CondRange { columns: vec![column], first_row: 1, last_row: Some(2) });
}

#[test]
fn a_selection_replaces_an_invalid_typed_range_and_escape_still_discards_it() {
    let mut h = start_book("cf-manager-pick-escape");
    apply_column_wise(&mut h);
    let (before, revision) = (rules(&h), h.state().doc.revision());
    open_manager(&mut h);
    edit_range(&mut h, "Z[9]");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.query_by_label("Enter a valid range on this worksheet.").is_some());
    select_in_state(&mut h, Sel::Cells { anchor: (1, 0), end: (1, 1) });
    settle(&mut h);
    assert!(h.query_by_label("Enter a valid range on this worksheet.").is_none());
    assert_eq!(h.get_by_label("Conditional format range").value().unwrap(), "B[1]:B[2]");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label("Conditional format range").is_none());
    assert_eq!((rules(&h), h.state().doc.revision()), (before, revision));
}

#[test]
fn the_manager_keeps_an_invalid_range_in_the_editor_until_escape() {
    let mut h = start_book("cf-manager-bad-range");
    apply_column_wise(&mut h);
    let revision = h.state().doc.revision();
    let before = rules(&h);
    open_manager(&mut h);
    edit_range(&mut h, "B[4]:C[2]");
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert!(h.query_by_label("Conditional format range").is_some());
    assert!(h.query_by_label("Enter a valid range on this worksheet.").is_some());
    assert_eq!(h.state().doc.revision(), revision);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.query_by_label("Conditional format range").is_none());
    assert_eq!(rules(&h), before);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn edit_rule_reopens_the_rules_window_filled_in_and_replaces_it_in_place() {
    let mut h = two_rules("cf-manager-edit");
    open_manager(&mut h);
    click(&mut h, "Edit Rule");
    assert!(h.state().cond_format.is_some(), "the Highlight Top Bottom window opens");
    // Its settings are the rule's: switch the mode and keep everything else.
    h.get_by_value("Top N Items").click();
    settle(&mut h);
    click(&mut h, "Bottom N%");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Edit conditional format"));
    let r = rules(&h);
    assert_eq!(r.len(), 2, "replaced, not added");
    assert!(matches!(r[0].rule, Rule::TopBottom { top: false, percent: true, .. }), "{:?}", r[0].rule);
    assert!(matches!(r[1].rule, Rule::MinMax { .. }));
    let _ = h.get_by_label("Bottom 10%");
    // OK with nothing changed adds no undo step.
    click(&mut h, "Edit Rule");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Edit conditional format"));
    h.state_mut().doc.undo();
    assert!(matches!(rules(&h)[0].rule, Rule::TopBottom { top: true, percent: false, .. }));
}

/// Opens Conditional Highlight on column B and picks Custom with `condition`.
fn highlight_custom(h: &mut Harness<'static, ArgosApp>, condition: &str) {
    click_text(h, "B(Y1)");
    menu_path(h, &["Worksheet", "Conditional Formatting", "Conditional Highlight..."]);
    h.get_by_value("Equal to").click();
    settle(h);
    click(h, "Custom");
    h.query_all_by_role(egui::accesskit::Role::TextInput).last().expect("the Custom box").click();
    settle(h);
    h.event(egui::Event::Text(condition.to_string()));
    settle(h);
    click(h, "OK");
}

#[test]
fn conditional_highlight_colours_the_cells_meeting_a_custom_condition() {
    let mut h = start_book("cf-highlight");
    highlight_custom(&mut h, "x > 5");
    assert!(h.state().cond_format.is_none(), "OK closed the window");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional highlight"));
    let r = rules(&h);
    assert!(
        matches!(&r[0].rule, Rule::Highlight { first: condformat::highlight::Cond::Custom(c), second: None, .. } if c == "x > 5"),
        "{:?}",
        r[0].rule
    );
    click_text(&mut h, "C(Y1)");
    assert_eq!(fill_behind(&h, "6.5"), Some(rgb(condformat::MAX_FILL)), "Origin's default Background");
    assert_eq!(fill_behind(&h, "8.5"), Some(rgb(condformat::MAX_FILL)));
    assert_eq!(fill_behind(&h, "4.5"), None);
    // The Manager describes it.
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Format Manager..."]);
    let _ = h.get_by_label("Highlight custom: x > 5");
}

#[test]
fn a_custom_condition_that_cannot_be_used_keeps_the_window_open() {
    let mut h = start_book("cf-highlight-bad");
    highlight_custom(&mut h, "y > 1");
    assert!(h.state().cond_format.is_some(), "the window stays open");
    assert!(rules(&h).is_empty());
    let _ = h.get_by_label("Custom: unknown name 'y': the condition can use x, the cell's value");
}

#[test]
fn conditional_highlight_defaults_are_origins() {
    let mut h = start_book("cf-highlight-default");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Highlight..."]);
    click(&mut h, "OK");
    assert_eq!(rules(&h)[0].rule, Rule::highlight(), "equal to 0, no join, wcolor's colours");
}

#[test]
fn conditional_highlight_colours_the_whole_row_of_a_match() {
    let mut h = start_book("cf-highlight-row");
    // Column up (B) is 2.5, 4.5, 6.5, 8.5: x > 5 matches the last two rows.
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Highlight..."]);
    h.get_by_value("Equal to").click();
    settle(&mut h);
    click(&mut h, "Custom");
    h.query_all_by_role(egui::accesskit::Role::TextInput).last().expect("the Custom box").click();
    settle(&mut h);
    h.event(egui::Event::Text("x > 5".to_string()));
    settle(&mut h);
    click(&mut h, "Color Whole Row");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional highlight"));
    assert!(matches!(&rules(&h)[0].rule, Rule::Highlight { extend: true, .. }), "{:?}", rules(&h)[0].rule);
    // The rows of 6.5 and 8.5 are coloured in every column, the rows of 2.5 and 4.5 are not.
    // Column up stays selected, so its cells show the selection, not the colour: check down.
    settle(&mut h);
    assert_eq!(fill_behind(&h, "10.5"), Some(rgb(condformat::MAX_FILL)), "down, the other column");
    assert_eq!(fill_behind(&h, "0.5"), Some(rgb(condformat::MAX_FILL)), "the row of 8.5");
    assert_eq!(fill_behind(&h, "30.5"), None, "the row of 2.5 does not match");
    assert_eq!(fill_behind(&h, "20.5"), None, "the row of 4.5 does not match");
    // Edit Rule loads the box as ticked: OK without a change adds no undo step.
    open_manager(&mut h);
    click(&mut h, "Edit Rule");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional highlight"), "no second step");
    assert!(matches!(&rules(&h)[0].rule, Rule::Highlight { extend: true, .. }));
    // One undo removes the rule.
    h.state_mut().doc.undo();
    assert!(rules(&h).is_empty());
}

/// A CSV whose first column holds the dates 2024-01-01 to 2024-01-05 and whose second holds 10 to 50.
fn dates_file(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("dates.csv");
    std::fs::write(&path, "day,value\n2024-01-01,10\n2024-01-02,20\n2024-01-03,30\n2024-01-04,40\n2024-01-05,50\n")
        .unwrap();
    path
}

/// Opens Conditional Highlight on the date column A, picks `name` and types `value` in its box.
fn date_condition(h: &mut Harness<'static, ArgosApp>, name: &str, value: &str) {
    click_text(h, "A(X1)");
    menu_path(h, &["Worksheet", "Conditional Formatting", "Conditional Highlight..."]);
    h.get_by_value("Equal to").click();
    settle(h);
    click(h, name);
    let text_box = h.query_all_by_role(egui::accesskit::Role::TextInput).last().expect("the value box");
    text_box.click();
    settle(h);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(value.to_string()));
    settle(h);
}

/// The texts of the value boxes of the window, in order.
fn value_boxes(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    h.query_all_by_role(egui::accesskit::Role::TextInput)
        .map(|n| n.accesskit_node().value().unwrap_or_default().to_string())
        .collect()
}

#[test]
fn conditional_highlight_between_and_a_new_second_condition_start_at_the_range_dates() {
    let mut h = start(vec![dates_file("cf-highlight-dates-seed")]);
    show_window(&mut h, "Book1 - dates.csv");
    click_text(&mut h, "A(X1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Highlight..."]);
    h.get_by_value("Equal to").click();
    settle(&mut h);
    click(&mut h, "Between");
    // The two boxes of Between hold the range's first and last dates, not 1900 or 0.
    let boxes = value_boxes(&h);
    assert_eq!(boxes[boxes.len() - 2..], ["2024-01-01", "2024-01-05"], "{boxes:?}");
    h.get_by_value("None").click();
    settle(&mut h);
    click(&mut h, "And");
    // The new second condition starts at the first date too.
    assert_eq!(value_boxes(&h).last().map(String::as_str), Some("2024-01-01"));
    click(&mut h, "OK");
    let (lo, hi) = (
        argos_core::datetime::parse("2024-01-01", Default::default()).unwrap().value,
        argos_core::datetime::parse("2024-01-05", Default::default()).unwrap().value,
    );
    assert!(
        matches!(&rules(&h)[0].rule, Rule::Highlight { first: condformat::highlight::Cond::Between(a, b), second: Some((_, condformat::highlight::Cond::Equal(c))), .. } if *a == lo && *b == hi && *c == lo),
        "{:?}",
        rules(&h)[0].rule
    );
}

#[test]
fn a_number_column_still_offers_greater_than_and_a_number_value() {
    let mut h = start(vec![dates_file("cf-highlight-numbers")]);
    show_window(&mut h, "Book1 - dates.csv");
    click_text(&mut h, "B(Y1)");
    menu_path(&mut h, &["Worksheet", "Conditional Formatting", "Conditional Highlight..."]);
    h.get_by_value("Equal to").click();
    settle(&mut h);
    let _ = h.get_by_label("Greater than");
    assert!(h.query_by_label("After").is_none(), "the date names are for date columns only");
    click(&mut h, "Greater than");
    click(&mut h, "OK");
    assert!(
        matches!(&rules(&h)[0].rule, Rule::Highlight { first: condformat::highlight::Cond::Greater(v), second: None, .. } if *v == 0.0),
        "{:?}",
        rules(&h)[0].rule
    );
}

#[test]
fn conditional_highlight_takes_dates_on_date_columns() {
    let mut h = start(vec![dates_file("cf-highlight-dates")]);
    show_window(&mut h, "Book1 - dates.csv");
    date_condition(&mut h, "After", "2024-01-03");
    click(&mut h, "OK");
    assert!(h.state().cond_format.is_none(), "OK closed the window");
    let day = argos_core::datetime::parse("2024-01-03", Default::default()).unwrap().value;
    assert!(
        matches!(&rules(&h)[0].rule, Rule::Highlight { first: condformat::highlight::Cond::Greater(v), second: None, .. } if *v == day),
        "{:?}",
        rules(&h)[0].rule
    );
    // Only the dates of 4 and 5 are after 2024-01-03. Column A is selected, so its cells show the
    // selection: look at the dates from column B's selection instead.
    click_text(&mut h, "B(Y1)");
    settle(&mut h);
    assert_eq!(fill_behind(&h, "2024-01-04"), Some(rgb(condformat::MAX_FILL)));
    assert_eq!(fill_behind(&h, "2024-01-05"), Some(rgb(condformat::MAX_FILL)));
    assert_eq!(fill_behind(&h, "2024-01-03"), None);
}

#[test]
fn a_date_condition_that_is_no_date_keeps_the_window_open() {
    let mut h = start(vec![dates_file("cf-highlight-nodate")]);
    show_window(&mut h, "Book1 - dates.csv");
    date_condition(&mut h, "After", "abc");
    click(&mut h, "OK");
    assert!(h.state().cond_format.is_some(), "the window stays open");
    assert!(rules(&h).is_empty());
    let _ = h.get_by_label("Type a date such as 2024-01-31");
}

#[test]
fn edit_rule_of_a_date_condition_shows_the_date_and_adds_no_step() {
    let mut h = start(vec![dates_file("cf-highlight-dates-edit")]);
    show_window(&mut h, "Book1 - dates.csv");
    date_condition(&mut h, "After", "2024-01-03");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional highlight"));
    open_manager(&mut h);
    let _ = h.get_by_label("Highlight after 2024-01-03");
    click(&mut h, "Edit Rule");
    assert_eq!(value_boxes(&h).last().map(String::as_str), Some("2024-01-03"), "the box shows the date");
    click(&mut h, "OK");
    assert_eq!(h.state().doc.undo_label(), Some("Conditional highlight"), "no edit step");
    assert_eq!(rules(&h).len(), 1);
}

#[test]
fn edit_rule_of_a_text_or_custom_condition_starts_its_dates_at_the_range() {
    use condformat::highlight::Cond;
    for (tag, name, text) in [("contains", "Text that contains", "2024"), ("custom", "Custom", "x > 0")] {
        let mut h = start(vec![dates_file(&format!("cf-highlight-dates-{tag}"))]);
        show_window(&mut h, "Book1 - dates.csv");
        date_condition(&mut h, name, text);
        click(&mut h, "OK");
        open_manager(&mut h);
        click(&mut h, "Edit Rule");
        h.get_by_value(name).click();
        settle(&mut h);
        click(&mut h, "After");
        assert_eq!(value_boxes(&h).last().map(String::as_str), Some("2024-01-01"), "{name}");
        click(&mut h, "OK");
        let first = argos_core::datetime::date_value(2024, 1, 1).unwrap();
        assert!(
            matches!(&rules(&h)[0].rule, Rule::Highlight { first: Cond::Greater(v), .. } if *v == first),
            "{:?}",
            rules(&h)[0].rule
        );
    }
}

#[test]
fn edit_rule_from_another_sheet_starts_the_second_condition_at_the_range_dates() {
    let mut h = start(vec![dates_file("cf-highlight-dates-other-sheet")]);
    show_window(&mut h, "Book1 - dates.csv");
    date_condition(&mut h, "After", "2024-01-03");
    click(&mut h, "OK");
    open_manager(&mut h);
    // The Manager stays on the first sheet when another one is chosen.
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Second sheet", |p| {
        let b = p.workbook_mut(book).unwrap();
        b.sheets.push(argos_core::Worksheet::new("Sheet2"));
        b.active_sheet = 1;
    });
    settle(&mut h);
    click(&mut h, "Edit Rule");
    h.get_by_value("None").click();
    settle(&mut h);
    click(&mut h, "And");
    assert_eq!(value_boxes(&h).last().map(String::as_str), Some("2024-01-01"));
    click(&mut h, "OK");
    assert!(h.state().cond_format.is_none(), "OK closed the window");
}

#[test]
fn pivot_table_counts_into_a_new_sheet_as_one_undo_step() {
    let mut h = start_book("pivot");
    // A(X) 1..4 as rows, B as columns: every combination appears once.
    menu_path(&mut h, &["Worksheet", "Pivot Table..."]);
    assert!(h.state().pivot.is_some());
    click(&mut h, "Row Totals");
    click(&mut h, "OK");
    assert!(h.state().pivot.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Pivot table"));
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets.len(), 2);
    let p = &b.sheets[1];
    assert_eq!(p.name, "Pivot1");
    assert_eq!(b.active_sheet, 1, "the new sheet is shown");
    // Label column, four value columns (2.5, 4.5, 6.5, 8.5 in Comments), the row total.
    assert_eq!(p.columns.len(), 6);
    assert_eq!(p.columns[1].comments, "2.5");
    assert_eq!(p.columns[5].comments, "Total_t", "Origin 2016 names it Total_<row source> (T276)");
    assert_eq!(p.columns[5].numeric().unwrap(), &[1.0, 1.0, 1.0, 1.0]);
    h.state_mut().doc.undo();
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), 1);
}

#[test]
fn pivot_table_combines_small_values_into_a_parameter_row() {
    let mut h = start_book("pivotothers");
    menu_path(&mut h, &["Worksheet", "Pivot Table..."]);
    // Combine Direction None shows none of the rest.
    assert!(h.query_by_label("Mode").is_none());
    let pick = |h: &mut Harness<'static, ArgosApp>, shown: &str, item: &str| {
        // Normalize also shows "None": Combine Direction is the lower of the two.
        h.get_all_by(|n| n.role() == egui::accesskit::Role::ComboBox && n.value().as_deref() == Some(shown))
            .last()
            .expect("a box showing this")
            .click();
        h.run_steps(3);
        // "Column" is also a menu of the menu bar; the list of the box comes after it.
        h.get_all_by_label(item).last().expect("the item").click();
        h.run_steps(3);
    };
    pick(&mut h, "Comments", "User Defined Parameters");
    pick(&mut h, "None", "Column");
    pick(&mut h, "By Percent of Grand Total", "Top N of Grand Total");
    // A leftover entry in a box that is no longer shown does not stop OK.
    pick(&mut h, "Top N of Grand Total", "By Percent of Grand Total");
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Percent").click();
    h.run_steps(2);
    type_into_text_window(&mut h, "abc", false);
    pick(&mut h, "Column", "None");
    assert!(h.query_by_label("Percent").is_none());
    click(&mut h, "OK");
    assert!(h.state().pivot.is_none(), "the hidden entry is not read");
    h.state_mut().doc.undo();
    h.run_steps(3);
    menu_path(&mut h, &["Worksheet", "Pivot Table..."]);
    pick(&mut h, "Comments", "User Defined Parameters");
    pick(&mut h, "None", "Column");
    pick(&mut h, "By Percent of Grand Total", "Top N of Grand Total");
    // OK without N says so and keeps the window.
    click(&mut h, "OK");
    assert!(h.state().pivot.is_some());
    let _ = h.get_by_label_contains("give N");
    let type_in = |h: &mut Harness<'static, ArgosApp>, name: &str, text: &str, replace: bool| {
        h.get_by_role_and_label(egui::accesskit::Role::TextInput, name).click();
        h.run_steps(2);
        type_into_text_window(h, text, replace);
    };
    type_in(&mut h, "Top N", "3", false);
    type_in(&mut h, "Column Label", "Rest", true);
    type_in(&mut h, "Column Source Extra Values", "99", false);
    click(&mut h, "OK");
    assert!(h.state().pivot.is_none());
    let b = project(&h).workbooks().next().unwrap();
    let p = &b.sheets[1];
    let keys: Vec<&str> = p.columns[1..].iter().map(|c| c.params["up"].as_str()).collect();
    assert_eq!(keys, ["2.5", "4.5", "6.5", "99", "Rest"]);
}

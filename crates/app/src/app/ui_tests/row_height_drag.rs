//! Row height with the mouse (T819): the bottom border of a row number, dragged or double clicked.

use super::*;
use argos_core::cellformat::{CellFormat, FormatTarget};
use argos_core::sheet_print::RowHeights;
use argos_core::{ColumnData, Frozen, Worksheet};
use std::num::NonZeroU16;

/// 60 rows and 8 columns; the value at row r, column c (0-based) is (r + 1) * 100 + c + 1 and names its place.
fn start_rows(tag: &str) -> Harness<'static, ArgosApp> {
    start_table(tag, 8)
}

fn start_table(tag: &str, columns: usize) -> Harness<'static, ArgosApp> {
    let path = data_file(tag);
    let mut text = (0..columns).map(|c| format!("c{c}")).collect::<Vec<_>>().join(",");
    for r in 1..=60 {
        text.push('\n');
        text.push_str(&(1..=columns).map(|c| (r * 100 + c).to_string()).collect::<Vec<_>>().join(","));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    show_window(&mut h, "Book1 - sample.csv");
    h
}

fn change(h: &mut Harness<'static, ArgosApp>, change: impl FnOnce(&mut Worksheet)) {
    let book = project(h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Prepare", |p| change(p.workbook_mut(book).unwrap().sheet_mut()));
    settle(h);
}

fn set_heights(h: &mut Harness<'static, ArgosApp>, rows: std::ops::Range<usize>, px: u16) {
    change(h, |s| s.row_sizes.set_runs(&[(rows, NonZeroU16::new(px))]));
}

fn font(h: &mut Harness<'static, ArgosApp>, row: usize, pt: f32) {
    let b = column_id(h, "B");
    change(h, |s| {
        let size = CellFormat { size_pt: Some(pt), ..Default::default() };
        s.apply_cell_format(FormatTarget::cells(vec![b], row, Some(row)), size);
    });
}

fn select(h: &mut Harness<'static, ArgosApp>, sel: Sel) {
    h.state_mut().books.values_mut().next().unwrap().sel = sel;
    settle(h);
}

/// The set heights of the first rows; 0 where a row has none.
fn set(h: &Harness<'static, ArgosApp>, rows: usize) -> Vec<u32> {
    let sizes = RowHeights::constant(0.0).with_sizes(&sheet(h).row_sizes, 1.0);
    (0..rows).map(|r| sizes.height(r) as u32).collect()
}

/// The screen y of the middle of a row (1-based), from the cell in column A.
fn middle(h: &Harness<'static, ArgosApp>, row: usize) -> f32 {
    text_pos(h, &(row * 100 + 1).to_string()).y
}

/// A point on the border at the bottom of a row number, 2 px above it, for a row that is `height` high.
fn border(h: &Harness<'static, ArgosApp>, row: usize, height: f32) -> egui::Pos2 {
    egui::pos2(text_pos(h, "Long Name").x, middle(h, row) + height / 2.0 - 2.0)
}

/// The border of a row when all rows are `height` high, for rows too low for their text: from the last label row.
fn low_border(h: &Harness<'static, ArgosApp>, row: usize, height: f32) -> egui::Pos2 {
    let first = text_pos(h, "F(x)=").y + 8.0;
    egui::pos2(text_pos(h, "Long Name").x, first + row as f32 * height - height / 8.0)
}

fn down(by: f32) -> egui::Vec2 {
    egui::vec2(0.0, by)
}

fn button(h: &mut Harness<'static, ArgosApp>, pos: egui::Pos2, pressed: bool) {
    let button = egui::PointerButton::Primary;
    h.event(egui::Event::PointerButton { pos, button, pressed, modifiers: egui::Modifiers::NONE });
    h.step();
}

fn move_to(h: &mut Harness<'static, ArgosApp>, to: egui::Pos2) {
    h.event(egui::Event::PointerMoved(to));
    h.step();
}

/// The height beside the pointer during a drag.
fn told(h: &Harness<'static, ArgosApp>) -> Option<String> {
    fn walk(shape: &egui::Shape) -> Option<String> {
        match shape {
            egui::Shape::Text(t) if t.galley.text().ends_with(" px") => Some(t.galley.text().to_string()),
            egui::Shape::Vec(v) => v.iter().find_map(walk),
            _ => None,
        }
    }
    h.output().shapes.iter().find_map(|s| walk(&s.shape))
}

/// Presses at `from` and moves to `to` without letting go.
fn hold(h: &mut Harness<'static, ArgosApp>, from: egui::Pos2, to: egui::Pos2) {
    move_to(h, from);
    button(h, from, true);
    move_to(h, from.lerp(to, 0.5));
    move_to(h, to);
    // egui takes a press for a drag after 6 pixels; the row follows from the next frame on.
    h.step();
}

fn undo_label<'a>(h: &'a Harness<'static, ArgosApp>) -> Option<&'a str> {
    h.state().doc.undo_label()
}

fn shows(h: &Harness<'static, ArgosApp>, text: &str) -> bool {
    fn walk(shape: &egui::Shape, text: &str) -> bool {
        match shape {
            egui::Shape::Text(t) => t.galley.text() == text,
            egui::Shape::Vec(v) => v.iter().any(|s| walk(s, text)),
            _ => false,
        }
    }
    h.output().shapes.iter().any(|s| walk(&s.shape, text))
}

#[test]
fn dragging_the_border_of_a_row_number_sets_the_height_of_that_row_in_one_undo_step() {
    let mut h = start_rows("rh-drag");
    let before = project(&h).clone();
    let (y3, y4, y9) = (middle(&h, 3), middle(&h, 4), middle(&h, 9));
    let from = border(&h, 3, 16.0);
    hold(&mut h, from, from + down(20.0));
    assert_eq!(told(&h).as_deref(), Some("36 px"), "the height is beside the pointer");
    assert_eq!(project(&h), &before, "nothing changes before the button is let go");
    assert_eq!(middle(&h, 4), y4);
    button(&mut h, from + down(20.0), false);
    settle(&mut h);
    assert_eq!(told(&h), None);
    assert_eq!(set(&h, 5), [0, 0, 36, 0, 0]);
    assert_eq!((middle(&h, 3), middle(&h, 4), middle(&h, 9)), (y3 + 10.0, y4 + 20.0, y9 + 20.0));
    assert_eq!(undo_label(&h), Some("Row height"));
    assert_eq!(cells(&h), Sel::None, "a drag does not select");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before, "one step");
    menu(&mut h, "Edit", "Redo");
    assert_eq!(set(&h, 4), [0, 0, 36, 0]);
}

#[test]
fn a_press_a_drag_back_and_escape_change_nothing() {
    let mut h = start_rows("rh-nothing");
    let before = project(&h).clone();
    let from = border(&h, 3, 16.0);
    drag(&mut h, from, from + down(0.0));
    hold(&mut h, from, from + down(30.0));
    move_to(&mut h, from);
    button(&mut h, from, false);
    settle(&mut h);
    assert_eq!(project(&h), &before, "back at the old height");
    // Held longer than a click, without moving.
    move_to(&mut h, from);
    button(&mut h, from, true);
    h.run_steps(60);
    button(&mut h, from, false);
    settle(&mut h);
    assert_eq!(project(&h), &before);

    // Escape ends only the drag: the text typed in a cell stays, and so does its editor.
    pause(&mut h);
    let at = text_pos(&h, "502");
    double_click_at(&mut h, at);
    assert!(book_ui(&h).editing.is_some());
    h.event(egui::Event::Text("7".into()));
    settle(&mut h);
    let typed = book_ui(&h).editing.clone().expect("the editor is open");
    let from = border(&h, 3, 16.0);
    let undo = undo_label(&h).map(str::to_string);
    hold(&mut h, from, from + down(30.0));
    assert_eq!(told(&h).as_deref(), Some("46 px"));
    h.key_press(egui::Key::Escape);
    h.step();
    h.step();
    assert_eq!(told(&h), None);
    assert_eq!(set(&h, 4), [0; 4]);
    move_to(&mut h, from + down(40.0));
    button(&mut h, from + down(40.0), false);
    settle(&mut h);
    assert_eq!((set(&h, 4), undo_label(&h)), (vec![0; 4], undo.as_deref()));
    match book_ui(&h).editing.clone() {
        Some(now) => assert_eq!(now, typed),
        None => panic!("Escape closed the editor"),
    }
    h.event(egui::Event::Text("8".into()));
    settle(&mut h);
    key(&mut h, egui::Key::Enter);
    let expected: f64 = format!("{}8", typed.2).parse().unwrap();
    assert_eq!(column(&h, "B")[4], expected, "typing went on where it was");
}

#[test]
fn a_drag_or_click_on_the_border_loses_no_text_being_typed() {
    let mut h = start_rows("rh-editing");
    let open = |h: &mut Harness<'static, ArgosApp>| {
        let at = text_pos(h, "502");
        double_click_at(h, at);
        h.event(egui::Event::Text("7".into()));
        settle(h);
        book_ui(h).editing.clone().expect("the editor is open").2.parse::<f64>().unwrap()
    };
    let typed = open(&mut h);
    let from = border(&h, 3, 16.0);
    drag(&mut h, from, from + down(20.0));
    assert_eq!(set(&h, 4), [0, 0, 36, 0]);
    if book_ui(&h).editing.is_some() {
        key(&mut h, egui::Key::Enter);
    }
    assert_eq!(column(&h, "B")[4], typed);

    let mut h = start_rows("rh-editing-click");
    let typed = open(&mut h);
    let at = border(&h, 3, 16.0);
    move_to(&mut h, at);
    button(&mut h, at, true);
    button(&mut h, at, false);
    settle(&mut h);
    assert!(book_ui(&h).editing.is_none(), "as a click elsewhere");
    assert_eq!(column(&h, "B")[4], typed);
}

/// The text typed in a cell goes on as before the drag: it is stored by whatever would have stored it then.
#[test]
fn text_typed_before_a_drag_is_stored_by_a_click_elsewhere() {
    for (own_row, then) in [
        (false, "click"),
        (true, "click"),
        (false, "click below"),
        (false, "double click"),
        (false, "row"),
        (false, "type"),
    ] {
        let mut h = start_rows("rh-editing-then");
        let at = text_pos(&h, "502");
        double_click_at(&mut h, at);
        h.event(egui::Event::Text("7".into()));
        settle(&mut h);
        let mut typed = book_ui(&h).editing.clone().expect("the editor is open").2;
        let row = if own_row { 4 } else { 3 };
        let from = border(&h, row, 16.0) + down(if own_row { 16.0 } else { 0.0 });
        drag(&mut h, from, from + down(20.0));
        assert_eq!(set(&h, 6)[if own_row { 4 } else { 2 }], 36, "the first height of the sheet");
        assert!(book_ui(&h).editing.is_some(), "the drag leaves the editor open");
        if then == "type" {
            h.event(egui::Event::Text("8".into()));
            settle(&mut h);
            typed.push('8');
        }
        match then {
            "double click" => {
                let at = text_pos(&h, "803");
                double_click_at(&mut h, at);
                assert_eq!(book_ui(&h).editing.as_ref().map(|e| e.1), Some(7), "the other cell's editor is open");
            }
            "row" => {
                let at = egui::pos2(text_pos(&h, "Long Name").x, middle(&h, 1));
                click_at(&mut h, at);
            }
            _ => {
                let at = text_pos(&h, if then == "click below" { "903" } else { "103" });
                click_at(&mut h, at);
            }
        }
        settle(&mut h);
        assert_eq!(column(&h, "B")[4], typed.parse::<f64>().unwrap(), "own row {own_row}, then {then}");
    }
}

/// A drag or the wheel can take the row of the edited cell out of view. Its editor keeps the text and the keyboard.
#[test]
fn an_editor_whose_row_leaves_the_view_keeps_its_text_and_the_keyboard() {
    let wheel = |h: &mut Harness<'static, ArgosApp>| {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -12.0),
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(60);
    };
    for how in ["drag", "wheel", "wheel in a drag"] {
        for then in ["type", "click", "double click", "enter"] {
            let mut h = start_rows("rh-editing-unseen");
            move_to(&mut h, egui::pos2(300.0, 300.0));
            // The last row that shows in full, for the drag; a row near the top, for the wheel.
            let bottom = h.ctx.content_rect().bottom();
            let row = if how != "drag" {
                5
            } else {
                (1..60)
                    .take_while(|r| h.query_by_label(&(r * 100 + 2).to_string()).is_some())
                    .filter(|r| middle(&h, *r) < bottom)
                    .last()
                    .unwrap()
                    - 2
            };
            let value = (row * 100 + 2).to_string();
            let at = text_pos(&h, &value);
            double_click_at(&mut h, at);
            h.event(egui::Event::Text("7".into()));
            settle(&mut h);
            let typed = book_ui(&h).editing.clone().expect("the editor is open").2;
            let at = text_pos(&h, "103");
            let from = border(&h, 3, 16.0);
            match how {
                "drag" => drag(&mut h, from, from + down(600.0)),
                "wheel" => {
                    move_to(&mut h, at);
                    wheel(&mut h);
                }
                // A border below the edited row: what grows there leaves the rows above to scroll away.
                _ => {
                    let from = border(&h, 7, 16.0);
                    hold(&mut h, from, from + down(20.0));
                    wheel(&mut h);
                    button(&mut h, from + down(20.0), false);
                }
            }
            settle(&mut h);
            let case = format!("{how}, then {then}");
            assert!(!shows(&h, &typed), "the row is out of view, {case}");
            assert_eq!(book_ui(&h).editing.as_ref().map(|e| e.2.clone()), Some(typed.clone()), "{case}");
            assert!(h.ctx.memory(|m| m.focused()).is_some(), "{case}");
            let mut expected = typed.clone();
            match then {
                "type" => {
                    h.event(egui::Event::Text("8".into()));
                    settle(&mut h);
                    expected.push('8');
                    assert!(shows(&h, &expected), "typing brings the cell into view, {case}");
                    key(&mut h, egui::Key::Enter);
                }
                "enter" => key(&mut h, egui::Key::Enter),
                _ => {
                    // A cell of another column that shows now.
                    let other = (1..60)
                        .map(|r| (r * 100 + 3).to_string())
                        .find(|v| h.query_by_label(v).is_some_and(|n| n.rect().top() > 250.0))
                        .unwrap();
                    pause(&mut h);
                    let at = text_pos(&h, &other);
                    if then == "click" { click_at(&mut h, at) } else { double_click_at(&mut h, at) }
                }
            }
            settle(&mut h);
            assert_eq!(column(&h, "B")[row - 1], expected.parse::<f64>().unwrap(), "{case}");
            assert_eq!(undo_label(&h), Some("Edit cell"), "{case}");
        }
    }
}

/// T825: rows or columns selected by dragging have no cell for the view to follow; typing still shows the edited one.
#[test]
fn typing_shows_an_unseen_editor_again_while_rows_or_columns_are_selected() {
    for what in ["rows", "columns"] {
        let mut h = start_rows("rh-unseen-selection");
        let at = text_pos(&h, "502");
        double_click_at(&mut h, at);
        h.event(egui::Event::Text("7".into()));
        settle(&mut h);
        let mut typed = book_ui(&h).editing.clone().expect("the editor is open").2;
        let at = text_pos(&h, "103");
        move_to(&mut h, at);
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -12.0),
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(60);
        assert!(!shows(&h, &typed), "the row is out of view, {what}");
        let row = (6..60).find(|r| h.query_by_label(&(r * 100 + 1).to_string()).is_some()).unwrap() + 2;
        let (from, to) = if what == "rows" {
            let from = egui::pos2(text_pos(&h, "Long Name").x, middle(&h, row));
            (from, from + down(40.0))
        } else {
            (text_pos(&h, "C(Y1)"), text_pos(&h, "D(Y1)"))
        };
        drag(&mut h, from, to);
        settle(&mut h);
        match &book_ui(&h).sel {
            Sel::Rows { .. } => assert_eq!(what, "rows"),
            Sel::Columns => assert_eq!(what, "columns"),
            other => panic!("{what}: {other:?}"),
        }
        assert!(!shows(&h, &typed), "the drag leaves the view where it is, {what}");
        h.event(egui::Event::Text("8".into()));
        settle(&mut h);
        typed.push('8');
        assert!(shows(&h, &typed), "typing brings the cell into view, {what}");
        key(&mut h, egui::Key::Enter);
        assert_eq!(column(&h, "B")[4], typed.parse::<f64>().unwrap(), "{what}");
    }
}

/// T825: the same after a sideways scroll, with rows, columns or nothing selected. The cell's column is then drawn
/// outside the view, so what counts is the text inside its clip.
#[test]
fn typing_shows_an_editor_that_was_scrolled_away_sideways() {
    fn visible(shape: &egui::Shape, clip: egui::Rect, text: &str) -> bool {
        match shape {
            egui::Shape::Text(t) => t.galley.text() == text && clip.intersects(t.visual_bounding_rect()),
            egui::Shape::Vec(v) => v.iter().any(|s| visible(s, clip, text)),
            _ => false,
        }
    }
    let in_view = |h: &Harness<'static, ArgosApp>, text: &str| {
        h.output().shapes.iter().any(|s| visible(&s.shape, s.clip_rect, text))
    };
    for (what, dy) in [("rows", -12.0), ("columns", -12.0), ("nothing", -12.0), ("nothing", 0.0)] {
        let mut h = start_table("rh-unseen-sideways", 20);
        let at = text_pos(&h, "502");
        double_click_at(&mut h, at);
        h.event(egui::Event::Text("7".into()));
        settle(&mut h);
        let mut typed = book_ui(&h).editing.clone().expect("the editor is open").2;
        let at = text_pos(&h, "103");
        move_to(&mut h, at);
        let wheel = |h: &mut Harness<'static, ArgosApp>, delta: egui::Vec2| {
            let unit = egui::MouseWheelUnit::Line;
            h.event(egui::Event::MouseWheel { unit, delta, modifiers: egui::Modifiers::NONE });
            h.run_steps(60);
        };
        wheel(&mut h, egui::vec2(0.0, dy));
        // Before the sideways scroll: the row numbers scroll away with column A.
        match what {
            "rows" => {
                let row = (6..60).find(|r| h.query_by_label(&(r * 100 + 1).to_string()).is_some()).unwrap() + 2;
                let from = egui::pos2(text_pos(&h, "Long Name").x, middle(&h, row));
                drag(&mut h, from, from + down(40.0));
            }
            "columns" => {
                let (from, to) = (text_pos(&h, "C(Y1)"), text_pos(&h, "D(Y1)"));
                drag(&mut h, from, to);
            }
            _ => {}
        }
        settle(&mut h);
        wheel(&mut h, egui::vec2(-12.0, 0.0));
        assert!(!in_view(&h, &typed), "out of view, {what} {dy}");
        match &book_ui(&h).sel {
            Sel::Rows { .. } => assert_eq!(what, "rows"),
            Sel::Columns => assert_eq!(what, "columns"),
            _ => assert_eq!(what, "nothing"),
        }
        h.event(egui::Event::Text("8".into()));
        settle(&mut h);
        typed.push('8');
        h.run_steps(20);
        assert!(in_view(&h, &typed), "typing brings the cell into view, {what} {dy}");
        key(&mut h, egui::Key::Enter);
        assert_eq!(column(&h, "B")[4], typed.parse::<f64>().unwrap(), "{what} {dy}");
    }
}

#[test]
fn text_typed_in_a_cell_or_label_is_stored_by_a_click_on_any_other_cell() {
    let mut h = start_rows("rh-editing-elsewhere");
    let edited = text_pos(&h, "502");
    for (typed, to) in [(1.0, "401"), (2.0, "503"), (3.0, "602"), (4.0, "603")] {
        double_click_at(&mut h, edited);
        ctrl(&mut h, egui::Key::A);
        h.event(egui::Event::Text(typed.to_string()));
        settle(&mut h);
        assert!(book_ui(&h).editing.is_some());
        let at = text_pos(&h, to);
        click_at(&mut h, at);
        assert!(book_ui(&h).editing.is_none(), "{to}");
        assert_eq!(column(&h, "B")[4], typed, "{to}");
    }
    click(&mut h, "B Long Name");
    ctrl(&mut h, egui::Key::A);
    h.event(egui::Event::Text("Signal".into()));
    settle(&mut h);
    let at = text_pos(&h, "603");
    click_at(&mut h, at);
    assert!(book_ui(&h).editing_label.is_none());
    assert_eq!(sheet(&h).columns[1].long_name, "Signal");
}

#[test]
fn row_numbers_select_as_before_also_at_their_border() {
    let mut h = start_rows("rh-select");
    let x = text_pos(&h, "Long Name").x;
    let row = |h: &Harness<'static, ArgosApp>, r: usize| egui::pos2(x, middle(h, r));
    let (r2, r5) = (row(&h, 2), row(&h, 5));
    drag(&mut h, r2, r5);
    assert_eq!(cells(&h), Sel::Rows { anchor: 1, end: 4 });
    assert_eq!(set(&h, 6), [0; 6]);
    pause(&mut h);
    let at = border(&h, 8, 16.0);
    let click_at = |h: &mut Harness<'static, ArgosApp>, at, modifiers| {
        pause(h);
        move_to(h, at);
        for pressed in [true, false] {
            h.input_mut().modifiers = modifiers;
            let button = egui::PointerButton::Primary;
            h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers });
            h.step();
        }
        h.input_mut().modifiers = egui::Modifiers::NONE;
        settle(h);
    };
    click_at(&mut h, at, egui::Modifiers::NONE);
    assert_eq!(cells(&h), Sel::Rows { anchor: 7, end: 7 }, "a click on the border selects the row");
    let at = border(&h, 10, 16.0);
    click_at(&mut h, at, egui::Modifiers::SHIFT);
    assert_eq!(cells(&h), Sel::Rows { anchor: 7, end: 9 });
    let at = border(&h, 9, 16.0);
    click_at(&mut h, at, egui::Modifiers::NONE);
    assert_eq!(cells(&h), Sel::Rows { anchor: 7, end: 9 }, "a selected row stays selected with the others");
    let at = row(&h, 9);
    click_at(&mut h, at, egui::Modifiers::NONE);
    assert_eq!(cells(&h), Sel::Rows { anchor: 8, end: 8 });

    // The right button: the row's menu, on the border as on the number.
    let at = border(&h, 4, 16.0);
    move_to(&mut h, at);
    for pressed in [true, false] {
        let button = egui::PointerButton::Secondary;
        h.event(egui::Event::PointerButton { pos: at, button, pressed, modifiers: egui::Modifiers::NONE });
        h.step();
    }
    settle(&mut h);
    assert_eq!(cells(&h), Sel::Rows { anchor: 3, end: 3 });
    assert!(h.query_by_label_contains("Insert Graph").is_some(), "the menu is open");
    assert_eq!(undo_label(&h), Some("Import data"));
}

#[test]
fn all_selected_rows_get_the_height_and_another_row_only_its_own() {
    let mut h = start_rows("rh-several");
    select(&mut h, Sel::Rows { anchor: 3, end: 1 });
    let from = border(&h, 3, 16.0);
    drag(&mut h, from, from + down(9.0));
    assert_eq!(set(&h, 7), [0, 25, 25, 25, 0, 0, 0]);
    let from = border(&h, 6, 16.0);
    drag(&mut h, from, from + down(14.0));
    assert_eq!(set(&h, 7), [0, 25, 25, 25, 0, 30, 0]);
    assert_eq!(cells(&h), Sel::Rows { anchor: 3, end: 1 }, "the selection stays");
    // The whole sheet, down to the last row it shows, stored as one run.
    select(&mut h, Sel::All);
    let from = border(&h, 1, 16.0);
    drag(&mut h, from, from + down(12.0));
    let shown = crate::grid::shown_rows(sheet(&h));
    assert!(shown > 60);
    assert_eq!(set(&h, shown), vec![28; shown]);
    assert_eq!(serde_json::to_value(&sheet(&h).row_sizes).unwrap().as_array().unwrap().len(), 1);
}

#[test]
fn a_drag_stops_at_one_line_of_the_rows_largest_font() {
    let mut h = start_rows("rh-least");
    font(&mut h, 4, 20.0);
    set_heights(&mut h, 2..5, 50);
    for (row, least) in [(3, 16), (5, 0)] {
        let from = border(&h, row, 50.0);
        drag(&mut h, from, from - down(300.0));
        let got = set(&h, 5)[row - 1];
        assert!(if least > 0 { got == least } else { (27..48).contains(&got) }, "row {row}: {got}");
    }
    // Several rows: each stops at its own font.
    set_heights(&mut h, 2..5, 50);
    select(&mut h, Sel::Rows { anchor: 2, end: 4 });
    let from = border(&h, 3, 50.0);
    drag(&mut h, from, from - down(300.0));
    let got = set(&h, 5);
    assert_eq!((got[2], got[3]), (16, 16));
    assert!(got[4] > 26, "{got:?}");

    // A row that is lower already does not jump up when the drag begins.
    change(&mut h, |s| {
        s.row_sizes = Default::default();
        s.view.cell_measurements.row_height = Some(50);
    });
    select(&mut h, Sel::None);
    let from = low_border(&h, 3, 8.0);
    hold(&mut h, from, from + down(10.0));
    assert_eq!(told(&h).as_deref(), Some("18 px"));
    move_to(&mut h, from - down(20.0));
    assert_eq!(told(&h).as_deref(), Some("8 px"));
    move_to(&mut h, from + down(3.0));
    button(&mut h, from + down(3.0), false);
    settle(&mut h);
    assert_eq!(set(&h, 4), [0, 0, 11, 0]);
}

#[test]
fn a_double_click_on_the_border_fits_the_row_to_its_text() {
    const LONG: &str = "several plain words that need more than one line";
    let mut h = start_rows("rh-fit");
    let b = column_id(&h, "B");
    change(&mut h, |s| {
        let mut texts = vec!["x".to_string(); 60];
        texts[2] = LONG.into();
        s.columns[1].data = ColumnData::text(texts);
        s.columns[1].width = Some(10);
        let wrap = CellFormat { wrap: Some(true), ..Default::default() };
        s.apply_cell_format(FormatTarget::cells(vec![b], 2, Some(3)), wrap);
    });
    let widths: Vec<_> = sheet(&h).columns.iter().map(|c| c.width).collect();
    let at = border(&h, 3, 16.0);
    double_click_at(&mut h, at);
    assert_eq!(undo_label(&h), Some("Fit row height"));
    let fitted = set(&h, 5);
    assert!(fitted[2] > 50, "all lines: {fitted:?}");
    assert_eq!([fitted[0], fitted[1], fitted[3], fitted[4]], [0; 4]);
    assert_eq!(sheet(&h).columns.iter().map(|c| c.width).collect::<Vec<_>>(), widths);
    fn lines(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text().starts_with("several") => {
                out.extend(t.galley.rows.iter().map(|r| r.text()));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| lines(s, out)),
            _ => {}
        }
    }
    let mut drawn = Vec::new();
    h.output().shapes.iter().for_each(|s| lines(&s.shape, &mut drawn));
    assert_eq!(drawn.join(" "), LONG, "every line shows");
    // Again: nothing left to do, so no undo step.
    menu(&mut h, "Edit", "Undo");
    menu(&mut h, "Edit", "Redo");
    let before = project(&h).clone();
    let at = border(&h, 3, fitted[2] as f32);
    double_click_at(&mut h, at);
    assert_eq!(project(&h), &before);

    // A row that needs no height of its own loses it, and grows with a later larger font again.
    set_heights(&mut h, 3..4, 60);
    let at = border(&h, 4, 60.0);
    double_click_at(&mut h, at);
    assert_eq!(set(&h, 5)[3], 0);
    let gap = middle(&h, 5) - middle(&h, 4);
    font(&mut h, 3, 24.0);
    assert!(middle(&h, 5) - middle(&h, 4) > gap + 5.0);
}

/// The lines of the texts drawn that start with "Q".
fn q_lines(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text().starts_with('Q') => {
                out.extend(t.galley.rows.iter().map(|r| r.text()));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    h.output().shapes.iter().for_each(|s| walk(&s.shape, &mut out));
    out
}

#[test]
fn a_fit_shows_every_line_of_many_in_each_type_size() {
    let mut h = start_rows("rh-fit-lines");
    let b = column_id(&h, "B");
    for pt in [9.0, 10.0, 12.0, 13.5] {
        for lines in 5..=12 {
            let text: Vec<String> = (1..=lines).map(|i| format!("Q{i}")).collect();
            change(&mut h, |s| {
                s.columns[1].data = ColumnData::text(vec![text.join("\n")]);
                let format = CellFormat { wrap: Some(true), size_pt: Some(pt), ..Default::default() };
                s.apply_cell_format(FormatTarget::cells(vec![b], 0, Some(0)), format);
                s.row_sizes.set_runs(&[(0..1, NonZeroU16::new(60))]);
            });
            let at = border(&h, 1, 60.0);
            double_click_at(&mut h, at);
            assert_eq!(q_lines(&h), text, "{pt} pt in {} px", set(&h, 1)[0]);
        }
    }
}

#[test]
fn a_fit_counts_one_line_for_a_cell_that_does_not_wrap() {
    let mut h = start_rows("rh-fit-one-line");
    let b = column_id(&h, "B");
    let mut fitted = |text: &str, format: CellFormat| {
        change(&mut h, |s| {
            s.columns[1].data = ColumnData::text(vec![text.into()]);
            s.cell_formats = Default::default();
            s.apply_cell_format(FormatTarget::cells(vec![b], 0, Some(0)), format);
            s.row_sizes.set_runs(&[(0..1, NonZeroU16::new(100))]);
        });
        let at = border(&h, 1, 100.0);
        double_click_at(&mut h, at);
        (set(&h, 1)[0], q_lines(&h).len())
    };
    let rich = CellFormat { rich_text: Some(true), ..Default::default() };
    assert_eq!(fitted("Qone\ntwo\nthree", CellFormat::default()), (0, 1), "the grid draws one line of it");
    assert_eq!(fitted("Qone\ntwo\nthree", rich.clone()).1, 1);
    assert_eq!(fitted("Qone\ntwo\nthree", rich.clone()).0, fitted("Qone", rich).0);
}

#[test]
fn a_double_click_fits_all_selected_rows_and_drops_the_height_kept_after_a_smaller_font() {
    let mut h = start_rows("rh-fit-several");
    set_heights(&mut h, 0..8, 40);
    change(&mut h, |s| s.font_row_sizes.set_runs(&[(0..20, NonZeroU16::new(35))]));
    select(&mut h, Sel::Rows { anchor: 1, end: 3 });
    let at = border(&h, 3, 40.0);
    double_click_at(&mut h, at);
    assert_eq!(set(&h, 6), [40, 0, 0, 0, 40, 40]);
    assert_eq!(cells(&h), Sel::Rows { anchor: 1, end: 3 });
    assert_eq!(middle(&h, 4) - middle(&h, 3), 16.0);
    let kept = RowHeights::constant(0.0).with_sizes(&sheet(&h).font_row_sizes, 1.0);
    assert_eq!([0, 1, 3, 4, 19].map(|r| kept.height(r)), [35.0, 0.0, 0.0, 35.0, 35.0]);

    // With a height for all rows a fitted row gets one of its own, or it would fall back to that.
    change(&mut h, |s| {
        s.row_sizes = Default::default();
        s.view.cell_measurements.row_height = Some(200);
    });
    let at = border(&h, 3, 32.0);
    double_click_at(&mut h, at);
    assert_eq!(set(&h, 5), [0, 16, 16, 16, 0]);
}

#[test]
fn a_filter_leaves_the_heights_of_hidden_rows_alone() {
    let mut h = start_rows("rh-filter");
    let book = project(&h).workbooks().next().unwrap().id;
    set_heights(&mut h, 4..5, 33);
    h.state_mut().doc.apply("Filter rows", |p| p.set_row_filter(book, 0, "mod(i, 3) != 2").unwrap());
    settle(&mut h);
    assert!(!shows(&h, "501") && shows(&h, "601"), "row 5 is hidden");
    select(&mut h, Sel::Rows { anchor: 2, end: 6 });
    let from = border(&h, 4, 16.0);
    drag(&mut h, from, from + down(8.0));
    assert_eq!(set(&h, 9), [0, 0, 24, 24, 33, 24, 24, 0, 0]);
    assert_eq!(middle(&h, 6) - middle(&h, 4), 24.0);
    let at = border(&h, 4, 24.0);
    double_click_at(&mut h, at);
    assert_eq!(set(&h, 9), [0, 0, 0, 0, 33, 0, 0, 0, 0]);
}

#[test]
fn the_wheel_scrolls_during_a_drag_and_the_row_may_leave_the_view() {
    let mut h = start_rows("rh-wheel");
    let from = border(&h, 3, 16.0);
    let to = from + down(60.0);
    hold(&mut h, from, to);
    assert_eq!(told(&h).as_deref(), Some("76 px"));
    let wheel = |h: &mut Harness<'static, ArgosApp>, lines: f32| {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -lines),
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(40);
    };
    wheel(&mut h, 3.0);
    let scrolled = book_ui(&h).scroll_offsets().1;
    assert!(scrolled > 3.0 * 16.0, "row 3 is out of view: {scrolled}");
    assert!(h.query_all(By::new().role(egui::accesskit::Role::Label).value("301")).next().is_none());
    let expected = 76.0 + scrolled;
    assert_eq!(told(&h), Some(format!("{expected} px")));
    button(&mut h, to, false);
    settle(&mut h);
    assert_eq!(set(&h, 4), [0, 0, expected as u32, 0]);
}

#[test]
fn the_wheel_changes_no_height_where_the_sheet_scrolls_no_further() {
    let wheel = |h: &mut Harness<'static, ArgosApp>, lines: f32| {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -lines),
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    };
    for rows in [60, 5] {
        let mut h = start_rows("rh-wheel-end");
        change(&mut h, |s| {
            s.view.allocated_rows = Some(rows);
            for c in &mut s.columns {
                let numbers = c.numeric().unwrap()[..rows].to_vec();
                c.data = ColumnData::numeric(numbers);
            }
        });
        let at = text_pos(&h, "203");
        move_to(&mut h, at);
        for _ in 0..4 {
            wheel(&mut h, 30.0);
            h.run_steps(40);
        }
        let end = book_ui(&h).scroll_offsets().1;
        assert_eq!(end > 0.0, rows == 60, "scrolled to {end}");
        let row = (end / 16.0) as usize + 3;
        let from = border(&h, row, 16.0);
        let to = from + down(20.0);
        hold(&mut h, from, to);
        assert_eq!(told(&h).as_deref(), Some("36 px"));
        for _ in 0..4 {
            wheel(&mut h, 3.0);
            assert_eq!((told(&h).as_deref(), book_ui(&h).scroll_offsets().1), (Some("36 px"), end), "{rows} rows");
        }
        button(&mut h, to, false);
        settle(&mut h);
        assert_eq!(set(&h, rows)[row - 1], 36, "{rows} rows");
    }
}

#[test]
fn all_selected_rows_get_the_height_told_also_when_the_dragged_row_has_it_already() {
    let mut h = start_rows("rh-several-low");
    set_heights(&mut h, 3..6, 50);
    select(&mut h, Sel::Rows { anchor: 2, end: 5 });
    let before = project(&h).clone();
    // Held longer than a click, but not moved: no height was chosen.
    let from = border(&h, 3, 16.0);
    move_to(&mut h, from);
    button(&mut h, from, true);
    h.run_steps(60);
    button(&mut h, from, false);
    settle(&mut h);
    assert_eq!(project(&h), &before);
    pause(&mut h);
    hold(&mut h, from, from - down(12.0));
    assert_eq!(told(&h).as_deref(), Some("16 px"));
    button(&mut h, from - down(12.0), false);
    settle(&mut h);
    assert_eq!(set(&h, 7), [0, 0, 16, 16, 16, 16, 0]);
    assert_eq!(undo_label(&h), Some("Row height"));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn the_border_works_in_frozen_panes() {
    for (rows, columns) in [(3, 0), (0, 2), (3, 2)] {
        let mut h = start_rows(&format!("rh-frozen-{rows}-{columns}"));
        change(&mut h, |s| s.frozen = Frozen { rows, columns });
        for row in [2, 6] {
            let y = middle(&h, row + 1);
            let from = border(&h, row, 16.0);
            drag(&mut h, from, from + down(11.0));
            assert_eq!(set(&h, 8)[row - 1], 27, "{rows} {columns} row {row}");
            assert_eq!(middle(&h, row + 1), y + 11.0);
        }
        // Scrolled, the rows below the frozen ones count from where they are now.
        let at = text_pos(&h, "602");
        move_to(&mut h, at);
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Line,
            delta: egui::vec2(0.0, -1.0),
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(40);
        assert!(book_ui(&h).scroll_offsets().1 > 0.0);
        let from = border(&h, 9, 16.0);
        drag(&mut h, from, from + down(11.0));
        assert_eq!(set(&h, 10)[8], 27);
    }
}

#[test]
fn there_is_no_border_while_the_sheet_fits_the_window() {
    let mut h = start_rows("rh-fit-window");
    change(&mut h, |s| s.view.fit_sheet_to_window = true);
    let step = middle(&h, 2) - middle(&h, 1);
    let undo = undo_label(&h).map(str::to_string);
    let from = low_border(&h, 2, step);
    drag(&mut h, from, from + down(2.0 * step + 8.0));
    assert!(sheet(&h).row_sizes.is_empty());
    assert_eq!(undo_label(&h), undo.as_deref());
    assert!(matches!(cells(&h), Sel::Rows { anchor: 1, .. }), "the row numbers select, as before: {:?}", cells(&h));
}

#[test]
fn an_undo_during_a_drag_ends_it_and_another_edit_does_not() {
    let mut h = start_rows("rh-undo");
    set_heights(&mut h, 7..8, 30);
    let from = border(&h, 3, 16.0);
    hold(&mut h, from, from + down(20.0));
    // Such as a data file that is read again.
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Live", |p| {
        p.workbook_mut(book).unwrap().sheet_mut().columns[2].data = ColumnData::numeric(vec![1.0; 70]);
    });
    h.step();
    h.step();
    assert_eq!(told(&h).as_deref(), Some("36 px"));
    h.state_mut().doc.undo();
    h.step();
    h.step();
    assert_eq!(told(&h), None);
    button(&mut h, from + down(20.0), false);
    settle(&mut h);
    assert_eq!(set(&h, 3), [0; 3]);
    assert_eq!(h.state().doc.redo_label(), Some("Live"));
}

#[test]
fn a_redo_or_another_sheet_in_its_place_ends_a_drag() {
    // The only undone step, after which there is nothing to redo.
    let mut h = start_rows("rh-redo");
    set_heights(&mut h, 7..8, 30);
    h.state_mut().doc.undo();
    settle(&mut h);
    let from = border(&h, 3, 16.0);
    hold(&mut h, from, from + down(20.0));
    assert!(told(&h).is_some());
    h.state_mut().doc.redo();
    h.step();
    h.step();
    assert_eq!(told(&h), None);
    button(&mut h, from + down(20.0), false);
    settle(&mut h);
    assert_eq!(set(&h, 8), [0, 0, 0, 0, 0, 0, 0, 30]);

    let mut h = start_rows("rh-other-sheet");
    let book = project(&h).workbooks().next().unwrap().id;
    let from = border(&h, 3, 16.0);
    hold(&mut h, from, from + down(20.0));
    h.state_mut().doc.apply("Other sheet", |p| {
        let sheets = &mut p.workbook_mut(book).unwrap().sheets;
        let mut other = sheets[0].clone();
        other.name = "Other".into();
        other.columns.iter_mut().for_each(|c| c.id = argos_core::ColumnId(c.id.0 + 100_000));
        sheets.insert(0, other);
    });
    h.step();
    h.step();
    assert_eq!(told(&h), None);
    button(&mut h, from + down(20.0), false);
    settle(&mut h);
    assert!(project(&h).workbook(book).unwrap().sheets.iter().all(|s| s.row_sizes.is_empty()));
}

#[test]
fn the_top_of_a_row_higher_than_the_view_stays_in_view() {
    let mut h = start_rows("rh-high");
    set_heights(&mut h, 20..21, 3000);
    click_text(&mut h, "102");
    let book = project(&h).workbooks().next().unwrap().id;
    let ws = sheet(&h).clone();
    h.state_mut().books.get_mut(&book).unwrap().go_to(&ws, 1, 20);
    h.run_steps(12);
    assert_eq!(book_ui(&h).scroll_offsets().1, 20.0 * 16.0);
}

#[test]
fn a_set_height_is_saved_and_an_opj_names_its_loss() {
    let dir = save_dir("rh-save");
    let mut h = start_rows("rh-save");
    let from = border(&h, 3, 16.0);
    drag(&mut h, from, from + down(20.0));
    h.state_mut().path = Some(dir.join("rows.argos"));
    ctrl_s(&mut h);
    let h2 = start(vec![dir.join("rows.argos")]);
    assert_eq!(set(&h2, 4), [0, 0, 36, 0]);
    h.state_mut().path = Some(dir.join("rows.opj"));
    ctrl_s(&mut h);
    let (_, text) = h.state().message.clone().expect("a message says what the .opj does not hold");
    assert!(text.contains("height of their own"), "{text}");
    assert!(dir.join("rows.opj.argos").exists());
    let h3 = start(vec![dir.join("rows.opj")]);
    assert_eq!(set(&h3, 4), [0, 0, 36, 0]);
}

#[test]
fn a_hundred_thousand_rows_also_filtered_are_set_and_fitted_quickly() {
    let mut h = start_rows("rh-large");
    let book = project(&h).workbooks().next().unwrap().id;
    change(&mut h, |s| {
        for c in &mut s.columns {
            c.data = ColumnData::numeric((0..100_000).map(|r| f64::from(r + 1) * 100.0 + 1.0).collect());
        }
        s.columns.truncate(1);
    });
    for filtered in [false, true] {
        if filtered {
            h.state_mut().doc.apply("Filter rows", |p| p.set_row_filter(book, 0, "mod(i, 2) == 1").unwrap());
            settle(&mut h);
        }
        select(&mut h, Sel::All);
        let timed = |h: &mut Harness<'static, ArgosApp>, at: egui::Pos2, to: Option<egui::Pos2>| {
            let start = std::time::Instant::now();
            match to {
                Some(to) => drag(h, at, to),
                None => double_click_at(h, at),
            }
            let took = start.elapsed().as_secs_f64();
            // Dozens of frames in an unoptimised build: an accidental square of the rows would take minutes.
            assert!(took < 20.0, "{took} s");
            eprintln!("filtered {filtered}, fit {}: {took:.2} s", to.is_none());
        };
        let from = border(&h, 1, 16.0);
        timed(&mut h, from, Some(from + down(20.0)));
        let got = set(&h, 100_000);
        assert!(got.iter().enumerate().all(|(r, px)| *px == if filtered && r % 2 == 1 { 0 } else { 36 }));
        let at = border(&h, 1, 36.0);
        timed(&mut h, at, None);
        assert!(sheet(&h).row_sizes.is_empty());
    }
}

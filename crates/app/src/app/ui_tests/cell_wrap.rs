//! Set Data Style > Wrap Text of a data cell (T746).

use super::*;
use sheaf_core::ColumnData;
use sheaf_core::cellformat::{CellFormat, FormatTarget, HAlign};
use sheaf_core::sheet_print::RowHeights;
use sheaf_core::worksheet_row_sizes::RowHeight;
use std::num::NonZeroU16;

const LONG: &str = "several plain words that need more than one line";

fn first_sheet<'a>(h: &'a Harness<'static, SheafApp>) -> &'a sheaf_core::Worksheet {
    project(h).workbooks().next().unwrap().sheet()
}

/// A sheet with `LONG` in B1 and "short" in B2 (a text column), the numbers of C, and rows of
/// `height` pixels when given.
fn start_wrap(tag: &str, height: Option<u16>) -> (Harness<'static, SheafApp>, sheaf_core::ColumnId) {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = first_sheet(&h).columns[1].id;
    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text(vec![LONG.into(), "short".into(), String::new(), String::new()]);
        s.columns[1].width = Some(10);
        if let Some(px) = height {
            s.row_sizes.replace(0..4, vec![RowHeight { rows: 0..4, pixels: NonZeroU16::new(px).unwrap() }]);
        }
    });
    (h, b)
}

fn edit_sheet(h: &mut Harness<'static, SheafApp>, change: impl FnOnce(&mut sheaf_core::Worksheet)) {
    let book = project(h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Prepare", |p| change(p.workbook_mut(book).unwrap().sheet_mut()));
    settle(h);
}

fn set(h: &mut Harness<'static, SheafApp>, column: sheaf_core::ColumnId, rows: (usize, usize), style: CellFormat) {
    edit_sheet(h, |s| {
        s.apply_cell_format(FormatTarget::cells(vec![column], rows.0, Some(rows.1)), style);
    });
}

fn wrap_on() -> CellFormat {
    CellFormat { wrap: Some(true), ..Default::default() }
}

/// The lines, position and clip of every painted text that starts with `start`.
fn painted(h: &Harness<'static, SheafApp>, start: &str) -> Vec<(Vec<String>, egui::Pos2, egui::Rect)> {
    fn walk(shape: &egui::Shape, start: &str, clip: egui::Rect, out: &mut Vec<(Vec<String>, egui::Pos2, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text().starts_with(start) => {
                out.push((t.galley.rows.iter().map(|r| r.text()).collect(), t.pos, clip));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, start, clip, out)),
            _ => {}
        }
    }
    let mut out = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, start, clipped.clip_rect, &mut out);
    }
    out
}

fn lines(h: &Harness<'static, SheafApp>, start: &str) -> Vec<String> {
    let found = painted(h, start);
    assert!(!found.is_empty(), "{start:?} is painted");
    found[0].0.clone()
}

#[test]
fn wrap_text_is_a_ticked_switch_for_the_selected_cells_in_one_undo_step() {
    let (mut h, b) = start_wrap("cell-wrap-menu", Some(60));
    let one_line = lines(&h, "several");
    assert!(one_line.len() == 1 && one_line[0].ends_with('…'), "one line until it is turned on: {one_line:?}");
    let before = project(&h).clone();
    right_click_text(&mut h, LONG);
    menu_path(&mut h, &["Set Data Style", "Wrap Text"]);
    assert_eq!(h.state().doc.undo_label(), Some("Set Data Style"));
    assert!(h.state().status.contains("Resize Cells to Fit Content"), "{}", h.state().status);
    assert!(first_sheet(&h).cell_format_at(b, 0).wrap);
    assert!(!first_sheet(&h).cell_format_at(b, 1).wrap, "only the selected cell");
    let wrapped = lines(&h, "several");
    assert!(wrapped.len() > 1, "{wrapped:?}");

    // The menu now carries the tick and takes the switch off again.
    right_click_text(&mut h, LONG);
    menu_path(&mut h, &["Set Data Style"]);
    assert!(h.query_by_label("Wrap Text").is_none());
    menu_path(&mut h, &["\u{2713} Wrap Text"]);
    assert!(!first_sheet(&h).cell_format_at(b, 0).wrap);
    assert_eq!(lines(&h, "several"), one_line);
    menu(&mut h, "Edit", "Undo");
    assert!(first_sheet(&h).cell_format_at(b, 0).wrap);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before, "one Undo takes Wrap Text back");
}

#[test]
fn wrapped_text_breaks_between_words_and_stays_in_its_cell() {
    let (mut h, b) = start_wrap("cell-wrap-lines", Some(80));
    let unwrapped_row_height =
        sheaf_core::sheet_print::RowHeights::constant(16.0).with_sizes(&first_sheet(&h).row_sizes, 1.0).height(0);
    set(&mut h, b, (0, 1), wrap_on());
    let (rows, _, clip) = painted(&h, "several")[0].clone();
    assert!(rows.len() > 2, "{rows:?}");
    assert_eq!(rows.join(" "), LONG, "every word is there, whole");
    let cell = grid_text(&h, LONG).rect();
    assert!(clip.height() <= 80.5 && clip.contains_rect(cell), "{clip:?} {cell:?}");
    assert!(cell.width() <= clip.width() - 7.5, "the lines keep off the edges");
    assert_eq!(lines(&h, "short"), ["short"], "text that fits is one line");
    let sizes = RowHeights::constant(16.0).with_sizes(&first_sheet(&h).row_sizes, 1.0);
    assert_eq!(sizes.height(0), unwrapped_row_height, "the switch never changes a row's height");

    // A word wider than the cell is not broken (Origin's documentation) but marked as cut.
    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text(vec!["an incomprehensibilities word".into()]);
    });
    let rows = lines(&h, "an");
    assert_eq!((rows.len(), rows[0].as_str(), rows[2].as_str()), (3, "an", "word"), "{rows:?}");
    let part = rows[1].strip_suffix('…').expect("the wide word ends in the mark");
    assert!(part.len() > 5 && "incomprehensibilities".starts_with(part), "{rows:?}");
    // Scripts without blanks between words break between characters.
    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text(vec!["测量温度与时间的关系。测量温度与时间的关系。".into()]);
    });
    let rows = lines(&h, "测量");
    assert!(rows.len() > 1 && rows.iter().all(|r| !r.starts_with('。')), "{rows:?}");
}

#[test]
fn a_row_of_the_usual_height_shows_the_first_line_only() {
    let (mut h, b) = start_wrap("cell-wrap-low", None);
    let y = painted(&h, "several")[0].1.y;
    set(&mut h, b, (0, 0), wrap_on());
    let (rows, at, _) = painted(&h, "several")[0].clone();
    assert_eq!(rows.len(), 1, "no slice of a second line: {rows:?}");
    assert!(LONG.starts_with(&rows[0]) && rows[0] != LONG, "{rows:?}");
    assert!((at.y - y).abs() <= 1.0, "the line stays where it was: {} {y}", at.y);
}

#[test]
fn a_number_is_never_wrapped() {
    let (mut h, _) = start_wrap("cell-wrap-number", Some(60));
    let c = first_sheet(&h).columns[2].id;
    edit_sheet(&mut h, |s| {
        s.columns[2].data = ColumnData::numeric(vec![-123456789012.5, 2.0, 3.0, 4.0]);
        s.columns[2].width = Some(3);
    });
    let before = painted(&h, "-1");
    assert_eq!(before.len(), 1);
    set(&mut h, c, (0, 3), wrap_on());
    assert_eq!(painted(&h, "-1"), before, "drawn as without the switch");
}

#[test]
fn wrap_text_wins_over_float() {
    let (mut h, b) = start_wrap("cell-wrap-float", Some(60));
    edit_sheet(&mut h, |s| s.columns[2].data = ColumnData::text(vec![String::new(); 4]));
    set(&mut h, b, (0, 0), CellFormat { float: Some(true), ..Default::default() });
    let floating = painted(&h, "several")[0].clone();
    let book = h.get_by_label("Title Book1 - sample.csv").rect();
    assert!(floating.2.right() <= book.right() + 1.0, "floating text stays in its window: {floating:?} {book:?}");
    assert_eq!(floating.0, [LONG], "Float alone shows the whole text in one line");
    set(&mut h, b, (0, 0), wrap_on());
    let wrapped = painted(&h, "several")[0].clone();
    assert!(wrapped.0.len() > 1, "{wrapped:?}");
    assert!(wrapped.2.width() < floating.2.width(), "the text no longer runs over the next cell");
    // Float is still set and works again without Wrap Text.
    set(&mut h, b, (0, 0), CellFormat { wrap: Some(false), ..Default::default() });
    assert_eq!(painted(&h, "several")[0], floating);
}

#[test]
fn alignment_and_rich_text_work_in_wrapped_cells() {
    let (mut h, b) = start_wrap("cell-wrap-align", Some(80));
    set(&mut h, b, (0, 0), wrap_on());
    let x = |h: &Harness<'static, SheafApp>| grid_text(h, LONG).rect();
    let left = x(&h);
    set(&mut h, b, (0, 0), CellFormat { h_align: Some(HAlign::Right), ..Default::default() });
    let right = x(&h);
    set(&mut h, b, (0, 0), CellFormat { h_align: Some(HAlign::Center), ..Default::default() });
    let center = x(&h);
    assert!(left.left() < center.left() && center.left() < right.left(), "{left:?} {center:?} {right:?}");
    assert!((left.center().y - right.center().y).abs() < 0.6);

    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text(vec!["area in \\b(square metres) as cm\\+(2) again".into()]);
    });
    set(&mut h, b, (0, 0), CellFormat { rich_text: Some(true), ..Default::default() });
    let rows = lines(&h, "area");
    assert!(rows.len() > 1, "{rows:?}");
    assert_eq!(rows.join(" "), "area in square metres as cm2 again", "markup, in lines");
}

#[test]
fn resize_cells_to_fit_content_gives_wrapped_text_its_lines_at_the_column_width() {
    let (mut h, b) = start_wrap("cell-wrap-fit", None);
    set(&mut h, b, (0, 0), wrap_on());
    let before = project(&h).clone();
    h.key_press(egui::Key::F4);
    settle(&mut h);
    h.get(By::new().role(egui::accesskit::Role::Window).label("Worksheet Properties"))
        .get_by_label("Miscellaneous")
        .click();
    settle(&mut h);
    click(&mut h, "Resize Cells");
    click(&mut h, "Resize Cells to Fit Content");
    click(&mut h, "Cancel");
    let s = first_sheet(&h);
    assert_eq!(s.columns[1].width, Some(10), "the column keeps its width");
    let heights = RowHeights::constant(16.0).with_sizes(&s.row_sizes, 1.0);
    let rows = lines(&h, "several");
    assert!(rows.len() > 2, "{rows:?}");
    assert_eq!(rows.join(" "), LONG, "all of the text shows");
    assert!(heights.height(0) > 16.0 * (rows.len() as f64 - 1.0) * 0.8 && heights.height(0) < 20.0 * rows.len() as f64);
    assert_eq!(heights.height(1), 16.0, "the other rows stay one line high");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn wrap_text_is_kept_in_the_project_file_and_absent_from_other_projects() {
    let (mut h, b) = start_wrap("cell-wrap-save", Some(60));
    let old = serde_json::to_string(project(&h)).unwrap();
    assert!(!old.contains("\"wrap\""), "a project without the switch is written as before");
    let dir = save_dir("cell-wrap");
    let path = dir.join("wrap.sheaf");
    set(&mut h, b, (0, 0), wrap_on());
    h.state_mut().path = Some(path.clone());
    ctrl_s(&mut h);
    let mut again = start(vec![path]);
    show_window(&mut again, "Book1 - sample.csv");
    assert!(first_sheet(&again).cell_format_at(b, 0).wrap);
    assert!(lines(&again, "several").len() > 1);
}

#[test]
fn wrapped_cells_off_screen_are_not_laid_out() {
    let (mut h, b) = start_wrap("cell-wrap-many", None);
    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text((0..200_000).map(|i| format!("row {i} {LONG}")).collect());
        s.apply_cell_format(FormatTarget::whole_columns(vec![b]), wrap_on());
    });
    let drawn = painted(&h, "row ").len();
    assert!((5..200).contains(&drawn), "only the rows in view: {drawn}");
}

#[test]
fn frozen_panes_wrap_text_too() {
    let (mut h, b) = start_wrap("cell-wrap-frozen", Some(60));
    set(&mut h, b, (0, 0), wrap_on());
    edit_sheet(&mut h, |s| s.frozen = sheaf_core::Frozen { rows: 1, columns: 2 });
    let found = painted(&h, "several");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].0.len() > 1);
}

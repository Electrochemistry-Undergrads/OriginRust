//! Set Data Style > Wrap Text of a data cell (T753).

use super::*;
use argos_core::ColumnData;
use argos_core::cellformat::{CellFormat, FormatTarget, HAlign};
use argos_core::sheet_print::RowHeights;
use argos_core::worksheet_row_sizes::RowHeight;
use std::num::NonZeroU16;

/// Wider than column B, and not wider than B and C together.
const BESIDE: &str = "several words that run on";
const LONG: &str = "several plain words that need more than one line";

fn first_sheet<'a>(h: &'a Harness<'static, ArgosApp>) -> &'a argos_core::Worksheet {
    project(h).workbooks().next().unwrap().sheet()
}

/// A sheet with `LONG` in B1 and "short" in B2 (a text column), the numbers of C, and rows of
/// `height` pixels when given.
fn start_wrap(tag: &str, height: Option<u16>) -> (Harness<'static, ArgosApp>, argos_core::ColumnId) {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    let b = first_sheet(&h).columns[1].id;
    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text(vec![LONG.into(), "short".into(), String::new(), String::new()]);
        s.columns[1].width = Some(10);
        // These tests look at where a plain line is cut, which Origin's default "###" would hide.
        let cut = CellFormat { ellipsis: Some(argos_core::cellformat::Ellipsis::Dots), ..Default::default() };
        s.apply_cell_format(FormatTarget::cells(vec![s.columns[1].id, s.columns[2].id], 0, Some(3)), cut);
        if let Some(px) = height {
            s.row_sizes.replace(0..4, vec![RowHeight { rows: 0..4, pixels: NonZeroU16::new(px).unwrap() }]);
        }
    });
    (h, b)
}

fn edit_sheet(h: &mut Harness<'static, ArgosApp>, change: impl FnOnce(&mut argos_core::Worksheet)) {
    let book = project(h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Prepare", |p| change(p.workbook_mut(book).unwrap().sheet_mut()));
    settle(h);
}

fn set(h: &mut Harness<'static, ArgosApp>, column: argos_core::ColumnId, rows: (usize, usize), style: CellFormat) {
    edit_sheet(h, |s| {
        s.apply_cell_format(FormatTarget::cells(vec![column], rows.0, Some(rows.1)), style);
    });
}

fn wrap_on() -> CellFormat {
    CellFormat { wrap: Some(true), ..Default::default() }
}

/// The lines, position and clip of every painted text that starts with `start`.
fn painted(h: &Harness<'static, ArgosApp>, start: &str) -> Vec<(Vec<String>, egui::Pos2, egui::Rect)> {
    fn walk(shape: &egui::Shape, start: &str, clip: egui::Rect, out: &mut Vec<(Vec<String>, egui::Pos2, egui::Rect)>) {
        match shape {
            egui::Shape::Text(t) if t.galley.text().starts_with(start) => {
                out.push((t.galley.rows.iter().map(|r| r.text()).collect(), t.pos, clip));
            }
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, start, clip, out)),
            _ => {}
        }
    }
    let mut drawn = Vec::new();
    for clipped in &h.output().shapes {
        walk(&clipped.shape, start, clipped.clip_rect, &mut drawn);
    }
    // A floating text is drawn once in each cell it reaches: one text, visible in all of those.
    let mut out: Vec<(Vec<String>, egui::Pos2, egui::Rect)> = Vec::new();
    for (rows, at, clip) in drawn {
        match out.iter_mut().find(|t| t.0 == rows && t.1 == at) {
            Some(t) => t.2 = t.2.union(clip),
            None => out.push((rows, at, clip)),
        }
    }
    out
}

fn lines(h: &Harness<'static, ArgosApp>, start: &str) -> Vec<String> {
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
        argos_core::sheet_print::RowHeights::constant(16.0).with_sizes(&first_sheet(&h).row_sizes, 1.0).height(0);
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
    set_text(&mut h, "an incomprehensibilities word");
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

/// Puts `text` in B1 of a sheet from [`start_wrap`].
fn set_text(h: &mut Harness<'static, ArgosApp>, text: &str) {
    edit_sheet(h, |s| s.columns[1].data = ColumnData::text(vec![text.into()]));
}

fn set_width(h: &mut Harness<'static, ArgosApp>, chars: u16) {
    edit_sheet(h, |s| s.columns[1].width = Some(chars));
}

#[test]
fn a_row_of_the_usual_height_shows_the_first_line_only_and_marks_the_cut() {
    let (mut h, b) = start_wrap("cell-wrap-low", None);
    let y = painted(&h, "several")[0].1.y;
    set(&mut h, b, (0, 0), wrap_on());
    let (rows, at, _) = painted(&h, "several")[0].clone();
    assert_eq!(rows.len(), 1, "no slice of a second line: {rows:?}");
    let part = rows[0].strip_suffix('…').expect("more text follows");
    assert!(LONG.starts_with(part), "{rows:?}");
    assert!((at.y - y).abs() <= 1.0, "the line stays where it was: {} {y}", at.y);

    // A part that reads as another value is always marked, whatever the width.
    for text in ["-5 to 5", "not recommended"] {
        set_text(&mut h, text);
        for chars in 2..16 {
            set_width(&mut h, chars);
            let shown: Vec<String> = painted(&h, "")
                .into_iter()
                .flat_map(|p| p.0)
                .filter(|l| !l.is_empty() && text.starts_with(l.trim_end_matches('…')))
                .collect();
            assert!(!shown.is_empty(), "{text:?} at {chars}");
            assert!(shown.iter().all(|l| l == text || l.ends_with('…')), "{text:?} at {chars}: {shown:?}");
        }
    }
    set_width(&mut h, 10);
    set_text(&mut h, "12\nmg");
    assert_eq!(lines(&h, "12"), ["12…"], "a typed line break");
    set_text(&mut h, "12\n ");
    assert_eq!(lines(&h, "12"), ["12"], "nothing to see is left out");
    // Rich text is cut in the same way.
    set(&mut h, b, (0, 0), CellFormat { rich_text: Some(true), ..Default::default() });
    set_text(&mut h, "\\b(12)\nmg");
    assert_eq!(lines(&h, "12"), ["12…"]);
    set_text(&mut h, "\\b(several plain words) that need more than one line");
    let rows = lines(&h, "several");
    assert!(rows.len() == 1 && rows[0].ends_with('…'), "{rows:?}");
}

#[test]
fn the_last_line_of_a_row_that_is_too_low_marks_the_cut() {
    let (mut h, b) = start_wrap("cell-wrap-two", Some(32));
    set(&mut h, b, (0, 0), wrap_on());
    let rows = lines(&h, "several");
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(!rows[0].ends_with('…') && rows[1].ends_with('…'), "{rows:?}");
    assert!(LONG.starts_with(rows.join(" ").trim_end_matches('…')), "{rows:?}");
}

#[test]
fn full_width_numbers_and_words_are_not_broken() {
    let (mut h, b) = start_wrap("cell-wrap-full-width", Some(80));
    set(&mut h, b, (0, 0), wrap_on());
    set_width(&mut h, 4);
    set_text(&mut h, "１２３４５６");
    let rows = lines(&h, "１");
    assert!(rows.len() == 1 && rows[0].ends_with('…'), "{rows:?}");
    set_text(&mut h, "１，２３４．５");
    assert_eq!(lines(&h, "１").len(), 1);
    set_text(&mut h, "－５６７８９");
    assert_eq!(lines(&h, "－").len(), 1, "the sign stays with its number");
    set_width(&mut h, 8);
    set_text(&mut h, "测量「温度」１２３");
    let rows = lines(&h, "测量");
    assert!(rows.len() > 1, "{rows:?}");
    assert!(rows.iter().all(|l| !l.ends_with('「') && !l.starts_with('」')), "{rows:?}");
    assert!(rows.iter().any(|l| l.contains("１２３")), "{rows:?}");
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
    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text(vec![BESIDE.into()]);
    });
    set(&mut h, b, (0, 0), CellFormat { float: Some(true), ..Default::default() });
    let floating = painted(&h, "several")[0].clone();
    let book = h.get_by_label("Title Book1 - sample.csv").rect();
    assert!(floating.2.right() <= book.right() + 1.0, "floating text stays in its window: {floating:?} {book:?}");
    assert_eq!(floating.0, [BESIDE], "Float alone shows the whole text in one line");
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
    let x = |h: &Harness<'static, ArgosApp>| grid_text(h, LONG).rect();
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

/// Worksheet Properties > Miscellaneous > Resize Cells to Fit Content, with one bound set to `value`.
fn resize_cells(h: &mut Harness<'static, ArgosApp>, bound: Option<(&str, u16)>) {
    h.key_press(egui::Key::F4);
    settle(h);
    h.get(By::new().role(egui::accesskit::Role::Window).label("Worksheet Properties"))
        .get_by_label("Miscellaneous")
        .click();
    settle(h);
    // The section stays open once it was opened.
    if h.query_by_label("Resize Cells to Fit Content").is_none() {
        click(h, "Resize Cells");
    }
    if let Some((name, value)) = bound {
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, name).click();
        settle(h);
        let at = h.get(By::new().role(egui::accesskit::Role::SpinButton).label(name)).rect().center();
        double_click_at(h, at);
        ctrl(h, egui::Key::A);
        h.event(egui::Event::Text(value.to_string()));
        h.run();
        h.key_press(egui::Key::Enter);
        settle(h);
    }
    click(h, "Resize Cells to Fit Content");
    click(h, "Cancel");
}

#[test]
fn resize_cells_counts_the_lines_of_a_cell_only_when_it_wraps() {
    let (mut h, b) = start_wrap("cell-wrap-breaks", None);
    set_text(&mut h, "one\ntwo\nthree");
    let height = |h: &Harness<'static, ArgosApp>| {
        RowHeights::constant(16.0).with_sizes(&first_sheet(h).row_sizes, 1.0).height(0)
    };
    resize_cells(&mut h, None);
    assert_eq!(height(&h), 16.0, "the grid draws one line of it");
    set(&mut h, b, (0, 0), wrap_on());
    resize_cells(&mut h, None);
    assert!(height(&h) > 40.0, "{}", height(&h));
}

#[test]
fn the_bounds_of_resize_cells_hold_for_wrapped_text() {
    let (mut h, b) = start_wrap("cell-wrap-bounds", None);
    set(&mut h, b, (0, 0), wrap_on());
    resize_cells(&mut h, Some(("Max Height", 2)));
    let rows = lines(&h, "several");
    assert!(rows.len() == 2 && rows[1].ends_with('…'), "{rows:?}");
    menu(&mut h, "Edit", "Undo");
    resize_cells(&mut h, Some(("Min Width", 18)));
    assert_eq!(first_sheet(&h).columns[1].width, Some(18));
    assert_eq!(lines(&h, "several").join(" "), LONG);
    menu(&mut h, "Edit", "Undo");
    resize_cells(&mut h, Some(("Max Width", 9)));
    assert_eq!(first_sheet(&h).columns[1].width, Some(9));
    assert_eq!(lines(&h, "several").join(" "), LONG);
}

#[test]
fn resize_cells_shows_every_line_of_small_and_raised_rich_text() {
    let (mut h, b) = start_wrap("cell-wrap-rich-fit", None);
    set(&mut h, b, (0, 0), CellFormat { wrap: Some(true), rich_text: Some(true), ..Default::default() });
    for text in [
        "\\p50(several plain words in small type that need quite a few lines to be shown in full)",
        "several \\+(raised) words and \\p200(large) words \\p50(and small words that need lines)",
    ] {
        set_text(&mut h, text);
        resize_cells(&mut h, None);
        let shown = lines(&h, "several").join(" ");
        assert!(!shown.contains('…') && (shown.ends_with("in full") || shown.ends_with("need lines")), "{shown:?}");
        menu(&mut h, "Edit", "Undo");
    }
}

#[test]
fn resize_cells_from_a_sheet_fitted_to_the_window_shows_the_whole_text() {
    let (mut h, b) = start_wrap("cell-wrap-window", None);
    set(&mut h, b, (0, 0), wrap_on());
    set_text(&mut h, &[LONG; 6].join(" "));
    edit_sheet(&mut h, |s| s.view.fit_sheet_to_window = true);
    resize_cells(&mut h, None);
    assert!(!first_sheet(&h).view.fit_sheet_to_window);
    let rows = lines(&h, "several");
    assert!(rows.len() > 1, "{rows:?}");
    assert_eq!(rows.join(" "), [LONG; 6].join(" "));
}

/// The table's own double click to fit a column has no effect in the egui version in use; this is for the
/// day it has.
#[test]
fn a_double_click_on_the_border_keeps_the_width_of_wrapped_text() {
    let (mut h, b) = start_wrap("cell-wrap-border", Some(60));
    edit_sheet(&mut h, |s| s.columns[1].width = None);
    set(&mut h, b, (0, 0), wrap_on());
    let before = painted(&h, "several")[0].clone();
    let head = grid_text(&h, "B(Y1)").rect().center();
    double_click_at(&mut h, egui::pos2(before.2.right(), head.y));
    settle(&mut h);
    assert_eq!(painted(&h, "several")[0], before);
}

#[test]
fn floating_text_never_ends_unmarked() {
    let (mut h, b) = start_wrap("cell-float-stops", Some(60));
    let c = first_sheet(&h).columns[2].id;
    edit_sheet(&mut h, |s| s.columns[2].data = ColumnData::text(vec![String::new(); 4]));
    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text(vec![BESIDE.into(), "short".into()]);
    });
    set(&mut h, b, (0, 0), CellFormat { float: Some(true), ..Default::default() });
    let whole = painted(&h, "several")[0].clone();
    assert_eq!(whole.0, [BESIDE]);
    let stopped = |h: &Harness<'static, ArgosApp>, why: &str| {
        let (rows, _, clip) = painted(h, "several")[0].clone();
        assert!(rows.len() == 1 && rows[0].ends_with('…'), "{why}: {rows:?}");
        assert!(clip.width() < whole.2.width(), "{why}: {clip:?}");
    };
    // A fill beside it would be painted over the text.
    let fill = argos_core::color::Color::rgb(255, 255, 0);
    set(&mut h, c, (0, 0), CellFormat { fill: Some(fill), ..Default::default() });
    stopped(&h, "a filled neighbour");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(painted(&h, "several")[0], whole);
    // A selected column does not stop it (Origin, 2026-12-24), nor does one selected cell.
    click_text(&mut h, "C(Y1)");
    assert_eq!(painted(&h, "several")[0], whole, "a selected neighbour");
    click_text(&mut h, "short");
    assert_eq!(painted(&h, "several")[0], whole);
    // Nor does it run over a cell that holds something.
    edit_sheet(&mut h, |s| s.columns[2].data = ColumnData::numeric(vec![7.0]));
    stopped(&h, "a cell with a number");
    // Where the room is used up the text ends in the mark, too.
    edit_sheet(&mut h, |s| s.columns[2].data = ColumnData::text(vec![String::new(); 4]));
    set_text(&mut h, &[LONG; 20].join(" "));
    let rows = lines(&h, "several");
    assert!(rows.len() == 1 && rows[0].ends_with('…'), "{rows:?}");
}

#[test]
fn wrap_text_is_kept_in_the_project_file_and_absent_from_other_projects() {
    let (mut h, b) = start_wrap("cell-wrap-save", Some(60));
    let old = serde_json::to_string(project(&h)).unwrap();
    assert!(!old.contains("\"wrap\""), "a project without the switch is written as before");
    let dir = save_dir("cell-wrap");
    let path = dir.join("wrap.argos");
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
    edit_sheet(&mut h, |s| s.frozen = argos_core::Frozen { rows: 1, columns: 2 });
    let found = painted(&h, "several");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].0.len() > 1);
}

/// Print and pictures follow this (T754), so that a cut number never reads as another one.
#[test]
fn a_number_too_wide_for_its_cell_ends_in_the_mark() {
    let (mut h, _) = start_wrap("cell-wrap-wide-number", None);
    edit_sheet(&mut h, |s| {
        s.columns[2].data = ColumnData::numeric(vec![-1.234_56e-10, 123_456.789_01, 3.0]);
        s.columns[2].width = Some(7);
    });
    for start in ["-1.2", "12345"] {
        let shown = lines(&h, start);
        assert!(shown.len() == 1 && shown[0].ends_with('…'), "{shown:?}");
    }
}

/// [`start_wrap`] with B's comments on three lines, in a column 20 characters wide.
fn start_label(tag: &str) -> (Harness<'static, ArgosApp>, argos_core::ColumnId) {
    let (mut h, b) = start_wrap(tag, None);
    edit_sheet(&mut h, |s| {
        s.view.comments = true;
        s.columns[1].comments = "first line\nsecond line\nthird line".into();
        s.columns[1].width = Some(20);
    });
    (h, b)
}

fn label_wrap(column: argos_core::ColumnId, row: argos_core::cellformat::LabelKind) -> FormatTarget {
    FormatTarget::label_rows(vec![column], vec![row])
}

#[test]
fn comments_of_several_lines_show_every_line_when_wrap_text_is_on_for_the_label() {
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-lines");
    assert_eq!(lines(&h, "first"), ["first line"], "one line until Wrap Text is on");
    let top = grid_text(&h, "short").rect().top();
    edit_sheet(&mut h, |s| {
        s.apply_cell_format(label_wrap(b, LabelKind::Comments), wrap_on());
    });
    assert_eq!(lines(&h, "first"), ["first line", "second line", "third line"]);
    // The row grows by the lines it needs: the data below moves down by about two line heights.
    let moved = grid_text(&h, "short").rect().top() - top;
    assert!((moved - 2.0 * 16.0).abs() <= 8.0, "moved {moved}");
}

#[test]
fn wrap_text_is_in_the_menu_of_a_wrapping_label_and_one_undo_takes_it_back() {
    let (mut h, _) = start_label("label-wrap-menu");
    let before = project(&h).clone();
    right_click(&mut h, "B Comments");
    menu_path(&mut h, &["Set Data Style", "Wrap Text"]);
    assert_eq!(h.state().doc.undo_label(), Some("Set Data Style"));
    assert_eq!(lines(&h, "first").len(), 3);

    // The menu now carries the tick and takes the switch off again.
    right_click(&mut h, "B Comments");
    menu_path(&mut h, &["Set Data Style"]);
    menu_path(&mut h, &["\u{2713} Wrap Text"]);
    assert_eq!(lines(&h, "first"), ["first line"]);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(lines(&h, "first").len(), 3);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before, "one Undo takes Wrap Text back");
}

#[test]
fn a_long_name_wraps_in_a_narrow_column_and_a_wide_one_shows_it_in_one_line() {
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-name");
    edit_sheet(&mut h, |s| {
        s.view.long_name = true;
        s.columns[1].long_name = LONG.into();
        s.apply_cell_format(label_wrap(b, LabelKind::LongName), wrap_on());
    });
    let narrow = lines(&h, "several");
    assert!(narrow.len() > 1, "{narrow:?}");
    assert_eq!(narrow.join(" "), LONG, "the joined lines give the whole name");
    let short_top = grid_text(&h, "short").rect().top();
    edit_sheet(&mut h, |s| s.columns[1].width = Some(80));
    assert_eq!(lines(&h, "several"), [LONG], "one line in the wide column");
    let wide_top = grid_text(&h, "short").rect().top();
    assert!(wide_top < short_top, "the row is its usual height again: {wide_top} {short_top}");
}

#[test]
fn a_drag_of_the_column_border_changes_the_lines_and_the_row_height() {
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-drag");
    edit_sheet(&mut h, |s| {
        s.view.long_name = true;
        s.columns[1].long_name = LONG.into();
        s.columns[1].width = None;
        s.apply_cell_format(label_wrap(b, LabelKind::LongName), wrap_on());
    });
    let wide = lines(&h, "several");
    let top = grid_text(&h, "short").rect().top();
    let revision = h.state().doc.revision();
    // The label is clipped at the right border of its column.
    let border = egui::pos2(painted(&h, "several")[0].2.right(), grid_text(&h, "B(Y1)").rect().center().y);
    drag(&mut h, border, border + egui::vec2(-60.0, 0.0));
    assert_eq!(h.state().doc.revision(), revision, "only the window knows the dragged width");
    let narrow = lines(&h, "several");
    assert!(narrow.len() > wide.len() && narrow.join(" ") == LONG, "{wide:?} {narrow:?}");
    let moved = grid_text(&h, "short").rect().top() - top;
    assert!(moved > 8.0, "the row is higher: {moved}");
}

#[test]
fn a_wrapped_math_label_is_as_high_as_the_lines_it_draws() {
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-math");
    edit_sheet(&mut h, |s| {
        s.apply_cell_format(label_wrap(b, LabelKind::Comments), wrap_on());
    });
    let mut show = |comment: &str, width: u16, start: &str| {
        edit_sheet(&mut h, |s| {
            s.columns[1].comments = comment.into();
            s.columns[1].width = Some(width);
        });
        (lines(&h, start), grid_text(&h, "short").rect().top())
    };
    let source = r"$\mathrm{Concentration}$ of $\mathrm{Calcium}$";
    for (width, count) in [(40, 1), (12, 2)] {
        let plain = show("Concentration of Calcium", width, "Conc");
        assert_eq!(plain.0.len(), count, "{plain:?}");
        assert_eq!(show(source, width, "Conc"), plain, "the same lines and the same row height");
    }
}

/// Design rule of T753: a sheet whose labels do not wrap is laid out as before, without measuring a column.
#[test]
fn labels_without_wrap_text_keep_their_usual_height() {
    use crate::actions::LabelRow;
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-off");
    edit_sheet(&mut h, |s| {
        s.columns[1].long_name = LONG.into();
        s.columns[1].formula = Some("col(A) + col(A) + col(A) + col(A) + col(A)".into());
        // Neither a wrapping data cell nor the switch on a row that does not take it changes the labels.
        s.apply_cell_format(FormatTarget::cells(vec![b], 0, Some(3)), wrap_on());
        s.apply_cell_format(label_wrap(b, LabelKind::Formula), wrap_on());
    });
    let sheet = first_sheet(&h);
    let rows = [LabelRow::LongName, LabelRow::Units, LabelRow::Comments, LabelRow::Formula];
    let width = |_: &argos_core::Column| -> f32 { panic!("no width is needed") };
    let layout = crate::worksheet_layout::Layout::new(&h.ctx, sheet, &sheet.format_index(), &rows, None, &width);
    assert_eq!(layout.labels, [crate::grid::ROW_HEIGHT * sheet.font_defaults.size_scale(); 4]);
}

/// The text of a Categories label reads every data row, so the layout makes only the texts it breaks into lines.
#[test]
fn only_a_label_with_wrap_text_has_its_text_made_for_the_layout() {
    use crate::actions::LabelRow;
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-texts");
    let made = |h: &Harness<'static, ArgosApp>| {
        let sheet = first_sheet(h);
        let rows = [LabelRow::LongName, LabelRow::Comments, LabelRow::Categories];
        let before = crate::grid::FULL_LABEL_TEXTS.get();
        crate::worksheet_layout::Layout::new(&h.ctx, sheet, &sheet.format_index(), &rows, None, &|_| 100.0);
        crate::grid::FULL_LABEL_TEXTS.get() - before
    };
    assert_eq!(made(&h), 0);
    edit_sheet(&mut h, |s| {
        s.apply_cell_format(label_wrap(b, LabelKind::Comments), wrap_on());
        s.apply_cell_format(label_wrap(b, LabelKind::Categories), wrap_on());
    });
    assert_eq!(made(&h), 1, "the comments; Categories does not take the switch");
}

#[test]
fn resize_cells_does_not_widen_a_column_for_a_wrapping_label() {
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-resize");
    edit_sheet(&mut h, |s| {
        s.columns[1].data = ColumnData::text(vec!["short".into()]);
        s.columns[1].comments = LONG.into();
    });
    resize_cells(&mut h, None);
    assert!(first_sheet(&h).columns[1].width > Some(20), "one line: as wide as the comment");
    menu(&mut h, "Edit", "Undo");
    edit_sheet(&mut h, |s| {
        s.apply_cell_format(label_wrap(b, LabelKind::Comments), wrap_on());
    });
    resize_cells(&mut h, None);
    assert_eq!(first_sheet(&h).columns[1].width, Some(20), "the column keeps its width");
}

#[test]
fn many_lines_stay_within_eight_rows_and_mark_the_cut() {
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-many");
    let many: Vec<String> = (1..=30).map(|i| format!("line {i}")).collect();
    edit_sheet(&mut h, |s| {
        s.columns[1].comments = many.join("\n");
        s.apply_cell_format(label_wrap(b, LabelKind::Comments), wrap_on());
    });
    let (rows, _, clip) = painted(&h, "line 1")[0].clone();
    assert!(rows.len() > 1 && rows.len() < 30, "{rows:?}");
    assert!(rows.last().is_some_and(|l| l.ends_with('…')), "{rows:?}");
    assert!(clip.height() <= 8.0 * 16.0 + 1.0, "{clip:?}");
    assert!(grid_text(&h, "short").rect().height() > 0.0, "the data rows are still there");
}

#[test]
fn a_wrapped_label_is_saved_and_opened_with_its_wrap_text() {
    use argos_core::cellformat::LabelKind;
    let (mut h, b) = start_label("label-wrap-save");
    edit_sheet(&mut h, |s| {
        s.apply_cell_format(label_wrap(b, LabelKind::Comments), wrap_on());
    });
    let dir = save_dir("label-wrap-save");
    let path = dir.join("label-wrap.argos");
    argos_io::save::save_project(project(&h), &path).unwrap();
    let reopened = argos_io::open_project(&path).unwrap();
    let sheet = &reopened.project.workbooks().next().unwrap().sheets[0];
    let index = sheet.format_index();
    assert!(index.resolve_label(sheet, b, &LabelKind::Comments).wrap);
    assert!(!index.resolve_label(sheet, b, &LabelKind::Units).wrap);
}

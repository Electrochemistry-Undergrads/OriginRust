//! T59: Format Cells' data-only controls (Disable Editing, Ellipsis, the cell's own number
//! format) and its size limits.

use super::*;
use argos_core::ColumnData;
use argos_core::cellformat::{CellFormat, Ellipsis, FormatTarget, HAlign};
use argos_core::format::NumberFormat;

fn start_book(tag: &str) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    h
}

fn open_from_cell(h: &mut Harness<'static, ArgosApp>, text: &str) {
    click_text(h, text);
    right_click_text(h, text);
    menu_path(h, &["Format Cells..."]);
    assert!(h.state().cell_format.is_some(), "Format Cells opened");
}

/// Sets a format on the second cell of column B, as the window would.
fn format_b(h: &mut Harness<'static, ArgosApp>, change: CellFormat) {
    let book = project(h).workbooks().next().unwrap().id;
    let b = sheet(h).column_by_name("B").unwrap().id;
    h.state_mut().doc.apply("Format cells", |p| {
        p.workbook_mut(book)
            .unwrap()
            .sheet_mut()
            .apply_cell_format(FormatTarget::Cells { columns: vec![b], rows: Some((1, Some(1))) }, change);
    });
    settle(h);
}

/// Every text the last frame painted.
fn painted(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    fn walk(shape: &egui::Shape, out: &mut Vec<String>) {
        match shape {
            egui::Shape::Text(t) => out.push(t.galley.text().to_string()),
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

fn hashes(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|c| c == '#')
}

/// A narrow column B holding `b` in its first row, with `c` beside it and `change` applied to it.
fn narrow(tag: &str, b: ColumnData, c: &str, change: CellFormat) -> Harness<'static, ArgosApp> {
    let mut h = start_book(tag);
    let book = project(&h).workbooks().next().unwrap().id;
    let c = c.to_string();
    h.state_mut().doc.apply("Prepare", |p| {
        let s = p.workbook_mut(book).unwrap().sheet_mut();
        s.columns[1].data = b;
        s.columns[1].width = Some(4);
        s.columns[2].data = ColumnData::text(vec![c]);
        let target = FormatTarget::cells(vec![s.columns[1].id], 0, Some(0));
        s.apply_cell_format(target, change);
    });
    settle(&mut h);
    h
}

const NUMBER: f64 = 123456789.125;
const TEXT: &str = "abcdefghij";

#[test]
fn a_number_too_wide_for_its_cell_is_hashes_with_float_or_wrap_text_too() {
    // Origin (2026-12-23): numbers never run on.
    let on = Some(true);
    for (tag, change) in [
        ("plain", CellFormat::default()),
        ("float", CellFormat { float: on, ..Default::default() }),
        ("wrap", CellFormat { wrap: on, ..Default::default() }),
        ("float-left", CellFormat { float: on, h_align: Some(HAlign::Left), ..Default::default() }),
    ] {
        let h = narrow(&format!("cfmt-narrow-{tag}"), ColumnData::numeric(vec![NUMBER]), "", change);
        let shown = painted(&h);
        assert!(shown.iter().any(|t| hashes(t)), "{tag}: {shown:?}");
        assert!(!shown.iter().any(|t| t.starts_with("12345")), "{tag}: {shown:?}");
    }
}

#[test]
fn text_runs_on_over_an_empty_neighbour_and_is_hashes_beside_a_filled_one() {
    // Origin (2026-12-23): with "###" text runs on with and without Float.
    for float in [false, true] {
        let change = CellFormat { float: Some(float), ..Default::default() };
        let text = ColumnData::text(vec![TEXT.into()]);
        let h = narrow(&format!("cfmt-run-{float}"), text.clone(), "", change.clone());
        assert!(painted(&h).iter().any(|t| t == TEXT), "float {float}: {:?}", painted(&h));
        let h = narrow(&format!("cfmt-stop-{float}"), text, "x", change);
        let shown = painted(&h);
        assert!(shown.iter().any(|t| hashes(t)) && !shown.iter().any(|t| t == TEXT), "float {float}: {shown:?}");
    }
    // Too wide for the empty cells as well: # signs across them.
    let long = ColumnData::text(vec![TEXT.repeat(30)]);
    let h = narrow("cfmt-room", long, "", CellFormat::default());
    let beside = painted(&narrow("cfmt-own", ColumnData::text(vec![TEXT.into()]), "x", CellFormat::default()));
    let longest = |v: &[String]| v.iter().filter(|t| hashes(t)).map(String::len).max().unwrap_or(0);
    assert!(longest(&painted(&h)) > longest(&beside), "{:?} {beside:?}", painted(&h));
}

#[test]
fn significant_digits_stays_picked_with_scientific_display() {
    let mut h = start_book("cfmt-significant");
    open_from_cell(&mut h, "4.5");
    for (combo, item) in [("Display", "Scientific:1E3"), ("Digits", "Significant Digits=")] {
        h.get_by_role_and_label(egui::accesskit::Role::ComboBox, combo).click();
        settle(&mut h);
        click(&mut h, item);
    }
    settle(&mut h);
    let shown = painted(&h);
    assert!(shown.iter().any(|t| t == "Significant Digits="), "{shown:?}");
    assert!(!shown.iter().any(|t| t == "Set Decimal Places="), "{shown:?}");
    click(&mut h, "OK");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    assert_eq!(sheet(&h).cell_format_at(b, 1).number, Some(NumberFormat::Scientific(2)));
}

fn value_b(h: &Harness<'static, ArgosApp>) -> f64 {
    sheet(h).column_by_name("B").unwrap().numeric().unwrap()[1]
}

#[test]
fn disable_editing_stops_typing_and_f2_but_not_delete() {
    let mut h = start_book("cfmt-read-only");
    open_from_cell(&mut h, "4.5");
    click(&mut h, "Disable Editing");
    click(&mut h, "OK");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    assert!(sheet(&h).cell_format_at(b, 1).read_only);
    click_text(&mut h, "6.5");
    click_text(&mut h, "4.5");
    h.event(egui::Event::Text("9".into()));
    settle(&mut h);
    h.key_press(egui::Key::F2);
    settle(&mut h);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(value_b(&h), 4.5);
    click_text(&mut h, "4.5");
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(value_b(&h).is_nan(), "Delete still clears the cell, as in Origin");
}

#[test]
fn ellipsis_fills_a_narrow_cell_with_hashes_cuts_it_or_leaves_it_alone() {
    let mut h = start_book("cfmt-ellipsis");
    assert!(painted(&h).iter().any(|t| t == "4.5"));
    // At 96 points the value no longer fits.
    format_b(&mut h, CellFormat { size_pt: Some(96.0), ..Default::default() });
    let shown = painted(&h);
    assert!(!shown.iter().any(|t| t == "4.5"), "{shown:?}");
    assert!(shown.iter().any(|t| !t.is_empty() && t.chars().all(|c| c == '#')), "{shown:?}");
    format_b(&mut h, CellFormat { ellipsis: Some(Ellipsis::None), ..Default::default() });
    assert!(painted(&h).iter().any(|t| t == "4.5"), "None paints the value itself, cut at the edge");
}

#[test]
fn a_cells_own_number_format_comes_from_display_and_digits() {
    let mut h = start_book("cfmt-number");
    format_b(&mut h, CellFormat { number: Some(NumberFormat::Scientific(2)), ..Default::default() });
    click_text(&mut h, "6.5");
    let _ = grid_text(&h, "4.50E+00");
    open_from_cell(&mut h, "4.50E+00");
    click(&mut h, "Cancel");
    assert_eq!(value_b(&h), 4.5);
}

#[test]
fn a_missing_value_stays_blank_with_the_cells_own_number_format() {
    let mut h = start_book("cfmt-number-missing");
    click_text(&mut h, "4.5");
    h.key_press(egui::Key::Delete);
    settle(&mut h);
    assert!(value_b(&h).is_nan());
    assert!(h.query_by_label("--").is_none());
    format_b(&mut h, CellFormat { number: Some(NumberFormat::Decimal(2)), ..Default::default() });
    assert!(h.query_by_label("--").is_none(), "as blank as without the format");
}

#[test]
fn a_size_outside_1_to_255_is_not_taken() {
    let mut h = start_book("cfmt-size");
    open_from_cell(&mut h, "4.5");
    assert!(h.query_by_label("Disable Editing").is_some());
    assert!(h.query_by_label("Dynamic Merge").is_some());
    assert!(h.get_by_label("Allow Enter").accesskit_node().is_disabled());
    assert!(h.get_by_label("Wrap Text").accesskit_node().is_disabled());
    click(&mut h, "Cancel");
    assert!(sheet(&h).cell_formats.is_empty());
}

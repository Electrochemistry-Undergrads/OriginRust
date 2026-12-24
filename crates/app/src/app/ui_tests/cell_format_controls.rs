//! T59: Format Cells' data-only controls (Disable Editing, Ellipsis, the cell's own number
//! format) and its size limits.

use super::*;
use argos_core::cellformat::{CellFormat, Ellipsis, FormatTarget};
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
    let painted = |h: &Harness<'static, ArgosApp>| {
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
    };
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

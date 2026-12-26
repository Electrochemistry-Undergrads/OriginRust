//! T59: Format Cells' data-only controls (Disable Editing, Ellipsis, the cell's own number
//! format) and its size limits.

use super::*;
use argos_core::ColumnData;
use argos_core::cellformat::{CellFormat, Ellipsis, FormatTarget, HAlign};
use argos_core::format::{FormatCode, NumberFormat};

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
fn centred_and_right_aligned_text_runs_on_over_an_empty_neighbour() {
    // Origin (2026-12-24): it takes whole empty cells to the right and is aligned in them.
    for float in [false, true] {
        let mut starts = Vec::new();
        for align in [HAlign::Left, HAlign::Center, HAlign::Right] {
            let change = CellFormat { h_align: Some(align), float: Some(float), ..Default::default() };
            let text = ColumnData::text(vec![TEXT.into()]);
            let tag = format!("cfmt-align-{align:?}-{float}");
            let h = narrow(&tag, text.clone(), "", change.clone());
            assert!(!painted(&h).iter().any(|t| hashes(t)), "{tag}: {:?}", painted(&h));
            let parts = painted_parts(&h, TEXT);
            assert_eq!(parts.len(), 2, "{tag}: its own cell and C {parts:?}");
            starts.push(text_start(&h, TEXT));
            // Beside a filled cell it is # signs, as in Origin.
            let h = narrow(&format!("{tag}-filled"), text, "x", change);
            assert!(painted(&h).iter().any(|t| hashes(t)), "{tag}: {:?}", painted(&h));
        }
        assert!(starts[0] < starts[1] && starts[1] < starts[2], "float {float}: {starts:?}");
    }
    // A number stays in its cell.
    for align in [HAlign::Center, HAlign::Right] {
        let change = CellFormat { h_align: Some(align), float: Some(true), ..Default::default() };
        let h = narrow(&format!("cfmt-number-{align:?}"), ColumnData::numeric(vec![NUMBER]), "", change);
        assert!(painted(&h).iter().any(|t| hashes(t)), "{align:?}: {:?}", painted(&h));
    }
}

/// Where the first painted copy of `text` begins.
fn text_start(h: &Harness<'static, ArgosApp>, text: &str) -> f32 {
    let at = |c: &egui::epaint::ClippedShape| match &c.shape {
        egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos.x),
        _ => None,
    };
    h.output().shapes.iter().find_map(at).expect("the text is painted")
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

/// Each time `text` was painted: whether in the selection's white, and the part of the screen it
/// was clipped to.
fn painted_parts(h: &Harness<'static, ArgosApp>, text: &str) -> Vec<(bool, egui::Rect)> {
    h.output()
        .shapes
        .iter()
        .filter_map(|c| match &c.shape {
            egui::Shape::Text(t) if t.galley.text() == text => {
                Some((t.override_text_color == Some(egui::Color32::WHITE), c.clip_rect))
            }
            _ => None,
        })
        .collect()
}

/// The text in B is painted in two cells, B's own and C beside it, white where `white` says.
fn assert_runs_on(h: &Harness<'static, ArgosApp>, white: [bool; 2], what: &str) {
    let mut parts = painted_parts(h, TEXT);
    parts.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
    assert_eq!(parts.iter().map(|p| p.0).collect::<Vec<_>>(), white, "{what}: {parts:?}");
    assert!(parts[0].1.right() <= parts[1].1.left() + 1.0, "{what}: {parts:?}");
    assert!(!painted(h).iter().any(|t| hashes(t)), "{what}: {:?}", painted(h));
}

#[test]
fn a_selection_does_not_stop_text_running_on() {
    // Origin (2026-12-24): text runs on over empty cells whether its own column, the neighbour's or
    // a block of them is selected.
    let text = ColumnData::text(vec![TEXT.into()]);
    let mut h = narrow("cfmt-selected", text, "", CellFormat::default());
    assert_runs_on(&h, [false, false], "no selection");
    click_text(&mut h, "B(Y1)");
    settle(&mut h);
    assert_runs_on(&h, [true, false], "its column");
    click_text(&mut h, "C(Y1)");
    settle(&mut h);
    assert_runs_on(&h, [false, true], "the neighbour's column");
    click_text(&mut h, "B(Y1)");
    h.input_mut().modifiers = egui::Modifiers::SHIFT;
    click_text(&mut h, "C(Y1)");
    h.input_mut().modifiers = egui::Modifiers::NONE;
    settle(&mut h);
    assert_runs_on(&h, [true, true], "both columns");
}

#[test]
fn a_cells_fill_goes_with_its_text_over_the_empty_neighbour() {
    // Origin (2026-12-24): a cell with a fill and a text colour runs on too, fill and all.
    let fill = argos_core::color::Color::rgb(0, 255, 255);
    let green = argos_core::color::Color::rgb(0, 255, 0);
    let change = CellFormat { fill: Some(fill), text_color: Some(green), ..Default::default() };
    let h = narrow("cfmt-fill-run", ColumnData::text(vec![TEXT.into()]), "", change);
    assert_runs_on(&h, [false, false], "fill and text colour");
    let cyan = egui::Color32::from_rgb(0, 255, 255);
    let filled =
        h.output().shapes.iter().filter(|c| matches!(&c.shape, egui::Shape::Rect(r) if r.fill == cyan)).count();
    assert_eq!(filled, 2, "B's own cell and C");
}

#[test]
fn text_runs_on_from_a_frozen_column_into_a_selected_one() {
    // The frozen columns are drawn over the finished table, so they draw the whole run-on.
    let text = ColumnData::text(vec![TEXT.into()]);
    let mut h = narrow("cfmt-frozen-run", text, "", CellFormat::default());
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Freeze", |p| p.workbook_mut(book).unwrap().sheet_mut().frozen.columns = 2);
    settle(&mut h);
    assert_runs_on(&h, [false, false], "frozen");
    click_text(&mut h, "C(Y1)");
    settle(&mut h);
    assert_runs_on(&h, [false, true], "frozen, the neighbour's column selected");
}

#[test]
fn a_cells_custom_format_is_shown_as_custom_and_can_be_replaced() {
    let mut h = start_book("cfmt-custom");
    let code = FormatCode::new("*3 \"V\"").unwrap();
    format_b(&mut h, CellFormat { number: Some(NumberFormat::Custom(code)), ..Default::default() });
    click_text(&mut h, "6.5");
    open_from_cell(&mut h, "4.50 V");
    let shown = painted(&h);
    assert!(shown.iter().any(|t| t == "Custom: *3 \"V\""), "{shown:?}");
    assert!(!shown.iter().any(|t| t == "Default Decimal Digits"), "{shown:?}");
    // The first entry of the list was shown before; now picking it takes the custom format away.
    h.get_by_role_and_label(egui::accesskit::Role::ComboBox, "Display").click();
    settle(&mut h);
    click(&mut h, "Decimal:1000");
    click(&mut h, "OK");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    assert_eq!(sheet(&h).cell_format_at(b, 1).number, Some(NumberFormat::General));
}

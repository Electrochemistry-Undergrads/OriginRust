//! Rich Text (T208), Float (T214) and Wrap Text (T753) in the print and the worksheet image (T754).

use super::*;
use crate::fonts::FixedMetrics;
use argos_core::cellformat::{CellFormat, FormatTarget, HAlign};
use argos_core::column::{Column, ColumnData, Designation};
use argos_core::ids::ColumnId;
use argos_core::page_setup::{Margins, Orientation, Paper};
use argos_core::worksheet_row_sizes::RowHeight;
use std::num::NonZeroU16;

const LONG: &str = "several plain words that need more than one line";

fn wrap_on() -> CellFormat {
    CellFormat { wrap: Some(true), ..Default::default() }
}

fn rich_on() -> CellFormat {
    CellFormat { rich_text: Some(true), ..Default::default() }
}

fn float_on() -> CellFormat {
    CellFormat { float: Some(true), ..Default::default() }
}

/// One row: `text` in A with `style`, and the empty text columns B and C. All are 50 pt wide, so that ten
/// characters of the fixed metrics (4.4 pt each) fit. The row is `height` grid pixels high when given.
fn sheet(text: &str, style: CellFormat, height: Option<u16>) -> Worksheet {
    let mut ws = Worksheet::new("Sheet1");
    for (i, (name, text)) in [("A", text), ("B", ""), ("C", "")].into_iter().enumerate() {
        let data = ColumnData::text(vec![text.into()]);
        ws.columns.push(Column::new(ColumnId(i as u64 + 1), name, Designation::Y, data));
    }
    format(&mut ws, 1, style);
    if let Some(px) = height {
        ws.row_sizes.replace(0..1, vec![RowHeight { rows: 0..1, pixels: NonZeroU16::new(px).unwrap() }]);
    }
    ws
}

fn format(ws: &mut Worksheet, column: u64, style: CellFormat) {
    ws.apply_cell_format(FormatTarget::cells(vec![ColumnId(column)], 0, Some(0)), style);
}

fn page(ws: &Worksheet, area: (f64, f64), page: usize) -> Scene {
    let table = SheetTable::new(ws, PrintStyle::default());
    let pages = table.pages(area.0, area.1);
    scene_of(&table.draw_page_on(&pages[page], pages.len(), area), area, (0.0, 0.0), &FixedMetrics)
}

/// The cell's texts: what is drawn below the column heads, without the row number and the page number.
fn body(scene: &Scene) -> Vec<TextItem> {
    let texts = scene.layers.iter().flat_map(|l| &l.plots).filter_map(|i| match i {
        Item::Text(t) if t.y > 12.0 && t.x > 30.0 => Some(t.clone()),
        _ => None,
    });
    texts.collect()
}

fn printed(ws: &Worksheet) -> Vec<TextItem> {
    body(&page(ws, (468.0, 648.0), 0))
}

fn strings(texts: &[TextItem]) -> Vec<&str> {
    texts.iter().map(|t| t.text.as_str()).collect()
}

#[test]
fn wrapped_text_prints_as_many_lines_as_the_row_is_high() {
    // 80 px are 60 pt: room for all the lines of 8 pt type.
    let lines = printed(&sheet(LONG, wrap_on(), Some(80)));
    assert_eq!(strings(&lines), ["several", "plain", "words that", "need more", "than one", "line"]);
    assert!(lines.windows(2).all(|p| p[1].y > p[0].y + 8.0 && p[1].x == p[0].x));
    // The head is 12 pt high: the lines stay between it and the end of the row, with equal space at both ends.
    let (first, last) = (lines[0].y - 0.72 * 8.0 - 12.0, 72.0 - (lines[5].y + 0.21 * 8.0));
    assert!(first >= 0.0 && last >= 0.0 && (first - last).abs() < 1.5, "{first} {last}");
    // 28 px are 21 pt: two lines, and the mark for the rest.
    assert_eq!(strings(&printed(&sheet(LONG, wrap_on(), Some(28)))), ["several", "plain wor…"]);
    // A row of the usual height keeps its height and shows one line, on the line of its neighbours.
    let plain = printed(&sheet("several", CellFormat::default(), None));
    let one = printed(&sheet(LONG, wrap_on(), None));
    assert_eq!(strings(&one), ["several p…"]);
    assert!((one[0].y - plain[0].y).abs() < 1e-9);
    assert_eq!(
        strings(&printed(&sheet("an incomprehensible word", wrap_on(), Some(80)))),
        ["an", "incompreh…", "word"]
    );
}

#[test]
fn a_part_of_a_value_is_never_printed_unmarked() {
    for style in [wrap_on(), rich_on(), float_on()] {
        for chars in 1..12 {
            let mut ws = sheet("-5 to 5", style.clone(), None);
            ws.columns[0].width = Some(chars);
            // Something stands beside it, so that Float has no room.
            ws.columns[1].data = ColumnData::text(vec!["x".into()]);
            let shown: Vec<_> = printed(&ws).into_iter().filter(|t| t.text != "x").collect();
            assert_eq!(shown.len(), 1, "{chars}");
            assert!(shown[0].text == "-5 to 5" || shown[0].text.ends_with('…'), "{chars}: {:?}", shown[0].text);
        }
        let mut number = sheet("", style, None);
        number.columns[0].data = ColumnData::numeric(vec![-123_456.5]);
        number.columns[0].width = Some(5);
        assert_eq!(strings(&printed(&number)), ["-1234…"], "a number does not wrap, and is marked when cut");
    }
}

#[test]
fn a_mark_wider_than_the_cell_is_clipped_to_it() {
    let mut ws = sheet("-5 to 5", wrap_on(), None);
    ws.columns[0].width = Some(1);
    let scene = page(&ws, (468.0, 648.0), 0);
    assert_eq!(scene.layers.len(), 3, "the head of the column and the cell");
    let clip = scene.layers[2].clip;
    assert_eq!((clip.x, clip.y, clip.h), (30.0, 12.0, 12.0));
    assert!(clip.w < 10.0);
}

#[test]
fn rich_text_prints_its_markup_as_styled_runs() {
    let ws = sheet("\\b(m)\\+(2) \\i(x)\\-(1)", rich_on(), None);
    let runs = printed(&ws);
    assert_eq!(strings(&runs), ["m", "2", " ", "x", "1"]);
    assert!(runs[0].bold && !runs[0].italic && !runs[1].bold && runs[3].italic);
    assert!(runs[1].y < runs[0].y - 2.0 && runs[1].size < 6.0, "a superscript: {runs:?}");
    assert!(runs[4].y > runs[3].y + 1.0 && runs[4].size < 6.0, "a subscript: {runs:?}");
    assert!((runs[1].x - runs[0].x - 4.4).abs() < 1e-9, "one run after the other");
    // The manual format of the cell holds for all runs; a colour in the markup wins.
    let mut ws = sheet("\\c2(red) plain", rich_on(), None);
    let blue = Color::rgb(0, 0, 200);
    format(&mut ws, 1, CellFormat { text_color: Some(blue), italic: Some(true), ..Default::default() });
    let runs = printed(&ws);
    assert!(runs.iter().all(|r| r.italic));
    assert_eq!((runs[0].color == blue, runs[1].color), (false, blue));
    // Cut like other text, and typed as it is without the switch.
    assert_eq!(strings(&printed(&sheet("\\b(several) plain words", rich_on(), None))), ["several", " p…"]);
    assert_eq!(strings(&printed(&sheet("\\b(m)", CellFormat::default(), None))), ["\\b(m)"]);
    // Underline and strikethrough are lines in the scene.
    let rules = |text: &str| {
        let scene = page(&sheet(text, rich_on(), None), (468.0, 648.0), 0);
        scene.layers[0].plots.iter().filter(|i| matches!(i, Item::Path { .. })).count()
    };
    assert_eq!(rules("\\u(a) \\s(b)"), rules("a b") + 2);
}

#[test]
fn type_larger_than_the_row_is_clipped_to_its_cell() {
    let scene = page(&sheet("\\p300(big)", rich_on(), None), (468.0, 648.0), 0);
    assert_eq!(scene.layers.len(), 2);
    let clip = scene.layers[1].clip;
    assert_eq!((clip.x, clip.y, clip.w, clip.h), (30.0, 12.0, 50.0, 12.0));
    let normal = page(&sheet("\\b(m)\\+(2)", rich_on(), None), (468.0, 648.0), 0);
    assert_eq!(normal.layers.len(), 1, "a script needs no clip");
}

#[test]
fn wrapped_and_rich_text_follow_the_alignment() {
    for (align, anchor, edge) in [
        (HAlign::Left, Anchor::Start, 33.0),
        (HAlign::Center, Anchor::Middle, 55.0),
        (HAlign::Right, Anchor::End, 77.0),
    ] {
        let style = CellFormat { h_align: Some(align), ..wrap_on() };
        let lines = printed(&sheet(LONG, style, Some(80)));
        assert_eq!(lines.len(), 6);
        assert!(lines.iter().all(|l| l.anchor == anchor && l.x == edge), "{align:?}: {lines:?}");
        // The runs of a rich line are placed one by one.
        let style = CellFormat { h_align: Some(align), ..rich_on() };
        let runs = printed(&sheet("\\b(ab)cd", style, None));
        let start = edge - 4.0 * 4.4 * [0.0, 0.5, 1.0][align as usize - HAlign::Left as usize];
        assert!((runs[0].x - start).abs() < 1e-9 && (runs[1].x - start - 8.8).abs() < 1e-9, "{align:?}: {runs:?}");
    }
}

#[test]
fn floating_text_runs_over_empty_unfilled_neighbours() {
    let text = "several words that run on";
    let shown = |ws: &Worksheet| printed(ws)[0].text.clone();
    let mut ws = sheet(text, float_on(), None);
    assert_eq!(shown(&ws), text);
    ws.columns[1].hidden = true;
    assert_eq!(shown(&ws), "several words that r…", "a hidden column gives no room");
    ws.columns[1].hidden = false;
    format(&mut ws, 3, CellFormat { fill: Some(Color::RED), ..Default::default() });
    assert_eq!(shown(&ws), "several words that r…", "it stops at a fill");
    ws.columns[1].data = ColumnData::numeric(vec![7.0]);
    assert_eq!(shown(&ws), "several w…", "and at a cell that is not empty");
    // Right-aligned text does not float, Wrap Text wins, and off is off.
    let right = CellFormat { h_align: Some(HAlign::Right), ..float_on() };
    assert_eq!(shown(&sheet(text, right, None)), "several w…");
    let both = CellFormat { wrap: Some(true), ..float_on() };
    assert_eq!(shown(&sheet(text, both, None)), "several w…");
}

#[test]
fn floating_text_ends_in_the_mark_at_the_edge_of_the_page() {
    // Two columns to a page: C, over which the text would run on, is on the second one.
    let mut ws = sheet("several words that run on", float_on(), None);
    let area = (140.0, 200.0);
    assert_eq!(strings(&body(&page(&ws, area, 0))), ["several words that r…"]);
    assert!(body(&page(&ws, area, 1)).is_empty(), "the rest is not printed as a value of its own");
    // What fits on the page is whole.
    ws.columns[0].data = ColumnData::text(vec!["several words".into()]);
    assert_eq!(strings(&body(&page(&ws, area, 0))), ["several words"]);
}

#[test]
fn text_of_other_scripts_is_measured_by_its_own_width() {
    // Full-width characters are 8 pt wide, in a font that lacks them too: five to a line.
    let ws = sheet("测量温度与时间的关系", wrap_on(), Some(80));
    let table = SheetTable::new(&ws, PrintStyle::default());
    let slot = &table.pages(468.0, 648.0)[0];
    let scene = scene_of(&table.draw_page(slot, 1), (468.0, 648.0), (0.0, 0.0), SystemFonts::shared());
    assert_eq!(strings(&body(&scene)), ["测量温度与", "时间的关系"]);
}

#[test]
fn a_switch_that_is_off_changes_nothing() {
    let plain = sheet(LONG, CellFormat::default(), None);
    let off = CellFormat { rich_text: Some(false), float: Some(false), wrap: Some(false), ..Default::default() };
    let off = sheet(LONG, off, None);
    assert_eq!(sheet_image_svg(&plain).unwrap(), sheet_image_svg(&off).unwrap());
    let setup = PageSetup { paper: Paper::Letter, orientation: Orientation::Portrait, margins: Margins::all(72.0) };
    assert_eq!(render_sheet_emf_pages(&plain, &setup).unwrap(), render_sheet_emf_pages(&off, &setup).unwrap());
}

#[test]
fn every_kind_of_worksheet_picture_shows_the_lines() {
    let ws = sheet(LONG, wrap_on(), Some(80));
    let svg = sheet_image_svg(&ws).unwrap();
    for word in [">several", "line</text>"] {
        assert!(svg.contains(word), "{svg}");
    }
    assert!(!svg.contains('…') && svg.matches("<text").count() >= 4, "{svg}");
    assert_eq!(sheet_image_size(&ws).unwrap(), (150.0, 60.0), "the picture ends with the row");
    // Without all of them, each format carries the mark, not a sign that reads as part of a number.
    let mut cut = sheet("-5 to 5", wrap_on(), None);
    cut.columns[0].width = Some(3);
    let eps = String::from_utf8(sheet_image_bytes(&cut, "eps", 96.0).unwrap()).unwrap();
    assert!(eps.contains("(-5) show") && eps.contains("/Symbol 8 sf (\\274) show"), "{eps}");
    let emf = sheet_image_bytes(&cut, "emf", 96.0).unwrap();
    let mark: Vec<u8> = "5…".encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert!(emf.windows(4).any(|w| w == mark));
    assert!(sheet_image_pdf(&ws).unwrap().starts_with(b"%PDF"));
    // A picture of the selected cells: what stands beside the cell in the picture counts.
    let float = sheet("several words that run on", float_on(), None);
    let area = SheetImageSelection { columns: [ColumnId(1)].into(), rows: 0..1, only_rows: None, label_rows: false };
    let svg = String::from_utf8(sheet_selection_image_bytes(&float, &area, "svg", 96.0).unwrap()).unwrap();
    assert!(svg.contains("…</text>"), "{svg}");
    let area =
        SheetImageSelection { columns: [1, 2, 3].map(ColumnId).into(), rows: 0..1, only_rows: None, label_rows: false };
    let svg = String::from_utf8(sheet_selection_image_bytes(&float, &area, "svg", 96.0).unwrap()).unwrap();
    assert!(svg.contains(">several words that run on</text>"), "{svg}");
}

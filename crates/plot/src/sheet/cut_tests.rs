//! Text that does not fit is marked in the print and the worksheet image (T754): in cells without a Set
//! Data Style switch, heads, labels and row numbers, and at the edges of the page.

use super::*;
use argos_core::cellformat::{CellFormat, FormatTarget};
use argos_core::column::{Column, ColumnData, Designation};
use argos_core::ids::ColumnId;
use argos_core::page_setup::{Margins, SheetPageSetup};
use argos_core::worksheet_row_sizes::RowHeight;
use std::num::NonZeroU16;

const PAGE: (f64, f64) = (468.0, 648.0);

fn setup() -> PageSetup {
    let sheet = SheetPageSetup { margins: Margins::all(72.0), ..Default::default() };
    PageSetup { sheet, ..Default::default() }
}

fn sheet(columns: Vec<ColumnData>) -> Worksheet {
    let mut ws = Worksheet::new("Sheet1");
    for (i, data) in columns.into_iter().enumerate() {
        ws.columns.push(Column::new(ColumnId(i as u64 + 1), format!("C{i}"), Designation::Y, data));
    }
    ws
}

fn text(cells: &[&str]) -> ColumnData {
    ColumnData::text(cells.iter().map(|s| (*s).to_string()).collect())
}

fn switch(ws: &mut Worksheet, row: usize, style: CellFormat) {
    ws.apply_cell_format(FormatTarget::cells(vec![ColumnId(1)], row, Some(row)), style);
}

fn switches() -> [CellFormat; 3] {
    let none = CellFormat::default;
    [
        CellFormat { wrap: Some(true), ..none() },
        CellFormat { rich_text: Some(true), ..none() },
        CellFormat { float: Some(true), ..none() },
    ]
}

fn row_height(ws: &mut Worksheet, row: usize, px: u16) {
    ws.row_sizes.replace(row..row + 1, vec![RowHeight { rows: row..row + 1, pixels: NonZeroU16::new(px).unwrap() }]);
}

/// The texts of an SVG picture, as anyone who opens the file reads them.
fn svg_texts(svg: &str) -> Vec<String> {
    let line = |l: &str| Some(l.strip_prefix("<text")?.split_once('>')?.1.strip_suffix("</text>")?.to_string());
    svg.lines().filter_map(line).collect()
}

fn image(ws: &Worksheet) -> Vec<String> {
    svg_texts(&sheet_image_svg(ws).unwrap())
}

/// The pages of the PDF as SVG.
fn pages(ws: &Worksheet) -> Vec<String> {
    let area = check(&setup()).unwrap();
    paper_svgs(&sheet_table(ws, &setup()), &setup(), area).collect::<Result<_, _>>().unwrap()
}

/// The table with heads, row numbers and page numbers (the printout has none of them).
fn table_with_heads(ws: &Worksheet) -> SheetTable<'_> {
    SheetTable::with_metrics(ws, PrintStyle::default(), &worksheet_line_height)
}

fn scene(ws: &Worksheet, page: usize) -> Scene {
    let table = table_with_heads(ws);
    let slots = table.pages(PAGE.0, PAGE.1);
    let ops = table.draw_page_on(&slots[page], slots.len(), PAGE);
    scene_of(&ops, PAGE, (0.0, 0.0), SystemFonts::shared())
}

/// Every text of a scene with its right edge.
fn placed(scene: &Scene) -> Vec<(TextItem, f64)> {
    let texts = scene.layers.iter().flat_map(|l| &l.plots).filter_map(|i| match i {
        Item::Text(t) => {
            let font = Font { bold: t.bold, italic: t.italic, ..Font::new(&t.family, t.size) };
            let w = SystemFonts::shared().width(&t.text, &font, t.size);
            let right = match t.anchor {
                Anchor::Start => t.x + w,
                Anchor::Middle => t.x + w / 2.0,
                Anchor::End => t.x,
            };
            Some((t.clone(), right))
        }
        _ => None,
    });
    texts.collect()
}

#[test]
fn a_number_too_long_for_a_column_of_the_default_width_is_marked() {
    let numbers = ColumnData::numeric(vec![1.234_56e-10, 123_456.789_01, 12.5]);
    let ws = sheet(vec![numbers]);
    let full: Vec<String> = (0..3).map(|r| ws.columns[0].shown_text(r)).collect();
    assert_eq!(full, ["1.23456E-10", "123456.78901", "12.5"]);
    let page = svg_texts(&pages(&ws)[0]);
    for shown in [image(&ws), page] {
        for bare in ["1.23456E-1", "1.23456E", "123456.789", "123456.7", "123456"] {
            assert!(!shown.iter().any(|t| t == bare), "{bare} reads as another number: {shown:?}");
        }
        assert!(shown.iter().any(|t| t.starts_with("1.234") && t.ends_with('…')), "{shown:?}");
        assert!(shown.iter().any(|t| t.starts_with("12345") && t.ends_with('…')), "{shown:?}");
        assert!(shown.iter().any(|t| t == "12.5"), "{shown:?}");
    }
}

#[test]
fn the_names_of_label_rows_are_printed_whole() {
    let mut ws = sheet(vec![text(&["a"])]);
    let left =
        |ws: &Worksheet| placed(&scene(ws, 0)).iter().find(|(t, _)| t.text == "a").map(|(t, _)| t.x).expect("the cell");
    let without = left(&ws);
    ws.columns[0].units = "mV".into();
    assert_eq!(left(&ws), without, "a short name fits the usual width");
    ws.columns[0].long_name = "Potential".into();
    ws.columns[0].comments = "first run".into();
    ws.columns[0].params.insert("A parameter with a very long name".into(), "7".into());
    let texts: Vec<String> = placed(&scene(&ws, 0)).into_iter().map(|(t, _)| t.text).collect();
    for name in ["Long Name", "Units", "Comments"] {
        assert!(texts.iter().any(|t| t == name), "{name}: {texts:?}");
    }
    assert!(texts.iter().any(|t| t.starts_with("A para") && t.ends_with('…')), "{texts:?}");
    assert!(left(&ws) > without);
}

#[test]
fn every_text_of_a_plain_sheet_is_whole_or_marked_and_stays_in_its_cell() {
    let mut ws = sheet(vec![text(&["-5 to 5"]), ColumnData::numeric(vec![-1_234_567.5])]);
    ws.columns[0].long_name = "Not calibrated".into();
    ws.columns[1].units = "mV at 20 °C".into();
    let whole =
        ["-5 to 5", "-1234567.5", "Not calibrated", "mV at 20 °C", "C0(Y1)", "C1(Y1)", "Long Name", "Units", "1"];
    for chars in 1..20 {
        ws.columns.iter_mut().for_each(|c| c.width = Some(chars));
        let texts = placed(&scene(&ws, 0));
        assert_eq!(texts.len(), whole.len() + 1, "{chars}: none is left out");
        for (t, right) in &texts {
            assert!(
                t.text.ends_with('…') || whole.contains(&t.text.as_str()) || t.text == "Page 1 of 1",
                "{chars}: {}",
                t.text
            );
            assert!(t.text == "…" || *right <= PAGE.0, "{chars}: {} ends at {right}", t.text);
        }
    }
    // Where not even the mark fits it is clipped to its cell: 33 pt to 40.1 pt.
    ws.columns.iter_mut().for_each(|c| c.width = Some(1));
    let scene = scene(&ws, 0);
    assert_eq!(scene.layers.len(), 1 + 6, "head, label and cell of both columns");
    for l in &scene.layers[1..] {
        assert!(matches!(&l.plots[..], [Item::Text(t)] if t.text == "…"), "{:?}", l.plots);
        assert!(l.clip.x >= 30.0 - 1e-9 && l.clip.w < 8.0 && l.clip.h > 0.0, "{:?}", l.clip);
    }
}

#[test]
fn row_numbers_of_six_digits_are_whole() {
    let numbers = |n: usize| sheet(vec![ColumnData::numeric(vec![1.0; n])]);
    let (small, large) = (numbers(99_999), numbers(123_456));
    assert_eq!(table_with_heads(&small).heading_extent().0, 30.0, "up to five digits nothing changes");
    let table = table_with_heads(&large);
    assert!((30.0..40.0).contains(&table.heading_extent().0));
    let slots = table.pages(PAGE.0, PAGE.1);
    let ops = table.draw_page_on(slots.last().unwrap(), slots.len(), PAGE);
    let last = scene_of(&ops, PAGE, (0.0, 0.0), SystemFonts::shared());
    assert!(placed(&last).iter().any(|(t, _)| t.text == "123456"));
}

#[test]
fn a_printout_has_no_room_for_row_numbers_however_long_the_sheet_is() {
    let mut ws = sheet(vec![ColumnData::numeric(vec![1.0; 123_456])]);
    ws.columns[0].long_name = "Potential".into();
    assert_eq!(sheet_table(&ws, &setup()).heading_extent().0, 0.0);
}

#[test]
fn a_fraction_shows_whole_in_a_row_of_the_usual_height() {
    let mut ws = sheet(vec![text(&["\\fr(7,2)", "\\fr(5,2)", "plain"])]);
    switch(&mut ws, 0, switches()[1].clone());
    switch(&mut ws, 1, switches()[1].clone());
    let scene = scene(&ws, 0);
    assert_eq!(scene.layers.len(), 1, "nothing is clipped");
    let texts = placed(&scene);
    for (numerator, row) in [("7", 0), ("5", 1)] {
        let (t, _) = texts.iter().find(|(t, _)| t.text == numerator).unwrap();
        let top = 12.0 + 12.0 * f64::from(row);
        assert!(t.y - 0.72 * t.size >= top - 1e-9, "the numerator begins in its cell: {t:?}");
        let (two, _) = texts.iter().filter(|(t, _)| t.text == "2" && t.x > 30.0).nth(row as usize).unwrap();
        assert!(two.y <= top + 12.0, "and the denominator stands in it: {two:?}");
    }
}

#[test]
fn a_column_wider_than_the_page_is_marked_at_the_edge_of_the_printed_area() {
    let long =
        "repeated at -5 to 5 volts because the contact had failed, so that later rows must not be compared ".repeat(4);
    for style in switches().into_iter().chain([CellFormat { bold: Some(true), ..Default::default() }]) {
        let mut ws = sheet(vec![text(&[&long, "short"]), ColumnData::numeric(vec![2.5])]);
        ws.columns[0].width = Some(200);
        ws.columns[1].width = Some(200);
        ws.columns[0].long_name = long.clone();
        switch(&mut ws, 0, style);
        let texts = placed(&scene(&ws, 0));
        let cut: Vec<_> = texts.iter().filter(|(t, _)| t.text.starts_with("repeated")).collect();
        assert_eq!(cut.len(), 2);
        for (t, right) in cut {
            assert!(t.text.ends_with('…') && *right <= PAGE.0 && *right > PAGE.0 - 15.0, "{right}: {}", t.text);
        }
        // A number at the right of such a column, and its head, stand on the page as well.
        let texts = placed(&scene(&ws, 1));
        for want in ["2.5", "C1(Y1)"] {
            let (_, right) = texts.iter().find(|(t, _)| t.text == want).unwrap();
            assert!(*right <= PAGE.0, "{want} ends at {right}");
        }
        // A picture has no edge: the text goes on to the end of its column.
        assert!((sheet_image_size(&ws).unwrap().0 - 400.0 * 50.0 / 7.0).abs() < 1e-6);
        let longest = |texts: &[String]| texts.iter().map(String::len).max().unwrap();
        assert!(longest(&image(&ws)) > 2 * longest(&svg_texts(&pages(&ws)[0])));
    }
}

#[test]
fn a_row_higher_than_the_page_is_marked_at_its_last_line() {
    let long = (1..=400).map(|i| format!("w{i:03}")).collect::<Vec<_>>().join(" ");
    let mut ws = sheet(vec![text(&["first", &long, "last"]), ColumnData::numeric(vec![1.0, 2.5, 3.0])]);
    switch(&mut ws, 1, switches()[0].clone());
    row_height(&mut ws, 1, 2810);
    let texts = placed(&scene(&ws, 1));
    let lines: Vec<_> = texts.iter().filter(|(t, _)| t.text.starts_with('w')).collect();
    assert!(lines.len() > 40, "{}", lines.len());
    assert!(lines.iter().all(|(t, _)| t.y < PAGE.1 - 16.0), "all lines stand on the page");
    let last = &lines.last().unwrap().0.text;
    assert!(last.ends_with('…'), "{last}");
    // The other cells of the row, its number and the page's number are on the page, too.
    for want in ["2.5", "2", "Page 2 of 3"] {
        let (t, _) = texts.iter().find(|(t, _)| t.text == want).unwrap_or_else(|| panic!("{want}"));
        assert!(t.y < PAGE.1, "{want} at {}", t.y);
    }
    // The picture has room for the whole row.
    let picture = image(&ws);
    assert!(picture.iter().any(|t| t.ends_with("w400")) && !picture.iter().any(|t| t.ends_with('…')));
}

#[test]
fn a_cell_with_a_switch_does_not_vanish_in_a_row_lower_than_its_type() {
    for style in switches() {
        for (pt, px) in [(9.0, 10), (12.0, 14), (14.0, 16)] {
            let mut ws = sheet(vec![text(&["-5 to 5"])]);
            switch(&mut ws, 0, CellFormat { size_pt: Some(pt), ..style.clone() });
            row_height(&mut ws, 0, px);
            let shown = image(&ws);
            assert!(matches!(&shown[..], [t] if t == "-5 to 5" || t.ends_with('…')), "{style:?} {pt} {px}: {shown:?}");
        }
    }
}

#[test]
fn a_value_does_not_vanish_in_a_row_of_its_own_low_height() {
    // T819: 24 px are 18 pt, enough for the usual type; the font of the first cell was made larger afterwards.
    let mut ws = sheet(vec![text(&["first", "second", "third"]), ColumnData::numeric(vec![1.5, 2.5, 3.5])]);
    row_height(&mut ws, 0, 24);
    row_height(&mut ws, 1, 9);
    switch(&mut ws, 0, CellFormat { size_pt: Some(24.0), ..Default::default() });
    let page = svg_texts(&pages(&ws)[0]);
    let picture = image(&ws);
    for shown in [&page, &picture] {
        assert!(shown.iter().any(|t| t.starts_with('f')), "{shown:?}");
        for want in ["second", "2.5", "third", "3.5"] {
            assert!(shown.iter().any(|t| t == want), "{want}: {shown:?}");
        }
    }
    // What is higher than its row is clipped to it, not drawn over the next one.
    let scene = scene(&ws, 0);
    // The printout and a picture have no row numbers. The table of a layout page has them, the low row's too.
    assert!(!page.iter().any(|t| t == "2") && !picture.iter().any(|t| t == "2"), "{page:?} {picture:?}");
    assert!(placed(&scene).iter().any(|(t, _)| t.text == "2"), "the number of the low row");
    let layout = svg_texts(&layout_sheet_svg(&ws, (300.0, 200.0)));
    assert!(layout.iter().any(|t| t == "2") && layout.iter().any(|t| t == "second"), "{layout:?}");
    let clips: Vec<f64> = scene.layers[1..].iter().map(|l| l.clip.h).collect();
    assert!(clips.contains(&18.0) && clips.contains(&6.75), "{clips:?}");
}

#[test]
fn ideographs_of_an_emf_picture_do_not_overlap() {
    for style in [CellFormat::default(), switches()[0].clone()] {
        let mut ws = sheet(vec![text(&["测量"])]);
        switch(&mut ws, 0, style);
        let emf = sheet_image_bytes(&ws, "emf", 96.0).unwrap();
        let word = |at: usize| u32::from_le_bytes(emf[at..at + 4].try_into().unwrap()) as usize;
        let mut at = 0;
        while word(at) != 84 {
            at += word(at + 4);
        }
        // EMR_EXTTEXTOUTW: the advances in 0.01 mm; 8 pt are 282.
        let advances: Vec<usize> = (0..word(at + 44)).map(|i| word(at + word(at + 72) + 4 * i)).collect();
        assert_eq!(advances, [282, 282]);
    }
}

#[test]
fn blanks_in_a_row_are_drawn_as_wide_as_they_are_measured() {
    let mut ws = sheet(vec![text(&["a\tb 1", "a b"])]);
    switch(&mut ws, 0, switches()[0].clone());
    let svg = sheet_image_svg(&ws).unwrap();
    let line = |text: &str| svg.lines().find(|l| l.ends_with(&format!(">{text}</text>"))).unwrap().to_string();
    assert!(line("a    b 1").contains("xml:space=\"preserve\""), "{svg}");
    assert!(!line("a b").contains("xml:space"), "single blanks as before");
}

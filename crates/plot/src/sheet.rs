//! A printed worksheet (File > Print with a workbook active): the drawing instructions of
//! `argos_core::sheet_print` as scenes, so the table goes through the same EMF, SVG and PDF writers
//! as a graph page. See `docs/spec/graphing.md`, section "Printing".

use crate::fonts::{SystemFonts, TextMeasurer};
use crate::scene::{Anchor, Item, LayerScene, Scene, Stroke, TextItem};
use crate::{PlotError, Raster, Rect, emf, multipage, raster, svg};
use argos_core::Color;
use argos_core::cell_text::CUT;
use argos_core::graph::Font;
use argos_core::page_setup::PageSetup;
use argos_core::sheet_print::{Align, PrintOp, PrintStyle, SheetImageSelection, SheetTable, print_area};
use argos_core::worksheet::Worksheet;

mod cell_text;
#[cfg(test)]
mod cell_text_tests;
#[cfg(test)]
mod cut_tests;
mod image_formats;
pub use image_formats::{
    SheetImageSettings, SheetImageSize, sheet_image_bytes, sheet_image_bytes_with, sheet_picture_size,
    sheet_selection_image_bytes,
};

const FAMILY: &str = "Arial";

/// What a printed sheet comes to: the pages of the table and the size of the printed area (the
/// paper inside the margins), in points.
pub struct SheetPages {
    pub area: (f64, f64),
    pub count: usize,
}

/// `text` when it is not wider than `max_w`, otherwise as much of it as fits together with the "…" that marks
/// the cut. Never a part without the mark: "1.23456E-1" of "1.23456E-10" is another number. The mark
/// alone can be wider than `max_w`.
fn cut(text: &str, max_w: f64, font: &Font, size: f64, m: &dyn TextMeasurer) -> String {
    if m.width(text, font, size) <= max_w {
        return text.to_string();
    }
    // Blanks at the end that do not fit are no loss.
    let text = text.trim_end();
    if m.width(text, font, size) <= max_w {
        return text.to_string();
    }
    let max_w = max_w - m.width(CUT, font, size);
    // The width grows with the prefix, so the longest fitting prefix is found by bisection
    // (a long cell must not cost a measurement per character).
    let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).skip(1).chain(std::iter::once(text.len())).collect();
    let (mut lo, mut hi) = (0usize, ends.len()); // chars kept: lo fits (0 always counts), hi is the whole text
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        if m.width(&text[..ends[mid - 1]], font, size) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let kept = if lo == 0 { "" } else { &text[..ends[lo - 1]] };
    format!("{kept}{CUT}")
}

/// The scene of `ops` on a page `w` x `h` points with the content moved by `(dx, dy)`.
fn scene_of(ops: &[PrintOp], size: (f64, f64), offset: (f64, f64), m: &dyn TextMeasurer) -> Scene {
    let (dx, dy) = offset;
    let mut items = Vec::with_capacity(ops.len());
    // Text that is larger than its cell, in a layer of its own that is clipped to the cell.
    let mut clipped = Vec::new();
    for op in ops {
        match op {
            PrintOp::Fill { x, y, w, h, color } => items.push(Item::Rect {
                rect: Rect { x: x + dx, y: y + dy, w: *w, h: *h },
                fill: Some(*color),
                stroke: None,
            }),
            PrintOp::Line { x1, y1, x2, y2, width, color } => {
                let mut d = String::new();
                crate::scene::move_to(&mut d, x1 + dx, y1 + dy);
                crate::scene::line_to(&mut d, x2 + dx, y2 + dy);
                items.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(*color, *width)) });
            }
            PrintOp::Text { x, y, max_w, pad, text, align, bold, size, fmt } => {
                let family = fmt.family.as_deref().unwrap_or(FAMILY);
                let color = fmt.color.unwrap_or(Color::BLACK);
                let font = Font {
                    family: family.into(),
                    size_pt: *size,
                    bold: *bold,
                    italic: fmt.italic,
                    underline: false,
                    color,
                };
                let text = cut(text, *max_w, &font, *size, m);
                if text.is_empty() {
                    continue;
                }
                let anchor = match align {
                    Align::Left => Anchor::Start,
                    Align::Center => Anchor::Middle,
                    Align::Right => Anchor::End,
                };
                let mut drawn = Vec::with_capacity(1);
                if fmt.underline {
                    // A line under the text, a little below its baseline.
                    let w = m.width(&text, &font, *size);
                    let x0 = match align {
                        Align::Left => *x,
                        Align::Center => x - w / 2.0,
                        Align::Right => x - w,
                    };
                    let (ly, thick) = (y + dy + size * 0.12 + 0.6, (size / 16.0).max(0.4));
                    let mut d = String::new();
                    crate::scene::move_to(&mut d, x0 + dx, ly);
                    crate::scene::line_to(&mut d, x0 + w + dx, ly);
                    drawn.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(color, thick)) });
                }
                if fmt.strikeout {
                    let w = m.width(&text, &font, *size);
                    let x0 = match align {
                        Align::Left => *x,
                        Align::Center => x - w / 2.0,
                        Align::Right => x - w,
                    };
                    let metrics = m.strikeout_metrics(&font);
                    let ly = y + dy + metrics.center * size;
                    let mut d = String::new();
                    crate::scene::move_to(&mut d, x0 + dx, ly);
                    crate::scene::line_to(&mut d, x0 + w + dx, ly);
                    let stroke = Stroke::solid(color, metrics.thickness * size);
                    drawn.push(Item::Path { d, fill: None, stroke: Some(stroke) });
                }
                let too_narrow = text == CUT && m.width(&text, &font, *size) > *max_w;
                drawn.push(Item::Text(TextItem {
                    x: x + dx,
                    y: y + dy,
                    text,
                    family: family.into(),
                    size: *size,
                    bold: *bold,
                    italic: fmt.italic,
                    color,
                    anchor,
                    rotate_ccw: 0.0,
                }));
                if too_narrow {
                    // Not even the mark fits: as much of it as the cell takes.
                    let left = match align {
                        Align::Left => x - pad,
                        Align::Center => x - max_w / 2.0 - pad,
                        Align::Right => x - max_w - pad,
                    };
                    let w = (max_w + 2.0 * pad).max(0.0);
                    clipped.push(layer(Rect { x: left + dx, y: y + dy - size, w, h: 1.5 * size }, drawn));
                } else {
                    items.extend(drawn);
                }
            }
            PrintOp::CellText { x, y, w, h, pad, text, align, bold, size, fmt, rich, wrap } => {
                let cell = cell_text::Cell {
                    x: x + dx,
                    y: y + dy,
                    w: *w,
                    h: *h,
                    pad: *pad,
                    text,
                    align: *align,
                    bold: *bold,
                    size: *size,
                    fmt,
                    rich: *rich,
                    wrap: *wrap,
                };
                let (drawn, outside) = cell_text::place(&cell, m, &line_height_em);
                if outside {
                    clipped.push(layer(Rect { x: cell.x, y: cell.y, w: cell.w, h: cell.h }, drawn));
                } else {
                    items.extend(drawn);
                }
            }
        }
    }
    let full = Rect { x: 0.0, y: 0.0, w: size.0, h: size.1 };
    Scene {
        width: size.0,
        height: size.1,
        background: Color::WHITE,
        layers: std::iter::once(layer(full, items)).chain(clipped).collect(),
    }
}

fn layer(clip: Rect, items: Vec<Item>) -> LayerScene {
    LayerScene {
        clip,
        grid: Vec::new(),
        plots: items,
        overlay: Vec::new(),
        underlay_len: 0,
        data_on_top: false,
        objects: Vec::new(),
    }
}

fn check(setup: &PageSetup) -> Result<(f64, f64), PlotError> {
    let m = setup.sheet.margins;
    if ![m.left, m.top, m.right, m.bottom].iter().all(|v| v.is_finite() && *v >= 0.0) {
        return Err(PlotError::Size("invalid print margins".into()));
    }
    let area = print_area(setup);
    if !(area.0 > 0.0 && area.1 > 0.0) {
        return Err(PlotError::Size("print margins leave no space on the paper".into()));
    }
    Ok(area)
}

fn line_height_em(family: &str, bold: bool, italic: bool) -> f64 {
    crate::worksheet_font(family, bold, italic).map_or(1.2, |f| f.line_height_em)
}

fn worksheet_line_height(style: argos_core::cellformat::ResolvedStyle<'_>, size: f64) -> f64 {
    size * line_height_em(style.font.unwrap_or(FAMILY), style.bold, style.italic) + 2.0
}

fn sheet_table<'a>(sheet: &'a Worksheet, setup: &PageSetup) -> SheetTable<'a> {
    SheetTable::with_metrics(sheet, PrintStyle::printed(setup.sheet.page_number), &worksheet_line_height)
}

/// Where the sheet's printed pages break on the paper of `setup` (Page Break Preview Lines, T185).
pub fn sheet_page_breaks(
    sheet: &Worksheet,
    setup: &PageSetup,
) -> Result<argos_core::sheet_print::PageBreaks, PlotError> {
    let area = check(setup)?;
    Ok(sheet_table(sheet, setup).page_breaks(area.0, area.1))
}

/// How many pages the sheet prints on and the printed area.
pub fn sheet_pages(sheet: &Worksheet, setup: &PageSetup) -> Result<SheetPages, PlotError> {
    let area = check(setup)?;
    let table = sheet_table(sheet, setup);
    Ok(SheetPages { area, count: table.pages(area.0, area.1).len() })
}

/// One metafile per page, each the size of the printed area; the printer path places it inside
/// the margins ([`argos_core::page_setup::placement`]), at scale 1 when the printer can reach the
/// margins.
pub fn render_sheet_emf_pages(sheet: &Worksheet, setup: &PageSetup) -> Result<Vec<Vec<u8>>, PlotError> {
    let area = check(setup)?;
    let fonts = SystemFonts::shared();
    let table = sheet_table(sheet, setup);
    let pages = table.pages(area.0, area.1);
    Ok(pages
        .iter()
        .map(|p| {
            emf::write_emf(&scene_of(&table.draw_page_on(p, pages.len(), area), area, (0.0, 0.0), fonts), 1.0, fonts)
        })
        .collect())
}

fn paper_svgs<'a>(
    table: &'a SheetTable<'a>,
    setup: &'a PageSetup,
    area: (f64, f64),
) -> impl Iterator<Item = Result<String, PlotError>> + 'a {
    let fonts = SystemFonts::shared();
    let pages = table.pages(area.0, area.1);
    let n = pages.len();
    let (pw, ph) = setup.for_sheet().paper_pt(0.0, 1.0);
    pages.into_iter().map(move |p| {
        let m = setup.sheet.margins;
        let scene = scene_of(&table.draw_page_on(&p, n, area), (pw, ph), (m.left, m.top), fonts);
        Ok(svg::write_svg(&scene))
    })
}

/// The sheet as a vector PDF, one paper-sized page per table page, the table inside the margins.
pub fn render_sheet_pdf(sheet: &Worksheet, setup: &PageSetup) -> Result<Vec<u8>, PlotError> {
    let area = check(setup)?;
    let table = sheet_table(sheet, setup);
    multipage::svgs_to_pdf(paper_svgs(&table, setup, area), SystemFonts::shared())
}

/// One page of the printed area as pixels (Print Preview), `pixels_per_point` 1 = 72 dpi.
/// `page` counts from 0.
pub fn render_sheet_raster(
    sheet: &Worksheet,
    setup: &PageSetup,
    page: usize,
    pixels_per_point: f64,
) -> Result<Raster, PlotError> {
    let area = check(setup)?;
    let fonts = SystemFonts::shared();
    let table = sheet_table(sheet, setup);
    let pages = table.pages(area.0, area.1);
    let slot = pages.get(page).ok_or_else(|| PlotError::Size(format!("the sheet has no page {}", page + 1)))?;
    let scene = scene_of(&table.draw_page_on(slot, pages.len(), area), area, (0.0, 0.0), fonts);
    raster::rasterise(&svg::write_svg(&scene), pixels_per_point, fonts)
}

/// File > Export > Worksheet as Image (T97): the sheet as Origin 2016's `expWks` draws it, measured
/// 2026-11-16 (`docs/spec/workbook-model.md` 13k): the label rows filled light yellow and the cells,
/// without the column heads, the row numbers or grid lines, one picture for the whole sheet. Built from
/// the printed table (one page holding every row and column) with those parts left out.
pub fn sheet_image_svg(sheet: &Worksheet) -> Result<String, PlotError> {
    Ok(svg::write_svg(&sheet_image_scene(sheet, None)?))
}

/// The size in points of the picture of `selection` (the whole sheet with `None`).
pub fn sheet_selection_image_size(
    sheet: &Worksheet,
    selection: Option<&SheetImageSelection>,
) -> Result<(f64, f64), PlotError> {
    let s = sheet_image_scene(sheet, selection)?;
    Ok((s.width, s.height))
}

/// The worksheet image's size in points.
pub fn sheet_image_size(sheet: &Worksheet) -> Result<(f64, f64), PlotError> {
    let s = sheet_image_scene(sheet, None)?;
    Ok((s.width, s.height))
}

fn sheet_image_scene(sheet: &Worksheet, selection: Option<&SheetImageSelection>) -> Result<Scene, PlotError> {
    let fonts = SystemFonts::shared();
    let style = PrintStyle::default();
    let table = match selection {
        Some(area) => SheetTable::with_selected_image_metrics(sheet, style, &worksheet_line_height, area),
        None => SheetTable::with_image_metrics(sheet, style, &worksheet_line_height),
    };
    let needs_cells = selection.is_some_and(|area| !area.label_rows);
    if needs_cells && (table.column_count() == 0 || table.row_count() == 0) {
        return Err(PlotError::Size("the selection has no visible data cells".into()));
    }
    let slot = if selection.is_some() {
        argos_core::sheet_print::PageSlot { number: 1, rows: 0..table.row_count(), cols: 0..table.column_count() }
    } else {
        table
            .pages(1.0e9, 1.0e9)
            .into_iter()
            .next()
            .ok_or_else(|| PlotError::Size("the sheet has nothing to draw".into()))?
    };
    let (dx, dy) = table.heading_extent();
    let full_rows = selection.is_some() || sheet.view.cell_measurements.row_height.is_some();
    let mut ops = Vec::new();
    let (mut w, mut h) = (0.0_f64, 0.0_f64);
    for op in table.draw_page(&slot, 1) {
        match op {
            PrintOp::Line { y2, .. } => {
                if full_rows {
                    h = h.max(y2 - dy);
                }
            }
            PrintOp::Fill { x, y, w, h, .. } if x + w <= dx || y + h <= dy => {}
            PrintOp::Fill { x, y, w: fw, h: fh, color } => {
                w = w.max(x + fw - dx);
                h = h.max(y + fh - dy);
                ops.push(PrintOp::Fill { x: x - dx, y: y - dy, w: fw, h: fh, color });
            }
            // Row numbers and label row titles stand left of the first column; the head names on its row.
            PrintOp::Text { x, y, .. } if x <= dx || y <= dy => {}
            PrintOp::Text { x, y, max_w, pad, text, align, bold, size, fmt } => {
                h = h.max(y - dy + size * 0.4);
                ops.push(PrintOp::Text { x: x - dx, y: y - dy, max_w, pad, text, align, bold, size, fmt });
            }
            // The number of a row lower than its type.
            PrintOp::CellText { x, .. } if x < dx => {}
            // The picture holds the whole cell, so that none of its lines is lost at the lower edge.
            PrintOp::CellText { x, y, w, h: ch, pad, text, align, bold, size, fmt, rich, wrap } => {
                h = h.max(y + ch - dy);
                let (x, y) = (x - dx, y - dy);
                ops.push(PrintOp::CellText { x, y, w, h: ch, pad, text, align, bold, size, fmt, rich, wrap });
            }
        }
    }
    let width = w.max(table.column_widths().iter().sum::<f64>()).max(1.0);
    let height = h.max(table.head_height() - dy).max(1.0);
    Ok(scene_of(&ops, (width, height), (0.0, 0.0), fonts))
}

/// Two page units (1/600 in) in points.
const LAST_ROW_LINE_PT: f64 = 0.24;

/// A worksheet on a layout page (T237), as Origin draws it in a box `size_pt` points large: the
/// sheet's own window look from its top left corner, at a fixed scale, with only the whole columns
/// and rows that fit the box. Nothing is stretched.
pub fn layout_sheet_svg(sheet: &Worksheet, size_pt: (f64, f64)) -> String {
    let fonts = SystemFonts::shared();
    let mut table = SheetTable::with_metrics(sheet, PrintStyle::layout_page(), &worksheet_line_height);
    table.keep_labels_that_fit(size_pt.1);
    let (rownum_w, _) = table.heading_extent();
    let mut used = rownum_w;
    let cols = table
        .column_widths()
        .iter()
        .take_while(|&&w| {
            used += w;
            used <= size_pt.0 + 1e-6
        })
        .count();
    let body = size_pt.1 - table.head_height();
    let mut rows = table.rows_that_fit(body);
    // The sheet's last row also needs its bottom line, 2 page units (measured).
    if rows == table.row_count() && rows > 0 && table.rows_that_fit(body - LAST_ROW_LINE_PT) < rows {
        rows -= 1;
    }
    let slot = argos_core::sheet_print::PageSlot { number: 1, rows: 0..rows, cols: 0..cols };
    let mut scene = scene_of(&table.draw_page(&slot, 1), (size_pt.0.max(0.1), size_pt.1.max(0.1)), (0.0, 0.0), fonts);
    scene.background = Color::TRANSPARENT;
    svg::write_svg(&scene)
}

/// The worksheet image as PNG at `dpi` (the resolution is recorded in the file).
pub fn sheet_image_png(sheet: &Worksheet, dpi: f64) -> Result<Vec<u8>, PlotError> {
    sheet_png_from_svg(&sheet_image_svg(sheet)?, dpi)
}

fn sheet_png_from_svg(svg: &str, dpi: f64) -> Result<Vec<u8>, PlotError> {
    let r = raster::rasterise(svg, dpi / 72.0, SystemFonts::shared())?;
    raster::encode_png(&r, dpi)
}

/// The worksheet image as a one-page vector PDF.
pub fn sheet_image_pdf(sheet: &Worksheet) -> Result<Vec<u8>, PlotError> {
    raster::to_pdf(&sheet_image_svg(sheet)?, SystemFonts::shared())
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::column::{Column, ColumnData, Designation};
    use argos_core::ids::ColumnId;
    use argos_core::page_setup::{Margins, Orientation, Paper};

    /// Origin's worksheet on a layout page (measured 2026-12-23): a 1000 x 1000 unit box (120 pt)
    /// shows column A with the four label rows and rows 1 to 4; a 4000 x 3000 unit box (480 x 360
    /// pt) shows all four columns and rows 1 to 24.
    #[test]
    fn a_layout_page_shows_the_whole_columns_and_rows_that_fit() {
        let mut ws = Worksheet::new("Sheet1");
        let numbers = |k: f64| ColumnData::numeric((1..=40).map(|i| f64::from(i) * k).collect());
        ws.columns.push(Column::new(ColumnId(1), "A", Designation::X, numbers(1.0)));
        for (id, name, k) in [(2, "B", 7.0), (3, "C", 3.0), (4, "D", 11.0)] {
            ws.columns.push(Column::new(ColumnId(id), name, Designation::Y, numbers(k)));
        }
        ws.columns[0].long_name = "Time".into();
        let texts = |svg: &str, t: &str| svg.contains(&format!(">{t}</text>"));
        let small = layout_sheet_svg(&ws, (120.0, 120.0));
        for t in ["A(X)", "Long Name", "Units", "Comments", "F(x)=", "Time", "4"] {
            assert!(texts(&small, t), "{t}: {small}");
        }
        assert!(!texts(&small, "B(Y)") && !texts(&small, "5"), "no partial cells: {small}");
        let big = layout_sheet_svg(&ws, (480.0, 360.0));
        assert!(texts(&big, "D(Y)") && texts(&big, "24") && !texts(&big, "25"), "{big}");
    }

    /// The sheet window's rows show, blank ones too (a new book has 32), and only the label rows
    /// that fit whole under the column names.
    #[test]
    fn a_layout_page_shows_blank_rows_and_only_whole_label_rows() {
        let texts = |svg: &str, t: &str| svg.contains(&format!(">{t}</text>"));
        let empty = |values: Vec<f64>| {
            let mut ws = Worksheet::new("Sheet1");
            ws.columns.push(Column::new(ColumnId(1), "A", Designation::X, ColumnData::numeric(values.clone())));
            ws.columns.push(Column::new(ColumnId(2), "B", Designation::Y, ColumnData::numeric(values)));
            ws
        };
        // 3600 x 2400 units (432 x 288 pt) hold 18 rows.
        for mut ws in [empty(Vec::new()), empty(vec![1.0, 2.0, 3.0])] {
            let svg = layout_sheet_svg(&ws, (432.0, 288.0));
            assert!(texts(&svg, "B(Y)") && texts(&svg, "18") && !texts(&svg, "19"), "{svg}");
            // A box taller than the sheet stops at its last row.
            let tall = layout_sheet_svg(&ws, (432.0, 900.0));
            assert!(texts(&tall, "32") && !texts(&tall, "33"), "{tall}");
            ws.view.allocated_rows = Some(5);
            let five = layout_sheet_svg(&ws, (432.0, 288.0));
            assert!(texts(&five, "5") && !texts(&five, "6"), "{five}");
        }
        // All 32 rows need 3752 units, not the 3750 of their heights; the first 31 show at their exact
        // height.
        let tall = |units: f64| layout_sheet_svg(&empty(Vec::new()), (432.0, units * 0.12));
        assert!(!texts(&tall(3751.0), "32") && texts(&tall(3752.0), "32"));
        assert!(texts(&tall(3650.0), "31") && !texts(&tall(3649.0), "31"));
        // 600 x 400 units (72 x 48 pt): the names, Long Name and Units.
        let head = layout_sheet_svg(&empty(Vec::new()), (72.0, 48.0));
        assert!(texts(&head, "Long Name") && texts(&head, "Units"), "{head}");
        assert!(!texts(&head, "Comments") && !texts(&head, "F(x)=") && !texts(&head, "1"), "{head}");
    }

    #[test]
    fn worksheet_image_preserves_a_data_fill_that_matches_the_heading_fill() {
        let mut ws = Worksheet::new("Sheet1");
        ws.columns.push(Column::new(ColumnId(1), "A", Designation::Y, ColumnData::numeric(vec![10.0])));
        let gray = Color::rgb(222, 222, 222);
        let unstyled = sheet_image_svg(&ws).unwrap();
        assert!(!unstyled.to_ascii_lowercase().contains("#dedede"));
        ws.data_colors.fill = Some(gray);
        let styled = sheet_image_svg(&ws).unwrap();
        assert!(styled.to_ascii_lowercase().contains("#dedede"));
        assert!(!styled.contains("A(Y1)"));
    }

    #[test]
    fn worksheet_image_applies_missing_display_to_numeric_markers() {
        let mut ws = Worksheet::new("Sheet1");
        ws.columns.push(Column::new(ColumnId(1), "A", Designation::Y, ColumnData::numeric(vec![0.0, f64::NAN, 1.0])));
        ws.columns.push(Column::new(ColumnId(2), "B", Designation::Label, ColumnData::text(vec!["--".into()])));
        let count = |sheet: &Worksheet| sheet_image_svg(sheet).unwrap().matches(">--</text>").count();
        assert_eq!(count(&ws), 2);
        ws.view.show_missing_as_blank = Some(true);
        assert_eq!(count(&ws), 1);
        ws.view.show_missing_as_blank = Some(false);
        assert_eq!(count(&ws), 2);
    }

    #[test]
    fn worksheet_image_preserves_column_label_colors() {
        let mut ws = Worksheet::new("Sheet1");
        let mut column = Column::new(ColumnId(1), "A", Designation::Y, ColumnData::numeric(vec![10.0]));
        column.long_name = "Signal".into();
        ws.columns.push(column);
        ws.column_label_colors.fill = Some(Color::rgb(22, 33, 44));
        ws.column_label_colors.text_color = Some(Color::RED);

        let svg = sheet_image_svg(&ws).unwrap().to_ascii_lowercase();
        assert!(svg.contains("#16212c"), "{svg}");
        assert!(svg.lines().any(|line| line.contains("#ff0000") && line.contains(">signal</text>")), "{svg}");
        assert!(svg.lines().any(|line| !line.contains("#ff0000") && line.contains(">10</text>")), "{svg}");
    }

    #[test]
    fn standard_font_scales_worksheet_image_content_without_showing_the_headings() {
        let mut ws = Worksheet::new("Sheet1");
        ws.columns.push(Column::new(ColumnId(1), "A", Designation::Y, ColumnData::numeric(vec![10.0])));
        let (width, height) = sheet_image_size(&ws).unwrap();
        ws.set_standard_font(argos_core::sheet_fonts::ColumnLabelFont {
            family: "Courier New".into(),
            size_pt: Some(18.0),
        });
        let (scaled_width, scaled_height) = sheet_image_size(&ws).unwrap();
        assert_eq!(scaled_width, 2.0 * width);
        assert!(scaled_height > height);
        let svg = sheet_image_svg(&ws).unwrap();
        assert!(svg.contains("Courier New"));
        assert!(svg.contains(">10</text>"));
        assert!(!svg.contains("A(Y1)"));
    }

    #[test]
    fn the_worksheet_image_has_the_labels_and_cells_but_no_heads_numbers_or_grid() {
        // Origin's expWks picture: label rows (yellow) and cells; no "A(X)" heads, row numbers or lines.
        let mut ws = Worksheet::new("Sheet1");
        let mut b = Column::new(ColumnId(2), "B", Designation::Y, ColumnData::numeric(vec![10.0, 20.0]));
        b.long_name = "Bee".into();
        b.units = "mA".into();
        ws.columns.push(Column::new(ColumnId(1), "A", Designation::X, ColumnData::numeric(vec![7.0, 8.0])));
        ws.columns.push(b);
        let svg = sheet_image_svg(&ws).unwrap();
        let font = argos_core::sheet_fonts::ColumnLabelFont { family: String::new(), size_pt: Some(24.0) };
        ws.set_column_header_font(font.clone());
        ws.set_row_header_font(font);
        assert_eq!(sheet_image_svg(&ws).unwrap(), svg, "headings and their geometry are omitted from images");
        ws.label_colors.column_header.fill = Some(Color::RED);
        ws.label_colors.row_header.text_color = Some(Color::BLUE);
        ws.label_colors.row_header.fill = Some(Color::BLUE);
        assert_eq!(sheet_image_svg(&ws).unwrap(), svg, "heading colors are omitted from images");
        for want in [">Bee<", ">mA<", ">10<", ">20<", ">7<"] {
            assert!(svg.contains(want), "{want} missing");
        }
        for not in [">A(X)<", ">B(Y)<", ">Long Name<", ">Units<", ">1<", ">2<"] {
            assert!(!svg.contains(not), "{not} drawn");
        }
        assert!(!svg.contains("<line") && !svg.contains("<path"), "no grid lines");
        assert!(
            svg.contains("#FFFFD6") || svg.contains("#ffffd6") || svg.contains("255,255,214"),
            "the yellow label fill"
        );
        let png = sheet_image_png(&ws, 96.0).unwrap();
        assert_eq!(&png[1..4], b"PNG");
        assert!(sheet_image_pdf(&ws).unwrap().starts_with(b"%PDF"));
    }

    #[test]
    fn cut_keeps_the_longest_prefix_that_fits_with_its_mark() {
        let f = Font {
            family: FAMILY.into(),
            size_pt: 10.0,
            bold: false,
            italic: false,
            underline: false,
            color: Color::BLACK,
        };
        let m = crate::fonts::FixedMetrics; // 5.5 pt per char
        assert_eq!(cut("abc", 100.0, &f, 10.0, &m), "abc");
        assert_eq!(cut("abcdefghij", 16.6, &f, 10.0, &m), "ab…");
        assert_eq!(cut("abcdefghij", 5.0, &f, 10.0, &m), "…", "the mark alone, not a bare part");
        assert_eq!(cut("aébcd", 16.6, &f, 10.0, &m), "aé…");
        assert_eq!(cut("abc   ", 16.6, &f, 10.0, &m), "abc", "blanks are no loss");
        let long = "x".repeat(2_000_000);
        assert_eq!(cut(&long, 55.1, &f, 10.0, &m), format!("{}…", "x".repeat(9)));
    }

    /// 130 rows, three columns, labels on two of them: 3 pages on Letter portrait.
    fn sheet() -> Worksheet {
        let mut ws = Worksheet::new("Sheet1");
        let n = 130;
        ws.columns = vec![
            Column::new(ColumnId(1), "A", Designation::X, ColumnData::numeric((1..=n).map(f64::from).collect()))
                .with_labels("Index", "n", ""),
            Column::new(
                ColumnId(2),
                "B",
                Designation::Y,
                ColumnData::numeric((1..=n).map(|i| f64::from(i).sqrt()).collect()),
            )
            .with_labels("Root", "", "of the index"),
            Column::new(
                ColumnId(3),
                "C",
                Designation::Y,
                ColumnData::text((1..=n).map(|i| format!("row {i}")).collect()),
            ),
        ];
        ws
    }

    fn sheet_margins(pt: f64) -> argos_core::page_setup::SheetPageSetup {
        argos_core::page_setup::SheetPageSetup { margins: Margins::all(pt), ..Default::default() }
    }

    fn setup() -> PageSetup {
        PageSetup {
            paper: Paper::Letter,
            orientation: Orientation::Portrait,
            margins: Margins::all(72.0),
            sheet: argos_core::page_setup::SheetPageSetup { margins: Margins::all(72.0), ..Default::default() },
        }
    }

    #[test]
    fn the_sheet_has_the_pages_its_rows_need() {
        let p = sheet_pages(&sheet(), &setup()).unwrap();
        assert_eq!(p.area, (468.0, 648.0));
        assert_eq!(p.count, 3);
    }

    #[test]
    fn margins_that_leave_no_room_are_refused() {
        let s = PageSetup { sheet: sheet_margins(400.0), ..setup() };
        assert!(sheet_pages(&sheet(), &s).is_err());
        assert!(render_sheet_pdf(&sheet(), &s).is_err());
    }

    #[test]
    fn one_metafile_per_page_of_the_printed_area() {
        let pages = render_sheet_emf_pages(&sheet(), &setup()).unwrap();
        assert_eq!(pages.len(), 3);
        // An enhanced metafile starts with an EMR_HEADER record (type 1) and has " EMF" at 40.
        for p in &pages {
            assert_eq!(u32::from_le_bytes(p[0..4].try_into().unwrap()), 1);
            assert_eq!(&p[40..44], b" EMF");
        }
        // The last page holds fewer rows, so its metafile is smaller than the first.
        assert!(pages[2].len() < pages[0].len());
    }

    #[test]
    fn the_pdf_has_a_paper_sized_page_per_table_page() {
        let pdf = render_sheet_pdf(&sheet(), &setup()).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let text = String::from_utf8_lossy(&pdf);
        assert_eq!(text.matches("/Type /Page\n").count() + text.matches("/Type /Page ").count(), 3, "pages");
        assert!(text.contains("612") && text.contains("792"), "Letter portrait media box");
    }

    #[test]
    fn a_preview_page_is_the_printed_area_and_has_ink() {
        let r = render_sheet_raster(&sheet(), &setup(), 0, 1.0).unwrap();
        assert_eq!((r.width, r.height), (468, 648));
        assert!(r.rgba.chunks(4).any(|p| p[0] < 100), "grid and text are drawn");
        assert!(render_sheet_raster(&sheet(), &setup(), 3, 1.0).is_err(), "no fourth page");
    }

    fn styled_sheet() -> Worksheet {
        use argos_core::cellformat::{CellFormat, FormatTarget, HAlign};
        let mut ws = sheet();
        ws.apply_cell_format(
            FormatTarget::cells(vec![ColumnId(3)], 0, Some(0)),
            CellFormat {
                bold: Some(true),
                italic: Some(true),
                underline: Some(true),
                font: Some("Courier New".into()),
                size_pt: Some(18.0),
                text_color: Some(Color::rgb(200, 0, 0)),
                fill: Some(Color::rgb(0, 200, 0)),
                h_align: Some(HAlign::Center),
                rich_text: None,
                float: None,
                wrap: None,
                read_only: None,
                ellipsis: None,
                number: None,
                strikeout: None,
                v_align: None,
            },
        );
        ws
    }

    #[test]
    fn a_styled_cell_becomes_styled_text_an_underline_and_a_fill_in_the_scene() {
        let ws = styled_sheet();
        let table = SheetTable::new(&ws, PrintStyle::default());
        let area = (468.0, 648.0);
        let pages = table.pages(area.0, area.1);
        let scene = scene_of(&table.draw_page(&pages[0], pages.len()), area, (0.0, 0.0), &crate::fonts::FixedMetrics);
        let items = &scene.layers[0].plots;
        let text = items
            .iter()
            .find_map(|i| match i {
                Item::Text(t) if t.text == "row 1" => Some(t),
                _ => None,
            })
            .expect("the formatted cell is drawn");
        assert!(text.bold && text.italic);
        assert_eq!(
            (text.family.as_str(), text.color, text.anchor),
            ("Courier New", Color::rgb(200, 0, 0), Anchor::Middle)
        );
        assert_eq!(text.size, 18.0 * 8.0 / 9.0);
        let plain = items
            .iter()
            .find_map(|i| match i {
                Item::Text(t) if t.text == "row 2" => Some(t),
                _ => None,
            })
            .unwrap();
        assert!(!plain.bold && !plain.italic && plain.family == FAMILY && plain.color == Color::BLACK);
        // The underline is a red line just below the baseline, as wide as the text.
        let line = items
            .iter()
            .find(|i| matches!(i, Item::Path { stroke: Some(s), .. } if s.color == Color::rgb(200, 0, 0)))
            .expect("underline");
        let Item::Path { d, .. } = line else { unreachable!() };
        assert!(d.starts_with('M'), "{d}");
        assert!(
            items.iter().any(|i| matches!(i, Item::Rect { fill: Some(f), .. } if *f == Color::rgb(0, 200, 0))),
            "the cell fill"
        );
    }

    #[test]
    fn a_styled_sheet_prints_to_pdf_and_a_preview_with_the_fill_in_it() {
        let ws = styled_sheet();
        let pdf = render_sheet_pdf(&ws, &setup()).unwrap();
        assert!(pdf.starts_with(b"%PDF"));
        let r = render_sheet_raster(&ws, &setup(), 0, 2.0).unwrap();
        let green = r.rgba.chunks(4).filter(|p| p[0] < 10 && p[1] > 190 && p[2] < 10).count();
        assert!(green > 100, "the green cell fill is in the preview ({green} pixels)");
        let plain = render_sheet_raster(&sheet(), &setup(), 0, 2.0).unwrap();
        assert_eq!(plain.rgba.chunks(4).filter(|p| p[0] < 10 && p[1] > 190 && p[2] < 10).count(), 0);
    }

    #[test]
    fn long_text_is_cut_to_its_cell() {
        let m = crate::fonts::FixedMetrics;
        let font = Font::new("Arial", 8.0);
        // 0.55 * 8 = 4.4 pt a character: 20 pt hold four.
        assert_eq!(cut("abcdefgh", 20.0, &font, 8.0, &m), "abc…");
        assert_eq!(cut("ab", 20.0, &font, 8.0, &m), "ab");
    }
}

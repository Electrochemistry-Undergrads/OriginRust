//! How high the text of cells is: for the double click on the border of a row number (T819) and for Resize Cells
//! to Fit Content (T59).

use super::WRAP_MARGIN;
use super::row_resize::{Rows, pixels};
use argos_core::cellformat::{ResolvedStyle, clamp_cell_pt};
use argos_core::worksheet_row_sizes::RowSizes;
use eframe::egui::{self, Color32, FontId, Vec2};
use std::collections::HashMap;
use std::ops::Range;

/// The size of texts in the fonts of their cells.
#[derive(Default)]
pub(crate) struct TextMeasure<'a> {
    fonts: HashMap<(Option<&'a str>, bool, bool), crate::worksheet_fonts::CellFont>,
}

impl<'a> TextMeasure<'a> {
    /// The width of the widest line and the height of one: a cell that does not wrap shows only its first line.
    pub(crate) fn size(&mut self, ctx: &egui::Context, text: &str, style: &ResolvedStyle<'a>) -> Vec2 {
        if text.is_empty() {
            return Vec2::ZERO;
        }
        if style.rich_text {
            let job = super::rich_cell_layout(ctx, text, Color32::BLACK, style);
            let galley = ctx.fonts_mut(|fonts| fonts.layout_job(job));
            return Vec2::new(galley.size().x, galley.rows.first().map_or(0.0, |line| line.height()));
        }
        let face = self
            .fonts
            .entry((style.font, style.bold, style.italic))
            .or_insert_with(|| crate::worksheet_fonts::cell_font(ctx, style));
        let size = style.size_pt.map_or(12.0, |pt| clamp_cell_pt(pt) * 4.0 / 3.0);
        let id = FontId::new(size, face.family.clone());
        let mut dimensions = ctx.fonts_mut(|fonts| {
            let line_height = fonts.row_height(&id);
            // Keep only glyph metrics for plain text, even when every worksheet cell is unique.
            let width = text.split('\n').fold(0.0, |widest: f32, line| {
                let line = line.strip_suffix('\r').unwrap_or(line);
                widest.max(line.chars().map(|ch| fonts.glyph_width(&id, ch)).sum())
            });
            Vec2::new(width, line_height)
        });
        if face.synthetic_bold {
            dimensions.x += 0.6;
        }
        dimensions
    }
}

/// The set heights and the heights kept after a smaller font (`row_sizes`, `font_row_sizes`) with the rows at these
/// displayed positions fitted to their text; `widths` are the columns' widths as drawn. A row whose text needs no
/// more than its fonts loses its set height and follows its fonts again, unless the sheet has a height for all
/// rows (All Rows Height, or what Fit Sheet to Window left), which it would then fall back to.
pub(super) fn fitted_sizes(
    ctx: &egui::Context,
    rows: &Rows<'_>,
    positions: Range<usize>,
    widths: &[f32],
) -> (RowSizes, RowSizes) {
    let sheet = rows.sheet;
    let uniform = sheet.view.cell_measurements.row_height.is_some() || sheet.view.fitted_cells.row_height().is_some();
    let used = sheet.row_count();
    let formats = sheet.format_index();
    let mut measure = TextMeasure::default();
    let mut needed = |row: usize| {
        let mut height: f32 = 0.0;
        for (column, width) in sheet.columns.iter().zip(widths).filter(|(c, _)| !c.hidden && row < c.len()) {
            let style = formats.resolve(sheet, column.id, row);
            // A plain number is one line, and the fonts' height has room for that: 100,000 of them need no measuring.
            if column.data.text_cell(row).is_none() && !style.rich_text
                || column.data_range.is_some_and(|range| !range.contains(row))
            {
                continue;
            }
            let text = style.data_text(&sheet.view, column, row, true);
            height = height.max(if text.is_empty() {
                0.0
            } else if argos_core::cell_text::wraps(&style, column, row) {
                super::wrapped_height(ctx, &text, &style, width - 2.0 * WRAP_MARGIN) + 2.0
            } else {
                measure.size(ctx, &text, &style).y + 2.0
            });
        }
        f64::from(height)
    };
    let mut runs = Vec::new();
    for (span, fonts) in rows.fonts.spans(positions.clone()) {
        let fitted =
            |needed: f64| (uniform || needed > fonts + 0.01).then(|| pixels(needed.max(fonts).ceil())).flatten();
        let filled = rows.shown.map_or(used, |shown| shown.partition_point(|r| *r < used)).clamp(span.start, span.end);
        for at in span.start..filled {
            let row = rows.shown.map_or(at, |shown| shown[at]);
            rows.push_runs(at..at + 1, fitted(needed(row)), &mut runs);
        }
        rows.push_runs(filled..span.end, fitted(0.0), &mut runs);
    }
    let mut sizes = sheet.row_sizes.clone();
    sizes.set_runs(&runs);
    let mut kept = sheet.font_row_sizes.clone();
    if !kept.is_empty() {
        runs.iter_mut().for_each(|(_, height)| *height = None);
        kept.set_runs(&runs);
    }
    (sizes, kept)
}

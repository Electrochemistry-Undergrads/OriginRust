//! Screen row geometry derived from cell formats. Only visible rows are laid out as widgets.

use crate::actions::LabelRow;
use argos_core::cellformat::{FormatIndex, LabelKind, ResolvedStyle};
use argos_core::sheet_print::RowHeights;
use argos_core::{Column, Worksheet};
use eframe::egui::{self, FontId};

pub struct Layout {
    pub rows: RowHeights,
    /// What the fonts of each row need, without any set or kept height: the least a drag makes of it (T819).
    pub font_rows: RowHeights,
    pub saved_fitted_rows: Option<RowHeights>,
    pub labels: Vec<f32>,
    column_header_height: f32,
}

/// The most usual rows a wrapped label row takes (T753): a label of thirty lines still shows the data below it.
const MAX_WRAPPED_ROWS: f64 = 8.0;

fn height(ctx: &egui::Context, f: ResolvedStyle<'_>, minimum: f64) -> f64 {
    if f.size_pt.is_none() && f.font.is_none() {
        return minimum;
    }
    let font = crate::worksheet_fonts::cell_font(ctx, &f);
    let id = FontId::new(f.size_pt.map_or(12.0, |p| argos_core::cellformat::clamp_cell_pt(p) * 4.0 / 3.0), font.family);
    f64::from(ctx.fonts_mut(|fonts| fonts.row_height(&id)).ceil() + 2.0).max(minimum)
}

pub(crate) fn automatic_column_header_height(ctx: &egui::Context, sheet: &Worksheet) -> f32 {
    let base = f64::from(crate::grid::ROW_HEIGHT * sheet.font_defaults.size_scale());
    height(ctx, sheet.font_defaults.column_header_style(), base) as f32
}

pub(crate) fn fixed_row_height(sheet: &Worksheet) -> Option<f32> {
    sheet.view.cell_measurements.row_height.map(|p| (crate::grid::ROW_HEIGHT * f32::from(p) / 100.0).round().max(1.0))
}

impl Layout {
    /// `column_width` is the drawn width of a column in pixels, for the lines of a label that wraps (T753).
    pub fn new(
        ctx: &egui::Context,
        sheet: &Worksheet,
        index: &FormatIndex,
        labels: &[LabelRow],
        shown: Option<&[usize]>,
        column_width: &dyn Fn(&Column) -> f32,
    ) -> Self {
        let base = f64::from(crate::grid::ROW_HEIGHT * sheet.font_defaults.size_scale());
        let measure = |font: ResolvedStyle<'_>| height(ctx, font, base);
        let row_header_shown = sheet.view.row_header && sheet.view.header_measurements.row_width != Some(0);
        let row_header_height = if row_header_shown { measure(sheet.font_defaults.row_header_style()) } else { base };
        let font_rows = RowHeights::new(sheet, index, row_header_height, measure);
        let rows = fixed_row_height(sheet)
            .map_or_else(
                || font_rows.clone().with_minimums(&sheet.font_row_sizes, 1.0),
                |height| RowHeights::constant(f64::from(height)),
            )
            .with_sizes(&sheet.row_sizes, 1.0);
        let display = |rows: RowHeights| match shown {
            Some(shown) => rows.shown(shown),
            None => rows,
        };
        let (rows, font_rows) = (display(rows), display(font_rows));
        let saved_fitted_rows = sheet
            .view
            .fitted_cells
            .row_height()
            .filter(|_| !sheet.view.fit_sheet_to_window)
            .map(|height| display(RowHeights::constant(f64::from(height)).with_sizes(&sheet.row_sizes, 1.0)));
        let labels = labels
            .iter()
            .map(|l| {
                let kind = match l {
                    LabelRow::LongName => LabelKind::LongName,
                    LabelRow::Units => LabelKind::Units,
                    LabelRow::Comments => LabelKind::Comments,
                    LabelRow::Formula => LabelKind::Formula,
                    LabelRow::SamplingInterval => LabelKind::SamplingInterval,
                    LabelRow::Sparklines => LabelKind::Sparklines,
                    LabelRow::Categories => LabelKind::Categories,
                    LabelRow::Filter => LabelKind::Filter,
                    LabelRow::Param(n) => LabelKind::Param(n.clone()),
                };
                // The Sparklines row (T175) is twice as tall as a text row, Argos's choice; the Filter
                // row (T92) three times, as Origin 2016 draws it (48 pixels to 16).
                let least = match l {
                    LabelRow::Sparklines => 2.0 * base,
                    LabelRow::Filter => 3.0 * base,
                    _ => base,
                };
                let least =
                    if row_header_shown && sheet.view.row_labels { least.max(row_header_height) } else { least };
                sheet
                    .columns
                    .iter()
                    .filter(|c| !c.hidden)
                    .map(|c| {
                        let style = index.resolve_label(sheet, c.id, &kind);
                        let plain = measure(style);
                        // Wrap Text on a label (T753): its lines make the row as high as they need, but never
                        // more than a few times the usual height, so that a long comment cannot hide the data.
                        // The text is made only for a label that wraps: that of Categories reads every data row.
                        let wraps = style.wrap && crate::grid::wraps_label(l);
                        let text = if wraps { crate::grid::label_text_full(c, l) } else { String::new() };
                        if !text.is_empty() {
                            let width =
                                (column_width(c) - crate::grid::LABEL_INSET - 2.0 * crate::grid::WRAP_MARGIN).max(8.0);
                            let look = crate::grid::wrapped_label_style(style, &text);
                            let lines = crate::grid::wrapped_height(ctx, &text, &look, width) + 2.0;
                            plain.max(f64::from(lines).min(MAX_WRAPPED_ROWS * base))
                        } else {
                            plain
                        }
                    })
                    .fold(least, f64::max) as f32
            })
            .collect();
        let column_header_height = if sheet.view.column_header {
            sheet.view.header_measurements.column_height.map_or_else(
                || automatic_column_header_height(ctx, sheet),
                |percent| (crate::grid::ROW_HEIGHT * f32::from(percent) / 100.0).round(),
            )
        } else {
            0.0
        };
        Self { rows, font_rows, saved_fitted_rows, labels, column_header_height }
    }

    pub fn column_header_height(&self) -> f32 {
        self.column_header_height
    }

    pub fn label_top(&self, row: usize) -> f32 {
        self.column_header_height + self.labels[..row].iter().sum::<f32>()
    }
    pub fn head_height(&self) -> f32 {
        self.label_top(self.labels.len())
    }
}

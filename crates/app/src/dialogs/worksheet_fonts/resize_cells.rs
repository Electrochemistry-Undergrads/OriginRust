use crate::buttons::push;
use crate::grid::{self, Target};
use argos_core::Worksheet;
use argos_core::cellformat::{ResolvedStyle, clamp_cell_pt};
use argos_core::column::DEFAULT_WIDTH;
use argos_core::sheet_print::head_name;
use argos_core::worksheet_row_sizes::{RowHeight, RowSizes};
use eframe::egui::{self, Color32, FontId, Vec2};
use std::{collections::HashMap, num::NonZeroU16};

struct Bound {
    enabled: bool,
    value: f32,
}

impl Bound {
    fn new(value: f32) -> Self {
        Self { enabled: false, value }
    }

    fn show(&mut self, ui: &mut egui::Ui, name: &str, unit: &str) {
        ui.horizontal(|ui| {
            let label = ui.checkbox(&mut self.enabled, name);
            ui.add_enabled(
                self.enabled,
                egui::DragValue::new(&mut self.value)
                    .range(-1.0..=f32::from(u16::MAX))
                    .speed(0.25)
                    .max_decimals(1)
                    .suffix(unit),
            )
            .labelled_by(label.id);
        });
    }

    fn value(&self) -> Option<f32> {
        (self.enabled && self.value > 0.0).then_some(self.value)
    }
}

pub(super) struct ResizeCells {
    minimum_width: Bound,
    maximum_width: Bound,
    minimum_height: Bound,
    maximum_height: Bound,
    selection_only: bool,
    selection: Option<Target>,
    /// The drawn width in pixels of each column when the window opened, for columns without a set width.
    drawn_widths: Vec<f32>,
}

pub(super) struct ResizePlan {
    widths: Vec<(usize, u16)>,
    rows: RowSizes,
}

impl ResizePlan {
    pub(super) fn changed(&self, sheet: &Worksheet) -> bool {
        sheet.view.fit_sheet_to_window
            || sheet.row_sizes != self.rows
            || self.widths.iter().any(|&(column, width)| sheet.columns[column].width != Some(width))
    }

    pub(super) fn apply(self, sheet: &mut Worksheet) {
        for (column, width) in self.widths {
            sheet.columns[column].width = Some(width);
        }
        sheet.row_sizes = self.rows;
        sheet.view.fit_sheet_to_window = false;
    }
}

impl ResizeCells {
    pub(super) fn new(selection: Option<Target>, drawn_widths: Vec<f32>) -> Self {
        Self {
            minimum_width: Bound::new(1.5),
            maximum_width: Bound::new(25.0),
            minimum_height: Bound::new(-1.0),
            maximum_height: Bound::new(-1.0),
            selection_only: false,
            selection,
            drawn_widths,
        }
    }

    pub(super) fn show(&mut self, ui: &mut egui::Ui, sheet: &Worksheet) -> bool {
        egui::CollapsingHeader::new("Resize Cells")
            .show(ui, |ui| {
                self.minimum_width.show(ui, "Min Width", " chars");
                self.maximum_width.show(ui, "Max Width", " chars");
                self.minimum_height.show(ui, "Min Height", " lines");
                self.maximum_height.show(ui, "Max Height", " lines");
                ui.checkbox(&mut self.selection_only, "Resize Selection only");
                let valid =
                    self.minimum_height.value().unwrap_or(0.0) <= self.maximum_height.value().unwrap_or(f32::INFINITY);
                if !valid {
                    ui.label("Min Height must be at most Max Height.");
                }
                let has_columns = if self.selection_only {
                    self.selection.as_ref().is_some_and(|selection| {
                        selection.columns.iter().any(|&c| sheet.columns.get(c).is_some_and(|column| !column.hidden))
                    })
                } else {
                    sheet.columns.iter().any(|column| !column.hidden)
                };
                ui.add_enabled(valid && has_columns, push(egui::Button::new("Resize Cells to Fit Content"))).clicked()
            })
            .body_returned
            .unwrap_or(false)
    }

    pub(super) fn plan(&self, ctx: &egui::Context, sheet: &Worksheet) -> Option<ResizePlan> {
        let (columns, rows) = if self.selection_only {
            let selection = self.selection.as_ref()?;
            (selection.columns.clone(), selection.rows.clone())
        } else {
            ((0..sheet.columns.len()).collect(), 0..grid::shown_rows(sheet))
        };
        let columns: Vec<_> = columns.into_iter().filter(|&column| !sheet.columns[column].hidden).collect();
        if columns.is_empty() {
            return None;
        }
        let used = columns.iter().map(|&column| sheet.columns[column].len()).max().unwrap_or(0);
        let used_end = used.min(rows.end).max(rows.start);
        let scale = sheet.font_defaults.size_scale();
        let line_height = (grid::ROW_HEIGHT * scale).ceil().max(1.0);
        let char_width = grid::COLUMN_WIDTH * scale / f32::from(DEFAULT_WIDTH);
        let min_width = self.minimum_width.value().map_or(1, |width| width.round() as u16).max(1);
        let max_width = self.maximum_width.value().map_or(u16::MAX, |width| width.round() as u16).max(1);
        let min_height = (self.minimum_height.value().unwrap_or(0.0) * line_height).max(1.0);
        let max_height = (self.maximum_height.value().unwrap_or(f32::INFINITY) * line_height).max(1.0);
        let bound_height = |height: f32| {
            let height = height.clamp(min_height, max_height);
            NonZeroU16::new(height.ceil() as u16).expect("at least one pixel")
        };
        let mut heights = vec![line_height; used_end - rows.start];
        let mut widths = Vec::with_capacity(columns.len());
        let formats = sheet.format_index();
        let mut measure = TextMeasure::default();
        let labels = if self.selection_only { Vec::new() } else { grid::label_rows(sheet) };
        for position in columns {
            let column = &sheet.columns[position];
            let header = if !self.selection_only
                && sheet.view.column_header
                && sheet.view.header_measurements.column_height != Some(0)
            {
                let style = ResolvedStyle { bold: true, ..sheet.column_header_style() };
                measure.size(ctx, &head_name(sheet, position), &style).x
            } else {
                0.0
            };
            let mut width: f32 = 0.0;
            let mut wrapped = Vec::new();
            for label in &labels {
                let style = formats.resolve_label(sheet, column.id, &grid::label_kind(label));
                width = width.max(measure.size(ctx, &grid::label_text(column, label), &style).x);
            }
            for row in rows.start..used_end.min(column.len()) {
                if column.data_range.is_some_and(|range| !range.contains(row)) {
                    continue;
                }
                let text = sheet.view.data_text(column, row, true);
                let style = formats.resolve(sheet, column.id, row);
                if grid::wraps(&style, column, row) && !text.is_empty() {
                    wrapped.push((row, text));
                    continue;
                }
                let size = measure.size(ctx, &text, &style);
                width = width.max(size.x);
                let height = &mut heights[row - rows.start];
                *height = height.max(size.y + 2.0);
            }
            let measured = ((width.max(header) + 8.0) / char_width).ceil() as u16;
            let width = if !wrapped.is_empty() {
                // Wrapped text (T753) takes the column as wide as it is and asks for height instead.
                let set = column.width.filter(|_| !sheet.view.fit_sheet_to_window);
                let current = set.unwrap_or_else(|| {
                    self.drawn_widths.get(position).map_or(DEFAULT_WIDTH, |px| (px / char_width).round() as u16)
                });
                measured.max(current).min(max_width)
            } else if width == 0.0 {
                measured.max(min_width)
            } else {
                measured.min(max_width)
            };
            for (row, text) in wrapped {
                let style = formats.resolve(sheet, column.id, row);
                let needed = wrapped_height(ctx, &text, &style, grid::wrap_width(width, scale));
                let height = &mut heights[row - rows.start];
                *height = height.max(needed + 2.0);
            }
            widths.push((position, width));
        }

        let heights: Vec<_> = heights.into_iter().map(bound_height).collect();
        let mut row = rows.start;
        let mut runs: Vec<_> = heights
            .chunk_by(|a, b| a == b)
            .map(|run| {
                let start = row;
                row += run.len();
                RowHeight { rows: start..row, pixels: run[0] }
            })
            .collect();
        if used_end < rows.end && (min_height > line_height || max_height < line_height || self.selection_only) {
            runs.push(RowHeight { rows: used_end..rows.end, pixels: bound_height(line_height) });
        }
        let mut sizes = sheet.row_sizes.clone();
        sizes.replace(rows, runs);
        Some(ResizePlan { widths, rows: sizes })
    }
}

/// The height of a wrapped cell's text in a column that gives it `width` pixels.
fn wrapped_height(ctx: &egui::Context, text: &str, style: &ResolvedStyle<'_>, width: f32) -> f32 {
    let (job, line, _) = grid::wrapped_cell_layout(ctx, text, Color32::BLACK, style, width, None);
    if style.rich_text {
        return ctx.fonts_mut(|fonts| fonts.layout_job(job).size().y);
    }
    job.text.split('\n').count() as f32 * line
}

#[derive(Default)]
struct TextMeasure<'a> {
    fonts: HashMap<(Option<&'a str>, bool, bool), crate::worksheet_fonts::CellFont>,
}

impl<'a> TextMeasure<'a> {
    fn size(&mut self, ctx: &egui::Context, text: &str, style: &ResolvedStyle<'a>) -> Vec2 {
        if text.is_empty() {
            return Vec2::ZERO;
        }
        if style.rich_text {
            let job = grid::rich_cell_layout(ctx, text, Color32::BLACK, style);
            return ctx.fonts_mut(|fonts| fonts.layout_job(job).size());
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
            text.split('\n').fold(Vec2::ZERO, |size, line| {
                let line = line.strip_suffix('\r').unwrap_or(line);
                let width = line.chars().map(|ch| fonts.glyph_width(&id, ch)).sum();
                Vec2::new(size.x.max(width), size.y + line_height)
            })
        });
        if face.synthetic_bold {
            dimensions.x += 0.6;
        }
        dimensions
    }
}

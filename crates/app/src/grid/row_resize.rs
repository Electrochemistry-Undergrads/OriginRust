//! Row height with the mouse (T819): dragging the bottom border of a row number sets the height of its row, a
//! double click there fits the row to its text. With several whole rows selected it works on all of them.
//!
//! A drag lives in [`BookUi`] and not in the response of the border: the row can scroll out of the drawn rows
//! meanwhile, and egui reports a drag as ended on Escape, too.

use super::{BookUi, Sel, row_fit, shown_rows};
use crate::actions::Action;
use argos_core::sheet_print::RowHeights;
use argos_core::{ColumnId, Document, WindowId, Worksheet};
use eframe::egui::{self, Color32, Pos2, Rect, Sense, Stroke, vec2};
use std::num::NonZeroU16;
use std::ops::Range;

/// The lowest pixels of a row number that take hold of its border; a third of a row lower than three times this.
const GRAB: f32 = 4.0;
/// The greatest height a drag gives a row. A fit can give more.
const HIGHEST: f64 = 4000.0;
const LINE: Color32 = Color32::from_rgb(40, 40, 48);

/// What the mouse does at the border of a row number.
#[derive(Default)]
pub(super) enum RowEdge {
    #[default]
    Idle,
    Drag(RowDrag),
    /// The border of this row was double clicked in this frame.
    Fit(usize),
}

pub(super) struct RowDrag {
    row: usize,
    seen: Option<Seen>,
    /// Whether the pointer was anywhere but where the row ends. Else no height was chosen, however long it was held.
    moved: bool,
    /// How far below the row's bottom the button was pressed.
    grab: f32,
    /// The screen position of the row's top, and the height it gets.
    top: f32,
    height: f64,
    /// What had the keyboard before Escape took it away.
    focus: Option<egui::Id>,
}

/// What a drag was last seen with.
struct Seen {
    /// The sheet, by its place in the book and its first column.
    sheet: (usize, Option<ColumnId>),
    revision: u64,
    /// The step that a redo would have brought back.
    redo: Option<String>,
}

impl Seen {
    fn now(doc: &Document, rows: &Rows<'_>) -> Self {
        Self {
            sheet: (rows.index, rows.sheet.columns.first().map(|column| column.id)),
            revision: doc.revision(),
            redo: doc.redo_label().map(str::to_string),
        }
    }

    /// Whether what happened up to `now` ends the drag: another sheet, or an undo or redo. Other edits, such as a
    /// data file that is read again while it grows, do not; they leave nothing to redo.
    fn ends_with(&self, now: &Seen, doc: &Document) -> bool {
        let redone = self.redo.is_some() && self.redo.as_deref() == doc.undo_label();
        self.sheet != now.sheet || self.revision != now.revision && (now.redo.is_some() || redone)
    }
}

/// The rows of a sheet as the grid draws them in this frame.
pub(super) struct Rows<'a> {
    pub book: WindowId,
    pub index: usize,
    pub sheet: &'a Worksheet,
    /// With a filter, the rows that show.
    pub shown: Option<&'a [usize]>,
    /// Heights by displayed position: as drawn, and as the fonts of a row need.
    pub now: &'a RowHeights,
    pub fonts: &'a RowHeights,
    pub frozen: usize,
    pub body: Rect,
    /// Height of the head without the frozen rows.
    pub head: f32,
}

impl Rows<'_> {
    fn position(&self, row: usize) -> Option<usize> {
        self.shown.map_or(Some(row), |shown| shown.binary_search(&row).ok())
    }

    /// The displayed positions of the rows that change together with `row`: all selected rows when it is one of
    /// them, else the row alone.
    fn targets(&self, sel: &Sel, row: usize) -> Range<usize> {
        let (first, end) = match sel {
            Sel::Rows { anchor, end } if (*anchor.min(end)..=*anchor.max(end)).contains(&row) => {
                (*anchor.min(end), *anchor.max(end) + 1)
            }
            Sel::All => (0, shown_rows(self.sheet)),
            _ => (row, row + 1),
        };
        let at = |row: usize| self.shown.map_or(row, |shown| shown.partition_point(|r| *r < row));
        at(first)..at(end)
    }

    /// Adds the sheet rows at these displayed positions, which get one height.
    pub(super) fn push_runs(
        &self,
        positions: Range<usize>,
        height: Option<NonZeroU16>,
        runs: &mut Vec<(Range<usize>, Option<NonZeroU16>)>,
    ) {
        let Some(shown) = self.shown else {
            runs.push((positions, height));
            return;
        };
        for part in shown[positions].chunk_by(|a, b| a + 1 == *b) {
            runs.push((part[0]..part[part.len() - 1] + 1, height));
        }
    }

    /// The height for a row that is `now` high and whose fonts need `fonts`. It never goes below what one line of
    /// its largest font needs, so that dragging hides no text, but a row that is lower already keeps its height.
    fn limited(height: f64, now: f64, fonts: f64) -> f64 {
        height.clamp(fonts.min(now), HIGHEST.max(now))
    }
}

pub(super) fn pixels(height: f64) -> Option<NonZeroU16> {
    NonZeroU16::new(height.clamp(1.0, f64::from(u16::MAX)) as u16)
}

/// The border below the row number drawn in `rect`.
pub(super) fn edge(ui: &egui::Ui, rect: Rect, row: usize, state: &mut BookUi) -> egui::Response {
    let strip = Rect::from_min_max(Pos2::new(rect.left(), rect.bottom() - GRAB.min(rect.height() / 3.0)), rect.max);
    let response = ui
        .interact(strip, ui.id().with(("row_edge", row)), Sense::click_and_drag())
        .on_hover_cursor(egui::CursorIcon::ResizeVertical);
    if response.double_clicked_by(egui::PointerButton::Primary) {
        state.row_edge = RowEdge::Fit(row);
    } else if response.drag_started_by(egui::PointerButton::Primary)
        && let Some(press) = ui.input(|i| i.pointer.press_origin())
    {
        state.row_edge = RowEdge::Drag(RowDrag {
            row,
            seen: None,
            moved: false,
            grab: press.y - rect.bottom(),
            top: rect.top(),
            height: f64::from(rect.height()),
            focus: None,
        });
        ui.ctx().request_repaint();
    }
    response
}

/// Moves a drag on, before the table is drawn: Escape ends it without a trace, and letting go sets the heights.
pub(super) fn step(ui: &egui::Ui, doc: &Document, rows: &Rows<'_>, state: &mut BookUi, actions: &mut Vec<Action>) {
    let RowEdge::Drag(mut drag) = std::mem::take(&mut state.row_edge) else { return };
    let seen = Seen::now(doc, rows);
    let Some(at) = rows.position(drag.row) else { return };
    if state.fit_to_window || drag.seen.as_ref().is_some_and(|before| before.ends_with(&seen, doc)) {
        return;
    }
    drag.seen = Some(seen);
    if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
        // Escape took the keyboard from an open cell editor, which would then store its text.
        if let Some(id) = drag.focus {
            ui.memory_mut(|m| m.request_focus(id));
        }
        return;
    }
    drag.focus = ui.memory(|m| m.focused());
    let scrolled = if at < rows.frozen { 0.0 } else { state.v_set.unwrap_or(state.v_offset) };
    drag.top = rows.body.top() + rows.head + (rows.now.offset(at) - f64::from(scrolled)) as f32;
    let now = rows.now.height(at);
    if let Some(pointer) = ui.input(|i| i.pointer.latest_pos()) {
        let height = f64::from(pointer.y - drag.grab - drag.top);
        drag.moved |= (height - now).abs() >= 0.5;
        drag.height = Rows::limited(height.round(), now, rows.fonts.height(at));
    }
    let (down, released) = ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_released()));
    if down {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
        state.row_edge = RowEdge::Drag(drag);
    } else if released && drag.moved {
        let mut runs = Vec::new();
        let mut changes = false;
        for (span, now) in rows.now.spans(rows.targets(&state.sel, drag.row)) {
            for (span, fonts) in rows.fonts.spans(span) {
                let height = Rows::limited(drag.height, now, fonts).round();
                changes |= (height - now).abs() >= 0.5;
                rows.push_runs(span, pixels(height), &mut runs);
            }
        }
        // Back at the old height, rows that follow their fonts go on doing so.
        if !changes {
            return;
        }
        let mut sizes = rows.sheet.row_sizes.clone();
        sizes.set_runs(&runs);
        push(rows, sizes, rows.sheet.font_row_sizes.clone(), "Row height", actions);
    }
}

/// After the table, which scrolls no further than `scroll_end`: fits the rows whose border was double clicked, or
/// draws where the dragged row will end.
pub(super) fn finish(ui: &egui::Ui, rows: &Rows<'_>, scroll_end: f32, state: &mut BookUi, actions: &mut Vec<Action>) {
    match &state.row_edge {
        RowEdge::Idle => {}
        RowEdge::Fit(row) => {
            let targets = rows.targets(&state.sel, *row);
            state.row_edge = RowEdge::Idle;
            let (sizes, font_sizes) = row_fit::fitted_sizes(ui.ctx(), rows, targets, &state.drawn_widths(rows.sheet));
            push(rows, sizes, font_sizes, "Fit row height", actions);
        }
        RowEdge::Drag(drag) => {
            preview(ui, rows, drag);
            // egui keeps the wheel from scrolling while anything is dragged.
            let wheel = ui.input(|i| i.smooth_scroll_delta.y);
            if wheel != 0.0 {
                // Beyond the end the table would stay where it is, and the row would count the way all the same.
                state.v_set = Some((state.v_offset - wheel).clamp(0.0, scroll_end));
                ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
                ui.ctx().request_repaint();
            }
        }
    }
}

fn push(
    rows: &Rows<'_>,
    sizes: argos_core::worksheet_row_sizes::RowSizes,
    font_sizes: argos_core::worksheet_row_sizes::RowSizes,
    label: &'static str,
    actions: &mut Vec<Action>,
) {
    if sizes != rows.sheet.row_sizes || font_sizes != rows.sheet.font_row_sizes {
        actions.push(Action::SetRowSizes { book: rows.book, sheet: rows.index, sizes, font_sizes, label });
    }
}

fn preview(ui: &egui::Ui, rows: &Rows<'_>, drag: &RowDrag) {
    let Some(at) = rows.position(drag.row) else { return };
    let above = if at < rows.frozen { 0.0 } else { rows.now.offset(rows.frozen) as f32 };
    let mut area = rows.body;
    area.min.y = (area.min.y + rows.head + above).min(area.max.y);
    let y = drag.top + drag.height as f32 - 0.5;
    ui.painter_at(area).hline(area.x_range(), y, Stroke::new(2.0_f32, LINE));
    let Some(pointer) = ui.input(|i| i.pointer.latest_pos()) else { return };
    let text = format!("{} px", drag.height.round());
    let galley = ui.painter().layout_no_wrap(text, egui::FontId::proportional(12.0), Color32::BLACK);
    let size = galley.size() + vec2(8.0, 4.0);
    let place = Rect::from_min_size(Pos2::ZERO, rows.body.size() - size).translate(rows.body.min.to_vec2());
    let label = Rect::from_min_size(super::clamp_to(pointer + vec2(16.0, -size.y - 4.0), place), size);
    let painter = ui.painter_at(rows.body);
    painter.rect(label, 2.0, Color32::from_rgb(255, 255, 225), Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
    painter.galley(label.min + vec2(4.0, 2.0), galley, Color32::BLACK);
}

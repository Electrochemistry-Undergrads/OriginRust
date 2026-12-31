//! A matrix window (T192 slice 2, `docs/spec/matrices.md`): the active sheet's cells in a grid, with
//! the column numbers across the top and the row numbers down the left as Origin's matrix window
//! shows them, and the sheet tabs below when the book has more than one sheet.
//!
//! Only the columns and rows in view are laid out (T824), so a frame costs the same for 100 and for
//! 10,000 columns; the scroll bars span the whole sheet and the headers stay at its edges. A column is
//! made wider or narrower by dragging the line at its right, and fitted to what it shows by a double
//! click there.
//!
//! A double click on a cell edits its number. Enter or a click elsewhere writes it as one undo step
//! ("Edit matrix cell"), and Esc cancels. Empty text clears the cell (a missing value, shown `--`);
//! text that is not a number is refused with a note on the status bar.
//!
//! A click selects a cell, Shift+click and a drag select a block of cells, a click on a column or row
//! number selects the whole column or row, and a click on the corner selects the sheet (T192). Ctrl+C
//! and Edit > Copy put the block on the clipboard as tab-separated text (`copy_text`).

use crate::actions::Action;
use argos_core::format::NumberFormat;
use argos_core::matrix::MatrixSheet;
use argos_core::{Document, WindowId};
use eframe::egui::{self, Align, Align2, Rect, Stroke, pos2, vec2};
use std::collections::{BTreeMap, HashMap};
use std::ops::{Range, RangeInclusive};

const ROW_HEIGHT: f32 = 20.0;
const ROW_HEADER: f32 = 44.0;
const CELL_WIDTH: f32 = 72.0;
const MIN_CELL_WIDTH: f32 = 30.0;
/// From this content size (points) on, `f32` positions are half a point or more apart.
const FAR: f64 = 4_194_304.0;
/// The most cells one copy takes; a larger selection is refused with a note.
pub const MAX_COPY_CELLS: usize = 5_000_000;

/// The column widths of one sheet: only the columns the user has sized are kept.
#[derive(Default)]
struct Widths(BTreeMap<usize, f32>);

impl Widths {
    fn width(&self, col: usize) -> f32 {
        self.0.get(&col).copied().unwrap_or(CELL_WIDTH)
    }

    /// The left edge of column `col`, counted from the left edge of column 0.
    fn left(&self, col: usize) -> f64 {
        col as f64 * f64::from(CELL_WIDTH) + self.0.range(..col).map(|(_, w)| f64::from(w - CELL_WIDTH)).sum::<f64>()
    }

    /// The column at `x`; the first or the last of the `cols` columns for an `x` outside them.
    fn at(&self, x: f64, cols: usize) -> usize {
        let (mut low, mut high) = (0, cols.saturating_sub(1));
        while low < high {
            let mid = (low + high).div_ceil(2);
            if self.left(mid) <= x {
                low = mid;
            } else {
                high = mid - 1;
            }
        }
        low
    }
}

/// A block of cells of one sheet: `anchor` and `end` as (row, column), both inclusive. The block is the
/// rectangle between them, whichever way round they are.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Block {
    pub sheet: usize,
    pub anchor: (usize, usize),
    pub end: (usize, usize),
}

impl Block {
    pub fn rows(&self) -> RangeInclusive<usize> {
        self.anchor.0.min(self.end.0)..=self.anchor.0.max(self.end.0)
    }

    pub fn cols(&self) -> RangeInclusive<usize> {
        self.anchor.1.min(self.end.1)..=self.anchor.1.max(self.end.1)
    }

    /// True when both corners are cells of `sheet`.
    pub fn fits(&self, sheet: &MatrixSheet) -> bool {
        [self.anchor, self.end].iter().all(|&(r, c)| r < sheet.rows && c < sheet.cols)
    }
}

/// What a matrix window keeps between frames.
#[derive(Default)]
pub struct MatrixUi {
    /// The cell being edited: (sheet, row, column, text typed).
    editing: Option<(usize, usize, usize, String)>,
    /// The selected cells, and whether a press that started in a cell is still held (a drag extends them).
    selection: Option<Block>,
    selecting: bool,
    /// The size (rows, columns) of the sheet when the selection was made: a change of size drops it.
    selection_size: (usize, usize),
    /// The editor of that cell is to take the keyboard in the next frame (once, when editing starts).
    focus_pending: bool,
    /// The column widths, per sheet.
    widths: HashMap<usize, Widths>,
    /// The column whose line is being dragged, and its width less the pointer's x when the drag
    /// started. The width follows the pointer from there, not from the column's left edge, which moves
    /// when the scroll area gives up room at the right end.
    sizing: Option<(usize, f32)>,
}

impl MatrixUi {
    /// The cell being edited, as (sheet, row, column).
    #[cfg(test)]
    pub fn editing_cell(&self) -> Option<(usize, usize, usize)> {
        self.editing.as_ref().map(|e| (e.0, e.1, e.2))
    }

    /// The selected block, if any (it is dropped when the sheet changes or is resized).
    pub fn selection(&self) -> Option<Block> {
        self.selection
    }
}

/// The text of a block for the clipboard: its rows, each cell by a tab, a missing cell as `--`. `full`
/// writes every number with the fewest digits that read back to the same value (the copy inside Argos);
/// otherwise as the window shows it. Rows are separated by a line
/// break: `\n` in the full text, `\r\n` in the text for other programs, with no line break at the end.
pub fn copy_text(sheet: &MatrixSheet, b: &Block, full: bool) -> String {
    let format = NumberFormat::default();
    let row_end = if full { "\n" } else { "\r\n" };
    let mut out = String::new();
    for (k, r) in b.rows().enumerate() {
        if k > 0 {
            out.push_str(row_end);
        }
        for (j, c) in b.cols().enumerate() {
            if j > 0 {
                out.push('\t');
            }
            let v = sheet.value(r, c);
            if v.is_nan() {
                out.push_str("--");
            } else if full {
                out.push_str(&v.to_string());
            } else {
                out.push_str(&format.format(v));
            }
        }
    }
    out
}

/// File > Import > Image (T204): reads a picture file as gray levels into a new matrix book named
/// after the file, as one undo step, and returns its id.
pub fn import_image(doc: &mut Document, path: &std::path::Path) -> Result<WindowId, String> {
    let pic = argos_io::image_import::read_picture(path)?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let file = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    // As Origin's impImage (measured, T301): X from 0 to cols - 1 and Y from 0 to rows - 1.
    let (x, y) = ((0.0, (pic.cols - 1) as f64), (0.0, (pic.rows - 1) as f64));
    let gray = pic.channels.len() == 1;
    doc.edit("Import Image", |p| {
        // A colour picture keeps its Red, Green and Blue sheets (T218); a gray one has one sheet,
        // named after the file as Origin names it.
        let sheets = pic
            .channels
            .iter()
            .map(|(channel, values)| {
                let name = if gray { argos_core::project::clean_window_name(&stem) } else { channel.clone() };
                argos_core::matrix::MatrixSheet::from_values(name, 0, pic.rows, pic.cols, values.clone(), x, y)
                    .map_err(|e| e.to_string())
            })
            .collect::<Result<Vec<_>, String>>()?;
        // The book: short name the file's stem (made free), long name the file's name (measured).
        let name = p.unique_name_from(&stem);
        let id = p.adopt_matrix_book(&file, sheets);
        if let Some(b) = p.matrix_book_mut(id) {
            b.name = name;
        }
        Ok::<_, String>(id)
    })
}

/// What a typed cell text means: `Some(Some(v))` a number, `Some(None)` an empty cell (missing),
/// `None` not a number.
pub fn parse_cell(text: &str) -> Option<Option<f64>> {
    let t = text.trim();
    if t.is_empty() || t == "--" {
        return Some(None);
    }
    t.parse::<f64>().ok().filter(|v| v.is_finite()).map(Some)
}

pub fn show(ui: &mut egui::Ui, doc: &Document, id: WindowId, state: &mut MatrixUi, actions: &mut Vec<Action>) {
    let Some(book) = doc.project().matrix_book(id) else { return };
    let active = book.active_sheet.min(book.sheets.len().saturating_sub(1));
    let Some(sheet) = book.sheets.get(active) else { return };
    if state.editing.as_ref().is_some_and(|e| e.0 != active || e.1 >= sheet.rows || e.2 >= sheet.cols) {
        state.editing = None;
    }
    // A selection lasts while its sheet is shown and keeps its size (an undo or a resize drops it).
    if state
        .selection
        .is_some_and(|b| b.sheet != active || !b.fits(sheet) || state.selection_size != (sheet.rows, sheet.cols))
    {
        state.selection = None;
        state.selecting = false;
    }
    let tabs = book.sheets.len() > 1;
    let tab_height = if tabs { 24.0 } else { 0.0 };
    let table_height = (ui.available_height() - tab_height).max(ROW_HEIGHT * 2.0);
    let mut commit: Option<(usize, usize, String)> = None;
    let mut cancel = false;
    ui.allocate_ui(vec2(ui.available_width(), table_height), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        // The top left corner of what is in sight, on the screen.
        let corner = ui.available_rect_before_wrap().min;
        egui::ScrollArea::both()
            // Another project's matrix window of the same id starts at its first cell.
            .id_salt(("matrix_window", doc.generation(), id.0, active))
            .auto_shrink([false, false])
            .min_scrolled_height(0.0)
            .show_viewport(ui, |ui, view| {
                (commit, cancel) = grid(ui, (view, corner), sheet, (id, active), state);
            });
    });
    if cancel {
        state.editing = None;
    } else if let Some((row, col, text)) = commit {
        state.editing = None;
        match parse_cell(&text) {
            Some(value) => {
                let old = sheet.value(row, col);
                let same = match value {
                    None => old.is_nan(),
                    Some(v) => v == old,
                };
                if !same {
                    actions.push(Action::SetMatrixCell { id, sheet: active, row, col, value });
                }
            }
            None => actions.push(Action::Hint(format!("'{}' is not a number", text.trim()))),
        }
    }
    if tabs {
        ui.horizontal(|ui| {
            for (k, s) in book.sheets.iter().enumerate() {
                if ui.selectable_label(k == active, &s.name).clicked() && k != active {
                    actions.push(Action::SetMatrixSheet { id, sheet: k });
                }
            }
        });
    }
}

/// Where the view begins in the content along one axis, from the scroll area's `min..max` of it. In a
/// content of millions of points those are rounded, so at its far end it is taken from the content's
/// own size, and the last row or column can be reached.
fn scrolled(min: f32, max: f32, content: f64) -> f64 {
    let slack = content * f64::from(f32::EPSILON) * 2.0;
    if content > FAR && f64::from(max) >= content - slack { content - f64::from(max - min) } else { f64::from(min) }
}

/// What is inside the scroll area: the cells in `view` (the part of the content in sight, shown from
/// `corner` of the screen), the headers along its top and left edges, and the lines between the columns.
/// Returns the text to write (row, column, text) and whether the editing was given up.
///
/// Everything is placed by its distance from the start of the view, worked out in `f64`: two large
/// `f32` positions would not tell neighbouring rows apart in a matrix of millions of them.
fn grid(
    ui: &mut egui::Ui,
    (view, corner): (Rect, egui::Pos2),
    sheet: &MatrixSheet,
    (id, active): (WindowId, usize),
    state: &mut MatrixUi,
) -> (Option<(usize, usize, String)>, bool) {
    let MatrixUi { editing, focus_pending, widths, sizing, selection, selecting, selection_size } = state;
    let widths = widths.entry(active).or_default();
    let (rows, cols) = (sheet.rows, sheet.cols);
    // The pointer, and what it does this frame: a press starts a selection in the cell it is on (Shift extends
    // the block from its anchor), and a held button drags the selection's end over the cells in sight.
    let (down, pressed, shift) =
        ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_pressed(), i.modifiers.shift));
    let pointer = ui.input(|i| i.pointer.interact_pos());
    if !down {
        *selecting = false;
    }
    let format = NumberFormat::default();
    let (row_height, row_header) = (f64::from(ROW_HEIGHT), f64::from(ROW_HEADER));
    let (width, height) = (row_header + widths.left(cols), row_height * (rows + 1) as f64);
    // The scroll bars lie over the content: room for them after the last row and column, so that those can be
    // scrolled clear of them and take clicks.
    let bar = f64::from(ui.spacing().scroll.bar_width);
    let (seen_width, seen_height) = (f64::from(view.width()), f64::from(view.height()));
    let beside = height > seen_height && width > seen_width - bar;
    let room_x = if beside { width + bar } else { width };
    let below = room_x > seen_width && height > seen_height - bar;
    let room_y = if below { height + bar } else { height };
    let origin = ui.max_rect().min;
    ui.allocate_rect(Rect::from_min_size(origin, vec2(room_x as f32, room_y as f32)), egui::Sense::hover());
    let left = scrolled(view.left(), view.right(), room_x);
    let top = scrolled(view.top(), view.bottom(), room_y);
    let seen = Rect::from_min_size(corner, view.size());
    let clip = ui.clip_rect();
    let body = Rect::from_min_max(seen.min + vec2(ROW_HEADER, ROW_HEIGHT), seen.max).intersect(clip);
    let head = Rect::from_min_max(pos2(body.left(), seen.top()), pos2(seen.right(), seen.top() + ROW_HEIGHT));
    let side = Rect::from_min_max(pos2(seen.left(), body.top()), pos2(seen.left() + ROW_HEADER, seen.bottom()));
    let shown_cols: Range<usize> =
        widths.at(left, cols)..(widths.at(left + f64::from(view.width()) - row_header, cols) + 1).min(cols);
    let shown_rows: Range<usize> = ((top / row_height).max(0.0) as usize)
        ..((((top + f64::from(view.height())) / row_height).max(0.0).ceil() as usize).min(rows));
    let cell_rect = |widths: &Widths, r: usize, c: usize| {
        let x = (row_header + widths.left(c) - left) as f32;
        let y = (row_height * (r + 1) as f64 - top) as f32;
        Rect::from_min_size(corner + vec2(x, y), vec2(widths.width(c), ROW_HEIGHT))
    };
    let font = egui::TextStyle::Body.resolve(ui.style());
    let color = ui.visuals().text_color();

    for r in shown_rows.clone() {
        for c in shown_cols.clone() {
            let rect = cell_rect(widths, r, c);
            let part = rect.intersect(body);
            if !part.is_positive() || editing.as_ref().is_some_and(|e| (e.0, e.1, e.2) == (active, r, c)) {
                continue;
            }
            // The whole cell takes the clicks; its text is painted at the right.
            let shown = format.format(sheet.value(r, c));
            let resp = ui.interact(part, ui.id().with(("matrix_cell", r, c)), egui::Sense::click_and_drag());
            if resp.hovered() && pressed {
                let anchor = match *selection {
                    Some(b) if shift && b.sheet == active => b.anchor,
                    _ => (r, c),
                };
                *selection = Some(Block { sheet: active, anchor, end: (r, c) });
                *selection_size = (rows, cols);
                *selecting = true;
            } else if *selecting
                && down
                && pointer.is_some_and(|p| part.contains(p))
                && let Some(b) = selection.as_mut()
            {
                b.end = (r, c);
            }
            if let Some(b) =
                (*selection).filter(|b| b.sheet == active && b.rows().contains(&r) && b.cols().contains(&c))
            {
                let painter = ui.painter().with_clip_rect(part);
                // One cell is framed, a block is filled.
                if b.anchor == b.end {
                    painter.rect_stroke(
                        part,
                        0.0,
                        Stroke::new(1.5_f32, ui.visuals().selection.stroke.color),
                        egui::StrokeKind::Inside,
                    );
                } else {
                    painter.rect_filled(part, 0.0, ui.visuals().selection.bg_fill);
                }
            }
            ui.painter().with_clip_rect(part).text(
                rect.right_center() - vec2(4.0, 0.0),
                Align2::RIGHT_CENTER,
                &shown,
                font.clone(),
                color,
            );
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, &shown));
            if resp.double_clicked() {
                let v = sheet.value(r, c);
                let text = if v.is_nan() { String::new() } else { format.format(v) };
                *editing = Some((active, r, c, text));
                *focus_pending = true;
            }
        }
    }

    // The editor is drawn also when its cell is scrolled out of sight, so that it keeps the keyboard.
    let mut commit = None;
    let mut cancel = false;
    if let Some((_, r, c, text)) = editing.as_mut() {
        let (r, c) = (*r, *c);
        let rect = cell_rect(widths, r, c);
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
        child.set_clip_rect(body);
        let edit = egui::TextEdit::singleline(text)
            .id(ui.id().with(("matrix_editor", id.0, active, r, c)))
            .horizontal_align(Align::RIGHT);
        let resp = child.add_sized(rect.size(), edit);
        let started = std::mem::take(focus_pending);
        if started {
            resp.request_focus();
        }
        let typed = |i: &egui::InputState| {
            use egui::Event::{Cut, Ime, Key, Paste, Text};
            i.events.iter().any(|e| matches!(e, Text(_) | Paste(_) | Cut | Ime(_) | Key { pressed: true, .. }))
        };
        if started || (resp.has_focus() && ui.input(typed)) {
            // Into sight and clear of the row and column numbers, which lie over the cells.
            // The scroll area measures from its clip rectangle, which is a margin wider than what shows.
            let margin = egui::Vec2::splat(ui.visuals().clip_rect_margin);
            let mut clear = Rect::from_min_max(rect.min - vec2(ROW_HEADER, ROW_HEIGHT) - margin, rect.max);
            // Of a cell wider than the window, the right end: the text is aligned there.
            clear.min.x = clear.min.x.max(clear.max.x - view.width());
            ui.scroll_to_rect(clear, None);
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel = true;
        } else if resp.lost_focus() {
            commit = Some((r, c, text.clone()));
        }
    }

    for c in shown_cols.clone() {
        let cell = cell_rect(widths, 0, c);
        // Not the cell's height: far down a matrix of millions of rows its two edges are rounded apart.
        let rect = Rect::from_min_size(pos2(cell.left(), seen.top()), vec2(cell.width(), ROW_HEIGHT));
        if header_label(ui, rect, head, ("matrix_column", c), c + 1).is_some_and(|hit| hit.clicked()) {
            // The whole column; Shift+click extends the block from the anchor's column.
            let anchor_col = match *selection {
                Some(b) if shift && b.sheet == active => b.anchor.1,
                _ => c,
            };
            *selection = Some(Block { sheet: active, anchor: (0, anchor_col), end: (rows - 1, c) });
            *selection_size = (rows, cols);
        }
    }
    for r in shown_rows.clone() {
        let cell = cell_rect(widths, r, 0);
        let rect = Rect::from_min_size(pos2(seen.left(), cell.top()), vec2(ROW_HEADER, ROW_HEIGHT));
        if header_label(ui, rect, side, ("matrix_row", r), r + 1).is_some_and(|hit| hit.clicked()) {
            // The whole row; Shift+click extends the block from the anchor's row.
            let anchor_row = match *selection {
                Some(b) if shift && b.sheet == active => b.anchor.0,
                _ => r,
            };
            *selection = Some(Block { sheet: active, anchor: (anchor_row, 0), end: (r, cols - 1) });
            *selection_size = (rows, cols);
        }
    }
    // The corner above the row numbers selects the whole sheet.
    let corner_rect = Rect::from_min_size(seen.min, vec2(ROW_HEADER, ROW_HEIGHT)).intersect(clip);
    if corner_rect.is_positive()
        && ui.interact(corner_rect, ui.id().with("matrix_corner"), egui::Sense::click()).clicked()
    {
        *selection = Some(Block { sheet: active, anchor: (0, 0), end: (rows - 1, cols - 1) });
        *selection_size = (rows, cols);
    }

    // The lines between the columns: one after the row numbers, and one after each column in view,
    // which is dragged to size the column.
    let bottom = seen.bottom().min(corner.y + (height - top) as f32);
    let vertical = seen.top()..=bottom;
    ui.painter().vline(seen.left() + ROW_HEADER, vertical.clone(), ui.visuals().widgets.noninteractive.bg_stroke);
    let grab = ui.style().interaction.resize_grab_radius_side;
    // The line being dragged is kept also when the scrolling takes it out of view, or the drag ends.
    let held = sizing.map(|s| s.0).filter(|c| *c < cols && !shown_cols.contains(c));
    for c in shown_cols.clone().chain(held) {
        let cell = cell_rect(widths, 0, c);
        let x = cell.right();
        let dragging = sizing.is_some_and(|s| s.0 == c);
        if !dragging && (x <= body.left() || x > seen.right() + grab) {
            continue;
        }
        let handle = Rect::from_min_max(pos2(x - grab, seen.top()), pos2(x + grab, bottom)).intersect(clip);
        let resp = ui.interact(handle, ui.id().with(("matrix_resize", c)), egui::Sense::click_and_drag());
        if resp.double_clicked() {
            let texts = shown_rows.clone().map(|r| format.format(sheet.value(r, c)));
            let widest = texts
                .chain([(c + 1).to_string()])
                .map(|t| ui.painter().layout_no_wrap(t, font.clone(), color).size().x)
                .fold(0.0, f32::max);
            widths.0.insert(c, (widest + 10.0).ceil().max(MIN_CELL_WIDTH));
        } else if resp.dragged()
            && let Some(p) = resp.interact_pointer_pos()
        {
            if resp.drag_started() {
                let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(p);
                *sizing = Some((c, widths.width(c) - from.x));
            }
            if let Some((_, less)) = sizing.filter(|s| s.0 == c) {
                widths.0.insert(c, (p.x + less).max(MIN_CELL_WIDTH));
            }
        } else if dragging {
            *sizing = None;
        }
        let style = &ui.visuals().widgets;
        let stroke = if resp.dragged() {
            style.active.bg_stroke
        } else if resp.hovered() {
            style.hovered.bg_stroke
        } else {
            style.noninteractive.bg_stroke
        };
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeColumn);
        }
        ui.painter().vline(x, vertical.clone(), stroke);
    }
    (commit, cancel)
}

/// A column or row number, centred in `rect` and clipped to the header `band`. Returns the response of
/// the clickable part of the header (None when it is out of sight).
fn header_label(
    ui: &mut egui::Ui,
    rect: Rect,
    band: Rect,
    salt: (&str, usize),
    number: usize,
) -> Option<egui::Response> {
    let shown = rect.intersect(band);
    if !shown.is_positive() {
        return None;
    }
    let hit = ui.interact(shown, ui.id().with(("matrix_header_hit", salt)), egui::Sense::click());
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(rect));
    child.set_clip_rect(band.intersect(ui.clip_rect()));
    child.put(rect, egui::Label::new(egui::RichText::new(number.to_string()).strong()).selectable(false));
    Some(hit)
}

#[cfg(test)]
mod tests {
    use super::{Block, copy_text, parse_cell};
    use argos_core::format::NumberFormat;
    use argos_core::matrix::MatrixSheet;

    #[test]
    fn a_copied_block_is_tab_separated_and_a_missing_cell_is_dashes() {
        let mut sheet = MatrixSheet::new("MSheet1", 1, 2, 3);
        sheet.set_value(0, 0, 1.0 / 3.0).unwrap();
        sheet.set_value(1, 2, -4.5).unwrap();
        let all = Block { sheet: 0, anchor: (1, 2), end: (0, 0) };
        assert!(all.fits(&sheet));
        // The full text reads back to the same numbers; the displayed one is what the window shows.
        assert_eq!(copy_text(&sheet, &all, true), "0.3333333333333333\t--\t--\n--\t--\t-4.5");
        let shown = NumberFormat::default().format(1.0 / 3.0);
        assert_eq!(copy_text(&sheet, &all, false), format!("{shown}\t--\t--\r\n--\t--\t-4.5"));
        let one = Block { sheet: 0, anchor: (1, 2), end: (1, 2) };
        assert_eq!(copy_text(&sheet, &one, true), "-4.5");
        assert!(!Block { sheet: 0, anchor: (0, 0), end: (2, 0) }.fits(&sheet), "row 2 is not in a 2-row sheet");
    }

    #[test]
    fn typed_cell_text_is_a_number_an_empty_cell_or_refused() {
        assert_eq!(parse_cell(" 2.5 "), Some(Some(2.5)));
        assert_eq!(parse_cell("-1e3"), Some(Some(-1000.0)));
        assert_eq!(parse_cell(""), Some(None));
        assert_eq!(parse_cell("--"), Some(None));
        assert_eq!(parse_cell("abc"), None);
        assert_eq!(parse_cell("inf"), None);
    }
}

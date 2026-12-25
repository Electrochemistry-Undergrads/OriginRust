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

use crate::actions::Action;
use argos_core::format::NumberFormat;
use argos_core::matrix::MatrixSheet;
use argos_core::{Document, WindowId};
use eframe::egui::{self, Align, Align2, Rect, pos2, vec2};
use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

const ROW_HEIGHT: f32 = 20.0;
const ROW_HEADER: f32 = 44.0;
const CELL_WIDTH: f32 = 72.0;
const MIN_CELL_WIDTH: f32 = 30.0;

/// The column widths of one sheet: only the columns the user has sized are kept.
#[derive(Default)]
struct Widths(BTreeMap<usize, f32>);

impl Widths {
    fn width(&self, col: usize) -> f32 {
        self.0.get(&col).copied().unwrap_or(CELL_WIDTH)
    }

    /// The left edge of column `col`, counted from the left edge of column 0.
    fn left(&self, col: usize) -> f32 {
        col as f32 * CELL_WIDTH + self.0.range(..col).map(|(_, w)| w - CELL_WIDTH).sum::<f32>()
    }

    /// The column at `x`; the first or the last of the `cols` columns for an `x` outside them.
    fn at(&self, x: f32, cols: usize) -> usize {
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

/// What a matrix window keeps between frames.
#[derive(Default)]
pub struct MatrixUi {
    /// The cell being edited: (sheet, row, column, text typed).
    editing: Option<(usize, usize, usize, String)>,
    /// The editor of that cell is to take the keyboard in the next frame (once, when editing starts).
    focus_pending: bool,
    /// The column widths, per sheet.
    widths: HashMap<usize, Widths>,
}

impl MatrixUi {
    /// The cell being edited, as (sheet, row, column).
    #[cfg(test)]
    pub fn editing_cell(&self) -> Option<(usize, usize, usize)> {
        self.editing.as_ref().map(|e| (e.0, e.1, e.2))
    }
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
    let tabs = book.sheets.len() > 1;
    let tab_height = if tabs { 24.0 } else { 0.0 };
    let table_height = (ui.available_height() - tab_height).max(ROW_HEIGHT * 2.0);
    let mut commit: Option<(usize, usize, String)> = None;
    let mut cancel = false;
    ui.allocate_ui(vec2(ui.available_width(), table_height), |ui| {
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        egui::ScrollArea::both()
            .id_salt(("matrix_window", id.0, active))
            .auto_shrink([false, false])
            .min_scrolled_height(0.0)
            .show_viewport(ui, |ui, view| {
                (commit, cancel) = grid(ui, view, sheet, (id, active), state);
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

/// What is inside the scroll area: the cells in `view` (the part of the content in sight), the headers
/// along its top and left edges, and the lines between the columns. Returns the text to write (row,
/// column, text) and whether the editing was given up.
fn grid(
    ui: &mut egui::Ui,
    view: Rect,
    sheet: &MatrixSheet,
    (id, active): (WindowId, usize),
    state: &mut MatrixUi,
) -> (Option<(usize, usize, String)>, bool) {
    let MatrixUi { editing, focus_pending, widths } = state;
    let widths = widths.entry(active).or_default();
    let (rows, cols) = (sheet.rows, sheet.cols);
    let format = NumberFormat::default();
    // Where the content begins on the screen (it moves as the area is scrolled).
    let origin = ui.max_rect().min;
    let size = vec2(ROW_HEADER + widths.left(cols), ROW_HEIGHT * (rows + 1) as f32);
    ui.allocate_rect(Rect::from_min_size(origin, size), egui::Sense::hover());
    let seen = view.translate(origin.to_vec2());
    let clip = ui.clip_rect();
    let body = Rect::from_min_max(seen.min + vec2(ROW_HEADER, ROW_HEIGHT), seen.max).intersect(clip);
    let head = Rect::from_min_max(pos2(body.left(), seen.top()), pos2(seen.right(), seen.top() + ROW_HEIGHT));
    let side = Rect::from_min_max(pos2(seen.left(), body.top()), pos2(seen.left() + ROW_HEADER, seen.bottom()));
    let shown_cols: Range<usize> =
        widths.at(view.left(), cols)..(widths.at(view.right() - ROW_HEADER, cols) + 1).min(cols);
    let shown_rows: Range<usize> = ((view.top() / ROW_HEIGHT).max(0.0) as usize)
        ..(((view.bottom() / ROW_HEIGHT).max(0.0).ceil() as usize).min(rows));
    let cell_rect = |widths: &Widths, r: usize, c: usize| {
        let at = origin + vec2(ROW_HEADER + widths.left(c), ROW_HEIGHT * (r + 1) as f32);
        Rect::from_min_size(at, vec2(widths.width(c), ROW_HEIGHT))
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
            let resp = ui.interact(part, ui.id().with(("matrix_cell", r, c)), egui::Sense::click());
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
        if std::mem::take(focus_pending) {
            resp.request_focus();
        }
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            cancel = true;
        } else if resp.lost_focus() {
            commit = Some((r, c, text.clone()));
        }
    }

    for c in shown_cols.clone() {
        let cell = cell_rect(widths, 0, c);
        let rect = Rect::from_min_size(pos2(cell.left(), seen.top()), cell.size());
        header_label(ui, rect, head, ("matrix_column", c), c + 1);
    }
    for r in shown_rows.clone() {
        let cell = cell_rect(widths, r, 0);
        let rect = Rect::from_min_size(pos2(seen.left(), cell.top()), vec2(ROW_HEADER, ROW_HEIGHT));
        header_label(ui, rect, side, ("matrix_row", r), r + 1);
    }

    // The lines between the columns: one after the row numbers, and one after each column in view,
    // which is dragged to size the column.
    let bottom = seen.bottom().min(origin.y + size.y);
    let vertical = seen.top()..=bottom;
    ui.painter().vline(seen.left() + ROW_HEADER, vertical.clone(), ui.visuals().widgets.noninteractive.bg_stroke);
    let grab = ui.style().interaction.resize_grab_radius_side;
    for c in shown_cols {
        let cell = cell_rect(widths, 0, c);
        let x = cell.right();
        if x <= body.left() || x > seen.right() + grab {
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
            widths.0.insert(c, (p.x - cell.left()).max(MIN_CELL_WIDTH));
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

/// A column or row number, centred in `rect` and clipped to the header `band`.
fn header_label(ui: &mut egui::Ui, rect: Rect, band: Rect, salt: (&str, usize), number: usize) {
    if !rect.intersect(band).is_positive() {
        return;
    }
    let mut child = ui.new_child(egui::UiBuilder::new().id_salt(salt).max_rect(rect));
    child.set_clip_rect(band.intersect(ui.clip_rect()));
    child.put(rect, egui::Label::new(egui::RichText::new(number.to_string()).strong()).selectable(false));
}

#[cfg(test)]
mod tests {
    use super::parse_cell;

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

//! The worksheet window as in Origin: a grey column-letter row ("A(X1)"), the light yellow label
//! rows (Long Name, Units, Comments, F(x)= and one row per user parameter) with grey row titles,
//! a grey row header, a virtualised body that lays out only the rows currently visible (so the
//! cost of drawing does not depend on how many rows a sheet has), and sheet tabs with a
//! horizontal scroll bar at the bottom. It also owns what is selected: columns, rows, a block of
//! cells or everything.

use crate::actions::{Action, CellOp, LabelRow, SheetOp};
use crate::buttons::PushButton as _;
use crate::menus::{self, MenuContext, WindowKind};
use argos_core::cell_text::{self, wraps};
use argos_core::cellformat::{Ellipsis, HAlign, ResolvedStyle, VAlign};
use argos_core::sheet_print::PageBreaks;
use argos_core::sheet_view::{FittedCells, ViewSwitch};
use argos_core::{Column, ColumnId, Document, DrawnFrom, FormulaState, RecalcMode, WindowId, Worksheet};
use eframe::egui::{self, Align, Color32, Layout, Pos2, Rect, RichText, Sense, Shape, Stroke, UiBuilder, vec2};
use egui_extras::{Column as TableColumn, TableBuilder};
use std::collections::HashMap;
use std::ops::Range;

pub(crate) mod row_fit;
mod row_resize;

/// Conditional-format styles with what they were evaluated for.
struct CondCache {
    revision: u64,
    sheet: usize,
    styles: std::sync::Arc<argos_core::condformat::CellStyles>,
}

/// The print area and breaks within it (T185), worked out once per document revision and sheet.
struct BreakCache {
    revision: u64,
    sheet: usize,
    breaks: std::sync::Arc<PageBreaks>,
}

/// Origin's solid outline and dashed internal lines use the same blue stroke.
const PAGE_BREAK: Stroke = Stroke { width: 2.0, color: Color32::BLUE };

/// Cell-format lookup index with what it was built for (see `argos_core::cellformat`).
struct FormatCache {
    revision: u64,
    sheet: usize,
    index: std::sync::Arc<argos_core::cellformat::FormatIndex>,
}

struct LayoutCache {
    revision: u64,
    generation: u64,
    sheet: usize,
    fonts: usize,
    /// The widths of the columns whose label rows wrap (T753), as the layout was made for them.
    wrap_widths: Vec<(ColumnId, f32)>,
    value: std::sync::Arc<crate::worksheet_layout::Layout>,
}

/// What is selected in a worksheet.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Sel {
    #[default]
    None,
    /// Whole columns; the ids are in `BookUi::selected`.
    Columns,
    /// Whole rows, from the one clicked first to the one clicked last (0-based, either order).
    Rows { anchor: usize, end: usize },
    /// A block of cells; each corner is (column position, row), 0-based.
    Cells { anchor: (usize, usize), end: (usize, usize) },
    /// One metadata cell above the data; it never targets the values underneath it.
    Label { column: ColumnId, row: LabelRow },
    /// The whole sheet.
    All,
}

/// What Copy, Cut, Clear and Paste work on, taken from the selection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    /// Column positions in sheet order.
    pub columns: Vec<usize>,
    pub rows: Range<usize>,
    /// Where a paste starts: column position and row.
    pub top_left: (usize, usize),
}

/// The numbers in the selected cells: what the status bar summarises.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    pub sum: f64,
    pub count: usize,
}

impl Stats {
    pub fn average(&self) -> f64 {
        self.sum / self.count as f64
    }
}

/// Sum and count of the numbers in the cells a selection covers; `None` when there is no number
/// (text and empty cells are not counted, as in Origin).
pub fn selection_stats(sheet: &Worksheet, t: &Target) -> Option<Stats> {
    let (mut sum, mut count) = (0.0, 0);
    for column in t.columns.iter().filter_map(|i| sheet.columns.get(*i)) {
        let Some(values) = column.numeric() else { continue };
        let end = t.rows.end.min(values.len());
        let start = t.rows.start.min(end);
        for v in values[start..end].iter().filter(|v| v.is_finite()) {
            sum += v;
            count += 1;
        }
    }
    (count > 0).then_some(Stats { sum, count })
}

/// A selection of columns by dragging over their heads: where it started, whether it adds to the
/// columns selected before (Ctrl), those columns, and the last head the pointer was over.
#[derive(Clone, Debug)]
struct HeadDrag {
    anchor: usize,
    additive: bool,
    base: Vec<ColumnId>,
    last: usize,
}

/// What the user is doing in one workbook window.
#[derive(Default)]
pub struct BookUi {
    /// While a Notes sheet's text is edited (T188): the sheet, the text when editing began and the
    /// text typed.
    notes_edit: Option<(usize, String, String)>,
    /// The first visible column of the sheet shown, for the row number's Insert Graph... (T205).
    first_visible_column: Option<ColumnId>,
    /// The sheet drawn last frame and the cells of it that were at least partly on screen (Export Worksheet as
    /// Image's Export Area Visible).
    on_screen: (usize, std::collections::BTreeSet<usize>, std::collections::HashSet<ColumnId>),
    /// Textures of the pictures in cells (T202), by cell, with the address of the bytes they show.
    cell_image_pictures: std::collections::HashMap<(ColumnId, usize), (usize, egui::TextureHandle)>,
    /// Pictures of the graphs shown in cells (T194): the document revision at which each was last known to be
    /// right, and what it was drawn from (T827).
    cell_graph_pictures: std::collections::HashMap<WindowId, (u64, DrawnFrom, egui::TextureHandle)>,
    /// The graph views of the graph sheets (T190), by the graph shown, so that a sheet moved or deleted never
    /// leaves another graph its picture, zoom or selection (T827).
    graph_sheets: std::collections::HashMap<WindowId, crate::graph_view::GraphUi>,
    /// The columns the selection touches (the whole columns for a column selection, the columns
    /// of the block for a block of cells), in the order they were clicked. Plot, Set Column
    /// Values and the analysis tools act on these.
    pub selected: Vec<ColumnId>,
    pub sel: Sel,
    /// The cell being edited: column, row, and the text typed so far.
    pub editing: Option<(ColumnId, usize, String)>,
    /// The text the editor opened with; leaving the cell with this text unchanged stores nothing.
    editing_original: String,
    /// True right after editing started, to move keyboard focus into the cell once.
    focus_editor: bool,
    /// Whether the cell editor was run with its cell in this frame.
    editor_drawn: bool,
    /// The cell or label editor that has the keyboard, see `left_editor`.
    typing: Option<egui::Id>,
    /// A label cell being edited: column, which label, and the text typed so far.
    pub editing_label: Option<(ColumnId, LabelRow, String)>,
    editing_label_original: String,
    focus_label: bool,
    /// True while the mouse button is down after a press on a cell.
    dragging: bool,
    /// A drag that started on a column head.
    head_drag: Option<HeadDrag>,
    /// True while a drag that started on a row number is going on.
    row_drag: bool,
    /// The border of a row number that is dragged or was double clicked (T819).
    row_edge: row_resize::RowEdge,
    /// The active cell inside a block of several cells (where typing starts and Enter and Tab
    /// move within the block); `None` means the cell where the block started.
    active: Option<(usize, usize)>,
    /// While a drag is going on: the pointer position pulled into the cell area, so that
    /// dragging past the edge keeps extending the selection into the cells at the edge.
    drag_pointer: Option<Pos2>,
    /// Vertical scroll position of the table, from the last frame, and a position to set.
    v_offset: f32,
    v_set: Option<f32>,
    /// Frames left in which the moving corner of the selection is scrolled into view.
    reveal: u8,
    /// Where the moving corner of the selection was drawn in the last frame.
    reveal_rect: Option<Rect>,
    /// How many rows fit in the view (for Page Up and Page Down).
    page_rows: usize,
    row_viewport: Option<RowViewport>,
    /// Destination to reveal while Go To leaves a row/column/range selection in place.
    navigation_target: Option<(usize, usize)>,
    /// The grid keeps the keyboard (after a click in it or editing a cell) unless a text field
    /// takes it.
    focus_grid: bool,
    /// The focus target of the grid, from the last frame.
    grid: Option<egui::Id>,
    /// The short name of a column whose header menu opens by itself in the next frame (for
    /// pictures made with `--show column-menu:NAME`).
    pub open_header_menu: Option<String>,
    /// The styles the conditional formats give the cells of the sheet shown, evaluated once per
    /// change of the document (its revision) and sheet, not per frame or per cell.
    cond_cache: Option<CondCache>,
    /// Which cell-format ranges reach each column, built once per document revision and sheet.
    fmt_cache: Option<FormatCache>,
    /// Page Break Preview Lines: where the printed pages break (T185).
    break_cache: Option<BreakCache>,
    layout_cache: Option<LayoutCache>,
    /// Horizontal scroll position and the sizes it ranges over, from the last frame; the bar
    /// next to the sheet tabs draws and changes them.
    h_offset: f32,
    h_content: f32,
    h_view: f32,
    /// Standard point-size scale of the table's cached widths.
    standard_scale: Option<f32>,
    bulk_column_width: Option<u16>,
    fit_to_window: bool,
    fitted_column_width: Option<f32>,
    /// Width of each scrolling column at the default Standard size.
    col_px: HashMap<ColumnId, f32>,
    /// Widths given to frozen columns by dragging, at the default Standard size.
    frozen_widths: HashMap<ColumnId, f32>,
    /// The screen x where the scrolling cells are not hidden by the frozen columns.
    frozen_clip_x: f32,
    /// The screen x where the cells end in this frame.
    view_right: f32,
    /// Total width of the frozen block (row header and frozen columns), 0 without frozen columns.
    frozen_w: f32,
    /// The most the frozen block may take in this frame ([`frozen_cap`] of the body width).
    frozen_max_w: f32,
    /// The frozen columns and the frozen data rows as laid out in this frame.
    frozen_cols: Vec<ColumnId>,
    frozen_rows: Vec<usize>,
    /// The cell to reveal sits in a frozen column (or row): it never scrolls along that axis.
    reveal_frozen_x: bool,
    reveal_frozen_y: bool,
    /// The last text of each row that runs on over the cells to its right, in this frame: by pass
    /// (the frozen overlay or the table) and row, for those cells to draw their part of it.
    run_on: HashMap<(bool, usize), RunOn>,
}

/// A cell's text that runs on over the empty cells to its right (Float). Each cell it reaches
/// draws its own part, over its own background, so that a selected cell shows the text in the
/// selection's colours and no background paints over it.
struct RunOn {
    /// The column position of the cell whose text it is.
    position: usize,
    /// The screen x where the text ends; a cell that starts right of it is not reached.
    end: f32,
    at: Pos2,
    galley: std::sync::Arc<egui::Galley>,
    /// Drawn twice, as bold where the font has no bold face.
    twice: bool,
    /// The fill of the text's cell, which goes with the text.
    fill: Option<Color32>,
}

struct RowViewport {
    generation: u64,
    sheet: usize,
    minimum_rows: usize,
}

impl BookUi {
    pub(crate) fn viewport_min_rows(&self, generation: u64, sheet: usize) -> usize {
        self.row_viewport
            .as_ref()
            .filter(|v| v.generation == generation && v.sheet == sheet)
            .map_or(1, |v| v.minimum_rows)
    }

    fn width_scale(&self) -> f32 {
        self.standard_scale.unwrap_or(1.0)
    }

    fn minimum_drag_width(&self) -> f32 {
        if self.fitted_column_width.is_some() {
            1.0
        } else if self.bulk_column_width.is_some() {
            8.0
        } else {
            30.0 * self.width_scale()
        }
    }

    /// The Page Break Preview Lines for the worksheet after it was shown.
    #[cfg(test)]
    pub fn page_breaks(&self) -> Option<&PageBreaks> {
        self.break_cache.as_ref().map(|c| c.breaks.as_ref())
    }

    /// The horizontal and vertical scroll positions of the last frame, for the tests.
    #[cfg(test)]
    pub fn scroll_offsets(&self) -> (f32, f32) {
        (self.h_offset, self.v_offset)
    }

    /// Forgets the selection (a different sheet was shown, a project was loaded).
    pub fn clear_selection(&mut self) {
        self.navigation_target = None;
        self.selected.clear();
        self.sel = Sel::None;
        self.dragging = false;
        self.head_drag = None;
        self.row_drag = false;
        self.row_edge = Default::default();
        self.active = None;
        self.editing = None;
        self.editing_label = None;
    }

    /// The rows of a selected range of two or more cells (not whole columns, rows or the sheet), for Fill
    /// Column With (T63): Origin 2016 then fills only those cells.
    pub fn cell_rows(&self) -> Option<std::ops::Range<usize>> {
        match &self.sel {
            Sel::Cells { anchor, end } if anchor != end => Some(anchor.1.min(end.1)..anchor.1.max(end.1) + 1),
            _ => None,
        }
    }

    /// The width in pixels each column of `sheet` is drawn with.
    pub(crate) fn drawn_widths(&self, sheet: &Worksheet) -> Vec<f32> {
        sheet.columns.iter().map(|c| column_px(self, c)).collect()
    }

    /// The cells the clipboard commands work on, or `None` when nothing is selected.
    pub fn target(&self, sheet: &Worksheet) -> Option<Target> {
        let all: Vec<usize> = (0..sheet.columns.len()).collect();
        match &self.sel {
            Sel::None | Sel::Label { .. } => None,
            Sel::Columns => {
                let mut columns: Vec<usize> = self.selected.iter().filter_map(|id| sheet.column_index(*id)).collect();
                columns.sort_unstable();
                columns.dedup();
                let first = *columns.first()?;
                let rows = columns.iter().filter_map(|i| sheet.columns.get(*i)).map(Column::len).max().unwrap_or(0);
                Some(Target { columns, rows: 0..rows, top_left: (first, 0) })
            }
            Sel::Rows { anchor, end } => {
                let (lo, hi) = (*anchor.min(end), *anchor.max(end));
                Some(Target { columns: all, rows: lo..hi + 1, top_left: (0, lo) })
            }
            Sel::Cells { anchor, end } => {
                let last = sheet.columns.len().checked_sub(1)?;
                let (c0, c1) = (anchor.0.min(end.0).min(last), anchor.0.max(end.0).min(last));
                let (r0, r1) = (anchor.1.min(end.1), anchor.1.max(end.1));
                Some(Target { columns: (c0..=c1).collect(), rows: r0..r1 + 1, top_left: (c0, r0) })
            }
            Sel::All => {
                let rows = sheet.row_count();
                Some(Target { columns: all, rows: 0..rows, top_left: (0, 0) })
            }
        }
    }

    /// The rows and columns of sheet `sheet` that were at least partly on screen in the last frame, which Origin's
    /// Export Area Visible writes (workbook-model 13k.5); `None` when that sheet was not drawn.
    pub(crate) fn visible_cells(
        &self,
        sheet: usize,
    ) -> Option<(&std::collections::BTreeSet<usize>, &std::collections::HashSet<ColumnId>)> {
        (self.on_screen.0 == sheet && !self.on_screen.2.is_empty()).then_some((&self.on_screen.1, &self.on_screen.2))
    }

    /// Edit > Select... (T756): these whole columns are the selection; the first one scrolls into view.
    pub fn select_columns(&mut self, sheet: &Worksheet, columns: Vec<ColumnId>) {
        let row = self.target(sheet).map_or(0, |t| t.top_left.1);
        self.clear_selection();
        self.navigation_target = columns.first().and_then(|c| sheet.column_index(*c)).map(|c| (c, row));
        self.selected = columns;
        self.sel = Sel::Columns;
        self.reveal_rect = None;
        self.reveal = 4;
    }

    /// Edit > Go to: selects one cell and scrolls it into view.
    pub fn go_to(&mut self, sheet: &Worksheet, column: usize, row: usize) {
        let to = visible_cell(sheet, (column, row), (column, row), row.max(shown_rows(sheet) - 1));
        self.select_cells(sheet, to, to);
        self.reveal = 4;
        self.focus_grid = true;
    }

    /// Origin's Go To keeps an omitted axis and extends from the opposite edge when moving
    /// before a region, otherwise from its first edge (including a target inside the region).
    pub fn go_to_selection(&mut self, sheet: &Worksheet, column: Option<usize>, row: Option<usize>, extend: bool) {
        if (column.is_none() && row.is_none()) || sheet.columns.is_empty() {
            return;
        }
        let column = column.map(|c| c.min(sheet.columns.len() - 1));
        let row = row.map(|r| r.min(self.row_capacity(sheet) - 1));
        let old = self.target(sheet);
        let cols = old.as_ref().and_then(|t| Some((*t.columns.first()?, *t.columns.last()?))).unwrap_or((0, 0));
        let rows = old.as_ref().map_or((0, 0), |t| (t.rows.start, t.rows.end.saturating_sub(1).max(t.rows.start)));
        let axis = |(lo, hi): (usize, usize), destination: Option<usize>| match destination {
            Some(to) if extend => (if to < lo { hi } else { lo }, to),
            Some(to) => (to, to),
            None => (lo, hi),
        };
        let (c0, c1) = axis(cols, column);
        let (r0, r1) = axis(rows, row);
        if row.is_none() && matches!(self.sel, Sel::Columns) {
            self.selected = sheet.columns[c0.min(c1)..=c0.max(c1)].iter().map(|c| c.id).collect();
            self.active = None;
        } else {
            self.select_cells(sheet, (c0, r0), (c1, r1));
        }
        let destination = (column.unwrap_or(c1), row.unwrap_or(r1));
        self.navigation_target = Some(destination);
        self.reveal_rect = None;
        self.reveal = 4;
        self.focus_grid = true;
    }

    pub fn row_capacity(&self, sheet: &Worksheet) -> usize {
        shown_rows(sheet)
    }

    /// Selects a block of cells and records which columns it touches.
    pub fn select_cells(&mut self, sheet: &Worksheet, anchor: (usize, usize), end: (usize, usize)) {
        self.navigation_target = None;
        self.sel = Sel::Cells { anchor, end };
        self.active = None;
        let (lo, hi) = (anchor.0.min(end.0), anchor.0.max(end.0));
        self.selected = sheet.columns.iter().skip(lo).take(hi + 1 - lo).map(|c| c.id).collect();
    }

    fn select_label(&mut self, column: ColumnId, row: LabelRow) {
        self.sel = Sel::Label { column, row };
        self.selected = vec![column];
        self.active = None;
        self.dragging = false;
        self.head_drag = None;
        self.row_drag = false;
    }

    fn focus(&mut self, ctx: &egui::Context) {
        self.navigation_target = None;
        self.focus_grid = true;
        if let Some(grid) = self.grid {
            ctx.memory_mut(|m| m.request_focus(grid));
        }
    }

    /// The corner of the selection that moves with Shift+arrow keys: (column position, row).
    fn active_corner(&self) -> Option<(usize, usize)> {
        match &self.sel {
            Sel::Cells { end, .. } => Some(*end),
            _ => None,
        }
    }

    /// The cell that typing edits: inside a block the active cell, else the cell where the
    /// selection started.
    pub fn active_cell(&self) -> Option<(usize, usize)> {
        match &self.sel {
            Sel::Cells { anchor, end } => {
                let (c0, c1) = (anchor.0.min(end.0), anchor.0.max(end.0));
                let (r0, r1) = (anchor.1.min(end.1), anchor.1.max(end.1));
                match self.active {
                    Some((c, r)) if (c0..=c1).contains(&c) && (r0..=r1).contains(&r) => Some((c, r)),
                    _ => Some(*anchor),
                }
            }
            _ => None,
        }
    }

    /// The cell the view follows after keys: the active cell of a block, else the moving corner.
    fn reveal_target(&self) -> Option<(usize, usize)> {
        if self.reveal > 0 && self.navigation_target.is_some() {
            return self.navigation_target;
        }
        match &self.sel {
            Sel::Cells { anchor, end } if anchor != end && self.active.is_some() => self.active_cell(),
            _ => self.active_corner(),
        }
    }

    /// The cell the view is brought to (see `reveal`), and the frozen axes it never scrolls along.
    fn reveal_cell(&mut self, rect: Rect, column: ColumnId, row: usize) {
        self.reveal_rect = Some(rect);
        self.reveal_frozen_x = self.frozen_cols.contains(&column);
        self.reveal_frozen_y = self.frozen_rows.contains(&row);
    }

    /// The pointer position used by drags: pulled into the cell area while a drag is going on.
    fn pointer(&self, ui: &egui::Ui) -> Option<Pos2> {
        self.drag_pointer.or_else(|| ui.input(|i| i.pointer.hover_pos()))
    }

    fn select_rows(&mut self, anchor: usize, end: usize) {
        self.navigation_target = None;
        self.sel = Sel::Rows { anchor, end };
        self.selected.clear();
    }

    fn select_all(&mut self, sheet: &Worksheet) {
        self.sel = Sel::All;
        self.selected = sheet.columns.iter().map(|c| c.id).collect();
    }

    /// Drops what no longer exists (after undo, deleting columns, ...).
    fn repair(&mut self, sheet: &Worksheet) {
        self.selected.retain(|id| sheet.column(*id).is_some());
        let last_row = sheet.view.allocated_rows.map_or(usize::MAX, |_| shown_rows(sheet) - 1);
        match self.sel.clone() {
            Sel::Label { column, row } if sheet.column(column).is_none() || !label_rows(sheet).contains(&row) => {
                self.clear_selection();
            }
            Sel::Columns if self.selected.is_empty() => self.sel = Sel::None,
            Sel::Cells { anchor, end } => {
                let last = sheet.columns.len().saturating_sub(1);
                if sheet.columns.is_empty() {
                    self.clear_selection();
                } else if anchor.0 > last || end.0 > last || anchor.1 > last_row || end.1 > last_row {
                    self.select_cells(
                        sheet,
                        (anchor.0.min(last), anchor.1.min(last_row)),
                        (end.0.min(last), end.1.min(last_row)),
                    );
                }
            }
            Sel::Rows { anchor, end } if anchor > last_row || end > last_row => {
                self.select_rows(anchor.min(last_row), end.min(last_row));
            }
            Sel::All => {
                if sheet.columns.is_empty() {
                    self.sel = Sel::None;
                } else {
                    self.selected = sheet.columns.iter().map(|c| c.id).collect();
                }
            }
            _ => {}
        }
        if let Some((id, ..)) = &self.editing
            && sheet.column(*id).is_none()
        {
            self.editing = None;
        }
        if let Some((id, row, _)) = &self.editing
            && (*row > last_row || !sheet.row_shown(*row) || sheet.column(*id).is_none_or(|c| c.hidden))
        {
            self.editing = None;
        }
        if let Some((c, r)) = self.active_cell()
            && (!sheet.row_shown(r) || sheet.columns.get(c).is_none_or(|c| c.hidden))
            && let Sel::Cells { anchor, end } = self.sel
        {
            let col =
                (anchor.0.min(end.0)..=anchor.0.max(end.0)).find(|c| sheet.columns.get(*c).is_some_and(|c| !c.hidden));
            let row = (anchor.1.min(end.1)..=anchor.1.max(end.1)).find(|r| sheet.row_shown(*r));
            if let (Some(c), Some(r)) = (col, row) {
                self.active = Some((c, r));
            } else {
                let to = visible_cell(sheet, anchor, anchor, shown_rows(sheet) - 1);
                self.select_cells(sheet, to, to);
            }
            self.reveal = 4;
        }
        if let Some((id, ..)) = &self.editing_label
            && sheet.column(*id).is_none()
        {
            self.editing_label = None;
        }
    }
}

#[cfg(test)]
impl BookUi {
    /// The document revision the picture of `graph` in a cell was drawn at.
    pub fn cell_graph_revision(&self, graph: WindowId) -> Option<u64> {
        self.cell_graph_pictures.get(&graph).map(|(revision, ..)| *revision)
    }

    /// The picture of `graph` in a cell: another one each time it is drawn.
    pub fn cell_graph_picture(&self, graph: WindowId) -> Option<egui::TextureId> {
        self.cell_graph_pictures.get(&graph).map(|(.., texture)| texture.id())
    }

    /// The picture of the graph sheet that shows `graph`.
    pub fn graph_sheet_picture(&self, graph: WindowId) -> Option<egui::TextureId> {
        self.graph_sheets.get(&graph).and_then(|s| s.picture()).map(|(texture, _)| texture)
    }

    /// The revision the picture of the graph sheet that shows `graph` was drawn at.
    pub fn graph_sheet_revision(&self, graph: WindowId) -> Option<u64> {
        self.graph_sheets.get(&graph).and_then(|s| s.picture()).map(|(_, revision)| revision)
    }
}

/// What the menus of the worksheet need to know: the book and what is selected right now.
fn book_ctx(book: WindowId, state: &BookUi) -> MenuContext<'_> {
    MenuContext {
        kind: WindowKind::Workbook,
        book: Some(book),
        graph: None,
        active: Some(book),
        selected: &state.selected,
        sorting_columns: if matches!(state.sel, Sel::Label { .. }) { Vec::new() } else { state.selected.clone() },
        cells: state.sel != Sel::None,
        whole_columns: matches!(state.sel, Sel::Columns | Sel::All),
        imported: false,
        import_menu: None,
        undo: None,
        redo: None,
        undo_ai: false,
        windows: Vec::new(),
        folders: Vec::new(),
        folder: Vec::new(),
        view_windows: Default::default(),
        open: None,
        recent_projects: &[],
        recent_books: &[],
        recent_graphs: &[],
        recent_commands: &crate::menus::NO_COMMANDS,
        recent_exports: &[],
        user_templates: &[],
        user_book_templates: &[],
        templates: false,
        safety_folders: false,
        recent_imports: &[],
        panels: [true; 4],
        ai_link: false,
        layer: 0,
        tool: Default::default(),
        mask_unmasking: false,
        curve: None,
        layout: menus::LayoutMenu::default(),
        graph_pick: None,
        graph_paste: false,
        link_cells: false,
        layer_curves: Vec::new(),
        stack: None,
        can_cumulate: false,
        can_color_scale: false,
        legend_layer: None,
        space3d: false,
        selected_shape: None,
        multi_selected: 0,
        can_group: false,
        can_ungroup: false,
        view_mode: Default::default(),
        layer_icons: true,
        active_layer_indicator: false,
        axis_layer_icons: false,
        page_grid: Default::default(),
        snap_objects: false,
        snap_layers: false,
        master_items_on_screen: None,
        show_frame: None,
        show_data_info: false,
        lock_position: Default::default(),
        active_plots: true,
        page_breaks: false,
        activate_by_icon_only: false,
        icon_double_click_plot_setup: false,
        show_labels: true,
        show_data: true,
        active_layer_only: None,
    }
}

// ----- measures and colours -------------------------------------------------------------

/// Origin's default row height and column width (about 16 px and 67 px in the pictures).
pub(crate) const ROW_HEIGHT: f32 = 16.0;
pub(crate) const COLUMN_WIDTH: f32 = 67.0;
/// The blank left of a label cell's text, in pixels.
pub(crate) const LABEL_INSET: f32 = 3.0;

/// The width in pixels of a column that is `chars` characters wide (8 characters are 67 px).
fn column_pixels(chars: u16) -> f32 {
    (f32::from(chars) * COLUMN_WIDTH / f32::from(argos_core::column::DEFAULT_WIDTH)).max(8.0)
}
/// Width of the row header together with the titles of the label rows.
const ROW_HEADER_WIDTH: f32 = 84.0;

pub(crate) fn automatic_row_header_width(sheet: &Worksheet) -> f32 {
    let width = if sheet.view.row_labels && sheet.shows_view_switch(ViewSwitch::SamplingInterval) {
        112.0
    } else {
        ROW_HEADER_WIDTH
    };
    width * sheet.font_defaults.size_scale()
}

fn row_header_width(sheet: &Worksheet) -> f32 {
    if sheet.view.row_header {
        sheet.view.header_measurements.row_width.map_or_else(
            || automatic_row_header_width(sheet),
            |percent| (COLUMN_WIDTH * f32::from(percent) / 100.0).round(),
        )
    } else {
        0.0
    }
}
/// Empty rows shown below the data so that new values can be typed in.
const SPARE_ROWS: usize = 30;
use argos_core::worksheet::NEW_SHEET_ROWS;

/// How many rows the grid shows, including any explicitly allocated blank rows.
pub(crate) fn shown_rows(sheet: &Worksheet) -> usize {
    let used = sheet.row_count();
    match sheet.view.allocated_rows {
        Some(rows) => rows.max(used).max(1),
        None => used.saturating_add(SPARE_ROWS).max(NEW_SHEET_ROWS),
    }
}
const TAB_BAR_HEIGHT: f32 = 20.0;

const HEADER_GREY: Color32 = Color32::from_rgb(222, 222, 222);
/// The heads and row numbers of frozen rows and columns (Origin shades them darker).
const FROZEN_GREY: Color32 = Color32::from_rgb(184, 184, 192);
/// The line between the frozen panes and the scrolling cells, in points.
const FREEZE_LINE: f32 = 2.0;
const FREEZE_LINE_COLOR: Color32 = Color32::from_rgb(70, 70, 82);
const LABEL_YELLOW: Color32 = Color32::from_rgb(255, 255, 214);
const ROW_SELECTED: Color32 = Color32::from_rgb(176, 196, 222);
const BLOCK_BLACK: Color32 = Color32::from_rgb(16, 16, 24);
const HEADER_DARK: Color32 = Color32::from_rgb(60, 60, 72);
const LINE_HEADER: Color32 = Color32::from_rgb(120, 120, 120);
const LINE_BODY: Color32 = Color32::from_rgb(200, 200, 200);
const TEXT: Color32 = Color32::BLACK;
/// The text colour of a masked cell before the program has set the project's mask colour: Origin's
/// first mask colour, red.
const MASK_TEXT: Color32 = Color32::from_rgb(255, 0, 0);

/// Tells the grid the project's mask colour (Column > Mask > Change Color); the program sets it every
/// frame. Origin 2016 draws a masked cell's text in it on the cell's usual background, and with masking
/// disabled as an ordinary cell (measured 2026-12-02, T10).
pub fn set_mask_color(ctx: &egui::Context, color: Color32) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::new("grid_mask_color"), color));
}

pub(crate) fn mask_color(ctx: &egui::Context) -> Color32 {
    ctx.data(|d| d.get_temp(egui::Id::new("grid_mask_color"))).unwrap_or(MASK_TEXT)
}

/// The width in pixels a column is drawn with when it starts being frozen: its own fixed width, the
/// width the user dragged it to in the frozen block, or the width it had in the scrolling table.
/// How far a floating cell's text may run on (T214): the widths of the visible columns right of
/// `position` whose cell in row `r` is empty and holds no graph, picture, sparkline or arrow, up to the
/// first one that is not. It also stops at a cell with a fill or with the cell editor open, and at `limit`
/// pixels, where the window ends. A selection does not stop it, as in Origin. It takes no further whole
/// cell once it has `need` pixels: centred and right-aligned text is placed in that span.
fn float_room(sheet: &Worksheet, position: usize, r: usize, state: &BookUi, limit: f32, need: f32) -> f32 {
    // Once the sheet is scrolled, what stands beside the last frozen column is not its neighbour.
    let frozen = |c: &Column| state.frozen_cols.contains(&c.id);
    let stays = state.h_offset > 0.0 && sheet.columns.get(position).is_some_and(frozen);
    cell_text::float_room(
        sheet,
        r,
        sheet.columns.iter().enumerate().skip(position + 1).filter(|(_, c)| !c.hidden),
        (f64::from(limit), f64::from(need)),
        |_, c| (stays && !frozen(c)) || covers_float(sheet, c, r, state),
        |_, c| f64::from(column_px(state, c)),
    ) as f32
}

/// Whether an empty cell paints over text that floats into it from the left.
fn covers_float(sheet: &Worksheet, column: &Column, r: usize, state: &BookUi) -> bool {
    drawn_style(sheet, column.id, r, state).fill.is_some()
        || matches!(&state.editing, Some((c, er, _)) if *c == column.id && *er == r)
}

/// The look of a data cell: its formats with the conditional colours over them.
fn drawn_style<'a>(sheet: &'a Worksheet, column: ColumnId, r: usize, state: &BookUi) -> ResolvedStyle<'a> {
    let cond = state.cond_cache.as_ref().and_then(|c| c.styles.get(column, r));
    let manual = state.fmt_cache.as_ref().map(|c| c.index.resolve(sheet, column, r)).unwrap_or_default();
    // Conditional colours win over manual ones; the other manual properties stay.
    manual.with_conditional(cond)
}

fn column_px(state: &BookUi, column: &Column) -> f32 {
    let scale = state.width_scale();
    if let Some(width) = state.fitted_column_width.filter(|_| state.fit_to_window) {
        return width;
    }
    if let Some(chars) = column.width {
        return (column_pixels(chars) * scale).max(8.0);
    }
    if let Some(&width) = state.frozen_widths.get(&column.id).or_else(|| state.col_px.get(&column.id)) {
        return (width * scale).max(if state.fitted_column_width.is_some() { 1.0 } else { 8.0 });
    }
    state.fitted_column_width.unwrap_or_else(|| {
        state.bulk_column_width.map_or(COLUMN_WIDTH * scale, |p| (COLUMN_WIDTH * f32::from(p) / 100.0).round()).max(8.0)
    })
}

/// The share of the body width that the frozen block (row header and frozen columns) may take.
const FROZEN_MAX_SHARE: f32 = 0.5;

/// The widest the frozen block may be in a body `body_width` pixels wide.
fn frozen_cap(body_width: f32) -> f32 {
    body_width * FROZEN_MAX_SHARE
}

/// The frozen panes as drawn: how many displayed rows and which column positions are frozen.
/// The setting of the sheet is clamped here and never changed: the frozen rows leave at least
/// three rows of the body to scroll, and the frozen block takes at most half the width.
/// `data_rows` is the number of displayed rows that hold data (spare entry rows are never frozen).
pub fn frozen_split(
    sheet: &Worksheet,
    data_rows: usize,
    body_size: egui::Vec2,
    header_height: f32,
    fitted_row_height: Option<f32>,
    width_of: &dyn Fn(&Column) -> f32,
) -> (usize, Vec<usize>) {
    let row_height = fitted_row_height
        .or_else(|| crate::worksheet_layout::fixed_row_height(sheet))
        .unwrap_or_else(|| ROW_HEIGHT * sheet.font_defaults.size_scale());
    let room = ((body_size.y - header_height) / row_height).floor() as i64 - 3;
    let rows = usize::from(sheet.frozen.rows).min(data_rows).min(room.max(0) as usize);
    let mut used = row_header_width(sheet);
    let mut columns = Vec::new();
    for (position, column) in
        sheet.columns.iter().enumerate().filter(|(_, c)| !c.hidden).take(usize::from(sheet.frozen.columns))
    {
        let w = width_of(column);
        if used + w > frozen_cap(body_size.x) {
            break;
        }
        used += w;
        columns.push(position);
    }
    (rows, columns)
}

/// The panes that Freeze Panes sets from the selection (Origin: the cell D4 freezes 3 rows and 3
/// columns, a whole row only rows, a whole column only columns), or why it cannot.
pub fn freeze_counts(state: &BookUi, sheet: &Worksheet) -> Result<argos_core::Frozen, &'static str> {
    let before_row = |r: usize| match sheet.shown_rows(r + 1) {
        Some(shown) => shown.iter().filter(|s| **s < r).count(),
        None => r,
    };
    let before_column = |c: usize| sheet.columns.iter().take(c).filter(|c| !c.hidden).count();
    let (rows, columns) = match &state.sel {
        Sel::Cells { anchor, end } => (before_row(anchor.1.min(end.1)), before_column(anchor.0.min(end.0))),
        Sel::Rows { anchor, end } => (before_row(*anchor.min(end)), 0),
        Sel::Columns => {
            let first = state.selected.iter().filter_map(|id| sheet.column_index(*id)).min();
            (0, first.map_or(0, before_column))
        }
        _ => return Err("Select a cell, a row or a column to freeze panes above and left of it"),
    };
    let limit = usize::from(argos_core::MAX_FROZEN) - 1;
    if rows > limit || columns > limit {
        return Err("Freeze Panes needs a row or column index from 1 to 10: select a cell nearer the top left");
    }
    if rows == 0 && columns == 0 {
        return Err("Nothing to freeze above or left of the selection: select a cell below or right of it");
    }
    Ok(argos_core::Frozen { rows: rows as u8, columns: columns as u8 })
}

/// The range a conditional format takes from the selection: the columns and rows of a block of
/// cells, whole columns, whole rows or the whole sheet; or why there is none.
/// The cell a note belongs to: the single selected data cell.
pub fn note_cell(state: &BookUi, sheet: &Worksheet) -> Result<(ColumnId, usize), &'static str> {
    match &state.sel {
        Sel::Cells { anchor, end } if anchor == end => {
            sheet.columns.get(anchor.0).map(|c| (c.id, anchor.1)).ok_or("Select a cell of the sheet first")
        }
        _ => Err("Select a single cell for a note"),
    }
}

pub fn cond_range(state: &BookUi, sheet: &Worksheet) -> Result<argos_core::condformat::CondRange, &'static str> {
    use argos_core::condformat::CondRange;
    let all_columns = || sheet.columns.iter().map(|c| c.id).collect::<Vec<_>>();
    match &state.sel {
        Sel::Cells { anchor, end } => {
            let (c0, c1) = (anchor.0.min(end.0), anchor.0.max(end.0));
            let (r0, r1) = (anchor.1.min(end.1), anchor.1.max(end.1));
            let columns: Vec<ColumnId> = sheet.columns.iter().skip(c0).take(c1 + 1 - c0).map(|c| c.id).collect();
            if columns.is_empty() {
                return Err("Select cells of the sheet first");
            }
            // A block that runs to the last row of the data keeps following the data (Origin: R0).
            let last_data = sheet.row_count().saturating_sub(1);
            Ok(CondRange { columns, first_row: r0, last_row: (r1 < last_data).then_some(r1) })
        }
        Sel::Columns => {
            let columns: Vec<ColumnId> =
                sheet.columns.iter().map(|c| c.id).filter(|id| state.selected.contains(id)).collect();
            if columns.is_empty() {
                return Err("Select cells or columns first");
            }
            Ok(CondRange::whole_columns(columns))
        }
        Sel::Rows { anchor, end } => {
            let last_data = sheet.row_count().saturating_sub(1);
            let (r0, r1) = (*anchor.min(end), *anchor.max(end));
            Ok(CondRange { columns: all_columns(), first_row: r0, last_row: (r1 < last_data).then_some(r1) })
        }
        Sel::All => Ok(CondRange::whole_columns(all_columns())),
        Sel::Label { .. } | Sel::None => Err("Select cells, rows or columns of the data first"),
    }
}

/// The cells Format Cells works on, from the selection: a block of cells, whole columns or rows,
/// the whole sheet, or one label cell. A selection that runs to the last row of the data keeps
/// following the data (like [`cond_range`]), so formatting a column is one record however many
/// rows it has.
pub fn format_target(state: &BookUi, sheet: &Worksheet) -> Result<argos_core::cellformat::FormatTarget, &'static str> {
    use argos_core::cellformat::FormatTarget;
    if let Sel::Label { column, row } = &state.sel {
        return Ok(FormatTarget::label_rows(vec![*column], vec![label_kind(row)]));
    }
    let r = cond_range(state, sheet).map_err(|_| "Select cells, rows, columns or a label cell first")?;
    Ok(FormatTarget::cells(r.columns, r.first_row, r.last_row))
}

/// The part of `rect` where the pointer really reaches it: inside the clip of the ui that draws
/// it and, for a cell that scrolls (not `overlay`), right of the frozen columns that cover it.
fn visible_part(ui: &egui::Ui, rect: Rect, overlay: bool, state: &BookUi) -> Rect {
    let mut r = rect.intersect(ui.clip_rect());
    if !overlay {
        r.min.x = r.min.x.max(state.frozen_clip_x);
    }
    r
}

/// Where a cell of the table stands, seen along its row.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Left,
    In,
    Right,
}

/// Whether the cell that `ui` was made for is in the window. While the table measures its columns every
/// cell counts as in it, because the widths come from what the cells hold.
fn side_of_view(ui: &egui::Ui) -> Side {
    // Room for what reaches over a cell's edge: the handle that resizes the column.
    const MARGIN: f32 = 16.0;
    // The clip of a cell's own ui is empty outside the window, but keeps the window's edge.
    let (cell, clip) = (ui.max_rect(), ui.clip_rect());
    if ui.is_sizing_pass() || clip.is_positive() {
        Side::In
    } else if cell.right() < clip.left() - MARGIN {
        Side::Left
    } else if cell.left() > clip.right() + MARGIN {
        Side::Right
    } else {
        Side::In
    }
}

/// The columns outside the window whose cell in row `r` is drawn all the same: the cell to scroll to
/// (its place is measured), the one with the editor (which has the keyboard), and the cell left of
/// `first_in_view` whose text may run on into the window: the nearest that is not empty.
fn needed_cells(state: &BookUi, sheet: &Worksheet, r: usize, first_in_view: Option<usize>) -> [Option<usize>; 3] {
    let reveal = state.reveal_target().filter(|(_, row)| *row == r).map(|(position, _)| position);
    let edited =
        state.editing.as_ref().filter(|(_, row, _)| *row == r).and_then(|(column, ..)| sheet.column_index(*column));
    let runs_on = first_in_view.and_then(|first| {
        let before = sheet.columns[..first].iter().enumerate().rev();
        before.filter(|(_, c)| !c.hidden).find(|(_, c)| !c.shown_text(r).is_empty()).map(|(position, _)| position)
    });
    [reveal, edited, runs_on]
}

/// Whether the head of a column outside the window is drawn all the same: a label row is selected (its
/// place is measured to scroll to it) or edited there, or its menu is held open.
fn head_needed(state: &BookUi, column: &Column) -> bool {
    matches!(&state.sel, Sel::Label { column: c, .. } if *c == column.id)
        || matches!(&state.editing_label, Some((c, ..)) if *c == column.id)
        || state.open_header_menu.as_deref() == Some(column.short_name.as_str())
}

/// Keeps the width this column has in the table, where a frozen column starts from.
fn note_column_width(ui: &egui::Ui, state: &mut BookUi, column: &Column) {
    state.col_px.insert(column.id, ui.max_rect().width() / state.width_scale());
    state.frozen_widths.remove(&column.id);
}

/// A cell of the head or frozen block: a child ui bound to `rect` (clipped to it) with its own id.
fn cell_scope(ui: &mut egui::Ui, rect: Rect, salt: impl std::hash::Hash, add: impl FnOnce(&mut egui::Ui)) {
    ui.scope_builder(
        UiBuilder::new().max_rect(rect).id_salt(salt).layout(Layout::left_to_right(Align::Center)),
        |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(rect));
            add(ui);
        },
    );
}

/// The text box of a Notes sheet (T188), as a Notes window's: the text is written to the project as one
/// undo step ("Edit notes") when the box lets go of the keyboard; an undo or redo meanwhile wins.
fn notes_sheet_body(
    ui: &mut egui::Ui,
    project_text: &str,
    book_id: WindowId,
    sheet: usize,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) {
    if state.notes_edit.as_ref().is_some_and(|(s, base, _)| *s != sheet || base != project_text) {
        state.notes_edit = None;
    }
    let (_, base, text) =
        state.notes_edit.get_or_insert_with(|| (sheet, project_text.to_string(), project_text.to_string()));
    let edit = egui::TextEdit::multiline(text)
        .id_salt(("notes_sheet", book_id.0, sheet))
        .hint_text("Type a note")
        .desired_width(f32::INFINITY)
        .font(egui::TextStyle::Monospace);
    let r = egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| ui.add_sized(ui.available_size(), edit))
        .inner;
    if !r.has_focus() {
        if *text != *base {
            actions.push(Action::SetNotesSheetText { book: book_id, sheet, text: text.clone() });
        }
        state.notes_edit = None;
    }
}

/// The label rows in display order, followed by one per user parameter.
pub(crate) fn label_rows(sheet: &Worksheet) -> Vec<LabelRow> {
    // The corner menu's View switches hide label rows (T92).
    let v = &sheet.view;
    let mut rows: Vec<LabelRow> = [
        (v.long_name, LabelRow::LongName),
        (v.units, LabelRow::Units),
        (v.comments, LabelRow::Comments),
        (v.formula, LabelRow::Formula),
        (v.filter_row, LabelRow::Filter),
        (sheet.shows_view_switch(ViewSwitch::SamplingInterval), LabelRow::SamplingInterval),
        (v.sparklines, LabelRow::Sparklines),
        (v.categories, LabelRow::Categories),
    ]
    .into_iter()
    .filter_map(|(shown, row)| shown.then_some(row))
    .collect();
    rows.extend(sheet.parameter_names().into_iter().map(LabelRow::Param));
    rows
}

/// Whether a label row takes Set Data Style > Wrap Text (T753): the long name, units, comments and the user
/// parameters. F(x)=, the sampling interval, sparklines, categories and the filter keep their own look.
pub(crate) fn wraps_label(row: &LabelRow) -> bool {
    matches!(row, LabelRow::LongName | LabelRow::Units | LabelRow::Comments | LabelRow::Param(_))
}

/// Whether any label row of the sheet has Wrap Text on (T753).
fn label_wrap_in_use(sheet: &Worksheet) -> bool {
    use argos_core::cellformat::FormatTarget;
    sheet.cell_formats.iter().any(|r| r.style.wrap == Some(true) && matches!(r.target, FormatTarget::LabelRows { .. }))
}

/// The drawn widths of the visible columns with a label row that wraps (T753). A drag of a column border
/// changes the heights of those rows before the revision does, so the layout cache compares these too.
fn label_wrap_widths(
    state: &BookUi,
    sheet: &Worksheet,
    index: &argos_core::cellformat::FormatIndex,
    labels: &[LabelRow],
) -> Vec<(ColumnId, f32)> {
    sheet
        .columns
        .iter()
        .filter(|c| !c.hidden)
        .filter(|c| labels.iter().any(|l| wraps_label(l) && index.resolve_label(sheet, c.id, &label_kind(l)).wrap))
        .map(|c| (c.id, column_px(state, c)))
        .collect()
}

/// The model's name of a label row (for cell formats).
pub fn label_kind(row: &LabelRow) -> argos_core::cellformat::LabelKind {
    use argos_core::cellformat::LabelKind;
    match row {
        LabelRow::LongName => LabelKind::LongName,
        LabelRow::Units => LabelKind::Units,
        LabelRow::Comments => LabelKind::Comments,
        LabelRow::Formula => LabelKind::Formula,
        LabelRow::SamplingInterval => LabelKind::SamplingInterval,
        LabelRow::Sparklines => LabelKind::Sparklines,
        LabelRow::Categories => LabelKind::Categories,
        LabelRow::Filter => LabelKind::Filter,
        LabelRow::Param(name) => LabelKind::Param(name.clone()),
    }
}

pub fn row_title(row: &LabelRow) -> String {
    match row {
        LabelRow::LongName => "Long Name".to_string(),
        LabelRow::Units => "Units".to_string(),
        LabelRow::Comments => "Comments".to_string(),
        LabelRow::Formula => "F(x)=".to_string(),
        LabelRow::SamplingInterval => ViewSwitch::SamplingInterval.name().into(),
        LabelRow::Sparklines => ViewSwitch::Sparklines.name().into(),
        LabelRow::Categories => ViewSwitch::Categories.name().into(),
        LabelRow::Filter => ViewSwitch::Filter.name().into(),
        LabelRow::Param(name) => name.clone(),
    }
}

pub(crate) fn label_text(column: &Column, row: &LabelRow) -> String {
    match row {
        LabelRow::LongName => column.long_name.clone(),
        LabelRow::Units => column.units.clone(),
        LabelRow::Comments => column.comments.lines().next().unwrap_or_default().to_string(),
        LabelRow::Formula => column.formula.clone().unwrap_or_default(),
        LabelRow::SamplingInterval => column.sampling.as_ref().map_or_else(String::new, |interval| {
            let mut text = if interval.x0 == 0.0 {
                interval.inc.to_string()
            } else {
                format!("x0 = {}, dx = {}", interval.x0, interval.inc)
            };
            if !interval.units.is_empty() {
                text.push_str(" (");
                text.push_str(&interval.units);
                text.push(')');
            }
            text
        }),
        LabelRow::Sparklines => String::new(),
        // The Filter row's text is the sheet's, not the column's: [`sheet_label_text`].
        LabelRow::Filter => String::new(),
        LabelRow::Categories => column.categories_text(),
        LabelRow::Param(name) => column.params.get(name).cloned().unwrap_or_default(),
    }
}

/// What a label cell of `column` in `sheet` holds: [`label_text_full`], and for the Filter row
/// (T92) the sheet's condition.
pub(crate) fn sheet_label_text(sheet: &Worksheet, column: &Column, row: &LabelRow) -> String {
    match row {
        LabelRow::Filter => sheet.column_index(column.id).map_or_else(String::new, |c| sheet.filter_row_text(c)),
        _ => label_text_full(column, row),
    }
}

/// Label rows the grid shows but does not edit.
fn read_only_label(row: &LabelRow) -> bool {
    matches!(row, LabelRow::SamplingInterval | LabelRow::Sparklines | LabelRow::Categories | LabelRow::Filter)
}

/// The line a sparkline (T175) draws in `cell`: the column's finite values against their row,
/// from the first to the last value, filling the cell inside a small margin. `None` without two
/// finite values. Rows are thinned to about one point per pixel of the cell's width.
pub fn sparkline_points(values: &[f64], cell: Rect) -> Option<Vec<Pos2>> {
    let finite: Vec<(usize, f64)> = values.iter().copied().enumerate().filter(|(_, v)| v.is_finite()).collect();
    if finite.len() < 2 {
        return None;
    }
    let (lo, hi) = finite.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), (_, v)| (a.min(*v), b.max(*v)));
    let (first, last) = (finite[0].0 as f64, finite[finite.len() - 1].0 as f64);
    let area = cell.shrink2(vec2(3.0, 3.0));
    let step = (finite.len() as f32 / area.width().max(1.0)).ceil().max(1.0) as usize;
    let x = |r: usize| area.left() + area.width() * ((r as f64 - first) / (last - first).max(1.0)) as f32;
    let y = |v: f64| {
        let t = if hi > lo { (v - lo) / (hi - lo) } else { 0.5 };
        area.bottom() - area.height() * t as f32
    };
    let mut points: Vec<Pos2> = finite.iter().step_by(step).map(|&(r, v)| Pos2::new(x(r), y(v))).collect();
    let end = finite[finite.len() - 1];
    if points.last().is_none_or(|p| p.x < x(end.0)) {
        points.push(Pos2::new(x(end.0), y(end.1)));
    }
    Some(points)
}

/// The name in the grey row of the head: the letter and, in brackets, the kind of data and the
/// number of the data set it belongs to ("A(X1)", "B(Y1)", "C(Y1)", "D(X2)").
pub fn head_name(sheet: &Worksheet, position: usize) -> String {
    argos_core::sheet_print::head_name(sheet, position)
}

// ----- the window --------------------------------------------------------------------------

pub fn show(ui: &mut egui::Ui, doc: &Document, book_id: WindowId, state: &mut BookUi, actions: &mut Vec<Action>) {
    let Some(book) = doc.project().workbook(book_id) else {
        ui.label("This workbook no longer exists.");
        return;
    };
    let sheet_index = book.active_sheet.min(book.sheets.len().saturating_sub(1));
    let Some(sheet) = book.sheets.get(sheet_index) else {
        ui.label("This workbook has no sheets.");
        return;
    };
    state.repair(sheet);
    // Conditional formats: evaluated again only when the document changed (or another sheet shows).
    if sheet.cond_formats.is_empty() {
        state.cond_cache = None;
    } else if !state.cond_cache.as_ref().is_some_and(|c| c.revision == doc.revision() && c.sheet == sheet_index) {
        state.cond_cache = Some(CondCache {
            revision: doc.revision(),
            sheet: sheet_index,
            styles: std::sync::Arc::new(argos_core::condformat::evaluate(sheet, &sheet.cond_formats)),
        });
    }

    // Cell formats: the per-column index is rebuilt only when the document changed.
    if sheet.cell_formats.is_empty() && sheet.font_defaults.is_empty() && !sheet.has_category_colors() {
        state.fmt_cache = None;
    } else if !state.fmt_cache.as_ref().is_some_and(|c| c.revision == doc.revision() && c.sheet == sheet_index) {
        state.fmt_cache = Some(FormatCache {
            revision: doc.revision(),
            sheet: sheet_index,
            index: std::sync::Arc::new(sheet.format_index()),
        });
    }

    // Page Break Preview Lines (T185): the breaks of the print layout, on the project's page setup.
    if !sheet.view.page_breaks {
        state.break_cache = None;
    } else if !state.break_cache.as_ref().is_some_and(|c| c.revision == doc.revision() && c.sheet == sheet_index) {
        let breaks = argos_plot::sheet_page_breaks(sheet, &doc.project().page_setup).unwrap_or_default();
        state.break_cache =
            Some(BreakCache { revision: doc.revision(), sheet: sheet_index, breaks: std::sync::Arc::new(breaks) });
    }

    // The strip of sheet tabs along the bottom edge, the grid above it.
    let full = ui.max_rect();
    let tab_strip = Rect::from_min_max(Pos2::new(full.left(), full.bottom() - TAB_BAR_HEIGHT), full.max);
    let body = Rect::from_min_max(full.min, Pos2::new(full.right(), tab_strip.top()));
    let fit_to_window = sheet.view.fit_sheet_to_window && sheet.graph_sheet.is_none() && sheet.notes_text.is_none();
    let row_header_width = row_header_width(sheet);
    let fitting_width = if fit_to_window {
        let visible = sheet.columns.iter().filter(|column| !column.hidden).count();
        (visible > 0).then_some((body.width() - row_header_width).max(0.0) / visible.max(1) as f32)
    } else {
        None
    };
    let fits_width = fit_to_window && fitting_width.is_none_or(|width| width >= 1.0);
    ui.painter().rect_filled(tab_strip, 0.0, HEADER_GREY);
    ui.scope_builder(UiBuilder::new().max_rect(tab_strip), |ui| {
        sheet_tabs(ui, book, sheet_index, book_id, state, actions, !fits_width);
    });

    // The report of a one-way or two-way ANOVA (T520) or a two-sample or paired t-test offers its multiple comparisons
    // plot (T64), that of a one-sample t-test its significance plot (T519).
    if doc.project().can_comparison_plot(book_id, sheet_index) {
        let title = doc.project().comparison_plot_title(book_id, sheet_index);
        ui.scope_builder(UiBuilder::new().max_rect(tab_strip), |ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                if ui.small_push_button(format!("{title}...")).clicked() {
                    actions.push(Action::ComparisonPlot { book: book_id, sheet: Some(sheet_index) });
                }
            });
        });
    }

    // Graphs in cells (T194): their pictures are drawn again when what they show changed (T827).
    for cg in &sheet.cell_graphs {
        // A deleted graph shows nothing in its cell (T827); Undo brings it back and it is drawn again.
        if doc.project().graph(cg.graph).is_none() {
            state.cell_graph_pictures.remove(&cg.graph);
            continue;
        }
        let fresh = state.cell_graph_pictures.get_mut(&cg.graph).is_some_and(|(rev, from, _)| from.current(rev, doc));
        if fresh {
            continue;
        }
        let Some(gr) = doc.project().graph(cg.graph) else { continue };
        let ppp = 240.0 / gr.page.width_pt.max(1.0);
        if let Ok(r) = argos_plot::render_raster(doc.project(), cg.graph, ppp) {
            let image = egui::ColorImage::from_rgba_unmultiplied([r.width as usize, r.height as usize], &r.rgba);
            let tex = ui.ctx().load_texture(format!("cell_graph_{}", cg.graph.0), image, egui::TextureOptions::LINEAR);
            let from = DrawnFrom::graph(doc.project(), cg.graph);
            state.cell_graph_pictures.insert(cg.graph, (doc.revision(), from, tex));
        }
    }

    state.first_visible_column = sheet.columns.iter().find(|c| !c.hidden).map(|c| c.id);
    state.on_screen = (sheet_index, Default::default(), Default::default());

    // Pictures in cells (T202): decoded once per picture.
    for ci in &sheet.cell_images {
        let key = std::sync::Arc::as_ptr(&ci.png) as usize;
        if state.cell_image_pictures.get(&(ci.column, ci.row)).is_some_and(|(k, _)| *k == key) {
            continue;
        }
        if let Ok(img) = image::load_from_memory_with_format(&ci.png, image::ImageFormat::Png) {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let image = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            let name = format!("cell_image_{}_{}", ci.column.0, ci.row);
            let tex = ui.ctx().load_texture(name, image, egui::TextureOptions::LINEAR);
            state.cell_image_pictures.insert((ci.column, ci.row), (key, tex));
        }
    }

    // A graph sheet (T190): the graph, as its window shows it, in place of the grid.
    if let Some(graph) = sheet.graph_sheet {
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            if doc.project().graph(graph).is_some() {
                crate::graph_view::show(ui, doc, graph, state.graph_sheets.entry(graph).or_default(), actions);
            } else {
                ui.centered_and_justified(|ui| ui.weak("The graph this sheet showed was deleted."));
            }
        });
        return;
    }

    // A Notes sheet (T188): a text box in place of the grid.
    if let Some(text) = &sheet.notes_text {
        ui.scope_builder(UiBuilder::new().max_rect(body), |ui| {
            notes_sheet_body(ui, text, book_id, sheet_index, state, actions);
        });
        return;
    }

    let mut body = body;
    // Origin 2016 reserves 1.5 grid points per gap point, independently of the Standard font.
    let gap = (1.5 * f32::from(sheet.view.header_measurements.top_gap_pt)).round().min((body.height() - 1.0).max(0.0));
    if gap > 0.0 {
        let blank = Rect::from_min_size(body.min, vec2(body.width(), gap));
        ui.painter().rect_filled(blank, 0.0, Color32::WHITE);
        body.min.y = blank.bottom();
    }

    let scale = sheet.font_defaults.size_scale();
    let scale_changed = state.standard_scale.replace(scale) != Some(scale);
    let bulk_width = sheet.view.cell_measurements.column_width;
    let bulk_width_changed = state.bulk_column_width != bulk_width;
    state.bulk_column_width = bulk_width;
    let desired_width = fitting_width.map(|width| width.max(1.0));
    let fitted_width = FittedCells::new(None, desired_width).column_width().or(sheet.view.fitted_cells.column_width());
    let fit_changed = state.fit_to_window != fit_to_window || state.fitted_column_width != fitted_width;
    state.fit_to_window = fit_to_window;
    state.fitted_column_width = fitted_width;
    if bulk_width_changed || fit_changed {
        for column in &sheet.columns {
            state.col_px.remove(&column.id);
            state.frozen_widths.remove(&column.id);
        }
    }
    let rows = shown_rows(sheet);
    // With an active filter the grid shows only the rows that pass, with their own numbers.
    let shown: Option<Vec<usize>> = sheet.shown_rows(rows);
    let rows_drawn = shown.as_ref().map_or(rows, Vec::len);
    let label_rows = label_rows(sheet);
    let font_count = ui.ctx().fonts(|f| f.definitions().font_data.len());
    // Only a sheet with a label row that wraps needs the widths of its columns (T753).
    let wrap_widths = if label_wrap_in_use(sheet) {
        let index = state.fmt_cache.as_ref().map(|c| c.index.clone());
        let index = index.unwrap_or_else(|| std::sync::Arc::new(sheet.format_index()));
        label_wrap_widths(state, sheet, &index, &label_rows)
    } else {
        Vec::new()
    };
    if !state.layout_cache.as_ref().is_some_and(|c| {
        c.revision == doc.revision()
            && c.generation == doc.generation()
            && c.sheet == sheet_index
            && c.fonts == font_count
            && c.wrap_widths == wrap_widths
    }) {
        let index = state
            .fmt_cache
            .as_ref()
            .map(|c| c.index.clone())
            .unwrap_or_else(|| std::sync::Arc::new(sheet.format_index()));
        let widths = |c: &Column| column_px(state, c);
        let value = std::sync::Arc::new(crate::worksheet_layout::Layout::new(
            ui.ctx(),
            sheet,
            &index,
            &label_rows,
            shown.as_deref(),
            &widths,
        ));
        state.layout_cache = Some(LayoutCache {
            revision: doc.revision(),
            generation: doc.generation(),
            sheet: sheet_index,
            fonts: font_count,
            wrap_widths,
            value,
        });
    }
    let layout = state.layout_cache.as_ref().expect("worksheet layout").value.clone();
    let header_height = layout.head_height();
    let body_height = (body.height() - header_height).max(0.0);
    // Automatic capacity uses the nominal geometry, even when Fit last made the rows smaller.
    let full_rows = layout.rows.row_at(f64::from(body_height));
    let minimum_rows =
        full_rows.saturating_add(usize::from(layout.rows.offset(full_rows) < f64::from(body_height))).max(1);
    state.row_viewport = Some(RowViewport { generation: doc.generation(), sheet: sheet_index, minimum_rows });

    let fitting_height = body_height / rows_drawn.max(1) as f32;
    let fits_height = fit_to_window && (rows_drawn == 0 || fitting_height >= 1.0);
    let desired_height = (fit_to_window && rows_drawn > 0).then_some(fitting_height.max(1.0));
    let fitted = FittedCells::new(
        desired_height.or(sheet.view.fitted_cells.row_height()),
        desired_width.or(sheet.view.fitted_cells.column_width()),
    );
    let persist_fit = fit_to_window
        && (fitted != sheet.view.fitted_cells
            || desired_width.is_some() && sheet.columns.iter().any(|column| !column.hidden && column.width.is_some()));
    if sheet.view.automatic_rows() && minimum_rows > rows || persist_fit {
        actions.push(Action::UpdateWorksheetViewport {
            book: book_id,
            sheet: sheet_index,
            minimum_rows,
            fitted: persist_fit.then_some(fitted),
        });
    }
    let fitted_row_height = fitted.row_height();
    let fitted_rows = fitted_row_height
        .filter(|_| fit_to_window)
        .map(|height| argos_core::sheet_print::RowHeights::constant(f64::from(height)));
    let row_heights = fitted_rows.as_ref().or(layout.saved_fitted_rows.as_ref()).unwrap_or(&layout.rows);
    if fits_width {
        state.h_offset = 0.0;
    }
    if fits_height {
        state.v_offset = 0.0;
        state.v_set = None;
    }

    // Frozen panes: the first displayed rows go under the head, the first visible columns sit in
    // an overlay over the table, whose own cells for them stay empty placeholders of the same width.
    let data_shown = shown.as_ref().map_or(sheet.row_count(), |s| s.iter().filter(|r| **r < sheet.row_count()).count());
    let (mut nf_rows, frozen_positions) =
        frozen_split(sheet, data_shown, body.size(), header_height, fitted_row_height, &|c| column_px(state, c));
    while nf_rows > 0 && header_height + row_heights.offset(nf_rows + 3) as f32 > body.height() {
        nf_rows -= 1;
    }
    let frozen_px: Vec<f32> = frozen_positions.iter().map(|p| column_px(state, &sheet.columns[*p])).collect();
    let frozen_w = if frozen_positions.is_empty() { 0.0 } else { row_header_width + frozen_px.iter().sum::<f32>() };
    let header_total = header_height + row_heights.offset(nf_rows) as f32;
    let frozen_rows: Vec<usize> = (0..nf_rows).map(|i| shown.as_ref().map_or(i, |s| s[i])).collect();
    state.frozen_cols = frozen_positions.iter().map(|p| sheet.columns[*p].id).collect();
    state.frozen_rows = frozen_rows.clone();
    state.frozen_w = frozen_w;
    state.frozen_max_w = frozen_cap(body.width());
    state.frozen_clip_x = body.left() + frozen_w;
    state.run_on.clear();
    state.view_right = body.right().min(ui.clip_rect().right());
    // The primary button was released: a drag over cells is over.
    if !ui.input(|i| i.pointer.primary_down()) {
        state.dragging = false;
        state.head_drag = None;
        state.row_drag = false;
    }
    let edges = row_resize::Rows {
        book: book_id,
        index: sheet_index,
        sheet,
        shown: shown.as_deref(),
        now: row_heights,
        fonts: &layout.font_rows,
        frozen: nf_rows,
        body,
        head: header_height,
    };
    row_resize::step(ui, doc, &edges, state, actions);
    // While dragging, the pointer counts as being in the cell area even when it is outside.
    let cells_area = Rect::from_min_max(
        Pos2::new(body.left() + 1.0, body.top() + header_height + 1.0),
        Pos2::new(body.right() - 1.0, body.bottom() - 1.0),
    );
    let drag_on = state.dragging || state.head_drag.is_some() || state.row_drag;
    state.drag_pointer =
        if drag_on { ui.input(|i| i.pointer.latest_pos()).map(|p| clamp_to(p, cells_area)) } else { None };
    let page_top = row_heights.offset(nf_rows) + f64::from(state.v_offset);
    let page_bottom = page_top + f64::from((body.height() - header_total).max(0.0));
    state.page_rows = row_heights.row_at(page_bottom).saturating_sub(row_heights.row_at(page_top)).max(1);
    // The keyboard belongs to the grid once something in it was clicked: Tab and the arrow keys
    // stay with it instead of moving the focus to other widgets.
    let grid = grid_id(book_id);
    ui.interact(body, grid, Sense::focusable_noninteractive());
    ui.memory_mut(|m| {
        m.set_focus_lock_filter(
            grid,
            egui::EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false },
        )
    });
    state.reveal_rect = None;
    state.reveal_frozen_x = false;
    state.reveal_frozen_y = false;
    state.grid = Some(grid);
    if state.focus_grid && state.editing.is_none() && state.editing_label.is_none() {
        match ui.memory(|m| m.focused()) {
            None => ui.memory_mut(|m| m.request_focus(grid)),
            Some(id) if id != grid => state.focus_grid = false,
            Some(_) => {}
        }
    }

    state.editor_drawn = false;
    // The first column that scrolls and is in the window, known once the heads are drawn.
    let mut first_in_view: Option<usize> = None;
    // Where the table drew the rows of the body this frame (row number, top y), for the overlay.
    let mut drawn_rows: Vec<(usize, f32, f32)> = Vec::new();
    let output = ui
        .scope_builder(UiBuilder::new().max_rect(body), |ui| {
            if gap > 0.0 || fit_to_window {
                ui.set_clip_rect(ui.clip_rect().intersect(body));
            }
            egui::ScrollArea::horizontal()
                .auto_shrink([false, false])
                .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                .horizontal_scroll_offset(state.h_offset)
                .show(ui, |ui| {
                    // Cells touch each other so the grid lines join up.
                    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
                    let mut table = TableBuilder::new(ui)
                        .striped(false)
                        .resizable(!fit_to_window)
                        .cell_layout(Layout::left_to_right(Align::Center))
                        .column(TableColumn::exact(row_header_width).clip(true))
                        .min_scrolled_height(0.0);
                    if fit_to_window {
                        // Keep the fitted table inside the workbook during egui's sizing pass.
                        table = table.max_scroll_height((body.height() - header_total).max(0.0));
                    }
                    if fits_height {
                        table = table
                            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                            .vertical_scroll_offset(0.0);
                    }
                    for (position, column) in sheet.columns.iter().enumerate().filter(|(_, c)| !c.hidden) {
                        table = match column.width {
                            _ if fit_to_window => table.column(TableColumn::exact(column_px(state, column)).clip(true)),
                            _ if frozen_positions.contains(&position) => {
                                table.column(TableColumn::exact(column_px(state, column)))
                            }
                            Some(_) => table.column(TableColumn::exact(column_px(state, column)).clip(true)),
                            None => table.column(
                                TableColumn::initial(column_px(state, column))
                                    .at_least(state.minimum_drag_width())
                                    .clip(true),
                            ),
                        };
                    }
                    // The add-column target collapses while the data columns fill the viewport.
                    table = table.column(if fit_to_window {
                        TableColumn::exact(0.0)
                    } else {
                        TableColumn::remainder().at_least(40.0)
                    });
                    if scale_changed || bulk_width_changed || fit_changed {
                        table.reset();
                    }
                    if state.reveal > 0
                        && let Some(row) = state.reveal_target().map(|c| c.1)
                    {
                        let at = shown.as_ref().map_or(Some(row), |s| s.iter().position(|r| *r == row));
                        // A frozen row is always in view: only the rows below them scroll.
                        if let Some(at) = at
                            && at >= nf_rows
                        {
                            let top = (row_heights.offset(at) - row_heights.offset(nf_rows)) as f32;
                            let bottom = top + row_heights.height(at) as f32;
                            let view = (body.height() - header_total).max(1.0);
                            let offset = if top < state.v_offset {
                                top
                            } else if bottom > state.v_offset + view {
                                // The top of a row higher than the view stays in view.
                                (bottom - view).min(top)
                            } else {
                                state.v_offset
                            };
                            table = table.vertical_scroll_offset(offset.max(0.0));
                        }
                    }
                    if let Some(y) = state.v_set.take() {
                        table = table.vertical_scroll_offset(y);
                    }

                    table
                        .header(header_total, |mut header| {
                            header.col(|ui| {
                                // With frozen columns the row header is drawn by the overlay.
                                if frozen_w > 0.0 || row_header_width == 0.0 {
                                    return;
                                }
                                corner_and_titles(ui, sheet, &label_rows, book_id, state, actions);
                                let rect = ui.max_rect();
                                let band_top = rect.top() + header_height;
                                for (i, r) in frozen_rows.iter().enumerate() {
                                    let cell = Rect::from_min_size(
                                        Pos2::new(rect.left(), band_top + row_heights.offset(i) as f32),
                                        vec2(rect.width(), row_heights.height(i) as f32),
                                    );
                                    cell_scope(ui, cell, ("frozen_rowhead", *r), |ui| {
                                        row_header_cell(ui, sheet, *r, false, book_id, state, actions)
                                    });
                                }
                            });
                            for (position, column) in sheet.columns.iter().enumerate().filter(|(_, c)| !c.hidden) {
                                header.col(|ui| {
                                    if frozen_positions.contains(&position) {
                                        return;
                                    }
                                    let side = side_of_view(ui);
                                    if side == Side::In {
                                        first_in_view = first_in_view.or(Some(position));
                                    }
                                    if side == Side::In || head_needed(state, column) {
                                        column_head(
                                            ui,
                                            sheet,
                                            position,
                                            column,
                                            &label_rows,
                                            false,
                                            book_id,
                                            state,
                                            actions,
                                        );
                                    } else {
                                        note_column_width(ui, state, column);
                                    }
                                    let rect = ui.max_rect();
                                    let band_top = rect.top() + header_height;
                                    for (i, r) in frozen_rows.iter().enumerate() {
                                        // The first column in the window is not known yet: any text left of it may
                                        // run on into the window.
                                        let first = (side == Side::Left).then_some(position + 1);
                                        if side != Side::In
                                            && !needed_cells(state, sheet, *r, first).contains(&Some(position))
                                        {
                                            continue;
                                        }
                                        let cell = Rect::from_min_size(
                                            Pos2::new(rect.left(), band_top + row_heights.offset(i) as f32),
                                            vec2(rect.width(), row_heights.height(i) as f32),
                                        );
                                        cell_scope(ui, cell, ("frozen_row", column.id.0, *r), |ui| {
                                            body_cell(ui, sheet, position, column, *r, false, book_id, state, actions)
                                        });
                                    }
                                });
                            }
                            header.col(|ui| {
                                let height = layout.column_header_height();
                                if fit_to_window || height == 0.0 {
                                    return;
                                }
                                let rect = ui.max_rect();
                                let top = Rect::from_min_size(rect.min, vec2(rect.width(), height));
                                ui.painter().rect_filled(top, 0.0, HEADER_GREY);
                                let response = ui
                                    .interact(top, ui.id().with("add_column"), Sense::CLICK)
                                    .on_hover_text("Add a column");
                                ui.painter().with_clip_rect(top).text(
                                    top.center(),
                                    egui::Align2::CENTER_CENTER,
                                    "+",
                                    egui::FontId::proportional(13.0),
                                    TEXT,
                                );
                                if response.clicked() {
                                    actions.push(Action::AddColumn(book_id));
                                }
                            });
                        })
                        .body(|body| {
                            worksheet_rows(body, row_heights, nf_rows, rows_drawn, |i, mut row| {
                                let r = shown.as_ref().map_or(i, |s| s[i]);
                                if frozen_w > 0.0 {
                                    // The cell's own rect (an empty cell's used rect sits at its middle).
                                    let mut top = 0.0;
                                    row.col(|ui| top = ui.max_rect().top());
                                    drawn_rows.push((r, top, row_heights.height(i) as f32));
                                } else {
                                    row.col(|ui| {
                                        if row_header_width > 0.0 {
                                            row_header_cell(ui, sheet, r, false, book_id, state, actions);
                                        }
                                    });
                                }
                                // Cells outside the window are only laid out where something depends on them.
                                let needed = needed_cells(state, sheet, r, first_in_view);
                                for (position, column) in sheet.columns.iter().enumerate().filter(|(_, c)| !c.hidden) {
                                    let mut side = Side::In;
                                    row.col(|ui| {
                                        side = side_of_view(ui);
                                        if !frozen_positions.contains(&position)
                                            && (side == Side::In || needed.contains(&Some(position)))
                                        {
                                            body_cell(ui, sheet, position, column, r, false, book_id, state, actions);
                                        }
                                    });
                                    // The table needs no placeholders behind the last cell of a row.
                                    if side == Side::Right && needed.iter().flatten().all(|p| *p <= position) {
                                        return;
                                    }
                                }
                                row.col(|_ui| {});
                            });
                        })
                })
        })
        .inner;
    state.h_offset = output.state.offset.x;
    state.v_offset = output.inner.state.offset.y;
    if frozen_w > 0.0 {
        let layout = FrozenView {
            positions: &frozen_positions,
            widths: &frozen_px,
            rows: &frozen_rows,
            heights: row_heights,
            header_height,
            header_total,
            row_header_width,
            width: frozen_w,
        };
        frozen_overlay(ui, output.inner_rect, &layout, &drawn_rows, sheet, &label_rows, book_id, state, actions);
    }
    if nf_rows > 0 || frozen_w > 0.0 {
        frozen_dividers(ui, output.inner_rect, frozen_w, if nf_rows > 0 { Some(header_total) } else { None });
    }
    unseen_editor(ui, body, state, sheet, book_id, actions);
    let scroll_end = (output.inner.content_size.y - output.inner.inner_rect.height()).max(0.0);
    row_resize::finish(ui, &edges, scroll_end, state, actions);
    // The wheel over the head and the frozen rows scrolls the body (only the sideways part of it
    // belongs to the horizontal area that holds the head).
    if nf_rows > 0 && !fits_height {
        let band = Rect::from_min_size(output.inner_rect.min, vec2(output.inner_rect.width(), header_total));
        let over = ui.input(|i| i.pointer.hover_pos()).is_some_and(|p| band.contains(p));
        let dy = ui.input(|i| i.smooth_scroll_delta.y);
        if over && dy != 0.0 {
            state.v_set = Some((state.v_offset - dy).max(0.0));
            ui.ctx().input_mut(|i| i.smooth_scroll_delta.y = 0.0);
            ui.ctx().request_repaint();
        }
    }
    // Dragging a selection past the edge of the view scrolls the view that way. The frozen
    // panes do not scroll: the edge is where the scrolling cells start.
    if drag_on && let Some(p) = ui.input(|i| i.pointer.latest_pos()) {
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        let scroll_area = Rect::from_min_max(
            Pos2::new(cells_area.left() + frozen_w, cells_area.top() + row_heights.offset(nf_rows) as f32),
            cells_area.max,
        );
        let (mut dx, mut dy) = edge_scroll(p, scroll_area, dt);
        // A drag that began in a frozen column (row) and has not left it scrolls no further.
        let (anchor_column, anchor_row) = drag_anchor(state, sheet);
        if fits_width || p.x < scroll_area.left() && anchor_column.is_some_and(|c| state.frozen_cols.contains(&c)) {
            dx = 0.0;
        }
        if fits_height || p.y < scroll_area.top() && anchor_row.is_some_and(|r| state.frozen_rows.contains(&r)) {
            dy = 0.0;
        }
        if dx != 0.0 && !state.row_drag {
            let max = (output.content_size.x - output.inner_rect.width()).max(0.0);
            state.h_offset = (state.h_offset + dx).clamp(0.0, max);
        }
        if dy != 0.0 && state.head_drag.is_none() {
            state.v_set = Some((state.v_offset + dy).max(0.0));
        }
        if dx != 0.0 || dy != 0.0 {
            ui.ctx().request_repaint();
        }
    }
    if state.reveal > 0 {
        state.reveal -= 1;
        if let Some(cell) = state.reveal_rect {
            // Bring the cell into the horizontal view (right of the frozen columns); the table
            // scrolls to the row itself. A frozen cell never scrolls along its frozen axis.
            let view = output.inner_rect;
            let left = view.left() + frozen_w;
            if !fits_width && !state.reveal_frozen_x {
                if cell.left() < left - 0.5 {
                    state.h_offset = (state.h_offset - (left - cell.left())).max(0.0);
                } else if cell.right() > view.right() {
                    let distance = cell.right() - view.right();
                    let step = if state.navigation_target.is_some() { distance } else { distance.min(view.width()) };
                    state.h_offset += step;
                }
            }
            let x_ok = state.reveal_frozen_x || (cell.left() >= left - 0.5 && cell.right() <= view.right() + 0.5);
            let y_ok = state.reveal_frozen_y
                || (cell.top() >= view.top() + header_total - 0.5 && cell.bottom() <= view.bottom() + 0.5);
            if x_ok && y_ok {
                state.reveal = 0;
            }
        }
        ui.ctx().request_repaint();
    }
    if state.reveal == 0 {
        state.navigation_target = None;
    }
    state.h_content = output.content_size.x;
    state.h_view = output.inner_rect.width();
}

/// Runs the open editor of a cell whose row is not drawn (the wheel or a higher row above took it out of view),
/// where nothing of it shows. Without that it would lose the keyboard unnoticed, and nothing would store its text.
/// Typing brings the cell back into view.
fn unseen_editor(
    ui: &mut egui::Ui,
    body: Rect,
    state: &mut BookUi,
    sheet: &Worksheet,
    book_id: WindowId,
    actions: &mut Vec<Action>,
) {
    // A new editor takes the keyboard when its cell is first drawn.
    if state.editor_drawn || state.focus_editor {
        return;
    }
    let Some((column, row, before)) = state.editing.clone() else { return };
    let mut unseen = ui.new_child(UiBuilder::new().max_rect(body).id_salt("unseen_editor"));
    unseen.set_clip_rect(Rect::NOTHING);
    edit_cell(&mut unseen, state, sheet, book_id, actions);
    if state.editing.as_ref().is_some_and(|(.., text)| *text != before) {
        // The edited cell, not the selection: rows or columns selected since have no cell to go to.
        state.navigation_target = sheet.column_index(column).map(|c| (c, row));
        state.reveal = 4;
        // A rectangle of another cell drawn in this frame is not the one to go to.
        state.reveal_rect = None;
    }
}

/// TableBody's heterogeneous iterator walks every data row each frame. Compact geometry lets
/// us skip directly to the visible interval and use only two empty buffer rows.
fn worksheet_rows<'a>(
    mut body: egui_extras::TableBody<'a>,
    heights: &argos_core::sheet_print::RowHeights,
    first: usize,
    end: usize,
    mut draw: impl FnMut(usize, egui_extras::TableRow<'_, '_>),
) {
    if let Some(height) = heights.uniform_height() {
        body.rows(height as f32, end - first, |row| draw(first + row.index(), row));
        return;
    }
    let view = body.max_rect();
    let mut origin = view.top();
    body.row(0.0, |mut row| {
        row.col(|ui| origin = ui.max_rect().top());
    });
    let base = heights.offset(first);
    let offset = f64::from(view.top() - origin).max(0.0);
    let start = heights.row_at(base + offset).clamp(first, end);
    let stop = heights.row_at(base + offset + f64::from(view.height())).saturating_add(2).min(end);
    let before = heights.offset(start) - base;
    if before > 0.0 {
        body.row(before as f32, |mut row| {
            row.col(|_| {});
        });
    }
    for i in start..stop {
        body.row(heights.height(i) as f32, |row| draw(i, row));
    }
    let after = heights.offset(end) - heights.offset(stop);
    if after > 0.0 {
        body.row(after as f32, |mut row| {
            row.col(|_| {});
        });
    }
}

/// What a drag in progress started on: the column and the row of its anchor, where it has one.
fn drag_anchor(state: &BookUi, sheet: &Worksheet) -> (Option<ColumnId>, Option<usize>) {
    if let Some(d) = &state.head_drag {
        return (sheet.columns.get(d.anchor).map(|c| c.id), None);
    }
    match &state.sel {
        Sel::Rows { anchor, .. } if state.row_drag => (None, Some(*anchor)),
        Sel::Cells { anchor, .. } if state.dragging => (sheet.columns.get(anchor.0).map(|c| c.id), Some(anchor.1)),
        _ => (None, None),
    }
}

/// The frozen panes of one frame: the frozen column positions with their widths, the frozen rows,
/// and the heights of the head without and with the frozen rows.
struct FrozenView<'a> {
    positions: &'a [usize],
    widths: &'a [f32],
    rows: &'a [usize],
    heights: &'a argos_core::sheet_print::RowHeights,
    header_height: f32,
    header_total: f32,
    row_header_width: f32,
    /// Width of the row header and the frozen columns together.
    width: f32,
}

/// The frozen columns, drawn over the table after it (so they are on top for drawing and for the
/// pointer): the head with the row header, the frozen rows, and the frozen columns of each body
/// row the table drew. The table keeps empty placeholders under them, so the scrolling columns
/// pass beneath.
#[allow(clippy::too_many_arguments)]
fn frozen_overlay(
    ui: &mut egui::Ui,
    inner: Rect,
    fv: &FrozenView,
    body_rows: &[(usize, f32, f32)],
    sheet: &Worksheet,
    label_rows: &[LabelRow],
    book_id: WindowId,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) {
    let area = Rect::from_min_size(inner.min, vec2(fv.width, inner.height()));
    ui.scope_builder(UiBuilder::new().max_rect(area).id_salt("frozen_overlay"), |ui| {
        ui.set_clip_rect(ui.clip_rect().intersect(area));
        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
        let (left, top) = (inner.left(), inner.top());
        let band_top = top + fv.header_height;
        // The corner with the titles of the label rows, and the numbers of the frozen rows.
        if fv.row_header_width > 0.0 {
            let corner = Rect::from_min_size(Pos2::new(left, top), vec2(fv.row_header_width, fv.header_total));
            cell_scope(ui, corner, "frozen_corner", |ui| {
                corner_and_titles(ui, sheet, label_rows, book_id, state, actions)
            });
            for (i, r) in fv.rows.iter().enumerate() {
                let cell = Rect::from_min_size(
                    Pos2::new(left, band_top + fv.heights.offset(i) as f32),
                    vec2(fv.row_header_width, fv.heights.height(i) as f32),
                );
                cell_scope(ui, cell, ("frozen_rowhead", *r), |ui| {
                    row_header_cell(ui, sheet, *r, true, book_id, state, actions)
                });
            }
        }
        // The heads and the frozen rows of each frozen column.
        let mut x = left + fv.row_header_width;
        for (&position, &w) in fv.positions.iter().zip(fv.widths) {
            let column = &sheet.columns[position];
            let head = Rect::from_min_size(Pos2::new(x, top), vec2(w, fv.header_total));
            cell_scope(ui, head, ("frozen_head", column.id.0), |ui| {
                column_head(ui, sheet, position, column, label_rows, true, book_id, state, actions)
            });
            for (i, r) in fv.rows.iter().enumerate() {
                let cell = Rect::from_min_size(
                    Pos2::new(x, band_top + fv.heights.offset(i) as f32),
                    vec2(w, fv.heights.height(i) as f32),
                );
                cell_scope(ui, cell, ("frozen_cell", column.id.0, *r), |ui| {
                    body_cell(ui, sheet, position, column, *r, true, book_id, state, actions)
                });
            }
            x += w;
        }
        // The frozen columns of the body rows, clipped below the head.
        let below = Rect::from_min_max(Pos2::new(left, top + fv.header_total), inner.right_bottom());
        ui.scope_builder(UiBuilder::new().id_salt("frozen_body"), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(below));
            for &(r, y, height) in body_rows {
                if y + height < below.top() || y > below.bottom() {
                    continue;
                }
                if fv.row_header_width > 0.0 {
                    let cell = Rect::from_min_size(Pos2::new(left, y), vec2(fv.row_header_width, height));
                    cell_scope(ui, cell, ("frozen_rowhead", r), |ui| {
                        row_header_cell(ui, sheet, r, true, book_id, state, actions)
                    });
                }
                let mut x = left + fv.row_header_width;
                for (&position, &w) in fv.positions.iter().zip(fv.widths) {
                    let column = &sheet.columns[position];
                    let cell = Rect::from_min_size(Pos2::new(x, y), vec2(w, height));
                    cell_scope(ui, cell, ("frozen_cell", column.id.0, r), |ui| {
                        body_cell(ui, sheet, position, column, r, true, book_id, state, actions)
                    });
                    x += w;
                }
            }
        });
    });
}

/// The lines between the frozen panes and the cells that scroll: right of the frozen columns,
/// and under the frozen rows (`rows_bottom` is the height of the head with them).
fn frozen_dividers(ui: &egui::Ui, inner: Rect, width: f32, rows_bottom: Option<f32>) {
    let painter = ui.painter_at(inner);
    let stroke = Stroke::new(FREEZE_LINE, FREEZE_LINE_COLOR);
    if width > 0.0 {
        painter.vline(inner.left() + width - FREEZE_LINE / 2.0, inner.y_range(), stroke);
    }
    if let Some(bottom) = rows_bottom {
        painter.hline(inner.x_range(), inner.top() + bottom - FREEZE_LINE / 2.0, stroke);
    }
}

/// The pointer pulled into a rectangle.
fn clamp_to(p: Pos2, area: Rect) -> Pos2 {
    Pos2::new(p.x.clamp(area.left(), area.right()), p.y.clamp(area.top(), area.bottom()))
}

/// How far the view scrolls (in points, horizontally and vertically) in a frame of `dt` seconds
/// while a selection is dragged with the pointer at `p`; non-zero only past the edge of `area`,
/// faster the further out.
fn edge_scroll(p: Pos2, area: Rect, dt: f32) -> (f32, f32) {
    let speed = |outside: f32| outside.signum() * (60.0 + outside.abs() * 10.0).min(1500.0) * dt;
    let axis = |v: f32, lo: f32, hi: f32| {
        if v < lo {
            speed(v - lo)
        } else if v > hi {
            speed(v - hi)
        } else {
            0.0
        }
    };
    (axis(p.x, area.left(), area.right()), axis(p.y, area.top(), area.bottom()))
}

/// The next cell inside a block when Enter (`dy` = 1), Tab (`dx` = 1) or their Shift versions
/// (-1) are pressed: down the column and on at the top of the next column of the block (wrapping
/// from the last column to the first), or along the row and on at the start of the next row.
fn block_next(
    cols: (usize, usize),
    rows: (usize, usize),
    cur: (usize, usize),
    dx: isize,
    dy: isize,
    sheet: Option<&Worksheet>,
) -> Option<(usize, usize)> {
    let column_shown = |c: usize| sheet.is_none_or(|s| s.columns.get(c).is_some_and(|c| !c.hidden));
    let row_shown = |r| sheet.is_none_or(|s| s.row_shown(r));
    let (c, r) = cur;
    if dy != 0 {
        let (next_row, wrapped) = cycle_visible(rows, r, dy > 0, &row_shown)?;
        let next_col = if wrapped { cycle_visible(cols, c, dy > 0, &column_shown)?.0 } else { c };
        Some((next_col, next_row))
    } else if dx != 0 {
        let (next_col, wrapped) = cycle_visible(cols, c, dx > 0, &column_shown)?;
        let next_row = if wrapped { cycle_visible(rows, r, dx > 0, &row_shown)?.0 } else { r };
        Some((next_col, next_row))
    } else {
        Some(cur)
    }
}

/// Next visible position along one dimension, plus whether it wrapped to the other edge.
fn cycle_visible(
    (lo, hi): (usize, usize),
    from: usize,
    forward: bool,
    visible: &dyn Fn(usize) -> bool,
) -> Option<(usize, bool)> {
    if forward {
        (if from < hi { (from + 1..=hi).find(|i| visible(*i)) } else { None })
            .map(|i| (i, false))
            .or_else(|| (lo..=from).find(|i| visible(*i)).map(|i| (i, true)))
    } else {
        (if from > lo { (lo..from).rev().find(|i| visible(*i)) } else { None })
            .map(|i| (i, false))
            .or_else(|| (from..=hi).rev().find(|i| visible(*i)).map(|i| (i, true)))
    }
}

impl BookUi {
    /// With a block of several cells selected and `from` inside it: moves the active cell as
    /// Enter and Tab do in Origin, keeping the block selected. Returns false when the selection
    /// is not such a block.
    fn step_in_block(&mut self, from: (usize, usize), dx: isize, dy: isize, sheet: &Worksheet) -> bool {
        let Sel::Cells { anchor, end } = self.sel else { return false };
        let (c0, c1) = (anchor.0.min(end.0), anchor.0.max(end.0));
        let (r0, r1) = (anchor.1.min(end.1), anchor.1.max(end.1));
        if anchor == end || !(c0..=c1).contains(&from.0) || !(r0..=r1).contains(&from.1) {
            return false;
        }
        let Some(next) = block_next((c0, c1), (r0, r1), from, dx, dy, Some(sheet)) else {
            return false;
        };
        self.active = Some(next);
        self.reveal = 4;
        self.focus_grid = true;
        true
    }
}

// ----- sheet tabs and the horizontal scroll bar --------------------------------------------

/// What a dragged sheet tab carries (T306).
#[derive(Clone, Copy, Debug, PartialEq)]
struct TabDrag {
    book: WindowId,
    sheet: usize,
}

fn sheet_tabs(
    ui: &mut egui::Ui,
    book: &argos_core::Workbook,
    active: usize,
    book_id: WindowId,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
    show_scroll_bar: bool,
) {
    ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
    let bar = ui.max_rect();
    ui.horizontal(|ui| {
        // Two small arrows step to the previous and the next sheet.
        for (forward, label) in [(false, "Previous sheet"), (true, "Next sheet")] {
            let (rect, response) = ui.allocate_exact_size(vec2(16.0, TAB_BAR_HEIGHT), Sense::CLICK);
            let enabled = if forward { active + 1 < book.sheets.len() } else { active > 0 };
            let color = if enabled { TEXT } else { Color32::from_gray(150) };
            let c = rect.center();
            let s = 3.5;
            let tri = if forward {
                vec![c + vec2(-s * 0.6, -s), c + vec2(-s * 0.6, s), c + vec2(s, 0.0)]
            } else {
                vec![c + vec2(s * 0.6, -s), c + vec2(s * 0.6, s), c + vec2(-s, 0.0)]
            };
            if response.hovered() && enabled {
                ui.painter().rect_filled(rect.shrink(1.0), 0.0, Color32::from_rgb(229, 241, 251));
            }
            ui.painter().add(Shape::convex_polygon(tri, color, Stroke::NONE));
            if response.on_hover_text(label).clicked() && enabled {
                let target = if forward { active + 1 } else { active - 1 };
                actions.push(Action::SelectSheet { book: book_id, sheet: target });
            }
        }
        for (i, sheet) in book.sheets.iter().enumerate() {
            let is_active = i == active;
            let backdrop = ui.painter().add(Shape::Noop);
            // Sheet Name to Show (T90): the short name, the long name or the long name if there is one.
            let shown = sheet.tab_text();
            // Long Name on a sheet without one shows an empty tab, as Origin's (T90); a few spaces keep it clickable.
            let painted = if shown.is_empty() { "    " } else { shown };
            let text = if is_active { RichText::new(painted).strong() } else { RichText::new(painted) };
            ui.add_space(8.0);
            // T306: a tab can be dragged onto another tab to move its sheet there.
            let response = ui.add(egui::Label::new(text).sense(Sense::click_and_drag()));
            response.dnd_set_drag_payload(TabDrag { book: book_id, sheet: i });
            if let Some(from) = response.dnd_release_payload::<TabDrag>()
                && from.book == book_id
                && from.sheet != i
            {
                actions.push(Action::MoveSheet { book: book_id, from: from.sheet, to: i });
            }
            ui.add_space(12.0);
            // For screen readers (and tests): a tab is a selectable item with the sheet's name (the short name for
            // an empty tab).
            let spoken = if shown.is_empty() { sheet.name.as_str() } else { shown };
            response.widget_info(|| {
                egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, true, is_active, spoken.to_string())
            });
            let rect = Rect::from_min_max(
                Pos2::new(response.rect.left() - 8.0, bar.top()),
                Pos2::new(response.rect.right() + 12.0, bar.bottom()),
            );
            // A tab with a slanted right edge, white when it is the active one.
            let slant = 6.0;
            let outline = vec![
                rect.left_top(),
                rect.right_top(),
                Pos2::new(rect.right() - slant, rect.bottom()),
                rect.left_bottom(),
            ];
            let fill = if is_active { Color32::WHITE } else { HEADER_GREY };
            ui.painter().set(backdrop, Shape::convex_polygon(outline, fill, Stroke::new(1.0_f32, LINE_HEADER)));
            if response.clicked() && !is_active {
                actions.push(Action::SelectSheet { book: book_id, sheet: i });
            }
            if response.double_clicked() {
                actions.push(Action::SelectSheet { book: book_id, sheet: i });
                actions.push(Action::Sheet { book: book_id, op: SheetOp::RenameDialog });
            }
            if response.secondary_clicked() && !is_active {
                actions.push(Action::SelectSheet { book: book_id, sheet: i });
            }
            response.context_menu(|ui| {
                menus::show_context(ui, &menus::sheet_tab_menu(sheet), &book_ctx(book_id, state), actions)
            });
            if !sheet.long_name.is_empty() || !sheet.comments.is_empty() {
                response.on_hover_ui(|ui| {
                    for (label, value) in
                        [("Short Name", &sheet.name), ("Long Name", &sheet.long_name), ("Comments", &sheet.comments)]
                    {
                        if !value.is_empty() {
                            ui.strong(label);
                            ui.label(value);
                        }
                    }
                });
            }
        }
        if show_scroll_bar {
            ui.add_space(6.0);
            h_scroll_bar(ui, state);
        }
    });
}

/// The slim bar right of the sheet tabs that scrolls the grid sideways.
fn h_scroll_bar(ui: &mut egui::Ui, state: &mut BookUi) {
    let width = (ui.available_width() - 6.0).max(0.0);
    let (track, response) = ui.allocate_exact_size(vec2(width, TAB_BAR_HEIGHT), Sense::CLICK | Sense::DRAG);
    let mid = track.center().y;
    let bar = Rect::from_min_max(Pos2::new(track.left(), mid - 4.0), Pos2::new(track.right(), mid + 4.0));
    ui.painter().rect_filled(bar, 0.0, Color32::from_gray(238));
    ui.painter().rect_stroke(bar, 0.0, Stroke::new(1.0_f32, LINE_BODY), egui::StrokeKind::Inside);
    let scrollable = (state.h_content - state.h_view).max(0.0);
    if state.h_content <= 0.0 || bar.width() < 10.0 {
        return;
    }
    let ratio = (state.h_view / state.h_content).clamp(0.05, 1.0);
    let thumb_w = (bar.width() * ratio).max(14.0).min(bar.width());
    let travel = (bar.width() - thumb_w).max(1.0);
    if scrollable > 0.0
        && (response.dragged() || response.clicked())
        && let Some(p) = response.interact_pointer_pos()
    {
        let t = ((p.x - bar.left() - thumb_w / 2.0) / travel).clamp(0.0, 1.0);
        state.h_offset = t * scrollable;
    }
    let t = if scrollable > 0.0 { (state.h_offset / scrollable).clamp(0.0, 1.0) } else { 0.0 };
    let thumb = Rect::from_min_size(Pos2::new(bar.left() + t * travel, bar.top()), vec2(thumb_w, bar.height()));
    ui.painter().rect_filled(thumb, 0.0, Color32::from_gray(190));
    ui.painter().rect_stroke(thumb, 0.0, Stroke::new(1.0_f32, LINE_HEADER), egui::StrokeKind::Inside);
}

// ----- the head -------------------------------------------------------------------------------

/// The top left cell (it selects everything) and, below it, the titles of the label rows.
fn corner_and_titles(
    ui: &mut egui::Ui,
    sheet: &Worksheet,
    label_rows: &[LabelRow],
    book_id: WindowId,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) {
    let rect = ui.max_rect();
    ui.painter().rect_filled(rect, 0.0, HEADER_GREY);
    let line = Stroke::new(1.0_f32, LINE_HEADER);
    let height = column_header_height(state);
    if height > 0.0 {
        let corner = Rect::from_min_size(rect.min, vec2(rect.width(), height));
        if let Some(fill) = sheet.column_header_style().fill.map(header_color) {
            ui.painter().rect_filled(corner, 0.0, fill);
        }
        let response = ui.interact(corner, ui.id().with("corner"), Sense::CLICK);
        if response.clicked() {
            state.select_all(sheet);
            state.focus(ui.ctx());
        }
        response
            .context_menu(|ui| menus::show_context(ui, &menus::corner_menu(sheet), &book_ctx(book_id, state), actions));
    }
    let row_header = sheet.row_header_style();
    for (i, row) in label_rows.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(
                rect.left(),
                rect.top() + state.layout_cache.as_ref().expect("worksheet layout").value.label_top(i),
            ),
            vec2(rect.width(), state.layout_cache.as_ref().expect("worksheet layout").value.labels[i]),
        );
        if let Some(fill) = row_header.fill.map(header_color) {
            ui.painter().rect_filled(cell, 0.0, fill);
        }
        // Row Labels for Column Label Rows off: the titles are left out (T92).
        if sheet.view.row_labels {
            title_text(ui, cell, &row_title(row), &row_header);
        }
        // T310: a user parameter row's title has Rename and Delete.
        if let LabelRow::Param(name) = row {
            let response = ui.interact(cell, ui.id().with(("param_title", name.as_str())), Sense::CLICK);
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::WidgetType::Label, true, format!("Parameter row {name}"))
            });
            response.context_menu(|ui| {
                if ui.button("Rename Parameter Row...").clicked() {
                    actions.push(Action::RenameParamRow { book: book_id, name: name.clone() });
                    ui.close();
                }
                if ui.button("Delete Parameter Row").clicked() {
                    actions.push(Action::DeleteParamRow { book: book_id, name: name.clone() });
                    ui.close();
                }
            });
        }
    }
    for i in 0..=label_rows.len() {
        let y = rect.top() + state.layout_cache.as_ref().expect("worksheet layout").value.label_top(i) - 0.5;
        ui.painter().hline(rect.x_range(), y, line);
    }
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), line);
}

fn column_header_height(state: &BookUi) -> f32 {
    state.layout_cache.as_ref().expect("worksheet layout").value.column_header_height()
}

fn header_color(color: argos_core::Color) -> Color32 {
    Color32::from_rgb(color.r, color.g, color.b)
}

/// Right-aligned text in a label row's caption.
fn title_text(ui: &mut egui::Ui, cell: Rect, text: &str, style: &ResolvedStyle<'_>) {
    let inner = cell.shrink2(vec2((cell.width() / 2.0).min(4.0), 0.0));
    ui.scope_builder(UiBuilder::new().max_rect(inner).layout(Layout::right_to_left(Align::Center)), |ui| {
        header_text(ui, text, style.text_color.map_or(TEXT, header_color), style);
    });
}

#[allow(clippy::too_many_arguments)]
fn column_head(
    ui: &mut egui::Ui,
    sheet: &Worksheet,
    position: usize,
    column: &Column,
    label_rows: &[LabelRow],
    overlay: bool,
    book_id: WindowId,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) {
    let rect = ui.max_rect();
    let frozen = state.frozen_cols.contains(&column.id);
    if !overlay {
        note_column_width(ui, state, column);
    }
    let selected = state.selected.contains(&column.id) && matches!(state.sel, Sel::Columns | Sel::All);
    let line = Stroke::new(1.0_f32, LINE_HEADER);

    let height = column_header_height(state);
    if height > 0.0 {
        let style = sheet.column_header_style();
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), height));
        let head_fill = if selected {
            HEADER_DARK
        } else {
            style.fill.map_or(if frozen { FROZEN_GREY } else { HEADER_GREY }, header_color)
        };
        let text_color = if selected { Color32::WHITE } else { style.text_color.map_or(TEXT, header_color) };
        ui.painter().rect_filled(head, 0.0, head_fill);
        let head_response = ui.interact(head, ui.id().with(("col_header", column.id.0)), Sense::CLICK | Sense::DRAG);
        ui.scope_builder(
            UiBuilder::new().max_rect(head).layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
            |ui| {
                ui.set_clip_rect(ui.clip_rect().intersect(head));
                header_text(ui, &head_name(sheet, position), text_color, &style);
            },
        );
        if head_response.clicked() {
            let modifiers = click_modifiers(ui);
            select_column(state, sheet, column.id, modifiers);
            state.focus(ui.ctx());
        }
        head_drag(ui, state, sheet, position, &head_response, head, overlay);
        if overlay && column.width.is_none() && !state.fit_to_window {
            frozen_resize(ui, state, column, head);
        }
        if head_response.double_clicked() {
            actions.push(Action::ColumnProperties(column.id));
        }
        if head_response.secondary_clicked() && !state.selected.contains(&column.id) {
            select_column(state, sheet, column.id, egui::Modifiers::NONE);
        }
        // The menu is built from the selection as it is after the right click.
        if state.open_header_menu.as_deref() == Some(column.short_name.as_str()) {
            // Held open under the head for a picture.
            egui::Popup::menu(&head_response)
                .open(true)
                .at_position(egui::pos2(head.left(), 24.0))
                .show(|ui| menus::show_context(ui, &menus::column_header_menu(), &book_ctx(book_id, state), actions));
        } else {
            head_response.context_menu(|ui| {
                menus::show_context(ui, &menus::column_header_menu(), &book_ctx(book_id, state), actions)
            });
        }
    }

    // The label rows.
    for (i, row) in label_rows.iter().enumerate() {
        let cell = Rect::from_min_size(
            Pos2::new(
                rect.left(),
                rect.top() + state.layout_cache.as_ref().expect("worksheet layout").value.label_top(i),
            ),
            vec2(rect.width(), state.layout_cache.as_ref().expect("worksheet layout").value.labels[i]),
        );
        label_cell(ui, cell, sheet, column, row, selected, book_id, state, actions);
    }
    for i in 0..=label_rows.len() {
        let y = rect.top() + state.layout_cache.as_ref().expect("worksheet layout").value.label_top(i) - 0.5;
        ui.painter().hline(rect.x_range(), y, line);
    }
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), line);
}

#[allow(clippy::too_many_arguments)]
fn label_cell(
    ui: &mut egui::Ui,
    cell: Rect,
    sheet: &Worksheet,
    column: &Column,
    row: &LabelRow,
    column_selected: bool,
    book_id: WindowId,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) {
    let selected = matches!(&state.sel, Sel::Label { column: c, row: r } if *c == column.id && r == row);
    if selected {
        state.reveal_rect = Some(cell);
        // The label rows never scroll away.
        state.reveal_frozen_y = true;
        state.reveal_frozen_x = state.frozen_cols.contains(&column.id);
    }
    let manual =
        state.fmt_cache.as_ref().map(|c| c.index.resolve_label(sheet, column.id, &label_kind(row))).unwrap_or_default();
    let fill = if column_selected {
        BLOCK_BLACK
    } else {
        manual.fill.map_or(LABEL_YELLOW, |f| Color32::from_rgb(f.r, f.g, f.b))
    };
    ui.painter().rect_filled(cell, 0.0, fill);
    if selected {
        ui.painter().rect_stroke(cell.shrink(0.5), 0.0, Stroke::new(1.5_f32, Color32::BLACK), egui::StrokeKind::Inside);
    }
    let editing_here = matches!(&state.editing_label, Some((c, r, _)) if *c == column.id && r == row);
    if editing_here {
        let step = take_edit_step(ui);
        let Some((_, _, text)) = &mut state.editing_label else {
            return;
        };
        let editor = ui.id().with(("label_editor", column.id.0, row_title(row)));
        if state.focus_label {
            fresh_editor_state(ui.ctx(), editor, text);
        }
        let response = ui.put(
            cell.shrink2(vec2(1.0, 0.0)),
            egui::TextEdit::singleline(text)
                .id(editor)
                .lock_focus(true)
                .frame(false)
                .desired_width(f32::INFINITY)
                .margin(vec2(2.0, 0.0)),
        );
        if state.focus_label {
            response.request_focus();
            state.focus_label = false;
        }
        let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
        if cancel {
            state.editing_label = None;
        } else if left_editor(&response, &mut state.typing) || step.is_some() {
            if *text != state.editing_label_original {
                actions.push(Action::SetLabel { column: column.id, row: row.clone(), text: text.clone() });
            }
            state.editing_label = None;
        }
        if state.editing_label.is_none() {
            if let Some((dx, dy)) = step {
                move_label(state, sheet, column.id, row, dx, dy);
            }
            state.focus(ui.ctx());
        }
        return;
    }
    let text = match row {
        LabelRow::Filter => sheet_label_text(sheet, column, row),
        _ => label_text(column, row),
    };
    // Wrap Text on a label row (T753): all of its lines, in as many as the row is high.
    let wrapping = manual.wrap && wraps_label(row);
    let whole = if wrapping { label_text_full(column, row) } else { String::new() };
    let color = if column_selected {
        Color32::WHITE
    } else {
        manual.text_color.map_or(TEXT, |c| Color32::from_rgb(c.r, c.g, c.b))
    };
    let response = ui.interact(cell, ui.id().with(("label", column.id.0, row_title(row))), Sense::CLICK);
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::SelectableLabel,
            true,
            selected,
            format!("{} {}", column.short_name, row_title(row)),
        )
    });
    // The formula row starts with the lock mark of a column that recalculates.
    let mut left = LABEL_INSET;
    // An analysis result that recalculates shows the same lock.
    let lock = if column.is_locked() {
        // T586: a mirror says so (Column Properties shows its source and Stop Mirroring).
        let mirror = if column.mirror_of.is_some() { "Mirror: follows its source column\n" } else { "" };
        Some((
            column.formula_state,
            column.recalc,
            format!("{mirror}col({}) = {}", column.short_name, column.formula.as_deref().unwrap_or_default()),
        ))
    } else {
        column.analysis.map(|m| (m.state, m.mode, "Result of an analysis".to_string()))
    };
    if *row == LabelRow::Formula
        && let Some((state, mode, what)) = lock
    {
        let mark = Rect::from_center_size(Pos2::new(cell.left() + 9.0, cell.center().y), vec2(10.0, 12.0));
        lock_mark(ui, mark, column, state, mode, &what);
        left = 17.0;
    }
    let inner = Rect::from_min_max(Pos2::new(cell.left() + left, cell.top()), cell.right_bottom());
    if *row == LabelRow::Sparklines {
        if column.sparkline
            && let Some(points) = column.numeric().and_then(|v| sparkline_points(v, cell))
        {
            ui.painter().with_clip_rect(cell).add(egui::Shape::line(points, egui::Stroke::new(1.0_f32, color)));
        }
    } else if *row == LabelRow::Filter {
        // Origin wraps the condition and centres it in the tall Filter row (T92).
        if !text.is_empty() {
            let mut look = manual;
            look.h_align = Some(manual.h_align.filter(|a| *a != HAlign::Auto).unwrap_or(HAlign::Center));
            wrapped_text(ui, inner, ("filter", column.id.0), &text, color, &look);
        }
    } else if !whole.is_empty() {
        // T753: the lines of the label as the row is high; LaTeX math is drawn as styled runs (T485).
        let look = wrapped_label_style(manual, &whole);
        wrapped_text(ui, inner, ("label text", column.id.0, row_title(row)), &whole, color, &look);
    } else {
        ui.scope_builder(UiBuilder::new().max_rect(inner).layout(aligned_layout(manual.h_align, false, false)), |ui| {
            // T485: LaTeX math in a label (Origin 2023b) shows as styled runs, like a Rich Text cell
            if has_math(&text) {
                rich_cell_text(ui, &text, color, &manual);
            } else {
                formatted_text(ui, &text, color, &manual);
            }
        });
    }
    if response.clicked() {
        state.select_label(column.id, row.clone());
        state.focus(ui.ctx());
    }
    if response.secondary_clicked() {
        state.select_label(column.id, row.clone());
        state.focus(ui.ctx());
    }
    if response.double_clicked() {
        match row {
            LabelRow::Formula => actions.push(Action::SetColumnValues(column.id)),
            _ => {
                start_editing_label(state, column, row, None);
            }
        }
    }
    let read_only = read_only_label(row);
    // A wrapped label shows its whole text on hover, as a read-only one shows its text.
    let response = if !whole.is_empty() {
        response.on_hover_text(whole)
    } else if read_only && !text.is_empty() {
        response.on_hover_text(text)
    } else {
        response
    };
    // Set Data Style > Wrap Text for the labels that take it (T753).
    let wrap_entry = wraps_label(row).then_some(manual.wrap);
    response.context_menu(|ui| {
        menus::show_context(ui, &menus::label_cell_menu(read_only, wrap_entry), &book_ctx(book_id, state), actions)
    });
}

/// Whether a label holds a `$...$` LaTeX math span (T485).
pub(crate) fn has_math(text: &str) -> bool {
    matches!(argos_plot::latex::expand(text), std::borrow::Cow::Owned(_))
}

/// The style a wrapping label is drawn and measured with (T753): LaTeX math goes the way of Rich Text.
pub(crate) fn wrapped_label_style<'a>(style: ResolvedStyle<'a>, text: &str) -> ResolvedStyle<'a> {
    ResolvedStyle { rich_text: style.rich_text || has_math(text), ..style }
}

#[cfg(test)]
thread_local! {
    /// How often [`label_text_full`] ran on this thread: the layout must not make the text of every label.
    pub(crate) static FULL_LABEL_TEXTS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The text a label cell is edited with (the whole comment, not just its first line).
pub fn label_text_full(column: &Column, row: &LabelRow) -> String {
    #[cfg(test)]
    FULL_LABEL_TEXTS.set(FULL_LABEL_TEXTS.get() + 1);
    match row {
        LabelRow::Comments => column.comments.clone(),
        _ => label_text(column, row),
    }
}

fn start_editing_label(state: &mut BookUi, column: &Column, row: &LabelRow, replacement: Option<String>) {
    if read_only_label(row) {
        return;
    }
    let original = label_text_full(column, row);
    state.editing_label_original = original.clone();
    state.editing_label = Some((column.id, row.clone(), replacement.unwrap_or(original)));
    state.focus_label = true;
}

/// Move among the metadata cells, entering the first data row after the last label.
fn move_label(state: &mut BookUi, sheet: &Worksheet, column: ColumnId, row: &LabelRow, dx: isize, dy: isize) {
    let Some(position) = sheet.column_index(column) else { return };
    let rows = label_rows(sheet);
    let Some(r) = rows.iter().position(|r| r == row) else { return };
    let c = skip_hidden(sheet, position, position.saturating_add_signed(dx).min(sheet.columns.len() - 1));
    let r = r.saturating_add_signed(dy);
    if r >= rows.len() {
        let row = skip_filtered(sheet, 0, 0, shown_rows(sheet) - 1);
        state.select_cells(sheet, (c, row), (c, row));
        state.reveal = 4;
    } else {
        state.select_label(sheet.columns[c].id, rows[r].clone());
    }
    state.reveal = 4;
}

/// The small lock in the head of a column whose formula keeps running, drawn from simple shapes:
/// closed for Auto (the column follows its inputs), with the shackle lifted for Manual (the user
/// recalculates by hand). Green when the values are current, yellow when an input changed and
/// the user has to recalculate, red when the formula cannot run (Origin shows its lock in these
/// three colours).
fn lock_mark(ui: &mut egui::Ui, rect: Rect, column: &Column, state: FormulaState, mode: RecalcMode, what: &str) {
    let (color, hint) = match (state, mode) {
        (FormulaState::Broken, _) => (
            Color32::from_rgb(200, 40, 40),
            "The formula cannot run: a column it reads is missing or renamed, or it is circular",
        ),
        (FormulaState::Pending, _) => (
            Color32::from_rgb(190, 140, 0),
            "An input changed. Use Recalculate in the column menu to update this column",
        ),
        (_, RecalcMode::Auto) => (Color32::from_rgb(40, 150, 60), "Recalculates when its inputs change"),
        _ => (Color32::from_rgb(40, 150, 60), "Up to date; recalculate by hand after an input changes"),
    };
    let state_word = match state {
        FormulaState::Broken => "broken",
        FormulaState::Pending => "pending",
        FormulaState::Current => "current",
    };
    let mode_word = if mode == RecalcMode::Auto { "auto" } else { "manual" };
    let painter = ui.painter();
    let body = Rect::from_min_max(
        Pos2::new(rect.left() + 1.0, rect.center().y),
        Pos2::new(rect.right() - 1.0, rect.bottom() - 1.0),
    );
    painter.rect_filled(body, 0.0, color);
    let stroke = Stroke::new(1.5_f32, color);
    let (l, r) = (body.left() + 2.0, body.right() - 2.0);
    let top = rect.top() + 1.0;
    let shoulder = body.top();
    // Left leg and arch.
    painter.line_segment([Pos2::new(l, shoulder), Pos2::new(l, top + 2.0)], stroke);
    painter.line_segment([Pos2::new(l, top + 2.0), Pos2::new(l + 1.5, top)], stroke);
    painter.line_segment([Pos2::new(l + 1.5, top), Pos2::new(r - 1.5, top)], stroke);
    painter.line_segment([Pos2::new(r - 1.5, top), Pos2::new(r, top + 2.0)], stroke);
    if mode == RecalcMode::Auto {
        painter.line_segment([Pos2::new(r, top + 2.0), Pos2::new(r, shoulder)], stroke);
    } else {
        // The right leg stops short of the body: the lock is open.
        painter.line_segment([Pos2::new(r, top + 2.0), Pos2::new(r, top + 3.5)], stroke);
    }
    let response = ui.interact(rect, ui.id().with(("lock", column.id.0)), Sense::hover());
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::WidgetType::Label,
            true,
            format!("Lock of column {}: {mode_word}, {state_word}", column.short_name),
        )
    });
    response.on_hover_text(format!(
        "{what}
{hint}"
    ));
}

// ----- selecting ---------------------------------------------------------------------------------

/// The modifier keys held during this frame's mouse click: the keys now, and the keys that the
/// click event itself carries (a test harness, or a system that reports them only there).
pub(crate) fn click_modifiers(ui: &egui::Ui) -> egui::Modifiers {
    ui.input(|i| {
        let mut m = i.modifiers;
        for event in &i.events {
            if let egui::Event::PointerButton { modifiers, .. } = event {
                m.shift |= modifiers.shift;
                m.command |= modifiers.command;
                m.ctrl |= modifiers.ctrl;
                m.alt |= modifiers.alt;
            }
        }
        m
    })
}

fn select_column(state: &mut BookUi, sheet: &Worksheet, id: ColumnId, modifiers: egui::Modifiers) {
    // Starting from something else than columns: a fresh column selection.
    if state.sel != Sel::Columns {
        state.selected.clear();
    }
    state.sel = Sel::Columns;
    if modifiers.command {
        if let Some(pos) = state.selected.iter().position(|c| *c == id) {
            state.selected.remove(pos);
        } else {
            state.selected.push(id);
        }
        if state.selected.is_empty() {
            state.sel = Sel::None;
        }
    } else if modifiers.shift && !state.selected.is_empty() {
        let last = *state.selected.last().expect("not empty");
        if let (Some(a), Some(b)) = (sheet.column_index(last), sheet.column_index(id)) {
            let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
            state.selected = sheet.columns[lo..=hi].iter().map(|c| c.id).collect();
        }
    } else {
        state.selected = vec![id];
    }
}

/// The strip at the right edge of a frozen column's head: dragging it sets the width of the column.
/// The table's placeholder for the column follows in the next frame.
fn frozen_resize(ui: &mut egui::Ui, state: &mut BookUi, column: &Column, head: Rect) {
    let strip = Rect::from_min_max(Pos2::new(head.right() - 6.0, head.top()), head.right_bottom());
    let response = ui
        .interact(strip, ui.id().with(("resize", column.id.0)), Sense::drag())
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    if response.dragged() {
        // Never wider than leaves the block within the cap, or the column would leave the block.
        let room = state.frozen_max_w - (state.frozen_w - head.width());
        let scale = state.width_scale();
        let min_width = state.minimum_drag_width();
        let width = (head.width() + response.drag_delta().x).max(min_width).min(room.max(min_width) - 0.01);
        state.frozen_widths.insert(column.id, width / scale);
        ui.ctx().request_repaint();
    }
}

/// Selecting columns by pressing on one head and dragging over others, as if Shift-clicked; with
/// Ctrl the dragged range is added to the columns that were selected before.
fn head_drag(
    ui: &mut egui::Ui,
    state: &mut BookUi,
    sheet: &Worksheet,
    position: usize,
    response: &egui::Response,
    head: Rect,
    overlay: bool,
) {
    if response.drag_started_by(egui::PointerButton::Primary) {
        let m = click_modifiers(ui);
        let additive = m.command;
        let base = if state.sel == Sel::Columns { state.selected.clone() } else { Vec::new() };
        let anchor = match (m.shift && !additive, base.last().and_then(|id| sheet.column_index(*id))) {
            (true, Some(last)) => last,
            _ => position,
        };
        state.head_drag = Some(HeadDrag { anchor, additive, base, last: usize::MAX });
        state.dragging = false;
        state.focus_grid = true;
    }
    let Some(drag) = state.head_drag.clone() else { return };
    let reach = visible_part(ui, head, overlay, state);
    let over = state.pointer(ui).is_some_and(|p| p.x >= reach.left() && p.x < reach.right());
    if !over || drag.last == position {
        return;
    }
    let (lo, hi) = (drag.anchor.min(position), drag.anchor.max(position));
    let mut selected = if drag.additive { drag.base.clone() } else { Vec::new() };
    for id in sheet.columns[lo..=hi.min(sheet.columns.len() - 1)].iter().map(|c| c.id) {
        if !selected.contains(&id) {
            selected.push(id);
        }
    }
    state.selected = selected;
    state.sel = Sel::Columns;
    if let Some(d) = &mut state.head_drag {
        d.last = position;
    }
}

/// The id of the focus target of a workbook's grid.
pub fn grid_id(book: WindowId) -> egui::Id {
    egui::Id::new(("sheet_grid", book))
}

fn row_header_cell(
    ui: &mut egui::Ui,
    sheet: &Worksheet,
    r: usize,
    overlay: bool,
    book_id: WindowId,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) {
    let rect = ui.max_rect();
    let selected = match &state.sel {
        Sel::Rows { anchor, end } => (*anchor.min(end)..=*anchor.max(end)).contains(&r),
        Sel::All => true,
        _ => false,
    };
    let style = sheet.row_header_style();
    let fill = if selected {
        ROW_SELECTED
    } else {
        let default = if state.frozen_rows.contains(&r) { FROZEN_GREY } else { HEADER_GREY };
        style.fill.map_or(default, header_color)
    };
    let text_color = if selected { TEXT } else { style.text_color.map_or(TEXT, header_color) };
    ui.painter().rect_filled(rect, 0.0, fill);
    let line = Stroke::new(1.0_f32, LINE_HEADER);
    ui.painter().hline(rect.x_range(), rect.bottom() - 0.5, line);
    ui.painter().vline(rect.right() - 0.5, rect.y_range(), line);
    let response = ui.interact(rect, ui.id().with(("row_header", r)), Sense::CLICK | Sense::DRAG);
    if response.drag_started_by(egui::PointerButton::Primary) {
        state.row_drag = true;
        state.dragging = false;
        state.focus_grid = true;
        match (&state.sel, click_modifiers(ui).shift) {
            (Sel::Rows { anchor, .. }, true) => {
                let anchor = *anchor;
                state.select_rows(anchor, r);
            }
            _ => state.select_rows(r, r),
        }
    } else if state.row_drag
        && state.pointer(ui).is_some_and(|p| {
            let reach = visible_part(ui, rect, overlay, state);
            p.y >= reach.top() && p.y < reach.bottom()
        })
        && let Sel::Rows { anchor, end } = state.sel
        && end != r
    {
        state.select_rows(anchor, r);
    }
    // The border at its bottom sets the row's height (T819), but not while all rows share the window's height.
    let edge = (!state.fit_to_window).then(|| row_resize::edge(ui, rect, r, state));
    // A click there on one of several selected rows leaves them selected, so that a double click fits them all.
    let on_edge = edge.as_ref().is_some_and(egui::Response::clicked);
    let response = edge.map_or(response.clone(), |edge| response | edge);
    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        ui.add_space(5.0);
        header_text(ui, &(r + 1).to_string(), text_color, &style);
    });
    if response.clicked() {
        let shift = click_modifiers(ui).shift;
        match (&state.sel, shift) {
            (Sel::Rows { anchor, .. }, true) => {
                let anchor = *anchor;
                state.select_rows(anchor, r);
            }
            _ if on_edge && selected => {}
            _ => state.select_rows(r, r),
        }
        state.focus_grid = true;
    }
    if response.secondary_clicked() && !selected {
        state.select_rows(r, r);
    }
    let menu = menus::row_menu(state.first_visible_column.map(|c| (c, r)));
    response.context_menu(|ui| menus::show_context(ui, &menu, &book_ctx(book_id, state), actions));
}

// ----- the cells -----------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq, Eq)]
enum Look {
    Plain,
    /// Part of a selected column or block: black with white text.
    Dark,
    /// The cell where a block starts (white inside the black block), or a lone selected cell.
    Anchor,
}

fn cell_look(state: &BookUi, sheet: &Worksheet, position: usize, column: &Column, row: usize) -> Look {
    match &state.sel {
        Sel::Columns | Sel::All => {
            if state.selected.contains(&column.id) && row < sheet.row_count() {
                Look::Dark
            } else {
                Look::Plain
            }
        }
        Sel::Cells { anchor, end } => {
            let (c0, c1) = (anchor.0.min(end.0), anchor.0.max(end.0));
            let (r0, r1) = (anchor.1.min(end.1), anchor.1.max(end.1));
            if (c0..=c1).contains(&position) && (r0..=r1).contains(&row) {
                if Some((position, row)) == state.active_cell() { Look::Anchor } else { Look::Dark }
            } else {
                Look::Plain
            }
        }
        _ => Look::Plain,
    }
}

fn paint_page_breaks(painter: &egui::Painter, rect: Rect, breaks: &PageBreaks, column: ColumnId, row: usize) {
    let Some(bounds) = breaks.bounds else { return };
    if !(bounds.first_row..=bounds.last_row).contains(&row) {
        return;
    }

    let inset = PAGE_BREAK.width / 2.0;
    let right = rect.right() - inset;
    let bottom = rect.bottom() - inset;
    let dash = |line: [Pos2; 2], start: f32| {
        const DASH_LENGTH: f32 = 8.0;
        const DASH_GAP: f32 = 7.0;
        // Keep the pattern continuous through adjacent cells, including cells narrower than a dash.
        let offset = -start.rem_euclid(DASH_LENGTH + DASH_GAP);
        painter.with_clip_rect(rect).extend(Shape::dashed_line_with_offset(
            &line,
            PAGE_BREAK,
            &[DASH_LENGTH],
            &[DASH_GAP],
            offset,
        ));
    };

    if row == bounds.first_row {
        painter.hline(rect.x_range(), rect.top() + inset, PAGE_BREAK);
    }
    if row == bounds.last_row {
        painter.hline(rect.x_range(), bottom, PAGE_BREAK);
    } else if breaks.rows.contains(&row) {
        dash([Pos2::new(rect.left(), bottom), Pos2::new(rect.right(), bottom)], rect.left());
    }
    if column == bounds.first_column {
        painter.vline(rect.left() + inset, rect.y_range(), PAGE_BREAK);
    }
    if column == bounds.last_column {
        painter.vline(right, rect.y_range(), PAGE_BREAK);
    } else if breaks.columns.contains(&column) {
        dash([Pos2::new(right, rect.top()), Pos2::new(right, rect.bottom())], rect.top());
    }
}

#[allow(clippy::too_many_arguments)]
fn body_cell(
    ui: &mut egui::Ui,
    sheet: &Worksheet,
    position: usize,
    column: &Column,
    r: usize,
    overlay: bool,
    book_id: WindowId,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) {
    let rect = ui.max_rect();
    let under_frozen = !overlay && state.frozen_w > 0.0 && rect.right() <= state.frozen_clip_x;
    if !under_frozen && ui.clip_rect().intersect(rect).is_positive() {
        state.on_screen.1.insert(r);
        state.on_screen.2.insert(column.id);
    }
    let look = cell_look(state, sheet, position, column, r);
    let single = matches!(&state.sel, Sel::Cells { anchor, end } if anchor == end);
    let look_of_cell = drawn_style(sheet, column.id, r, state);
    let noted = sheet.note(column.id, r);
    match look {
        Look::Dark => {
            ui.painter().rect_filled(rect, 0.0, BLOCK_BLACK);
        }
        Look::Anchor if !single => {
            ui.painter().rect_filled(rect, 0.0, Color32::WHITE);
        }
        _ => {
            if let Some(fill) = look_of_cell.fill {
                ui.painter().rect_filled(rect, 0.0, Color32::from_rgb(fill.r, fill.g, fill.b));
            }
        }
    }
    let (right, bottom) = (rect.right() - 0.5, rect.bottom() - 0.5);
    let grid = Stroke::new(1.0_f32, LINE_BODY);
    // Row Grid and Column Grid of the corner menu (T92).
    if sheet.view.row_grid {
        ui.painter().hline(rect.x_range(), bottom, grid);
    }
    if sheet.view.column_grid {
        ui.painter().vline(right, rect.y_range(), grid);
    }
    if let Some(cache) = &state.break_cache {
        paint_page_breaks(ui.painter(), rect, &cache.breaks, column.id, r);
    }
    if let Some(run) = state.run_on.get(&(overlay, r)).filter(|run| run.position < position) {
        paint_run_on(ui.painter(), rect, look == Look::Dark, run);
    }
    if look == Look::Anchor {
        ui.painter().rect_stroke(rect.shrink(0.5), 0.0, Stroke::new(1.5_f32, Color32::BLACK), egui::StrokeKind::Inside);
    }

    let is_editing = matches!(&state.editing, Some((c, er, _)) if *c == column.id && *er == r);
    if is_editing {
        if state.reveal_target() == Some((position, r)) {
            state.reveal_cell(rect, column.id, r);
        }
        let before = state.editing.as_ref().map(|(.., text)| text.clone());
        edit_cell(ui, state, sheet, book_id, actions);
        // T825: typing into an editor that is wholly out of view (scrolled sideways) brings it back.
        let typed = state.editing.as_ref().is_some_and(|(.., text)| Some(text) != before.as_ref());
        if typed && !visible_part(ui, rect, overlay, state).is_positive() {
            state.navigation_target = Some((position, r));
            state.reveal = 4;
            state.reveal_cell(rect, column.id, r);
        }
        return;
    }
    // A cell outside the column's data range (Set As Begin / Set As End) shows blank, as in Origin.
    let in_range = column.data_range.is_none_or(|d| d.contains(r));
    let text =
        if r < column.len() && in_range { look_of_cell.data_text(&sheet.view, column, r, true) } else { String::new() };
    let numeric = column.data.is_numeric();
    let is_text_cell = column.data.text_cell(r).is_some();
    let response = ui.interact(rect, ui.id().with(("cell", column.id.0, r)), Sense::CLICK | Sense::DRAG);

    // Pressing selects the cell (Shift extends the block); dragging over other cells extends it.
    let pressed = ui.input(|i| i.pointer.primary_pressed());
    let pointer = state.pointer(ui);
    let shift = click_modifiers(ui).shift;
    if state.reveal_target() == Some((position, r)) {
        state.reveal_cell(rect, column.id, r);
    }
    if pressed && response.hovered() {
        state.dragging = true;
        state.focus(ui.ctx());
        match (&state.sel, shift) {
            (Sel::Cells { anchor, .. }, true) => {
                let anchor = *anchor;
                state.select_cells(sheet, anchor, (position, r));
            }
            _ => state.select_cells(sheet, (position, r), (position, r)),
        }
    } else if state.dragging
        && pointer.is_some_and(|p| visible_part(ui, rect, overlay, state).contains(p))
        && let Sel::Cells { anchor, end } = state.sel.clone()
        && end != (position, r)
    {
        state.select_cells(sheet, anchor, (position, r));
    }
    if response.secondary_clicked() && look == Look::Plain {
        state.select_cells(sheet, (position, r), (position, r));
    }

    // The text's colour outside a selection.
    let own_color = match look_of_cell.text_color {
        _ if column.active_mask().is_some_and(|m| m.contains(&r)) => mask_color(ui.ctx()),
        Some(font) => Color32::from_rgb(font.r, font.g, font.b),
        None => TEXT,
    };
    let color = if look == Look::Dark { Color32::WHITE } else { own_color };
    let top = look_of_cell.v_align == Some(VAlign::Top);
    let layout = aligned_layout(look_of_cell.h_align, numeric && !is_text_cell, top);
    // Text that is too wide runs on over the empty cells to the right, and is then aligned in the
    // whole cells it takes (Origin, measured 2026-12-24; it never runs to the left).
    let align = match look_of_cell.h_align {
        Some(HAlign::Center) => HAlign::Center,
        Some(HAlign::Right) => HAlign::Right,
        Some(HAlign::Left) => HAlign::Left,
        _ if numeric && !is_text_cell => HAlign::Right,
        _ => HAlign::Left,
    };
    // Set Data Style > Wrap Text (T753) keeps the text in its own cell, so there is nothing to float.
    let wrapped = wraps(&look_of_cell, column, r) && !text.is_empty();
    // Format Cells > Ellipsis, unset or "###" (Origin, measured 2026-12-23): a number never runs on,
    // whatever Float says, and text runs on over empty neighbours even without Float.
    let hashes = look_of_cell.ellipsis == Ellipsis::Hashes;
    let text_data = !numeric || is_text_cell;
    let may_run_on =
        if hashes { text_data && (look_of_cell.float || !look_of_cell.rich_text) } else { look_of_cell.float };
    // Whether one line is too wide for `room` pixels.
    let too_wide = |ui: &egui::Ui, room: f32| text_width(ui, &text, &look_of_cell) > room - CELL_TEXT_PAD;
    // A number never leaves its cell, however it is aligned.
    let stays_in_cell = !text_data && (hashes || align != HAlign::Left);
    let float_room = if may_run_on
        && !wrapped
        && !stays_in_cell
        && !text.is_empty()
        && (look_of_cell.float || too_wide(ui, rect.width()))
    {
        // Left-aligned text is cut where the window ends. The others keep their place while it scrolls.
        let (limit, need) = if align == HAlign::Left {
            (state.view_right - rect.right(), f32::INFINITY)
        } else {
            let width = if look_of_cell.rich_text {
                let job = rich_cell_layout(ui.ctx(), &text, color, &look_of_cell);
                ui.painter().layout_job(job).size().x
            } else {
                text_width(ui, &text, &look_of_cell)
            };
            (f32::INFINITY, width + CELL_TEXT_PAD - rect.width())
        };
        float_room(sheet, position, r, state, limit, need)
    } else {
        0.0
    };
    let one_line = |ui: &mut egui::Ui| {
        if look_of_cell.h_align != Some(HAlign::Center) {
            ui.add_space(4.0);
        }
        if look_of_cell.rich_text {
            rich_cell_text(ui, &text, color, &look_of_cell);
        } else {
            formatted_text(ui, &text, color, &look_of_cell);
        }
    };
    // Format Cells > Ellipsis: what one line too wide for its cell, and for the empty cells it may
    // run over, shows. Wrapped and Rich Text cells have their own ways.
    let cut = !wrapped
        && !wraps(&look_of_cell, column, r)
        && (float_room <= 0.0 || hashes)
        && !look_of_cell.rich_text
        && look_of_cell.ellipsis != Ellipsis::Dots
        && !text.is_empty()
        && too_wide(ui, rect.width() + float_room);
    if wrapped {
        wrapped_text(ui, rect, ("wrapped", column.id.0, r), &text, color, &look_of_cell);
    } else if float_room > 0.0 {
        // The cell's text has the width of its neighbours too, and ends in "…" where that is not enough.
        // It takes no room of theirs in the table. Each cell it reaches draws its part of it.
        let reach = Rect::from_min_max(rect.min, Pos2::new(rect.right() + float_room, rect.bottom()));
        let (galley, twice) = run_on_galley(ui, &text, own_color, &look_of_cell, reach.width(), cut);
        let left = if cut { CELL_TEXT_PAD / 2.0 } else { CELL_TEXT_PAD };
        let spare = reach.width() - galley.size().x;
        let offset = match align {
            HAlign::Center if !cut => (spare / 2.0).max(left),
            HAlign::Right if !cut => (spare - CELL_TEXT_PAD / 2.0).max(left),
            _ => left,
        };
        let y = if top { rect.top() } else { rect.center().y - galley.size().y / 2.0 };
        let at = Pos2::new(rect.left() + offset, y);
        let written = Rect::from_min_size(at, galley.size()).intersect(reach);
        let elided = galley.elided;
        let run = RunOn {
            position,
            end: written.right(),
            at,
            galley,
            twice,
            fill: look_of_cell.fill.map(|f| Color32::from_rgb(f.r, f.g, f.b)),
        };
        paint_run_text(&ui.painter().with_clip_rect(rect), look == Look::Dark, &run);
        // What a screen reader (and a test) finds is the whole text.
        let enabled = ui.is_enabled();
        let label = ui.interact(written, ui.id().with(("float", column.id.0, r)), Sense::hover());
        label.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, enabled, &text));
        if elided && noted.is_none() {
            label.on_hover_text(&text);
        }
        // Centred and right-aligned text may begin beyond its own cell.
        if written.intersects(rect) {
            ui.expand_to_include_rect(written.intersect(rect));
        }
        // The frozen columns are drawn over the finished table: a cell of the table that the text of
        // one reaches has been drawn already, so its part is drawn here.
        if overlay {
            let mut painter = ui.painter().clone();
            let clip = ui.clip_rect();
            painter.set_clip_rect(Rect::from_min_max(clip.min, Pos2::new(reach.right(), clip.max.y)));
            let mut x = rect.right();
            for (at, c) in sheet.columns.iter().enumerate().skip(position + 1).filter(|(_, c)| !c.hidden) {
                if x >= run.end {
                    break;
                }
                let cell = Rect::from_min_size(Pos2::new(x, rect.top()), vec2(column_px(state, c), rect.height()));
                if !state.frozen_cols.contains(&c.id) {
                    paint_run_on(&painter, cell, cell_look(state, sheet, at, c, r) == Look::Dark, &run);
                }
                x = cell.right();
            }
        }
        state.run_on.insert((overlay, r), run);
    } else if cut {
        overflowing_text(ui, rect, &text, color, &look_of_cell);
    } else {
        ui.with_layout(layout, one_line);
    }
    // A graph in the cell (T194): its picture over the cell; a double click opens the graph.
    // The cell keeps its graph reference even after the graph window is deleted, so its menu can still remove it (T827).
    let cell_graph = sheet.cell_graph(column.id, r);
    // A double click opens the graph only while its picture is shown (T827); else the cell is edited.
    let shown_graph = cell_graph.filter(|g| state.cell_graph_pictures.contains_key(g));
    if let Some((.., tex)) = shown_graph.and_then(|g| state.cell_graph_pictures.get(&g)) {
        let size = tex.size_vec2();
        let room = rect.shrink(1.0);
        let k = (room.width() / size.x).min(room.height() / size.y);
        let shown = egui::Rect::from_center_size(room.center(), size * k);
        ui.painter().rect_filled(room, 0.0, Color32::WHITE);
        ui.painter().image(tex.id(), shown, egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
    // A linked cell (T211): a small blue corner at the bottom left.
    if sheet.cell_link(column.id, r).is_some() {
        let (l, b) = (rect.left() + 1.0, rect.bottom() - 1.0);
        ui.painter().add(egui::Shape::convex_polygon(
            vec![Pos2::new(l, b), Pos2::new(l + 6.0, b), Pos2::new(l, b - 6.0)],
            Color32::from_rgb(40, 90, 200),
            Stroke::NONE,
        ));
    }
    // An arrow across the cell (T205): left to right, a head at the right end (both ends when double).
    let cell_arrow = sheet.cell_arrow(column.id, r);
    if let Some(arrow) = cell_arrow {
        let y = rect.center().y;
        let (left, right) = (rect.left() + 4.0, rect.right() - 4.0);
        let stroke = Stroke::new(1.5_f32, Color32::BLACK);
        let painter = ui.painter().with_clip_rect(rect);
        painter.line_segment([Pos2::new(left, y), Pos2::new(right, y)], stroke);
        let head = (rect.height() * 0.25).clamp(3.0, 6.0);
        let tip = |x: f32, dir: f32| {
            painter.line_segment([Pos2::new(x, y), Pos2::new(x - dir * head, y - head)], stroke);
            painter.line_segment([Pos2::new(x, y), Pos2::new(x - dir * head, y + head)], stroke);
        };
        tip(right, 1.0);
        if arrow.double {
            tip(left, -1.0);
        }
    }
    // A picture in the cell (T202), fitted into it.
    let cell_image = sheet.cell_image(column.id, r).is_some();
    if let Some((_, tex)) = state.cell_image_pictures.get(&(column.id, r)).filter(|_| cell_image) {
        let size = tex.size_vec2();
        let room = rect.shrink(1.0);
        let k = (room.width() / size.x).min(room.height() / size.y);
        let shown = egui::Rect::from_center_size(room.center(), size * k);
        ui.painter().rect_filled(room, 0.0, Color32::WHITE);
        ui.painter().image(tex.id(), shown, egui::Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    }
    // A sparkline in the cell (T200): its data column's values as a small line over the cell.
    let cell_sparkline = sheet.cell_sparkline(column.id, r);
    if let Some(values) = cell_sparkline.and_then(|src| sheet.column(src)).and_then(|c| c.numeric()) {
        let room = rect.shrink(2.0);
        ui.painter().rect_filled(rect.shrink(1.0), 0.0, Color32::WHITE);
        if let Some(points) = sparkline_points(values, room) {
            ui.painter()
                .with_clip_rect(room)
                .add(egui::Shape::line(points, Stroke::new(1.0_f32, Color32::from_rgb(30, 60, 150))));
        }
    }
    if response.double_clicked()
        && let Some(g) = shown_graph
    {
        actions.push(Action::Focus(g));
    } else if response.double_clicked() && !column.is_locked() && !look_of_cell.read_only {
        // The values of a recalculating column come from its formula.
        start_editing(state, column, r);
    }
    if let Some(note) = noted {
        paint_note_tab(ui, rect);
        response.clone().on_hover_ui(|ui| {
            ui.set_max_width(NOTE_POPUP_WIDTH);
            ui.label(popup_text(note));
        });
    }
    // T631: a cell formula's cell gets its own corner tab and shows its formula on hover (a note's popup wins).
    if let Some(text) = formula_hover(sheet, column.id, r) {
        paint_formula_tab(ui, rect);
        if noted.is_none() {
            response.clone().on_hover_text(text);
        }
    }
    response.context_menu(|ui| {
        let before = actions.len();
        let menu = menus::cell_menu_for(
            (column.id, r),
            menus::CellState {
                noted: noted.is_some(),
                graph: cell_graph.is_some(),
                sparkline: cell_sparkline.is_some(),
                image: cell_image,
                arrow: cell_arrow.is_some(),
                rich_text: look_of_cell.rich_text,
                wrap: look_of_cell.wrap,
                float: look_of_cell.float,
                calculated: column.calculated(),
            },
        );
        menus::show_context(ui, &menu, &book_ctx(book_id, state), actions);
        // A note belongs to the right-clicked cell even inside a larger selection.
        if actions[before..].iter().any(|a| matches!(a, Action::NoteDialog(_) | Action::DeleteNote(_))) {
            state.select_cells(sheet, (position, r), (position, r));
        }
    });
}

/// The line a floating cell writes into `width` pixels: cut to "#" signs or left to be clipped where
/// `cut` says so (Format Cells > Ellipsis), otherwise ending in "…" where it is too wide.
fn run_on_galley(
    ui: &egui::Ui,
    text: &str,
    color: Color32,
    f: &ResolvedStyle<'_>,
    width: f32,
    cut: bool,
) -> (std::sync::Arc<egui::Galley>, bool) {
    if f.rich_text {
        let mut job = rich_cell_layout(ui.ctx(), text, color, f);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width - CELL_TEXT_PAD);
        return (ui.painter().layout_job(job), false);
    }
    let painted = if cut && f.ellipsis == Ellipsis::Hashes { hash_signs(ui, f, width) } else { text.to_owned() };
    let (rich, bold) = styled_text(ui, &painted, color, f);
    let wrap = if cut { egui::TextWrapMode::Extend } else { egui::TextWrapMode::Truncate };
    let galley = egui::WidgetText::from(rich).into_galley(ui, Some(wrap), width - CELL_TEXT_PAD, egui::TextStyle::Body);
    (galley, bold)
}

/// The text of a run-on in the cell the painter is clipped to, white where that cell is selected.
fn paint_run_text(painter: &egui::Painter, dark: bool, run: &RunOn) {
    for dx in [0.0, 0.6].iter().take(if run.twice { 2 } else { 1 }) {
        let mut shape = egui::epaint::TextShape::new(run.at + vec2(*dx, 0.0), run.galley.clone(), Color32::BLACK);
        shape.override_text_color = dark.then_some(Color32::WHITE);
        painter.add(shape);
    }
}

/// The part of another cell's run-on text that lies in the empty cell `rect`, with that cell's fill.
/// A selected cell keeps the selection's background and shows the text in white.
fn paint_run_on(painter: &egui::Painter, rect: Rect, dark: bool, run: &RunOn) {
    if rect.left() >= run.end {
        return;
    }
    if let Some(fill) = run.fill.filter(|_| !dark) {
        painter.rect_filled(rect, 0.0, fill);
    }
    paint_run_text(&painter.with_clip_rect(rect), dark, run);
}

/// The layout of a cell's text: the manual alignment, or right for numbers and left otherwise.
/// `top` puts the text at the top of the cell (an imported vertical alignment) instead of centred in height.
fn aligned_layout(h_align: Option<HAlign>, numeric: bool, top: bool) -> Layout {
    let down = if top { Align::Min } else { Align::Center };
    match h_align {
        Some(HAlign::Left) => Layout::left_to_right(down),
        Some(HAlign::Right) => Layout::right_to_left(down),
        Some(HAlign::Center) if top => Layout::top_down(Align::Center),
        Some(HAlign::Center) => Layout::centered_and_justified(egui::Direction::LeftToRight),
        Some(HAlign::Auto) | None if numeric => Layout::right_to_left(down),
        Some(HAlign::Auto) | None => Layout::left_to_right(down),
    }
}

/// The blank at each side of wrapped text, as wide as the one before a one-line text.
pub(crate) const WRAP_MARGIN: f32 = 4.0;

/// The width in pixels in which a column that is `chars` characters wide wraps text; `scale` is the
/// Standard font's size scale.
pub(crate) fn wrap_width(chars: u16, scale: f32) -> f32 {
    (column_pixels(chars) * scale).max(8.0) - 2.0 * WRAP_MARGIN
}

/// `job` with line breaks where its text would run over `width` pixels, in at most `max_lines` lines, and a
/// "…" where part of it does not show: the rules of [`cell_text::wrap`] with egui's fonts.
pub(crate) fn wrap_job(
    ctx: &egui::Context,
    job: egui::text::LayoutJob,
    width: f32,
    max_lines: usize,
) -> egui::text::LayoutJob {
    let runs: Vec<_> = job.sections.iter().map(|s| s.byte_range.clone()).collect();
    // Half a pixel of tolerance: the drawn column width is rounded.
    let width = f64::from(width) + 0.5;
    let shown = ctx.fonts_mut(|fonts| {
        cell_text::wrap(&job.text, &runs, width, max_lines, |run, c| {
            f64::from(fonts.glyph_width(&job.sections[run].format.font_id, c))
        })
    });
    let Some(shown) = shown else { return job };
    let mut out = egui::text::LayoutJob::default();
    for (run, text) in shown {
        let section = &job.sections[run];
        out.append(&text, section.leading_space, section.format.clone());
    }
    out
}

/// A cell's font without the runs of rich text.
fn cell_font_id(face: &crate::worksheet_fonts::CellFont, f: &ResolvedStyle<'_>) -> egui::FontId {
    let size = f.size_pt.map_or(12.0, |pt| argos_core::cellformat::clamp_cell_pt(pt) * 4.0 / 3.0);
    egui::FontId::new(size, face.family.clone())
}

/// A wrapped cell's text before it is put in lines, and whether bold is drawn by a second pass.
fn wrapped_cell_job(
    ctx: &egui::Context,
    text: &str,
    color: Color32,
    f: &ResolvedStyle<'_>,
) -> (egui::text::LayoutJob, bool) {
    if f.rich_text {
        return (rich_cell_layout(ctx, text, color, f), false);
    }
    let face = crate::worksheet_fonts::cell_font(ctx, f);
    let format = egui::TextFormat {
        font_id: cell_font_id(&face, f),
        color,
        italics: face.synthetic_italic,
        underline: if f.underline { Stroke::new(1.0_f32, color) } else { Stroke::NONE },
        strikethrough: if f.strikeout { Stroke::new(1.0_f32, color) } else { Stroke::NONE },
        ..Default::default()
    };
    (egui::text::LayoutJob::single_section(text.to_string(), format), face.synthetic_bold)
}

/// The height all lines of a wrapped cell's text need in `width` pixels, measured on the lines as drawn.
pub(crate) fn wrapped_height(ctx: &egui::Context, text: &str, f: &ResolvedStyle<'_>, width: f32) -> f32 {
    let (job, _) = wrapped_cell_job(ctx, text, Color32::BLACK, f);
    let mut job = wrap_job(ctx, job, width, usize::MAX);
    if !f.rich_text
        && let Some(format) = job.sections.first().map(|s| s.format.clone())
    {
        // The lines of plain text are equally high: lay out as many of one letter, so that a sheet full of
        // different texts does not fill the memory with their layouts.
        let lines = job.text.split('\n').count();
        job = egui::text::LayoutJob::single_section(vec!["x"; lines].join("\n"), format);
    }
    ctx.fonts_mut(|fonts| fonts.layout_job(job)).size().y
}

/// A wrapped cell's text in lines for `width` pixels, as many whole ones as `room` pixels of height take
/// but at least one. `side` is the horizontal alignment. The other value tells whether bold is drawn by a
/// second pass.
fn wrapped_galley(
    ctx: &egui::Context,
    text: &str,
    color: Color32,
    f: &ResolvedStyle<'_>,
    width: f32,
    room: f32,
    side: Align,
) -> (std::sync::Arc<egui::Galley>, bool) {
    let (job, twice) = wrapped_cell_job(ctx, text, color, f);
    let lay_out = |max_lines: usize| {
        let mut wrapped = wrap_job(ctx, job.clone(), width, max_lines);
        wrapped.halign = side;
        ctx.fonts_mut(|fonts| fonts.layout_job(wrapped))
    };
    // egui rounds the height of a line to whole pixels of the screen, so it can be half of one lower.
    let rounded = 0.5 / ctx.pixels_per_point();
    let lowest = ctx.fonts_mut(|fonts| {
        job.sections.iter().map(|s| fonts.row_height(&s.format.font_id)).fold(f32::INFINITY, f32::min) - rounded
    });
    let lowest = lowest.max(1.0);
    let galley = cell_text::whole_lines(f64::from(room), f64::from(lowest), lay_out, |galley| {
        galley.rows.iter().map(|row| f64::from(row.rect().bottom() - galley.rect.top())).collect()
    });
    (galley, twice)
}

/// Draws the text of a cell with Wrap Text on (T753) in as many whole lines as the cell is high,
/// centred in height (Origin's default for wrapped text), from its first line on.
fn wrapped_text(
    ui: &mut egui::Ui,
    rect: Rect,
    salt: impl std::hash::Hash,
    text: &str,
    color: Color32,
    f: &ResolvedStyle<'_>,
) {
    let (side, x) = match f.h_align {
        Some(HAlign::Right) => (Align::RIGHT, rect.right() - WRAP_MARGIN),
        Some(HAlign::Center) => (Align::Center, rect.center().x),
        _ => (Align::LEFT, rect.left() + WRAP_MARGIN),
    };
    let width = rect.width() - 2.0 * WRAP_MARGIN;
    let (galley, twice) = wrapped_galley(ui.ctx(), text, color, f, width, rect.height(), side);
    let centred = (rect.center().y - galley.size().y / 2.0).max(rect.top());
    let y = if f.v_align == Some(VAlign::Top) { rect.top() } else { centred };
    let at = Pos2::new(x, y);
    // What a screen reader (and a test) finds is the whole text, not only the lines in view.
    let seen = galley.rect.translate(at.to_vec2()).intersect(rect);
    let enabled = ui.is_enabled();
    ui.interact(seen, ui.id().with(salt), Sense::hover())
        .widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, enabled, text));
    // Tell the table that the cell uses all its width, as a one-line text too wide for it does, so that
    // nothing that sizes a column to its content makes it narrower.
    ui.expand_to_include_rect(rect);
    let painter = ui.painter().with_clip_rect(ui.clip_rect().intersect(rect));
    for dx in if twice { &[0.0, 0.6][..] } else { &[0.0][..] } {
        painter.add(egui::epaint::TextShape::new(at + vec2(*dx, 0.0), galley.clone(), color));
    }
}

/// Draws `text` in the current layout with the manual format of its cell. egui has no bold
/// face when a system font is unavailable, so that fallback is drawn twice.
/// A cell with Set Data Style > Rich Text on (T208): Origin's label markup (`\\b()`, `\\i()`, `\\u()`,
/// `\\s()`, `\\+()`, `\\-()`, `\\g()`, `\\pN()`, `\\f:Name()`, `\\cN()`, ...) drawn as styled runs in the
/// cell's own font, size and colour.
fn rich_cell_text(ui: &mut egui::Ui, text: &str, color: Color32, f: &ResolvedStyle<'_>) {
    ui.label(rich_cell_layout(ui.ctx(), text, color, f));
}

pub(crate) fn rich_cell_layout(
    ctx: &egui::Context,
    text: &str,
    color: Color32,
    f: &ResolvedStyle<'_>,
) -> egui::text::LayoutJob {
    let base = f.size_pt.map_or(12.0, |pt| argos_core::cellformat::clamp_cell_pt(pt) * 4.0 / 3.0);
    let mut job = egui::text::LayoutJob::default();
    for run in argos_plot::markup::parse(text) {
        let style = ResolvedStyle {
            bold: f.bold || run.bold,
            italic: f.italic || run.italic,
            font: run.family.as_deref().or(f.font),
            ..*f
        };
        let face = crate::worksheet_fonts::cell_font(ctx, &style);
        let size = (base * run.scale as f32).max(4.0);
        let run_color = run.color.map_or(color, |c| Color32::from_rgba_unmultiplied(c.r, c.g, c.b, c.a));
        let line = egui::Stroke::new(1.0_f32, run_color);
        let format = egui::TextFormat {
            font_id: egui::FontId::new(size, face.family),
            color: run_color,
            italics: face.synthetic_italic,
            underline: if f.underline || run.underline { line } else { egui::Stroke::NONE },
            strikethrough: if f.strikeout || run.strikeout { line } else { egui::Stroke::NONE },
            valign: if run.rise > 0.0 {
                egui::Align::TOP
            } else if run.rise < 0.0 {
                egui::Align::BOTTOM
            } else {
                egui::Align::Center
            },
            ..Default::default()
        };
        job.append(&run.text, 0.0, format);
    }
    job
}

fn header_text(ui: &mut egui::Ui, text: &str, color: Color32, style: &ResolvedStyle<'_>) {
    if style.font.is_some() || style.size_pt.is_some() {
        formatted_text(ui, text, color, style);
    } else {
        ui.label(RichText::new(text).color(color));
    }
}

/// The room a cell's text leaves free beside it.
const CELL_TEXT_PAD: f32 = 4.0;

/// The text of a cell with its font, size, italic and underline.
fn styled_text(ui: &egui::Ui, text: &str, color: Color32, f: &ResolvedStyle<'_>) -> (RichText, bool) {
    let face = crate::worksheet_fonts::cell_font(ui.ctx(), f);
    let mut rich = RichText::new(text).color(color).family(face.family);
    if let Some(pt) = f.size_pt {
        // Cell formats store physical points; egui uses logical 96-dpi pixels.
        rich = rich.size(argos_core::cellformat::clamp_cell_pt(pt) * 4.0 / 3.0);
    }
    if face.synthetic_italic {
        rich = rich.italics();
    }
    if f.underline {
        rich = rich.underline();
    }
    if f.strikeout {
        rich = rich.strikethrough();
    }
    (rich, face.synthetic_bold)
}

/// How wide the text is in one line.
fn text_width(ui: &egui::Ui, text: &str, f: &ResolvedStyle<'_>) -> f32 {
    let (rich, _) = styled_text(ui, text, Color32::BLACK, f);
    let job = egui::WidgetText::from(rich).into_galley(
        ui,
        Some(egui::TextWrapMode::Extend),
        f32::INFINITY,
        egui::TextStyle::Body,
    );
    job.size().x
}

/// As many "#" signs as fill a cell `width` pixels wide.
fn hash_signs(ui: &egui::Ui, f: &ResolvedStyle<'_>, width: f32) -> String {
    let one = text_width(ui, "#", f).max(1.0);
    "#".repeat((((width - CELL_TEXT_PAD) / one).floor() as usize).max(1))
}

/// One line that does not fit its cell, as Format Cells > Ellipsis says: cut at the edge (None)
/// or a cell full of "#" signs. It starts at the left, so what shows of a number is its start.
/// The cell still carries the whole text for screen readers.
fn overflowing_text(ui: &mut egui::Ui, rect: Rect, text: &str, color: Color32, f: &ResolvedStyle<'_>) {
    let painted = if f.ellipsis == Ellipsis::Hashes { hash_signs(ui, f, rect.width()) } else { text.to_owned() };
    let (rich, bold) = styled_text(ui, &painted, color, f);
    let enabled = ui.is_enabled();
    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
        ui.add_space(CELL_TEXT_PAD / 2.0);
        ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Extend);
        let clip = ui.clip_rect().intersect(rect);
        ui.set_clip_rect(clip);
        let (pos, galley, response) = egui::Label::new(rich).selectable(false).layout_in_ui(ui);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, enabled, text));
        if ui.is_rect_visible(response.rect) {
            for dx in [0.0, 0.6].iter().take(if bold { 2 } else { 1 }) {
                ui.painter().add(egui::epaint::TextShape::new(pos + vec2(*dx, 0.0), galley.clone(), color));
            }
        }
    });
}

fn formatted_text(ui: &mut egui::Ui, text: &str, color: Color32, f: &ResolvedStyle<'_>) {
    let (rich, synthetic_bold) = styled_text(ui, text, color, f);
    if !synthetic_bold {
        ui.label(rich);
        return;
    }
    let enabled = ui.is_enabled();
    let (pos, galley, response) = egui::Label::new(rich).selectable(false).layout_in_ui(ui);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, enabled, text));
    if ui.is_rect_visible(response.rect) {
        for dx in [0.0, 0.6] {
            ui.painter().add(egui::epaint::TextShape::new(pos + vec2(dx, 0.0), galley.clone(), color));
        }
    }
}

/// Longest note shown in the hover popup (tooltips cannot scroll): lines and characters.
const NOTE_POPUP_LINES: usize = 20;
const NOTE_POPUP_CHARS: usize = 1500;

/// The note (or a long value in Insert Variables) as the hover popup shows it: cut to about 20 lines / 1,500 characters, ending with "…".
pub(crate) fn popup_text(note: &str) -> String {
    let mut out = String::new();
    for (i, line) in note.lines().enumerate() {
        let used = out.chars().count();
        if i >= NOTE_POPUP_LINES || used >= NOTE_POPUP_CHARS {
            out.push('…');
            return out;
        }
        if i > 0 {
            out.push('\n');
        }
        let room = NOTE_POPUP_CHARS - out.chars().count();
        if line.chars().count() > room {
            out.extend(line.chars().take(room));
            out.push('…');
            return out;
        }
        out.push_str(line);
    }
    out
}

/// Width limit of the note popup; longer lines wrap.
const NOTE_POPUP_WIDTH: f32 = 300.0;
/// The note tab: a small filled triangle in the upper-right corner of a noted cell. Argos's own
/// look (a dark red, as the comment marker of common spreadsheets); Origin's is unmeasured.
const NOTE_TAB: Color32 = Color32::from_rgb(192, 0, 0);
const NOTE_TAB_SIZE: f32 = 7.0;

fn paint_note_tab(ui: &egui::Ui, rect: Rect) {
    let (x, y) = (rect.right() - 1.0, rect.top() + 1.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![Pos2::new(x - NOTE_TAB_SIZE, y), Pos2::new(x, y), Pos2::new(x, y + NOTE_TAB_SIZE)],
        NOTE_TAB,
        Stroke::NONE,
    ));
}

/// The formula tab (T631): a small filled triangle in the upper-left corner of a cell that holds a cell formula, in
/// blue so it is told apart from the red note tab on the right. Argos's own look (Origin 2016 has no cell formulas).
const FORMULA_TAB: Color32 = Color32::from_rgb(40, 90, 200);
const FORMULA_TAB_SIZE: f32 = 6.0;

fn paint_formula_tab(ui: &egui::Ui, rect: Rect) {
    let (x, y) = (rect.left() + 1.0, rect.top() + 1.0);
    ui.painter().add(egui::Shape::convex_polygon(
        vec![Pos2::new(x, y), Pos2::new(x + FORMULA_TAB_SIZE, y), Pos2::new(x, y + FORMULA_TAB_SIZE)],
        FORMULA_TAB,
        Stroke::NONE,
    ));
}

/// The hover text of a formula cell (T631): its formula with the `=` it was typed with.
fn formula_hover(sheet: &Worksheet, column: ColumnId, row: usize) -> Option<String> {
    sheet.cell_formulas.iter().find(|f| f.column == column && f.row == row).map(|f| format!("={}", f.formula))
}

/// The text a cell is edited with: for numbers the shortest text that reads back as exactly the
/// same value (the grid shows a rounded version, which would lose digits), empty for a missing
/// value or a row beyond the data.
fn editor_text(column: &Column, row: usize) -> String {
    match &column.data {
        argos_core::ColumnData::Numeric(v) => match v.get(row) {
            Some(x) if !x.is_nan() => format!("{x:?}"),
            _ => String::new(),
        },
        argos_core::ColumnData::Text(v) => v.get(row).cloned().unwrap_or_default(),
        argos_core::ColumnData::Mixed { numbers, .. } => match (column.data.text_cell(row), numbers.get(row)) {
            (Some(t), _) => t.to_string(),
            (None, Some(x)) if !x.is_nan() => format!("{x:?}"),
            _ => String::new(),
        },
    }
}

fn start_editing(state: &mut BookUi, column: &Column, row: usize) {
    let text = editor_text(column, row);
    state.editing_original = text.clone();
    state.editing = Some((column.id, row, text));
    state.focus_editor = true;
}

/// A replacement edit already holds its first typed characters. Reusing an earlier caret
/// (often at zero after Escape/Home) would insert the next character before them. Reset only
/// when opening an editor; cursor movement and text selection remain intact while editing.
fn fresh_editor_state(ctx: &egui::Context, id: egui::Id, text: &str) {
    let mut editor = egui::text_edit::TextEditState::default();
    editor.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(text.chars().count()))));
    editor.store(ctx, id);
}

/// Whether an open editor no longer has the keyboard, which `typing` remembers it had. `lost_focus()` alone is not
/// enough: a click on a cell drawn after the editor gives the keyboard to the grid once the editor has been drawn, and
/// in the next frame egui no longer knows that it had it.
fn left_editor(response: &egui::Response, typing: &mut Option<egui::Id>) -> bool {
    let had = *typing == Some(response.id);
    let has = response.has_focus();
    if has {
        *typing = Some(response.id);
    } else if had {
        *typing = None;
    }
    response.lost_focus() || had && !has
}

fn take_edit_step(ui: &mut egui::Ui) -> Option<(isize, isize)> {
    ui.input_mut(|i| {
        let mut step = None;
        for (key, shift, delta) in [
            (egui::Key::Tab, true, (-1, 0)),
            (egui::Key::Tab, false, (1, 0)),
            (egui::Key::Enter, true, (0, -1)),
            (egui::Key::Enter, false, (0, 1)),
            (egui::Key::ArrowUp, false, (0, -1)),
            (egui::Key::ArrowDown, false, (0, 1)),
        ] {
            let hit = i.events.iter().any(|e| {
                matches!(e, egui::Event::Key { key: k, pressed: true, modifiers, .. }
                    if *k == key && modifiers.shift == shift && !modifiers.command && !modifiers.alt)
            });
            if hit {
                step.get_or_insert(delta);
            }
        }
        if step.is_some() {
            i.events.retain(|e| {
                !matches!(e, egui::Event::Key { key, .. }
                    if matches!(key, egui::Key::Tab | egui::Key::Enter | egui::Key::ArrowUp | egui::Key::ArrowDown))
            });
        }
        step
    })
}

fn edit_cell(ui: &mut egui::Ui, state: &mut BookUi, sheet: &Worksheet, book_id: WindowId, actions: &mut Vec<Action>) {
    // Ctrl+Enter stores the text in every cell of the selected block and keeps the block, as in
    // a spreadsheet.
    let fill = ui.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, egui::Key::Enter));
    // Enter, Tab and Up/Down leave the cell and move on; Left/Right stay in the text. They are
    // taken before the text field sees them.
    let step = take_edit_step(ui);
    let Some((column, row, text)) = &mut state.editing else {
        return;
    };
    state.editor_drawn = true;
    // Not from `ui.id()`: that changes when the first row gets a height of its own (`worksheet_rows`), and egui
    // would then take the keyboard from the editor without telling it, so that nothing stored its text (T819).
    let editor = egui::Id::new(("cell_editor", book_id, column.0, *row));
    if state.focus_editor {
        fresh_editor_state(ui.ctx(), editor, text);
    }
    // Keep egui's Tab focus traversal out of the editor. We commit and return focus to the
    // grid ourselves; otherwise a later widget can steal that focus during the same frame.
    let response = ui.add(
        egui::TextEdit::singleline(text)
            .id(editor)
            .lock_focus(true)
            .frame(false)
            .desired_width(f32::INFINITY)
            .margin(vec2(2.0, 0.0)),
    );
    if state.focus_editor {
        response.request_focus();
        state.focus_editor = false;
    }
    let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
    if cancel {
        state.editing = None;
    } else if fill {
        actions.push(Action::Cells { book: book_id, op: CellOp::Fill(text.clone()) });
        state.editing = None;
    } else if left_editor(&response, &mut state.typing) || step.is_some() {
        let (column, row) = (*column, *row);
        if *text != state.editing_original {
            actions.push(Action::SetCell { column, row, text: text.clone() });
        }
        state.editing = None;
        let in_block = match (step, sheet.column_index(column)) {
            (Some((dx, dy)), Some(position)) => state.step_in_block((position, row), dx, dy, sheet),
            _ => false,
        };
        if let (false, Some((dx, dy)), Some(position)) = (in_block, step, sheet.column_index(column)) {
            let last_col = sheet.columns.len().saturating_sub(1);
            let to = visible_cell(
                sheet,
                (position, row),
                (
                    position.saturating_add_signed(dx).min(last_col),
                    row.saturating_add_signed(dy).min(shown_rows(sheet) - 1),
                ),
                shown_rows(sheet) - 1,
            );
            state.select_cells(sheet, to, to);
            state.reveal = 4;
            state.focus_grid = true;
        }
    }
    if state.editing.is_none() {
        state.focus_grid = true;
        if let Some(grid) = state.grid {
            ui.memory_mut(|m| m.request_focus(grid));
        }
    }
}

// ----- the keyboard ------------------------------------------------------------------------------

/// A key that moves the active cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NavKey {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
}

impl NavKey {
    fn of(key: egui::Key) -> Option<NavKey> {
        Some(match key {
            egui::Key::ArrowUp => NavKey::Up,
            egui::Key::ArrowDown => NavKey::Down,
            egui::Key::ArrowLeft => NavKey::Left,
            egui::Key::ArrowRight => NavKey::Right,
            egui::Key::Home => NavKey::Home,
            egui::Key::End => NavKey::End,
            egui::Key::PageUp => NavKey::PageUp,
            egui::Key::PageDown => NavKey::PageDown,
            _ => return None,
        })
    }
}

/// Where a navigation key takes the active cell (column position, row). `lens` has the number of
/// values of each column, `max_row` is the last row the cursor may enter (the spare rows below
/// the data), `page` the number of rows in the view.
pub fn nav_target(
    key: NavKey,
    ctrl: bool,
    from: (usize, usize),
    lens: &[usize],
    max_row: usize,
    page: usize,
) -> (usize, usize) {
    let (col, row) = from;
    let last_col = lens.len().saturating_sub(1);
    let last_data = |c: usize| lens.get(c).copied().unwrap_or(0).saturating_sub(1);
    let (col, row) = match (key, ctrl) {
        (NavKey::Up, false) => (col, row.saturating_sub(1)),
        (NavKey::Down, false) => (col, row + 1),
        (NavKey::Left, false) => (col.saturating_sub(1), row),
        (NavKey::Right, false) => (col + 1, row),
        (NavKey::Up, true) => (col, 0),
        (NavKey::Down, true) => (col, last_data(col)),
        (NavKey::Left, true) => (0, row),
        (NavKey::Right, true) => (last_col, row),
        (NavKey::Home, false) => (0, row),
        (NavKey::End, false) => (last_col, row),
        (NavKey::Home, true) => (0, 0),
        (NavKey::End, true) => (last_col, last_data(last_col)),
        (NavKey::PageUp, _) => (col, row.saturating_sub(page)),
        (NavKey::PageDown, _) => (col, row + page),
    };
    (col.min(last_col), row.min(max_row))
}

/// The column position the cursor ends on when a key aimed at `to` and the column there is
/// hidden: the next visible column in the direction of travel, else the one before it, else the
/// column it started in.
pub fn skip_hidden(sheet: &Worksheet, from: usize, to: usize) -> usize {
    let visible = |i: usize| sheet.columns.get(i).is_some_and(|c| !c.hidden);
    if visible(to) {
        return to;
    }
    let forward = to >= from;
    let first = |forward: bool| -> Option<usize> {
        if forward { (to..sheet.columns.len()).find(|i| visible(*i)) } else { (0..=to).rev().find(|i| visible(*i)) }
    };
    first(forward).or_else(|| first(!forward)).unwrap_or(from)
}

/// Skips filter-hidden rows, favouring the direction of travel and staying within the target
/// range. Rows beyond the stored filter remain visible, including the spare entry rows.
fn skip_filtered(sheet: &Worksheet, from: usize, to: usize, max_row: usize) -> usize {
    let to = to.min(max_row);
    if sheet.row_shown(to) {
        return to;
    }
    let find = |forward| {
        if forward {
            (to..=max_row).find(|r| sheet.row_shown(*r))
        } else {
            (0..=to).rev().find(|r| sheet.row_shown(*r))
        }
    };
    find(to >= from).or_else(|| find(to < from)).unwrap_or(from)
}

fn visible_cell(sheet: &Worksheet, from: (usize, usize), to: (usize, usize), max_row: usize) -> (usize, usize) {
    (skip_hidden(sheet, from.0, to.0), skip_filtered(sheet, from.1, to.1, max_row))
}

/// The keys Argos takes from spreadsheet programs such as Excel (none of them is bound in Origin's
/// worksheet): Ctrl+A selects the sheet, Ctrl+Space the columns and Shift+Space the rows of the
/// selection, Ctrl+Page Up and Ctrl+Page Down step through the sheet tabs, Ctrl+Plus inserts and
/// Ctrl+Minus deletes at the selection, and Backspace empties the active cell and starts editing it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SheetKey {
    SelectAll,
    SelectColumns,
    SelectRows,
    PrevSheet,
    NextSheet,
    Insert,
    Delete,
    ClearAndEdit,
}

impl SheetKey {
    fn of(key: egui::Key, m: egui::Modifiers) -> Option<SheetKey> {
        use egui::Key;
        let (ctrl, shift) = (m.command, m.shift);
        Some(match key {
            Key::A if ctrl && !shift => SheetKey::SelectAll,
            Key::Space if ctrl && !shift => SheetKey::SelectColumns,
            Key::Space if shift && !ctrl => SheetKey::SelectRows,
            Key::PageUp if ctrl && !shift => SheetKey::PrevSheet,
            Key::PageDown if ctrl && !shift => SheetKey::NextSheet,
            // Ctrl++ is Ctrl+Shift+= on most keyboards; the number pad has a key of its own.
            Key::Plus if ctrl => SheetKey::Insert,
            Key::Equals if ctrl && shift => SheetKey::Insert,
            Key::Minus if ctrl && !shift => SheetKey::Delete,
            Key::Backspace if !ctrl && !shift => SheetKey::ClearAndEdit,
            _ => return None,
        })
    }
}

/// The span of columns (positions) and rows a selection covers, for Ctrl+Space and Shift+Space.
fn sel_span(state: &BookUi, sheet: &Worksheet) -> Option<((usize, usize), (usize, usize))> {
    let last_col = sheet.columns.len().checked_sub(1)?;
    let last_row = sheet.row_count().saturating_sub(1);
    Some(match &state.sel {
        Sel::None | Sel::Label { .. } => return None,
        Sel::Cells { anchor, end } => {
            ((anchor.0.min(end.0), anchor.0.max(end.0)), (anchor.1.min(end.1), anchor.1.max(end.1)))
        }
        Sel::Rows { anchor, end } => ((0, last_col), (*anchor.min(end), *anchor.max(end))),
        Sel::All => ((0, last_col), (0, last_row)),
        Sel::Columns => {
            let positions: Vec<usize> = state.selected.iter().filter_map(|id| sheet.column_index(*id)).collect();
            ((*positions.iter().min()?, *positions.iter().max()?), (0, last_row))
        }
    })
}

/// Handles the keys of the active worksheet when no text field has the keyboard: the arrows, Tab,
/// Enter, Home, End and the page keys move the active cell (with Shift they extend the block),
/// F2 and typing start editing, and the spreadsheet keys of [`SheetKey`] select, switch sheets,
/// insert, delete or empty a cell. Returns true when keys were taken.
pub fn handle_keys(
    ctx: &egui::Context,
    doc: &Document,
    book_id: WindowId,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) -> bool {
    let Some(book) = doc.project().workbook(book_id) else { return false };
    let sheet_index = book.active_sheet.min(book.sheets.len().saturating_sub(1));
    let sheet_count = book.sheets.len();
    let Some(sheet) = book.sheets.get(sheet_index) else {
        return false;
    };
    if state.editing.is_some() || state.editing_label.is_some() {
        return false;
    }
    if matches!(state.sel, Sel::Label { .. }) {
        return handle_label_keys(ctx, sheet, book_id, sheet_index, sheet_count, state, actions);
    }
    // An empty sheet has no cells to move through, but Ctrl+Page Up and Down still leave it.
    if sheet.columns.is_empty() {
        let (prev, next) = ctx.input_mut(|i| {
            (
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::PageUp),
                i.consume_key(egui::Modifiers::COMMAND, egui::Key::PageDown),
            )
        });
        let to =
            if prev { sheet_index.checked_sub(1) } else { Some(sheet_index + 1).filter(|i| next && *i < sheet_count) };
        if let Some(to) = to {
            actions.push(Action::SelectSheet { book: book_id, sheet: to });
        }
        return prev || next;
    }
    let max_row = shown_rows(sheet) - 1;
    let lens: Vec<usize> = sheet.columns.iter().map(Column::len).collect();
    let events = ctx.input(|i| i.events.clone());
    let mut taken = false;
    let mut consumed: Vec<egui::Key> = Vec::new();
    let mut typed = String::new();
    let mut edit_start = false;
    let mut clear_start = false;
    // Shift+Space also arrives as a typed space, which must not start editing.
    let mut space_taken = false;
    for event in &events {
        match event {
            egui::Event::Key { key, pressed: true, modifiers, .. } => {
                if modifiers.alt {
                    continue;
                }
                let ctrl = modifiers.command;
                let shift = modifiers.shift;
                if let Some(sheet_key) = SheetKey::of(*key, *modifiers) {
                    match sheet_key {
                        SheetKey::SelectAll => state.select_all(sheet),
                        SheetKey::SelectColumns | SheetKey::SelectRows => {
                            space_taken = true;
                            let Some(((c0, c1), (r0, r1))) = sel_span(state, sheet) else {
                                consumed.push(*key);
                                taken = true;
                                continue;
                            };
                            if sheet_key == SheetKey::SelectColumns {
                                state.sel = Sel::Columns;
                                state.selected = sheet.columns[c0..=c1].iter().map(|c| c.id).collect();
                            } else {
                                state.select_rows(r0, r1);
                            }
                            state.active = None;
                        }
                        SheetKey::PrevSheet | SheetKey::NextSheet => {
                            let to = if sheet_key == SheetKey::PrevSheet {
                                sheet_index.checked_sub(1)
                            } else {
                                Some(sheet_index + 1).filter(|i| *i < sheet_count)
                            };
                            if let Some(to) = to {
                                actions.push(Action::SelectSheet { book: book_id, sheet: to });
                            }
                        }
                        SheetKey::Insert | SheetKey::Delete => {
                            if state.sel != Sel::None {
                                let op = if sheet_key == SheetKey::Insert { CellOp::Insert } else { CellOp::Delete };
                                actions.push(Action::Cells { book: book_id, op });
                            }
                        }
                        SheetKey::ClearAndEdit => clear_start = true,
                    }
                    consumed.push(*key);
                    taken = true;
                    continue;
                }
                // In a block of several cells Enter and Tab move the active cell inside it.
                if !ctrl && matches!(key, egui::Key::Tab | egui::Key::Enter) {
                    let step = if shift { -1 } else { 1 };
                    let (dx, dy) = if *key == egui::Key::Tab { (step, 0) } else { (0, step) };
                    if let Some(from) = state.active_cell()
                        && state.step_in_block(from, dx, dy, sheet)
                    {
                        consumed.push(*key);
                        taken = true;
                        continue;
                    }
                }
                // The cell the move starts from: the moving corner when extending, the active
                // cell otherwise.
                let origin = |extend: bool| -> Option<(usize, usize)> {
                    let last_col = sheet.columns.len() - 1;
                    Some(match &state.sel {
                        Sel::Cells { anchor, end } => {
                            if extend {
                                *end
                            } else {
                                *anchor
                            }
                        }
                        Sel::Columns => {
                            let c = state.selected.last().and_then(|id| sheet.column_index(*id))?;
                            (c.min(last_col), 0)
                        }
                        Sel::Rows { end, .. } => (0, *end),
                        Sel::All => (0, 0),
                        Sel::None | Sel::Label { .. } => return None,
                    })
                };
                let (target, extend): (Option<(usize, usize)>, bool) = if let Some(nav) = NavKey::of(*key) {
                    if ctrl && matches!(nav, NavKey::PageUp | NavKey::PageDown) {
                        continue;
                    }
                    let from = origin(shift);
                    match from {
                        // Nothing selected yet: the first key press selects the first cell.
                        None => (Some(visible_cell(sheet, (0, 0), (0, 0), max_row)), false),
                        Some(from) => {
                            let to = nav_target(nav, ctrl, from, &lens, max_row, state.page_rows.max(1));
                            let limit = if ctrl && matches!(nav, NavKey::Down | NavKey::End) {
                                lens.get(to.0).copied().unwrap_or(0).saturating_sub(1).min(max_row)
                            } else {
                                max_row
                            };
                            (Some(visible_cell(sheet, from, to, limit)), shift)
                        }
                    }
                } else if ctrl {
                    continue;
                } else {
                    match key {
                        egui::Key::Tab => {
                            let nav = if shift { NavKey::Left } else { NavKey::Right };
                            let from = origin(false).unwrap_or((0, 0));
                            let to = nav_target(nav, false, from, &lens, max_row, 1);
                            (Some(visible_cell(sheet, from, to, max_row)), false)
                        }
                        egui::Key::Enter => {
                            let nav = if shift { NavKey::Up } else { NavKey::Down };
                            let from = origin(false).unwrap_or((0, 0));
                            (
                                Some(visible_cell(
                                    sheet,
                                    from,
                                    nav_target(nav, false, from, &lens, max_row, 1),
                                    max_row,
                                )),
                                false,
                            )
                        }
                        egui::Key::F2 => {
                            edit_start = true;
                            consumed.push(*key);
                            taken = true;
                            continue;
                        }
                        _ => continue,
                    }
                };
                consumed.push(*key);
                taken = true;
                let Some(to) = target else { continue };
                if extend && let Sel::Cells { anchor, .. } = state.sel {
                    state.select_cells(sheet, anchor, to);
                } else {
                    state.select_cells(sheet, to, to);
                }
                state.reveal = 4;
            }
            egui::Event::Text(text) => typed.push_str(text),
            _ => {}
        }
    }
    let mut typed: String = typed.chars().filter(|c| !c.is_control()).collect();
    if space_taken {
        typed = typed.replacen(' ', "", 1);
    }
    // Typing into the active cell (of a block, the cell where it started) replaces what it holds;
    // F2 keeps it; Backspace starts from an empty cell (storing it empties the cell).
    if let Some(active) = state.active_cell()
        && (edit_start || clear_start || !typed.is_empty())
        && let Some(column) = sheet.columns.get(active.0)
    {
        // Format Cells > Disable Editing stops typing; Delete and Paste still change the cell.
        if !column.is_locked() && !drawn_style(sheet, column.id, active.1, state).read_only {
            start_editing(state, column, active.1);
            if !edit_start && let Some(editing) = &mut state.editing {
                editing.2 = typed.clone();
            }
            state.reveal = 4;
        }
        taken = true;
    }
    if taken {
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Key { key, .. } => !consumed.contains(key),
                egui::Event::Text(_) => typed.is_empty() && !space_taken,
                _ => true,
            })
        });
        ctx.request_repaint();
    }
    taken
}

fn handle_label_keys(
    ctx: &egui::Context,
    sheet: &Worksheet,
    book: WindowId,
    sheet_index: usize,
    sheet_count: usize,
    state: &mut BookUi,
    actions: &mut Vec<Action>,
) -> bool {
    let events = ctx.input(|i| i.events.clone());
    let mut consumed = Vec::new();
    let mut text = String::new();
    let mut edit = false;
    let mut clear = false;
    for event in &events {
        match event {
            egui::Event::Text(t) => text.push_str(t),
            egui::Event::Key { key, pressed: true, modifiers, .. } if !modifiers.alt => {
                if modifiers.command {
                    match SheetKey::of(*key, *modifiers) {
                        Some(SheetKey::SelectAll) => state.select_all(sheet),
                        Some(SheetKey::SelectColumns) => {
                            state.sel = Sel::Columns;
                            text.clear();
                        }
                        Some(SheetKey::PrevSheet | SheetKey::NextSheet) => {
                            let to = if *key == egui::Key::PageUp {
                                sheet_index.checked_sub(1)
                            } else {
                                Some(sheet_index + 1).filter(|i| *i < sheet_count)
                            };
                            if let Some(sheet) = to {
                                actions.push(Action::SelectSheet { book, sheet });
                            }
                        }
                        _ => continue,
                    }
                } else {
                    let delta = match key {
                        egui::Key::ArrowLeft => Some((-1, 0)),
                        egui::Key::ArrowRight => Some((1, 0)),
                        egui::Key::ArrowUp => Some((0, -1)),
                        egui::Key::ArrowDown => Some((0, 1)),
                        egui::Key::Tab => Some((if modifiers.shift { -1 } else { 1 }, 0)),
                        egui::Key::Enter => Some((0, if modifiers.shift { -1 } else { 1 })),
                        egui::Key::F2 => {
                            edit = true;
                            None
                        }
                        egui::Key::Backspace => {
                            clear = true;
                            None
                        }
                        _ => continue,
                    };
                    if let (Some((dx, dy)), Sel::Label { column, row }) = (delta, state.sel.clone()) {
                        move_label(state, sheet, column, &row, dx, dy);
                    }
                }
                consumed.push(*key);
            }
            _ => {}
        }
    }
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    if (edit || clear || !text.is_empty())
        && let Sel::Label { column, row } = &state.sel
        && let Some(column) = sheet.column(*column)
    {
        if *row == LabelRow::Formula {
            actions.push(Action::SetColumnValues(column.id));
        } else {
            start_editing_label(state, column, &row.clone(), if edit { None } else { Some(text.clone()) });
        }
    }
    let taken = !consumed.is_empty() || !text.is_empty();
    if taken {
        ctx.input_mut(|i| {
            i.events.retain(|e| match e {
                egui::Event::Key { key, .. } => !consumed.contains(key),
                egui::Event::Text(_) => text.is_empty(),
                _ => true,
            })
        });
        ctx.request_repaint();
    }
    taken
}

/// A small colored square, used in menus and lists to show a plot color.
pub fn color_swatch(ui: &mut egui::Ui, color: argos_core::Color) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(12.0, 12.0), Sense::hover());
    ui.painter().rect_filled(rect, 2.0, Color32::from_rgba_unmultiplied(color.r, color.g, color.b, color.a));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn popup_text_is_cut_by_lines_and_by_characters() {
        assert_eq!(popup_text("short"), "short");
        let lines: String = (0..30).map(|i| i.to_string()).collect::<Vec<_>>().join("\n");
        let cut = popup_text(&lines);
        assert_eq!(cut.lines().count(), 20);
        assert!(cut.ends_with('…'));
        let wide = "x".repeat(5000);
        let cut = popup_text(&wide);
        assert_eq!(cut.chars().count(), 1501);
        assert!(cut.ends_with('…'));
        assert_eq!(popup_text(&"y".repeat(1500)).chars().count(), 1500);
    }
    use argos_core::{ColumnData, Designation, Project};

    fn sheet() -> Worksheet {
        let mut p = Project::new();
        let b = p.add_workbook("t");
        for (d, v) in [
            (Designation::X, vec![1.0, 2.0, 3.0]),
            (Designation::Y, vec![4.0, 5.0, 6.0, 7.0]),
            (Designation::Y, vec![8.0]),
            (Designation::X, vec![9.0, 9.0]),
            (Designation::Y, vec![1.0, 2.0]),
        ] {
            p.add_column(b, 0, d, ColumnData::numeric(v)).unwrap();
        }
        p.workbook(b).unwrap().sheet().clone()
    }

    fn split(ws: &Worksheet, data_rows: usize, w: f32, h: f32) -> (usize, Vec<usize>) {
        frozen_split(ws, data_rows, vec2(w, h), 80.0, None, &|_| 67.0)
    }

    #[test]
    fn the_frozen_split_counts_visible_columns_and_clamps_to_the_body() {
        let mut ws = sheet();
        ws.frozen = argos_core::Frozen { rows: 3, columns: 2 };
        assert_eq!(split(&ws, 40, 1000.0, 800.0), (3, vec![0, 1]));
        ws.columns[0].hidden = true;
        assert_eq!(split(&ws, 40, 1000.0, 800.0), (3, vec![1, 2]), "hidden columns are not counted");
        ws.columns[0].hidden = false;
        // The frozen rows leave three rows of the body to scroll.
        assert_eq!(split(&ws, 40, 1000.0, 80.0 + 16.0 * 4.0).0, 1);
        assert_eq!(split(&ws, 40, 1000.0, 80.0 + 16.0 * 3.0).0, 0);
        assert_eq!(split(&ws, 40, 1000.0, 50.0).0, 0, "a body shorter than the head freezes no row");
        // Spare entry rows are not frozen.
        assert_eq!(split(&ws, 2, 1000.0, 800.0).0, 2);
        // The frozen block (the row header and the columns) takes at most half of the width.
        assert_eq!(split(&ws, 40, 440.0, 800.0).1, vec![0, 1]);
        assert_eq!(split(&ws, 40, 430.0, 800.0).1, vec![0], "84 + 2 * 67 is over half of 430");
        assert_eq!(split(&ws, 40, 300.0, 800.0).1, Vec::<usize>::new(), "84 + 67 is over half of 300");
        // The setting itself is never changed by the clamp.
        assert_eq!(ws.frozen, argos_core::Frozen { rows: 3, columns: 2 });
        ws.frozen = argos_core::Frozen::default();
        assert_eq!(split(&ws, 40, 1000.0, 800.0), (0, vec![]));
    }

    fn counts(ws: &Worksheet, sel: Sel) -> Result<(u8, u8), &'static str> {
        let mut state = BookUi::default();
        match &sel {
            Sel::Cells { anchor, end } => state.select_cells(ws, *anchor, *end),
            Sel::Columns => unreachable!("use counts_of_columns"),
            other => state.sel = other.clone(),
        }
        freeze_counts(&state, ws).map(|f| (f.rows, f.columns))
    }

    #[test]
    fn freeze_counts_follow_origins_d4_rule_in_displayed_rows_and_visible_columns() {
        let ws = sheet();
        let cell = |c, r| Sel::Cells { anchor: (c, r), end: (c, r) };
        assert_eq!(counts(&ws, cell(3, 2)), Ok((2, 3)), "the cell D3 freezes 2 rows and 3 columns");
        // The top left of a block counts.
        assert_eq!(counts(&ws, Sel::Cells { anchor: (4, 3), end: (2, 1) }), Ok((1, 2)));
        // A whole row freezes rows only, a whole column columns only.
        assert_eq!(counts(&ws, Sel::Rows { anchor: 3, end: 3 }), Ok((3, 0)));
        assert_eq!(counts(&ws, Sel::Rows { anchor: 3, end: 1 }), Ok((1, 0)));
        let state =
            BookUi { sel: Sel::Columns, selected: vec![ws.columns[3].id, ws.columns[2].id], ..Default::default() };
        assert_eq!(freeze_counts(&state, &ws).map(|f| (f.rows, f.columns)), Ok((0, 2)));
        // Hidden columns and filtered rows do not count.
        let mut hidden = sheet();
        hidden.columns[1].hidden = true;
        assert_eq!(counts(&hidden, cell(3, 2)), Ok((2, 2)));
        let filtered = filtered_sheet(vec![false, true, false, true, false]);
        assert_eq!(counts(&filtered, cell(1, 3)), Ok((1, 1)), "only row 2 is shown above row 4");
        assert_eq!(counts(&filtered, Sel::Rows { anchor: 3, end: 3 }), Ok((1, 0)));
        // Nothing above or left, or nothing suitable selected.
        assert!(counts(&ws, cell(0, 0)).unwrap_err().contains("Nothing to freeze"));
        assert!(counts(&ws, Sel::Rows { anchor: 0, end: 0 }).is_err());
        for sel in [Sel::None, Sel::All, Sel::Label { column: ws.columns[0].id, row: LabelRow::Units }] {
            assert!(counts(&ws, sel).unwrap_err().contains("Select a cell"));
        }
    }

    #[test]
    fn freeze_counts_accept_an_index_up_to_ten_and_refuse_more() {
        let ws = sheet();
        assert_eq!(counts(&ws, Sel::Rows { anchor: 9, end: 9 }), Ok((9, 0)), "index 10");
        assert!(counts(&ws, Sel::Rows { anchor: 10, end: 10 }).unwrap_err().contains("1 to 10"));
        let mut wide = sheet();
        for i in 0..8 {
            let mut c = wide.columns[0].clone();
            c.id = ColumnId(1000 + i);
            wide.columns.push(c);
        }
        assert_eq!(counts(&wide, Sel::Cells { anchor: (9, 1), end: (9, 1) }), Ok((1, 9)));
        assert!(counts(&wide, Sel::Cells { anchor: (10, 1), end: (10, 1) }).is_err());
    }

    #[test]
    fn the_cursor_steps_over_hidden_columns_in_the_direction_it_travels() {
        let mut ws = sheet();
        ws.columns[1].hidden = true;
        ws.columns[2].hidden = true;
        assert_eq!(skip_hidden(&ws, 0, 1), 3, "right: the next visible column");
        assert_eq!(skip_hidden(&ws, 3, 2), 0, "left: back to the visible column before");
        assert_eq!(skip_hidden(&ws, 0, 0), 0);
        ws.columns[3].hidden = true;
        ws.columns[4].hidden = true;
        assert_eq!(skip_hidden(&ws, 0, 1), 0, "nothing visible further right: stay");
    }

    fn filtered_sheet(keep: Vec<bool>) -> Worksheet {
        let mut ws = sheet();
        ws.filter = Some(argos_core::rowfilter::RowFilter { condition: "fixture".into(), enabled: true, keep });
        ws
    }

    #[test]
    fn filtered_row_targets_clamp_searches_and_reach_spare_entry_rows() {
        let mut ws = filtered_sheet(vec![false, true, false, true, false]);
        assert_eq!(skip_filtered(&ws, 1, 2, 30), 3);
        assert_eq!(skip_filtered(&ws, 3, 2, 30), 1);
        assert_eq!(skip_filtered(&ws, 3, 4, 30), 5, "new rows beyond the filter stay visible");
        assert_eq!(skip_filtered(&ws, 1, 4, 4), 3, "a data-end jump stays within the data");
        assert_eq!(skip_filtered(&ws, 3, 0, 30), 1, "Home reaches the first visible row");
        ws.filter.as_mut().unwrap().enabled = false;
        assert_eq!(skip_filtered(&ws, 1, 2, 30), 2);
    }

    #[test]
    fn block_steps_skip_both_hidden_dimensions_and_wrap_in_both_orders() {
        let mut ws = filtered_sheet(vec![true, false, true, false]);
        ws.columns[1].hidden = true;
        let step = |at, dx, dy| block_next((0, 2), (0, 3), at, dx, dy, Some(&ws));
        assert_eq!(step((0, 0), 1, 0), Some((2, 0)));
        assert_eq!(step((2, 0), 1, 0), Some((0, 2)));
        assert_eq!(step((0, 0), -1, 0), Some((2, 2)));
        assert_eq!(step((0, 0), 0, 1), Some((0, 2)));
        assert_eq!(step((0, 2), 0, 1), Some((2, 0)));
        assert_eq!(step((0, 0), 0, -1), Some((2, 2)));
        assert_eq!(block_next((0, 2), (1, 1), (0, 1), 0, 1, Some(&ws)), None);
        assert_eq!(block_next((1, 1), (0, 3), (1, 2), 1, 0, Some(&ws)), None);
    }

    #[test]
    fn a_new_filter_repairs_the_active_cell_without_editing_hidden_data() {
        let ws = filtered_sheet(vec![false, false, true, true]);
        let mut state = BookUi::default();
        state.select_cells(&ws, (1, 0), (1, 0));
        state.repair(&ws);
        assert_eq!(state.active_cell(), Some((1, 2)));
        state.select_cells(&ws, (1, 0), (2, 3));
        state.editing = Some((ws.columns[1].id, 0, "unsaved".into()));
        state.repair(&ws);
        assert!(state.editing.is_none(), "an editor hidden by filtering is cancelled");
        assert_eq!(state.active_cell(), Some((1, 2)));
        assert_eq!(
            state.sel,
            Sel::Cells { anchor: (1, 0), end: (2, 3) },
            "a visible portion of a block stays selected"
        );
        let ws = filtered_sheet(vec![false; 4]);
        state.select_cells(&ws, (0, 0), (1, 3));
        state.repair(&ws);
        assert_eq!(state.active_cell(), Some((0, 4)), "an entirely hidden block moves to a spare row");
    }

    #[test]
    fn label_navigation_and_go_to_enter_a_visible_data_cell() {
        let ws = filtered_sheet(vec![false, false, true, true]);
        let mut state = BookUi::default();
        state.go_to(&ws, 1, 0);
        assert_eq!(state.active_cell(), Some((1, 2)));
        state.go_to(&ws, 1, 1000);
        assert_eq!(state.active_cell(), Some((1, 1000)), "an explicit Go to beyond current data keeps its row");
        let labels = label_rows(&ws);
        move_label(&mut state, &ws, ws.columns[1].id, labels.last().unwrap(), 0, 1);
        assert_eq!(state.active_cell(), Some((1, 2)));
    }

    #[test]
    fn the_head_name_has_the_designation_and_the_number_of_the_data_set() {
        let s = sheet();
        let heads: Vec<String> = (0..s.columns.len()).map(|i| head_name(&s, i)).collect();
        assert_eq!(heads, ["A(X1)", "B(Y1)", "C(Y1)", "D(X2)", "E(Y2)"]);
        let mut s = s;
        s.columns[2].designation = Designation::Label;
        s.columns[1].designation = Designation::Disregard;
        assert_eq!(head_name(&s, 2), "C(L)");
        assert_eq!(head_name(&s, 1), "B");
    }

    #[test]
    fn each_kind_of_selection_names_the_columns_and_rows_the_clipboard_works_on() {
        let s = sheet();
        let mut ui = BookUi::default();
        assert_eq!(ui.target(&s), None);
        // Columns, clicked in any order, are used in sheet order; their length is the data length.
        ui.sel = Sel::Columns;
        ui.selected = vec![s.columns[2].id, s.columns[1].id];
        let t = ui.target(&s).unwrap();
        assert_eq!((t.columns, t.rows, t.top_left), (vec![1, 2], 0..4, (1, 0)));
        // Rows cover every column.
        ui.select_rows(3, 1);
        let t = ui.target(&s).unwrap();
        assert_eq!((t.columns.len(), t.rows, t.top_left), (5, 1..4, (0, 1)));
        // A block, whichever corner was pressed first.
        ui.select_cells(&s, (3, 2), (1, 0));
        let t = ui.target(&s).unwrap();
        assert_eq!((t.columns, t.rows, t.top_left), (vec![1, 2, 3], 0..3, (1, 0)));
        assert_eq!(ui.selected, vec![s.columns[1].id, s.columns[2].id, s.columns[3].id]);
        // Everything.
        ui.select_all(&s);
        let t = ui.target(&s).unwrap();
        assert_eq!((t.columns.len(), t.rows, t.top_left), (5, 0..4, (0, 0)));
    }

    #[test]
    fn the_statistics_count_the_numbers_of_the_selection_and_skip_text_and_gaps() {
        let s = sheet();
        let mut ui = BookUi::default();
        assert_eq!(ui.target(&s).and_then(|t| selection_stats(&s, &t)), None);
        // Column B alone: 4, 5, 6, 7.
        ui.sel = Sel::Columns;
        ui.selected = vec![s.columns[1].id];
        let st = selection_stats(&s, &ui.target(&s).unwrap()).unwrap();
        assert_eq!((st.sum, st.count, st.average()), (22.0, 4, 5.5));
        // A block that reaches below the shorter columns counts only what exists: C has one value.
        ui.select_cells(&s, (1, 2), (2, 3));
        let st = selection_stats(&s, &ui.target(&s).unwrap()).unwrap();
        assert_eq!((st.sum, st.count), (6.0 + 7.0, 2));
        // Everything: 6 + 22 + 8 + 18 + 3.
        ui.select_all(&s);
        let st = selection_stats(&s, &ui.target(&s).unwrap()).unwrap();
        assert_eq!((st.sum, st.count), (6.0 + 22.0 + 8.0 + 18.0 + 3.0, 3 + 4 + 1 + 2 + 2));
        // A text column holds no numbers.
        let mut text = s.clone();
        text.columns[1].data = ColumnData::text(vec!["a".into(), "b".into()]);
        ui.select_cells(&text, (1, 0), (1, 1));
        assert_eq!(selection_stats(&text, &ui.target(&text).unwrap()), None);
    }

    #[test]
    fn a_selection_that_points_beyond_the_sheet_is_pulled_back() {
        let s = sheet();
        let mut ui = BookUi::default();
        ui.select_cells(&s, (1, 0), (4, 2));
        let mut smaller = s.clone();
        smaller.columns.truncate(3);
        ui.repair(&smaller);
        assert_eq!(ui.sel, Sel::Cells { anchor: (1, 0), end: (2, 2) });
        assert_eq!(ui.selected.len(), 2);
        ui.repair(&Worksheet::new("empty"));
        assert_eq!(ui.sel, Sel::None);
    }

    #[test]
    fn a_new_sheet_shows_origins_32_rows_and_a_filled_one_its_spare_rows() {
        // T295: Origin 2016's newbook has 32 rows (wks.nrows).
        let empty = Worksheet::new("Sheet1");
        assert_eq!(shown_rows(&empty), 32);
        let mut filled = Worksheet::new("Sheet1");
        filled.columns.push(argos_core::Column::new(
            argos_core::ColumnId(1),
            "A",
            argos_core::Designation::X,
            argos_core::ColumnData::numeric(vec![1.0; 10]),
        ));
        assert_eq!(shown_rows(&filled), 10 + SPARE_ROWS);
        assert_eq!(argos_core::column::DEFAULT_WIDTH, 7, "wks.col1.width of a new book");
    }

    #[test]
    fn navigation_keys_clamp_jump_and_enter_the_spare_rows() {
        let lens = [4, 4, 2];
        let t = |k, ctrl, from| nav_target(k, ctrl, from, &lens, 33, 10);
        assert_eq!(t(NavKey::Up, false, (0, 0)), (0, 0));
        assert_eq!(t(NavKey::Left, false, (0, 5)), (0, 5));
        assert_eq!(t(NavKey::Right, false, (2, 5)), (2, 5));
        assert_eq!(t(NavKey::Down, false, (1, 3)), (1, 4));
        assert_eq!(t(NavKey::Down, false, (1, 33)), (1, 33));
        assert_eq!(t(NavKey::Down, true, (2, 0)), (2, 1));
        assert_eq!(t(NavKey::Up, true, (2, 1)), (2, 0));
        assert_eq!(t(NavKey::Right, true, (0, 2)), (2, 2));
        assert_eq!(t(NavKey::Home, false, (2, 2)), (0, 2));
        assert_eq!(t(NavKey::End, false, (0, 2)), (2, 2));
        assert_eq!(t(NavKey::Home, true, (2, 2)), (0, 0));
        assert_eq!(t(NavKey::End, true, (0, 0)), (2, 1));
        assert_eq!(t(NavKey::PageDown, false, (1, 5)), (1, 15));
        assert_eq!(t(NavKey::PageUp, false, (1, 5)), (1, 0));
    }

    #[test]
    fn enter_and_tab_walk_a_block_and_wrap_to_the_next_column_or_row() {
        let (cols, rows) = ((1, 2), (0, 1));
        assert_eq!(block_next(cols, rows, (1, 0), 0, 1, None), Some((1, 1)));
        assert_eq!(block_next(cols, rows, (1, 1), 0, 1, None), Some((2, 0)), "the top of the next column");
        assert_eq!(block_next(cols, rows, (2, 1), 0, 1, None), Some((1, 0)), "from the end back to the start");
        assert_eq!(block_next(cols, rows, (2, 0), 0, -1, None), Some((1, 1)));
        assert_eq!(block_next(cols, rows, (1, 0), 1, 0, None), Some((2, 0)));
        assert_eq!(block_next(cols, rows, (2, 0), 1, 0, None), Some((1, 1)), "the start of the next row");
        assert_eq!(block_next(cols, rows, (2, 1), 1, 0, None), Some((1, 0)));
        assert_eq!(block_next(cols, rows, (1, 1), -1, 0, None), Some((2, 0)));
    }

    #[test]
    fn dragging_past_an_edge_scrolls_that_way_and_faster_the_further_out() {
        let area = Rect::from_min_max(Pos2::new(100.0, 50.0), Pos2::new(500.0, 350.0));
        assert_eq!(edge_scroll(Pos2::new(300.0, 200.0), area, 0.016), (0.0, 0.0));
        let (dx, dy) = edge_scroll(Pos2::new(520.0, 200.0), area, 0.016);
        assert!(dx > 0.0 && dy == 0.0);
        let (far, _) = edge_scroll(Pos2::new(700.0, 200.0), area, 0.016);
        assert!(far > dx);
        let (_, up) = edge_scroll(Pos2::new(300.0, 10.0), area, 0.016);
        assert!(up < 0.0);
        let (left, down) = edge_scroll(Pos2::new(60.0, 400.0), area, 0.016);
        assert!(left < 0.0 && down > 0.0);
        assert_eq!(clamp_to(Pos2::new(900.0, -5.0), area), Pos2::new(500.0, 50.0));
    }

    #[test]
    fn stepping_in_a_block_moves_the_active_cell_and_keeps_the_block() {
        let mut state = BookUi { sel: Sel::Cells { anchor: (0, 0), end: (1, 1) }, ..Default::default() };
        let mut ws = sheet();
        assert!(state.step_in_block((0, 0), 0, 1, &ws));
        assert_eq!(state.active_cell(), Some((0, 1)));
        assert_eq!(state.sel, Sel::Cells { anchor: (0, 0), end: (1, 1) });
        // A single cell is not stepped.
        state.sel = Sel::Cells { anchor: (0, 0), end: (0, 0) };
        assert!(!state.step_in_block((0, 0), 0, 1, &ws));
        // Tab over a hidden column: from column 0 the next column 1 is hidden, so the walk goes on.
        state.sel = Sel::Cells { anchor: (0, 0), end: (2, 0) };
        ws.columns[1].hidden = true;
        assert!(state.step_in_block((0, 0), 1, 0, &ws));
        assert_eq!(state.active_cell(), Some((2, 0)));
    }

    #[test]
    fn a_formula_cell_shows_its_formula_on_hover() {
        // T631: only the formula's own cell, with the `=` back in front.
        let mut p = argos_core::Project::new();
        let b = p.add_workbook("");
        let a =
            p.add_column(b, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(vec![2.0, 3.0])).unwrap();
        let y =
            p.add_column(b, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![f64::NAN])).unwrap();
        p.set_cell_formula(y, 0, "A1*10").unwrap();
        let sheet = &p.workbook(b).unwrap().sheets[0];
        assert_eq!(formula_hover(sheet, y, 0).as_deref(), Some("=A1*10"));
        assert_eq!(formula_hover(sheet, y, 1), None);
        assert_eq!(formula_hover(sheet, a, 0), None);
    }

    #[test]
    fn floating_text_runs_on_over_empty_cells_up_to_the_first_filled_one() {
        use argos_core::{Column, ColumnData, ColumnId, Designation};
        let mut sheet = Worksheet::new("S");
        let col = |id: u64, name: &str, data: ColumnData| Column::new(ColumnId(id), name, Designation::Y, data);
        sheet.columns.push(col(1, "A", ColumnData::text(vec!["a long text".into(), "x".into()])));
        sheet.columns.push(col(2, "B", ColumnData::text(vec![String::new(), "y".into()])));
        sheet.columns.push(col(3, "C", ColumnData::text(vec![String::new()])));
        sheet.columns.push(col(4, "D", ColumnData::text(vec!["stop".into()])));
        let state = BookUi::default();
        let w = column_px(&state, &sheet.columns[1]) + column_px(&state, &sheet.columns[2]);
        assert_eq!(float_room(&sheet, 0, 0, &state, f32::INFINITY, f32::INFINITY), w, "B and C are empty, D is not");
        assert_eq!(float_room(&sheet, 0, 1, &state, f32::INFINITY, f32::INFINITY), 0.0, "B holds text in row 2");
        let b = column_px(&state, &sheet.columns[1]);
        assert_eq!(float_room(&sheet, 0, 0, &state, f32::INFINITY, 1.0), b, "whole cells, only as many as needed");
        assert_eq!(float_room(&sheet, 0, 0, &state, f32::INFINITY, 0.0), 0.0);
        sheet.columns[1].hidden = true;
        assert_eq!(
            float_room(&sheet, 0, 0, &state, f32::INFINITY, f32::INFINITY),
            column_px(&state, &sheet.columns[2]),
            "hidden columns are skipped"
        );
    }
}

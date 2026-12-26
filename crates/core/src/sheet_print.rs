//! Printing a worksheet as a table (File > Print and Print Preview with a workbook active). Pure
//! arithmetic and drawing instructions, no printer and no fonts: the sheet is cut into pages by
//! row heights and column widths in points ([`paginate`]), and each page is described as a list of
//! [`PrintOp`]s in points from the top left corner of the printed area. `argos_plot` draws the
//! operations as EMF, PDF or a preview picture, so Print Preview shows what the printer gets.
//! See `docs/spec/graphing.md`, section "Printing", for what Origin does and what is Argos's rule.

use crate::cell_text;
use crate::cellformat::{FormatIndex, HAlign, LabelKind, ResolvedStyle, VAlign};
use crate::color::Color;
use crate::column::{Column, DEFAULT_WIDTH, Designation};
use crate::condformat::CellStyles;
use crate::ids::ColumnId;
use crate::page_setup::PageSetup;
use crate::worksheet::{NEW_SHEET_ROWS, Worksheet};
use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

mod row_heights;
pub use row_heights::RowHeights;

/// The measures of a printed table, in points.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PrintStyle {
    pub font_pt: f64,
    pub row_h: f64,
    /// Space between a cell's edge and its text.
    pub pad: f64,
    /// Width of the column of row numbers at the left of every page.
    pub rownum_w: f64,
    /// Width of a column that is `DEFAULT_WIDTH` characters wide.
    pub default_col_w: f64,
    pub narrowest_col_w: f64,
    /// The line of the page number under the table; 0 for no page numbers.
    pub footer_h: f64,
    pub grid_pt: f64,
    /// The look of a worksheet on a layout page (T237), with this height for the row of column
    /// names; `None` for printing and pictures.
    pub layout_head_h: Option<f64>,
    /// The column heads, the row numbers, the label rows' titles and the grid. Origin prints none
    /// of them ([`PrintStyle::printed`]).
    pub headings: bool,
}

impl Default for PrintStyle {
    fn default() -> Self {
        PrintStyle {
            font_pt: 8.0,
            row_h: 12.0,
            pad: 3.0,
            rownum_w: 30.0,
            default_col_w: 50.0,
            narrowest_col_w: 6.0,
            footer_h: 16.0,
            grid_pt: 0.5,
            layout_head_h: None,
            headings: true,
        }
    }
}

impl PrintStyle {
    /// A worksheet on a layout page as Origin draws it (measured 2026-12-23): Arial 9 pt, rows of
    /// 12 pt under an 18 pt row of column names, row headings 64.8 pt wide, columns 50.4 pt.
    pub fn layout_page() -> Self {
        PrintStyle {
            font_pt: 9.0,
            rownum_w: 64.8,
            default_col_w: 50.4,
            footer_h: 0.0,
            grid_pt: 0.72,
            layout_head_h: Some(18.0),
            ..Self::default()
        }
    }

    /// How Origin 2016 prints a worksheet (graphing.md 19.8, measured from its own PDF): 9 pt
    /// text, rows of 12 pt, a column of the standard width 50.25 pt (67 pixels at 96 dpi), the
    /// label rows and the cells without column heads, row numbers or grid, and no page numbers
    /// unless Page Setup asks for them.
    pub fn printed(page_number: bool) -> Self {
        PrintStyle {
            font_pt: 9.0,
            default_col_w: 50.25,
            footer_h: if page_number { 16.0 } else { 0.0 },
            headings: false,
            ..PrintStyle::default()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum LabelRow {
    LongName,
    Units,
    Comments,
    Formula,
    Param(String),
}

impl LabelRow {
    fn kind(&self) -> LabelKind {
        match self {
            LabelRow::LongName => LabelKind::LongName,
            LabelRow::Units => LabelKind::Units,
            LabelRow::Comments => LabelKind::Comments,
            LabelRow::Formula => LabelKind::Formula,
            LabelRow::Param(n) => LabelKind::Param(n.clone()),
        }
    }

    fn title(&self) -> String {
        match self {
            LabelRow::LongName => "Long Name".into(),
            LabelRow::Units => "Units".into(),
            LabelRow::Comments => "Comments".into(),
            LabelRow::Formula => "F(x)=".into(),
            LabelRow::Param(n) => n.clone(),
        }
    }

    fn text(&self, c: &Column) -> String {
        match self {
            LabelRow::LongName => c.long_name.clone(),
            LabelRow::Units => c.units.clone(),
            LabelRow::Comments => c.comments.lines().next().unwrap_or_default().to_string(),
            LabelRow::Formula => c.formula.clone().unwrap_or_default(),
            LabelRow::Param(n) => c.params.get(n).cloned().unwrap_or_default(),
        }
    }
}

/// The width of a label row's name in em, a little more than a bold sans serif needs: nothing measures text
/// here, and a name that does not fit is cut and marked.
fn title_em(name: &str) -> f64 {
    name.chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | 't' | 'f' | 'r' | 'I' | ' ' | '.' | ',' | ':' | ';' | '\'' | '|' | '(' | ')' => 0.39,
            'm' | 'w' | 'M' | 'W' | '%' | '@' => 0.95,
            c if c.is_uppercase() => 0.78,
            c if cell_text::is_full_width(c) => 1.0,
            _ => 0.62,
        })
        .sum()
}

/// The name in the grey row of a column head: the letter and, in brackets, the kind of data and
/// the number of the data set it belongs to ("A(X1)", "B(Y1)", "D(X2)").
pub fn head_name(sheet: &Worksheet, position: usize) -> String {
    let column = &sheet.columns[position];
    let tag = column.designation.tag();
    if tag.is_empty() {
        return column.short_name.clone();
    }
    match column.designation {
        Designation::Label => format!("{}({tag})", column.short_name),
        _ => {
            let group = sheet.columns[..=position].iter().filter(|c| c.designation == Designation::X).count().max(1);
            format!("{}({tag}{group})", column.short_name)
        }
    }
}

/// The column name on a layout page: as [`head_name`], without the set number when the sheet has
/// one X column, as Origin's "A(X)", "B(Y)".
fn layout_head_name(sheet: &Worksheet, position: usize) -> String {
    let column = &sheet.columns[position];
    let tag = column.designation.tag();
    let sets = sheet.columns.iter().filter(|c| c.designation == Designation::X).count();
    if tag.is_empty() || sets > 1 { head_name(sheet, position) } else { format!("{}({tag})", column.short_name) }
}

/// Selected data cells for a worksheet picture, in original worksheet coordinates.
pub struct SheetImageSelection {
    pub columns: HashSet<ColumnId>,
    pub rows: Range<usize>,
    /// Only these rows of `rows` (Export Area Visible, whose frozen and scrolled rows need not be next to each other);
    /// `None` is all of them.
    pub only_rows: Option<BTreeSet<usize>>,
    /// Draw the label rows above the cells, as Origin's Visible area does even when scrolled down.
    pub label_rows: bool,
}

/// What a worksheet prints: its visible columns and the rows its filter lets show, with the label
/// rows that have any text. Borrowed from the sheet; cell texts are made as pages are drawn.
#[derive(Clone, Debug)]
pub struct SheetTable<'a> {
    /// The table is measured for a worksheet picture, not for printing.
    picture: bool,
    sheet: &'a Worksheet,
    /// Positions in `sheet.columns` of the columns that are not hidden.
    cols: Vec<usize>,
    /// 0-based sheet rows that show, in order.
    rows: Vec<usize>,
    labels: Vec<LabelRow>,
    style: PrintStyle,
    /// Manual cell formats and the conditional-format colours, so the print shows the sheet as
    /// the grid does.
    formats: FormatIndex,
    cond: Option<CellStyles>,
    row_heights: RowHeights,
    label_heights: Vec<f64>,
    column_header_height: f64,
    column_header: ResolvedStyle<'a>,
    row_header: ResolvedStyle<'a>,
}

impl<'a> SheetTable<'a> {
    pub fn new(sheet: &'a Worksheet, style: PrintStyle) -> Self {
        Self::with_metrics(sheet, style, &|_, size| size * 1.2 + 2.0)
    }

    /// Supply installed font line metrics without coupling the model to a font database.
    pub fn with_metrics(
        sheet: &'a Worksheet,
        style: PrintStyle,
        line_height: &dyn Fn(ResolvedStyle<'_>, f64) -> f64,
    ) -> Self {
        Self::build(sheet, style, line_height, true, None)
    }

    /// Measure the data and label cells for a worksheet image, which omits the headings.
    pub fn with_image_metrics(
        sheet: &'a Worksheet,
        style: PrintStyle,
        line_height: &dyn Fn(ResolvedStyle<'_>, f64) -> f64,
    ) -> Self {
        Self::build(sheet, style, line_height, false, None)
    }

    /// Measure only visible data cells in the supplied selection, using their original styles.
    pub fn with_selected_image_metrics(
        sheet: &'a Worksheet,
        style: PrintStyle,
        line_height: &dyn Fn(ResolvedStyle<'_>, f64) -> f64,
        selection: &SheetImageSelection,
    ) -> Self {
        Self::build(sheet, style, line_height, false, Some(selection))
    }

    fn build(
        sheet: &'a Worksheet,
        mut style: PrintStyle,
        line_height: &dyn Fn(ResolvedStyle<'_>, f64) -> f64,
        heading_formats: bool,
        selection: Option<&SheetImageSelection>,
    ) -> Self {
        let measurements = sheet.view.cell_measurements;
        let uniform_height = sheet
            .view
            .fitted_cells
            .row_height()
            .map(|pixels| f64::from(pixels) * 0.75)
            .or_else(|| measurements.row_height.map(|p| (style.row_h * f64::from(p) / 100.0).max(0.75)));
        if !style.headings {
            style.rownum_w = 0.0;
        }
        let scale = f64::from(sheet.font_defaults.size_scale());
        style.row_h *= scale;
        style.rownum_w *= scale;
        style.default_col_w *= scale;
        let cols: Vec<usize> = sheet
            .columns
            .iter()
            .enumerate()
            .filter(|(_, column)| !column.hidden && selection.is_none_or(|area| area.columns.contains(&column.id)))
            .map(|(i, _)| i)
            .collect();
        // A layout page shows the sheet window's rows, the blank ones too: at least a new sheet's 32
        // (`wks.nrows`) unless the sheet has its own count.
        let used = sheet.row_count();
        let n = if style.layout_head_h.is_some() {
            sheet.view.allocated_rows.map_or(used.max(NEW_SHEET_ROWS), |r| r.max(used))
        } else {
            used
        };
        let rows = match selection {
            Some(area) => (area.rows.start..area.rows.end.min(n))
                .filter(|&row| sheet.row_shown(row) && area.only_rows.as_ref().is_none_or(|o| o.contains(&row)))
                .collect(),
            None => sheet.shown_rows(n).unwrap_or_else(|| (0..n).collect()),
        };
        let mut labels = Vec::new();
        if selection.is_none_or(|area| area.label_rows) {
            labels.extend([LabelRow::LongName, LabelRow::Units, LabelRow::Comments, LabelRow::Formula]);
            labels.extend(sheet.parameter_names().into_iter().map(LabelRow::Param));
            // A layout page and the printout show the label rows the sheet shows, empty ones too.
            if style.headings && style.layout_head_h.is_none() {
                labels.retain(|l| cols.iter().any(|&c| !l.text(&sheet.columns[c]).is_empty()));
            }
        }
        // A picture leaves out the label rows the sheet hides, as Origin's `expWks` does (workbook-model 13k.5).
        // Origin's printout and a layout page do the same, and keep a shown row that is empty.
        if !heading_formats || !style.headings || style.layout_head_h.is_some() {
            let view = &sheet.view;
            labels.retain(|l| match l {
                LabelRow::LongName => view.long_name,
                LabelRow::Units => view.units,
                LabelRow::Comments => view.comments,
                LabelRow::Formula => view.formula,
                LabelRow::Param(_) => true,
            });
        }
        // The column of row numbers has room for five digits; more take as much again each.
        let digits = rows.last().map_or(1, |r| (r + 1).ilog10() + 1);
        if digits > 5 && style.headings {
            style.rownum_w += (style.rownum_w - 2.0 * style.pad) * f64::from(digits - 5) / 5.0;
        }
        let formats = sheet.format_index();
        let cond = (!sheet.cond_formats.is_empty()).then(|| crate::condformat::evaluate(sheet, &sheet.cond_formats));
        let height = |st: ResolvedStyle<'_>| {
            if st.size_pt.is_none() && st.font.is_none() {
                return style.row_h;
            }
            let size = st.size_pt.map_or(style.font_pt, |p| {
                f64::from(crate::cellformat::clamp_cell_pt(p)) * style.font_pt / GRID_BODY_PT
            });
            line_height(st, size).max(style.row_h)
        };
        let (column_header, row_header) = if heading_formats {
            (sheet.column_header_style(), sheet.row_header_style())
        } else {
            (ResolvedStyle::default(), ResolvedStyle::default())
        };
        let column_header = ResolvedStyle { bold: true, ..column_header };
        let column_header_height = match style.layout_head_h {
            Some(h) => h * scale,
            None if style.headings => height(column_header),
            None => 0.0,
        };
        let row_header_height = height(row_header);
        let row_heights = uniform_height.map_or_else(
            || RowHeights::new(sheet, &formats, row_header_height, height).with_minimums(&sheet.font_row_sizes, 0.75),
            RowHeights::constant,
        );
        let row_heights = if sheet.view.fit_sheet_to_window && sheet.view.fitted_cells.row_height().is_some() {
            row_heights
        } else {
            row_heights.with_sizes(&sheet.row_sizes, 0.75)
        }
        .shown(&rows);
        let label_heights = labels
            .iter()
            .map(|l| {
                cols.iter()
                    .map(|&c| height(formats.resolve_label(sheet, sheet.columns[c].id, &l.kind())))
                    .fold(row_header_height, f64::max)
            })
            .collect();
        // The names of the label rows stand in the same column: "Long Name" needs more than five digits do.
        // Long parameter names stop at 2.5 times the usual width and are cut there.
        let size = row_header
            .size_pt
            .map_or(style.font_pt, |p| f64::from(crate::cellformat::clamp_cell_pt(p)) * style.font_pt / GRID_BODY_PT);
        let needed = labels.iter().map(|l| title_em(&l.title())).fold(0.0, f64::max) * size + 2.0 * style.pad;
        if style.headings {
            style.rownum_w = style.rownum_w.max(needed.min(2.5 * 30.0 * scale));
        }
        SheetTable {
            picture: !heading_formats,
            sheet,
            cols,
            rows,
            labels,
            style,
            formats,
            cond,
            row_heights,
            label_heights,
            column_header_height,
            column_header,
            row_header,
        }
    }

    /// The manual format of a data cell with the conditional colours over it.
    fn cell_style(&self, column: &Column, row: usize) -> ResolvedStyle<'a> {
        let manual = self.formats.resolve(self.sheet, column.id, row);
        manual.with_conditional(self.cond.as_ref().and_then(|c| c.get(column.id, row)))
    }

    /// The text of a cell in the column at `cx` of width `cw`, placed by its alignment (or the
    /// default of its kind) and drawn in its manual font, size, colour and style.
    fn cell_text(&self, cx: f64, cw: f64, y: f64, text: String, default: Align, st: &ResolvedStyle<'_>) -> PrintOp {
        let s = &self.style;
        let align = aligned(st, default);
        let x = match align {
            Align::Left => cx + s.pad,
            Align::Center => cx + cw / 2.0,
            Align::Right => cx + cw - s.pad,
        };
        PrintOp::Text {
            x,
            y,
            max_w: cw - 2.0 * s.pad,
            pad: s.pad,
            text,
            align,
            bold: st.bold,
            size: st
                .size_pt
                .map_or(s.font_pt, |p| f64::from(crate::cellformat::clamp_cell_pt(p)) * s.font_pt / GRID_BODY_PT),
            fmt: TextFmt::of(st),
        }
    }

    /// How far, in points, the text of the cell in printed column `c` and shown row `r` runs on over its
    /// neighbours (Set Data Style > Float): the empty cells to its right up to the first that is filled, and
    /// no further than the last of the page's columns, `end`. The next column stands on another page, where
    /// the rest of the text alone would read as a value of its own; so the text ends in "…" there.
    fn float_room(&self, st: &ResolvedStyle<'_>, c: usize, r: usize, end: usize, widths: &[f64]) -> f64 {
        let row = self.rows[r];
        if !cell_text::floats(st, &self.sheet.columns[self.cols[c]], row) {
            return 0.0;
        }
        let right = (c + 1..end).map(|i| (i, &self.sheet.columns[self.cols[i]]));
        let filled = |_: usize, column: &Column| self.cell_style(column, row).fill.is_some();
        cell_text::float_room(self.sheet, row, right, (f64::INFINITY, f64::INFINITY), filled, |i, _| widths[i])
    }

    pub fn column_count(&self) -> usize {
        self.cols.len()
    }

    pub fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// How many of the first rows fit whole in `height` points below the head.
    pub fn rows_that_fit(&self, height: f64) -> usize {
        (0..self.row_count()).take_while(|&r| self.row_heights.offset(r + 1) <= height + 1e-6).count()
    }

    /// Drops the label rows that do not fit whole under the column names in `height` points.
    pub fn keep_labels_that_fit(&mut self, height: f64) {
        let mut head = self.column_header_height;
        let fit = self
            .label_heights
            .iter()
            .take_while(|&&h| {
                head += h;
                head <= height + 1e-6
            })
            .count();
        self.labels.truncate(fit);
        self.label_heights.truncate(fit);
    }

    /// Height of the head: the grey name row and the label rows.
    pub fn head_height(&self) -> f64 {
        self.column_header_height + self.label_heights.iter().sum::<f64>()
    }

    /// Width of the row headings and height of the column headings, in points.
    pub fn heading_extent(&self) -> (f64, f64) {
        (self.style.rownum_w, self.column_header_height)
    }

    /// Width in points of each printed column.
    pub fn column_widths(&self) -> Vec<f64> {
        let standard = self.style.default_col_w;
        let k = standard / f64::from(DEFAULT_WIDTH);
        let default_width =
            self.sheet.view.cell_measurements.column_width.map_or(standard, |p| {
                standard / f64::from(self.sheet.font_defaults.size_scale()) * f64::from(p) / 100.0
            });
        let fitted = self.sheet.view.fitted_cells.column_width().map(|pixels| f64::from(pixels) * 0.75);
        self.cols
            .iter()
            .map(|&c| match self.sheet.columns[c].width {
                Some(width) => (f64::from(width) * k).max(self.style.narrowest_col_w),
                None => fitted.unwrap_or_else(|| default_width.max(self.style.narrowest_col_w)),
            })
            .collect()
    }

    /// The pages of a printed area `area_w` x `area_h` points, in printing order.
    pub fn pages(&self, area_w: f64, area_h: f64) -> Vec<PageSlot> {
        let footer = self.style.footer_h;
        let mut pages = Vec::new();
        for col in paginate(
            &self.column_widths(),
            0,
            &PageBox {
                area_w,
                area_h: area_h - footer,
                head_h: self.head_height(),
                row_h: self.style.row_h,
                rownum_w: self.style.rownum_w,
            },
        ) {
            let mut start = 0;
            loop {
                let top = self.row_heights.offset(start);
                let room = (area_h - footer - self.head_height()).max(0.0);
                let mut end = self.row_heights.row_at(top + room + 1e-9).min(self.row_count());
                // row_at returns the row at an exact boundary; a partial row belongs on the next page.
                if self.row_heights.offset(end) > top + room + 1e-8 {
                    end = end.saturating_sub(1);
                }
                end = end.max(start.saturating_add(1)).min(self.row_count());
                pages.push(PageSlot { number: pages.len() + 1, rows: start..end, cols: col.cols.clone() });
                if end >= self.row_count() {
                    break;
                }
                start = end;
            }
        }
        pages
    }

    /// The worksheet cells covered by the print area and the breaks between pages (T185).
    /// `area_w` and `area_h` are the available paper dimensions in points.
    pub fn page_breaks(&self, area_w: f64, area_h: f64) -> PageBreaks {
        let (Some(&first_row), Some(&last_row), Some(&first_col), Some(&last_col)) =
            (self.rows.first(), self.rows.last(), self.cols.first(), self.cols.last())
        else {
            return PageBreaks::default();
        };
        let bounds = PrintBounds {
            first_row,
            last_row,
            first_column: self.sheet.columns[first_col].id,
            last_column: self.sheet.columns[last_col].id,
        };
        let mut breaks = PageBreaks { bounds: Some(bounds), ..PageBreaks::default() };
        for page in self.pages(area_w, area_h) {
            if page.rows.end < self.rows.len()
                && let Some(&row) = page.rows.end.checked_sub(1).and_then(|i| self.rows.get(i))
            {
                breaks.rows.insert(row);
            }
            if page.cols.end < self.cols.len()
                && let Some(&col) = page.cols.end.checked_sub(1).and_then(|i| self.cols.get(i))
            {
                breaks.columns.insert(self.sheet.columns[col].id);
            }
        }
        breaks
    }

    /// The pages of the sheet on the paper of `setup`: the area inside the margins.
    pub fn pages_for(&self, setup: &PageSetup) -> (Vec<PageSlot>, (f64, f64)) {
        let area = print_area(setup);
        (self.pages(area.0, area.1), area)
    }

    /// The drawing instructions of one page; `of` is the number of pages for the page number. Nothing limits
    /// a column or a row larger than the page: see [`Self::draw_page_on`] for paper.
    pub fn draw_page(&self, slot: &PageSlot, of: usize) -> Vec<PrintOp> {
        self.draw_page_on(slot, of, (f64::INFINITY, f64::INFINITY))
    }

    /// [`Self::draw_page`] for a printed area of `area_w` x `area_h` points. The text of a column wider or a
    /// row higher than that uses the part of its cell that is on the page, so that it is marked where it
    /// ends and not lost over the edge.
    pub fn draw_page_on(&self, slot: &PageSlot, of: usize, (area_w, area_h): (f64, f64)) -> Vec<PrintOp> {
        let s = &self.style;
        let widths = self.column_widths();
        let head_h = self.head_height();
        let layout = s.layout_head_h.is_some();
        let (line, head_fill, label_fill) = if layout {
            (Color::rgb(198, 198, 198), Color::rgb(231, 222, 231), Color::rgb(255, 255, 206))
        } else {
            let label_fill = if s.headings { Color::rgb(255, 255, 214) } else { Color::rgb(250, 250, 200) };
            (Color::rgb(128, 128, 128), Color::rgb(222, 222, 222), label_fill)
        };
        let mut ops = Vec::new();
        let cols: Vec<usize> = slot.cols.clone().collect();
        let rows: Vec<usize> = slot.rows.clone().collect();
        let width: f64 = s.rownum_w + cols.iter().map(|&c| widths[c]).sum::<f64>();
        let body_top = self.row_heights.offset(slot.rows.start);
        let row_top = |r| head_h + self.row_heights.offset(r) - body_top;
        let column_header_height = self.column_header_height;
        let label_top = |i: usize| column_header_height + self.label_heights[..i].iter().sum::<f64>();
        let height = row_top(slot.rows.end);
        // The part of an extent from `start` that lies before `end`. The exact extent when all of it does, or
        // when none does: such a page has no room for its cells at all.
        let within = |start: f64, extent: f64, end: f64| {
            if start + extent > end + 1e-6 && end > start { end - start } else { extent }
        };
        // Fills first so the grid is drawn over them.
        if s.headings {
            ops.push(PrintOp::Fill {
                x: 0.0,
                y: 0.0,
                w: width,
                h: column_header_height,
                color: self.column_header.fill.unwrap_or(head_fill),
            });
        }
        ops.push(PrintOp::Fill {
            x: 0.0,
            y: column_header_height,
            w: width,
            h: head_h - column_header_height,
            color: label_fill,
        });
        let row_header_top = if self.row_header.fill.is_some() { column_header_height } else { head_h };
        if s.headings {
            ops.push(PrintOp::Fill {
                x: 0.0,
                y: row_header_top,
                w: s.rownum_w,
                h: height - row_header_top,
                color: self.row_header.fill.unwrap_or(head_fill),
            });
        }
        // Manual and conditional fills of cells and label cells.
        if !self.formats.is_empty() || self.cond.is_some() {
            let mut x = s.rownum_w;
            for &c in &cols {
                let cw = widths[c];
                let column = &self.sheet.columns[self.cols[c]];
                for (i, l) in self.labels.iter().enumerate() {
                    if let Some(color) = self.formats.resolve_label(self.sheet, column.id, &l.kind()).fill {
                        ops.push(PrintOp::Fill { x, y: label_top(i), w: cw, h: self.label_heights[i], color });
                    }
                }
                for &r in &rows {
                    if let Some(color) = self.cell_style(column, self.rows[r]).fill {
                        ops.push(PrintOp::Fill { x, y: row_top(r), w: cw, h: self.row_heights.height(r), color });
                    }
                }
                x += cw;
            }
        }
        // The grid.
        if s.headings {
            for y in std::iter::once(0.0)
                .chain((0..=self.labels.len()).map(label_top))
                .chain(rows.iter().map(|r| row_top(r + 1)))
            {
                ops.push(PrintOp::Line { x1: 0.0, y1: y, x2: width, y2: y, width: s.grid_pt, color: line });
            }
            ops.push(PrintOp::Line { x1: 0.0, y1: 0.0, x2: 0.0, y2: height, width: s.grid_pt, color: line });
            let x = s.rownum_w;
            ops.push(PrintOp::Line { x1: x, y1: 0.0, x2: x, y2: height, width: s.grid_pt, color: line });
        }
        let mut x = s.rownum_w;
        let mut xs = Vec::with_capacity(cols.len());
        for &c in &cols {
            xs.push(x);
            x += widths[c];
            if s.headings {
                ops.push(PrintOp::Line { x1: x, y1: 0.0, x2: x, y2: height, width: s.grid_pt, color: line });
            }
        }
        if layout {
            // The heads are ruled in black: under the column names, between them, around the row
            // headings.
            let mut black = |x1, y1, x2, y2| {
                ops.push(PrintOp::Line { x1, y1, x2, y2, width: s.grid_pt, color: Color::BLACK });
            };
            black(0.0, column_header_height, width, column_header_height);
            black(s.rownum_w, 0.0, s.rownum_w, height);
            for y in (1..=self.labels.len()).map(label_top).chain(rows.iter().map(|r| row_top(r + 1))) {
                black(0.0, y, s.rownum_w, y);
            }
            let mut x = s.rownum_w;
            for &c in &cols {
                x += widths[c];
                black(x, 0.0, x, column_header_height);
            }
        }
        // Origin's baseline is 8.04 pt down a 12 pt row of 9 pt text.
        let base = |top: f64, height: f64, size: f64| {
            if s.headings { top + (height + size * 0.7) / 2.0 - 0.5 } else { top + height / 2.0 + size * 0.227 }
        };
        let cell_size = |st: &ResolvedStyle<'_>| {
            st.size_pt.map_or(s.font_pt, |p| f64::from(crate::cellformat::clamp_cell_pt(p)) * s.font_pt / GRID_BODY_PT)
        };
        let row_header_size = cell_size(&self.row_header);
        // Head: names, then the label rows.
        for (k, &c) in cols.iter().enumerate() {
            let (cx, cw) = (xs[k], within(xs[k], widths[c], area_w));
            let pos = self.cols[c];
            if s.headings {
                ops.push(self.cell_text(
                    cx,
                    cw,
                    base(0.0, column_header_height, cell_size(&self.column_header)),
                    if layout { layout_head_name(self.sheet, pos) } else { head_name(self.sheet, pos) },
                    Align::Center,
                    &self.column_header,
                ));
            }
            for (i, l) in self.labels.iter().enumerate() {
                let text = l.text(&self.sheet.columns[pos]);
                if text.is_empty() {
                    continue;
                }
                let st = self.formats.resolve_label(self.sheet, self.sheet.columns[pos].id, &l.kind());
                ops.push(self.cell_text(
                    cx,
                    cw,
                    base(label_top(i), self.label_heights[i], cell_size(&st)),
                    text,
                    if s.headings && !layout { Align::Left } else { Align::Center },
                    &st,
                ));
            }
        }
        for (i, l) in self.labels.iter().enumerate().filter(|_| s.headings) {
            ops.push(self.cell_text(
                0.0,
                s.rownum_w,
                base(label_top(i), self.label_heights[i], row_header_size),
                l.title(),
                Align::Right,
                &self.row_header,
            ));
        }
        // Body: row numbers and the cells as the sheet shows them. All Rows Height and Fit Sheet to Window leave
        // out text that is higher than the row; in a row with a height of its own it is clipped to its cell, as in
        // the grid (T819), so that a value never disappears.
        let fitted = self.sheet.view.fitted_cells.row_height().is_some();
        let fixed_height = self.sheet.view.cell_measurements.row_height.is_some() || fitted;
        let own_heights = !(self.sheet.view.fit_sheet_to_window && fitted);
        for &r in &rows {
            let top = row_top(r);
            let height = within(top, self.row_heights.height(r), area_h - s.footer_h);
            let own = own_heights && self.sheet.row_sizes.height(self.rows[r]).is_some();
            let fits = |size: f64| !(fixed_height || own) || height >= size;
            let clipped = |x: f64, w: f64, text: String, default: Align, st: &ResolvedStyle<'_>| PrintOp::CellText {
                x,
                y: top,
                w,
                h: height,
                pad: s.pad,
                text,
                align: aligned(st, default),
                bold: st.bold,
                size: cell_size(st),
                fmt: TextFmt::of(st),
                rich: false,
                wrap: false,
            };
            let number = (self.rows[r] + 1).to_string();
            if !s.headings {
            } else if fits(row_header_size) {
                let y = base(top, height, row_header_size);
                ops.push(self.cell_text(0.0, s.rownum_w, y, number, Align::Right, &self.row_header));
            } else if own {
                ops.push(clipped(0.0, s.rownum_w, number, Align::Right, &self.row_header));
            }
            for (k, &c) in cols.iter().enumerate() {
                let column = &self.sheet.columns[self.cols[c]];
                // A picture leaves the cells outside the column's Begin/End range blank, as Origin's expWks does.
                if self.picture && column.data_range.is_some_and(|d| !d.contains(self.rows[r])) {
                    continue;
                }
                let st = self.cell_style(column, self.rows[r]);
                let text = st.data_text(&self.sheet.view, column, self.rows[r], false);
                if text.is_empty() {
                    continue;
                }
                let numeric = !matches!(column.data, crate::column::ColumnData::Text(_))
                    && column.data.text_cell(self.rows[r]).is_none();
                let (cx, cw) = (xs[k], within(xs[k], widths[c], area_w));
                let default = if numeric { Align::Right } else { Align::Left };
                let size = cell_size(&st);
                // Text with a switch on is clipped to its cell when its type is higher than the row.
                if st.rich_text || st.wrap || st.float || st.v_align == Some(VAlign::Top) {
                    ops.push(PrintOp::CellText {
                        x: cx,
                        y: top,
                        w: cw + self.float_room(&st, c, r, slot.cols.end, &widths),
                        h: height,
                        pad: s.pad,
                        text,
                        align: aligned(&st, default),
                        bold: st.bold,
                        size,
                        fmt: TextFmt::of(&st),
                        rich: st.rich_text,
                        wrap: cell_text::wraps(&st, column, self.rows[r]),
                    });
                } else if fits(size) {
                    ops.push(self.cell_text(cx, cw, base(top, height, size), text, default, &st));
                } else if own {
                    ops.push(clipped(cx, cw, text, default, &st));
                }
            }
        }
        if s.footer_h > 0.0 {
            ops.push(PrintOp::Text {
                x: 0.0,
                y: height.min((area_h - s.footer_h).max(head_h)) + s.footer_h * 0.75,
                max_w: if area_w.is_finite() { width.max(area_w) } else { width },
                pad: 0.0,
                text: format!("Page {} of {of}", slot.number),
                align: Align::Left,
                bold: false,
                size: s.font_pt,
                fmt: TextFmt::default(),
            });
        }
        ops
    }
}

/// The printed area in points: the paper of `setup` (a sheet is taller than wide unless the setup
/// says landscape) minus the sheet's margins. Zero or negative sizes mean the margins leave no room.
pub fn print_area(setup: &PageSetup) -> (f64, f64) {
    let setup = setup.for_sheet();
    let (pw, ph) = setup.paper_pt(0.0, 1.0);
    let m = setup.margins;
    (pw - m.left - m.right, ph - m.top - m.bottom)
}

/// The manual alignment of a cell, or the default of its kind.
fn aligned(st: &ResolvedStyle<'_>, default: Align) -> Align {
    match st.h_align {
        Some(HAlign::Left) => Align::Left,
        Some(HAlign::Center) => Align::Center,
        Some(HAlign::Right) => Align::Right,
        Some(HAlign::Auto) | None => default,
    }
}

/// Horizontal text placement: of a [`PrintOp::Text`] about its `x`, of a [`PrintOp::CellText`] in its box.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
    Right,
}

/// One drawing instruction of a printed page, in points from the top left of the printed area.
#[derive(Clone, Debug, PartialEq)]
pub enum PrintOp {
    Fill {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        color: Color,
    },
    Line {
        x1: f64,
        y1: f64,
        x2: f64,
        y2: f64,
        width: f64,
        color: Color,
    },
    /// Text at its baseline `y`, in one line. Where it is wider than `max_w` points it is cut and ends in "…"
    /// when drawn.
    Text {
        x: f64,
        y: f64,
        max_w: f64,
        /// Space beside the text to the edges of its cell.
        pad: f64,
        text: String,
        align: Align,
        bold: bool,
        size: f64,
        /// Manual cell format beyond bold and size (Format Cells); default for all other text.
        fmt: TextFmt,
    },
    /// The text of a data cell with a Set Data Style switch on (Rich Text, Wrap Text or Float), centred in
    /// height in the box at (`x`, `y`) and `pad` from its sides. Whoever draws it knows the fonts, and so
    /// puts it in lines by the rules of [`crate::cell_text`]. What does not fit is marked with "…".
    CellText {
        x: f64,
        y: f64,
        /// With the empty cells beside it that a floating text may use.
        w: f64,
        h: f64,
        pad: f64,
        text: String,
        align: Align,
        bold: bool,
        size: f64,
        fmt: TextFmt,
        /// `text` holds label markup (`\b()`, `\+()`, ...).
        rich: bool,
        /// The text goes on in further lines, as many as the box is high.
        wrap: bool,
    },
}

/// The parts of a text's look that only formatted cells use.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextFmt {
    pub italic: bool,
    pub underline: bool,
    /// A font family name; `None` is the printout's own font.
    pub family: Option<String>,
    /// `None` is black.
    pub color: Option<Color>,
    pub strikeout: bool,
    /// The text stands at the top of its cell instead of centred in it.
    pub top: bool,
}

impl TextFmt {
    fn of(st: &ResolvedStyle<'_>) -> Self {
        TextFmt {
            italic: st.italic,
            underline: st.underline,
            family: st.font.map(str::to_string),
            color: st.text_color,
            strikeout: st.strikeout,
            top: st.v_align == Some(VAlign::Top),
        }
    }
}

/// The font size of the grid's body text in points; a formatted size is scaled by the ratio of
/// the printed font to this, so that a cell looks as big next to the others as it does on screen.
const GRID_BODY_PT: f64 = 9.0;

/// Worksheet coordinates of the first and last printed body cells, in display order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintBounds {
    pub first_row: usize,
    pub last_row: usize,
    pub first_column: ColumnId,
    pub last_column: ColumnId,
}

/// The worksheet print area and the breaks within it (see [`SheetTable::page_breaks`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageBreaks {
    pub bounds: Option<PrintBounds>,
    /// 0-based sheet rows after which a new page starts.
    pub rows: BTreeSet<usize>,
    /// Columns after which a new band of pages starts.
    pub columns: BTreeSet<ColumnId>,
}

/// One printed page: which of the table's shown rows and visible columns it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageSlot {
    /// 1-based position in the printing order.
    pub number: usize,
    /// Indices into the table's shown rows.
    pub rows: Range<usize>,
    /// Indices into the table's visible columns.
    pub cols: Range<usize>,
}

/// The measures [`paginate`] cuts by, in points.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PageBox {
    pub area_w: f64,
    /// The height for head and rows (the footer is already taken off).
    pub area_h: f64,
    pub head_h: f64,
    pub row_h: f64,
    /// The row-number column, repeated on every page.
    pub rownum_w: f64,
}

/// Splits `n_rows` rows and columns of `widths` points into pages: the rows go down first (each
/// page takes as many rows as fit under the head), then the next band of columns starts again at
/// the first row. Every page holds at least one row and one column, so a column wider than the
/// page gets a page of its own (its text is cut). Always at least one page.
pub fn paginate(widths: &[f64], n_rows: usize, b: &PageBox) -> Vec<PageSlot> {
    let per_page = (((b.area_h - b.head_h) / b.row_h).floor().max(1.0)) as usize;
    let mut row_bands = Vec::new();
    let mut r = 0;
    while r < n_rows {
        let end = (r + per_page).min(n_rows);
        row_bands.push(r..end);
        r = end;
    }
    if row_bands.is_empty() {
        row_bands.push(0..0);
    }
    let mut col_bands = Vec::new();
    let mut c = 0;
    while c < widths.len() {
        let mut end = c;
        let mut used = b.rownum_w;
        while end < widths.len() && (end == c || used + widths[end] <= b.area_w + 1e-9) {
            used += widths[end];
            end += 1;
        }
        col_bands.push(c..end);
        c = end;
    }
    if col_bands.is_empty() {
        col_bands.push(0..0);
    }
    let mut pages = Vec::new();
    for cols in &col_bands {
        for rows in &row_bands {
            pages.push(PageSlot { number: pages.len() + 1, rows: rows.clone(), cols: cols.clone() });
        }
    }
    pages
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{Column, ColumnData};
    use crate::ids::ColumnId;
    use crate::page_setup::{Margins, Orientation, Paper};

    #[test]
    fn a_printed_sheet_is_the_label_rows_and_cells_alone_as_origin_prints_it() {
        // Origin 2016, a new book with 12 columns and 120 rows printed to PDF on Letter: 6 pages
        // (59 rows each under four label rows of 12 pt, 11 columns of 50.25 pt across), down
        // then across.
        let mut sheet = Worksheet::new("Sheet1");
        for i in 0..12_u64 {
            let values = (1..=120).map(f64::from).collect();
            let mut c = Column::new(ColumnId(i + 1), "A", Designation::Y, ColumnData::numeric(values));
            if i == 1 {
                c.long_name = "Signal".into();
            }
            sheet.columns.push(c);
        }
        let table = SheetTable::new(&sheet, PrintStyle::printed(false));
        assert_eq!(table.head_height(), 48.0, "Long Name, Units, Comments, F(x)= are shown, empty or not");
        let (pages, area) = table.pages_for(&PageSetup::default());
        assert_eq!(area, (576.0, 756.0));
        let at: Vec<_> = pages.iter().map(|p| (p.rows.clone(), p.cols.clone())).collect();
        assert_eq!(
            at,
            [
                (0..59, 0..11),
                (59..118, 0..11),
                (118..120, 0..11),
                (0..59, 11..12),
                (59..118, 11..12),
                (118..120, 11..12)
            ]
        );
        let ops = table.draw_page(&pages[0], pages.len());
        assert!(!ops.iter().any(|o| matches!(o, PrintOp::Line { .. })), "no grid");
        let texts: Vec<&str> = ops
            .iter()
            .filter_map(|o| match o {
                PrintOp::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        // No column heads, row numbers, label titles or page number: the label and the cells.
        assert_eq!(texts.len(), 1 + 59 * 11);
        assert_eq!(texts[0], "Signal");
        let Some(PrintOp::Text { x, y, align, size, .. }) = ops.iter().find(|o| matches!(o, PrintOp::Text { .. }))
        else {
            panic!("no label")
        };
        assert_eq!((*x, *align, *size), (75.375, Align::Center, 9.0));
        assert!((*y - 8.04).abs() < 0.01, "{y}");
        let numbered = SheetTable::new(&sheet, PrintStyle::printed(true));
        let (pages, _) = numbered.pages_for(&PageSetup::default());
        let last = numbered.draw_page(&pages[0], pages.len()).pop();
        assert!(matches!(last, Some(PrintOp::Text { ref text, .. }) if text == "Page 1 of 6"), "{last:?}");
    }

    fn bx() -> PageBox {
        PageBox { area_w: 200.0, area_h: 100.0, head_h: 20.0, row_h: 10.0, rownum_w: 20.0 }
    }

    #[test]
    fn saved_cell_measurements_resize_the_body_and_change_page_breaks() {
        use crate::sheet_view::CellMeasurements;

        let mut sheet = Worksheet::new("Sheet1");
        let mut column = Column::new(ColumnId(1), "A", Designation::Y, ColumnData::numeric(vec![2.5; 4]));
        column.long_name = "Height".into();
        sheet.columns.push(column);
        let style = PrintStyle::default();
        let before = serde_json::to_string(&sheet).unwrap();
        assert!(!before.contains("cell_measurements"));
        let table = SheetTable::new(&sheet, style);
        let head = table.head_height();
        let area = (160.0, head + 64.0);
        assert_eq!(table.pages(area.0, area.1).len(), 1);

        sheet.view.cell_measurements = CellMeasurements { row_height: Some(200), column_width: Some(150) };
        sheet.view = serde_json::from_str(&serde_json::to_string(&sheet.view).unwrap()).unwrap();
        let table = SheetTable::new(&sheet, style);
        assert_eq!(table.head_height(), head);
        assert_eq!(table.column_widths(), [75.0]);
        assert_eq!(table.row_heights.height(0), 24.0);
        assert_eq!(table.pages(area.0, area.1).len(), 2);

        sheet.columns[0].width = Some(DEFAULT_WIDTH);
        sheet.view.cell_measurements.row_height = Some(10);
        let table = SheetTable::new(&sheet, style);
        assert_eq!(table.column_widths(), [50.0]);
        let slot = &table.pages(area.0, area.1)[0];
        let ops = table.draw_page(slot, 1);
        assert!(ops.iter().any(|op| matches!(op, PrintOp::Text { text, .. } if text == "Height")));
        assert!(!ops.iter().any(|op| matches!(op, PrintOp::Text { text, .. } if text == "2.5")));
    }

    #[test]
    fn saved_fitted_measurements_contract_image_and_pdf_geometry() {
        use crate::sheet_view::FittedCells;

        let mut sheet = Worksheet::new("Sheet1");
        for i in 1..=8 {
            sheet.columns.push(Column::new(ColumnId(i), "Data", Designation::Y, ColumnData::numeric(vec![2.5; 80])));
        }
        let style = PrintStyle::default();
        assert!(SheetTable::new(&sheet, style).pages(300.0, 450.0).len() > 1);

        // Turning off Fit leaves its last measurements in place.
        sheet.view.fitted_cells = FittedCells::new(Some(2.75), Some(22.5));
        let fitted = sheet.view.fitted_cells;
        sheet.view = serde_json::from_str(&serde_json::to_string(&sheet.view).unwrap()).unwrap();
        assert_eq!(sheet.view.fitted_cells, fitted);
        assert_eq!(sheet.row_count(), 80);
        let table = SheetTable::new(&sheet, style);
        assert_eq!(table.column_widths(), [16.875; 8]);
        assert_eq!(table.row_heights.height(0), 2.0625);
        assert_eq!(table.pages(300.0, 450.0).len(), 1);
        let image = SheetTable::with_image_metrics(&sheet, style, &|_, size| size);
        assert_eq!(image.column_widths(), table.column_widths());
        assert_eq!(image.row_heights.height(0), table.row_heights.height(0));
    }

    #[test]
    fn content_row_sizes_follow_the_rows_into_a_selected_image() {
        use crate::sheet_view::FittedCells;
        use crate::worksheet_row_sizes::RowHeight;
        use std::num::NonZeroU16;

        let mut sheet = sheet();
        sheet.view.fitted_cells = FittedCells::new(Some(20.0), None);
        sheet.row_sizes.replace(2..3, vec![RowHeight { rows: 2..3, pixels: NonZeroU16::new(40).unwrap() }]);
        let style = PrintStyle::default();
        let table = SheetTable::new(&sheet, style);
        assert_eq!(table.row_heights.height(1), 15.0);
        assert_eq!(table.row_heights.height(2), 30.0);
        assert_eq!(table.row_heights.height(3), 15.0);
        let selection = SheetImageSelection {
            columns: HashSet::from([sheet.columns[0].id]),
            rows: 1..4,
            only_rows: None,
            label_rows: false,
        };
        let image = SheetTable::with_selected_image_metrics(&sheet, style, &|_, size| size, &selection);
        assert_eq!(image.row_heights.offset(1), 15.0);
        assert_eq!(image.row_heights.offset(2), 45.0);
        assert_eq!(image.row_heights.offset(3), 60.0);
    }

    #[test]
    fn a_row_with_a_low_height_of_its_own_keeps_its_text_clipped_to_the_cell() {
        use crate::cellformat::{CellFormat, FormatTarget};
        use std::num::NonZeroU16;

        let mut sheet = sheet();
        let a = sheet.columns[0].id;
        sheet.row_sizes.set_runs(&[(0..1, NonZeroU16::new(24)), (1..2, NonZeroU16::new(9))]);
        let ops_of = |sheet: &Worksheet| {
            let table = SheetTable::new(sheet, PrintStyle::default());
            let slot = table.pages(468.0, 648.0).remove(0);
            table.draw_page(&slot, 1)
        };
        let clipped = |ops: &[PrintOp]| -> Vec<(String, f64, f64, bool)> {
            let cells = ops.iter().filter_map(|op| match op {
                PrintOp::CellText { text, x, h, rich, wrap, .. } => Some((text.clone(), *x, *h, *rich || *wrap)),
                _ => None,
            });
            cells.collect()
        };
        assert_eq!(sheet.cell_format_at(a, 0).size_pt, None);
        let shown = sheet.view.data_text(&sheet.columns[0], 1, false);
        let low = clipped(&ops_of(&sheet));
        assert!(low.contains(&("2".into(), 0.0, 6.75, false)), "the row's number: {low:?}");
        assert!(low.iter().any(|(t, x, ..)| *t == shown && *x > 0.0), "its value: {low:?}");
        // A larger font given to the higher row afterwards makes it low, too.
        let big = CellFormat { size_pt: Some(26.0), ..Default::default() };
        sheet.apply_cell_format(FormatTarget::cells(vec![a], 0, Some(0)), big);
        let first = sheet.view.data_text(&sheet.columns[0], 0, false);
        assert!(clipped(&ops_of(&sheet)).iter().any(|(t, ..)| *t == first));
        // All Rows Height and a saved fit still leave the text of the other rows out.
        sheet.view.cell_measurements.row_height = Some(10);
        let ops = ops_of(&sheet);
        assert_eq!(clipped(&ops).iter().filter(|(_, x, ..)| *x == 0.0).count(), 1, "only row 2 has a low height");
        assert!(!ops.iter().any(|op| matches!(op, PrintOp::Text { text, .. } if text == "3")));
    }

    #[test]
    fn retained_font_heights_reach_print_and_selected_images_beneath_explicit_sizes() {
        use crate::sheet_view::FittedCells;
        use crate::worksheet_row_sizes::RowHeight;
        use std::num::NonZeroU16;

        let mut sheet = sheet();
        sheet.font_row_sizes.replace(2..3, vec![RowHeight { rows: 2..3, pixels: NonZeroU16::new(40).unwrap() }]);
        let style = PrintStyle::default();
        {
            let table = SheetTable::new(&sheet, style);
            assert_eq!(table.row_heights.height(1), style.row_h);
            assert_eq!(table.row_heights.height(2), 30.0);
            assert_eq!(table.row_heights.height(3), style.row_h);
            let selection = SheetImageSelection {
                columns: HashSet::from([sheet.columns[0].id]),
                rows: 1..4,
                only_rows: None,
                label_rows: false,
            };
            let image = SheetTable::with_selected_image_metrics(&sheet, style, &|_, size| size, &selection);
            assert_eq!(image.row_heights.height(1), 30.0, "selected source row2 keeps its minimum");
            assert_eq!(image.row_heights.offset(3), 2.0 * style.row_h + 30.0);
        }
        sheet.row_sizes.replace(2..3, vec![RowHeight { rows: 2..3, pixels: NonZeroU16::new(10).unwrap() }]);
        assert_eq!(SheetTable::new(&sheet, style).row_heights.height(2), 7.5);
        sheet.row_sizes = Default::default();
        sheet.view.cell_measurements.row_height = Some(100);
        assert_eq!(SheetTable::new(&sheet, style).row_heights.height(2), style.row_h);
        sheet.view.cell_measurements.row_height = None;
        sheet.view.fitted_cells = FittedCells::new(Some(12.0), None);
        assert_eq!(SheetTable::new(&sheet, style).row_heights.height(2), 9.0);
    }

    #[test]
    fn rows_go_down_first_then_the_next_columns() {
        // 8 rows fit under the head; 25 rows are 4 bands (8, 8, 8, 1). 100 + 100 + 100 wide
        // columns with a 20 wide row-number column: two fit (20 + 180), the third is a new band.
        let pages = paginate(&[90.0, 90.0, 90.0], 25, &bx());
        assert_eq!(pages.len(), 8);
        assert_eq!((pages[0].rows.clone(), pages[0].cols.clone()), (0..8, 0..2));
        assert_eq!(pages[3].rows, 24..25);
        assert_eq!(pages[3].cols, 0..2);
        assert_eq!((pages[4].rows.clone(), pages[4].cols.clone()), (0..8, 2..3));
        assert_eq!(pages[7].number, 8);
    }

    #[test]
    fn an_exact_fit_does_not_start_a_new_page() {
        let pages = paginate(&[90.0, 90.0], 8, &bx());
        assert_eq!(pages.len(), 1);
        let pages = paginate(&[90.0, 90.0], 9, &bx());
        assert_eq!(pages.len(), 2);
    }

    #[test]
    fn a_column_wider_than_the_page_still_gets_a_page() {
        let pages = paginate(&[500.0, 30.0], 3, &bx());
        assert_eq!(pages.iter().map(|p| p.cols.clone()).collect::<Vec<_>>(), vec![0..1, 1..2]);
    }

    #[test]
    fn a_page_too_short_for_the_head_still_holds_one_row() {
        let b = PageBox { area_h: 5.0, ..bx() };
        assert_eq!(paginate(&[50.0], 3, &b).len(), 3);
    }

    #[test]
    fn an_empty_sheet_is_one_page() {
        let pages = paginate(&[], 0, &bx());
        assert_eq!(pages.len(), 1);
        assert_eq!((pages[0].rows.clone(), pages[0].cols.clone()), (0..0, 0..0));
    }

    fn sheet() -> Worksheet {
        let mut ws = Worksheet::new("Sheet1");
        let mut a =
            Column::new(ColumnId(1), "A", Designation::X, ColumnData::numeric((1..=40).map(f64::from).collect()))
                .with_labels("Index", "n", "");
        a.width = Some(DEFAULT_WIDTH);
        let b = Column::new(
            ColumnId(2),
            "B",
            Designation::Y,
            ColumnData::numeric((1..=40).map(|i| f64::from(i) * 0.5).collect()),
        )
        .with_labels("Half", "", "first scan");
        let c = Column::new(
            ColumnId(3),
            "C",
            Designation::Y,
            ColumnData::text((1..=40).map(|i| format!("t{i}")).collect()),
        );
        ws.columns = vec![a, b, c];
        ws
    }

    fn setup() -> PageSetup {
        PageSetup {
            paper: Paper::Letter,
            orientation: Orientation::Portrait,
            margins: Margins::all(72.0),
            sheet: crate::page_setup::SheetPageSetup { margins: Margins::all(72.0), ..Default::default() },
        }
    }

    #[test]
    fn the_printed_area_is_the_paper_inside_the_margins() {
        assert_eq!(print_area(&setup()), (468.0, 648.0));
        let mut land = setup();
        land.sheet.landscape = true;
        assert_eq!(print_area(&land), (648.0, 468.0));
    }

    #[test]
    fn the_head_has_a_row_per_label_row_that_has_text() {
        let ws = sheet();
        let t = SheetTable::new(&ws, PrintStyle::default());
        // Long Name, Units and Comments have text somewhere; F(x)= has none.
        assert_eq!(t.head_height(), PrintStyle::default().row_h * 4.0);
        assert_eq!(t.column_widths(), vec![50.0, 50.0, 50.0]);
    }

    #[test]
    fn hidden_columns_and_filtered_rows_are_left_out() {
        let mut ws = sheet();
        ws.columns[1].hidden = true;
        let t = SheetTable::new(&ws, PrintStyle::default());
        assert_eq!(t.column_count(), 2);
        let (pages, _) = t.pages_for(&setup());
        assert_eq!(pages.len(), 1);
        let ops = t.draw_page(&pages[0], 1);
        let texts: Vec<&str> = ops
            .iter()
            .filter_map(|o| if let PrintOp::Text { text, .. } = o { Some(text.as_str()) } else { None })
            .collect();
        assert!(texts.contains(&"A(X1)") && texts.contains(&"C(Y1)"));
        assert!(!texts.contains(&"B(Y1)") && !texts.contains(&"first scan"));
        assert!(texts.contains(&"Page 1 of 1"));
    }

    #[test]
    fn cells_print_as_the_sheet_shows_them() {
        let mut ws = sheet();
        ws.columns[1].data = ColumnData::numeric(vec![0.841470985, f64::NAN]);
        let t = SheetTable::new(&ws, PrintStyle::default());
        let (pages, _) = t.pages_for(&setup());
        let ops = t.draw_page(&pages[0], 1);
        let has = |s: &str| ops.iter().any(|o| matches!(o, PrintOp::Text { text, .. } if text == s));
        assert!(has("0.84147"), "five decimals as the grid shows");
        assert!(has("t40"));
    }

    #[test]
    fn missing_display_preserves_literal_dashes_and_legacy_output() {
        let mut ws = sheet();
        ws.columns[1].data = ColumnData::numeric(vec![0.0, f64::NAN, 1.0]);
        ws.columns[2].data = ColumnData::text(vec!["--".into()]);
        let drawn_markers = |sheet: &Worksheet| {
            let table = SheetTable::new(sheet, PrintStyle::default());
            let (pages, _) = table.pages_for(&setup());
            table
                .draw_page(&pages[0], 1)
                .iter()
                .filter(|op| matches!(op, PrintOp::Text { text, .. } if text == "--"))
                .count()
        };
        let legacy = serde_json::to_string(&ws.view).unwrap();
        assert!(!legacy.contains("show_missing_as_blank"));
        assert_eq!(drawn_markers(&ws), 2);

        ws.view.show_missing_as_blank = Some(true);
        let saved = serde_json::to_string(&ws.view).unwrap();
        ws.view = serde_json::from_str(&saved).unwrap();
        assert_eq!(ws.view.show_missing_as_blank, Some(true));
        assert_eq!(drawn_markers(&ws), 1);
        assert_eq!(ws.view.data_text(&ws.columns[1], 0, false), "0");
        assert_eq!(ws.view.data_text(&ws.columns[1], 2, false), "1");
        assert_eq!(ws.view.data_text(&ws.columns[1], 3, false), "");

        ws.view.show_missing_as_blank = Some(false);
        assert_eq!(drawn_markers(&ws), 2);
        ws.view = serde_json::from_str(&legacy).unwrap();
        assert_eq!(ws.view.show_missing_as_blank, None);
    }

    fn styled() -> crate::cellformat::CellFormat {
        crate::cellformat::CellFormat {
            bold: Some(true),
            italic: Some(true),
            underline: Some(true),
            font: Some("Courier New".into()),
            size_pt: Some(24.0),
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
        }
    }

    fn text_op<'a>(ops: &'a [PrintOp], t: &str) -> &'a PrintOp {
        ops.iter().find(|o| matches!(o, PrintOp::Text { text, .. } if text == t)).expect(t)
    }

    #[test]
    fn sizes_are_clamped_like_the_grid() {
        use crate::cellformat::{CellFormat, FormatTarget, MAX_CELL_PT, MIN_CELL_PT};
        let mut ws = sheet();
        let size = |pt: f32| CellFormat { size_pt: Some(pt), ..Default::default() };
        ws.apply_cell_format(FormatTarget::cells(vec![ColumnId(3)], 0, Some(0)), size(0.25));
        ws.apply_cell_format(FormatTarget::cells(vec![ColumnId(3)], 1, Some(1)), size(500.0));
        let t = SheetTable::new(&ws, PrintStyle::default());
        let (pages, _) = t.pages_for(&setup());
        let ops = t.draw_page(&pages[0], 1);
        let PrintOp::Text { size: small, .. } = text_op(&ops, "t1") else { unreachable!() };
        let PrintOp::Text { size: big, .. } = text_op(&ops, "t2") else { unreachable!() };
        assert_eq!(*small, f64::from(MIN_CELL_PT) * 8.0 / 9.0);
        assert_eq!(*big, f64::from(MAX_CELL_PT) * 8.0 / 9.0);
    }

    #[test]
    fn formatted_cells_print_styled_and_unformatted_ones_do_not() {
        use crate::cellformat::FormatTarget;
        let mut ws = sheet();
        ws.apply_cell_format(FormatTarget::cells(vec![ColumnId(3)], 1, Some(1)), styled());
        let t = SheetTable::new(&ws, PrintStyle::default());
        let (pages, _) = t.pages_for(&setup());
        let ops = t.draw_page(&pages[0], 1);
        let PrintOp::Text { bold, size, fmt, align, x, .. } = text_op(&ops, "t2") else { unreachable!() };
        assert!(*bold && fmt.italic && fmt.underline);
        assert_eq!(fmt.family.as_deref(), Some("Courier New"));
        assert_eq!(fmt.color, Some(Color::rgb(200, 0, 0)));
        assert_eq!(*align, Align::Center);
        assert_eq!(*size, 24.0 * 8.0 / 9.0, "scaled like the printed font");
        // The cell's centre: the row number column, here wide enough for "Long Name", plus two 50 pt columns
        // plus half of the third.
        let left = t.style.rownum_w;
        assert!((45.0..60.0).contains(&left), "{left}");
        assert_eq!(*x, left + 100.0 + 25.0);
        let PrintOp::Text { bold, fmt, align, .. } = text_op(&ops, "t1") else { unreachable!() };
        assert!(!*bold && *fmt == TextFmt::default() && *align == Align::Left);
        let fills: Vec<_> = ops
            .iter()
            .filter(|o| matches!(o, PrintOp::Fill { color, .. } if *color == Color::rgb(0, 200, 0)))
            .collect();
        assert_eq!(fills.len(), 1, "one filled cell");
        let PrintOp::Fill { x, w, h, y, .. } = fills[0] else { unreachable!() };
        assert_eq!((*x, *w), (left + 100.0, 50.0));
        assert!(*h > 24.0, "the large font grows its printed row");
        assert_eq!(*y, t.head_height() + 12.0, "the second data row");
    }

    #[test]
    fn printed_label_cells_take_their_format_and_conditional_colours_win() {
        use crate::cellformat::{CellFormat, FormatTarget, LabelKind};
        use crate::condformat::{CondFormat, CondRange, Rule};
        let mut ws = sheet();
        ws.apply_cell_format(
            FormatTarget::label_rows(vec![ColumnId(1)], vec![LabelKind::LongName]),
            CellFormat { bold: Some(true), fill: Some(Color::rgb(1, 2, 3)), ..Default::default() },
        );
        // B: manual fill and text colour on every row; a conditional rule colours the maximum.
        ws.apply_cell_format(
            FormatTarget::whole_columns(vec![ColumnId(2)]),
            CellFormat {
                fill: Some(Color::rgb(9, 9, 9)),
                text_color: Some(Color::rgb(9, 9, 8)),
                bold: Some(true),
                ..Default::default()
            },
        );
        let colours = |fill, font| crate::condformat::Colours { fill: Some(fill), font: Some(font) };
        let rule = CondFormat::new(
            &ws,
            CondRange::whole_columns(vec![ColumnId(2)]),
            Rule::MinMax {
                dir: crate::condformat::Direction::ColumnWise,
                max: colours(crate::condformat::MAX_FILL, crate::condformat::MAX_FONT),
                min: colours(crate::condformat::MIN_FILL, crate::condformat::MIN_FONT),
            },
        );
        ws.cond_formats.push(rule);
        let t = SheetTable::new(&ws, PrintStyle::default());
        let (pages, _) = t.pages_for(&setup());
        let ops = t.draw_page(&pages[0], 1);
        assert!(matches!(text_op(&ops, "Index"), PrintOp::Text { bold: true, .. }));
        assert!(ops.iter().any(|o| matches!(o, PrintOp::Fill { color, .. } if *color == Color::rgb(1, 2, 3))));
        // Of 40 rows of B, the smallest and the largest get the conditional fill instead.
        let manual = |o: &&PrintOp| matches!(o, PrintOp::Fill { color, .. } if *color == Color::rgb(9, 9, 9));
        assert_eq!(ops.iter().filter(manual).count(), 38);
        assert!(ops.iter().any(|o| matches!(o, PrintOp::Fill { color, .. } if *color == crate::condformat::MIN_FILL)));
        let PrintOp::Text { fmt, bold, .. } = text_op(&ops, "0.5") else { unreachable!() };
        assert_eq!(fmt.color, Some(crate::condformat::MIN_FONT));
        assert!(*bold, "manual bold stays under a conditional colour");
        let PrintOp::Text { fmt, .. } = text_op(&ops, "1.5") else { unreachable!() };
        assert_eq!(fmt.color, Some(Color::rgb(9, 9, 8)), "unmarked cells keep the manual colour");
    }

    #[test]
    fn worksheet_standard_colors_print_data_fill_and_data_and_label_text() {
        use crate::cellformat::CategoryColors;

        let mut ws = sheet();
        let yellow = Color::rgb(255, 255, 0);
        ws.standard_colors = CategoryColors { text_color: Some(Color::RED), fill: Some(yellow) };
        let table = SheetTable::new(&ws, PrintStyle::default());
        let (pages, _) = table.pages_for(&setup());
        let ops = table.draw_page(&pages[0], 1);
        let data_top = table.head_height();
        let fills = ops.iter().filter_map(|op| match op {
            PrintOp::Fill { y, color, .. } if *color == yellow => Some(*y),
            _ => None,
        });
        let first_fill = fills.reduce(f64::min);
        assert_eq!(first_fill, Some(data_top));
        let heading = head_name(&ws, 0);
        for (text, expected) in [("Index", Some(Color::RED)), ("t1", Some(Color::RED)), (heading.as_str(), None)] {
            let PrintOp::Text { fmt, .. } = text_op(&ops, text) else { unreachable!() };
            assert_eq!(fmt.color, expected, "{text}");
        }
    }

    #[test]
    fn worksheet_heading_colors_reach_the_printed_heads_and_captions() {
        use crate::cellformat::CategoryColors;

        let mut ws = sheet();
        let col_fill = Color::rgb(22, 33, 44);
        let row_fill = Color::rgb(55, 66, 77);
        ws.label_colors.column_header = CategoryColors { text_color: Some(Color::RED), fill: Some(col_fill) };
        ws.label_colors.row_header = CategoryColors { text_color: Some(Color::BLUE), fill: Some(row_fill) };
        let back: Worksheet = serde_json::from_value(serde_json::to_value(&ws).unwrap()).unwrap();
        assert_eq!(back.label_colors, ws.label_colors);
        let table = SheetTable::new(&ws, PrintStyle::default());
        let (row_header_width, column_header_height) = table.heading_extent();
        let (pages, _) = table.pages_for(&setup());
        let ops = table.draw_page(&pages[0], 1);

        assert!(matches!(ops[0], PrintOp::Fill { y, h, color, .. }
            if y == 0.0 && h == column_header_height && color == col_fill));
        assert!(ops.iter().any(|op| matches!(op, PrintOp::Fill { x, y, w, color, .. }
            if *x == 0.0 && *y == column_header_height && *w == row_header_width && *color == row_fill)));
        let heading = head_name(&ws, 0);
        for (text, expected) in [
            (heading.as_str(), Some(Color::RED)),
            ("Long Name", Some(Color::BLUE)),
            ("2", Some(Color::BLUE)),
            ("Index", None),
            ("t1", None),
        ] {
            let PrintOp::Text { fmt, .. } = text_op(&ops, text) else { unreachable!() };
            assert_eq!(fmt.color, expected, "{text}");
        }
        assert!(back.format_index().is_empty(), "heading colors are separate from cell formatting");
    }

    #[test]
    fn a_long_sheet_runs_over_pages_and_numbers_them() {
        let mut ws = sheet();
        for c in &mut ws.columns {
            c.width = Some(40); // 250 pt each: only one fits beside the row numbers on a portrait page
        }
        let t = SheetTable::new(&ws, PrintStyle::default());
        let (pages, area) = t.pages_for(&setup());
        assert_eq!(area, (468.0, 648.0));
        // (648 - 16 footer - 48 head) / 12 = 48 rows per page: 40 rows fit; 468 - 30 = 438: one column.
        assert_eq!(pages.len(), 3);
        let last = t.draw_page(&pages[2], 3);
        assert!(last.iter().any(|o| matches!(o, PrintOp::Text { text, .. } if text == "Page 3 of 3")));
        // Nothing is drawn outside the printed area.
        for p in &pages {
            for o in t.draw_page(p, pages.len()) {
                if let PrintOp::Line { x2, y2, .. } = o {
                    assert!(x2 <= area.0 + 1e-6 && y2 <= area.1 + 1e-6);
                }
            }
        }
    }

    #[test]
    fn filtered_rows_are_left_out_and_keep_their_own_numbers() {
        let mut ws = sheet();
        ws.filter = Some(crate::rowfilter::RowFilter {
            condition: "A > 38".into(),
            enabled: true,
            keep: (1..=40).map(|i| i > 38).collect(),
        });
        let t = SheetTable::new(&ws, PrintStyle::default());
        assert_eq!(t.row_count(), 2);
        let (pages, _) = t.pages_for(&setup());
        let ops = t.draw_page(&pages[0], 1);
        let has = |s: &str| ops.iter().any(|o| matches!(o, PrintOp::Text { text, .. } if text == s));
        assert!(has("39") && has("40") && !has("t1") && !has("t38"));
    }

    #[test]
    fn page_breaks_mark_the_last_row_and_column_of_each_band_but_the_last() {
        let mut sheet = Worksheet::new("S");
        for k in 0..6 {
            let mut c = Column::new(
                ColumnId(k + 1),
                crate::column::default_short_name(k as usize),
                crate::column::Designation::Y,
                ColumnData::numeric((0..200).map(f64::from).collect()),
            );
            c.width = Some(30);
            sheet.columns.push(c);
        }
        let table = SheetTable::new(&sheet, PrintStyle::default());
        let (w, h) = (300.0, 400.0);
        let pages = table.pages(w, h);
        let breaks = table.page_breaks(w, h);
        let row_ends: BTreeSet<usize> = pages.iter().filter(|p| p.rows.end < 200).map(|p| p.rows.end - 1).collect();
        assert!(!row_ends.is_empty(), "200 rows take more than one page");
        assert_eq!(breaks.rows, row_ends);
        assert!(!breaks.rows.contains(&199), "nothing follows the last row");
        let bands = pages.iter().map(|p| (p.cols.start, p.cols.end)).collect::<BTreeSet<_>>().len();
        assert_eq!(breaks.columns.len(), bands - 1);
        let single_page = table.page_breaks(10_000.0, 100_000.0);
        assert!(single_page.rows.is_empty() && single_page.columns.is_empty());
        assert_eq!(
            single_page.bounds,
            Some(PrintBounds { first_row: 0, last_row: 199, first_column: ColumnId(1), last_column: ColumnId(6) }),
        );
        assert_eq!(breaks.bounds, single_page.bounds);
    }

    #[test]
    fn print_bounds_follow_visible_cells_in_sheet_order() {
        let mut sheet = sheet();
        sheet.columns[0].hidden = true;
        sheet.columns.swap(1, 2);
        sheet.filter = Some(crate::rowfilter::RowFilter {
            condition: "A > 2 && A < 40".into(),
            enabled: true,
            keep: (1..=40).map(|i| i > 2 && i < 40).collect(),
        });
        let (w, h) = print_area(&setup());
        assert_eq!(
            SheetTable::new(&sheet, PrintStyle::default()).page_breaks(w, h).bounds,
            Some(PrintBounds { first_row: 2, last_row: 38, first_column: ColumnId(3), last_column: ColumnId(2) }),
        );
        sheet.filter.as_mut().unwrap().keep.fill(false);
        assert_eq!(SheetTable::new(&sheet, PrintStyle::default()).page_breaks(w, h), PageBreaks::default());
    }
}

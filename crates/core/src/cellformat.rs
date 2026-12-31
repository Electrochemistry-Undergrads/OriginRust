//! Worksheet cell formats (T59): bold, italic, underline, font, size, text and fill colour and
//! horizontal alignment of data cells and of label rows. Origin's Format Cells window and the
//! Format toolbar set them. Origin documents conditional fill taking priority over manual fill;
//! conditional text-colour priority remains unmeasured. Native control measurements and Argos's
//! other rules are recorded in docs/spec/workbook-model.md "Cell formats".
//!
//! A sheet keeps an ordered list of [`FormatRange`]s. A range names columns by their stable id
//! and either a span of data rows or some label rows, and carries a [`CellFormat`] whose unset
//! properties leave the cell as it was. Where ranges overlap, the later range wins property by
//! property. Formatting whole columns is one record, never one per row. Row inserts, deletes
//! and sorts move the spans with the cells (like cell notes), column deletes drop ids.

use crate::color::Color;
use crate::column::{Column, ColumnData};
use crate::condformat::CellStyle;
use crate::format::{Meaning, NumberFormat};
use crate::ids::ColumnId;
use crate::sheet_view::SheetView;
use crate::worksheet::Worksheet;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum HAlign {
    /// The default of the cell's kind (left for text, right for numbers); lets a later range
    /// undo an earlier alignment.
    Auto,
    Left,
    Center,
    Right,
}

/// Vertical alignment of a cell's text where the cell says one (an imported Excel cell). A cell
/// without it is drawn centred in height, so `Middle` looks the same and only keeps the choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum VAlign {
    Top,
    Middle,
}

/// Format Cells > Ellipsis: how one line of data text that does not fit its cell is shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ellipsis {
    /// Cut off at the edge of the cell.
    None,
    /// Cut off and ended with "...".
    Dots,
    /// The cell is filled with "#" signs: Origin's default for data cells, numbers and text.
    #[default]
    Hashes,
}

/// The look of a cell; `None` leaves that property to earlier ranges or to the default.
/// An empty `font` name means "the default font", a size of 0 "the default size", a fill or text
/// colour with zero alpha "no fill" / "the default colour" and [`HAlign::Auto`] "the default
/// alignment"; each lets a later range undo an earlier one.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct CellFormat {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bold: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub italic: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub underline: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub font: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_pt: Option<f32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub h_align: Option<HAlign>,
    /// Set Data Style > Rich Text (T208): the cell draws Origin's label markup as styled text.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rich_text: Option<bool>,
    /// Set Data Style > Float (T214): text too wide for the cell runs on over empty cells to its right.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub float: Option<bool>,
    /// Set Data Style > Wrap Text (T753): text too wide for the cell goes on in further lines of the
    /// cell. Unset is one line, so sheets made before this switch look as they did. Numbers never wrap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    /// Format Cells > Disable Editing: typing and the cell editor leave the cell alone. Paste,
    /// Delete and scripts still change it, as in Origin.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub read_only: Option<bool>,
    /// Format Cells > Ellipsis.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ellipsis: Option<Ellipsis>,
    /// Format Cells > Format/Display/Digits: how this cell shows its number, over the column's
    /// format. It has no effect in a date, time, month or weekday column, nor on a text cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub number: Option<NumberFormat>,
    /// A line through the text (an imported Excel font, T826).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub strikeout: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub v_align: Option<VAlign>,
}

impl CellFormat {
    pub fn is_empty(&self) -> bool {
        *self == CellFormat::default()
    }

    /// Sets every property that `over` sets.
    pub fn merge(&mut self, over: &CellFormat) {
        macro_rules! take {
            ($($f:ident),*) => {$(if over.$f.is_some() { self.$f = over.$f.clone(); })*};
        }
        take!(
            bold, italic, underline, font, size_pt, text_color, fill, h_align, rich_text, float, wrap, read_only,
            ellipsis, number, strikeout, v_align
        );
    }

    /// [`CellFormat::merge`] without cloning the font name (the caller borrows it instead).
    fn merge_except_font(&mut self, over: &CellFormat) {
        macro_rules! take {
            ($($f:ident),*) => {$(if over.$f.is_some() { self.$f = over.$f.clone(); })*};
        }
        take!(
            bold, italic, underline, size_pt, text_color, fill, h_align, rich_text, float, wrap, read_only, ellipsis,
            number, strikeout, v_align
        );
    }

    /// Unsets every property that `by` sets (the earlier range no longer matters for them).
    fn forget(&mut self, by: &CellFormat) {
        macro_rules! drop {
            ($($f:ident),*) => {$(if by.$f.is_some() { self.$f = None; })*};
        }
        drop!(
            bold, italic, underline, font, size_pt, text_color, fill, h_align, rich_text, float, wrap, read_only,
            ellipsis, number, strikeout, v_align
        );
    }
}

/// The smallest and largest cell font size drawn, in points. The grid, the print and the image
/// export all clamp to it, so a size outside it looks the same everywhere.
/// Origin's Format Cells takes a size of 1 to 255 points; another entry goes back to what was
/// there (measured 2026-12-23).
pub const MIN_CELL_PT: f32 = 1.0;
pub const MAX_CELL_PT: f32 = 255.0;

/// A cell font size as drawn: within [`MIN_CELL_PT`], [`MAX_CELL_PT`].
pub fn clamp_cell_pt(pt: f32) -> f32 {
    pt.clamp(MIN_CELL_PT, MAX_CELL_PT)
}

/// The data rows of a range: first row and last row (0-based, inclusive); `None` for the last row
/// runs to the end of the data and beyond.
pub type RowSpan = (usize, Option<usize>);

/// The label rows of a worksheet's column heads.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum LabelKind {
    LongName,
    Units,
    Comments,
    Formula,
    Param(String),
    SamplingInterval,
    /// The Sparklines row (T175).
    Sparklines,
    /// The Categories row (T187).
    Categories,
    /// The Filter row (T92).
    Filter,
}

impl LabelKind {
    pub(crate) fn uses_column_label_defaults(&self) -> bool {
        matches!(self, Self::LongName | Self::Units | Self::Comments | Self::Formula | Self::Param(_))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum FormatTarget {
    /// Data cells of these columns; `rows` `None` is every row of the column (whole columns).
    Cells {
        columns: Vec<ColumnId>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        rows: Option<RowSpan>,
    },
    /// The label cells of these columns in these label rows.
    LabelRows { columns: Vec<ColumnId>, rows: Vec<LabelKind> },
}

impl FormatTarget {
    /// Data cells of `columns` in rows `first..=last` (`None` runs to the end of the data); a span
    /// from row 0 to the end is stored as whole columns. Columns are kept sorted and unique.
    pub fn cells(columns: Vec<ColumnId>, first: usize, last: Option<usize>) -> Self {
        FormatTarget::Cells { columns: canon(columns), rows: (first != 0 || last.is_some()).then_some((first, last)) }
    }

    pub fn whole_columns(columns: Vec<ColumnId>) -> Self {
        FormatTarget::Cells { columns: canon(columns), rows: None }
    }

    pub fn label_rows(columns: Vec<ColumnId>, rows: Vec<LabelKind>) -> Self {
        FormatTarget::LabelRows { columns: canon(columns), rows }
    }

    /// Ends data cells that run on to the end of their columns after the first `rows` rows; false when
    /// they only started below those, so that nothing is left.
    pub fn end_before(&mut self, rows: usize) -> bool {
        let FormatTarget::Cells { rows: span, .. } = self else { return true };
        let (first, last) = span.unwrap_or((0, None));
        if last.is_some() {
            return true;
        }
        if first >= rows {
            return false;
        }
        *span = Some((first, Some(rows - 1)));
        true
    }

    /// Puts data cells `rows` further down on the columns `into` names; false for label cells, which an
    /// appended table does not bring.
    pub fn shift_into(&mut self, rows: usize, into: &HashMap<ColumnId, ColumnId>) -> bool {
        let FormatTarget::Cells { columns, rows: span } = self else { return false };
        *columns = canon(columns.iter().filter_map(|c| into.get(c).copied()).collect());
        let (first, last) = span.unwrap_or((0, None));
        *span = Some((first + rows, last.map(|l| l + rows)));
        !columns.is_empty()
    }

    pub(crate) fn retain_columns(&mut self, keep: impl Fn(ColumnId) -> bool) {
        match self {
            FormatTarget::Cells { columns, .. } | FormatTarget::LabelRows { columns, .. } => {
                columns.retain(|c| keep(*c))
            }
        }
    }

    pub fn columns(&self) -> &[ColumnId] {
        match self {
            FormatTarget::Cells { columns, .. } | FormatTarget::LabelRows { columns, .. } => columns,
        }
    }
}

fn canon(mut columns: Vec<ColumnId>) -> Vec<ColumnId> {
    columns.sort();
    columns.dedup();
    columns
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormatRange {
    pub target: FormatTarget,
    pub style: CellFormat,
    /// Read from the imported file (Import Cell Formats, T826). Re-Import replaces these ranges with the
    /// file's formats as they are then; the others are the user's and stay on top of them.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub imported: bool,
}

// ----- row spans ---------------------------------------------------------------------------

/// A span as inclusive bounds, the open end as `usize::MAX`.
fn bounds(rows: Option<RowSpan>) -> (usize, usize) {
    match rows {
        None => (0, usize::MAX),
        Some((a, b)) => (a, b.unwrap_or(usize::MAX)),
    }
}

fn span(first: usize, last: usize) -> Option<RowSpan> {
    if last == usize::MAX { (first != 0).then_some((first, None)) } else { Some((first, Some(last))) }
}

fn span_covers(outer: Option<RowSpan>, inner: Option<RowSpan>) -> bool {
    let (a, b) = bounds(outer);
    let (c, d) = bounds(inner);
    a <= c && d <= b
}

/// `rows` without the rows of `cut`: zero, one or two spans.
fn span_minus(rows: Option<RowSpan>, cut: Option<RowSpan>) -> Vec<Option<RowSpan>> {
    let (a, b) = bounds(rows);
    let (c, d) = bounds(cut);
    if d < a || c > b {
        return vec![rows];
    }
    let mut out = Vec::new();
    if a < c {
        out.push(span(a, c - 1));
    }
    if b > d {
        out.push(span(d + 1, b));
    }
    out
}

/// Spans of the new rows of the rows in `rows` after a reorder of `len` rows (rows beyond the sheet
/// length `n` stay where they are, rows the order leaves out are dropped). `places` is the order turned
/// round, `(old row, new row)` sorted by old row, so that a range costs what its own rows cost and not a
/// walk through the whole sheet. The open-ended tail starts at the NEW length `len`, which is where
/// appended rows go when the order dropped rows (a filter in place), so they are covered as before.
fn span_reorder(rows: Option<RowSpan>, places: &[(usize, usize)], len: usize, n: usize) -> Vec<Option<RowSpan>> {
    // Whole columns look the same after any order.
    if rows.is_none() {
        return vec![None];
    }
    let (a, b) = bounds(rows);
    let first = places.partition_point(|p| p.0 < a);
    let mut moved: Vec<usize> = places[first..].iter().take_while(|p| p.0 <= b).map(|p| p.1).collect();
    moved.sort_unstable();
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for r in moved {
        match runs.last_mut() {
            Some(last) if r == last.1 + 1 => last.1 = r,
            _ => runs.push((r, r)),
        }
    }
    if b >= n {
        runs.push((a.max(len), b));
    }
    runs.sort();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for (s, e) in runs {
        match merged.last_mut() {
            Some(last) if last.1 == usize::MAX || s <= last.1 + 1 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    merged.into_iter().map(|(s, e)| span(s, e)).collect()
}

/// Worksheet Properties category colors, below per-range formatting.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CategoryColors {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<Color>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fill: Option<Color>,
}

impl CategoryColors {
    pub fn is_empty(&self) -> bool {
        self.text_color.is_none() && self.fill.is_none()
    }

    fn with_fallback(self, fallback: Self) -> Self {
        Self { text_color: self.text_color.or(fallback.text_color), fill: self.fill.or(fallback.fill) }
    }
}

pub type DataColors = CategoryColors;

/// Colors for individual worksheet label rows and headings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LabelColors {
    #[serde(default, skip_serializing_if = "CategoryColors::is_empty")]
    pub long_name: CategoryColors,
    #[serde(default, skip_serializing_if = "CategoryColors::is_empty")]
    pub units: CategoryColors,
    #[serde(default, skip_serializing_if = "CategoryColors::is_empty")]
    pub comments: CategoryColors,
    #[serde(default, skip_serializing_if = "CategoryColors::is_empty")]
    pub formula: CategoryColors,
    #[serde(default, skip_serializing_if = "CategoryColors::is_empty")]
    pub column_header: CategoryColors,
    #[serde(default, skip_serializing_if = "CategoryColors::is_empty")]
    pub row_header: CategoryColors,
}

impl LabelColors {
    pub fn label_rows(&self) -> [CategoryColors; 4] {
        [self.long_name, self.units, self.comments, self.formula]
    }

    pub fn is_empty(&self) -> bool {
        self.label_rows().iter().all(CategoryColors::is_empty)
            && self.column_header.is_empty()
            && self.row_header.is_empty()
    }

    fn for_row(&self, row: &LabelKind) -> CategoryColors {
        match row {
            LabelKind::LongName => self.long_name,
            LabelKind::Units => self.units,
            LabelKind::Comments => self.comments,
            LabelKind::Formula => self.formula,
            _ => CategoryColors::default(),
        }
    }
}

// ----- resolved styles ---------------------------------------------------------------------

/// What a cell looks like after all ranges (and conditional colours) are applied. Borrows the
/// font name from the sheet so that resolving a cell allocates nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ResolvedStyle<'a> {
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub font: Option<&'a str>,
    pub size_pt: Option<f32>,
    pub text_color: Option<Color>,
    pub fill: Option<Color>,
    pub h_align: Option<HAlign>,
    /// Set Data Style > Rich Text (T208).
    pub rich_text: bool,
    /// Set Data Style > Float (T214).
    pub float: bool,
    /// Set Data Style > Wrap Text (T753).
    pub wrap: bool,
    /// Format Cells > Disable Editing.
    pub read_only: bool,
    /// Format Cells > Ellipsis.
    pub ellipsis: Ellipsis,
    /// The cell's own number format, over its column's.
    pub number: Option<NumberFormat>,
    pub strikeout: bool,
    pub v_align: Option<VAlign>,
}

impl ResolvedStyle<'_> {
    /// The text of a data cell as the sheet shows it: in the cell's own number format when it has
    /// one, and a missing value blank where the view (or `blank_by_default`) says so.
    pub fn data_text(&self, view: &SheetView, column: &Column, row: usize, blank_by_default: bool) -> String {
        view.data_text_as(column, row, self.own_number(column, row).unwrap_or(column.format), blank_by_default)
    }

    /// The number format of this cell's own, when its column and content take one.
    pub fn own_number(&self, column: &Column, row: usize) -> Option<NumberFormat> {
        let format = self.number?;
        let column_takes_it = column.format.meaning() == Meaning::Number;
        let number = match &column.data {
            ColumnData::Numeric(v) => row < v.len(),
            ColumnData::Text(_) => false,
            ColumnData::Mixed { numbers, .. } => {
                column.data.text_cell(row).is_none() && !column.data.is_empty_cell(row) && row < numbers.len()
            }
        };
        (column_takes_it && number).then_some(format)
    }

    /// True when nothing differs from an unformatted cell.
    pub fn is_default(&self) -> bool {
        *self == ResolvedStyle::default()
    }

    /// Matched conditional fill wins over manual fill, as Origin documents. Text-colour priority
    /// is Argos's unmeasured choice; bold, italic, underline, font, size and alignment are unaffected.
    pub fn with_conditional(mut self, cond: Option<CellStyle>) -> Self {
        if let Some(c) = cond {
            self.fill = c.fill.or(self.fill);
            self.text_color = c.font.or(self.text_color);
        }
        self
    }
}

fn visible(c: Option<Color>) -> Option<Color> {
    c.filter(|c| c.a != 0)
}

/// One stretch of rows of a column with one resolved format.
#[derive(Clone, Debug)]
struct Seg {
    first: usize,
    /// Inclusive; `usize::MAX` is open.
    last: usize,
    style: CellFormat,
    /// The range whose font name wins here.
    font: Option<u32>,
}

/// Which ranges of a sheet reach each column, for fast per-cell lookups. Built once per document
/// revision. Data cells: per column a sorted list of non-overlapping row stretches with the
/// resolved format of each (later ranges win), found by binary search, so a lookup costs
/// O(log n) however many ranges there are. Label cells walk the few ranges of their column.
#[derive(Clone, Debug, Default)]
pub struct FormatIndex {
    cells: HashMap<ColumnId, Vec<Seg>>,
    labels: HashMap<ColumnId, Vec<u32>>,
    has_default_styles: bool,
}

/// The stretches of one column from its ranges (`(span, range index)` in range order).
fn segments(sheet: &Worksheet, ranges: &[(usize, usize, u32)]) -> Vec<Seg> {
    // Sweep the boundaries; `active` holds the ranges over the current stretch, in range order.
    let mut events: Vec<(usize, bool, u32)> = Vec::with_capacity(ranges.len() * 2);
    for &(a, b, i) in ranges {
        events.push((a, true, i));
        if b != usize::MAX {
            events.push((b + 1, false, i));
        }
    }
    events.sort_by_key(|e| e.0);
    let mut active: std::collections::BTreeSet<u32> = Default::default();
    let mut out: Vec<Seg> = Vec::new();
    let mut k = 0;
    while k < events.len() {
        let at = events[k].0;
        while k < events.len() && events[k].0 == at {
            let (_, add, i) = events[k];
            if add {
                active.insert(i);
            } else {
                active.remove(&i);
            }
            k += 1;
        }
        if active.is_empty() {
            continue;
        }
        let last = events.get(k).map_or(usize::MAX, |e| e.0 - 1);
        let mut f = CellFormat::default();
        let mut font = None;
        for &i in &active {
            let st = &sheet.cell_formats[i as usize].style;
            f.merge_except_font(st);
            if st.font.is_some() {
                font = Some(i);
            }
        }
        let name = |s: &Seg| s.font.map(|i| sheet.cell_formats[i as usize].style.font.as_deref());
        let seg = Seg { first: at, last, style: f, font };
        match out.last_mut() {
            Some(prev)
                if prev.last != usize::MAX
                    && prev.last + 1 == at
                    && prev.style == seg.style
                    && name(prev) == name(&seg) =>
            {
                prev.last = seg.last;
            }
            _ => out.push(seg),
        }
    }
    out
}

impl FormatIndex {
    pub fn new(sheet: &Worksheet) -> Self {
        let mut ix = FormatIndex {
            has_default_styles: sheet.font_defaults.has_cell_fonts()
                || !sheet.data_color_defaults().is_empty()
                || sheet.has_label_cell_colors(),
            ..Default::default()
        };
        let mut spans: HashMap<ColumnId, Vec<(usize, usize, u32)>> = HashMap::new();
        for (i, r) in sheet.cell_formats.iter().enumerate() {
            match &r.target {
                FormatTarget::Cells { columns, rows } => {
                    let (a, b) = bounds(*rows);
                    for c in columns {
                        spans.entry(*c).or_default().push((a, b, i as u32));
                    }
                }
                FormatTarget::LabelRows { columns, .. } => {
                    for c in columns {
                        ix.labels.entry(*c).or_default().push(i as u32);
                    }
                }
            }
        }
        for (c, list) in spans {
            ix.cells.insert(c, segments(sheet, &list));
        }
        ix
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty() && self.labels.is_empty() && !self.has_default_styles
    }

    /// The format of a data cell of `sheet` (the sheet the index was built from).
    pub fn resolve<'a>(&self, sheet: &'a Worksheet, column: ColumnId, row: usize) -> ResolvedStyle<'a> {
        let segment = self.cells.get(&column).and_then(|list| {
            let at = list.partition_point(|s| s.first <= row);
            at.checked_sub(1).map(|i| &list[i]).filter(|s| row <= s.last)
        });
        let empty = CellFormat::default();
        let style = segment.map_or(&empty, |seg| &seg.style);
        let font = segment.and_then(|seg| seg.font).and_then(|i| sheet.cell_formats[i as usize].style.font.as_deref());
        sheet.font_defaults.data_style(finish(style, font, sheet.data_color_defaults()))
    }

    /// The format of a label cell.
    pub fn resolve_label<'a>(&self, sheet: &'a Worksheet, column: ColumnId, row: &LabelKind) -> ResolvedStyle<'a> {
        let ranges = self.labels.get(&column).map(Vec::as_slice).unwrap_or_default();
        let mut f = CellFormat::default();
        let mut font: Option<&'a str> = None;
        for &i in ranges {
            let r = &sheet.cell_formats[i as usize];
            let FormatTarget::LabelRows { rows, .. } = &r.target else { continue };
            if rows.contains(row) {
                f.merge_except_font(&r.style);
                if let Some(name) = &r.style.font {
                    font = Some(name.as_str());
                }
            }
        }
        sheet.font_defaults.label_style(row, finish(&f, font, sheet.label_color_defaults(row)))
    }
}

fn finish<'a>(f: &CellFormat, font: Option<&'a str>, colors: CategoryColors) -> ResolvedStyle<'a> {
    ResolvedStyle {
        bold: f.bold.unwrap_or(false),
        italic: f.italic.unwrap_or(false),
        underline: f.underline.unwrap_or(false),
        font: font.filter(|n| !n.is_empty()),
        size_pt: f.size_pt.filter(|p| *p > 0.0),
        text_color: visible(f.text_color.or(colors.text_color)),
        fill: visible(f.fill.or(colors.fill)),
        h_align: f.h_align.filter(|a| *a != HAlign::Auto),
        rich_text: f.rich_text.unwrap_or(false),
        float: f.float.unwrap_or(false),
        wrap: f.wrap.unwrap_or(false),
        read_only: f.read_only.unwrap_or(false),
        ellipsis: f.ellipsis.unwrap_or_default(),
        number: f.number,
        strikeout: f.strikeout.unwrap_or(false),
        v_align: f.v_align,
    }
}

// ----- the sheet's operations --------------------------------------------------------------

impl Worksheet {
    pub fn has_category_colors(&self) -> bool {
        !self.data_color_defaults().is_empty() || !self.column_label_colors.is_empty() || !self.label_colors.is_empty()
    }

    /// Whether the column-label categories explicitly set text or fill colors.
    pub fn has_label_cell_colors(&self) -> bool {
        !self.column_label_colors.is_empty() || self.label_colors.label_rows().iter().any(|color| !color.is_empty())
    }

    pub fn column_header_style(&self) -> ResolvedStyle<'_> {
        ResolvedStyle {
            text_color: visible(self.label_colors.column_header.text_color),
            fill: visible(self.label_colors.column_header.fill),
            ..self.font_defaults.column_header_style()
        }
    }

    pub fn row_header_style(&self) -> ResolvedStyle<'_> {
        ResolvedStyle {
            text_color: visible(self.label_colors.row_header.text_color),
            fill: visible(self.label_colors.row_header.fill),
            ..self.font_defaults.row_header_style()
        }
    }

    /// The category colors of a data cell below per-range formatting.
    pub fn data_color_defaults(&self) -> CategoryColors {
        self.data_colors.with_fallback(self.standard_colors)
    }

    /// The category colors of a label below per-range formatting.
    pub fn label_color_defaults(&self, row: &LabelKind) -> CategoryColors {
        if !row.uses_column_label_defaults() {
            return CategoryColors::default();
        }
        let colors = self.label_colors.for_row(row).with_fallback(self.column_label_colors);
        CategoryColors { text_color: colors.text_color.or(self.standard_colors.text_color), ..colors }
    }

    pub fn format_index(&self) -> FormatIndex {
        FormatIndex::new(self)
    }

    /// The format of one data cell. Walks every range: use a [`FormatIndex`] to draw many cells.
    pub fn cell_format_at(&self, column: ColumnId, row: usize) -> ResolvedStyle<'_> {
        FormatIndex::new(self).resolve(self, column, row)
    }

    /// Applies `style` to the target: the properties it sets override what the cells had. Adds
    /// one range (or extends the last one when it is the same target or the same style on
    /// neighbouring cells) and drops what the new range makes redundant. Returns true when the
    /// sheet changed.
    pub fn apply_cell_format(&mut self, target: FormatTarget, style: CellFormat) -> bool {
        let target = match target {
            FormatTarget::Cells { columns, rows } => {
                FormatTarget::Cells { columns: canon(columns), rows: rows.filter(|r| *r != (0, None)) }
            }
            FormatTarget::LabelRows { columns, mut rows } => {
                rows.dedup();
                FormatTarget::LabelRows { columns: canon(columns), rows }
            }
        };
        if target.columns().is_empty() || style.is_empty() {
            return false;
        }
        // Without an older range inside the new one, only the last range can change: no copy to compare with is needed.
        let formats = Arc::make_mut(&mut self.cell_formats);
        if !formats.iter().any(|r| r.style.is_empty() || covers(&target, &r.target)) {
            if let Some(last) = formats.last_mut().filter(|last| !last.imported && last.style == style) {
                let was = last.target.clone();
                if join(&mut last.target, &target) {
                    return last.target != was;
                }
            }
            formats.push(FormatRange { target, style, imported: false });
            return true;
        }
        let before = self.cell_formats.clone();
        // Older ranges wholly inside the new one lose the properties the new one sets.
        let formats = Arc::make_mut(&mut self.cell_formats);
        for r in formats.iter_mut() {
            if covers(&target, &r.target) {
                r.style.forget(&style);
            }
        }
        formats.retain(|r| !r.style.is_empty());
        let joined = match formats.last_mut() {
            Some(last) if last.target == target && !last.imported => {
                last.style.merge(&style);
                true
            }
            Some(last) => !last.imported && last.style == style && join(&mut last.target, &target),
            None => false,
        };
        if !joined {
            formats.push(FormatRange { target, style, imported: false });
        }
        self.cell_formats != before
    }

    /// Removes the formats of the target's cells (Clear Formats); ranges that reach beyond it are
    /// cut. Data cells and label cells are separate targets. Returns true when anything changed.
    pub fn clear_cell_formats(&mut self, target: &FormatTarget) -> bool {
        let old = Arc::unwrap_or_clone(std::mem::take(&mut self.cell_formats));
        let mut out = Vec::with_capacity(old.len());
        let mut changed = false;
        for r in old {
            match (&r.target, target) {
                (FormatTarget::Cells { columns, rows }, FormatTarget::Cells { columns: tc, rows: tr }) => {
                    let (hit, keep): (Vec<ColumnId>, Vec<ColumnId>) = columns.iter().partition(|c| tc.contains(c));
                    if hit.is_empty() {
                        out.push(r);
                        continue;
                    }
                    changed = true;
                    if !keep.is_empty() {
                        out.push(FormatRange {
                            target: FormatTarget::Cells { columns: keep, rows: *rows },
                            style: r.style.clone(),
                            imported: r.imported,
                        });
                    }
                    for piece in span_minus(*rows, *tr) {
                        out.push(FormatRange {
                            target: FormatTarget::Cells { columns: hit.clone(), rows: piece },
                            style: r.style.clone(),
                            imported: r.imported,
                        });
                    }
                }
                (FormatTarget::LabelRows { columns, rows }, FormatTarget::LabelRows { columns: tc, rows: tr }) => {
                    let (hit, keep): (Vec<ColumnId>, Vec<ColumnId>) = columns.iter().partition(|c| tc.contains(c));
                    let left: Vec<LabelKind> = rows.iter().filter(|l| !tr.contains(l)).cloned().collect();
                    if hit.is_empty() || left.len() == rows.len() {
                        out.push(r);
                        continue;
                    }
                    changed = true;
                    if !keep.is_empty() {
                        out.push(FormatRange {
                            target: FormatTarget::LabelRows { columns: keep, rows: rows.clone() },
                            style: r.style.clone(),
                            imported: r.imported,
                        });
                    }
                    if !left.is_empty() {
                        out.push(FormatRange {
                            target: FormatTarget::LabelRows { columns: hit, rows: left },
                            style: r.style.clone(),
                            imported: r.imported,
                        });
                    }
                }
                _ => out.push(r),
            }
        }
        self.cell_formats = Arc::new(out);
        changed
    }

    /// Renames the columns of the ranges (`map` gives the new id, or `None` when the column is
    /// gone) and drops ranges left with no column. Used wherever a sheet's columns get new ids
    /// (duplicate, append) or are deleted.
    pub fn remap_format_columns(&mut self, map: &dyn Fn(ColumnId) -> Option<ColumnId>) {
        if self.cell_formats.is_empty() {
            return;
        }
        let formats = Arc::make_mut(&mut self.cell_formats);
        for r in formats.iter_mut() {
            let columns = match &mut r.target {
                FormatTarget::Cells { columns, .. } | FormatTarget::LabelRows { columns, .. } => columns,
            };
            *columns = canon(columns.iter().filter_map(|c| map(*c)).collect());
        }
        formats.retain(|r| !r.target.columns().is_empty());
    }

    /// Rebuilds the data-cell ranges: a range with columns both in and out of `touched` is split in
    /// two, and the rows of the part in `touched` become the spans `f` returns (none drops it).
    fn map_format_rows(
        &mut self,
        touched: &dyn Fn(ColumnId) -> bool,
        f: &dyn Fn(Option<RowSpan>) -> Vec<Option<RowSpan>>,
    ) {
        let old = Arc::unwrap_or_clone(std::mem::take(&mut self.cell_formats));
        let mut out: Vec<FormatRange> = Vec::with_capacity(old.len());
        for r in old {
            let FormatTarget::Cells { columns, rows } = &r.target else {
                out.push(r);
                continue;
            };
            let (hit, rest): (Vec<ColumnId>, Vec<ColumnId>) = columns.iter().partition(|c| touched(**c));
            if hit.is_empty() {
                out.push(r);
                continue;
            }
            if !rest.is_empty() {
                out.push(FormatRange {
                    target: FormatTarget::Cells { columns: rest, rows: *rows },
                    style: r.style.clone(),
                    imported: r.imported,
                });
            }
            for piece in f(*rows) {
                out.push(FormatRange {
                    target: FormatTarget::Cells { columns: hit.clone(), rows: piece },
                    style: r.style.clone(),
                    imported: r.imported,
                });
            }
        }
        self.cell_formats = Arc::new(out);
        self.coalesce_formats();
    }

    /// Merges records with the same columns and style whose row spans touch or overlap, so a
    /// reorder leaves one record per run of rows rather than one per piece. Merging only matters
    /// when ranges of different styles overlap (the later wins), so when some do, only records
    /// next to each other in the list are merged and the order is untouched.
    fn coalesce_formats(&mut self) {
        if self.cell_formats.len() < 2 {
            return;
        }
        // Different styles overlapping on a shared column? Sweep each column's spans by start. Not where there is one style only.
        let mut per_col: HashMap<ColumnId, Vec<(usize, usize, usize)>> = HashMap::new();
        let cells = |r: &&FormatRange| matches!(r.target, FormatTarget::Cells { .. });
        let mut styles = self.cell_formats.iter().filter(cells).map(|r| &r.style);
        let one_style = styles.next().is_none_or(|first| styles.all(|style| style == first));
        for (i, r) in self.cell_formats.iter().enumerate().filter(|_| !one_style) {
            if let FormatTarget::Cells { columns, rows } = &r.target {
                let (a, b) = bounds(*rows);
                for c in columns {
                    per_col.entry(*c).or_default().push((a, b, i));
                }
            }
        }
        let mut conflict = false;
        'cols: for list in per_col.values_mut() {
            list.sort_unstable();
            let mut max: Option<(usize, usize)> = None; // (end, record)
            for &(a, b, i) in list.iter() {
                if let Some((end, m)) = max
                    && a <= end
                    && self.cell_formats[m].style != self.cell_formats[i].style
                {
                    conflict = true;
                    break 'cols;
                }
                if max.is_none_or(|(end, _)| b > end) {
                    max = Some((b, i));
                }
            }
        }
        let old = Arc::unwrap_or_clone(std::mem::take(&mut self.cell_formats));
        let mut out: Vec<FormatRange> = Vec::new();
        if conflict {
            for r in old {
                if let Some(last) = out.last_mut()
                    && last.style == r.style
                    && last.imported == r.imported
                    && join_spans(&mut last.target, &r.target)
                {
                    continue;
                }
                out.push(r);
            }
            self.cell_formats = Arc::new(out);
            return;
        }
        // Order does not matter: merge every group of the same columns and style by span.
        let mut groups: HashMap<String, usize> = HashMap::new();
        let mut order: Vec<(FormatRange, Vec<(usize, usize)>)> = Vec::new();
        let mut last = None;
        for r in old {
            match &r.target {
                FormatTarget::Cells { columns, rows } => {
                    // Mostly the group of the record before: found without writing the style as text.
                    let same = |group: &FormatRange| {
                        matches!(&group.target, FormatTarget::Cells { columns: c, .. } if c == columns)
                            && group.imported == r.imported
                            && group.style == r.style
                    };
                    if let Some(g) = last.filter(|&g: &usize| same(&order[g].0)) {
                        order[g].1.push(bounds(*rows));
                        continue;
                    }
                    let key = format!("{columns:?}{:?}{}", r.style, r.imported);
                    let g = *groups.entry(key).or_insert_with(|| {
                        order.push((r.clone(), Vec::new()));
                        order.len() - 1
                    });
                    order[g].1.push(bounds(*rows));
                    last = Some(g);
                }
                FormatTarget::LabelRows { .. } => order.push((r, Vec::new())),
            }
        }
        for (r, mut spans) in order {
            if spans.is_empty() {
                out.push(r);
                continue;
            }
            spans.sort_unstable();
            let FormatTarget::Cells { columns, .. } = &r.target else { unreachable!() };
            let mut merged: Vec<(usize, usize)> = Vec::new();
            for (a, b) in spans {
                match merged.last_mut() {
                    Some(l) if l.1 == usize::MAX || a <= l.1 + 1 => l.1 = l.1.max(b),
                    _ => merged.push((a, b)),
                }
            }
            for (a, b) in merged {
                let rows = if a == 0 && b == usize::MAX { None } else { span(a, b) };
                out.push(FormatRange {
                    target: FormatTarget::Cells { columns: columns.clone(), rows },
                    style: r.style.clone(),
                    imported: r.imported,
                });
            }
        }
        self.cell_formats = Arc::new(out);
    }

    /// Moves the formats of these columns for `count` rows inserted before row `at`: spans that
    /// start at or below it move down, a span that contains it grows. Whole columns stay whole.
    pub fn formats_insert_rows(&mut self, columns: &[ColumnId], at: usize, count: usize) {
        if self.cell_formats.is_empty() || count == 0 {
            return;
        }
        self.map_format_rows(&|c| columns.contains(&c), &|rows| {
            let Some((a, b)) = rows else { return vec![None] };
            let (a, b) = if at <= a {
                (a + count, b.map(|l| l + count))
            } else if b.is_none_or(|l| at <= l) {
                (a, b.map(|l| l + count))
            } else {
                (a, b)
            };
            vec![Some((a, b))]
        });
    }

    /// Cuts the deleted `rows` out of the spans of these columns and moves up what is below; a
    /// span that was entirely deleted is dropped.
    pub fn formats_delete_rows(&mut self, columns: &[ColumnId], rows: Range<usize>) {
        if self.cell_formats.is_empty() || rows.is_empty() {
            return;
        }
        let len = rows.len();
        self.map_format_rows(&|c| columns.contains(&c), &|span| {
            let Some((a, b)) = span else { return vec![None] };
            if let Some(l) = b
                && a >= rows.start
                && l < rows.end
            {
                return Vec::new();
            }
            let a = if a >= rows.end { a - len } else { a.min(rows.start) };
            let b = b.map(|l| {
                if l >= rows.end {
                    l - len
                } else if l >= rows.start {
                    rows.start - 1
                } else {
                    l
                }
            });
            vec![Some((a, b))]
        });
    }

    /// Puts the formats of the columns for which `columns` is true on the rows `order` moves
    /// them to (new row i takes old row `order[i]`, as `Column::reorder_rows` does); rows the
    /// order leaves out lose their formats, rows at or beyond `rows` stay. The formats follow the
    /// rows, as cell notes do (Argos's choice, unmeasured).
    pub fn formats_reorder_rows(&mut self, columns: &dyn Fn(ColumnId) -> bool, order: &[usize], rows: usize) {
        if self.cell_formats.is_empty() {
            return;
        }
        let places = places(order, rows);
        self.map_format_rows(columns, &|span| span_reorder(span, &places, order.len(), rows));
    }

    /// [`Self::formats_reorder_rows`] for several columns that each have an order of their own, in one
    /// walk through the ranges: the same formats on the same cells, without joining the ranges again
    /// after every column.
    pub fn formats_reorder_columns(&mut self, orders: &[(ColumnId, Vec<usize>)], rows: usize) {
        if self.cell_formats.is_empty() || orders.is_empty() {
            return;
        }
        let at: HashMap<ColumnId, usize> = orders.iter().enumerate().map(|(k, (c, _))| (*c, k)).collect();
        let places: Vec<Vec<(usize, usize)>> = orders.iter().map(|(_, order)| places(order, rows)).collect();
        let old = Arc::unwrap_or_clone(std::mem::take(&mut self.cell_formats));
        let mut out: Vec<FormatRange> = Vec::with_capacity(old.len());
        // The ranges of each reordered column, in the order of the list, so that the later still wins.
        let mut moved: Vec<Vec<FormatRange>> = vec![Vec::new(); orders.len()];
        for r in old {
            let FormatTarget::Cells { columns, rows: span } = &r.target else {
                out.push(r);
                continue;
            };
            let (hit, rest): (Vec<ColumnId>, Vec<ColumnId>) = columns.iter().partition(|c| at.contains_key(c));
            if hit.is_empty() {
                out.push(r);
                continue;
            }
            if !rest.is_empty() {
                out.push(FormatRange {
                    target: FormatTarget::Cells { columns: rest, rows: *span },
                    style: r.style.clone(),
                    imported: r.imported,
                });
            }
            for column in hit {
                let k = at[&column];
                for piece in span_reorder(*span, &places[k], orders[k].1.len(), rows) {
                    moved[k].push(FormatRange {
                        target: FormatTarget::Cells { columns: vec![column], rows: piece },
                        style: r.style.clone(),
                        imported: r.imported,
                    });
                }
            }
        }
        out.extend(moved.into_iter().flatten());
        self.cell_formats = Arc::new(out);
        self.coalesce_formats();
    }
}

/// Where `order` puts the old rows below `rows`: `(old row, new row)` by old row.
fn places(order: &[usize], rows: usize) -> Vec<(usize, usize)> {
    let mut places: Vec<(usize, usize)> =
        order.iter().enumerate().filter(|(_, src)| **src < rows).map(|(to, &src)| (src, to)).collect();
    places.sort_unstable();
    places
}

/// True when every cell of `inner` is a cell of `outer`.
fn covers(outer: &FormatTarget, inner: &FormatTarget) -> bool {
    match (outer, inner) {
        (FormatTarget::Cells { columns: oc, rows: or }, FormatTarget::Cells { columns: ic, rows: ir }) => {
            ic.iter().all(|c| oc.contains(c)) && span_covers(*or, *ir)
        }
        (FormatTarget::LabelRows { columns: oc, rows: or }, FormatTarget::LabelRows { columns: ic, rows: ir }) => {
            ic.iter().all(|c| oc.contains(c)) && ir.iter().all(|l| or.contains(l))
        }
        _ => false,
    }
}

/// Extends `into` by `add` when both are data cells of the same columns with touching or
/// overlapping row spans (the styles are known to be equal).
fn join_spans(into: &mut FormatTarget, add: &FormatTarget) -> bool {
    let (FormatTarget::Cells { columns: ic, rows: ir }, FormatTarget::Cells { columns: ac, rows: ar }) = (into, add)
    else {
        return false;
    };
    if ic != ac {
        return false;
    }
    let (a, b) = bounds(*ir);
    let (c, d) = bounds(*ar);
    if c <= b.saturating_add(1) && a <= d.saturating_add(1) {
        *ir = if a.min(c) == 0 && b.max(d) == usize::MAX { None } else { span(a.min(c), b.max(d)) };
        return true;
    }
    false
}

/// Extends `into` by `add` when the two reach the same rows of different columns, or the same
/// columns with touching or overlapping row spans (the styles are known to be equal). Returns
/// whether it did.
fn join(into: &mut FormatTarget, add: &FormatTarget) -> bool {
    match (into, add) {
        (FormatTarget::Cells { columns: ic, rows: ir }, FormatTarget::Cells { columns: ac, rows: ar }) => {
            if ir == ar {
                ic.extend(ac.iter().copied());
                *ic = canon(std::mem::take(ic));
                return true;
            }
            if *ic == *ac {
                let (a, b) = bounds(*ir);
                let (c, d) = bounds(*ar);
                if c <= b.saturating_add(1) && a <= d.saturating_add(1) {
                    *ir = span(a.min(c), b.max(d));
                    return true;
                }
            }
            false
        }
        (FormatTarget::LabelRows { columns: ic, rows: ir }, FormatTarget::LabelRows { columns: ac, rows: ar }) => {
            if ir == ar {
                ic.extend(ac.iter().copied());
                *ic = canon(std::mem::take(ic));
                true
            } else if ic == ac {
                for l in ar {
                    if !ir.contains(l) {
                        ir.push(l.clone());
                    }
                }
                true
            } else {
                false
            }
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{Column, ColumnData, Designation};
    use crate::condformat::CellStyle;

    fn sheet() -> Worksheet {
        let mut s = Worksheet::new("Sheet1");
        for i in 0..3u64 {
            s.columns.push(Column::new(
                ColumnId(i + 1),
                crate::column::default_short_name(i as usize),
                Designation::Y,
                ColumnData::numeric(vec![3.0, 1.0, 2.0, 5.0, 4.0]),
            ));
        }
        s
    }

    const A: ColumnId = ColumnId(1);
    const B: ColumnId = ColumnId(2);
    const C: ColumnId = ColumnId(3);

    fn bold() -> CellFormat {
        CellFormat { bold: Some(true), ..Default::default() }
    }

    fn fill(r: u8, g: u8, b: u8) -> CellFormat {
        CellFormat { fill: Some(Color::rgb(r, g, b)), ..Default::default() }
    }

    fn is_bold(s: &Worksheet, c: ColumnId, row: usize) -> bool {
        s.cell_format_at(c, row).bold
    }

    fn rows_of(s: &Worksheet) -> Vec<(Vec<u64>, Option<RowSpan>)> {
        s.cell_formats
            .iter()
            .map(|r| match &r.target {
                FormatTarget::Cells { columns, rows } => (columns.iter().map(|c| c.0).collect(), *rows),
                _ => panic!("label range"),
            })
            .collect()
    }

    #[test]
    fn an_unformatted_cell_is_default_and_old_json_loads_without_formats() {
        let s = sheet();
        assert!(s.cell_format_at(A, 0).is_default());
        let json = serde_json::to_string(&s).unwrap();
        assert!(!json.contains("cell_formats"));
        let back: Worksheet = serde_json::from_str(&json).unwrap();
        assert!(back.cell_formats.is_empty());
    }

    #[test]
    fn standard_colors_supply_data_and_label_text_and_data_fill() {
        let mut s = sheet();
        let yellow = Color::rgb(255, 255, 0);
        assert!(!serde_json::to_string(&s).unwrap().contains("standard_colors"));
        s.standard_colors = CategoryColors { text_color: Some(Color::RED), fill: Some(yellow) };
        s.data_colors.text_color = Some(Color::BLUE);
        s.column_label_colors.fill = Some(Color::WHITE);
        s.label_colors.long_name.text_color = Some(Color::BLACK);
        s.apply_cell_format(
            FormatTarget::cells(vec![A], 0, Some(0)),
            CellFormat { fill: Some(Color::TRANSPARENT), ..Default::default() },
        );
        let future = ColumnId(4);
        s.columns.push(Column::new(future, "D", Designation::Y, ColumnData::numeric(vec![42.0])));
        let mut back: Worksheet = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back.standard_colors, s.standard_colors);
        let ix = back.format_index();
        let a = ix.resolve(&back, A, 0);
        assert_eq!((a.text_color, a.fill), (Some(Color::BLUE), None));
        let blank = ix.resolve(&back, future, 24);
        assert_eq!((blank.text_color, blank.fill), (Some(Color::BLUE), Some(yellow)));
        let long_name = ix.resolve_label(&back, future, &LabelKind::LongName);
        assert_eq!((long_name.text_color, long_name.fill), (Some(Color::BLACK), Some(Color::WHITE)));
        let formula = ix.resolve_label(&back, future, &LabelKind::Formula);
        assert_eq!((formula.text_color, formula.fill), (Some(Color::RED), Some(Color::WHITE)));
        assert!(back.column_header_style().is_default());
        assert!(back.row_header_style().is_default());

        back.data_colors = Default::default();
        back.column_label_colors = Default::default();
        let index = back.format_index();
        assert!(!index.is_empty());
        let data = index.resolve(&back, future, 0);
        assert_eq!((data.text_color, data.fill), (Some(Color::RED), Some(yellow)));
        let label = index.resolve_label(&back, future, &LabelKind::Param("P".into()));
        assert_eq!((label.text_color, label.fill), (Some(Color::RED), None));
    }

    #[test]
    fn data_colors_fill_only_missing_manual_properties_and_skip_labels() {
        let mut s = sheet();
        let yellow = Color::rgb(255, 255, 0);
        s.apply_cell_format(
            FormatTarget::cells(vec![A], 0, Some(0)),
            CellFormat { fill: Some(Color::TRANSPARENT), text_color: Some(Color::BLUE), ..Default::default() },
        );
        s.data_colors = DataColors { text_color: Some(Color::RED), fill: Some(yellow) };
        s.apply_cell_format(FormatTarget::cells(vec![B], 0, Some(0)), fill(0, 255, 0));

        let back: Worksheet = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back.data_colors, s.data_colors);
        let index = back.format_index();
        let a = index.resolve(&back, A, 0);
        assert_eq!((a.text_color, a.fill), (Some(Color::BLUE), None));
        let b = index.resolve(&back, B, 0);
        assert_eq!((b.text_color, b.fill), (Some(Color::RED), Some(Color::rgb(0, 255, 0))));
        let spare = index.resolve(&back, C, 999_999);
        assert_eq!((spare.text_color, spare.fill), (Some(Color::RED), Some(yellow)));
        assert!(index.resolve_label(&back, A, &LabelKind::LongName).is_default());
        let conditional = spare.with_conditional(Some(CellStyle { fill: Some(Color::WHITE), font: None }));
        assert_eq!((conditional.text_color, conditional.fill), (Some(Color::RED), Some(Color::WHITE)));
    }

    #[test]
    fn column_label_colors_resolve_below_manual_properties_and_roundtrip() {
        let mut s = sheet();
        let yellow = Color::rgb(255, 255, 0);
        s.apply_cell_format(
            FormatTarget::label_rows(vec![A], vec![LabelKind::LongName]),
            CellFormat { text_color: Some(Color::BLUE), ..Default::default() },
        );
        s.column_label_colors = CategoryColors { text_color: Some(Color::RED), fill: Some(yellow) };
        s.apply_cell_format(
            FormatTarget::label_rows(vec![B], vec![LabelKind::Units]),
            CellFormat { fill: Some(Color::TRANSPARENT), ..Default::default() },
        );

        let back: Worksheet = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back.column_label_colors, s.column_label_colors);
        let index = back.format_index();
        let a = index.resolve_label(&back, A, &LabelKind::LongName);
        assert_eq!((a.text_color, a.fill), (Some(Color::BLUE), Some(yellow)));
        let b = index.resolve_label(&back, B, &LabelKind::Units);
        assert_eq!((b.text_color, b.fill), (Some(Color::RED), None));
        for kind in [LabelKind::Comments, LabelKind::Formula, LabelKind::Param("P".into())] {
            let c = index.resolve_label(&back, C, &kind);
            assert_eq!((c.text_color, c.fill), (Some(Color::RED), Some(yellow)));
        }
        assert!(index.resolve(&back, A, 0).is_default());
    }

    #[test]
    fn individual_label_colors_override_only_their_own_properties() {
        let mut s = sheet();
        s.label_colors.long_name.text_color = Some(Color::BLUE);
        s.label_colors.units.fill = Some(Color::WHITE);
        s.label_colors.formula.text_color = Some(Color::BLACK);
        s.column_label_colors = CategoryColors { text_color: Some(Color::RED), fill: Some(Color::BLUE) };
        s.apply_cell_format(
            FormatTarget::label_rows(vec![A], vec![LabelKind::LongName]),
            CellFormat { text_color: Some(Color::BLACK), fill: Some(Color::TRANSPARENT), ..Default::default() },
        );
        let future = ColumnId(4);
        s.columns.push(Column::new(future, "D", Designation::Y, ColumnData::numeric(vec![42.0])));

        let back: Worksheet = serde_json::from_value(serde_json::to_value(&s).unwrap()).unwrap();
        assert_eq!(back.label_colors, s.label_colors);
        let index = back.format_index();
        let manual = index.resolve_label(&back, A, &LabelKind::LongName);
        assert_eq!((manual.text_color, manual.fill), (Some(Color::BLACK), None));
        for (row, text, fill) in [
            (LabelKind::LongName, Color::BLUE, Color::BLUE),
            (LabelKind::Units, Color::RED, Color::WHITE),
            (LabelKind::Comments, Color::RED, Color::BLUE),
            (LabelKind::Formula, Color::BLACK, Color::BLUE),
            (LabelKind::Param("P".into()), Color::RED, Color::BLUE),
        ] {
            let resolved = index.resolve_label(&back, future, &row);
            assert_eq!((resolved.text_color, resolved.fill), (Some(text), Some(fill)));
        }
        assert!(index.resolve(&back, future, 0).is_default());
    }

    #[test]
    fn applying_sets_properties_for_the_selected_cells_only() {
        let mut s = sheet();
        assert!(s.apply_cell_format(FormatTarget::cells(vec![A, B], 1, Some(2)), bold()));
        assert!(is_bold(&s, A, 1) && is_bold(&s, B, 2));
        assert!(!is_bold(&s, A, 0) && !is_bold(&s, A, 3) && !is_bold(&s, C, 1));
        assert!(!s.apply_cell_format(FormatTarget::cells(vec![A], 0, None), CellFormat::default()), "empty style");
        assert!(!s.apply_cell_format(FormatTarget::cells(vec![], 0, None), bold()), "no columns");
    }

    #[test]
    fn later_ranges_override_earlier_ones_property_by_property() {
        let mut s = sheet();
        s.apply_cell_format(
            FormatTarget::cells(vec![A], 0, Some(4)),
            CellFormat { bold: Some(true), fill: Some(Color::rgb(1, 2, 3)), ..Default::default() },
        );
        s.apply_cell_format(
            FormatTarget::cells(vec![A], 2, Some(2)),
            CellFormat { bold: Some(false), italic: Some(true), ..Default::default() },
        );
        let r = s.cell_format_at(A, 2);
        assert!(!r.bold && r.italic);
        assert_eq!(r.fill, Some(Color::rgb(1, 2, 3)));
        assert!(s.cell_format_at(A, 1).bold && !s.cell_format_at(A, 1).italic);
    }

    #[test]
    fn a_transparent_fill_and_an_empty_font_undo_earlier_ones() {
        let mut s = sheet();
        s.apply_cell_format(
            FormatTarget::cells(vec![A], 0, Some(1)),
            CellFormat { fill: Some(Color::rgb(9, 9, 9)), font: Some("Courier New".into()), ..Default::default() },
        );
        assert_eq!(s.cell_format_at(A, 0).font, Some("Courier New"));
        s.apply_cell_format(
            FormatTarget::cells(vec![A], 0, Some(0)),
            CellFormat { fill: Some(Color::TRANSPARENT), font: Some(String::new()), ..Default::default() },
        );
        let r = s.cell_format_at(A, 0);
        assert_eq!((r.fill, r.font), (None, None));
        assert_eq!(s.cell_format_at(A, 1).fill, Some(Color::rgb(9, 9, 9)));
    }

    #[test]
    fn whole_column_styling_is_one_record_and_open_ranges_follow_the_data() {
        let mut s = Worksheet::new("Big");
        s.columns.push(Column::new(A, "A", Designation::Y, ColumnData::numeric(vec![0.0; 1_000_000])));
        let t0 = std::time::Instant::now();
        s.apply_cell_format(FormatTarget::whole_columns(vec![A]), bold());
        s.apply_cell_format(
            FormatTarget::cells(vec![A], 0, None),
            CellFormat { italic: Some(true), ..Default::default() },
        );
        assert_eq!(s.cell_formats.len(), 1, "same target merges into one record");
        assert_eq!(s.cell_formats[0].target, FormatTarget::Cells { columns: vec![A], rows: None });
        assert!(is_bold(&s, A, 999_999) && is_bold(&s, A, 5_000_000));
        let ix = s.format_index();
        for r in (0..1_000_000).step_by(1000) {
            assert!(ix.resolve(&s, A, r).italic);
        }
        assert!(t0.elapsed().as_secs() < 5);
        // A block that runs to the end keeps following the data.
        let mut s2 = sheet();
        s2.apply_cell_format(FormatTarget::cells(vec![A], 3, None), bold());
        assert!(is_bold(&s2, A, 4) && is_bold(&s2, A, 40));
    }

    #[test]
    fn identical_neighbours_coalesce() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::cells(vec![A], 0, Some(1)), bold());
        s.apply_cell_format(FormatTarget::cells(vec![B], 0, Some(1)), bold());
        assert_eq!(rows_of(&s), vec![(vec![1, 2], Some((0, Some(1))))], "same rows, more columns");
        s.apply_cell_format(FormatTarget::cells(vec![A, B], 2, Some(3)), bold());
        assert_eq!(rows_of(&s), vec![(vec![1, 2], Some((0, Some(3))))], "touching rows join");
        s.apply_cell_format(FormatTarget::cells(vec![A, B], 6, Some(7)), bold());
        assert_eq!(s.cell_formats.len(), 2, "a gap keeps two ranges");
        s.apply_cell_format(FormatTarget::cells(vec![C], 0, None), fill(1, 1, 1));
        assert_eq!(s.cell_formats.len(), 3);
    }

    #[test]
    fn a_covering_range_replaces_what_it_makes_redundant() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::cells(vec![A], 1, Some(2)), bold());
        s.apply_cell_format(FormatTarget::cells(vec![A], 1, Some(2)), fill(1, 2, 3));
        s.apply_cell_format(FormatTarget::whole_columns(vec![A, B]), bold());
        assert_eq!(s.cell_formats.len(), 2, "{:?}", s.cell_formats);
        assert!(s.cell_formats.iter().all(|r| r.style.bold.is_none() || r.target.columns().len() == 2));
        assert_eq!(s.cell_format_at(A, 1).fill, Some(Color::rgb(1, 2, 3)));
        assert!(is_bold(&s, A, 1) && is_bold(&s, B, 0));
    }

    #[test]
    fn clear_cuts_ranges_over_the_selection() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::whole_columns(vec![A, B]), bold());
        assert!(s.clear_cell_formats(&FormatTarget::cells(vec![B], 1, Some(2))));
        assert!(is_bold(&s, A, 1) && is_bold(&s, B, 0) && is_bold(&s, B, 3));
        assert!(!is_bold(&s, B, 1) && !is_bold(&s, B, 2));
        assert!(!s.clear_cell_formats(&FormatTarget::cells(vec![C], 0, None)), "nothing there");
        assert!(s.clear_cell_formats(&FormatTarget::whole_columns(vec![A, B])));
        assert!(s.cell_formats.is_empty());
    }

    #[test]
    fn label_rows_are_formatted_and_cleared_apart_from_data() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::label_rows(vec![A], vec![LabelKind::Units]), bold());
        let ix = s.format_index();
        assert!(ix.resolve_label(&s, A, &LabelKind::Units).bold);
        assert!(!ix.resolve_label(&s, A, &LabelKind::LongName).bold);
        assert!(!ix.resolve_label(&s, B, &LabelKind::Units).bold);
        assert!(!ix.resolve(&s, A, 0).bold, "data cells are separate");
        s.apply_cell_format(FormatTarget::label_rows(vec![A], vec![LabelKind::LongName]), bold());
        assert_eq!(s.cell_formats.len(), 1, "label rows of one column join");
        // Clearing a data selection leaves labels alone; clearing one label row cuts the range.
        assert!(!s.clear_cell_formats(&FormatTarget::whole_columns(vec![A])));
        assert!(s.clear_cell_formats(&FormatTarget::label_rows(vec![A], vec![LabelKind::Units])));
        let ix = s.format_index();
        assert!(ix.resolve_label(&s, A, &LabelKind::LongName).bold);
        assert!(!ix.resolve_label(&s, A, &LabelKind::Units).bold);
    }

    #[test]
    fn conditional_colours_win_and_everything_else_stays() {
        let mut s = sheet();
        s.apply_cell_format(
            FormatTarget::whole_columns(vec![A]),
            CellFormat {
                bold: Some(true),
                fill: Some(Color::rgb(10, 10, 10)),
                text_color: Some(Color::rgb(20, 20, 20)),
                ..Default::default()
            },
        );
        let r = s.cell_format_at(A, 0);
        let both =
            r.with_conditional(Some(CellStyle { fill: Some(Color::rgb(1, 1, 1)), font: Some(Color::rgb(2, 2, 2)) }));
        assert_eq!((both.fill, both.text_color), (Some(Color::rgb(1, 1, 1)), Some(Color::rgb(2, 2, 2))));
        assert!(both.bold, "manual bold stays");
        let fill_only = r.with_conditional(Some(CellStyle { fill: Some(Color::rgb(1, 1, 1)), font: None }));
        assert_eq!(
            fill_only.text_color,
            Some(Color::rgb(20, 20, 20)),
            "manual text colour stays when only the fill is conditional"
        );
        assert_eq!(r.with_conditional(None), r);
    }

    #[test]
    fn documented_conditional_fill_priority_survives_apply_order_and_match_changes() {
        use crate::condformat::{self, Colours, CondFormat, CondRange, Rule, highlight::Cond};

        // Origin's Basic Operations on Worksheet documents matched conditional fill above manual
        // toolbar fill. Exercise real rule evaluation, not a precomputed conditional CellStyle.
        for conditional_first in [false, true] {
            let mut s = sheet();
            s.columns[0].data = ColumnData::numeric(vec![1.0, -1.0]);
            let rule = CondFormat::new(
                &s,
                CondRange { columns: vec![A], first_row: 0, last_row: Some(1) },
                Rule::Highlight {
                    first: Cond::Greater(0.0),
                    second: None,
                    colours: Colours { fill: Some(Color::RED), font: None },
                    extend: false,
                },
            );
            if conditional_first {
                s.cond_formats.push(rule.clone());
            }
            s.apply_cell_format(FormatTarget::cells(vec![A], 0, Some(1)), fill(0, 128, 0));
            if !conditional_first {
                s.cond_formats.push(rule);
            }
            let manual_ranges = s.cell_formats.clone();
            for (value, expected) in [(1.0, Color::RED), (-2.0, Color::rgb(0, 128, 0)), (1.0, Color::RED)] {
                s.columns[0].data = ColumnData::numeric(vec![value, -1.0]);
                let before = s.clone();
                let conditional = condformat::evaluate(&s, &s.cond_formats);
                let manual = s.format_index();
                assert_eq!(manual.resolve(&s, A, 0).with_conditional(conditional.get(A, 0)).fill, Some(expected));
                assert_eq!(
                    manual.resolve(&s, A, 1).with_conditional(conditional.get(A, 1)).fill,
                    Some(Color::rgb(0, 128, 0)),
                    "an unmatched cell keeps its manual fill in either application order"
                );
                assert_eq!(manual.resolve(&s, B, 0).with_conditional(conditional.get(B, 0)).fill, None);
                assert_eq!(s, before, "resolving conditional colours does not overwrite data or saved formats");
            }
            s.cond_formats.clear();
            let conditional = condformat::evaluate(&s, &s.cond_formats);
            assert_eq!(
                s.cell_format_at(A, 0).with_conditional(conditional.get(A, 0)).fill,
                Some(Color::rgb(0, 128, 0)),
                "removing the rule restores the saved manual fill"
            );
            assert_eq!(s.cell_formats, manual_ranges);
        }
    }

    #[test]
    fn insert_rows_moves_and_grows_spans_of_the_inserted_columns_only() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::cells(vec![A, B], 2, Some(3)), bold());
        s.apply_cell_format(FormatTarget::whole_columns(vec![A]), fill(1, 1, 1));
        s.insert_rows(&[0], 1, 2); // before row 1 in A
        assert!(is_bold(&s, A, 4) && is_bold(&s, A, 5) && !is_bold(&s, A, 2));
        assert!(is_bold(&s, B, 2) && is_bold(&s, B, 3) && !is_bold(&s, B, 4), "B did not move: the range split");
        assert_eq!(s.cell_format_at(A, 1).fill, Some(Color::rgb(1, 1, 1)), "whole column stays whole");
        // Inserting inside a span grows it.
        s.insert_rows(&[1], 3, 1);
        assert!(is_bold(&s, B, 2) && is_bold(&s, B, 3) && is_bold(&s, B, 4) && !is_bold(&s, B, 5));
    }

    #[test]
    fn delete_rows_shifts_shrinks_and_drops() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::cells(vec![A], 1, Some(3)), bold());
        s.apply_cell_format(FormatTarget::cells(vec![B], 4, None), fill(1, 1, 1));
        s.delete_rows(&[0, 1], 0..1);
        assert_eq!(rows_of(&s), vec![(vec![1], Some((0, Some(2)))), (vec![2], Some((3, None)))]);
        s.delete_rows(&[0], 1..2);
        assert_eq!(rows_of(&s)[0], (vec![1], Some((0, Some(1)))));
        s.delete_rows(&[0], 0..2);
        assert_eq!(s.cell_formats.len(), 1, "the wholly deleted span is gone");
        assert_eq!(rows_of(&s)[0].0, vec![2]);
        s.apply_cell_format(FormatTarget::cells(vec![A], 0, Some(4)), bold());
        s.delete_rows(&[0], 2..9);
        assert_eq!(rows_of(&s).last().unwrap().1, Some((0, Some(1))), "span cut at the deleted rows");
    }

    #[test]
    fn sorting_moves_formats_with_their_rows() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::cells(vec![A], 0, Some(0)), bold());
        s.apply_cell_format(FormatTarget::cells(vec![B], 0, Some(0)), fill(7, 7, 7));
        s.apply_cell_format(
            FormatTarget::whole_columns(vec![A]),
            CellFormat { italic: Some(true), ..Default::default() },
        );
        // Sort A ascending: [3,1,2,5,4] -> order of old rows [1,2,0,4,3]; A and B move.
        s.formats_reorder_rows(&|c| c == A || c == B, &[1, 2, 0, 4, 3], 5);
        assert!(is_bold(&s, A, 2) && !is_bold(&s, A, 0));
        assert_eq!(s.cell_format_at(B, 2).fill, Some(Color::rgb(7, 7, 7)));
        assert!(s.cell_format_at(A, 3).italic, "whole column italics untouched");
        // Columns that do not move keep their formats where they are.
        let mut t = sheet();
        t.apply_cell_format(FormatTarget::cells(vec![A, C], 0, Some(0)), bold());
        t.formats_reorder_rows(&|c| c == A, &[1, 2, 0, 4, 3], 5);
        assert!(is_bold(&t, A, 2) && !is_bold(&t, A, 0));
        assert!(is_bold(&t, C, 0) && !is_bold(&t, C, 2));
    }

    #[test]
    fn a_reorder_joins_rows_that_end_up_together_and_keeps_open_tails() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::cells(vec![A], 0, Some(1)), bold());
        // Rows 0 and 1 go to rows 3 and 4: one span.
        s.formats_reorder_rows(&|_| true, &[2, 3, 4, 0, 1], 5);
        assert_eq!(rows_of(&s), vec![(vec![1], Some((3, Some(4))))]);
        let mut t = sheet();
        t.apply_cell_format(FormatTarget::cells(vec![A], 1, None), bold());
        t.formats_reorder_rows(&|_| true, &[4, 3, 2, 1, 0], 5);
        assert_eq!(
            rows_of(&t),
            vec![(vec![1], Some((0, Some(3)))), (vec![1], Some((5, None)))],
            "old rows 1..=4 are now rows 3..=0; the old row 0 is row 4; the tail beyond the data stays open"
        );
        assert!(is_bold(&t, A, 0) && !is_bold(&t, A, 4) && is_bold(&t, A, 99));
        // Rows an order leaves out lose the format.
        let mut u = sheet();
        u.apply_cell_format(FormatTarget::cells(vec![A], 0, Some(4)), bold());
        u.formats_reorder_rows(&|_| true, &[0, 2, 4], 5);
        assert_eq!(rows_of(&u), vec![(vec![1], Some((0, Some(2))))]);
    }

    #[test]
    fn sorting_a_fully_formatted_column_keeps_one_record() {
        let n = 50_000usize;
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::cells(vec![A], 0, Some(n - 1)), bold());
        // A deterministic shuffle.
        let mut order: Vec<usize> = (0..n).collect();
        let mut x = 12345u64;
        for i in (1..n).rev() {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            order.swap(i, (x >> 33) as usize % (i + 1));
        }
        s.formats_reorder_rows(&|_| true, &order, n);
        assert_eq!(s.cell_formats.len(), 1);
        assert_eq!(rows_of(&s), vec![(vec![1], Some((0, Some(n - 1))))]);
    }

    #[test]
    fn sorting_a_half_formatted_column_makes_only_the_inherent_runs() {
        let n = 20_000usize;
        let mut s = sheet();
        for r in (0..n).step_by(2) {
            s.apply_cell_format(FormatTarget::cells(vec![A], r, Some(r)), bold());
        }
        assert_eq!(s.cell_formats.len(), n / 2, "single rows that do not touch stay apart");
        let mut order: Vec<usize> = (0..n).collect();
        let mut x = 99u64;
        for i in (1..n).rev() {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            order.swap(i, (x >> 33) as usize % (i + 1));
        }
        s.formats_reorder_rows(&|_| true, &order, n);
        let mut runs = 0;
        let mut prev = false;
        for &src in &order {
            let f = src % 2 == 0;
            if f && !prev {
                runs += 1;
            }
            prev = f;
        }
        assert_eq!(s.cell_formats.len(), runs, "one record per run of formatted rows");
        let ix = s.format_index();
        for (i, &src) in order.iter().enumerate().take(1000) {
            assert_eq!(ix.resolve(&s, A, i).bold, src % 2 == 0);
        }
    }

    #[test]
    fn sorting_a_striped_sheet_costs_its_rows_not_rows_times_records() {
        // A zebra table imported from Excel (T826): a record for every second row.
        let n = 200_000usize;
        let mut s = sheet();
        s.cell_formats = Arc::new(
            (0..n)
                .step_by(2)
                .map(|r| FormatRange {
                    target: FormatTarget::Cells { columns: vec![A, B], rows: Some((r, Some(r))) },
                    style: bold(),
                    imported: true,
                })
                .collect(),
        );
        let order: Vec<usize> = (0..n).rev().collect();
        let t = std::time::Instant::now();
        s.formats_reorder_rows(&|_| true, &order, n);
        // A walk through the sheet for every record takes many times the limit.
        assert!(t.elapsed().as_secs() < 3, "{:?}", t.elapsed());
        assert_eq!(s.cell_formats.len(), n / 2);
        let ix = s.format_index();
        assert!(
            (0..100).all(|r| ix.resolve(&s, A, r).bold == (r % 2 == 1) && ix.resolve(&s, B, r).bold == (r % 2 == 1))
        );
    }

    /// Columns of `n` rows with stripes over all of them, a range over some and label formats, and an
    /// order of its own for each.
    fn striped(columns: u64, n: usize) -> (Worksheet, Vec<(ColumnId, Vec<usize>)>) {
        let ids: Vec<ColumnId> = (1..=columns).map(ColumnId).collect();
        let mut s = sheet();
        let stripe = |r| FormatRange {
            target: FormatTarget::Cells { columns: ids.clone(), rows: Some((r, Some(r))) },
            style: fill(1, 2, 3),
            imported: true,
        };
        s.cell_formats = Arc::new((0..n).step_by(2).map(stripe).collect());
        let mut x = 7u64;
        let mut random = |below: usize| {
            x = x.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (x >> 33) as usize % below
        };
        let orders = ids[1..]
            .iter()
            .map(|&id| {
                let mut order: Vec<usize> = (0..n).collect();
                for i in (1..n).rev() {
                    order.swap(i, random(i + 1));
                }
                (id, order)
            })
            .collect();
        (s, orders)
    }

    #[test]
    fn reordering_columns_at_once_formats_the_cells_as_one_column_at_a_time_does() {
        let n = 40;
        for overlapping in [false, true] {
            let (mut s, orders) = striped(4, n);
            s.apply_cell_format(FormatTarget::whole_columns(vec![C]), bold());
            s.apply_cell_format(FormatTarget::label_rows(vec![B], vec![LabelKind::Units]), bold());
            if overlapping {
                // Later ranges over the stripes, which win where they lie.
                s.apply_cell_format(FormatTarget::cells(vec![A, B], 3, Some(20)), fill(9, 9, 9));
                s.apply_cell_format(FormatTarget::cells(vec![B, C], 10, None), fill(8, 8, 8));
            }
            let mut one_by_one = s.clone();
            for (id, order) in &orders {
                one_by_one.formats_reorder_rows(&|c| c == *id, order, n);
            }
            s.formats_reorder_columns(&orders, n);
            let (a, b) = (s.format_index(), one_by_one.format_index());
            for c in (1..=4).map(ColumnId) {
                for row in 0..n + 3 {
                    assert_eq!(a.resolve(&s, c, row), b.resolve(&one_by_one, c, row), "{c:?} {row} {overlapping}");
                }
                assert_eq!(
                    a.resolve_label(&s, c, &LabelKind::Units),
                    b.resolve_label(&one_by_one, c, &LabelKind::Units)
                );
            }
        }
    }

    #[test]
    fn reordering_the_columns_of_a_wide_striped_sheet_is_quick() {
        let (mut s, orders) = striped(100, 10_000);
        let t = std::time::Instant::now();
        s.formats_reorder_columns(&orders, 10_000);
        // Joining the ranges again after each column takes more than ten times as long (dev profile).
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }

    /// `apply_cell_format` without its quick way: compares the whole list before and after.
    fn apply_the_long_way(sheet: &mut Worksheet, target: FormatTarget, style: CellFormat) -> bool {
        let before = sheet.cell_formats.clone();
        let target = match target {
            FormatTarget::Cells { columns, rows } => {
                FormatTarget::Cells { columns: canon(columns), rows: rows.filter(|r| *r != (0, None)) }
            }
            FormatTarget::LabelRows { columns, mut rows } => {
                rows.dedup();
                FormatTarget::LabelRows { columns: canon(columns), rows }
            }
        };
        if target.columns().is_empty() || style.is_empty() {
            return false;
        }
        // Older ranges wholly inside the new one lose the properties the new one sets.
        let formats = Arc::make_mut(&mut sheet.cell_formats);
        for r in formats.iter_mut() {
            if covers(&target, &r.target) {
                r.style.forget(&style);
            }
        }
        formats.retain(|r| !r.style.is_empty());
        let joined = match formats.last_mut() {
            Some(last) if last.target == target && !last.imported => {
                last.style.merge(&style);
                true
            }
            Some(last) => !last.imported && last.style == style && join(&mut last.target, &target),
            None => false,
        };
        if !joined {
            formats.push(FormatRange { target, style, imported: false });
        }
        sheet.cell_formats != before
    }

    #[test]
    fn applying_with_and_without_the_quick_way_gives_the_same_ranges_and_answer() {
        let mut seed = 7u64;
        let mut pick = |n: u64| {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (seed >> 33) % n
        };
        let (mut quick, mut long) = (sheet(), sheet());
        let (mut changed, mut same) = (0, 0);
        for step in 0..6000 {
            if step % 40 == 0 {
                (quick, long) = (sheet(), sheet());
            }
            let columns = (1..=pick(3) + 1).map(|_| ColumnId(pick(3) + 1)).collect();
            let target = if pick(5) == 0 {
                let rows = [LabelKind::LongName, LabelKind::Units, LabelKind::Comments];
                FormatTarget::label_rows(columns, (0..=pick(2)).map(|_| rows[pick(3) as usize].clone()).collect())
            } else {
                let first = pick(6) as usize;
                FormatTarget::cells(columns, first, (pick(4) > 0).then(|| first + pick(4) as usize))
            };
            let style = [bold(), fill(255, 0, 0), fill(0, 0, 255), CellFormat::default()][pick(4) as usize].clone();
            let answer = quick.apply_cell_format(target.clone(), style.clone());
            assert_eq!(answer, apply_the_long_way(&mut long, target, style), "step {step}");
            assert_eq!(quick.cell_formats, long.cell_formats, "step {step}");
            if answer {
                changed += 1
            } else {
                same += 1
            }
            if pick(9) == 0 && !quick.cell_formats.is_empty() {
                let at = pick(quick.cell_formats.len() as u64) as usize;
                Arc::make_mut(&mut quick.cell_formats)[at].imported = true;
                Arc::make_mut(&mut long.cell_formats)[at].imported = true;
            }
        }
        assert!(changed > 1000 && same > 1000, "{changed} {same}");
    }

    #[test]
    fn many_records_resolve_by_binary_search_with_later_wins() {
        let mut s = sheet();
        let recs = 20_000usize;
        for r in 0..recs {
            // Disjoint single rows with distinct sizes, so nothing joins.
            Arc::make_mut(&mut s.cell_formats).push(FormatRange {
                target: FormatTarget::Cells { columns: vec![A], rows: Some((r * 2, Some(r * 2))) },
                style: CellFormat { size_pt: Some(r as f32 + 1.0), ..Default::default() },
                imported: false,
            });
        }
        // A later whole-column range overrides bold only, size stays from the earlier ones.
        Arc::make_mut(&mut s.cell_formats).push(FormatRange {
            target: FormatTarget::whole_columns(vec![A]),
            style: bold(),
            imported: false,
        });
        Arc::make_mut(&mut s.cell_formats).push(FormatRange {
            target: FormatTarget::Cells { columns: vec![A], rows: Some((10, Some(11))) },
            style: CellFormat { bold: Some(false), ..Default::default() },
            imported: false,
        });
        let ix = s.format_index();
        let t = std::time::Instant::now();
        let mut hits = 0;
        for row in 0..1000 {
            for _ in 0..50 {
                if ix.resolve(&s, A, row).size_pt.is_some() {
                    hits += 1;
                }
            }
        }
        assert!(t.elapsed().as_secs() < 2, "lookups must not scan every record");
        assert_eq!(hits, 500 * 50);
        assert_eq!(ix.resolve(&s, A, 4).size_pt, Some(3.0));
        assert!(ix.resolve(&s, A, 4).bold && ix.resolve(&s, A, 5).bold);
        assert!(!ix.resolve(&s, A, 10).bold && !ix.resolve(&s, A, 11).bold && ix.resolve(&s, A, 12).bold);
        assert_eq!(ix.resolve(&s, A, 50_000).size_pt, None);
    }

    #[test]
    fn a_filter_in_place_keeps_the_open_tail_at_the_new_end() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::cells(vec![A], 3, None), bold());
        // Keep rows 0,1,2,3,4,5,6,7 of ten: two rows removed.
        let keep: Vec<usize> = (0..8).collect();
        s.formats_reorder_rows(&|_| true, &keep, 10);
        assert!(!is_bold(&s, A, 2) && is_bold(&s, A, 3) && is_bold(&s, A, 7));
        assert!(is_bold(&s, A, 8) && is_bold(&s, A, 9) && is_bold(&s, A, 100), "appended rows are covered");
        assert_eq!(rows_of(&s), vec![(vec![1], Some((3, None)))]);
    }

    #[test]
    fn remap_renames_and_drops_columns() {
        let mut s = sheet();
        s.apply_cell_format(FormatTarget::whole_columns(vec![A, B]), bold());
        s.apply_cell_format(FormatTarget::label_rows(vec![A], vec![LabelKind::Units]), bold());
        s.remap_format_columns(&|c| (c == B).then_some(ColumnId(10)));
        assert_eq!(s.cell_formats.len(), 1, "the label range lost its only column");
        assert_eq!(s.cell_formats[0].target.columns(), &[ColumnId(10)]);
        s.remap_format_columns(&|_| None);
        assert!(s.cell_formats.is_empty());
    }

    #[test]
    fn formats_round_trip_through_json() {
        let mut s = sheet();
        s.apply_cell_format(
            FormatTarget::cells(vec![A, C], 1, None),
            CellFormat {
                bold: Some(true),
                font: Some("Arial".into()),
                size_pt: Some(14.0),
                text_color: Some(Color::rgb(1, 2, 3)),
                fill: Some(Color::rgb(4, 5, 6)),
                h_align: Some(HAlign::Center),
                ..Default::default()
            },
        );
        s.apply_cell_format(FormatTarget::label_rows(vec![B], vec![LabelKind::Param("T".into())]), bold());
        let back: Worksheet = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(back.cell_formats, s.cell_formats);
    }

    #[test]
    fn row_span_arithmetic() {
        assert_eq!(span_minus(None, Some((2, Some(3)))), vec![Some((0, Some(1))), Some((4, None))]);
        assert_eq!(span_minus(Some((2, Some(3))), None), Vec::<Option<RowSpan>>::new());
        assert_eq!(span_minus(Some((2, Some(3))), Some((9, None))), vec![Some((2, Some(3)))]);
        assert!(span_covers(None, Some((5, None))) && !span_covers(Some((1, Some(3))), Some((1, None))));
    }

    #[test]
    fn rich_text_is_a_cell_format_switch_that_later_ranges_turn_off() {
        let mut s = Worksheet::new("S");
        s.columns.push(crate::column::Column::new(
            ColumnId(1),
            "A",
            crate::column::Designation::Y,
            crate::column::ColumnData::text(vec!["x".into(); 3]),
        ));
        let cells = |rows: (usize, Option<usize>)| FormatTarget::Cells { columns: vec![ColumnId(1)], rows: Some(rows) };
        s.apply_cell_format(cells((0, Some(2))), CellFormat { rich_text: Some(true), ..CellFormat::default() });
        s.apply_cell_format(cells((1, Some(1))), CellFormat { rich_text: Some(false), ..CellFormat::default() });
        let index = s.format_index();
        let on: Vec<bool> = (0..3).map(|r| index.resolve(&s, ColumnId(1), r).rich_text).collect();
        assert_eq!(on, [true, false, true]);
    }
    #[test]
    fn format_cells_text_controls_and_number_format_merge_save_and_clear() {
        let mut s = Worksheet::new("S");
        let mut column = crate::column::Column::new(
            ColumnId(1),
            "A",
            crate::column::Designation::Y,
            crate::column::ColumnData::numeric(vec![1234.5678; 3]),
        );
        column.format = NumberFormat::Decimal(2);
        s.columns.push(column);
        let cells = |rows: (usize, Option<usize>)| FormatTarget::Cells { columns: vec![ColumnId(1)], rows: Some(rows) };
        // The text in the cell's own format; `None` when the cell reads as its column shows it.
        let shown = |s: &Worksheet, row| {
            let style = s.cell_format_at(ColumnId(1), row);
            style.own_number(&s.columns[0], row).map(|_| style.data_text(&s.view, &s.columns[0], row, false))
        };
        let plain = s.cell_format_at(ColumnId(1), 0);
        assert!(!plain.read_only && plain.ellipsis == Ellipsis::Hashes && plain.number.is_none());
        s.apply_cell_format(
            cells((0, Some(1))),
            CellFormat {
                read_only: Some(true),
                ellipsis: Some(Ellipsis::Dots),
                number: Some(NumberFormat::Scientific(2)),
                ..CellFormat::default()
            },
        );
        s.apply_cell_format(
            cells((1, Some(1))),
            CellFormat { number: Some(NumberFormat::General), ..CellFormat::default() },
        );
        assert_eq!(shown(&s, 0).as_deref(), Some("1.23E+03"));
        assert_eq!(shown(&s, 1).as_deref(), Some("1234.5678"), "General over a Decimal(2) column");
        assert_eq!(shown(&s, 2), None, "the column's own format");
        assert!(s.cell_format_at(ColumnId(1), 1).read_only, "the other switches stay");
        let saved: Worksheet = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(saved.cell_formats, s.cell_formats);
        assert_eq!(s.columns[0].numeric().unwrap(), &[1234.5678; 3], "values are not touched");
        s.clear_cell_formats(&cells((0, None)));
        assert!(s.cell_formats.is_empty());

        // A date column keeps its own format.
        s.columns[0].format = NumberFormat::Date(Default::default());
        s.apply_cell_format(
            cells((0, Some(0))),
            CellFormat { number: Some(NumberFormat::Scientific(2)), ..CellFormat::default() },
        );
        assert_eq!(shown(&s, 0), None);
        // So do the month, weekday and custom columns that show no plain number.
        let custom = |code| NumberFormat::Custom(crate::format::FormatCode::new(code).unwrap());
        for format in [NumberFormat::Month(Default::default()), NumberFormat::Weekday(Default::default())]
            .into_iter()
            .chain(["CM0", "CD2", "Dyyyy-MM-dd", "D6", "THH:mm", "TDDD:HH"].map(custom))
        {
            s.columns[0].format = format;
            assert_eq!(shown(&s, 0), None, "{format:?}");
        }
        s.columns[0].format = custom("*3 \"km\"");
        assert_eq!(shown(&s, 0).as_deref(), Some("1.23E+03"));
    }

    #[test]
    fn a_missing_or_empty_cell_reads_the_same_with_its_own_number_format() {
        use crate::column::{Column, ColumnData, Designation};
        let numbers = vec![1.5, f64::NAN, f64::NAN];
        for data in [
            ColumnData::numeric(numbers.clone()),
            ColumnData::mixed_with_blanks(numbers.clone(), [(1, String::new())].into()),
        ] {
            let column = Column::new(ColumnId(1), "A", Designation::Y, data);
            let mut view = SheetView::default();
            for number in [None, Some(NumberFormat::General), Some(NumberFormat::Decimal(2))] {
                let style = ResolvedStyle { number, ..ResolvedStyle::default() };
                for row in 1..4 {
                    // Blank in the grid, as an unformatted cell; "--" or nothing where it is not.
                    assert_eq!(style.data_text(&view, &column, row, true), "", "{number:?} row {row}");
                    assert_eq!(style.data_text(&view, &column, row, false), column.cell_text(row), "{number:?}");
                }
                view.show_missing_as_blank = Some(true);
                assert_eq!(style.data_text(&view, &column, 2, false), "");
                view.show_missing_as_blank = Some(false);
                assert_eq!(style.data_text(&view, &column, 2, true), "--");
                view.show_missing_as_blank = None;
            }
        }
    }

    #[test]
    fn wrap_is_a_cell_format_switch_that_is_unset_in_old_sheets() {
        let mut s = Worksheet::new("S");
        s.columns.push(crate::column::Column::new(
            ColumnId(1),
            "A",
            crate::column::Designation::Y,
            crate::column::ColumnData::text(vec!["x".into(); 4]),
        ));
        let cells = |rows: (usize, Option<usize>)| FormatTarget::Cells { columns: vec![ColumnId(1)], rows: Some(rows) };
        s.apply_cell_format(cells((0, Some(3))), CellFormat { float: Some(true), ..CellFormat::default() });
        // A format saved before the switch existed has no `wrap`, reads as unset and is written the same.
        let old = serde_json::to_value(&s).unwrap();
        assert!(!old.to_string().contains("wrap"), "{old}");
        let reread: Worksheet = serde_json::from_value(old.clone()).unwrap();
        assert!(!reread.cell_format_at(ColumnId(1), 0).wrap);
        assert_eq!(serde_json::to_value(&reread).unwrap(), old);

        s.apply_cell_format(cells((0, Some(2))), CellFormat { wrap: Some(true), ..CellFormat::default() });
        s.apply_cell_format(cells((1, Some(1))), CellFormat { wrap: Some(false), ..CellFormat::default() });
        let saved: Worksheet = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        let wrap = |s: &Worksheet| (0..4).map(|r| s.cell_format_at(ColumnId(1), r).wrap).collect::<Vec<_>>();
        assert_eq!(wrap(&saved), [true, false, true, false]);
        assert!((0..4).all(|r| saved.cell_format_at(ColumnId(1), r).float), "Float is a separate switch");
        s.clear_cell_formats(&cells((0, Some(0))));
        assert_eq!(wrap(&s), [false, false, true, false], "Clear Formats takes it off");
    }
}

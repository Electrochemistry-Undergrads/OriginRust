//! Workbooks and worksheets. A workbook is a window that holds one or more
//! worksheets; a worksheet is an ordered list of columns.

use crate::column::{Column, Designation, default_short_name, default_short_name_index};
use crate::ids::{ColumnId, WindowId};
use serde::{Deserialize, Serialize};

/// The rows a new (empty) sheet has: Origin 2016's `newbook` has 32 (`wks.nrows`, T295).
pub const NEW_SHEET_ROWS: usize = 32;

/// The most rows or columns that can be frozen (Origin: "an index between 1 and 10").
pub const MAX_FROZEN: u8 = 10;

/// View > Freeze Panes: how many displayed rows and visible columns stay in place while the rest
/// of the sheet scrolls. A view setting of the sheet, saved with it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frozen {
    pub rows: u8,
    pub columns: u8,
}

impl Frozen {
    pub fn is_none(&self) -> bool {
        self.rows == 0 && self.columns == 0
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Worksheet {
    pub name: String,
    /// The sheet's long name (Origin's `wks.longname$`), shown on the tab when [`Worksheet::tab_label`]
    /// asks for it (T90).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub long_name: String,
    /// Plain-text comments about the whole sheet, edited from its tab (T90).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub comments: String,
    /// Navigate Worksheets' Exclude from Plotting dialogs (T184): Plot Setup and Layer Contents do not
    /// list the sheet's columns.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exclude_from_plotting: bool,
    /// The sheet tab's Sheet Name to Show, per sheet as in Origin 2016.
    #[serde(default, skip_serializing_if = "crate::sheet_tab::SheetLabel::is_default")]
    pub tab_label: crate::sheet_tab::SheetLabel,
    /// The corner menu's View switches: label rows, row labels and grid lines (T92).
    #[serde(default, skip_serializing_if = "crate::sheet_view::SheetView::is_default")]
    pub view: crate::sheet_view::SheetView,
    /// Heights set for rows by dragging the border of a row number (T819) or by Resize Cells to Fit Content, in
    /// grid pixels. A row without one is as high as its fonts need.
    #[serde(default, skip_serializing_if = "crate::worksheet_row_sizes::RowSizes::is_empty")]
    pub row_sizes: crate::worksheet_row_sizes::RowSizes,
    /// Minimum data-row heights retained after manual font edits, in grid pixels (T59).
    #[serde(default, skip_serializing_if = "crate::worksheet_row_sizes::RowSizes::is_empty")]
    pub font_row_sizes: crate::worksheet_row_sizes::RowSizes,
    pub columns: Vec<Column>,
    /// Column > Filter: hides the rows that fail a condition (see [`crate::rowfilter`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub filter: Option<crate::rowfilter::RowFilter>,
    /// View > Freeze Panes (see [`Frozen`]).
    #[serde(default, skip_serializing_if = "Frozen::is_none")]
    pub frozen: Frozen,
    /// Worksheet > Conditional Formatting (see [`crate::condformat`]); the earlier rule wins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cond_formats: Vec<crate::condformat::CondFormat>,
    /// Cell notes (see [`crate::notes`]), sorted by column and row.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<crate::notes::CellNote>,
    /// Cell formats (see [`crate::cellformat`]): ranges of columns and rows; later ranges win. Shared between
    /// the copies of a sheet until one changes them: an imported sheet can hold many thousands of records, and
    /// every undo step is a copy of the project.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cell_formats: std::sync::Arc<Vec<crate::cellformat::FormatRange>>,
    /// Category fonts under per-range formatting (T59); absent in older project files.
    #[serde(default, skip_serializing_if = "crate::sheet_fonts::WorksheetFonts::is_empty")]
    pub font_defaults: crate::sheet_fonts::WorksheetFonts,
    /// Standard text color for data and label cells and Standard fill for data cells (T59).
    #[serde(default, skip_serializing_if = "crate::cellformat::CategoryColors::is_empty")]
    pub standard_colors: crate::cellformat::CategoryColors,
    /// Worksheet Properties colors for data cells (T59).
    #[serde(default, skip_serializing_if = "crate::cellformat::DataColors::is_empty")]
    pub data_colors: crate::cellformat::DataColors,
    /// Worksheet Properties colors for the Column Labels category (T59).
    #[serde(default, skip_serializing_if = "crate::cellformat::CategoryColors::is_empty")]
    pub column_label_colors: crate::cellformat::CategoryColors,
    /// Worksheet Properties colors for individual column label rows (T59).
    #[serde(default, skip_serializing_if = "crate::cellformat::LabelColors::is_empty")]
    pub label_colors: crate::cellformat::LabelColors,
    /// Set on the report sheet of a one-way ANOVA with a means comparison and of a two-sample t-test: the groups
    /// the report was made from, so that "Multiple Comparisons Plot" (T64) can draw them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparison_source: Option<crate::compplot::ComparisonSource>,
    /// Made by Mirror Sheet (T586): the sheet takes mirrors of columns added to its source later
    /// (T615, [`crate::Project::sync_mirrors`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub mirror_sheet: bool,
    /// Add Notes as Sheet (T188): `Some` makes this a Notes sheet, a page of free text with no columns,
    /// shown as a text box in place of the grid.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub notes_text: Option<String>,
    /// Add Graph as Sheet (T190): `Some` makes this a graph sheet that shows that graph window of the
    /// project in place of the grid. It has no columns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph_sheet: Option<WindowId>,
    /// Graphs shown in data cells (the cell menu's Insert Graph..., T194), at most one per cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cell_graphs: Vec<CellGraph>,
    /// Sparklines drawn in data cells (the cell menu's Insert Sparklines..., T200), at most one per cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cell_sparklines: Vec<CellSparkline>,
    /// Pictures shown in data cells (the cell menu's Insert Images from Files..., T202), at most one per cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cell_images: Vec<CellImage>,
    /// Arrows drawn across data cells (the cell menu's Insert Arrow, T205), at most one per cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cell_arrows: Vec<CellArrow>,
    /// Linked cells (Paste Link, T211, ADR 0014), at most one link per cell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cell_links: Vec<crate::cell_links::CellLink>,
    /// Cell formulas (T448).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cell_formulas: Vec<crate::cell_formula::CellFormula>,
    /// The sheet's sticky note (T421).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticky: Option<crate::sticky::StickyNote>,
    /// The rows moved since the document last looked, not saved.
    #[serde(skip)]
    pub row_moves: crate::row_moves::RowMoves,
}

/// An arrow drawn across a data cell (T205): left to right, with a head at the right end, or at both
/// ends for a double arrow.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellArrow {
    pub column: ColumnId,
    pub row: usize,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub double: bool,
}

/// A picture in a data cell (T202): the PNG file's bytes, kept in the project (written as base64 text).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellImage {
    pub column: ColumnId,
    pub row: usize,
    #[serde(with = "base64_bytes")]
    pub png: std::sync::Arc<Vec<u8>>,
}

/// Bytes as standard base64 text (RFC 4648, with padding), so that a picture stays inside `project.json`.
/// Standard base64 text of bytes (used for pictures kept in a project and drawn into SVG, T202/T216).
pub use base64_bytes::encode as encode_base64;

pub(crate) mod base64_bytes {
    use serde::{Deserialize, Deserializer, Serializer};

    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

    pub fn encode(bytes: &[u8]) -> String {
        let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
        for chunk in bytes.chunks(3) {
            let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
            let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
            for k in 0..4 {
                if k <= chunk.len() {
                    out.push(ALPHABET[((n >> (18 - 6 * k)) & 63) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    pub fn decode(text: &str) -> Option<Vec<u8>> {
        // A table, as a picture on a layout page can have many megabytes (T823).
        let mut values = [u32::MAX; 256];
        for (v, &a) in (0u32..).zip(ALPHABET) {
            values[usize::from(a)] = v;
        }
        let value = |c: u8| Some(values[usize::from(c)]).filter(|v| *v != u32::MAX);
        let clean: Vec<u8> = text.bytes().filter(|c| !c.is_ascii_whitespace()).collect();
        if !clean.len().is_multiple_of(4) {
            return None;
        }
        let mut out = Vec::with_capacity(clean.len() / 4 * 3);
        for quad in clean.chunks(4) {
            let pad = quad.iter().rev().take_while(|&&c| c == b'=').count();
            if pad > 2 {
                return None;
            }
            let mut n = 0u32;
            for &c in &quad[..4 - pad] {
                n = (n << 6) | value(c)?;
            }
            n <<= 6 * pad as u32;
            let bytes = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
            out.extend_from_slice(&bytes[..3 - pad]);
        }
        Some(out)
    }

    pub fn serialize<S: Serializer>(bytes: &std::sync::Arc<Vec<u8>>, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&encode(bytes))
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<std::sync::Arc<Vec<u8>>, D::Error> {
        let text = String::deserialize(d)?;
        decode(&text).map(std::sync::Arc::new).ok_or_else(|| serde::de::Error::custom("bad base64 picture"))
    }

    #[cfg(test)]
    mod tests {
        #[test]
        fn round_trips_every_length() {
            for n in 0..40u8 {
                let bytes: Vec<u8> = (0..n).map(|i| i.wrapping_mul(37).wrapping_add(n)).collect();
                assert_eq!(super::decode(&super::encode(&bytes)).unwrap(), bytes);
            }
            assert_eq!(super::encode(b"Man"), "TWFu");
            assert_eq!(super::encode(b"Ma"), "TWE=");
            assert!(super::decode("abc").is_none(), "not a multiple of four");
        }
    }
}

/// A sparkline in a data cell (T200): the cell draws the values of column `source` as a small line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellSparkline {
    pub column: ColumnId,
    pub row: usize,
    pub source: ColumnId,
}

/// A graph shown in a data cell (T194): the cell holds a picture of graph window `graph`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellGraph {
    pub column: ColumnId,
    pub row: usize,
    pub graph: WindowId,
}

impl Worksheet {
    pub fn new(name: impl Into<String>) -> Self {
        Worksheet {
            name: name.into(),
            long_name: String::new(),
            comments: String::new(),
            exclude_from_plotting: false,
            tab_label: Default::default(),
            view: Default::default(),
            row_sizes: Default::default(),
            font_row_sizes: Default::default(),
            columns: Vec::new(),
            filter: None,
            frozen: Frozen::default(),
            cond_formats: Vec::new(),
            notes: Vec::new(),
            cell_formats: Default::default(),
            font_defaults: Default::default(),
            standard_colors: Default::default(),
            data_colors: Default::default(),
            column_label_colors: Default::default(),
            label_colors: Default::default(),
            comparison_source: None,
            mirror_sheet: false,
            notes_text: None,
            graph_sheet: None,
            cell_graphs: Vec::new(),
            cell_sparklines: Vec::new(),
            cell_images: Vec::new(),
            cell_arrows: Vec::new(),
            cell_links: Vec::new(),
            cell_formulas: Vec::new(),
            sticky: None,
            row_moves: Default::default(),
        }
    }

    /// The arrow drawn across a data cell (T205).
    pub fn cell_arrow(&self, column: ColumnId, row: usize) -> Option<CellArrow> {
        self.cell_arrows.iter().find(|a| a.column == column && a.row == row).copied()
    }

    /// Draws an arrow (`Some(double)`) across a data cell, replacing the one there; `None` takes it
    /// out (T205).
    pub fn set_cell_arrow(&mut self, column: ColumnId, row: usize, double: Option<bool>) {
        self.cell_arrows.retain(|a| !(a.column == column && a.row == row));
        if let Some(double) = double {
            self.cell_arrows.push(CellArrow { column, row, double });
        }
    }

    /// The picture shown in a data cell (T202).
    pub fn cell_image(&self, column: ColumnId, row: usize) -> Option<&CellImage> {
        self.cell_images.iter().find(|i| i.column == column && i.row == row)
    }

    /// Puts a PNG picture in a data cell, replacing the one there; `None` takes it out (T202).
    pub fn set_cell_image(&mut self, column: ColumnId, row: usize, png: Option<std::sync::Arc<Vec<u8>>>) {
        self.cell_images.retain(|i| !(i.column == column && i.row == row));
        if let Some(png) = png {
            self.cell_images.push(CellImage { column, row, png });
        }
    }

    /// The column whose sparkline a data cell draws (T200).
    pub fn cell_sparkline(&self, column: ColumnId, row: usize) -> Option<ColumnId> {
        self.cell_sparklines.iter().find(|s| s.column == column && s.row == row).map(|s| s.source)
    }

    /// Draws `source`'s sparkline in a data cell, replacing the one there; `None` takes it out (T200).
    pub fn set_cell_sparkline(&mut self, column: ColumnId, row: usize, source: Option<ColumnId>) {
        self.cell_sparklines.retain(|s| !(s.column == column && s.row == row));
        if let Some(source) = source {
            self.cell_sparklines.push(CellSparkline { column, row, source });
        }
    }

    /// The graph shown in a data cell (T194).
    pub fn cell_graph(&self, column: ColumnId, row: usize) -> Option<WindowId> {
        self.cell_graphs.iter().find(|g| g.column == column && g.row == row).map(|g| g.graph)
    }

    /// Puts graph `graph` in a data cell, replacing the one there; `None` takes it out (T194).
    pub fn set_cell_graph(&mut self, column: ColumnId, row: usize, graph: Option<WindowId>) {
        self.cell_graphs.retain(|g| !(g.column == column && g.row == row));
        if let Some(graph) = graph {
            self.cell_graphs.push(CellGraph { column, row, graph });
        }
    }

    /// Follows new column ids (or drops the cell graphs of deleted columns); called by
    /// [`Worksheet::remap_note_columns`], which every column re-id and deletion goes through.
    pub(crate) fn remap_cell_graph_columns(&mut self, map: &dyn Fn(ColumnId) -> Option<ColumnId>) {
        // Cell links (T211) follow their target and source columns.
        self.remap_cell_link_columns(map);
        // Cell arrows (T205) follow their column.
        self.cell_arrows.retain_mut(|a| match map(a.column) {
            Some(c) => {
                a.column = c;
                true
            }
            None => false,
        });
        // Cell pictures (T202) follow their column.
        self.cell_images.retain_mut(|i| match map(i.column) {
            Some(c) => {
                i.column = c;
                true
            }
            None => false,
        });
        // Cell sparklines (T200) follow their cell's column and their data column; either gone drops it.
        self.cell_sparklines.retain_mut(|s| match (map(s.column), map(s.source)) {
            (Some(c), Some(src)) => {
                s.column = c;
                s.source = src;
                true
            }
            _ => false,
        });
        self.cell_graphs.retain_mut(|g| match map(g.column) {
            Some(c) => {
                g.column = c;
                true
            }
            None => false,
        });
    }

    /// True for a Notes sheet (Add Notes as Sheet, T188).
    pub fn is_notes(&self) -> bool {
        self.notes_text.is_some()
    }

    /// Number of rows: the length of the longest column.
    pub fn row_count(&self) -> usize {
        self.columns.iter().map(Column::len).max().unwrap_or(0)
    }

    pub fn column_index(&self, id: ColumnId) -> Option<usize> {
        self.columns.iter().position(|c| c.id == id)
    }

    pub fn column(&self, id: ColumnId) -> Option<&Column> {
        self.columns.iter().find(|c| c.id == id)
    }

    pub fn column_mut(&mut self, id: ColumnId) -> Option<&mut Column> {
        self.columns.iter_mut().find(|c| c.id == id)
    }

    /// Finds a column by short name (case-insensitive), then by long name.
    pub fn column_by_name(&self, name: &str) -> Option<&Column> {
        self.columns
            .iter()
            .find(|c| c.short_name.eq_ignore_ascii_case(name))
            .or_else(|| self.columns.iter().find(|c| c.long_name == name))
    }

    /// A short name that no column of this sheet uses yet: the first free
    /// one in the sequence `A`, `B`, ..., `Z`, `AA`, ...
    pub fn next_short_name(&self) -> String {
        // One of the first `columns + 1` names is free. One pass over the columns, as a result sheet can have thousands.
        let mut used = vec![false; self.columns.len() + 1];
        for c in &self.columns {
            if let Some(u) = default_short_name_index(&c.short_name).and_then(|i| used.get_mut(i)) {
                *u = true;
            }
        }
        default_short_name(used.iter().position(|u| !u).expect("more names than columns"))
    }

    /// The X column that the column at `index` is plotted against: the
    /// nearest X column to its left, or failing that the first X column in
    /// the sheet. `None` means "plot against the row number".
    pub fn x_for(&self, index: usize) -> Option<&Column> {
        let left = self.columns[..index.min(self.columns.len())].iter().rev().find(|c| c.designation == Designation::X);
        left.or_else(|| self.columns.iter().find(|c| c.designation == Designation::X))
    }

    /// The Y-error column that belongs to the Y column at `index`: an
    /// error column directly after it, before the next X or Y column.
    pub fn y_error_for(&self, index: usize) -> Option<&Column> {
        self.columns
            .iter()
            .skip(index + 1)
            .take_while(|c| !matches!(c.designation, Designation::X | Designation::Y))
            .find(|c| c.designation == Designation::YError)
    }

    /// The X-error column that belongs to the Y column at `index`: an X error column directly
    /// after it, before the next X or Y column.
    pub fn x_error_for(&self, index: usize) -> Option<&Column> {
        self.columns
            .iter()
            .skip(index + 1)
            .take_while(|c| !matches!(c.designation, Designation::X | Designation::Y))
            .find(|c| c.designation == Designation::XError)
    }

    /// Indices of all Y columns, in sheet order.
    pub fn y_columns(&self) -> Vec<usize> {
        self.columns.iter().enumerate().filter(|(_, c)| c.designation == Designation::Y).map(|(i, _)| i).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Workbook {
    pub id: WindowId,
    /// Short name, unique among all windows of the project (for example `Book1`).
    pub name: String,
    /// Free-form title, often the imported file name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub long_name: String,
    pub sheets: Vec<Worksheet>,
    #[serde(default)]
    pub active_sheet: usize,
    /// Where the data came from (file path and importer settings), kept so a
    /// file can be imported again with the same settings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<ImportSource>,
    /// Named cells (T396): a formula of this workbook reads a name as its cell's value.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub names: Vec<crate::named::NamedCell>,
    /// The workbook's sticky note (T421).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sticky: Option<crate::sticky::StickyNote>,
    /// File > Import > Auto Refresh (T442): re-import the source on a timer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh: Option<crate::auto_refresh::AutoRefresh>,
    /// A data connector option (T534): the data of this imported book is not written into the project file;
    /// opening the project reads its source again. Only meaningful with a `source`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skip_saving_data: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ImportSource {
    pub path: String,
    /// Name of the importer that read the file, for example `chi` or `ascii`.
    pub importer: String,
    /// Serialized reader settings. The importer owns their interpretation.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub options: Option<String>,
    /// Unchecked columns in each parsed output sheet, after the reader's row/column range settings.
    /// Both sheet and column indices are zero-based. An empty map imports every column.
    #[serde(default, skip_serializing_if = "std::collections::BTreeMap::is_empty", with = "import_column_indices")]
    pub excluded_columns: std::collections::BTreeMap<usize, Vec<usize>>,
    /// What the last import of the file filled, sheet by sheet, for Re-Import (T98): a column the user added
    /// beyond these is not the file's. Empty for a source saved before this was recorded.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub imported: Vec<ImportedSheet>,
    /// What the EDF importer (T650) put into each sheet, before the `excluded_columns` were taken out: a letter
    /// for each column, `T` a Time column, `S` a signal, `A` a column of the annotations. A JCAMP-DX book (T646)
    /// keeps the same for its one sheet: `X` or `Y` for each column, `|` where an NTUPLES block starts and `-` for a
    /// page of it that was skipped. Empty for the other importers, and for an
    /// EDF book saved before this was recorded, which holds signals only. An SPSS book (T659) has `joined` when a very
    /// long string was read as one column from its segments and `variables` when the file had none; both have one
    /// column for each variable. One without either was saved when each segment was a column of its own, and is
    /// refused a file that is `joined`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub layout: Vec<String>,
}

/// One sheet as the last import filled it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ImportedSheet {
    /// The sheet's name then (an Excel workbook's sheets are read again by these names).
    pub name: String,
    /// How many of its leading columns held data of the file.
    pub columns: usize,
    /// The user left this sheet unticked in the Re-Import window: it is not read again until ticked.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub skipped: bool,
    /// How many columns of the import's own the last re-import left in the sheet (`made_up` ones do not
    /// count); `None` means `columns`. Fewer now means one was deleted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered: Option<usize>,
    /// The root sheet of a NetCDF-4 file (its variables are not in a group, T666). It is named after one of its
    /// variables, which the file may change, so Re-Import pairs it by its place, not by its name.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub root: bool,
}

/// True when `sheets`, the ones a NetCDF-4 import made, start with the root's sheet: the importer puts it first when the
/// root has one. A long name without a group path ("/a/T" names a variable of group "a") is a variable of the root. A
/// later sheet is never the root's: a group's sheet may be left with only the coordinate copied from the root.
pub fn netcdf_root_is_first(sheets: &[Worksheet]) -> bool {
    sheets.first().and_then(|s| s.columns.last()).is_some_and(|c| !c.long_name.starts_with('/'))
}

// JSON object keys are strings. Decode them explicitly because a Workbook inside the
// internally tagged Window enum is buffered by serde before its fields are deserialized.
mod import_column_indices {
    use serde::{Deserialize, Serialize};
    use std::collections::BTreeMap;

    pub fn serialize<S: serde::Serializer>(
        columns: &BTreeMap<usize, Vec<usize>>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        columns
            .iter()
            .map(|(sheet, columns)| (sheet.to_string(), columns))
            .collect::<BTreeMap<_, _>>()
            .serialize(serializer)
    }

    pub fn deserialize<'de, D: serde::Deserializer<'de>>(
        deserializer: D,
    ) -> Result<BTreeMap<usize, Vec<usize>>, D::Error> {
        BTreeMap::<String, Vec<usize>>::deserialize(deserializer)?
            .into_iter()
            .map(|(sheet, columns)| {
                sheet.parse::<usize>().map(|sheet| (sheet, columns)).map_err(serde::de::Error::custom)
            })
            .collect()
    }
}

impl ImportSource {
    pub fn new(path: impl Into<String>, importer: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            importer: importer.into(),
            options: None,
            excluded_columns: Default::default(),
            imported: Vec::new(),
            layout: Vec::new(),
        }
    }
}

impl Workbook {
    /// Notes in the source what an import filled, and marks the columns, when the source does not say yet.
    pub(crate) fn record_imported(&mut self) {
        let Some(source) = self.source.as_mut().filter(|s| s.imported.is_empty()) else { return };
        let root_first = source.importer == "netcdf" && netcdf_root_is_first(&self.sheets);
        for (k, sheet) in self.sheets.iter_mut().enumerate() {
            source.imported.push(ImportedSheet {
                name: sheet.name.clone(),
                columns: sheet.columns.len(),
                skipped: false,
                registered: None,
                root: root_first && k == 0,
            });
            for col in &mut sheet.columns {
                col.imported_sheet = Some(k);
            }
        }
    }

    /// Add Graph as Sheet (T190): a new sheet after the last one that shows graph `graph`, named
    /// `name` (or `name2`, `name3`, ... when a sheet has that name), made the active sheet. Returns its
    /// index.
    pub fn add_graph_sheet(&mut self, graph: WindowId, name: &str) -> usize {
        let base = if name.trim().is_empty() { "Graph" } else { name.trim() };
        let name = std::iter::once(base.to_string())
            .chain((2..).map(|n| format!("{base}{n}")))
            .find(|n| !self.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("the name sequence is unbounded");
        let mut sheet = Worksheet::new(name);
        sheet.graph_sheet = Some(graph);
        self.sheets.push(sheet);
        self.active_sheet = self.sheets.len() - 1;
        self.active_sheet
    }

    /// Add Notes as Sheet (T188): a new empty Notes sheet after the last sheet, named `Notes` (then
    /// `Notes2`, `Notes3`, ... when taken), made the active sheet. Returns its index.
    pub fn add_notes_sheet(&mut self) -> usize {
        let name = std::iter::once("Notes".to_string())
            .chain((2..).map(|n| format!("Notes{n}")))
            .find(|n| !self.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("the name sequence is unbounded");
        let mut sheet = Worksheet::new(name);
        sheet.notes_text = Some(String::new());
        self.sheets.push(sheet);
        self.active_sheet = self.sheets.len() - 1;
        self.active_sheet
    }

    /// The title a graph made from this book takes: the book's long name, except that an imported
    /// book titled with its whole file name (`data.csv`, as Origin titles imports) gives the name
    /// without the extension, so graph titles and exported file names stay `data`.
    pub fn title_for_graph(&self) -> String {
        if let Some(src) = &self.source {
            let path = std::path::Path::new(&src.path);
            if path.file_name().is_some_and(|n| n.to_string_lossy() == self.long_name)
                && let Some(stem) = path.file_stem()
            {
                return stem.to_string_lossy().into_owned();
            }
        }
        self.long_name.clone()
    }

    pub fn new(id: WindowId, name: impl Into<String>) -> Self {
        Workbook {
            id,
            name: name.into(),
            long_name: String::new(),
            sheets: vec![Worksheet::new("Sheet1")],
            active_sheet: 0,
            source: None,
            names: Vec::new(),
            sticky: None,
            refresh: None,
            skip_saving_data: false,
        }
    }

    pub fn sheet(&self) -> &Worksheet {
        &self.sheets[self.active_sheet.min(self.sheets.len().saturating_sub(1))]
    }

    pub fn sheet_mut(&mut self) -> &mut Worksheet {
        let i = self.active_sheet.min(self.sheets.len().saturating_sub(1));
        &mut self.sheets[i]
    }

    pub fn sheet_by_name(&self, name: &str) -> Option<&Worksheet> {
        self.sheets.iter().find(|s| s.name.eq_ignore_ascii_case(name))
    }

    /// The window title: `Book1 - long name` when a long name is set.
    pub fn title(&self) -> String {
        if self.long_name.is_empty() { self.name.clone() } else { format!("{} - {}", self.name, self.long_name) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::ColumnData;

    #[test]
    fn worksheet_comments_default_to_empty_and_preserve_multiline_text() {
        let mut sheet: Worksheet = serde_json::from_str(r#"{"name":"Sheet1","columns":[]}"#).unwrap();
        assert!(sheet.comments.is_empty());
        assert!(serde_json::to_value(&sheet).unwrap().get("comments").is_none());
        sheet.comments = "  Run at 25 °C\nSecond sweep.\n".into();
        let saved = serde_json::to_string(&sheet).unwrap();
        let opened: Worksheet = serde_json::from_str(&saved).unwrap();
        assert_eq!(opened, sheet);
    }

    fn col(id: u64, name: &str, d: Designation) -> Column {
        Column::new(ColumnId(id), name, d, ColumnData::numeric(vec![0.0; id as usize]))
    }

    #[test]
    fn y_columns_find_the_x_on_their_left() {
        let mut ws = Worksheet::new("Sheet1");
        ws.columns = vec![
            col(1, "A", Designation::X),
            col(2, "B", Designation::Y),
            col(3, "C", Designation::X),
            col(4, "D", Designation::Y),
            col(5, "E", Designation::YError),
        ];
        assert_eq!(ws.x_for(1).unwrap().short_name, "A");
        assert_eq!(ws.x_for(3).unwrap().short_name, "C");
        assert_eq!(ws.y_error_for(3).unwrap().short_name, "E");
        assert!(ws.y_error_for(1).is_none());
        assert_eq!(ws.y_columns(), vec![1, 3]);
        assert_eq!(ws.row_count(), 5);
        assert_eq!(ws.next_short_name(), "F");
    }

    #[test]
    fn the_next_short_name_is_the_first_free_one_in_any_case_and_among_other_names() {
        let mut ws = Worksheet::new("S");
        let c = |id, name: &str| Column::new(ColumnId(id), name, Designation::Y, ColumnData::numeric(vec![]));
        for (name, next) in
            [("c", "A"), ("Time", "A"), ("a", "B"), ("A1", "B"), ("", "B"), ("\u{e9}", "B"), ("B", "D"), ("d", "E")]
        {
            ws.columns.push(c(1, name));
            assert_eq!(ws.next_short_name(), next, "after {name:?}");
        }
        ws.columns.push(c(1, &"Z".repeat(40)));
        // On to three letters, always the next of the sequence.
        for k in (0..800).filter(|k| ![0, 1, 2, 3].contains(k)) {
            let name = ws.next_short_name();
            assert_eq!(name, default_short_name(k));
            ws.columns.push(c(1, &name));
        }
    }

    #[test]
    fn a_y_column_left_of_every_x_uses_the_first_x() {
        let mut ws = Worksheet::new("Sheet1");
        ws.columns = vec![col(1, "A", Designation::Y), col(2, "B", Designation::X)];
        assert_eq!(ws.x_for(0).unwrap().short_name, "B");
        ws.columns[1].designation = Designation::Y;
        assert!(ws.x_for(0).is_none());
    }

    #[test]
    fn frozen_panes_round_trip_and_old_files_load_unfrozen() {
        let mut ws = Worksheet::new("Sheet1");
        let plain = serde_json::to_string(&ws).unwrap();
        assert!(!plain.contains("frozen"), "an unfrozen sheet writes nothing: {plain}");
        let back: Worksheet = serde_json::from_str(&plain).unwrap();
        assert_eq!(back.frozen, Frozen::default());
        ws.frozen = Frozen { rows: 3, columns: 2 };
        let text = serde_json::to_string(&ws).unwrap();
        let back: Worksheet = serde_json::from_str(&text).unwrap();
        assert_eq!(back.frozen, Frozen { rows: 3, columns: 2 });
    }
}

#[cfg(test)]
mod title_tests {
    use super::*;

    #[test]
    fn a_graph_of_an_imported_book_is_titled_without_the_extension() {
        let mut b = Workbook::new(WindowId(1), "Book1");
        b.long_name = "data.csv".into();
        b.source = Some(ImportSource::new("C:/runs/data.csv", "ascii"));
        assert_eq!(b.title_for_graph(), "data");
        // a title the user changed, or a book that was not imported, is used as it is
        b.long_name = "My data.csv run".into();
        assert_eq!(b.title_for_graph(), "My data.csv run");
        b.source = None;
        b.long_name = "notes.txt".into();
        assert_eq!(b.title_for_graph(), "notes.txt");
    }

    #[test]
    fn a_notes_sheet_is_added_after_the_last_sheet_with_a_free_name() {
        let mut b = Workbook::new(WindowId(1), "Book1");
        let first = b.add_notes_sheet();
        assert_eq!((first, b.sheets[first].name.as_str()), (1, "Notes"));
        assert!(b.sheets[first].is_notes() && b.sheets[first].columns.is_empty());
        let second = b.add_notes_sheet();
        assert_eq!(b.sheets[second].name, "Notes2");
        assert_eq!(b.active_sheet, second);
        let json = serde_json::to_string(&b).unwrap();
        let back: Workbook = serde_json::from_str(&json).unwrap();
        assert!(back.sheets[1].is_notes() && !back.sheets[0].is_notes());
    }

    #[test]
    fn a_graph_sheet_names_itself_after_the_graph_and_round_trips() {
        let mut b = Workbook::new(WindowId(1), "Book1");
        let i = b.add_graph_sheet(WindowId(7), "Graph1");
        let j = b.add_graph_sheet(WindowId(8), "Graph1");
        assert_eq!((b.sheets[i].name.as_str(), b.sheets[j].name.as_str()), ("Graph1", "Graph12"));
        assert_eq!((b.sheets[i].graph_sheet, b.active_sheet), (Some(WindowId(7)), j));
        let back: Workbook = serde_json::from_str(&serde_json::to_string(&b).unwrap()).unwrap();
        assert_eq!(back.sheets[j].graph_sheet, Some(WindowId(8)));
        assert_eq!(back.sheets[0].graph_sheet, None);
    }

    #[test]
    fn a_cell_picture_round_trips_as_text_and_follows_its_column() {
        let mut s = Worksheet::new("S");
        let png = std::sync::Arc::new(vec![137u8, 80, 78, 71, 0, 255, 7]);
        s.set_cell_image(ColumnId(1), 3, Some(png.clone()));
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains("\"png\":\"iVBORwD/Bw==\""), "{json}");
        let back: Worksheet = serde_json::from_str(&json).unwrap();
        assert_eq!(back.cell_image(ColumnId(1), 3).map(|i| i.png.clone()), Some(png));
        s.remap_note_columns(&|_| None);
        assert!(s.cell_images.is_empty());
    }

    #[test]
    fn a_cell_arrow_is_replaced_removed_and_follows_its_column() {
        let mut s = Worksheet::new("S");
        s.set_cell_arrow(ColumnId(1), 0, Some(false));
        s.set_cell_arrow(ColumnId(1), 0, Some(true));
        assert_eq!(s.cell_arrows.len(), 1);
        assert!(s.cell_arrow(ColumnId(1), 0).is_some_and(|a| a.double));
        s.remap_note_columns(&|c| Some(ColumnId(c.0 + 1)));
        assert!(s.cell_arrow(ColumnId(2), 0).is_some());
        s.set_cell_arrow(ColumnId(2), 0, None);
        assert!(s.cell_arrows.is_empty());
    }

    #[test]
    fn a_cell_sparkline_follows_both_its_columns() {
        let mut s = Worksheet::new("S");
        s.set_cell_sparkline(ColumnId(1), 0, Some(ColumnId(2)));
        assert_eq!(s.cell_sparkline(ColumnId(1), 0), Some(ColumnId(2)));
        s.remap_note_columns(&|c| Some(ColumnId(c.0 + 10)));
        assert_eq!(s.cell_sparkline(ColumnId(11), 0), Some(ColumnId(12)));
        s.remap_note_columns(&|c| (c.0 != 12).then_some(c));
        assert!(s.cell_sparklines.is_empty(), "a deleted data column takes the sparkline");
    }

    #[test]
    fn a_cell_holds_one_graph_and_follows_its_column() {
        let mut s = Worksheet::new("S");
        s.set_cell_graph(ColumnId(1), 2, Some(WindowId(9)));
        s.set_cell_graph(ColumnId(1), 2, Some(WindowId(10)));
        assert_eq!((s.cell_graphs.len(), s.cell_graph(ColumnId(1), 2)), (1, Some(WindowId(10))));
        s.remap_note_columns(&|c| Some(ColumnId(c.0 + 100)));
        assert_eq!(s.cell_graph(ColumnId(101), 2), Some(WindowId(10)));
        s.remap_note_columns(&|_| None);
        assert!(s.cell_graphs.is_empty(), "a deleted column takes its graphs");
        s.set_cell_graph(ColumnId(3), 0, Some(WindowId(4)));
        s.set_cell_graph(ColumnId(3), 0, None);
        assert!(s.cell_graphs.is_empty());
    }
}

impl crate::project::Project {
    /// Draws an arrow across the data cell of `column` at `row` (`Some(double)`), or takes it out with
    /// `None` (T205). False when there is no such column.
    pub fn set_cell_arrow(&mut self, column: ColumnId, row: usize, double: Option<bool>) -> bool {
        for w in &mut self.windows {
            if let crate::project::Window::Workbook(b) = w
                && let Some(s) = b.sheets.iter_mut().find(|s| s.column(column).is_some())
            {
                s.set_cell_arrow(column, row, double);
                return true;
            }
        }
        false
    }

    /// Puts a PNG picture in the data cell of `column` at `row`, or takes it out with `None` (T202).
    /// False when there is no such column.
    pub fn set_cell_image(&mut self, column: ColumnId, row: usize, png: Option<std::sync::Arc<Vec<u8>>>) -> bool {
        for w in &mut self.windows {
            if let crate::project::Window::Workbook(b) = w
                && let Some(s) = b.sheets.iter_mut().find(|s| s.column(column).is_some())
            {
                s.set_cell_image(column, row, png);
                return true;
            }
        }
        false
    }

    /// Draws column `source`'s sparkline in the data cell of `column` at `row`, or takes it out with
    /// `None` (T200). False when there is no such column.
    pub fn set_cell_sparkline(&mut self, column: ColumnId, row: usize, source: Option<ColumnId>) -> bool {
        for w in &mut self.windows {
            if let crate::project::Window::Workbook(b) = w
                && let Some(s) = b.sheets.iter_mut().find(|s| s.column(column).is_some())
            {
                s.set_cell_sparkline(column, row, source);
                return true;
            }
        }
        false
    }

    /// Puts graph `graph` in the data cell of `column` at `row`, or takes it out with `None` (T194).
    /// False when there is no such column.
    pub fn set_cell_graph(&mut self, column: ColumnId, row: usize, graph: Option<WindowId>) -> bool {
        for w in &mut self.windows {
            if let crate::project::Window::Workbook(b) = w
                && let Some(s) = b.sheets.iter_mut().find(|s| s.column(column).is_some())
            {
                s.set_cell_graph(column, row, graph);
                return true;
            }
        }
        false
    }
}

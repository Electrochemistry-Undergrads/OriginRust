//! Cell operations behind Copy, Cut, Paste and Clear in a worksheet.
//!
//! Copy turns cells into tab-separated text. Clear empties cells. Paste reads tab- or
//! comma-separated text into a sheet at a cell, adding rows and columns as needed. All of them
//! are plain functions on the model; the application wraps each call in one undo step.
//!
//! Copy can write the column's display format or lossless text that reads back as exactly the
//! same number. The latter is Argos's internal transport; Origin's external full-precision text
//! uses 15 significant digits (workbook-model spec 13.4a). Missing numeric cells use `--`, while
//! empty text stays empty, as measured in Origin 2016. An empty cell of a Text & Numeric column is
//! copied as an empty field and an empty field pasted into such a column empties the cell (Argos's choice). Date and time
//! columns always write the text they show, because their raw numbers mean nothing outside the
//! program.

use crate::cell_formula::{CellFormula, shift_columns, shift_rows};
use crate::column::{Column, ColumnData, Designation};
use crate::ids::WindowId;
use crate::project::{Project, ProjectError};
use crate::worksheet::Worksheet;
use std::iter::Peekable;
use std::ops::Range;
use std::str::Chars;
use std::sync::Arc;

/// What Copy writes.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub struct CopyOptions {
    /// Numbers with every digit instead of the column's display format.
    pub full_precision: bool,
    /// Add the label rows (Long Name, Units, Comments, F(x)=, user parameters) above the values.
    pub label_rows: bool,
    /// Which rows are written: the values (with the label rows when `label_rows`), or one of the
    /// Edit > Copy variants of whole columns (T88).
    pub part: CopyPart,
}

/// What Edit > Copy writes of the selected columns, as Origin 2016 puts it on the clipboard
/// (measured 2026-11-16; workbook-model.md 13.4c).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum CopyPart {
    /// The values (Copy, Copy full precision, Copy including label rows).
    #[default]
    Values,
    /// Copy (formula): the F(x)= row alone.
    Formula,
    /// Copy (label rows): Long Name, Units, Comments, F(x)= and the user parameter rows.
    LabelRows,
    /// Copy (formula and label rows): F(x)= first, then Long Name, Units, Comments and parameters.
    FormulaAndLabels,
    /// Copy All: F(x)=, the label rows and the values.
    All,
}

/// What a paste did, for the status line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PasteReport {
    /// Rows and columns of the pasted block.
    pub rows: usize,
    pub columns: usize,
    /// Columns added at the right end to make room.
    pub columns_added: usize,
    /// Columns that were not changed because a formula keeps them up to date.
    pub locked_columns: usize,
    /// Pasted texts that are not numbers but landed in a number column and became missing values.
    pub not_numbers: usize,
    /// Pasted `=...` cells that became cell formulas (T492).
    pub formulas: usize,
}

/// The cell formulas of a copy (T492), kept inside Argos beside the copied text: a paste of that same text moves
/// them by the distance the paste lands from their source. Other programs only ever get the text.
#[derive(Clone, Debug, PartialEq)]
pub struct CopiedFormulas {
    /// The window the cells were copied from (another window's `=` names of sheets are not moved).
    pub book: WindowId,
    /// The copied text, line ends as LF.
    pub text: String,
    /// The first copied row of the sheet (0-based) and the sheet positions of the copied columns, in copy order.
    pub first_row: usize,
    pub columns: Vec<usize>,
    /// The short names of every column of the copied sheet: a reference to one the paste's sheet lacks still moves
    /// by its rows.
    pub names: Vec<String>,
    /// Each copied cell with a formula: (row in the block, column in the block, the formula without `=`) as it
    /// was at the copy.
    pub cells: Vec<(usize, usize, String)>,
}

impl CopiedFormulas {
    /// Whether `text` is this copy's text (CRLF read as LF). Only then are the formulas pasted.
    pub fn is_copy_of(&self, text: &str) -> bool {
        self.text == text.replace("\r\n", "\n")
    }
}

impl Worksheet {
    /// The formulas among the copied cells (T492), or `None` when no copied cell has one. `columns` are the
    /// sheet positions of the copied columns, `rows` the copied rows, `text` what was copied.
    pub fn copied_formulas(
        &self,
        book: WindowId,
        columns: &[usize],
        rows: Range<usize>,
        text: &str,
    ) -> Option<CopiedFormulas> {
        let mut cells = Vec::new();
        let names = self.columns.iter().map(|c| c.short_name.clone()).collect();
        for (c, &pos) in columns.iter().enumerate() {
            let Some(id) = self.columns.get(pos).map(|col| col.id) else { continue };
            for f in self.cell_formulas.iter().filter(|f| f.column == id && rows.contains(&f.row)) {
                cells.push((f.row - rows.start, c, f.formula.clone()));
            }
        }
        (!cells.is_empty()).then(|| CopiedFormulas {
            book,
            text: text.to_string(),
            first_row: rows.start,
            columns: columns.to_vec(),
            names,
            cells,
        })
    }
}

/// The shortest text that reads back as exactly this number, without a useless ".0".
pub(crate) fn full_text(x: f64) -> String {
    let text = format!("{x:?}");
    text.strip_suffix(".0").map(str::to_string).unwrap_or(text)
}

/// The text of one cell as Copy writes it.
fn copy_cell(column: &Column, row: usize, full_precision: bool, external: bool) -> String {
    let precise = |x| {
        if external { crate::format::format_full_precision(x) } else { full_text(x) }
    };
    match &column.data {
        ColumnData::Numeric(v) => match v.get(row) {
            Some(x) if x.is_nan() => "--".into(),
            Some(x) if full_precision && !column.format.is_date_time() && x.is_finite() => precise(*x),
            Some(_) => column.shown_text(row),
            None => String::new(),
        },
        ColumnData::Text(v) => v.get(row).cloned().unwrap_or_default(),
        ColumnData::Mixed { numbers, .. } => match (column.data.text_cell(row), numbers.get(row)) {
            (Some(t), _) => t.to_string(),
            // An empty cell is blank on the sheet; only a missing number is "--" (T825).
            (None, _) if column.data.is_empty_cell(row) => String::new(),
            (None, Some(x)) if x.is_nan() => "--".into(),
            (None, Some(x)) if full_precision && !column.format.is_date_time() && x.is_finite() => precise(*x),
            (None, Some(_)) => column.shown_text(row),
            (None, None) => String::new(),
        },
    }
}

/// Quote fields that could otherwise be mistaken for table structure when pasted, including
/// commas in a single-column copy (Paste also accepts comma-separated external text).
fn quote_field(text: String) -> String {
    if text.contains(['\t', ',', '\r', '\n', '"']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text }
}

impl Worksheet {
    /// The cells of the columns at these positions (in this order), rows `rows`, as text with a
    /// tab between the cells of a row and a line break after every row.
    pub fn copy_text(&self, columns: &[usize], rows: Range<usize>, options: CopyOptions) -> String {
        self.copy_text_transport(columns, rows, options, false)
    }

    /// Text for external applications: displayed digits or Origin's 15 significant digits,
    /// with CRLF separators and no terminal newline. The private internal copy stays lossless.
    pub fn copy_external_text(&self, columns: &[usize], rows: Range<usize>, options: CopyOptions) -> String {
        self.copy_text_transport(columns, rows, options, true)
    }

    fn copy_text_transport(
        &self,
        columns: &[usize],
        rows: Range<usize>,
        options: CopyOptions,
        external: bool,
    ) -> String {
        let cols: Vec<&Column> = columns.iter().filter_map(|i| self.columns.get(*i)).collect();
        let mut out = String::new();
        let mut first = true;
        let mut line = |cells: Vec<String>, data: bool| {
            if external && !first {
                out.push_str("\r\n");
            }
            first = false;
            let empty_row = data && !external && options.full_precision && cells.len() == 1 && cells[0].is_empty();
            out.push_str(
                &cells
                    .into_iter()
                    .map(|text| if empty_row { "\"\"".into() } else { quote_field(text) })
                    .collect::<Vec<_>>()
                    .join("\t"),
            );
            if !external {
                out.push('\n');
            }
        };
        let formula = || cols.iter().map(|c| c.formula.clone().unwrap_or_default()).collect::<Vec<_>>();
        let names = self.parameter_names();
        let params = |line: &mut dyn FnMut(Vec<String>, bool)| {
            for name in &names {
                if cols.iter().any(|c| c.params.contains_key(name)) {
                    line(cols.iter().map(|c| c.params.get(name).cloned().unwrap_or_default()).collect(), false);
                }
            }
        };
        let lnc = |line: &mut dyn FnMut(Vec<String>, bool)| {
            line(cols.iter().map(|c| c.long_name.clone()).collect(), false);
            line(cols.iter().map(|c| c.units.clone()).collect(), false);
            line(cols.iter().map(|c| c.comments.clone()).collect(), false);
        };
        // Origin 2016 keeps the F(x) row even when every formula is empty.
        let values = match options.part {
            CopyPart::Values => {
                if options.label_rows {
                    lnc(&mut line);
                    line(formula(), false);
                    params(&mut line);
                }
                true
            }
            CopyPart::Formula => {
                line(formula(), false);
                false
            }
            CopyPart::LabelRows => {
                lnc(&mut line);
                line(formula(), false);
                params(&mut line);
                false
            }
            CopyPart::FormulaAndLabels | CopyPart::All => {
                line(formula(), false);
                lnc(&mut line);
                params(&mut line);
                options.part == CopyPart::All
            }
        };
        if values {
            for row in rows {
                line(cols.iter().map(|c| copy_cell(c, row, options.full_precision, external)).collect(), true);
            }
        }
        out
    }

    /// The names of the user parameters (extra label rows) that any column of the sheet has, in
    /// alphabetical order.
    /// Adds an empty user parameter row named `name` to every column of the sheet (T309), so that
    /// the row shows and its cells can be typed into. Refuses an empty name and one the sheet
    /// already has (any case); the error says why.
    pub fn add_parameter_row(&mut self, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("a parameter row needs a name".into());
        }
        if self.parameter_names().iter().any(|n| n.eq_ignore_ascii_case(name)) {
            return Err(format!("the sheet already has a parameter row named {name}"));
        }
        if self.columns.is_empty() {
            return Err("the sheet has no column to hold the row".into());
        }
        for c in &mut self.columns {
            c.params.insert(name.to_string(), String::new());
        }
        Ok(())
    }

    /// Renames the user parameter row `old` to `new` in every column (T310); refuses an empty or a
    /// taken name (another row's, any case) and a row the sheet does not have.
    pub fn rename_parameter_row(&mut self, old: &str, new: &str) -> Result<(), String> {
        let new = new.trim();
        if new.is_empty() {
            return Err("a parameter row needs a name".into());
        }
        let names = self.parameter_names();
        if !names.iter().any(|n| n == old) {
            return Err(format!("the sheet has no parameter row named {old}"));
        }
        if names.iter().any(|n| n != old && n.eq_ignore_ascii_case(new)) {
            return Err(format!("the sheet already has a parameter row named {new}"));
        }
        for c in &mut self.columns {
            if let Some(v) = c.params.remove(old) {
                c.params.insert(new.to_string(), v);
            }
        }
        Ok(())
    }

    /// Deletes the user parameter row `name` and its cells from every column (T310). Returns
    /// whether the sheet had it.
    pub fn remove_parameter_row(&mut self, name: &str) -> bool {
        let mut found = false;
        for c in &mut self.columns {
            found |= c.params.remove(name).is_some();
        }
        found
    }

    pub fn parameter_names(&self) -> Vec<String> {
        let mut names: Vec<String> = self.columns.iter().flat_map(|c| c.params.keys().cloned()).collect();
        names.sort();
        names.dedup();
        names
    }

    /// Empties the cells of the columns at these positions in rows `rows`: numbers become
    /// missing values and text becomes empty. Columns kept up to date by a formula are left
    /// alone. Missing values at the end of a column are removed, so that a cleared block does not
    /// leave rows of "--" behind. Returns the number of columns left alone because of a formula.
    pub fn clear_cells(&mut self, columns: &[usize], rows: Range<usize>) -> usize {
        let mut locked = 0;
        let mut cleared = Vec::new();
        for &i in columns {
            let Some(c) = self.columns.get_mut(i) else {
                continue;
            };
            if c.is_locked() {
                locked += 1;
                continue;
            }
            cleared.push(c.id);
            let end = rows.end.min(c.len());
            if rows.start < end {
                match &mut c.data {
                    ColumnData::Numeric(v) => Arc::make_mut(v)[rows.start..end].fill(f64::NAN),
                    ColumnData::Text(v) => Arc::make_mut(v)[rows.start..end].fill(String::new()),
                    ColumnData::Mixed { numbers, texts } => {
                        let stop = end.min(numbers.len());
                        Arc::make_mut(numbers)[rows.start..stop].fill(f64::NAN);
                        Arc::make_mut(texts).retain(|r, _| *r < rows.start || *r >= end);
                    }
                }
                c.trim_missing_tail();
            }
        }
        // An emptied cell has no link (T211) and no formula any more, or they would fill it again.
        self.cells_written(&cleared, Some(rows));
        locked
    }
}

impl Column {
    /// True when the cell holds no value: a missing number or empty text. Rows beyond the data
    /// count as empty.
    pub fn is_blank_at(&self, row: usize) -> bool {
        match &self.data {
            ColumnData::Numeric(v) => v.get(row).is_none_or(|x| x.is_nan()),
            ColumnData::Text(v) => v.get(row).is_none_or(|s| s.is_empty()),
            ColumnData::Mixed { numbers, .. } => {
                numbers.get(row).is_none_or(|x| x.is_nan()) && self.data.text_cell(row).is_none()
            }
        }
    }

    /// Removes missing values (empty text) from the end of the column.
    pub fn trim_missing_tail(&mut self) {
        let keep = (0..self.len()).rev().find(|r| !self.is_blank_at(*r)).map_or(0, |r| r + 1);
        if keep == self.len() {
            return;
        }
        match &mut self.data {
            ColumnData::Numeric(v) => Arc::make_mut(v).truncate(keep),
            ColumnData::Text(v) => Arc::make_mut(v).truncate(keep),
            ColumnData::Mixed { numbers, texts } => {
                Arc::make_mut(numbers).truncate(keep);
                Arc::make_mut(texts).retain(|r, _| *r < keep);
            }
        }
    }

    /// True when no cell outside `rows` holds a value.
    fn blank_outside(&self, rows: &Range<usize>) -> bool {
        (0..self.len()).filter(|r| !rows.contains(r)).all(|r| self.is_blank_at(r))
    }
}

/// Reads a number as typed or pasted: leading and trailing blanks are ignored.
fn parse_number(text: &str) -> Option<f64> {
    text.trim().parse::<f64>().ok().filter(|x| !x.is_nan())
}

/// True for a field that stands for a missing value.
fn is_missing(text: &str) -> bool {
    let t = text.trim();
    t.is_empty() || t == "--"
}

/// Rows become columns and columns rows; short rows give empty cells.
pub fn transpose_table(table: Vec<Vec<String>>) -> Vec<Vec<String>> {
    let width = table.iter().map(Vec::len).max().unwrap_or(0);
    (0..width).map(|j| table.iter().map(|r| r.get(j).cloned().unwrap_or_default()).collect()).collect()
}

/// Splits pasted text into rows and fields. Tabs outside quoted fields take precedence over
/// commas outside quoted fields (and, T499, outside the parentheses of a field that starts with `=`, a pasted
/// formula's arguments); otherwise every line is one field. Double-quoted fields may
/// contain separators and line breaks; doubled quotes stand for one. Unclosed or non-field
/// quotes stay literal. One line break at the very end is ignored.
pub fn parse_table(text: &str) -> Vec<Vec<String>> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let text = text.strip_suffix("\r\n").or_else(|| text.strip_suffix('\n')).unwrap_or(text);
    if text.is_empty() {
        return Vec::new();
    }
    let mut rows = parse_fields(text, table_delimiter(text));
    let width = rows.iter().map(Vec::len).max().unwrap_or(0);
    for r in &mut rows {
        r.resize(width, String::new());
    }
    rows
}

/// The depth of parentheses inside a field that starts with `=` (a pasted formula, T499), after `ch`: commas inside
/// its parentheses (function arguments) separate nothing. `None` outside formula fields.
fn formula_depth(depth: Option<i32>, field_start: bool, ch: char) -> Option<i32> {
    match (depth, ch) {
        (_, '=') if field_start => Some(0),
        (Some(d), '(') => Some(d + 1),
        (Some(d), ')') => Some((d - 1).max(0)),
        (d, _) => d,
    }
}

fn table_delimiter(text: &str) -> char {
    let mut chars = text.chars().peekable();
    let mut field_start = true;
    let mut comma = false;
    let mut depth: Option<i32> = None;
    while let Some(ch) = chars.next() {
        depth = formula_depth(depth, field_start, ch);
        match ch {
            ',' if depth.is_some_and(|d| d > 0) => field_start = false,
            '"' if field_start => {
                // Quotes after either candidate separator protect their contents, including
                // CSV fields after the first one that contain a tab.
                let _ = quoted_field(&mut chars);
                field_start = false;
            }
            '\t' => return '\t',
            ',' => {
                comma = true;
                field_start = true;
                depth = None;
            }
            '\r' | '\n' => {
                field_start = true;
                depth = None;
            }
            _ => field_start = false,
        }
    }
    if comma { ',' } else { '\t' }
}

/// Read a complete quoted field without consuming anything if its quote is literal/malformed.
fn quoted_field(chars: &mut Peekable<Chars<'_>>) -> Option<String> {
    let mut scan = chars.clone();
    let mut field = String::new();
    while let Some(ch) = scan.next() {
        if ch != '"' {
            field.push(ch);
        } else if scan.peek() == Some(&'"') {
            scan.next();
            field.push('"');
        } else {
            let mut after = scan.clone();
            let boundary = match after.next() {
                None | Some('\n' | '\t' | ',') => true,
                Some('\r') => after.next() == Some('\n'),
                Some(_) => false,
            };
            if boundary {
                *chars = scan;
                return Some(field);
            }
            return None;
        }
    }
    None
}

fn parse_fields(text: &str, delimiter: char) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row: Vec<String> = Vec::new();
    let mut field = String::new();
    let mut chars = text.chars().peekable();
    let mut field_start = true;
    let mut depth: Option<i32> = None;
    while let Some(ch) = chars.next() {
        depth = formula_depth(depth, field_start, ch);
        match ch {
            c if c == delimiter && depth.is_some_and(|d| d > 0) => {
                field.push(c);
                field_start = false;
            }
            '"' if field_start => {
                if let Some(value) = quoted_field(&mut chars) {
                    field.push_str(&value);
                } else {
                    field.push('"');
                }
                field_start = false;
            }
            '\r' if chars.peek() == Some(&'\n') => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                field_start = true;
                depth = None;
            }
            c if c == delimiter => {
                row.push(std::mem::take(&mut field));
                field_start = true;
                depth = None;
            }
            c => {
                field.push(c);
                field_start = false;
            }
        }
    }
    row.push(field);
    rows.push(row);
    rows
}

impl Project {
    /// Pastes text into a sheet with its top left cell at column position `col` and row `row`
    /// (both 0-based). Columns are added at the right end when the block is wider than the
    /// sheet; rows are added when it is longer. Numbers are stored as numbers and other text as
    /// text: a column that was empty before takes the type of what is pasted into it, a column
    /// with data keeps its type (text pasted into a number column becomes a missing value). A
    /// column that a formula keeps up to date is not changed. A cell whose text starts with `=` becomes a cell
    /// formula (T492; a spreadsheet formula, see [`Project::paste_cell_formulas`]); every other pasted cell loses
    /// the formula it had, as a cell typed over does.
    pub fn paste_text(
        &mut self,
        book: WindowId,
        sheet: usize,
        col: usize,
        row: usize,
        text: &str,
    ) -> Result<PasteReport, ProjectError> {
        self.paste_table(book, sheet, col, row, parse_table(text))
    }

    /// Edit > Paste Transpose (T86): pastes as [`Project::paste_text`] does, with the rows of the
    /// text as columns and its columns as rows. Short rows of the text give empty cells.
    pub fn paste_text_transposed(
        &mut self,
        book: WindowId,
        sheet: usize,
        col: usize,
        row: usize,
        text: &str,
    ) -> Result<PasteReport, ProjectError> {
        self.paste_table(book, sheet, col, row, transpose_table(parse_table(text)))
    }

    fn paste_table(
        &mut self,
        book: WindowId,
        sheet: usize,
        col: usize,
        row: usize,
        table: Vec<Vec<String>>,
    ) -> Result<PasteReport, ProjectError> {
        let mut report =
            PasteReport { rows: table.len(), columns: table.first().map_or(0, Vec::len), ..Default::default() };
        if table.is_empty() {
            return Ok(report);
        }
        let have = self
            .workbook(book)
            .ok_or(ProjectError::NoSuchWindow(book))?
            .sheets
            .get(sheet)
            .ok_or(ProjectError::NoSuchLayer(sheet))?
            .columns
            .len();
        // A paste beyond the last column starts at the first free one.
        let col = col.min(have);
        for _ in have..col + report.columns {
            self.add_column(book, sheet, Designation::Y, ColumnData::default())?;
            report.columns_added += 1;
        }
        let ws =
            self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?.sheets.get_mut(sheet).expect("checked");
        let block = row..row + table.len();
        let mut formulas = Vec::new();
        let mut pasted = Vec::new();
        for j in 0..report.columns {
            let column = &mut ws.columns[col + j];
            if column.is_locked() {
                report.locked_columns += 1;
                continue;
            }
            pasted.push(column.id);
            // T492: `=...` cells become cell formulas; they are pasted empty first.
            let cells: Vec<&str> = table
                .iter()
                .enumerate()
                .map(|(i, r)| match r[j].trim().strip_prefix('=').map(str::trim).filter(|f| !f.is_empty()) {
                    Some(f) => {
                        formulas.push((column.id, row + i, f.to_string(), r[j].clone()));
                        ""
                    }
                    None => r[j].as_str(),
                })
                .collect();
            report.not_numbers += paste_column(column, &block, &cells);
        }
        // A pasted cell is no longer linked (T211), or its source would overwrite it.
        ws.cells_written(&pasted, Some(block));
        if !formulas.is_empty() {
            report.formulas = self.paste_cell_formulas(formulas);
        }
        Ok(report)
    }
}

impl Project {
    /// Pastes a copy made inside Argos with its formulas (T492): the text as [`Project::paste_text`] does (or
    /// transposed), then each copied formula moved by the distance from its source to its target, as Fill Block
    /// moves them. Locked columns are left alone. A formula that names another sheet is not moved into another
    /// workbook, where that name would mean another sheet: its value stays. One undo step, one refresh.
    pub fn paste_copied(
        &mut self,
        book: WindowId,
        sheet: usize,
        col: usize,
        row: usize,
        copied: &CopiedFormulas,
        transposed: bool,
    ) -> Result<PasteReport, ProjectError> {
        let have = self
            .workbook(book)
            .ok_or(ProjectError::NoSuchWindow(book))?
            .sheets
            .get(sheet)
            .ok_or(ProjectError::NoSuchLayer(sheet))?
            .columns
            .len();
        let col = col.min(have);
        let mut report = if transposed {
            self.paste_text_transposed(book, sheet, col, row, &copied.text)?
        } else {
            self.paste_text(book, sheet, col, row, &copied.text)?
        };
        let other_book = book != copied.book;
        let wb = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let ws = wb.sheets.get(sheet).ok_or(ProjectError::NoSuchLayer(sheet))?;
        let own: Vec<String> = ws.columns.iter().map(|c| c.short_name.clone()).collect();
        // A column the paste's sheet lacks still counts for the rows of a reference to it (as written, it names no
        // cell of that sheet, but a column added later reads the row the copy moved to).
        let has = |n: &str| own.iter().any(|c| c == n) || copied.names.iter().any(|c| c == n);
        let order = |s: Option<&str>| match s {
            None => Some(own.clone()),
            Some(n) => wb
                .sheets
                .iter()
                .find(|x| x.name.eq_ignore_ascii_case(n))
                .map(|x| x.columns.iter().map(|c| c.short_name.clone()).collect()),
        };
        let mut moved = Vec::new();
        for (r, c, formula) in &copied.cells {
            // The text's line r and field c land at (row + r, col + c), or swapped when transposed.
            let (tr, tc) = if transposed { (row + c, col + r) } else { (row + r, col + c) };
            let Some(target) = ws.columns.get(tc) else { continue };
            if target.is_locked() || (other_book && names_a_sheet(formula)) {
                continue;
            }
            let (source_row, source_col) = (copied.first_row + r, copied.columns[*c]);
            let down = shift_rows(formula, tr as i64 - source_row as i64, &has);
            moved.push((target.id, tr, shift_columns(&down, tc as i64 - source_col as i64, &order)));
        }
        report.formulas += moved.len();
        for (column, at, formula) in moved {
            if let Some(ws) = self.sheet_of_mut(column) {
                ws.cell_formulas.push(CellFormula::new(column, at, formula));
            }
        }
        self.refresh_cell_formulas();
        Ok(report)
    }
}

/// Whether a formula names a sheet of its own workbook (`Sheet2!A1`). `!=` and the unary `!` are operators, and
/// `[Book]Sheet!A1` names its book (T632), so none of them does.
fn names_a_sheet(formula: &str) -> bool {
    let chars: Vec<char> = formula.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut quoted = false;
    for i in 0..chars.len() {
        if chars[i] == '"' {
            quoted = !quoted;
        }
        if quoted || chars[i] != '!' || chars.get(i + 1) == Some(&'=') {
            continue;
        }
        let mut start = i;
        while start > 0 && word(chars[start - 1]) {
            start -= 1;
        }
        if start < i && (start == 0 || chars[start - 1] != ']') {
            return true;
        }
    }
    false
}

/// Writes pasted texts into one column. Returns how many became missing values because they are
/// not numbers.
fn paste_column(column: &mut Column, block: &Range<usize>, cells: &[&str]) -> usize {
    let all_numbers = cells.iter().all(|c| is_missing(c) || parse_number(c).is_some());
    let entirely_blank = (0..column.len()).all(|r| column.is_blank_at(r));
    let date_like = column.format.is_date_time();
    let mut not_numbers = 0;
    // Decide the type of the column after the paste.
    // A Text & Numeric column keeps the text cells, so only a plain Numeric column turns to text.
    let become_text =
        matches!(column.data, ColumnData::Numeric(_)) && !all_numbers && !date_like && column.blank_outside(block);
    let become_numbers = !column.data.is_numeric() && all_numbers && entirely_blank;
    if become_text {
        let mut v: Vec<String> = vec![String::new(); column.len().max(block.end)];
        for (i, c) in cells.iter().enumerate() {
            v[block.start + i] = (*c).to_string();
        }
        column.data = ColumnData::text(v);
        column.trim_missing_tail();
        return 0;
    }
    if become_numbers {
        column.data = ColumnData::mixed_numbers(Vec::new());
    }
    match &mut column.data {
        ColumnData::Text(v) => {
            let v = Arc::make_mut(v);
            if v.len() < block.end {
                v.resize(block.end, String::new());
            }
            for (i, c) in cells.iter().enumerate() {
                v[block.start + i] = (*c).to_string();
            }
        }
        ColumnData::Numeric(_) | ColumnData::Mixed { .. } => {
            for (i, c) in cells.iter().enumerate() {
                // An empty field gives an empty cell, "--" a missing number (T825).
                if column.data.is_mixed() && c.trim().is_empty() {
                    column.set_empty_cell(block.start + i);
                } else if !column.set_cell_text(block.start + i, c) && !is_missing(c) {
                    not_numbers += 1;
                }
            }
        }
    }
    column.trim_missing_tail();
    not_numbers
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::history::Document;

    #[test]
    fn a_parameter_row_is_renamed_and_deleted_in_every_column() {
        // T310.
        let mut ws = Worksheet::new("Sheet1");
        for (i, n) in ["A", "B"].iter().enumerate() {
            let mut c = Column::new(crate::ColumnId(i as u64 + 1), *n, Designation::Y, ColumnData::numeric(vec![1.0]));
            c.params.insert("Dose".into(), format!("{i}0 mg"));
            c.params.insert("Run".into(), String::new());
            ws.columns.push(c);
        }
        assert!(ws.rename_parameter_row("Dose", "run").unwrap_err().contains("already"));
        assert!(ws.rename_parameter_row("Nope", "X").is_err());
        ws.rename_parameter_row("Dose", "Amount").unwrap();
        assert_eq!(ws.parameter_names(), ["Amount", "Run"]);
        assert_eq!(ws.columns[1].params["Amount"], "10 mg", "the values move with the row");
        assert!(ws.remove_parameter_row("Run"));
        assert!(!ws.remove_parameter_row("Run"));
        assert_eq!(ws.parameter_names(), ["Amount"]);
    }

    #[test]
    fn a_new_parameter_row_reaches_every_column_and_names_are_unique() {
        // T309.
        let mut ws = Worksheet::new("Sheet1");
        for (i, n) in ["A", "B"].iter().enumerate() {
            ws.columns.push(Column::new(
                crate::ColumnId(i as u64 + 1),
                *n,
                Designation::Y,
                ColumnData::numeric(vec![1.0]),
            ));
        }
        assert!(ws.add_parameter_row(" Dose ").is_ok());
        assert_eq!(ws.parameter_names(), ["Dose"]);
        assert!(ws.columns.iter().all(|c| c.params.get("Dose").is_some_and(String::is_empty)));
        assert!(ws.add_parameter_row("dose").unwrap_err().contains("already"));
        assert!(ws.add_parameter_row("  ").is_err());
        assert!(Worksheet::new("Empty").add_parameter_row("X").is_err());
    }

    fn book_with(columns: Vec<ColumnData>) -> (Project, WindowId) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        for d in columns {
            p.add_column(b, 0, Designation::Y, d).unwrap();
        }
        (p, b)
    }

    fn numbers(p: &Project, b: WindowId, col: usize) -> Vec<f64> {
        p.workbook(b).unwrap().sheets[0].columns[col].numeric().unwrap().to_vec()
    }

    #[test]
    fn copy_writes_displayed_text_or_every_digit_and_marks_missing_numbers() {
        let (mut p, b) = book_with(vec![
            ColumnData::numeric(vec![0.1 + 0.2, f64::NAN, 2.0]),
            ColumnData::text(vec!["a b".into(), "x\ty".into()]),
        ]);
        p.workbook_mut(b).unwrap().sheets[0].columns[0].format = crate::format::NumberFormat::Decimal(2);
        let ws = &p.workbook(b).unwrap().sheets[0];
        let shown = ws.copy_text(&[0, 1], 0..3, CopyOptions::default());
        assert_eq!(shown, "0.30\ta b\n--\t\"x\ty\"\n2.00\t\n");
        let full = ws.copy_text(&[0], 0..3, CopyOptions { full_precision: true, ..Default::default() });
        assert_eq!(full, "0.30000000000000004\n--\n2\n", "a whole number has no useless .0");
    }

    #[test]
    fn the_copy_variants_write_what_origin_puts_on_the_clipboard() {
        // Origin 2016, columns B (Bee, mA, note; 10 20 30) and C (Double, F(x) col(B)*2; 20 40 60)
        // selected (re-workspace/scratch/t88, local only).
        let (mut p, b) =
            book_with(vec![ColumnData::numeric(vec![10.0, 20.0, 30.0]), ColumnData::numeric(vec![20.0, 40.0, 60.0])]);
        {
            let ws = &mut p.workbook_mut(b).unwrap().sheets[0];
            ws.columns[0].long_name = "Bee".into();
            ws.columns[0].units = "mA".into();
            ws.columns[0].comments = "note".into();
            ws.columns[1].long_name = "Double".into();
            ws.columns[1].formula = Some("col(B)*2".into());
        }
        let ws = &p.workbook(b).unwrap().sheets[0];
        let copy = |part| ws.copy_external_text(&[0, 1], 0..3, CopyOptions { part, ..Default::default() });
        assert_eq!(copy(CopyPart::Formula), "\tcol(B)*2");
        assert_eq!(copy(CopyPart::LabelRows), "Bee\tDouble\r\nmA\t\r\nnote\t\r\n\tcol(B)*2");
        assert_eq!(copy(CopyPart::FormulaAndLabels), "\tcol(B)*2\r\nBee\tDouble\r\nmA\t\r\nnote\t");
        assert_eq!(copy(CopyPart::All), "\tcol(B)*2\r\nBee\tDouble\r\nmA\t\r\nnote\t\r\n10\t20\r\n20\t40\r\n30\t60");
        // Copy including label rows (Ctrl+Shift+C), unchanged: the label rows, F(x)= and the values.
        let with = ws.copy_external_text(&[0, 1], 0..3, CopyOptions { label_rows: true, ..Default::default() });
        assert_eq!(with, "Bee\tDouble\r\nmA\t\r\nnote\t\r\n\tcol(B)*2\r\n10\t20\r\n20\t40\r\n30\t60");
    }

    #[test]
    fn copy_can_add_the_label_rows() {
        let (mut p, b) = book_with(vec![ColumnData::numeric(vec![1.0]), ColumnData::numeric(vec![2.0])]);
        {
            let ws = &mut p.workbook_mut(b).unwrap().sheets[0];
            ws.columns[0].long_name = "Potential".into();
            ws.columns[0].units = "V".into();
            ws.columns[1].params.insert("Scan rate".into(), "0.1".into());
        }
        let ws = &p.workbook(b).unwrap().sheets[0];
        let text = ws.copy_text(&[0, 1], 0..1, CopyOptions { label_rows: true, ..Default::default() });
        assert_eq!(text, "Potential\t\nV\t\n\t\n\t\n\t0.1\n1\t2\n");
    }

    #[test]
    fn clear_empties_cells_trims_the_tail_and_spares_formula_columns() {
        let (mut p, b) = book_with(vec![
            ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0]),
            ColumnData::text(vec!["a".into(), "b".into(), "c".into()]),
            ColumnData::numeric(vec![5.0, 6.0]),
        ]);
        {
            let c = &mut p.workbook_mut(b).unwrap().sheets[0].columns[2];
            c.formula = Some("1+1".into());
            c.recalc = crate::column::RecalcMode::Auto;
        }
        let ws = &mut p.workbook_mut(b).unwrap().sheets[0];
        let locked = ws.clear_cells(&[0, 1, 2], 1..3);
        assert_eq!(locked, 1);
        let a = ws.columns[0].numeric().unwrap();
        assert_eq!(a.len(), 4);
        assert!(a[1].is_nan() && a[2].is_nan());
        assert_eq!(a[3], 4.0);
        assert_eq!(ws.columns[1].text().unwrap(), &["a".to_string()], "the empty tail of a text column is dropped");
        assert_eq!(ws.columns[2].numeric().unwrap(), &[5.0, 6.0]);
        // Clearing the last values shortens the column.
        ws.clear_cells(&[0], 3..4);
        assert_eq!(ws.columns[0].len(), 1);
    }

    #[test]
    fn a_pasted_formula_keeps_the_commas_of_its_arguments() {
        // T499: commas inside the parentheses of a field that starts with = separate nothing.
        assert_eq!(parse_table("=IF(A1>1, 2, 3)"), vec![vec!["=IF(A1>1, 2, 3)"]]);
        assert_eq!(parse_table("=SUM(A1,B1),3\n4,5"), vec![vec!["=SUM(A1,B1)", "3"], vec!["4", "5"]]);
        assert_eq!(parse_table("1,(2,3)"), vec![vec!["1", "(2", "3)"]], "plain CSV splits as before");
    }

    #[test]
    fn paste_splits_on_tabs_then_commas_and_reads_quotes() {
        assert_eq!(parse_table("1\t2\n3\t4\n"), vec![vec!["1", "2"], vec!["3", "4"]]);
        assert_eq!(parse_table("1,2\r\n3,4"), vec![vec!["1", "2"], vec!["3", "4"]]);
        assert_eq!(parse_table("a b\nc"), vec![vec!["a b"], vec!["c"]]);
        assert_eq!(parse_table("\"x, y\",2\n\"say \"\"hi\"\"\",3"), vec![vec!["x, y", "2"], vec!["say \"hi\"", "3"]]);
        assert_eq!(parse_table("1\t\n\t2"), vec![vec!["1", ""], vec!["", "2"]]);
        assert!(parse_table("").is_empty());
        assert!(parse_table("\n").is_empty());
    }

    #[test]
    fn copy_and_paste_preserve_text_separators_quotes_and_line_breaks() {
        let values = ["alpha,beta", "x\ty", "line one\nline two", "CR\r\nLF", "say \"hi\"", "\"", "µ,λ"];
        let (mut p, b) = book_with(vec![ColumnData::text(values.iter().map(|s| (*s).into()).collect())]);
        let copied = p.workbook(b).unwrap().sheets[0].copy_text(&[0], 0..values.len(), CopyOptions::default());
        assert_eq!(parse_table(&copied), values.map(|s| vec![s.to_string()]));
        p.paste_text(b, 0, 1, 0, &copied).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[0];
        assert_eq!(ws.columns.len(), 2, "a comma within a cell must not add a column");
        for (row, value) in values.iter().enumerate() {
            assert_eq!(ws.columns[1].cell_text(row), *value);
        }
    }

    #[test]
    fn paste_detects_delimiters_outside_quoted_fields_and_preserves_literal_quotes() {
        assert_eq!(parse_table("1,\"x\ty\"\r\n2,\"a,b\""), vec![vec!["1", "x\ty"], vec!["2", "a,b"]]);
        assert_eq!(parse_table("\"x\ty\",2\r\n\"a,b\",3"), vec![vec!["x\ty", "2"], vec!["a,b", "3"]]);
        assert_eq!(parse_table("\"a,b\"\t2\n\"x\ty\"\t3"), vec![vec!["a,b", "2"], vec!["x\ty", "3"]]);
        assert_eq!(parse_table("\"a,b\""), vec![vec!["a,b"]]);
        assert_eq!(parse_table("\"say \"\"hi\"\"\""), vec![vec!["say \"hi\""]]);
        assert_eq!(parse_table("\"unfinished"), vec![vec!["\"unfinished"]]);
        assert_eq!(parse_table("inch\"\t\"unfinished"), vec![vec!["inch\"", "\"unfinished"]]);
    }

    #[test]
    fn copied_label_rows_preserve_their_text_as_fields() {
        let (mut p, b) = book_with(vec![ColumnData::numeric(vec![1.0])]);
        let c = &mut p.workbook_mut(b).unwrap().sheets[0].columns[0];
        c.long_name = "Current, corrected".into();
        c.units = "mA\tcm-2".into();
        c.comments = "run 1\nrun 2".into();
        c.params.insert("Sample".into(), "\"A\"".into());
        let text = p.workbook(b).unwrap().sheets[0].copy_text(
            &[0],
            0..1,
            CopyOptions { label_rows: true, ..Default::default() },
        );
        assert_eq!(
            parse_table(&text),
            vec![
                vec!["Current, corrected"],
                vec!["mA\tcm-2"],
                vec!["run 1\nrun 2"],
                vec![""],
                vec!["\"A\""],
                vec!["1"]
            ]
        );
    }

    #[test]
    fn paste_into_empty_columns_takes_numbers_as_numbers_and_text_as_text() {
        let (mut p, b) = book_with(vec![ColumnData::default(), ColumnData::default()]);
        let r = p.paste_text(b, 0, 0, 0, "1.5\talpha\n2.5\tbeta\n").unwrap();
        assert_eq!((r.rows, r.columns, r.columns_added), (2, 2, 0));
        assert_eq!(numbers(&p, b, 0), vec![1.5, 2.5]);
        let ws = &p.workbook(b).unwrap().sheets[0];
        // A new column is Text & Numeric (Origin's default), so the words stay as text cells.
        assert_eq!((ws.columns[1].cell_text(0), ws.columns[1].cell_text(1)), ("alpha".into(), "beta".into()));
        assert!(ws.columns[1].data.is_numeric());
    }

    #[test]
    fn text_pasted_into_a_text_and_numeric_column_is_kept_and_copied_back() {
        let (mut p, b) = book_with(vec![ColumnData::mixed_numbers(vec![1.0, 2.0, 3.0, 4.0])]);
        let r = p.paste_text(b, 0, 0, 0, "10\n<LOD\n30").unwrap();
        assert_eq!(r.not_numbers, 0);
        let a = numbers(&p, b, 0);
        assert_eq!(a[0], 10.0);
        assert!(a[1].is_nan(), "numeric views see the text as missing");
        assert_eq!(a[3], 4.0);
        let ws = &p.workbook(b).unwrap().sheets[0];
        assert_eq!(ws.columns[0].cell_text(1), "<LOD");
        assert_eq!(ws.copy_text(&[0], 0..4, CopyOptions::default()), "10\n<LOD\n30\n4\n");
        // clearing removes the text
        let mut ws = ws.clone();
        ws.clear_cells(&[0], 1..2);
        assert_eq!(ws.columns[0].cell_text(1), "--");
        assert!(ws.columns[0].is_blank_at(1));
    }

    #[test]
    fn paste_grows_the_sheet_in_rows_and_columns() {
        let (mut p, b) = book_with(vec![ColumnData::numeric(vec![1.0, 2.0])]);
        let r = p.paste_text(b, 0, 0, 1, "9\t8\t7\n6\t5\t4\n3\t2\t1").unwrap();
        assert_eq!(r.columns_added, 2);
        let ws = &p.workbook(b).unwrap().sheets[0];
        assert_eq!(ws.columns.len(), 3);
        assert_eq!(ws.columns[2].short_name, "C");
        assert_eq!(numbers(&p, b, 0), vec![1.0, 9.0, 6.0, 3.0]);
        let c = numbers(&p, b, 2);
        assert!(c[0].is_nan());
        assert_eq!(&c[1..], &[7.0, 4.0, 1.0]);
        assert_eq!(p.workbook(b).unwrap().sheets[0].row_count(), 4);
    }

    #[test]
    fn text_pasted_into_a_column_with_numbers_becomes_a_missing_value_and_is_counted() {
        let (mut p, b) = book_with(vec![ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])]);
        let r = p.paste_text(b, 0, 0, 0, "10\nabc\n30").unwrap();
        assert_eq!(r.not_numbers, 1);
        let a = numbers(&p, b, 0);
        assert_eq!(a[0], 10.0);
        assert!(a[1].is_nan());
        assert_eq!(a[2], 30.0);
    }

    #[test]
    fn a_number_column_filled_only_by_the_paste_becomes_text_when_the_paste_has_words() {
        let (mut p, b) = book_with(vec![ColumnData::numeric(vec![1.0, 2.0])]);
        let r = p.paste_text(b, 0, 0, 0, "x\ny\nz").unwrap();
        assert_eq!(r.not_numbers, 0);
        assert_eq!(p.workbook(b).unwrap().sheets[0].columns[0].text().unwrap().len(), 3);
    }

    #[test]
    fn a_formula_column_is_not_pasted_over() {
        let (mut p, b) = book_with(vec![ColumnData::numeric(vec![1.0]), ColumnData::numeric(vec![2.0])]);
        {
            let c = &mut p.workbook_mut(b).unwrap().sheets[0].columns[0];
            c.formula = Some("col(B)".into());
            c.recalc = crate::column::RecalcMode::Manual;
        }
        let r = p.paste_text(b, 0, 0, 0, "7\t8").unwrap();
        assert_eq!(r.locked_columns, 1);
        assert_eq!(numbers(&p, b, 0), vec![1.0]);
        assert_eq!(numbers(&p, b, 1), vec![8.0]);
    }

    #[test]
    fn copy_then_paste_gives_the_same_numbers_and_each_step_undoes_in_one_go() {
        let (p, b) = book_with(vec![
            ColumnData::numeric(vec![0.1 + 0.2, 1.0 / 3.0, f64::NAN, 4.0]),
            ColumnData::text(vec!["u".into(), "v".into(), String::new(), "w".into()]),
        ]);
        let mut doc = Document::new(p);
        let text = doc.project().workbook(b).unwrap().sheets[0].copy_text(
            &[0, 1],
            0..4,
            CopyOptions { full_precision: true, ..Default::default() },
        );
        doc.apply("Add sheet columns", |p| {
            p.add_column(b, 0, Designation::Y, ColumnData::numeric(Vec::new())).unwrap();
            p.add_column(b, 0, Designation::Y, ColumnData::text(Vec::new())).unwrap();
        });
        doc.apply("Paste", |p| p.paste_text(b, 0, 2, 0, &text).unwrap());
        let ws = &doc.project().workbook(b).unwrap().sheets[0];
        assert_eq!(ws.columns[2].numeric().unwrap()[..2], ws.columns[0].numeric().unwrap()[..2]);
        assert_eq!(ws.columns[3].text().unwrap(), ws.columns[1].text().unwrap());
        assert_eq!(doc.undo().as_deref(), Some("Paste"));
        assert!(doc.project().workbook(b).unwrap().sheets[0].columns[2].is_empty());
        assert_eq!(doc.redo().as_deref(), Some("Paste"));
        doc.apply("Clear", |p| p.workbook_mut(b).unwrap().sheets[0].clear_cells(&[2, 3], 0..4));
        assert!(doc.project().workbook(b).unwrap().sheets[0].columns[2].is_empty());
        doc.undo();
        assert_eq!(doc.project().workbook(b).unwrap().sheets[0].columns[2].len(), 4);
    }

    #[test]
    fn an_empty_cell_of_a_text_and_numeric_column_is_copied_blank_and_pasted_empty() {
        // T825. The sheet shows the second cell blank and the third as "--".
        let source = || {
            let texts = [(1, String::new())].into_iter().collect();
            ColumnData::mixed_with_blanks(vec![1.0, f64::NAN, f64::NAN, 4.0], texts)
        };
        let (p, b) = book_with(vec![source()]);
        let ws = &p.workbook(b).unwrap().sheets[0];
        let full = CopyOptions { full_precision: true, ..Default::default() };
        // In the lossless form an empty cell of a single column is a quoted empty field, so that pasting it
        // is not lost.
        for (options, internal) in [(CopyOptions::default(), "1\n\n--\n4\n"), (full, "1\n\"\"\n--\n4\n")] {
            assert_eq!(ws.copy_text(&[0], 0..4, options), internal, "{options:?}");
            assert_eq!(ws.copy_external_text(&[0], 0..4, options), "1\r\n\r\n--\r\n4", "{options:?}");
        }
        // The empty cell alone.
        assert_eq!(ws.copy_text(&[0], 1..2, full), "\"\"\n");
        let text = ws.copy_text(&[0], 0..4, full);
        // Into a new column, and over one that holds numbers.
        for target in [ColumnData::default(), ColumnData::mixed_numbers(vec![9.0; 4])] {
            let (mut p, b) = book_with(vec![target]);
            p.paste_text(b, 0, 0, 0, &text).unwrap();
            let c = &p.workbook(b).unwrap().sheets[0].columns[0];
            assert_eq!([0, 1, 2, 3].map(|r| c.cell_text(r)), ["1", "", "--", "4"]);
            assert!(c.numeric().unwrap()[1].is_nan() && c.numeric().unwrap()[2].is_nan());
        }
    }
}

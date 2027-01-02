//! Worksheet > Append Worksheet (T846): several sheets of the project become one new sheet, side by
//! side (By Column: the columns are copied after each other) or one below the other (By Row: each
//! sheet's block of rows goes under the one before). The sources are only read; one undo step takes
//! the new sheet away.
//!
//! Follows OriginLab's published help for Append Worksheet (not measured). Argos's own choices are
//! marked where they are made: the match key, the labels taken from the first sheet, the notes.

use crate::analysis::AnalysisError;
use crate::column::{Column, Designation, default_short_name};
use crate::format::Meaning;
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;
use crate::reshape::{Cell, cells, data_of};
use std::collections::{BTreeSet, HashMap};

/// The most rows and columns the result may have; a larger result is refused.
pub const MAX_ROWS: usize = 5_000_000;
pub const MAX_COLUMNS: usize = 10_000;

/// Append by: the sheets side by side, or one below the other.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AppendBy {
    Column,
    Row,
}

/// What names each sheet in the result. `None` adds nothing.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum AppendIdentifier {
    None,
    /// `[Book1]Sheet1`.
    Range,
    /// The book's name, `Book1`.
    Book,
    /// The sheet's name, `Sheet1`.
    Sheet,
    /// Start, start + increment, ... one value per sheet in the list.
    Index,
    /// The sheet's long name, or its name when the long name is empty.
    Label,
}

/// The options of one Append Worksheet.
#[derive(Clone, Debug, PartialEq)]
pub struct AppendSpec {
    /// The sheets in the order of the result: (book, sheet index). A sheet may stand twice.
    pub sheets: Vec<(WindowId, usize)>,
    pub by: AppendBy,
    /// By Row only: each column's data goes right after the end of the same column of the sheet
    /// before, with no gaps and no identifier.
    pub end_of_column: bool,
    /// By Row only: columns with the same long name (else the same short name), upper and lower
    /// case alike, go together. Argos's choice: a column of the same name twice in one sheet is
    /// matched in order.
    pub match_names: bool,
    /// Only the columns that all sheets have, by name (a name twice in a sheet counts in order).
    pub common_only: bool,
    pub identifier: AppendIdentifier,
    /// Start and increment for [`AppendIdentifier::Index`]; not read for the other identifiers.
    pub index: (f64, f64),
    /// By Row: the identifier column goes first, not last.
    pub identifier_first: bool,
}

impl AppendSpec {
    /// The window's starting options: by column, the sheet name as identifier, index 1:1.
    pub fn new(sheets: Vec<(WindowId, usize)>) -> Self {
        AppendSpec {
            sheets,
            by: AppendBy::Column,
            end_of_column: false,
            match_names: false,
            common_only: false,
            identifier: AppendIdentifier::Sheet,
            index: (1.0, 1.0),
            identifier_first: false,
        }
    }
}

/// Reads an index written `start:increment`, for example `0:0.5`. The same refusal text in the
/// window, the command line and MCP. Only read when the identifier is Index.
pub fn parse_index(text: &str) -> Result<(f64, f64), AnalysisError> {
    let bad =
        || AnalysisError::BadOption("The index must be two numbers as start:increment, for example 0:0.5.".into());
    let (a, b) = text.trim().split_once(':').ok_or_else(bad)?;
    let start: f64 = a.trim().parse().map_err(|_| bad())?;
    let step: f64 = b.trim().parse().map_err(|_| bad())?;
    if !start.is_finite() || !step.is_finite() {
        return Err(bad());
    }
    Ok((start, step))
}

/// A column's match key: its long name, else its short name, in lower case; with the number of
/// the column of that key before it in the same sheet, so a name twice is matched in order.
type Key = (String, usize);

/// One sheet of the list, with the columns that take part.
struct Part {
    sheet_name: String,
    /// The selected columns, each with its key, in sheet order.
    columns: Vec<(Key, Column)>,
    /// The rows the sheet's block takes when appended by row: its longest used column.
    rows: usize,
    /// What the identifier says about this sheet (`None` for no identifier).
    id: Option<Cell>,
}

fn keyed(columns: &[Column]) -> Vec<(Key, Column)> {
    let mut seen: HashMap<String, usize> = HashMap::new();
    columns
        .iter()
        .map(|c| {
            let name = if c.long_name.is_empty() { &c.short_name } else { &c.long_name };
            let name = name.to_lowercase();
            let n = seen.entry(name.clone()).or_insert(0);
            let occurrence = *n;
            *n += 1;
            ((name, occurrence), c.clone())
        })
        .collect()
}

/// The rows a column really has: up to its last cell that holds something. An imported sheet pads
/// its short columns with missing cells; those are not rows of the column. Missing cells in the
/// middle are kept.
fn used_len(c: &Column) -> usize {
    cells(c).iter().rposition(|x| !matches!(x, Cell::Empty)).map_or(0, |i| i + 1)
}

fn cell_text(c: &Cell) -> String {
    match c {
        Cell::Num(x) => x.to_string(),
        Cell::Text(t) => t.clone(),
        Cell::Empty => String::new(),
    }
}

fn meaning_words(m: Meaning) -> &'static str {
    match m {
        Meaning::Number => "plain numbers",
        Meaning::Date => "dates",
        Meaning::DateTime => "dates and times",
        Meaning::Time { elapsed: false } => "times of day",
        Meaning::Time { elapsed: true } => "elapsed times",
        Meaning::Month => "months",
        Meaning::Weekday => "weekdays",
    }
}

fn refuse<T>(text: impl Into<String>) -> Result<T, AnalysisError> {
    Err(AnalysisError::BadOption(text.into()))
}

impl Project {
    /// A sheet named in a command: `Sheet1` in the book `default_book`, or `[Book2]Sheet1` in
    /// another book. A sheet of the default book whose whole name is the text comes first: a name
    /// may begin with a bracket. Returns the book and the sheet's index.
    pub fn sheet_ref(&self, default_book: WindowId, text: &str) -> Result<(WindowId, usize), AnalysisError> {
        let text = text.trim();
        let find = |book: WindowId, name: &str| -> Result<Option<(WindowId, usize)>, AnalysisError> {
            let b = self.workbook(book).ok_or(AnalysisError::NoSuchSheet)?;
            Ok(b.sheets.iter().position(|s| s.name.eq_ignore_ascii_case(name)).map(|i| (book, i)))
        };
        if let Some(found) = find(default_book, text)? {
            return Ok(found);
        }
        let Some((book, name)) = text.strip_prefix('[').and_then(|r| r.split_once(']')) else {
            return refuse(format!("there is no sheet named {text}"));
        };
        let Some(id) = self.workbooks().find(|w| w.name.eq_ignore_ascii_case(book)).map(|w| w.id) else {
            return refuse(format!("there is no book named {book}"));
        };
        find(id, name)?.ok_or_else(|| AnalysisError::BadOption(format!("there is no sheet named {name}")))
    }

    /// The sheets named in one value of a command line, in order: one sheet, or several with commas
    /// between them. A sheet's name may hold a comma, so the whole value is tried first; then the
    /// commas are taken as separators or as part of a name in the one way that names only sheets
    /// that exist. With two such ways nothing is guessed.
    pub fn sheet_list(&self, default_book: WindowId, value: &str) -> Result<Vec<(WindowId, usize)>, AnalysisError> {
        if let Ok(found) = self.sheet_ref(default_book, value) {
            return Ok(vec![found]);
        }
        // Byte ranges of the pieces between the commas.
        let mut pieces = Vec::new();
        let mut from = 0;
        for piece in value.split(',') {
            pieces.push((from, from + piece.len()));
            from += piece.len() + 1;
        }
        let n = pieces.len();
        // For the pieces from k on: in how many ways they can be read, and the end of the first name of one way.
        let mut ways = vec![0u32; n + 1];
        let mut next = vec![(n, None); n + 1];
        ways[n] = 1;
        for k in (0..n).rev() {
            let empty = value[pieces[k].0..pieces[k].1].trim().is_empty();
            if empty {
                ways[k] = ways[k + 1];
                next[k] = (k + 1, None);
            }
            for end in k..n {
                if ways[end + 1] > 0
                    && let Ok(found) = self.sheet_ref(default_book, &value[pieces[k].0..pieces[end].1])
                {
                    ways[k] = ways[k].saturating_add(ways[end + 1]);
                    next[k] = (end + 1, Some(found));
                }
            }
        }
        match ways[0] {
            0 => {
                // Blame the piece at which every reading from the front ends.
                let mut reached = vec![false; n + 1];
                reached[0] = true;
                for k in 0..n {
                    let (from, to) = pieces[k];
                    if reached[k] && value[from..to].trim().is_empty() {
                        reached[k + 1] = true;
                    }
                    for end in k..n {
                        if reached[k] && self.sheet_ref(default_book, &value[from..pieces[end].1]).is_ok() {
                            reached[end + 1] = true;
                        }
                    }
                }
                let (from, to) = pieces[reached[..n].iter().rposition(|r| *r).unwrap_or(0)];
                self.sheet_ref(default_book, &value[from..to])?;
                refuse(format!("there is no sheet named {}", value.trim()))
            }
            1 => {
                let mut out = Vec::new();
                let mut k = 0;
                while k < n {
                    let (after, found) = next[k];
                    out.extend(found);
                    k = after;
                }
                Ok(out)
            }
            _ => refuse(format!(
                "'{}' can be read in more than one way, because a sheet name holds a comma; name each sheet by itself.",
                value.trim()
            )),
        }
    }

    /// Worksheet > Append Worksheet. Returns the new sheet's index (in the book of the first sheet
    /// of the list) and the notes for the window's status line and the command's output.
    pub fn append_sheets(&mut self, spec: &AppendSpec) -> Result<(usize, Vec<String>), AnalysisError> {
        if spec.sheets.len() < 2 {
            return refuse("Append needs at least two sheets.");
        }
        if spec.end_of_column {
            if spec.by == AppendBy::Column {
                return refuse("End of each column works only By Row.");
            }
            if spec.identifier != AppendIdentifier::None {
                return refuse("End of each column allows no identifier; choose Identifier None.");
            }
            if spec.common_only {
                return refuse("End of each column cannot be combined with Common columns only.");
            }
        }
        let mut notes = Vec::new();
        let mut parts = Vec::with_capacity(spec.sheets.len());
        for (k, &(book, sheet)) in spec.sheets.iter().enumerate() {
            let b = self.workbook(book).ok_or(AnalysisError::NoSuchSheet)?;
            let ws = b.sheets.get(sheet).ok_or(AnalysisError::NoSuchSheet)?;
            if ws.columns.is_empty() {
                return refuse(format!("Sheet {} has no columns.", ws.name));
            }
            let label = if ws.long_name.is_empty() { ws.name.clone() } else { ws.long_name.clone() };
            let id = match spec.identifier {
                AppendIdentifier::None => None,
                AppendIdentifier::Range => Some(Cell::Text(format!("[{}]{}", b.name, ws.name))),
                AppendIdentifier::Book => Some(Cell::Text(b.name.clone())),
                AppendIdentifier::Sheet => Some(Cell::Text(ws.name.clone())),
                AppendIdentifier::Label => Some(Cell::Text(label)),
                AppendIdentifier::Index => Some(Cell::Num(spec.index.0 + k as f64 * spec.index.1)),
            };
            parts.push(Part { sheet_name: ws.name.clone(), columns: keyed(&ws.columns), rows: 0, id });
        }

        // Common columns only: the keys (name and occurrence) that every sheet has.
        if spec.common_only {
            let common: BTreeSet<Key> = parts[0]
                .columns
                .iter()
                .map(|(k, _)| k.clone())
                .filter(|k| parts.iter().all(|p| p.columns.iter().any(|(q, _)| q == k)))
                .collect();
            for p in &mut parts {
                p.columns.retain(|(k, _)| common.contains(k));
            }
            if parts.iter().any(|p| p.columns.is_empty()) {
                return refuse("No column is common to all sheets.");
            }
        }
        for p in &mut parts {
            p.rows = p.columns.iter().map(|(_, c)| used_len(c)).max().unwrap_or(0);
        }
        let book0 = spec.sheets[0].0;
        let id_columns = usize::from(spec.identifier != AppendIdentifier::None && !spec.end_of_column);

        if spec.by == AppendBy::Column {
            if spec.match_names && !spec.common_only {
                notes.push("Match columns by name has no effect By Column: the columns are copied, not merged.".into());
            }
            let total_cols: usize = parts.iter().map(|p| p.columns.len()).sum();
            let rows = parts.iter().map(|p| p.rows).max().unwrap_or(0);
            if rows == 0 {
                return refuse("The sheets have no rows to append.");
            }
            check_size(rows, total_cols)?;
            let mut out = Vec::with_capacity(total_cols);
            for p in &parts {
                for (_, c) in &p.columns {
                    let mut n = Column::new(
                        ColumnId(self.fresh_id()),
                        default_short_name(out.len()),
                        c.designation,
                        c.data.clone(),
                    )
                    .with_labels(&c.long_name, &c.units, &c.comments);
                    n.format = c.format;
                    n.params = c.params.clone();
                    n.mask = c.mask.clone();
                    n.mask_disabled = c.mask_disabled;
                    n.categorical = c.categorical;
                    n.data_range = c.data_range;
                    n.sampling = c.sampling.clone();
                    if let Some(id) = &p.id {
                        n.params.insert("Source".into(), cell_text(id));
                    }
                    out.push(n);
                }
            }
            return Ok((self.push_sheet(book0, "Append", out), notes));
        }

        // By Row. The columns are grouped by their key (with common columns, or matched by name),
        // else by position.
        let mut groups: Vec<Vec<Option<usize>>> = Vec::new();
        if spec.match_names || spec.common_only {
            let mut index: HashMap<Key, usize> = HashMap::new();
            for (pi, p) in parts.iter().enumerate() {
                for (ci, (k, _)) in p.columns.iter().enumerate() {
                    let g = *index.entry(k.clone()).or_insert_with(|| {
                        groups.push(vec![None; parts.len()]);
                        groups.len() - 1
                    });
                    groups[g][pi] = Some(ci);
                }
            }
        } else {
            let width = parts.iter().map(|p| p.columns.len()).max().unwrap_or(0);
            for j in 0..width {
                groups.push(parts.iter().map(|p| (j < p.columns.len()).then_some(j)).collect());
            }
        }

        // Where each sheet's block starts; the total number of rows.
        let mut starts = Vec::with_capacity(parts.len());
        let mut total_rows = 0;
        for p in &parts {
            starts.push(total_rows);
            total_rows += p.rows;
        }
        let rows = if spec.end_of_column {
            groups
                .iter()
                .map(|g| {
                    g.iter()
                        .enumerate()
                        .filter_map(|(pi, s)| s.map(|ci| used_len(&parts[pi].columns[ci].1)))
                        .sum::<usize>()
                })
                .max()
                .unwrap_or(0)
        } else {
            total_rows
        };
        if rows == 0 {
            return refuse("The sheets have no rows to append.");
        }
        check_size(rows, groups.len() + id_columns)?;

        let mut out: Vec<Column> = Vec::with_capacity(groups.len() + id_columns);
        for g in &groups {
            let first_pi = g.iter().position(Option::is_some).expect("every group has a column");
            let first = &parts[first_pi].columns[g[first_pi].expect("checked")].1;
            let mut values: Vec<Cell> = if spec.end_of_column { Vec::new() } else { vec![Cell::Empty; total_rows] };
            let mut mask = BTreeSet::new();
            for (pi, slot) in g.iter().enumerate() {
                let Some(ci) = *slot else { continue };
                let (_, c) = &parts[pi].columns[ci];
                let sheet = &parts[pi].sheet_name;
                // Only numbers can change their look; the first column may hold text or nothing.
                let has_numbers = c.numeric().is_some_and(|v| v.iter().any(|x| !x.is_nan()));
                if has_numbers && c.format.meaning() != first.format.meaning() {
                    notes.push(format!(
                        "{}, column {}, holds {}; the result takes the format of sheet {} ({}), and the numbers of the column are kept as they are.",
                        sheet,
                        c.short_name,
                        meaning_words(c.format.meaning()),
                        parts[first_pi].sheet_name,
                        meaning_words(first.format.meaning()),
                    ));
                }
                if c.data_range.is_some() || c.sampling.is_some() {
                    notes.push(format!(
                        "{}, column {}, has a data range or a sampling interval; the result has none.",
                        sheet, c.short_name
                    ));
                }
                let len = used_len(c);
                let base = if spec.end_of_column { values.len() } else { starts[pi] };
                for r in c.mask.iter().filter(|r| **r < len) {
                    mask.insert(base + r);
                }
                let vals: Vec<Cell> = cells(c).into_iter().take(len).collect();
                if spec.end_of_column {
                    values.extend(vals);
                } else {
                    for (r, v) in vals.into_iter().enumerate() {
                        values[base + r] = v;
                    }
                }
            }
            let mut n = Column::new(ColumnId(self.fresh_id()), String::new(), first.designation, data_of(&values))
                .with_labels(&first.long_name, &first.units, &first.comments);
            n.format = first.format;
            n.params = first.params.clone();
            n.mask = mask;
            n.mask_disabled = first.mask_disabled;
            n.categorical = first.categorical;
            out.push(n);
        }

        if id_columns == 1 {
            let mut values = Vec::with_capacity(total_rows);
            for p in &parts {
                let id = p.id.clone().unwrap_or(Cell::Empty);
                values.extend(std::iter::repeat_n(id, p.rows));
            }
            // A label column, not an X column: the first data column keeps its own designation.
            let source = Column::new(ColumnId(self.fresh_id()), String::new(), Designation::Label, data_of(&values))
                .with_labels("Source", "", "");
            if spec.identifier_first {
                out.insert(0, source);
            } else {
                out.push(source);
            }
        }
        for (i, c) in out.iter_mut().enumerate() {
            c.short_name = default_short_name(i);
        }
        Ok((self.push_sheet(book0, "Append", out), notes))
    }
}

fn check_size(rows: usize, columns: usize) -> Result<(), AnalysisError> {
    if rows > MAX_ROWS {
        return refuse(format!("The result would have {rows} rows; the limit is {MAX_ROWS}."));
    }
    if columns > MAX_COLUMNS {
        return refuse(format!("The result would have {columns} columns; the limit is {MAX_COLUMNS}."));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::ColumnData;
    use crate::data_range::DataRange;
    use crate::datetime::TimePattern;
    use crate::format::NumberFormat;
    use crate::history::Document;
    use crate::sampling::SamplingInterval;

    /// Sheet 1 of a new book: A = 1, 2, 3 and B = 10, 20, long names Time and Signal.
    /// Sheet 2: A = 4, 5, B = 40, 50, C = x, y, long names Signal, Time and Note.
    fn two_sheets() -> (Project, WindowId) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0])).unwrap();
        second_sheet(&mut p, b);
        p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![4.0, 5.0])).unwrap();
        p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![40.0, 50.0])).unwrap();
        p.add_column(b, 1, Designation::Y, ColumnData::text(vec!["x".into(), "y".into()])).unwrap();
        let wb = p.workbook_mut(b).unwrap();
        wb.sheets[0].columns[0].long_name = "Time".into();
        wb.sheets[0].columns[1].long_name = "Signal".into();
        wb.sheets[1].columns[0].long_name = "Signal".into();
        wb.sheets[1].columns[1].long_name = "Time".into();
        wb.sheets[1].columns[2].long_name = "Note".into();
        (p, b)
    }

    /// Makes sure the book has a second sheet, named Sheet2.
    fn second_sheet(p: &mut Project, b: WindowId) {
        if p.workbook(b).unwrap().sheets.len() < 2 {
            p.workbook_mut(b).unwrap().sheets.push(crate::worksheet::Worksheet::new("Sheet2"));
        }
    }

    fn sheets_of(b: WindowId) -> Vec<(WindowId, usize)> {
        vec![(b, 0), (b, 1)]
    }

    /// The result's columns as (name, values as text, source-or-none). Numbers print as in Argos.
    fn table(p: &Project, b: WindowId, s: usize) -> Vec<(String, Vec<String>)> {
        let ws = &p.workbook(b).unwrap().sheets[s];
        ws.columns
            .iter()
            .map(|c| {
                let vals = (0..c.len())
                    .map(|r| match c.data.text_cell(r) {
                        Some(t) => t.to_string(),
                        None => match c.numeric().and_then(|v| v.get(r).copied()) {
                            Some(x) if !x.is_nan() => x.to_string(),
                            _ => "--".to_string(),
                        },
                    })
                    .collect();
                (c.long_name.clone(), vals)
            })
            .collect()
    }

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn row_spec(b: WindowId) -> AppendSpec {
        AppendSpec { by: AppendBy::Row, ..AppendSpec::new(sheets_of(b)) }
    }

    #[test]
    fn by_row_stacks_the_sheets_below_the_longest_column() {
        let (mut p, b) = two_sheets();
        let (s, notes) = p.append_sheets(&AppendSpec { identifier: AppendIdentifier::Sheet, ..row_spec(b) }).unwrap();
        assert!(notes.is_empty());
        let t = table(&p, b, s);
        // Reference by hand: A = 1..5, B = 10, 20, --, 40, 50, C = --, --, --, x, y, Source = S1 x3, S2 x2.
        assert_eq!(t[0].1, strs(&["1", "2", "3", "4", "5"]));
        assert_eq!(t[1].1, strs(&["10", "20", "--", "40", "50"]));
        assert_eq!(t[2].1, strs(&["--", "--", "--", "x", "y"]));
        assert_eq!(t[3].1, strs(&["Sheet1", "Sheet1", "Sheet1", "Sheet2", "Sheet2"]));
        assert_eq!(p.workbook(b).unwrap().sheets[s].name, "Append1");
    }

    #[test]
    fn end_of_each_column_puts_the_data_after_the_end_of_each_column() {
        let (mut p, b) = two_sheets();
        let spec = AppendSpec { end_of_column: true, identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let t = table(&p, b, s);
        assert_eq!(t.len(), 3, "no identifier column");
        assert_eq!(t[0].1, strs(&["1", "2", "3", "4", "5"]));
        assert_eq!(t[1].1, strs(&["10", "20", "40", "50"]));
        assert_eq!(t[2].1, strs(&["x", "y"]));
    }

    #[test]
    fn match_names_joins_the_columns_with_the_same_long_name() {
        let (mut p, b) = two_sheets();
        let spec = AppendSpec { match_names: true, identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let t = table(&p, b, s);
        // Reference by hand: Time = 1, 2, 3, 40, 50; Signal = 10, 20, --, 4, 5; Note = --, --, --, x, y.
        assert_eq!(t.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["Time", "Signal", "Note"]);
        assert_eq!(t[0].1, strs(&["1", "2", "3", "40", "50"]));
        assert_eq!(t[1].1, strs(&["10", "20", "--", "4", "5"]));
        assert_eq!(t[2].1, strs(&["--", "--", "--", "x", "y"]));
    }

    #[test]
    fn common_only_keeps_the_names_all_sheets_have() {
        let (mut p, b) = two_sheets();
        let spec =
            AppendSpec { match_names: true, common_only: true, identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let names: Vec<String> = table(&p, b, s).into_iter().map(|c| c.0).collect();
        assert_eq!(names, ["Time", "Signal"], "without Note");
    }

    #[test]
    fn by_column_copies_the_columns_with_a_source_label_row() {
        let (mut p, b) = two_sheets();
        let spec =
            AppendSpec { identifier: AppendIdentifier::Index, index: (0.0, 0.5), ..AppendSpec::new(sheets_of(b)) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.short_name.as_str()).collect();
        assert_eq!(names, ["A", "B", "C", "D", "E"]);
        let sources: Vec<&str> = ws.columns.iter().map(|c| c.params["Source"].as_str()).collect();
        // Reference by hand: the index 0:0.5 gives 0, 0, 0.5, 0.5, 0.5, one value per sheet.
        assert_eq!(sources, ["0", "0", "0.5", "0.5", "0.5"]);
        assert_eq!(ws.columns[2].numeric().unwrap(), [4.0, 5.0]);
    }

    #[test]
    fn by_column_names_the_sheet_with_the_sheet_name() {
        let (mut p, b) = two_sheets();
        let (s, _) = p.append_sheets(&AppendSpec::new(sheets_of(b))).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert_eq!(ws.columns[0].params["Source"], "Sheet1");
        assert_eq!(ws.columns[4].params["Source"], "Sheet2");
    }

    #[test]
    fn range_book_and_label_identifiers_are_text() {
        let (mut p, b) = two_sheets();
        p.workbook_mut(b).unwrap().sheets[1].long_name = "Run two".into();
        let spec = |id| AppendSpec { identifier: id, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec(AppendIdentifier::Range)).unwrap();
        let src = table(&p, b, s).last().unwrap().1.clone();
        assert_eq!(src[0], "[Book1]Sheet1");
        let (s, _) = p.append_sheets(&spec(AppendIdentifier::Book)).unwrap();
        assert_eq!(table(&p, b, s).last().unwrap().1[4], "Book1");
        let (s, _) = p.append_sheets(&spec(AppendIdentifier::Label)).unwrap();
        let last = table(&p, b, s).last().unwrap().1.clone();
        assert_eq!(last, strs(&["Sheet1", "Sheet1", "Sheet1", "Run two", "Run two"]));
    }

    #[test]
    fn identifier_first_puts_the_source_before_the_data() {
        let (mut p, b) = two_sheets();
        let spec = AppendSpec { identifier_first: true, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert_eq!(ws.columns[0].long_name, "Source");
        assert_eq!(ws.columns[0].short_name, "A");
        assert_eq!(ws.columns[1].short_name, "B");
    }

    #[test]
    fn masked_cells_stay_masked_in_the_block_below() {
        let (mut p, b) = two_sheets();
        p.workbook_mut(b).unwrap().sheets[1].columns[0].mask.insert(1);
        let spec = AppendSpec { identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert_eq!(ws.columns[0].mask.iter().copied().collect::<Vec<_>>(), [3 + 1]);
    }

    #[test]
    fn a_text_column_below_a_number_column_gives_text_and_numeric() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        second_sheet(&mut p, b);
        p.add_column(b, 1, Designation::Y, ColumnData::text(vec!["a".into(), "b".into()])).unwrap();
        let spec = AppendSpec { identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let c = &p.workbook(b).unwrap().sheets[s].columns[0];
        assert!(matches!(c.data, ColumnData::Mixed { .. }), "numbers then texts");
        assert_eq!(c.data.text_cell(3), Some("b"));
        assert!(c.numeric().unwrap()[2].is_nan());
    }

    #[test]
    fn a_later_date_column_is_noted_and_its_numbers_kept() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        second_sheet(&mut p, b);
        p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![45000.0, 45001.0])).unwrap();
        let wb = p.workbook_mut(b).unwrap();
        wb.sheets[1].columns[0].format = NumberFormat::Date(Default::default());
        let spec = AppendSpec { identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, notes) = p.append_sheets(&spec).unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("dates"), "{notes:?}");
        assert_eq!(p.workbook(b).unwrap().sheets[s].columns[0].numeric().unwrap(), [1.0, 2.0, 45000.0, 45001.0]);
    }

    #[test]
    fn list_order_is_the_order_of_the_result_and_a_sheet_may_repeat() {
        let (mut p, b) = two_sheets();
        let spec =
            AppendSpec { sheets: vec![(b, 1), (b, 0), (b, 1)], identifier: AppendIdentifier::Sheet, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let t = table(&p, b, s);
        assert_eq!(t[0].1.len(), 2 + 3 + 2);
        assert_eq!(t[0].1[..2], strs(&["4", "5"]));
        assert_eq!(t.last().unwrap().1, strs(&["Sheet2", "Sheet2", "Sheet1", "Sheet1", "Sheet1", "Sheet2", "Sheet2"]));
    }

    #[test]
    fn two_books_give_one_sheet_in_the_first_book() {
        let (mut p, b) = two_sheets();
        let b2 = p.add_workbook("");
        p.add_column(b2, 0, Designation::Y, ColumnData::numeric(vec![7.0])).unwrap();
        let spec = AppendSpec { sheets: vec![(b2, 0), (b, 0)], identifier: AppendIdentifier::Range, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        // The result goes into the book of the first sheet of the list, here b2.
        assert_eq!(p.workbook(b2).unwrap().sheets[s].name, "Append1");
        let t = table(&p, b2, s);
        assert_eq!(t[0].1[0], "7");
        assert_eq!(t.last().unwrap().1[1], "[Book1]Sheet1");
        assert!(p.workbook(b).unwrap().sheets.iter().all(|w| !w.name.starts_with("Append")));
    }

    #[test]
    fn refusals_have_one_text_each() {
        let (mut p, b) = two_sheets();
        let msg = |p: &mut Project, spec: AppendSpec| p.append_sheets(&spec).unwrap_err().to_string();
        assert_eq!(msg(&mut p, AppendSpec::new(vec![(b, 0)])), "Append needs at least two sheets.");
        let eoc = AppendSpec { end_of_column: true, ..row_spec(b) };
        assert_eq!(
            msg(&mut p, AppendSpec { identifier: AppendIdentifier::Sheet, ..eoc.clone() }),
            "End of each column allows no identifier; choose Identifier None."
        );
        assert_eq!(
            msg(&mut p, AppendSpec { by: AppendBy::Column, identifier: AppendIdentifier::None, ..eoc.clone() }),
            "End of each column works only By Row."
        );
        assert_eq!(
            msg(&mut p, AppendSpec { common_only: true, identifier: AppendIdentifier::None, ..eoc }),
            "End of each column cannot be combined with Common columns only."
        );
        let no_common =
            AppendSpec { match_names: true, common_only: true, identifier: AppendIdentifier::None, ..row_spec(b) };
        let (mut p2, b2) = two_sheets();
        p2.workbook_mut(b2).unwrap().sheets[1].columns[0].long_name = "Other".into();
        p2.workbook_mut(b2).unwrap().sheets[1].columns[1].long_name = "Other2".into();
        p2.workbook_mut(b2).unwrap().sheets[1].columns[2].long_name = "Other3".into();
        assert_eq!(msg(&mut p2, no_common), "No column is common to all sheets.");
        assert_eq!(
            parse_index("0-1").unwrap_err().to_string(),
            "The index must be two numbers as start:increment, for example 0:0.5."
        );
        assert!(parse_index("a:1").is_err());
        assert_eq!(parse_index(" 0 : 0.5 ").unwrap(), (0.0, 0.5));
        assert_eq!(p.sheet_ref(b, "Missing").unwrap_err().to_string(), "there is no sheet named Missing");
        assert_eq!(p.sheet_ref(b, "[Book9]Sheet1").unwrap_err().to_string(), "there is no book named Book9");
        assert_eq!(p.sheet_ref(b, "[Book1]sheet2").unwrap(), (b, 1));
    }

    #[test]
    fn a_result_over_the_row_limit_is_refused() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0; 3])).unwrap();
        second_sheet(&mut p, b);
        p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![1.0; 3])).unwrap();
        // Two copies of a long column are checked by length, without building the data twice.
        let big = Column::new(ColumnId(900_000), "A", Designation::Y, ColumnData::numeric(vec![0.0; MAX_ROWS / 2 + 1]));
        p.workbook_mut(b).unwrap().sheets[0].columns = vec![big.clone()];
        p.workbook_mut(b).unwrap().sheets[1].columns = vec![big];
        let spec = AppendSpec { identifier: AppendIdentifier::None, ..row_spec(b) };
        assert_eq!(
            p.append_sheets(&spec).unwrap_err().to_string(),
            format!("The result would have {} rows; the limit is {MAX_ROWS}.", (MAX_ROWS / 2 + 1) * 2)
        );
    }

    #[test]
    fn hidden_rows_are_taken_and_formulas_are_not_copied() {
        let (mut p, b) = two_sheets();
        {
            let ws = &mut p.workbook_mut(b).unwrap().sheets[0];
            ws.filter = Some(crate::rowfilter::RowFilter {
                condition: "col(A) > 1".into(),
                enabled: true,
                keep: vec![true, false, true],
            });
            ws.columns[0].formula = Some("col(A)*2".into());
        }
        let spec = AppendSpec { identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert_eq!(
            ws.columns[0].numeric().unwrap(),
            [1.0, 2.0, 3.0, 4.0, 5.0],
            "the row the filter hides is taken too"
        );
        assert!(ws.columns[0].formula.is_none(), "the values are copied, not the formula");
    }

    #[test]
    fn the_sources_stay_and_one_undo_step_takes_the_sheet_away() {
        let (p, b) = two_sheets();
        let mut doc = Document::new(p);
        let before = doc.project().workbook(b).unwrap().sheets.clone();
        doc.edit("Append Worksheet", |p| p.append_sheets(&row_spec(b))).unwrap();
        assert_eq!(doc.project().workbook(b).unwrap().sheets.len(), 3);
        assert!(doc.project().workbook(b).unwrap().sheets[..2] == before[..], "sources unchanged");
        doc.undo().unwrap();
        assert_eq!(doc.project().workbook(b).unwrap().sheets.len(), 2);
    }

    /// A new book with two sheets of the given columns: (name, values, long name) per column.
    fn book_of(sheets: &[&[(&str, Vec<f64>, &str)]]) -> (Project, WindowId, Vec<(WindowId, usize)>) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut refs = Vec::new();
        for (i, cols) in sheets.iter().enumerate() {
            if i > 0 {
                second_sheet(&mut p, b);
            }
            for (_, values, long) in cols.iter() {
                p.add_column(b, i, Designation::Y, ColumnData::numeric(values.clone())).unwrap();
                let wb = p.workbook_mut(b).unwrap();
                wb.sheets[i].columns.last_mut().unwrap().long_name = long.to_string();
            }
            refs.push((b, i));
        }
        (p, b, refs)
    }

    #[test]
    fn a_column_ends_at_its_last_cell_not_at_its_padding() {
        // Sheet 1's B is padded with a missing cell at its end (as an import pads short columns).
        let (mut p, b, refs) = book_of(&[
            &[("a", vec![1.0, 2.0, 3.0, 4.0, 5.0], "A"), ("b", vec![10.0, 20.0, f64::NAN], "B")],
            &[("c", vec![6.0, 7.0], "A"), ("d", vec![40.0, 50.0], "B")],
        ]);
        let spec = AppendSpec {
            by: AppendBy::Row,
            end_of_column: true,
            identifier: AppendIdentifier::None,
            ..AppendSpec::new(refs)
        };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let t = table(&p, b, s);
        assert_eq!(t[1].1, strs(&["10", "20", "40", "50"]), "the padding is not a row of B");
        assert_eq!(t[0].1, strs(&["1", "2", "3", "4", "5", "6", "7"]));
    }

    #[test]
    fn a_missing_cell_in_the_middle_stays_and_padding_does_not_add_rows() {
        // Sheet 1: A has 3 rows and padding; B has a missing cell in the middle.
        let (mut p, b, refs) = book_of(&[
            &[("a", vec![1.0, 2.0, 3.0, f64::NAN, f64::NAN], "A"), ("b", vec![10.0, f64::NAN, 30.0], "B")],
            &[("c", vec![4.0, 5.0], "A")],
        ]);
        let spec = AppendSpec { by: AppendBy::Row, identifier: AppendIdentifier::None, ..AppendSpec::new(refs) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let t = table(&p, b, s);
        assert_eq!(t[0].1, strs(&["1", "2", "3", "4", "5"]), "3 rows of sheet 1, then 2 of sheet 2");
        assert_eq!(t[1].1, strs(&["10", "--", "30", "--", "--"]), "the missing cell in the middle stays");
    }

    #[test]
    fn by_column_common_only_goes_by_name_even_without_match_names() {
        let (mut p, b) = two_sheets();
        // Sheet 1: Time, Signal. Sheet 2: Signal, Time, Note.
        let spec = AppendSpec { common_only: true, match_names: false, ..AppendSpec::new(sheets_of(b)) };
        let (s, notes) = p.append_sheets(&spec).unwrap();
        let names: Vec<String> = table(&p, b, s).into_iter().map(|c| c.0).collect();
        assert_eq!(names, ["Time", "Signal", "Signal", "Time"], "Note is not common");
        assert!(notes.is_empty(), "no note: common only is not ignored By Column");
    }

    #[test]
    fn match_names_has_a_note_by_column_only_when_common_only_is_off() {
        let (mut p, b) = two_sheets();
        let spec = AppendSpec { match_names: true, ..AppendSpec::new(sheets_of(b)) };
        let (_, notes) = p.append_sheets(&spec).unwrap();
        assert_eq!(notes.len(), 1);
        assert!(notes[0].contains("Match columns by name has no effect By Column"));
        let spec = AppendSpec { match_names: true, common_only: true, ..AppendSpec::new(sheets_of(b)) };
        let (_, notes) = p.append_sheets(&spec).unwrap();
        assert!(notes.is_empty());
    }

    #[test]
    fn a_name_twice_in_a_sheet_is_matched_in_order_for_common_columns() {
        // Sheet 1: t, s, s. Sheet 2: t, s. Common by row matches the first s only.
        let (mut p, b, refs) = book_of(&[
            &[("a", vec![1.0, 2.0], "t"), ("b", vec![3.0, 4.0], "s"), ("c", vec![5.0, 6.0], "s")],
            &[("d", vec![7.0, 8.0], "t"), ("e", vec![9.0, 10.0], "s")],
        ]);
        let spec = AppendSpec {
            by: AppendBy::Row,
            match_names: true,
            common_only: true,
            identifier: AppendIdentifier::Sheet,
            ..AppendSpec::new(refs.clone())
        };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let t = table(&p, b, s);
        assert_eq!(t.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["t", "s", "Source"]);
        assert_eq!(t[1].1, strs(&["3", "4", "9", "10"]));

        // Without common only, the second s is its own column.
        let spec = AppendSpec { common_only: false, ..spec };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let names: Vec<String> = table(&p, b, s).into_iter().map(|c| c.0).collect();
        assert_eq!(names, ["t", "s", "s", "Source"]);
    }

    #[test]
    fn names_that_differ_only_in_case_are_the_same_column_by_row() {
        let (mut p, b) = two_sheets();
        p.workbook_mut(b).unwrap().sheets[1].columns[1].long_name = "TIME".into();
        let spec = AppendSpec { match_names: true, identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let t = table(&p, b, s);
        assert_eq!(t.iter().map(|c| c.0.as_str()).collect::<Vec<_>>(), ["Time", "Signal", "Note"]);
        assert_eq!(t[0].1, strs(&["1", "2", "3", "40", "50"]));
    }

    #[test]
    fn categorical_range_and_sampling_are_copied_by_column_and_noted_by_row() {
        let (mut p, b) = two_sheets();
        p.workbook_mut(b).unwrap().sheets[0].columns[0].categorical = true;
        p.workbook_mut(b).unwrap().sheets[0].columns[1].data_range = Some(DataRange { begin: 1, end: None });
        p.workbook_mut(b).unwrap().sheets[1].columns[0].sampling =
            Some(SamplingInterval { x0: 0.0, inc: 0.5, long_name: String::new(), units: String::new() });
        let (s, _) = p.append_sheets(&AppendSpec::new(sheets_of(b))).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert!(ws.columns[0].categorical);
        assert_eq!(ws.columns[1].data_range, Some(DataRange { begin: 1, end: None }));
        assert!(ws.columns[2].sampling.is_some());

        let (s, notes) = p.append_sheets(&row_spec(b)).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert!(ws.columns[0].categorical, "taken from the first column");
        assert_eq!(notes.len(), 2, "{notes:?}");
        assert!(notes.iter().any(|n| n.contains("Sheet1, column B") && n.contains("data range")));
        assert!(notes.iter().any(|n| n.contains("Sheet2, column A") && n.contains("sampling interval")));
    }

    #[test]
    fn the_note_names_the_number_kinds_and_skips_text_columns() {
        let (mut p, b) = two_sheets();
        p.workbook_mut(b).unwrap().sheets[0].columns[0].format = NumberFormat::Time(TimePattern::default());
        p.workbook_mut(b).unwrap().sheets[1].columns[0].format = NumberFormat::Time(TimePattern::ElapsedDh);
        // A text column with a date format: no numbers, so no note.
        p.workbook_mut(b).unwrap().sheets[1].columns[2].format = NumberFormat::Date(Default::default());
        let (_, notes) = p.append_sheets(&row_spec(b)).unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("Sheet2, column A"), "{}", notes[0]);
        assert!(notes[0].contains("elapsed times"), "{}", notes[0]);
        assert!(notes[0].contains("times of day"), "{}", notes[0]);
        assert!(notes[0].contains("Sheet1"), "names the sheet that gave the format: {}", notes[0]);
    }

    #[test]
    fn dates_below_a_text_column_are_noted_and_a_column_without_numbers_is_not() {
        let (mut p, b) = two_sheets();
        let date = NumberFormat::Date(Default::default());
        // Text first, dates below it: the dates are shown as plain numbers, which the note says.
        p.workbook_mut(b).unwrap().sheets[0].columns[0].data = ColumnData::text(strs(&["a", "b"]));
        p.workbook_mut(b).unwrap().sheets[1].columns[0].format = date;
        let (_, notes) = p.append_sheets(&row_spec(b)).unwrap();
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("Sheet2, column A, holds dates"), "{}", notes[0]);
        // Dates first, and below them a Text & Numeric column that holds only text.
        let (mut p, b) = two_sheets();
        p.workbook_mut(b).unwrap().sheets[0].columns[0].format = date;
        p.workbook_mut(b).unwrap().sheets[1].columns[0].data =
            ColumnData::mixed(vec![f64::NAN, f64::NAN], [(0, "x".to_string())].into_iter().collect());
        let (_, notes) = p.append_sheets(&row_spec(b)).unwrap();
        assert!(notes.is_empty(), "{notes:?}");
    }

    #[test]
    fn by_row_common_columns_go_together_by_name_without_match_names() {
        let (mut p, b) = two_sheets();
        let spec =
            AppendSpec { identifier: AppendIdentifier::None, common_only: true, match_names: false, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        // By hand: Time is column A of sheet 1 and column B of sheet 2, Signal the other way round.
        let want = [
            ("Time".to_string(), strs(&["1", "2", "3", "40", "50"])),
            ("Signal".to_string(), strs(&["10", "20", "--", "4", "5"])),
        ];
        assert_eq!(table(&p, b, s), want);
    }

    #[test]
    fn sheet_names_with_commas_and_brackets_are_found_and_nothing_is_guessed() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let names = ["Run,1", "Run", "1", "Day 1, a", "Day2", "[a]x"];
        p.workbook_mut(b).unwrap().sheets = names.iter().map(|n| crate::worksheet::Worksheet::new(*n)).collect();
        let list = |text: &str| p.sheet_list(b, text).map(|v| v.iter().map(|s| s.1).collect::<Vec<_>>());
        assert_eq!(list("Run,1").unwrap(), [0], "the whole value first");
        assert_eq!(list("Day 1, a,Day2").unwrap(), [3, 4]);
        assert_eq!(list("Day2, Run").unwrap(), [4, 1]);
        assert_eq!(list("Day2,,Run,").unwrap(), [4, 1], "empty pieces are left out");
        assert_eq!(list("[a]x,[Book1]Run").unwrap(), [5, 1]);
        let two_ways = list("Run,1,Run").unwrap_err().to_string();
        assert!(two_ways.contains("more than one way"), "{two_ways}");
        assert!(list("Day2,Runn").unwrap_err().to_string().contains("no sheet named Runn"));
        let typo = list("Day 1, a,Dayy2").unwrap_err().to_string();
        assert!(typo.contains("no sheet named Dayy2"), "{typo}");
        assert!(list("[b]x").unwrap_err().to_string().contains("no book named b"));
    }

    #[test]
    fn the_source_column_is_a_label_and_the_first_column_keeps_its_designation() {
        let (mut p, b) = two_sheets();
        p.workbook_mut(b).unwrap().sheets[0].columns[0].designation = Designation::X;
        let spec = AppendSpec { identifier: AppendIdentifier::Sheet, identifier_first: true, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert_eq!(ws.columns[0].designation, Designation::Label);
        assert_eq!(ws.columns[1].designation, Designation::X, "the first data column keeps its own");
        let spec = AppendSpec { identifier: AppendIdentifier::Sheet, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert_eq!(ws.columns.last().unwrap().designation, Designation::Label);
        assert_eq!(ws.columns[0].designation, Designation::X);
    }

    #[test]
    fn masks_are_copied_by_column_and_moved_down_by_row() {
        let (mut p, b) = two_sheets();
        p.workbook_mut(b).unwrap().sheets[0].columns[0].mask = BTreeSet::from([1]);
        p.workbook_mut(b).unwrap().sheets[1].columns[0].mask = BTreeSet::from([0]);
        let (s, _) = p.append_sheets(&AppendSpec::new(sheets_of(b))).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert_eq!(ws.columns[0].mask, BTreeSet::from([1]));
        assert_eq!(ws.columns[2].mask, BTreeSet::from([0]));
        let spec = AppendSpec { identifier: AppendIdentifier::None, ..row_spec(b) };
        let (s, _) = p.append_sheets(&spec).unwrap();
        let ws = &p.workbook(b).unwrap().sheets[s];
        assert_eq!(ws.columns[0].mask, BTreeSet::from([1, 3]), "row 3 is the first row of sheet 2");
    }

    #[test]
    fn a_sheet_without_columns_and_sheets_without_rows_are_refused() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        second_sheet(&mut p, b);
        let err = p.append_sheets(&AppendSpec::new(vec![(b, 0), (b, 1)])).unwrap_err();
        assert_eq!(err.to_string(), "Sheet Sheet2 has no columns.");

        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        second_sheet(&mut p, b);
        p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        let err = p.append_sheets(&row_spec(b)).unwrap_err();
        assert_eq!(err.to_string(), "The sheets have no rows to append.");
    }

    #[test]
    fn more_than_ten_thousand_columns_are_refused() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        for s in 0..2 {
            if s == 1 {
                second_sheet(&mut p, b);
            }
            for _ in 0..(MAX_COLUMNS / 2 + 1) {
                p.add_column(b, s, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
            }
        }
        let err = p.append_sheets(&AppendSpec::new(vec![(b, 0), (b, 1)])).unwrap_err();
        assert_eq!(err.to_string(), "The result would have 10002 columns; the limit is 10000.");
    }
}

//! Named cells (T396, Origin 2022's named ranges, the single-cell case): a workbook can give a cell a name, and a
//! formula of any column of that workbook reads the name as the cell's value (`col(B) * Rate`). The formula then
//! depends on the cell's column, so it is calculated again when that column changes. Rules:
//! `docs/spec/expression-language.md`, "Named cells".
//!
//! - A name starts with a letter and has letters, digits and underscores, up to 32 characters; it is unique in
//!   its workbook regardless of letter case, and `i`, `j` and `pi` (which formulas already use) are refused.
//! - A text cell, an empty cell or a cell past the column's end reads as missing; a name whose column was
//!   deleted no longer resolves (a formula using it then fails as with any unknown name).
//! - Named ranges (T400): a name can stand for several cells of one column (rows `row..=last`). A formula uses
//!   it where a column with a row range goes, `mean(Name)` meaning `mean(col(A)[first:last])`; on its own it
//!   is refused, as it is not one value.

use crate::formula::column_expr;
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::worksheet::{Workbook, Worksheet};
use serde::{Deserialize, Serialize};

/// One named cell of a workbook.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedCell {
    pub name: String,
    pub column: ColumnId,
    /// 0-based row (the first of a range).
    pub row: usize,
    /// The last row (0-based, inclusive) of a named range of several cells (T400); `None` for one cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<usize>,
    /// The last column of a named block of several columns (T432): the block runs from `column` to this one in
    /// sheet order; `None` for one column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_column: Option<ColumnId>,
}

impl NamedCell {
    /// The first and last rows (0-based, inclusive).
    pub fn rows(&self) -> (usize, usize) {
        (self.row, self.last.unwrap_or(self.row).max(self.row))
    }

    /// Whether the name stands for several cells of one column.
    pub fn is_range(&self) -> bool {
        self.last.is_some_and(|l| l > self.row) && !self.is_block()
    }

    /// Whether the name stands for a block of several columns (T432).
    pub fn is_block(&self) -> bool {
        self.last_column.is_some_and(|c| c != self.column)
    }
}

/// Names a formula already gives a meaning to.
const RESERVED: [&str; 3] = ["i", "j", "pi"];
const MAX_LEN: usize = 32;

/// Whether `name` can name a cell; the reason when not.
pub fn check_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else { return Err("a name cannot be empty".into()) };
    if !first.is_ascii_alphabetic() {
        return Err(format!("{name:?} must start with a letter"));
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("{name:?} may hold only letters, digits and underscores"));
    }
    if name.len() > MAX_LEN {
        return Err(format!("{name:?} is longer than {MAX_LEN} characters"));
    }
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(name)) {
        return Err(format!("{name:?} already means something in formulas"));
    }
    Ok(())
}

/// What a name is to stand for after a change: its column, the last column of a block, and its rows (T434).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    column: ColumnId,
    last_column: Option<ColumnId>,
    row: usize,
    last: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Quoted,
    Word,
    Space,
    Other(char),
}

/// The tokens of a formula as (kind, text): quoted text and `[Book]` prefixes whole, words of letters, digits and
/// underscores, spaces, and other characters one by one.
fn tokens(f: &str) -> Vec<(Kind, &str)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < f.len() {
        let c = f[i..].chars().next().unwrap_or_default();
        let len = c.len_utf8();
        let (kind, end) = if c == '"' || c == '[' {
            let close = if c == '"' { '"' } else { ']' };
            let end = f[i + 1..].find(close).map_or(f.len(), |p| i + 1 + p + 1);
            (Kind::Quoted, end)
        } else if c.is_ascii_alphanumeric() || c == '_' {
            let run = f[i..].find(|d: char| !(d.is_ascii_alphanumeric() || d == '_')).unwrap_or(f.len() - i);
            (Kind::Word, i + run)
        } else if c.is_whitespace() {
            let run = f[i..].find(|d: char| !d.is_whitespace()).unwrap_or(f.len() - i);
            (Kind::Space, i + run)
        } else {
            (Kind::Other(c), i + len)
        };
        out.push((kind, &f[i..end]));
        i = end;
    }
    out
}

/// `f` with each read of the name `old` changed to `new` (T434). A read is a whole word equal to `old` (letter
/// case ignored) outside quotes and `[Book]` prefixes. Not changed: a word followed by `(` (a function), by `!`
/// (a sheet name) or preceded by `!`, and the column name in `col(...)` or `wcol(...)`.
pub fn rename_in_formula(f: &str, old: &str, new: &str) -> String {
    let toks = tokens(f);
    let mut out = String::with_capacity(f.len());
    for (k, (kind, text)) in toks.iter().enumerate() {
        let is_read = *kind == Kind::Word && text.eq_ignore_ascii_case(old) && {
            let next = toks[k + 1..].iter().find(|t| t.0 != Kind::Space);
            let before: Vec<&(Kind, &str)> = toks[..k].iter().rev().filter(|t| t.0 != Kind::Space).take(2).collect();
            let names_a_column = matches!(
                before.as_slice(),
                [(Kind::Other('('), _), (Kind::Word, owner)]
                    if owner.eq_ignore_ascii_case("col") || owner.eq_ignore_ascii_case("wcol")
            );
            let after_a_sheet = matches!(before.first(), Some((Kind::Other('!'), _)));
            let calls_or_sheet = matches!(next, Some((Kind::Other('(' | '!'), _)));
            !(names_a_column || after_a_sheet || calls_or_sheet)
        };
        if is_read {
            out.push_str(new);
        } else {
            out.push_str(text);
        }
    }
    out
}

/// The cell `text` (`B2`, a column's short name and a 1-based row) of `sheet` as (column, 0-based row). A short
/// name may end in digits, so the longest short name that the rest of the text follows with digits wins.
fn parse_cell(sheet: &Worksheet, text: &str) -> Result<(ColumnId, usize), String> {
    let t = text.trim();
    let column = sheet
        .columns
        .iter()
        .filter(|c| {
            let n = c.short_name.len();
            n > 0
                && t.get(..n).is_some_and(|p| p.eq_ignore_ascii_case(&c.short_name))
                && t.get(n..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
        })
        .max_by_key(|c| c.short_name.len())
        .ok_or_else(|| format!("{t:?} is not a cell of sheet {}", sheet.name))?;
    let row: usize = t[column.short_name.len()..].parse().map_err(|_| format!("{t:?} is not a cell"))?;
    if row == 0 {
        return Err(format!("{t:?}: rows start at 1"));
    }
    Ok((column.id, row - 1))
}

impl Workbook {
    /// The named cell called `name` (letter case ignored).
    pub fn named_cell(&self, name: &str) -> Option<&NamedCell> {
        self.names.iter().find(|n| n.name.eq_ignore_ascii_case(name))
    }

    /// What a name stands for, as `Sheet1!B2`, `Sheet1!B2:B4` or `Sheet1!A1:C3` (short names, 1-based rows; T434);
    /// `None` when its column is gone.
    pub fn name_reference(&self, n: &NamedCell) -> Option<String> {
        let sheet = self.sheets.iter().find(|s| s.columns.iter().any(|c| c.id == n.column))?;
        let short = |id: ColumnId| sheet.columns.iter().find(|c| c.id == id).map(|c| c.short_name.clone());
        let (first, last) = n.rows();
        let left = short(n.column)?;
        let right = match n.last_column.filter(|_| n.is_block()) {
            Some(c) => short(c)?,
            None => left.clone(),
        };
        Some(if first == last && left == right {
            format!("{}!{left}{}", sheet.name, first + 1)
        } else {
            format!("{}!{left}{}:{right}{}", sheet.name, first + 1, last + 1)
        })
    }

    /// Reads a reference as [`Workbook::name_reference`] writes it (T434): `Sheet1!B2`, `Sheet1!B2:B4`, or a
    /// block `Sheet1!A1:C3`. Without a sheet name the active sheet is meant. Returns the two columns (either order)
    /// and the two 0-based rows; the reasons are those of a user's typing.
    pub fn parse_name_reference(&self, text: &str) -> Result<(ColumnId, ColumnId, usize, usize), String> {
        let text = text.trim();
        let (sheet, cells) = match text.rfind('!') {
            Some(i) => {
                let sheet = text[..i].trim();
                let found = self
                    .sheets
                    .iter()
                    .find(|s| s.name.eq_ignore_ascii_case(sheet))
                    .ok_or_else(|| format!("there is no sheet {sheet} in this workbook"))?;
                (found, &text[i + 1..])
            }
            None => (self.sheet(), text),
        };
        let mut parts = cells.split(':');
        let first = parts.next().unwrap_or_default();
        let (a, r1) = parse_cell(sheet, first)?;
        let (b, r2) = match parts.next() {
            Some(second) => parse_cell(sheet, second)?,
            None => (a, r1),
        };
        if parts.next().is_some() {
            return Err(format!("{text:?} names more than two cells"));
        }
        Ok((a, b, r1, r2))
    }

    /// The columns a name reads (T432): its column, or every column of its block in sheet order.
    pub fn named_columns(&self, name: &str) -> Vec<ColumnId> {
        let Some(n) = self.named_cell(name) else { return Vec::new() };
        let Some(last) = n.last_column.filter(|_| n.is_block()) else { return vec![n.column] };
        for s in &self.sheets {
            let pos = |id: ColumnId| s.columns.iter().position(|c| c.id == id);
            if let (Some(a), Some(b)) = (pos(n.column), pos(last)) {
                return s.columns[a.min(b)..=a.max(b)].iter().map(|c| c.id).collect();
            }
        }
        Vec::new()
    }

    /// The value of the named cell `name`: its number, missing for text, an empty cell or a row past the end;
    /// `None` when there is no such name or its column is gone.
    pub fn named_value(&self, name: &str) -> Option<f64> {
        let n = self.named_cell(name).filter(|n| !n.is_range() && !n.is_block())?;
        let column = self.sheets.iter().find_map(|s| s.columns.iter().find(|c| c.id == n.column))?;
        Some(column.numeric().and_then(|v| v.get(n.row).copied()).unwrap_or(f64::NAN))
    }
}

impl Project {
    /// Renames the name `old` of workbook `book` to `new` (T434). The formulas of that workbook that read it are
    /// rewritten (see [`rename_in_formula`]); the name keeps its place in the list. Refused, with nothing changed,
    /// when the new name is not allowed or another name of the workbook has it (letter case ignored).
    pub fn rename_name(&mut self, book: WindowId, old: &str, new: &str) -> Result<(), ProjectError> {
        check_name(new).map_err(ProjectError::BadName)?;
        let w = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let at = w
            .names
            .iter()
            .position(|n| n.name.eq_ignore_ascii_case(old))
            .ok_or_else(|| ProjectError::BadName(format!("there is no name {old} in this workbook")))?;
        if w.names.iter().enumerate().any(|(i, n)| i != at && n.name.eq_ignore_ascii_case(new)) {
            return Err(ProjectError::BadName(format!("{new} is already a name of this workbook")));
        }
        let w = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        w.names[at].name = new.to_string();
        for sheet in &mut w.sheets {
            for c in &mut sheet.columns {
                for f in [c.formula.as_mut(), c.before_formula.as_mut()].into_iter().flatten() {
                    let renamed = rename_in_formula(f, old, new);
                    *f = renamed;
                }
            }
            for cf in &mut sheet.cell_formulas {
                cf.formula = rename_in_formula(&cf.formula, old, new);
            }
        }
        Ok(())
    }

    /// Checks a reference typed for the name `name` of `book` and gives what it stands for (T434). Refused: a
    /// reference that is not a cell or block of the workbook, and one whose cells lie in a column whose formula
    /// reads the name (the name would then be one of its own inputs).
    fn resolve_name_reference(&self, book: WindowId, name: &str, text: &str) -> Result<Span, ProjectError> {
        let w = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let (a, b, r1, r2) = w.parse_name_reference(text).map_err(ProjectError::BadName)?;
        let sheet = w
            .sheets
            .iter()
            .find(|s| s.columns.iter().any(|c| c.id == a))
            .ok_or_else(|| ProjectError::BadName(format!("{text:?} is not a cell of this workbook")))?;
        let pos = |id: ColumnId| sheet.columns.iter().position(|c| c.id == id);
        let (pa, pb) = (pos(a).unwrap_or_default(), pos(b).unwrap_or_default());
        let (lo, hi) = (pa.min(pb), pa.max(pb));
        for c in &sheet.columns[lo..=hi] {
            let reads = column_expr(c).map(|e| e.variables()).unwrap_or_default();
            if reads.iter().any(|r| r.eq_ignore_ascii_case(name)) {
                return Err(ProjectError::BadName(format!(
                    "{name} cannot refer to the cells of {}, whose formula reads {name}",
                    c.short_name
                )));
            }
        }
        let (first, last) = (r1.min(r2), r1.max(r2));
        let (left, right) = (sheet.columns[lo].id, sheet.columns[hi].id);
        Ok(Span {
            column: left,
            last_column: (left != right).then_some(right),
            row: first,
            last: (last > first).then_some(last),
        })
    }

    /// Sets what the name `name` of `book` stands for, keeping its place in the list.
    fn set_name_span(&mut self, book: WindowId, name: &str, span: Span) -> Result<(), ProjectError> {
        let w = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let n = w
            .names
            .iter_mut()
            .find(|n| n.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| ProjectError::BadName(format!("there is no name {name} in this workbook")))?;
        n.column = span.column;
        n.last_column = span.last_column;
        n.row = span.row;
        n.last = span.last;
        Ok(())
    }

    /// Makes the name `name` of `book` refer to `reference` (`Sheet1!B2`, `Sheet1!B2:B4`, a block), as
    /// [`Workbook::name_reference`] writes it (T434). Refused with nothing changed; see [`Project::rename_name`].
    pub fn redefine_name(&mut self, book: WindowId, name: &str, reference: &str) -> Result<(), ProjectError> {
        let span = self.resolve_name_reference(book, name, reference)?;
        self.set_name_span(book, name, span)
    }

    /// Renames the name `old` to `name` and makes it refer to `reference`, as one change (T434: the Name Manager's
    /// Edit). Everything is checked before anything changes, so a refused change leaves the workbook as it was.
    pub fn change_name(&mut self, book: WindowId, old: &str, name: &str, reference: &str) -> Result<(), ProjectError> {
        let w = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let current = w
            .named_cell(old)
            .ok_or_else(|| ProjectError::BadName(format!("there is no name {old} in this workbook")))?;
        let unchanged = w.name_reference(current).is_some_and(|r| r == reference.trim());
        let span = if unchanged { None } else { Some(self.resolve_name_reference(book, old, reference)?) };
        if name != old {
            self.rename_name(book, old, name)?;
        }
        match span {
            Some(span) => self.set_name_span(book, name, span),
            None => Ok(()),
        }
    }

    /// Gives the cell at `row` of `column` the name `name` in its workbook, replacing the cell an existing name of
    /// the same spelling pointed at.
    pub fn define_name(&mut self, name: &str, column: ColumnId, row: usize) -> Result<WindowId, ProjectError> {
        self.define_range(name, column, row, row)
    }

    /// Gives rows `first..=last` (0-based) of `column` the name `name` in its workbook (T400); one row names a
    /// single cell. An existing name of the same spelling is replaced.
    pub fn define_range(
        &mut self,
        name: &str,
        column: ColumnId,
        first: usize,
        last: usize,
    ) -> Result<WindowId, ProjectError> {
        check_name(name).map_err(ProjectError::BadName)?;
        let (row, last) = (first.min(last), first.max(last));
        let book = self.locate(column).map(|(b, _, _)| b.id).ok_or(ProjectError::NoSuchColumn(column))?;
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchColumn(column))?;
        b.names.retain(|n| !n.name.eq_ignore_ascii_case(name));
        b.names.push(NamedCell {
            name: name.to_string(),
            column,
            row,
            last: (last > row).then_some(last),
            last_column: None,
        });
        Ok(book)
    }

    /// Removes the name `name` from workbook `book`; false when there was none.
    pub fn delete_name(&mut self, book: WindowId, name: &str) -> bool {
        let Some(b) = self.workbook_mut(book) else { return false };
        let before = b.names.len();
        b.names.retain(|n| !n.name.eq_ignore_ascii_case(name));
        b.names.len() < before
    }

    /// The name of the cell at `row` of `column`, if it has one.
    pub fn name_of_cell(&self, column: ColumnId, row: usize) -> Option<&str> {
        self.name_of_range(column, row, row)
    }

    /// Gives the block of rows `first..=last` (0-based) of the columns from `from` to `to` (one sheet, either order)
    /// the name `name` (T432); one column names a range or a cell.
    pub fn define_block(
        &mut self,
        name: &str,
        from: ColumnId,
        to: ColumnId,
        first: usize,
        last: usize,
    ) -> Result<WindowId, ProjectError> {
        if from == to {
            return self.define_range(name, from, first, last);
        }
        check_name(name).map_err(ProjectError::BadName)?;
        let (book, sheet, _) = self.locate(from).ok_or(ProjectError::NoSuchColumn(from))?;
        let pos = |id: ColumnId| sheet.columns.iter().position(|c| c.id == id);
        let (a, b) =
            (pos(from).ok_or(ProjectError::NoSuchColumn(from))?, pos(to).ok_or(ProjectError::NoSuchColumn(to))?);
        let (left, right) = (sheet.columns[a.min(b)].id, sheet.columns[a.max(b)].id);
        let book = book.id;
        let (row, last) = (first.min(last), first.max(last));
        let w = self.workbook_mut(book).ok_or(ProjectError::NoSuchColumn(from))?;
        w.names.retain(|n| !n.name.eq_ignore_ascii_case(name));
        w.names.push(NamedCell {
            name: name.to_string(),
            column: left,
            row,
            last: Some(last),
            last_column: Some(right),
        });
        Ok(book)
    }

    /// The name of exactly the block of rows `first..=last` of the columns `from` to `to` (T432), if it has one.
    pub fn name_of_block(&self, from: ColumnId, to: ColumnId, first: usize, last: usize) -> Option<&str> {
        if from == to {
            return self.name_of_range(from, first, last);
        }
        let (b, sheet, _) = self.locate(from)?;
        let pos = |id: ColumnId| sheet.columns.iter().position(|c| c.id == id);
        let (a, z) = (pos(from)?, pos(to)?);
        let (left, right) = (sheet.columns[a.min(z)].id, sheet.columns[a.max(z)].id);
        let rows = (first.min(last), first.max(last));
        b.names
            .iter()
            .find(|n| n.column == left && n.last_column == Some(right) && n.rows() == rows)
            .map(|n| n.name.as_str())
    }

    /// The name of exactly rows `first..=last` of `column` (T400), if they have one.
    pub fn name_of_range(&self, column: ColumnId, first: usize, last: usize) -> Option<&str> {
        let (b, _, _) = self.locate(column)?;
        let rows = (first.min(last), first.max(last));
        b.names.iter().find(|n| n.column == column && !n.is_block() && n.rows() == rows).map(|n| n.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};

    #[test]
    fn names_follow_the_rules() {
        assert!(check_name("Rate").is_ok() && check_name("k_2").is_ok());
        for bad in ["", "2x", "a-b", "i", "J", "Pi", &"a".repeat(33)] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_formula_reads_a_named_cell_and_follows_it() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 0.5])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a, 1).unwrap();
        assert_eq!(p.name_of_cell(a, 1), Some("Rate"));
        p.set_column_values_with(c, "col(B)*rate", None, crate::column::RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(c).unwrap(), [0.5, 1.0, 1.5], "a name is read regardless of case");
        // Changing the named cell changes the result (the formula depends on its column).
        let before = p.clone();
        p.column_mut(a).unwrap().numeric_mut().unwrap()[1] = 10.0;
        p.recalculate_since(&before);
        assert_eq!(p.numeric(c).unwrap(), [10.0, 20.0, 30.0]);
        // Same name again: the latest cell; a bad name is refused.
        p.define_name("RATE", a, 0).unwrap();
        assert_eq!(p.workbook(book).unwrap().names.len(), 1);
        assert!(p.define_name("j", a, 0).is_err());
        assert!(p.delete_name(book, "rate"));
        let _ = b;
    }

    #[test]
    fn a_name_says_what_it_stands_for() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        p.define_name("One", b, 1).unwrap();
        p.define_range("Two", b, 1, 3).unwrap();
        p.define_block("Three", a, b, 0, 2).unwrap();
        let w = p.workbook(book).unwrap();
        let refs: Vec<String> = w.names.iter().map(|n| w.name_reference(n).unwrap()).collect();
        assert_eq!(refs, ["Sheet1!B2", "Sheet1!B2:B4", "Sheet1!A1:B3"]);
    }

    #[test]
    fn a_named_block_feeds_statistics_and_follows_all_its_columns() {
        // T432: rows 1..2 of B and C (named right to left) on one sheet; D sums them.
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0, 30.0])).unwrap();
        let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_block("Blk", c, b, 2, 1).unwrap();
        assert_eq!(p.name_of_block(b, c, 1, 2), Some("Blk"));
        assert_eq!(p.name_of_range(b, 1, 2), None, "not the range of B alone");
        let w = p.workbook(book).unwrap();
        assert_eq!(w.named_columns("blk"), [b, c]);
        assert_eq!(w.named_value("Blk"), None);
        p.set_column_values_with(d, "col(A) + total(Blk)", None, crate::column::RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(d).unwrap(), [56.0, 57.0, 58.0]);
        // A change in either column of the block recalculates.
        let before = p.clone();
        p.column_mut(c).unwrap().numeric_mut().unwrap()[2] = 130.0;
        p.recalculate_since(&before);
        assert_eq!(p.numeric(d).unwrap()[0], 156.0);
        let before = p.clone();
        p.column_mut(b).unwrap().numeric_mut().unwrap()[1] = 0.0;
        p.recalculate_since(&before);
        assert_eq!(p.numeric(d).unwrap()[0], 154.0);
        // One column names a range again.
        p.define_block("Blk", b, b, 0, 1).unwrap();
        assert_eq!(p.name_of_range(b, 0, 1), Some("Blk"));
        let _ = a;
    }

    #[test]
    fn a_named_range_feeds_statistics_and_follows_its_column() {
        // T400: rows 2..4 of A on sheet 2 are named; a formula on sheet 1 sums them.
        let mut p = Project::new();
        let book = p.add_workbook("");
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.workbook_mut(book).unwrap().sheets.push(crate::worksheet::Worksheet::new("Data"));
        let sheet = 1;
        let a = p.add_column(book, sheet, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
        p.define_range("Mid", a, 3, 1).unwrap();
        assert_eq!(p.name_of_range(a, 1, 3), Some("Mid"));
        assert_eq!(p.name_of_cell(a, 1), None, "the range is not its first cell");
        let named = p.workbook(book).unwrap().named_cell("mid").unwrap();
        assert_eq!((named.rows(), named.is_range()), ((1, 3), true));
        assert_eq!(p.workbook(book).unwrap().named_value("Mid"), None, "a range is not one value");
        p.set_column_values_with(c, "col(A) + total(Mid)", None, crate::column::RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(c).unwrap()[..2], [10.0, 11.0]);
        let before = p.clone();
        p.column_mut(a).unwrap().numeric_mut().unwrap()[2] = 30.0;
        p.recalculate_since(&before);
        assert_eq!(p.numeric(c).unwrap()[..2], [37.0, 38.0], "the formula follows the range's column");
        // A bare range is refused; one row names a single cell again.
        assert!(p.set_column_values_with(c, "Mid * 2", None, crate::column::RecalcMode::None).is_err());
        p.define_range("Mid", a, 4, 4).unwrap();
        assert_eq!(p.workbook(book).unwrap().named_value("Mid"), Some(5.0));
        // Saved and read back with the project.
        p.define_range("Top", a, 0, 1).unwrap();
        let json = serde_json::to_string(&p.workbook(book).unwrap().names).unwrap();
        let back: Vec<NamedCell> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p.workbook(book).unwrap().names);
        let _ = b;
    }

    #[test]
    fn a_read_of_the_name_is_renamed_and_nothing_else() {
        assert_eq!(
            rename_in_formula("col(B)*rate + col(Rate) + Rate2", "Rate", "Speed"),
            "col(B)*Speed + col(Rate) + Rate2"
        );
        // Quotes, [Book] prefixes, function names, sheet names and a name after `!` stay as they are.
        assert_eq!(
            rename_in_formula("\"rate\" + [Rate]Sheet1!col(B) + rate(2) + Sheet1!rate + mean(RATE)", "rate", "Speed"),
            "\"rate\" + [Rate]Sheet1!col(B) + rate(2) + Sheet1!rate + mean(Speed)"
        );
    }

    #[test]
    fn a_name_is_renamed_in_its_formulas_and_keeps_its_place() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        p.define_name("Other", b, 0).unwrap();
        p.column_mut(c).unwrap().formula = Some("col(B)*rate + col(Rate) + Rate2".into());
        p.column_mut(c).unwrap().before_formula = Some("rate".into());
        p.workbook_mut(book).unwrap().sheets[0]
            .cell_formulas
            .push(crate::cell_formula::CellFormula::new(c, 0, "rate*2"));
        // Another workbook's formulas that read a name of the same spelling are not touched.
        let other = p.add_workbook("");
        let d = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        p.column_mut(d).unwrap().formula = Some("col(A)*rate".into());

        p.rename_name(book, "Rate", "Speed").unwrap();
        let col = p.column(c).unwrap();
        assert_eq!(col.formula.as_deref(), Some("col(B)*Speed + col(Rate) + Rate2"));
        assert_eq!(col.before_formula.as_deref(), Some("Speed"));
        assert_eq!(p.workbook(book).unwrap().sheets[0].cell_formulas[0].formula, "Speed*2");
        assert_eq!(p.column(d).unwrap().formula.as_deref(), Some("col(A)*rate"), "only this workbook");
        let names: Vec<&str> = p.workbook(book).unwrap().names.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["Speed", "Other"], "the name keeps its place");

        assert!(p.rename_name(book, "Speed", "other").is_err(), "taken in any letter case");
        assert!(p.rename_name(book, "Speed", "i").is_err());
        assert!(p.rename_name(book, "Nope", "Fine").is_err());
        assert_eq!(
            p.column(c).unwrap().formula.as_deref(),
            Some("col(B)*Speed + col(Rate) + Rate2"),
            "a refused rename changes nothing"
        );
        p.rename_name(book, "Speed", "SPEED").unwrap();
        assert_eq!(p.workbook(book).unwrap().names[0].name, "SPEED", "a change of letter case alone is allowed");
    }

    #[test]
    fn a_reference_is_read_back_as_the_name_stands_for() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        p.define_name("One", b, 1).unwrap();
        p.define_range("Two", b, 1, 3).unwrap();
        p.define_block("Three", a, b, 0, 2).unwrap();
        let w = p.workbook(book).unwrap();
        for n in &w.names {
            let text = w.name_reference(n).unwrap();
            let (x, y, r1, r2) = w.parse_name_reference(&text).unwrap();
            assert_eq!((x, y), (n.column, n.last_column.unwrap_or(n.column)), "{text}");
            assert_eq!((r1.min(r2), r1.max(r2)), n.rows(), "{text}");
        }
        assert_eq!(w.parse_name_reference("b2").unwrap(), (b, b, 1, 1), "the active sheet; letter case ignored");
        assert!(w.parse_name_reference("Sheet1!Z1").is_err());
        assert!(w.parse_name_reference("Sheet1!B0").is_err());
        assert!(w.parse_name_reference("Data!B2").is_err(), "no such sheet");
        assert!(w.parse_name_reference("Sheet1!B2:B3:B4").is_err());
    }

    #[test]
    fn a_name_moved_to_other_cells_recalculates_the_formulas_that_read_it() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        p.set_column_values_with(c, "col(A) * rate", None, crate::column::RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(c).unwrap(), [1.0, 2.0, 3.0]);
        let before = p.clone();
        p.redefine_name(book, "Rate", "Sheet1!A2").unwrap();
        p.recalculate_since(&before);
        assert_eq!(p.numeric(c).unwrap(), [2.0, 4.0, 6.0], "the name now reads A2");
        // A reference into the column whose formula reads the name is refused, and nothing changes.
        assert!(p.redefine_name(book, "Rate", "Sheet1!B1").is_err());
        assert!(p.redefine_name(book, "Rate", "Sheet1!Q1").is_err(), "a missing column");
        assert_eq!(p.workbook(book).unwrap().named_cell("Rate").unwrap().row, 1);
    }

    #[test]
    fn a_change_of_name_and_reference_is_checked_before_anything_changes() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        p.define_name("Other", b, 0).unwrap();
        p.set_column_values_with(c, "col(A) * rate", None, crate::column::RecalcMode::Auto).unwrap();
        let before = p.clone();
        assert!(p.change_name(book, "Rate", "Speed", "Sheet1!Z9").is_err());
        assert!(p.change_name(book, "Rate", "Other", "Sheet1!A2").is_err(), "the new name is taken");
        assert_eq!(p, before, "a refused change leaves the workbook as it was");

        p.change_name(book, "Rate", "Speed", "Sheet1!A3").unwrap();
        p.recalculate_since(&before);
        let w = p.workbook(book).unwrap();
        assert_eq!(w.name_reference(w.named_cell("Speed").unwrap()).as_deref(), Some("Sheet1!A3"));
        assert_eq!(p.column(c).unwrap().formula.as_deref(), Some("col(A) * Speed"));
        assert_eq!(p.numeric(c).unwrap(), [3.0, 6.0, 9.0], "the formula reads the new cell at once");
    }
}

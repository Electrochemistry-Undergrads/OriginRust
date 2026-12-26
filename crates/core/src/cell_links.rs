//! Cell links (Edit > Paste Link, Paste Link Transpose, Remove Links; T211, ADR 0014): a worksheet
//! cell that takes the value of another cell of the project. The link is a record on the target sheet;
//! [`Project::refresh_cell_links`] copies each source value into its target cell, and
//! [`Project::follow_edit`] runs it, with everything else that follows an edit, inside every edit's undo step.

use crate::column::{Column, ColumnData};
use crate::ids::ColumnId;
use crate::project::{Project, Window};
use crate::row_moves::Moves;
use crate::worksheet::Worksheet;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// A linked cell: the cell of `column` at `row` shows the cell of `source` at `source_row`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellLink {
    pub column: ColumnId,
    pub row: usize,
    pub source: ColumnId,
    pub source_row: usize,
}

/// A cell's value as a link copies it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Value {
    Number(f64),
    Text(String),
}

pub(crate) fn read(c: &Column, row: usize) -> Value {
    if let Some(t) = c.data.text_cell(row) {
        return Value::Text(t.to_string());
    }
    match &c.data {
        ColumnData::Numeric(v) => Value::Number(v.get(row).copied().unwrap_or(f64::NAN)),
        ColumnData::Mixed { numbers, .. } => Value::Number(numbers.get(row).copied().unwrap_or(f64::NAN)),
        ColumnData::Text(v) => Value::Text(v.get(row).cloned().unwrap_or_default()),
    }
}

/// The same number bit for bit, or the same text. All missing values are one: a calculation can store another NaN
/// than the one read past a column's end.
pub(crate) fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => x.to_bits() == y.to_bits() || (x.is_nan() && y.is_nan()),
        (a, b) => a == b,
    }
}

/// Whether an edit wrote another value into the cell `old` had at its row and `new` has at its row now. A column
/// that only changed its type (Column Properties) has the same cells: its texts are the numbers it showed, a text
/// that reads as a number (007, 1e3) is that number, and a text that is no number is missing.
pub(crate) fn written(old: (&Column, usize), new: (&Column, usize)) -> bool {
    if old.0.storage() == new.0.storage() {
        return !same(&read(old.0, old.1), &read(new.0, new.1));
    }
    if new.0.is_blank_at(new.1) {
        return false;
    }
    let text = old.0.cell_text(old.1);
    let same_number = match read(new.0, new.1) {
        Value::Number(x) => text.trim().parse::<f64>().is_ok_and(|o| o == x),
        Value::Text(_) => false,
    };
    !same_number && text.trim() != new.0.cell_text(new.1).trim()
}

/// Writes `value` into a cell; false when the cell's value did not change (a text that a numeric column
/// cannot hold stays a missing value).
pub(crate) fn write(c: &mut Column, row: usize, value: &Value) -> bool {
    let before = read(c, row);
    let value = taken(c, value.clone());
    if same(&before, &value) {
        return false;
    }
    write_value(c, row, &value);
    !same(&before, &read(c, row))
}

/// `value` as a cell of `column` takes it. In a Text & Numeric column a text that is a number in its ordinary
/// spelling ([`plain_number`]) is that number, so calculations read it, and in a date column so is a date or a time,
/// as if typed. The column's display format changes nothing else.
fn taken(column: &Column, value: Value) -> Value {
    let (ColumnData::Mixed { .. }, Value::Text(t)) = (&column.data, &value) else { return value };
    let date = || {
        let is_date = column.format.is_date_time() && t.parse::<f64>().is_err();
        is_date.then(|| crate::datetime::parse(t, Default::default())).flatten().map(|d| d.value)
    };
    plain_number(t).or_else(date).map_or(value, Value::Number)
}

/// The number `t` spells, unless it looks like a code: a sign, digits, a decimal point and an exponent (`1e-05`,
/// `1E15`), with no leading zero that says nothing (`007`) and no spaces.
fn plain_number(t: &str) -> Option<f64> {
    let unsigned = t.strip_prefix(['-', '+']).unwrap_or(t);
    let mantissa = unsigned.split_once(['e', 'E']).map_or(unsigned, |(m, _)| m);
    let zero_led = mantissa.len() > 1 && mantissa.starts_with('0') && !mantissa.starts_with("0.");
    let digits = mantissa.starts_with(|c: char| c.is_ascii_digit() || c == '.');
    if zero_led || !digits {
        return None;
    }
    t.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// [`write`] for the result of a cell formula. A result that is no value shows "--", also in a cell that shows
/// nothing so far: an empty one of a Text & Numeric column (a pasted formula starts so) or one past the column's end.
pub(crate) fn write_result(c: &mut Column, row: usize, value: &Value) -> bool {
    let missing = matches!(value, Value::Number(x) if x.is_nan());
    if missing && !matches!(c.data, ColumnData::Text(_)) && c.cell_text(row).is_empty() {
        write_value(c, row, value);
        // Still nothing to see: no change, or the passes would never settle.
        return !c.cell_text(row).is_empty();
    }
    write(c, row, value)
}

fn write_value(c: &mut Column, row: usize, value: &Value) {
    match (&mut c.data, value) {
        (ColumnData::Numeric(v), Value::Number(x)) => {
            let v = Arc::make_mut(v);
            if row >= v.len() {
                v.resize(row + 1, f64::NAN);
            }
            v[row] = *x;
        }
        (ColumnData::Mixed { numbers, texts }, Value::Number(x)) => {
            let numbers = Arc::make_mut(numbers);
            if row >= numbers.len() {
                numbers.resize(row + 1, f64::NAN);
            }
            numbers[row] = *x;
            if texts.contains_key(&row) {
                Arc::make_mut(texts).remove(&row);
            }
        }
        (ColumnData::Text(_), Value::Number(x)) => {
            let text = if x.is_finite() { format!("{x}") } else { String::new() };
            c.set_cell_text(row, &text);
        }
        // The same text, also one that reads as a number (007) or as nothing (nan): it was typed elsewhere.
        (ColumnData::Mixed { numbers, texts }, Value::Text(t)) if !t.is_empty() => {
            let numbers = Arc::make_mut(numbers);
            if row >= numbers.len() {
                numbers.resize(row + 1, f64::NAN);
            }
            numbers[row] = f64::NAN;
            Arc::make_mut(texts).insert(row, t.clone());
        }
        (_, Value::Text(t)) => {
            c.set_cell_text(row, t);
        }
    }
}

/// The value the cell gets when `value` is written into `column`.
pub(crate) fn converted(column: &Column, value: Value) -> Value {
    let value = taken(column, value);
    let empty = match (&column.data, &value) {
        (ColumnData::Numeric(_) | ColumnData::Mixed { .. }, Value::Number(_))
        | (ColumnData::Text(_), Value::Text(_)) => {
            return value;
        }
        (ColumnData::Numeric(_), _) => ColumnData::numeric(Vec::new()),
        (ColumnData::Text(_), _) => ColumnData::text(Vec::new()),
        (ColumnData::Mixed { .. }, _) => ColumnData::mixed_numbers(Vec::new()),
    };
    let mut one = Column::new(column.id, "", column.designation, empty);
    one.format = column.format;
    write_value(&mut one, 0, &value);
    read(&one, 0)
}

/// Cells by their column and row.
pub(crate) type CellSet = HashSet<(ColumnId, usize)>;

impl Worksheet {
    /// The link of a cell (T211).
    pub fn cell_link(&self, column: ColumnId, row: usize) -> Option<CellLink> {
        self.cell_links.iter().find(|l| l.column == column && l.row == row).copied()
    }

    /// Links a cell to a source cell, replacing its link; `None` drops the link (the value stays). A cell that gets a
    /// link loses its formula.
    pub fn set_cell_link(&mut self, column: ColumnId, row: usize, source: Option<(ColumnId, usize)>) {
        self.cell_links.retain(|l| !(l.column == column && l.row == row));
        if let Some((source, source_row)) = source {
            self.cell_formulas.retain(|f| !(f.column == column && f.row == row));
            self.cell_links.push(CellLink { column, row, source, source_row });
        }
    }

    /// [`Worksheet::set_cell_link`] for many cells at once (Paste Link).
    pub fn set_cell_links(&mut self, links: Vec<CellLink>) {
        let cells: CellSet = links.iter().map(|l| (l.column, l.row)).collect();
        self.cell_links.retain(|l| !cells.contains(&(l.column, l.row)));
        self.cell_formulas.retain(|f| !cells.contains(&(f.column, f.row)));
        self.cell_links.extend(links);
    }

    /// Remove Links: drops the links of the cells of `columns` in `rows` (all rows with `None`).
    /// Returns how many links went.
    pub fn remove_cell_links(&mut self, columns: &[ColumnId], rows: Option<std::ops::Range<usize>>) -> usize {
        let before = self.cell_links.len();
        self.cell_links.retain(|l| !(columns.contains(&l.column) && rows.as_ref().is_none_or(|r| r.contains(&l.row))));
        before - self.cell_links.len()
    }

    /// Follows new column ids for the target and source columns; a link whose target or source column
    /// the map drops is dropped (so a sheet copied on its own loses links to other sheets). Called
    /// through [`Worksheet::remap_note_columns`].
    pub(crate) fn remap_cell_link_columns(&mut self, map: &dyn Fn(ColumnId) -> Option<ColumnId>) {
        self.cell_links.retain_mut(|l| match (map(l.column), map(l.source)) {
            (Some(c), Some(s)) => {
                l.column = c;
                l.source = s;
                true
            }
            _ => false,
        });
    }
}

impl Project {
    /// Every column by its id, for the many look-ups of a project with links.
    pub(crate) fn columns_by_id(&self) -> HashMap<ColumnId, &Column> {
        self.sheets().flat_map(|s| &s.columns).map(|c| (c.id, c)).collect()
    }

    pub(crate) fn sheets(&self) -> impl Iterator<Item = &Worksheet> {
        self.workbooks().flat_map(|b| &b.sheets)
    }

    pub(crate) fn has_cell_links(&self) -> bool {
        self.sheets().any(|s| !s.cell_links.is_empty())
    }

    /// Ends every link whose source column was there `before` the edit and is gone now, whichever way it went
    /// (another file imported into the sheet, an analysis with fewer results). The cell keeps its value. A link of
    /// an old file that never had its source stays as it is. Returns how many ended.
    pub(crate) fn end_links_without_source(&mut self, before: &Project) -> usize {
        if !self.has_cell_links() {
            return 0;
        }
        let gone: HashSet<ColumnId> = {
            let (old, new) = (before.columns_by_id(), self.columns_by_id());
            let sources = self.sheets().flat_map(|s| &s.cell_links).map(|l| l.source);
            sources.filter(|c| old.contains_key(c) && !new.contains_key(c)).collect()
        };
        let mut ended = 0;
        if !gone.is_empty() {
            for w in &mut self.windows {
                let Window::Workbook(b) = w else { continue };
                for s in &mut b.sheets {
                    let count = s.cell_links.len();
                    s.cell_links.retain(|l| !gone.contains(&l.source));
                    ended += count - s.cell_links.len();
                }
            }
        }
        ended
    }

    /// Copies every linked cell's source value into it (T211), along a chain of linked cells from its first source.
    /// Returns true when a cell changed. A link whose source column is gone leaves its cell as it is, and so do links
    /// that go round in a circle.
    pub fn refresh_cell_links(&mut self) -> bool {
        !self.refresh_links_except(&CellSet::new()).is_empty()
    }

    /// [`Project::refresh_cell_links`] without the links of the cells `still`; returns the cells that changed.
    pub(crate) fn refresh_links_except(&mut self, still: &CellSet) -> CellSet {
        if !self.has_cell_links() {
            return CellSet::new();
        }
        let columns = self.columns_by_id();
        let links: Vec<(CellLink, &Column, &Column)> = self
            .sheets()
            .flat_map(|s| &s.cell_links)
            .filter(|l| !still.contains(&(l.column, l.row)))
            .filter_map(|l| Some((*l, *columns.get(&l.column)?, *columns.get(&l.source)?)))
            .collect();
        let at: HashMap<(ColumnId, usize), usize> =
            links.iter().enumerate().map(|(i, (l, ..))| ((l.column, l.row), i)).collect();
        let mut values: Vec<Option<Value>> = vec![None; links.len()];
        // The links from one cell on towards its first source, and which of them are on this way.
        let mut way = Vec::new();
        let mut on_way = vec![false; links.len()];
        for first in 0..links.len() {
            let mut next = Some(first);
            let mut value = None;
            while let Some(i) = next {
                if values[i].is_some() {
                    value.clone_from(&values[i]);
                    break;
                }
                let (l, target, source) = links[i];
                if on_way[i] {
                    // A circle: its cells keep their values.
                    let start = way.iter().position(|w| *w == i).unwrap_or(0);
                    for k in way.drain(start..) {
                        let (l, target, _): (CellLink, &Column, &Column) = links[k];
                        values[k] = Some(read(target, l.row));
                    }
                    value = Some(read(target, l.row));
                    break;
                }
                on_way[i] = true;
                way.push(i);
                next = at.get(&(l.source, l.source_row)).copied();
                if next.is_none() {
                    value = Some(read(source, l.source_row));
                }
            }
            while let Some(i) = way.pop() {
                value = value.map(|v| converted(links[i].1, v));
                values[i].clone_from(&value);
            }
        }
        let updates = links
            .iter()
            .zip(values)
            .filter_map(|((l, target, _), value)| {
                let value = value.filter(|v| !same(v, &read(target, l.row)))?;
                Some((l.column, l.row, value))
            })
            .collect();
        drop(columns);
        self.write_cells(updates)
    }

    /// Writes values into cells; returns the cells that changed.
    pub(crate) fn write_cells(&mut self, cells: Vec<(ColumnId, usize, Value)>) -> CellSet {
        let mut changed = CellSet::new();
        let mut of: HashMap<ColumnId, Vec<(usize, Value)>> = HashMap::new();
        for (column, row, value) in cells {
            of.entry(column).or_default().push((row, value));
        }
        if of.is_empty() {
            return changed;
        }
        let formulas: CellSet = self.sheets().flat_map(|s| &s.cell_formulas).map(|f| (f.column, f.row)).collect();
        for c in self.sheets_mut().flat_map(|s| &mut s.columns) {
            for (row, value) in of.remove(&c.id).unwrap_or_default() {
                let put = if formulas.contains(&(c.id, row)) { write_result } else { write };
                if put(c, row, &value) {
                    changed.insert((c.id, row));
                }
            }
        }
        changed
    }

    /// After an edit of `before` that moved rows by `moves`, and before the links are refreshed: every link that
    /// was there follows its source cell to its new row. The target cells have moved with their rows already.
    ///
    /// A link ends when its source cell or column was deleted, and when the edit itself wrote another value into
    /// the linked cell (typing, Fill, Replace, a formula for the column); the cell keeps its value both ways.
    /// Returns how many ended because their source went.
    pub(crate) fn follow_cell_links(&mut self, before: &Project, moves: &Moves) -> usize {
        if before.sheets().all(|s| s.cell_links.is_empty()) {
            return 0;
        }
        let (old, new) = (before.columns_by_id(), self.columns_by_id());
        let links: HashMap<(ColumnId, usize), CellLink> =
            self.sheets().flat_map(|s| &s.cell_links).map(|l| ((l.column, l.row), *l)).collect();
        let mut ended = 0;
        // The links that change, by their cell: the new source row, or none when the link ends.
        let mut follow: HashMap<(ColumnId, usize), Option<usize>> = HashMap::new();
        for l in before.sheets().flat_map(|s| &s.cell_links) {
            let (Some(target), Some(row)) = (new.get(&l.column), moves.row(l.column, l.row)) else { continue };
            let now = links.get(&(l.column, row));
            if now.is_none() && old.contains_key(&l.source) && !new.contains_key(&l.source) {
                ended += 1;
            }
            if now.is_none_or(|n| (n.source, n.source_row) != (l.source, l.source_row)) {
                continue;
            }
            let written = old.get(&l.column).is_some_and(|c| written((c, l.row), (target, row)));
            let source_row = moves.source_row(self, l.source, l.source_row).filter(|_| !written);
            ended += usize::from(source_row.is_none() && !written);
            if source_row != Some(l.source_row) {
                follow.insert((l.column, row), source_row);
            }
        }
        if !follow.is_empty() {
            for w in &mut self.windows {
                let Window::Workbook(b) = w else { continue };
                for s in &mut b.sheets {
                    s.cell_links.retain_mut(|l| match follow.get(&(l.column, l.row)) {
                        Some(Some(row)) => {
                            l.source_row = *row;
                            true
                        }
                        Some(None) => false,
                        None => true,
                    });
                }
            }
        }
        ended
    }

    /// Drops the link of one cell (typing into a linked cell, T211).
    pub fn drop_cell_link(&mut self, column: ColumnId, row: usize) {
        for w in &mut self.windows {
            if let Window::Workbook(b) = w
                && let Some(s) = b.sheets.iter_mut().find(|s| s.column(column).is_some())
            {
                s.set_cell_link(column, row, None);
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::Designation;
    use crate::history::Document;

    fn book() -> (Project, crate::WindowId, ColumnId, ColumnId, ColumnId) {
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        let a = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.5, 2.5, 3.5])).unwrap();
        let t = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["x".into(), "y".into()])).unwrap();
        let target = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        (p, b, a, t, target)
    }

    #[test]
    fn linked_cells_take_numbers_and_text_and_follow_their_source() {
        let (mut p, b, a, t, target) = book();
        let s = &mut p.workbook_mut(b).unwrap().sheets[0];
        s.set_cell_link(target, 0, Some((a, 1)));
        s.set_cell_link(target, 1, Some((t, 0)));
        assert!(p.refresh_cell_links());
        assert!(!p.refresh_cell_links(), "nothing changes the second time");
        let c = p.column(target).unwrap();
        assert_eq!(c.numeric().unwrap()[0], 2.5);
        assert!(
            c.numeric().unwrap().get(1).is_none_or(|v| v.is_nan()),
            "text into a numeric column is a missing value"
        );
        p.column_mut(a).unwrap().set_cell_text(1, "9");
        assert!(p.refresh_cell_links());
        assert_eq!(p.column(target).unwrap().numeric().unwrap()[0], 9.0);
    }

    #[test]
    fn remove_links_keeps_the_values_and_deleted_columns_drop_links() {
        let (mut p, b, a, _, target) = book();
        let s = &mut p.workbook_mut(b).unwrap().sheets[0];
        s.set_cell_link(target, 0, Some((a, 0)));
        s.set_cell_link(target, 1, Some((a, 1)));
        p.refresh_cell_links();
        let s = &mut p.workbook_mut(b).unwrap().sheets[0];
        assert_eq!(s.remove_cell_links(&[target], Some(0..1)), 1);
        assert!(s.cell_link(target, 0).is_none() && s.cell_link(target, 1).is_some());
        p.column_mut(a).unwrap().set_cell_text(0, "7");
        p.refresh_cell_links();
        assert_eq!(p.column(target).unwrap().numeric().unwrap()[0], 1.5, "an unlinked cell keeps its value");
        let s = &mut p.workbook_mut(b).unwrap().sheets[0];
        s.remap_note_columns(&|c| (c != a).then_some(c));
        assert!(s.cell_links.is_empty(), "a deleted source column within the sheet drops the link");
        let json = serde_json::to_string(&p.workbook(b).unwrap().sheets[0]).unwrap();
        assert!(!json.contains("cell_links"), "no links, nothing written");
    }

    /// Book1 has x 3, 1, 2 and y 30, 10, 20; Book2 has the user's own 9 to 6 and 1001 to 1004, of which the
    /// second is linked to y's second (10).
    struct Linked {
        doc: Document,
        source: crate::WindowId,
        target: crate::WindowId,
        x: ColumnId,
        y: ColumnId,
        own: ColumnId,
        linked: ColumnId,
    }

    fn linked() -> Linked {
        let mut p = Project::new();
        let source = p.add_workbook("");
        let mut add = |b, v: &[f64]| p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
        let (x, y) = (add(source, &[3.0, 1.0, 2.0]), add(source, &[30.0, 10.0, 20.0]));
        let target = p.add_workbook("");
        let mut add = |b, v: &[f64]| p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
        let (own, linked) = (add(target, &[9.0, 8.0, 7.0, 6.0]), add(target, &[1001.0, 1002.0, 1003.0, 1004.0]));
        let mut doc = Document::new(p);
        doc.apply("Paste Link", |p| {
            p.workbook_mut(target).unwrap().sheets[0].set_cell_link(linked, 1, Some((y, 1)));
        });
        let s = Linked { doc, source, target, x, y, own, linked };
        assert_eq!(s.numbers(linked), "1001 10 1003 1004");
        s
    }

    impl Linked {
        fn numbers(&self, c: ColumnId) -> String {
            let v = self.doc.project().column(c).unwrap().numeric().unwrap();
            v.iter().map(|x| format!("{x}")).collect::<Vec<_>>().join(" ")
        }

        fn links(&self) -> Vec<CellLink> {
            self.doc.project().workbook(self.target).unwrap().sheets[0].cell_links.clone()
        }

        /// Undo and redo give back the project before and after the last step.
        fn undo_and_redo(&mut self) {
            let after = self.doc.project().clone();
            self.doc.undo();
            assert_eq!(self.numbers(self.linked), "1001 10 1003 1004");
            assert_eq!((self.links()[0].row, self.links()[0].source_row), (1, 1));
            self.doc.redo();
            assert!(self.doc.project() == &after);
        }
    }

    /// The linked cell moves with its row and never writes over the cells of the user.
    #[test]
    fn a_linked_cell_moves_with_its_row() {
        type Edit = fn(&mut Project, &Linked2);
        struct Linked2 {
            book: crate::WindowId,
            own: ColumnId,
            linked: ColumnId,
        }
        let cases: [(&str, Edit, &str, Option<usize>); 9] = [
            ("insert", |p, s| _ = p.insert_rows(s.book, 0, &[0, 1], 0, 1), "NaN 1001 10 1003 1004", Some(2)),
            ("insert below", |p, s| _ = p.insert_rows(s.book, 0, &[0, 1], 2, 1), "1001 10 NaN 1003 1004", Some(1)),
            ("insert elsewhere", |p, s| _ = p.insert_rows(s.book, 0, &[0], 0, 1), "1001 10 1003 1004", Some(1)),
            ("delete above", |p, s| _ = p.delete_rows(s.book, 0, &[0, 1], 0..1), "10 1003 1004", Some(0)),
            ("delete it", |p, s| _ = p.delete_rows(s.book, 0, &[0, 1], 1..2), "1001 1003 1004", None),
            ("sort", |p, s| p.sort_sheet(s.book, 0, s.own, false).unwrap(), "1004 1003 10 1001", Some(2)),
            ("sort alone", |p, s| p.sort_columns(s.book, 0, &[s.linked], true).unwrap(), "1004 1003 1001 10", Some(3)),
            ("reverse", |p, s| _ = p.reverse_columns(&[s.linked]), "1004 1003 10 1001", Some(2)),
            ("filter", |p, s| _ = p.filter_sheet(s.book, 0, "col(A)<9", false).unwrap(), "10 1003 1004", Some(0)),
        ];
        for (name, edit, want, row) in cases {
            let mut s = linked();
            let at = Linked2 { book: s.target, own: s.own, linked: s.linked };
            s.doc.apply(name, |p| edit(p, &at));
            assert_eq!(s.numbers(s.linked), want, "{name}");
            assert_eq!(s.links().first().map(|l| l.row), row, "{name}");
            assert_eq!(s.doc.take_ended_links(), 0, "{name}: the source is still there");
            s.undo_and_redo();
            // It still follows its source, and nothing else changes.
            s.doc.apply("source", |p| p.column_mut(s.y).unwrap().set_cell_text(1, "55"));
            let want: Vec<&str> = want.split(' ').map(|v| if v == "10" { "55" } else { v }).collect();
            assert_eq!(s.numbers(s.linked), want.join(" "), "{name}");
        }
        let mut s = linked();
        s.doc.edit("filter", |p| p.filter_sheet(s.target, 0, "col(A)<8", false)).unwrap();
        assert_eq!((s.numbers(s.linked).as_str(), s.links().len()), ("1003 1004", 0), "filtered out with its row");
    }

    /// The source cell keeps its link when its row moves; when it goes, the link ends with its last value.
    #[test]
    fn a_link_follows_its_source_cell_and_ends_with_it() {
        type Edit = fn(&mut Project, crate::WindowId, ColumnId, ColumnId);
        let cases: [(&str, Edit, Option<usize>); 9] = [
            ("insert", |p, b, _, _| _ = p.insert_rows(b, 0, &[0, 1], 0, 2), Some(3)),
            ("insert elsewhere", |p, b, _, _| _ = p.insert_rows(b, 0, &[0], 0, 2), Some(1)),
            ("delete above", |p, b, _, _| _ = p.delete_rows(b, 0, &[0, 1], 0..1), Some(0)),
            ("delete it", |p, b, _, _| _ = p.delete_rows(b, 0, &[0, 1], 1..2), None),
            ("sort", |p, b, x, _| p.sort_sheet(b, 0, x, false).unwrap(), Some(0)),
            (
                "nested sort",
                |p, b, x, _| {
                    let key = crate::sheetops::SortKey { column: x, descending: false };
                    p.sort_nested(b, 0, &[key], &[]).unwrap()
                },
                Some(0),
            ),
            ("reverse", |p, _, _, y| _ = p.reverse_columns(&[y]), Some(1)),
            ("filter", |p, b, _, _| _ = p.filter_sheet(b, 0, "col(B)<25", false).unwrap(), Some(0)),
            ("filtered out", |p, b, _, _| _ = p.filter_sheet(b, 0, "col(B)>15", false).unwrap(), None),
        ];
        for (name, edit, row) in cases {
            let mut s = linked();
            let (b, x, y) = (s.source, s.x, s.y);
            s.doc.apply(name, |p| edit(p, b, x, y));
            assert_eq!(s.numbers(s.linked), "1001 10 1003 1004", "{name}");
            assert_eq!(s.links().first().map(|l| l.source_row), row, "{name}");
            assert_eq!(s.doc.take_ended_links(), usize::from(row.is_none()), "{name}");
            s.undo_and_redo();
        }
        // A deleted source column is told in the same way.
        let mut s = linked();
        let y = s.y;
        s.doc.apply("Delete columns", |p| {
            for w in &mut p.windows {
                let Window::Workbook(b) = w else { continue };
                b.sheets[0].columns.retain(|c| c.id != y);
                b.sheets[0].remap_note_columns(&|c| (c != y).then_some(c));
            }
        });
        assert_eq!((s.numbers(s.linked).as_str(), s.links().len()), ("1001 10 1003 1004", 0));
        assert_eq!(s.doc.take_ended_links(), 1);
        assert_eq!(s.doc.take_ended_links(), 0, "told once");
        s.undo_and_redo();
    }

    /// The source is a mirror and a calculated column: they have no rows of their own that move.
    #[test]
    fn a_link_to_a_mirror_or_a_calculated_column_follows_what_it_shows() {
        let mut s = linked();
        let (b, k, x, y, linked) = (s.source, s.target, s.x, s.y, s.linked);
        let (mirror, calculated) = s.doc.apply("more", |p| {
            let at = p.mirror_sheet(b, 0).unwrap();
            let mirror = p.workbook(b).unwrap().sheets[at].columns[1].id;
            let d = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
            let c = p.column_mut(d).unwrap();
            c.formula = Some("col(B)*2".into());
            c.recalc = crate::column::RecalcMode::Auto;
            p.recalculate(d).unwrap();
            (mirror, d)
        });
        s.doc.apply("links", |p| {
            let sheet = &mut p.workbook_mut(k).unwrap().sheets[0];
            sheet.set_cell_link(linked, 0, Some((mirror, 1)));
            sheet.set_cell_link(linked, 2, Some((calculated, 1)));
        });
        assert_eq!(s.numbers(linked), "10 10 20 1004");
        s.doc.apply("insert", |p| p.insert_rows(b, 0, &[0, 1, 2], 0, 1));
        assert_eq!(s.numbers(linked), "10 10 20 1004", "row inserted");
        s.doc.edit("sort", |p| p.sort_sheet(b, 0, x, true)).unwrap();
        assert_eq!(s.numbers(linked), "10 10 20 1004", "sorted");
        let row = s.doc.project().column(y).unwrap().numeric().unwrap().iter().position(|v| *v == 10.0).unwrap();
        s.doc.apply("delete", |p| p.delete_rows(b, 0, &[0, 1, 2], row..row + 1));
        assert_eq!(s.numbers(linked), "10 10 20 1004", "its row deleted");
        assert_eq!((s.links().len(), s.doc.take_ended_links()), (0, 3));
    }

    /// What is calculated from a linked cell is right after rows of its source moved, also when the source is itself
    /// calculated or a mirror and so has the values of the old rows for a while.
    #[test]
    fn what_is_calculated_from_a_linked_cell_follows_when_rows_move() {
        type Edit = fn(&mut Project, crate::WindowId, ColumnId);
        let edits: [(&str, Edit); 5] = [
            ("insert", |p, b, _| _ = p.insert_rows(b, 0, &[0, 1], 0, 1)),
            ("delete", |p, b, _| _ = p.delete_rows(b, 0, &[0, 1], 0..1)),
            ("sort", |p, b, x| p.sort_sheet(b, 0, x, true).unwrap()),
            ("filter", |p, b, _| _ = p.filter_sheet(b, 0, "col(A)<3", false).unwrap()),
            ("value", |p, _, x| _ = p.column_mut(x).unwrap().set_cell_text(0, "8")),
        ];
        for mirror_source in [false, true] {
            for (name, edit) in edits {
                let mut s = linked();
                let (b, k, x, y, linked) = (s.source, s.target, s.x, s.y, s.linked);
                let doubled = |p: &mut Project, book, of: &str| {
                    let id = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
                    let c = p.column_mut(id).unwrap();
                    c.formula = Some(format!("{of}*2"));
                    c.recalc = crate::column::RecalcMode::Auto;
                    p.recalculate(id).unwrap();
                    id
                };
                let (source, result, mirrored, smoothed) = s.doc.apply("more", |p| {
                    let source = if mirror_source {
                        let at = p.mirror_sheet(b, 0).unwrap();
                        p.workbook(b).unwrap().sheets[at].columns[1].id
                    } else {
                        doubled(p, b, "col(B)")
                    };
                    let result = doubled(p, k, "col(B)");
                    let at = p.mirror_sheet(k, 0).unwrap();
                    let mirrored = p.workbook(k).unwrap().sheets[at].columns[1].id;
                    use crate::analysis::*;
                    let method = SmoothMethod::AdjacentAveraging { weighted: false };
                    let tool = Tool::Smooth(SmoothOptions { method, npts: 1, boundary: Boundary::None });
                    let request = Request { columns: vec![linked], rows: RowRange::All, tool };
                    let mode = crate::column::RecalcMode::Auto;
                    let report = p.analyze_linked(&request, &OutputTarget::NextToInput, mode).unwrap();
                    (source, result, mirrored, report.new_columns[0])
                });
                s.doc.apply("link", |p| {
                    p.workbook_mut(k).unwrap().sheets[0].set_cell_link(linked, 1, Some((source, 1)));
                });
                let check = |s: &Linked, value: f64, when: &str| {
                    let at = |c| s.doc.project().column(c).unwrap().numeric().unwrap()[1];
                    let got = [at(linked), at(result), at(mirrored), at(smoothed)];
                    assert_eq!(got, [value, value * 2.0, value, value], "{when} (mirror: {mirror_source})");
                };
                let factor = if mirror_source { 1.0 } else { 2.0 };
                check(&s, 10.0 * factor, "linked");
                s.doc.apply(name, |p| edit(p, b, x));
                check(&s, 10.0 * factor, name);
                let row = s.doc.project().column(y).unwrap().numeric().unwrap().iter().position(|v| *v == 10.0);
                s.doc.apply("source", |p| p.column_mut(y).unwrap().set_cell_text(row.unwrap(), "11"));
                check(&s, 11.0 * factor, "source changed");
            }
        }
    }

    /// The source column goes without a deletion by the user, as when a file is imported over its sheet.
    #[test]
    fn a_link_ends_when_its_source_column_is_replaced() {
        let mut s = linked();
        let b = s.source;
        s.doc.apply("import", |p| {
            let mut other = Project::new();
            let o = other.add_workbook("");
            let sheet = other.workbook(o).unwrap().sheets[0].clone();
            p.workbook_mut(b).unwrap().sheets[0] = sheet;
        });
        assert_eq!((s.numbers(s.linked).as_str(), s.links().len()), ("1001 10 1003 1004", 0));
        assert_eq!(s.doc.take_ended_links(), 1);
        s.undo_and_redo();
    }

    /// A missing value stays the same missing value when the column's empty end is cut off.
    #[test]
    fn a_linked_missing_value_keeps_its_link() {
        let mut s = linked();
        let (k, c, y) = (s.target, s.linked, s.y);
        s.doc.apply("root of a negative number", |p| {
            p.workbook_mut(k).unwrap().sheets[0].clear_cells(&[1], 2..4);
            let ColumnData::Numeric(v) = &mut p.column_mut(y).unwrap().data else { unreachable!() };
            Arc::make_mut(v)[1] = f64::from_bits(0xfff8_0000_0000_0000);
        });
        s.doc.apply("clear another cell", |p| p.workbook_mut(k).unwrap().sheets[0].clear_cells(&[1], 0..1));
        assert_eq!(s.links().len(), 1);
        s.doc.apply("source", |p| p.column_mut(y).unwrap().set_cell_text(1, "55"));
        assert_eq!(s.numbers(c), "NaN 55");
    }

    /// What the user writes into a linked cell stays, however it is written.
    #[test]
    fn writing_into_a_linked_cell_ends_its_link() {
        type Edit = fn(&mut Project, crate::WindowId, ColumnId);
        let cases: [(&str, Edit, &str); 5] = [
            ("paste", |p, b, _| _ = p.paste_text(b, 0, 1, 0, "5\n6").unwrap(), "5 6 1003 1004"),
            ("paste its value", |p, b, _| _ = p.paste_text(b, 0, 1, 1, "10").unwrap(), "1001 10 1003 1004"),
            ("clear", |p, b, _| _ = p.workbook_mut(b).unwrap().sheets[0].clear_cells(&[1], 1..2), "1001 NaN 1003 1004"),
            ("clear sheet", |p, b, _| _ = p.clear_sheet(b, 0), ""),
            (
                "fill",
                |p, _, c| {
                    for r in 0..3 {
                        p.column_mut(c).unwrap().set_cell_text(r, "7");
                    }
                },
                "7 7 7 1004",
            ),
        ];
        for (name, edit, want) in cases {
            let mut s = linked();
            let (k, c, y) = (s.target, s.linked, s.y);
            s.doc.apply(name, |p| edit(p, k, c));
            assert_eq!((s.numbers(c).as_str(), s.links().len()), (want, 0), "{name}");
            s.undo_and_redo();
            s.doc.apply("source", |p| p.column_mut(y).unwrap().set_cell_text(1, "55"));
            assert_eq!(s.numbers(c), want, "{name}: no longer linked");
        }
        // Another type or format for the column writes nothing.
        let mut s = linked();
        let (c, y) = (s.linked, s.y);
        s.doc.apply("type", |p| p.column_mut(c).unwrap().convert_storage(crate::column::Storage::Text));
        assert_eq!(s.links().len(), 1);
        s.doc.apply("source", |p| p.column_mut(y).unwrap().set_cell_text(1, "55"));
        assert_eq!(s.doc.project().column(c).unwrap().cell_text(1), "55");
        for (text, number) in [("007", 7.0), ("1e3", 1000.0), ("2.50", 2.5)] {
            let mut s = linked();
            let (c, y) = (s.linked, s.y);
            s.doc.apply("texts", |p| {
                for id in [c, y] {
                    p.column_mut(id).unwrap().convert_storage(crate::column::Storage::Text);
                }
                p.column_mut(y).unwrap().set_cell_text(1, text);
            });
            assert_eq!(s.doc.project().column(c).unwrap().cell_text(1), text);
            s.doc.apply("type", |p| p.column_mut(c).unwrap().convert_storage(crate::column::Storage::Numeric));
            assert_eq!((s.doc.project().column(c).unwrap().numeric().unwrap()[1], s.links().len()), (number, 1));
        }
        // A copy of the sheet without data does not write into the original.
        let mut s = linked();
        let (k, c, y) = (s.target, s.linked, s.y);
        s.doc.edit("copy", |p| p.duplicate_sheet_without_data(k, 0)).unwrap();
        s.doc.apply("unlink", |p| p.workbook_mut(k).unwrap().sheets[0].remove_cell_links(&[c], None));
        s.doc.apply("source", |p| p.column_mut(y).unwrap().set_cell_text(1, "55"));
        assert_eq!(s.numbers(c), "1001 10 1003 1004");
        // Nor do its cell formulas.
        let mut s = linked();
        let (k, own) = (s.target, s.own);
        s.doc.edit("formula", |p| p.set_cell_formula(own, 0, "A2*2")).unwrap();
        s.doc.edit("copy", |p| p.duplicate_sheet_without_data(k, 0)).unwrap();
        s.doc.apply("type over it", |p| {
            p.drop_cell_formula(own, 0);
            p.column_mut(own).unwrap().set_cell_text(0, "99");
        });
        s.doc.apply("source", |p| p.column_mut(own).unwrap().set_cell_text(1, "5"));
        assert_eq!(s.numbers(own), "99 5 7 6");
    }

    /// A linked number written as text counts, however it is spelled and however the column shows numbers.
    #[test]
    fn a_linked_number_written_as_text_counts_in_every_format() {
        use crate::format::NumberFormat;
        for (texts, mean) in [
            (["5", "6", "7"], 6.0),
            (["2.50", "2.55", "3.00"], 8.05 / 3.0),
            (["12.5", "12.125", "12.3333333333"], 36.9583333333 / 3.0),
            (["-.5", "+1.5E2", "1e-05"], 149.50001 / 3.0),
            (["1e5", "1.5e16", "-2E3"], (1.5e16 + 98_000.0) / 3.0),
        ] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let mut add = |data| p.add_column(b, 0, Designation::Y, data).unwrap();
            let source = add(ColumnData::text(texts.map(String::from).to_vec()));
            let mixed = add(ColumnData::mixed_numbers(Vec::new()));
            let average = add(ColumnData::numeric(Vec::new()));
            p.set_column_values_with(average, "mean(col(B))", Some(0..1), crate::column::RecalcMode::Auto).unwrap();
            let mut d = Document::new(p);
            d.apply("Paste Link", |p| {
                let s = &mut p.workbook_mut(b).unwrap().sheets[0];
                (0..3).for_each(|r| s.set_cell_link(mixed, r, Some((source, r))));
            });
            for format in [None, Some(NumberFormat::Decimal(2)), Some(NumberFormat::Scientific(1))] {
                if let Some(format) = format {
                    d.apply("format", |p| p.column_mut(mixed).unwrap().format = format);
                }
                let c = d.project().column(mixed).unwrap();
                assert!((0..3).all(|r| c.data.text_cell(r).is_none()), "{texts:?} {format:?}");
                let got = d.project().column(average).unwrap().numeric().unwrap()[0];
                assert!((got - mean).abs() < 1e-9, "{texts:?} {format:?}: {got}");
            }
        }
    }

    /// Numbers of 1E10 and more stand as `1E15` in a Text column and as a formula writes them: all of them count.
    #[test]
    fn a_number_with_an_unsigned_exponent_counts_linked_and_by_formula() {
        use crate::format::NumberFormat;
        for format in [NumberFormat::General, NumberFormat::Decimal(2)] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let mut add = |data| p.add_column(b, 0, Designation::Y, data).unwrap();
            let source = add(ColumnData::text(["1E15", "5E15", "1.5E16"].map(String::from).to_vec()));
            let linked = add(ColumnData::mixed_numbers(Vec::new()));
            let formulas = add(ColumnData::mixed_numbers(Vec::new()));
            let means = [linked, formulas].map(|c| {
                p.column_mut(c).unwrap().format = format;
                let mean = p.add_column(b, 0, Designation::Y, ColumnData::numeric(Vec::new())).unwrap();
                let name = p.column(c).unwrap().short_name.clone();
                let formula = format!("mean(col({name}))");
                p.set_column_values_with(mean, &formula, Some(0..1), crate::column::RecalcMode::Auto).unwrap();
                mean
            });
            let name = p.column(source).unwrap().short_name.clone();
            let mut d = Document::new(p);
            d.apply("fill", |p| {
                for r in 0..3 {
                    p.workbook_mut(b).unwrap().sheets[0].set_cell_link(linked, r, Some((source, r)));
                    p.set_cell_formula(formulas, r, &format!("{name}{}$", r + 1)).unwrap();
                }
            });
            for mean in means {
                let got = d.project().column(mean).unwrap().numeric().unwrap()[0];
                assert!((got - 7e15).abs() < 1.0, "{format:?}: {got:e}");
            }
        }
    }

    /// In a date column a linked date is its number, also when it is not written as the column writes it.
    #[test]
    fn a_linked_date_counts_in_a_date_column() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut add = |data| p.add_column(b, 0, Designation::Y, data).unwrap();
        let source = add(ColumnData::text(vec!["2024-01-05".into()]));
        let typed = add(ColumnData::mixed_numbers(Vec::new()));
        let linked = add(ColumnData::mixed_numbers(Vec::new()));
        let format = crate::format::NumberFormat::Date(crate::datetime::DatePattern::Iso);
        [typed, linked].iter().for_each(|&c| p.column_mut(c).unwrap().format = format);
        p.column_mut(typed).unwrap().set_cell_text(0, "2024-01-05");
        let mut d = Document::new(p);
        d.apply("Paste Link", |p| p.workbook_mut(b).unwrap().sheets[0].set_cell_link(linked, 0, Some((source, 0))));
        let p = d.project();
        let number = |c| p.column(c).unwrap().numeric().unwrap()[0];
        assert!(number(linked).is_finite());
        assert_eq!(number(linked), number(typed));
    }

    /// A linked code arrives as it is, also one that reads as a number or as nothing.
    #[test]
    fn a_linked_text_is_the_same_text() {
        for text in ["007", "-007", "00.5", "007e2", "nan", "inf", " 7", "--", "word", "5 mm", "."] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let mut add = |data| p.add_column(b, 0, Designation::Y, data).unwrap();
            let source = add(ColumnData::text(vec![text.into()]));
            let mixed = add(ColumnData::mixed_numbers(vec![1.0, 2.0]));
            let plain = add(ColumnData::text(vec!["1".into()]));
            let mut d = Document::new(p);
            d.apply("Paste Link", |p| {
                let s = &mut p.workbook_mut(b).unwrap().sheets[0];
                s.set_cell_link(mixed, 0, Some((source, 0)));
                s.set_cell_link(plain, 0, Some((mixed, 0)));
            });
            let c = d.project().column(mixed).unwrap();
            assert_eq!((c.data.text_cell(0), c.cell_text(1).as_str()), (Some(text), "2"));
            assert!(c.numeric().unwrap()[0].is_nan(), "{text}: calculations read it as missing");
            assert_eq!(d.project().column(plain).unwrap().text().unwrap(), [text]);
            // Another edit does not take it for something written, and a number or an empty cell can follow it.
            for (typed, want) in [("5", "5"), ("", "--")] {
                d.apply("type", |p| {
                    let c = p.column_mut(source).unwrap();
                    c.convert_storage(crate::column::Storage::Mixed);
                    c.set_cell_text(0, typed);
                });
                let c = d.project().column(mixed).unwrap();
                assert_eq!((c.data.text_cell(0), c.cell_text(0).as_str()), (None, want), "after {text}");
            }
            assert_eq!(d.project().workbook(b).unwrap().sheets[0].cell_links.len(), 2);
        }
    }
}

//! Which rows an edit moved, so that references to cells by row (cell links, T211, and the cell links of a
//! graph's labels, T756) can follow their cells after the edit.
//!
//! Every operation that moves rows tells the sheet's notes (`notes_insert_rows`, `notes_delete_rows`,
//! `notes_reorder_rows`), which move what stands in the cells (see `cell_rows.rs`) and write the move down here.
//! [`crate::Document`] takes the moves of all sheets after each edit; nothing is saved with the project.

use crate::column::Column;
use crate::ids::ColumnId;
use crate::project::{Project, Window};
use crate::worksheet::Worksheet;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::atomic::{AtomicU64, Ordering};

/// What happened to the rows of some columns.
#[derive(Clone, Debug)]
enum Change {
    Insert {
        at: usize,
        count: usize,
    },
    Delete(Range<usize>),
    /// The new row of each old row; `usize::MAX` for a row that went. Rows beyond the list stay.
    Reorder(Vec<usize>),
}

impl Change {
    /// Where the cell of `row` is now; `None` when it was deleted.
    fn apply(&self, row: usize) -> Option<usize> {
        match self {
            Change::Insert { at, count } => Some(if row >= *at { row + count } else { row }),
            Change::Delete(rows) if rows.contains(&row) => None,
            Change::Delete(rows) => Some(if row >= rows.end { row - rows.len() } else { row }),
            Change::Reorder(new) => match new.get(row) {
                Some(&usize::MAX) => None,
                Some(&to) => Some(to),
                None => Some(row),
            },
        }
    }
}

#[derive(Clone, Debug)]
struct Entry {
    /// The order of the moves over all sheets; a copied sheet has the entries of its original.
    id: u64,
    columns: Vec<ColumnId>,
    change: Change,
}

/// The moves of one sheet since the document last took them. Not part of the sheet's content: two sheets that
/// differ only in it are equal.
#[derive(Clone, Debug, Default)]
pub struct RowMoves(Vec<Entry>);

impl PartialEq for RowMoves {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl RowMoves {
    fn push(&mut self, columns: Vec<ColumnId>, change: Change) {
        if columns.is_empty() {
            return;
        }
        // A sort after a sort of the same columns is one new order, so a script that sorts in a loop keeps one.
        if let Some(Entry { columns: same, change: Change::Reorder(first), .. }) = self.0.last_mut()
            && *same == columns
            && let Change::Reorder(second) = &change
            && first.len() == second.len()
        {
            for to in first.iter_mut().filter(|to| **to != usize::MAX) {
                *to = second[*to];
            }
            return;
        }
        static NEXT: AtomicU64 = AtomicU64::new(0);
        self.0.push(Entry { id: NEXT.fetch_add(1, Ordering::Relaxed), columns, change });
    }

    pub(crate) fn insert(&mut self, columns: &[ColumnId], at: usize, count: usize) {
        if count > 0 {
            self.push(columns.to_vec(), Change::Insert { at, count });
        }
    }

    pub(crate) fn delete(&mut self, columns: &[ColumnId], rows: Range<usize>) {
        if !rows.is_empty() {
            self.push(columns.to_vec(), Change::Delete(rows));
        }
    }

    /// New row i holds old row `order[i]`, of `rows` rows.
    pub(crate) fn reorder(&mut self, columns: Vec<ColumnId>, order: &[usize], rows: usize) {
        if order.len() == rows && order.iter().copied().eq(0..rows) {
            return;
        }
        let mut new = vec![usize::MAX; rows];
        for (to, from) in order.iter().enumerate() {
            if let Some(slot) = new.get_mut(*from).filter(|slot| **slot == usize::MAX) {
                *slot = to;
            }
        }
        self.push(columns, Change::Reorder(new));
    }
}

impl Worksheet {
    /// The ids of the columns for which `wanted` holds.
    pub(crate) fn column_ids(&self, wanted: &dyn Fn(ColumnId) -> bool) -> Vec<ColumnId> {
        self.columns.iter().map(|c| c.id).filter(|c| wanted(*c)).collect()
    }
}

/// The row moves of a whole edit, by column.
#[derive(Debug, Default)]
pub(crate) struct Moves {
    entries: Vec<Entry>,
    /// Positions in `entries` of the moves of a column, oldest first.
    of: HashMap<ColumnId, Vec<usize>>,
}

impl Moves {
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The moves of the column itself.
    pub(crate) fn of_column(&self, column: ColumnId) -> &[usize] {
        self.of.get(&column).map_or(&[], Vec::as_slice)
    }

    pub(crate) fn apply(&self, list: &[usize], row: usize) -> Option<usize> {
        list.iter().try_fold(row, |row, k| self.entries[*k].change.apply(row))
    }

    /// Where the cell of `column` at `row` is now, going by the moves of the column itself.
    pub(crate) fn row(&self, column: ColumnId, row: usize) -> Option<usize> {
        self.apply(self.of_column(column), row)
    }

    /// The moves that a column's values followed. A calculated column (a mirror too) has the values of the columns
    /// its formula reads row by row: it follows them when they all moved in the same way, else its rows stay.
    pub(crate) fn followed(&self, project: &Project, column: ColumnId) -> Vec<usize> {
        self.followed_to(project, column, 0)
    }

    fn followed_to(&self, project: &Project, column: ColumnId, depth: usize) -> Vec<usize> {
        if !project.column(column).is_some_and(Column::is_locked) {
            return self.of_column(column).to_vec();
        }
        let sources = project.row_sources(column);
        let Some((first, rest)) = sources.split_first().filter(|_| depth < 16) else { return Vec::new() };
        let list = self.followed_to(project, *first, depth + 1);
        if rest.iter().all(|c| self.followed_to(project, *c, depth + 1) == list) { list } else { Vec::new() }
    }

    /// Where the value of `column` at `row` is now, for cells that take or show it.
    pub(crate) fn source_row(&self, project: &Project, column: ColumnId, row: usize) -> Option<usize> {
        let Some(c) = project.column(column).filter(|_| !self.is_empty()) else { return Some(row) };
        self.value_row(c, &self.followed(project, column), row)
    }

    /// Where the value of column `c` at `row` is now, when its values followed the moves `list`. A formula that fills
    /// only some rows leaves the others where they are, with the user's own values; the value of a row that would come
    /// to stand outside the filled rows is no longer in the column.
    pub(crate) fn value_row(&self, c: &Column, list: &[usize], row: usize) -> Option<usize> {
        match c.formula_rows.as_ref().filter(|_| c.is_locked() && self.of_column(c.id).is_empty()) {
            Some(filled) if filled.contains(&row) => self.apply(list, row).filter(|to| filled.contains(to)),
            Some(_) => Some(row),
            None => self.apply(list, row),
        }
    }
}

impl Project {
    /// Takes the row moves noted on the sheets since the last call.
    pub(crate) fn take_row_moves(&mut self) -> Moves {
        let mut entries: Vec<Entry> = Vec::new();
        for w in &mut self.windows {
            if let Window::Workbook(b) = w {
                for s in &mut b.sheets {
                    entries.append(&mut s.row_moves.0);
                }
            }
        }
        // A sheet copied in the same edit brought the entries of its original.
        entries.sort_by_key(|e| e.id);
        entries.dedup_by_key(|e| e.id);
        let mut of: HashMap<ColumnId, Vec<usize>> = HashMap::new();
        for (k, e) in entries.iter().enumerate() {
            for c in &e.columns {
                of.entry(*c).or_default().push(k);
            }
        }
        Moves { entries, of }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation, RecalcMode};

    #[test]
    fn a_row_is_followed_through_every_kind_of_move() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let c: Vec<ColumnId> = (0..3)
            .map(|_| p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![4.0, 3.0, 2.0, 1.0])).unwrap())
            .collect();
        assert!(p.take_row_moves().is_empty());
        let sheet = &mut p.workbook_mut(b).unwrap().sheets[0];
        sheet.insert_rows(&[0, 1], 1, 2);
        sheet.delete_rows(&[0], 0..1);
        p.sort_sheet(b, 0, c[0], false).unwrap();
        p.reverse_columns(&[c[1]]);
        let m = p.take_row_moves();
        let values = |id: ColumnId| p.column(id).unwrap().numeric().unwrap().to_vec();
        for (id, old) in [(c[0], 1), (c[1], 3), (c[2], 2)] {
            let now = m.row(id, old).unwrap();
            assert_eq!(values(id)[now], [4.0, 3.0, 2.0, 1.0][old], "{id:?}");
        }
        assert_eq!(m.row(c[0], 0), None, "its row was deleted");
        assert!(p.take_row_moves().is_empty(), "taken once");
        p.reverse_columns(&[c[1]]);
        let json = serde_json::to_string(&p.workbook(b).unwrap().sheets[0]).unwrap();
        assert!(!json.contains("row_moves"), "never saved");
    }

    #[test]
    fn a_calculated_column_follows_the_columns_it_reads() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let data = || ColumnData::numeric(vec![1.0, 2.0, 3.0]);
        let c: Vec<ColumnId> = (0..4).map(|_| p.add_column(b, 0, Designation::Y, data()).unwrap()).collect();
        for (k, f) in [(2, "col(B)*2"), (3, "col(A)+col(B)")] {
            let c = p.column_mut(c[k]).unwrap();
            c.formula = Some(f.into());
            c.recalc = RecalcMode::Auto;
        }
        let sheet = &mut p.workbook_mut(b).unwrap().sheets[0];
        sheet.insert_rows(&[1], 0, 1);
        let m = p.take_row_moves();
        assert_eq!(m.source_row(&p, c[2], 1), Some(2));
        assert_eq!(m.source_row(&p, c[3], 1), Some(1), "A stayed and B moved, so no row of D is the old one");
        p.workbook_mut(b).unwrap().sheets[0].delete_rows(&[0, 1, 2, 3], 1..2);
        let m = p.take_row_moves();
        assert_eq!((m.source_row(&p, c[3], 1), m.source_row(&p, c[3], 2)), (None, Some(1)));
    }
}

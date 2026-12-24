//! What stands in the cells of a worksheet and moves with their rows (T821): notes, graphs, sparklines, pictures
//! and arrows, cell links and cell formulas. Every command that moves rows goes through
//! [`Worksheet::notes_insert_rows`], [`Worksheet::notes_delete_rows`] or [`Worksheet::notes_reorder_rows`], and
//! those move everything here.

use crate::cell_formula::CellFormula;
use crate::cell_links::CellLink;
use crate::ids::ColumnId;
use crate::notes::CellNote;
use crate::project::{Project, Window};
use crate::row_moves::Moves;
use crate::worksheet::{CellArrow, CellGraph, CellImage, CellSparkline, Worksheet};

/// A record of a sheet that belongs to one cell.
trait InCell {
    fn cell(&mut self) -> (ColumnId, &mut usize);
}

macro_rules! in_cell {
    ($($t:ty),*) => {
        $(impl InCell for $t {
            fn cell(&mut self) -> (ColumnId, &mut usize) {
                (self.column, &mut self.row)
            }
        })*
    };
}
in_cell!(CellNote, CellGraph, CellSparkline, CellImage, CellArrow, CellLink, CellFormula);

/// The new row of a cell; `None` when the cell is gone.
type NewRow<'a> = &'a dyn Fn(ColumnId, usize) -> Option<usize>;

fn follow<T: InCell>(list: &mut Vec<T>, to: NewRow) {
    list.retain_mut(|x| {
        let (column, row) = x.cell();
        match to(column, *row) {
            Some(now) => {
                *row = now;
                true
            }
            None => false,
        }
    });
}

impl Worksheet {
    /// Puts everything that stands in a cell into the cell's new row, and drops what stood in a cell that is gone.
    pub(crate) fn move_cells(&mut self, to: NewRow) {
        self.move_cell_objects(to);
        follow(&mut self.cell_links, to);
        follow(&mut self.cell_formulas, to);
    }

    /// The part of [`Worksheet::move_cells`] that does not give the cell its value.
    fn move_cell_objects(&mut self, to: NewRow) {
        follow(&mut self.notes, to);
        self.sort_notes();
        follow(&mut self.cell_graphs, to);
        follow(&mut self.cell_sparklines, to);
        follow(&mut self.cell_images, to);
        follow(&mut self.cell_arrows, to);
    }

    fn has_cell_objects(&self) -> bool {
        !(self.notes.is_empty()
            && self.cell_graphs.is_empty()
            && self.cell_sparklines.is_empty()
            && self.cell_images.is_empty()
            && self.cell_arrows.is_empty())
    }
}

impl Project {
    /// The notes and pictures in a calculated column or a mirror go where the values go that they stand beside:
    /// inserting and deleting rows leaves such a column alone, it follows the columns its formula reads.
    pub(crate) fn move_objects_of_calculated_columns(&mut self, moves: &Moves) {
        if moves.is_empty() {
            return;
        }
        let mut follow = std::collections::HashMap::new();
        for c in self.workbooks().flat_map(|b| &b.sheets).filter(|s| s.has_cell_objects()).flat_map(|s| &s.columns) {
            if c.is_locked()
                && moves.of_column(c.id).is_empty()
                && let list = moves.followed(self, c.id)
                && !list.is_empty()
            {
                follow.insert(c.id, list);
            }
        }
        if follow.is_empty() {
            return;
        }
        for w in &mut self.windows {
            let Window::Workbook(b) = w else { continue };
            for s in b.sheets.iter_mut().filter(|s| s.columns.iter().any(|c| follow.contains_key(&c.id))) {
                s.move_cell_objects(&|column, row| match follow.get(&column) {
                    Some(list) => moves.apply(list, row),
                    None => Some(row),
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::column::{Column, ColumnData, Designation, RecalcMode};
    use crate::sheetops::SortKey;
    use crate::{ColumnId, Document, Project, WindowId, Worksheet};
    use std::sync::Arc;

    /// Book1 with two columns of the values 4, 3, 2, 1 and with one of each thing on the cells of the value 3 and
    /// on those of the value 1.
    fn sheet() -> (Document, WindowId, [ColumnId; 2]) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut add =
            || p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![4.0, 3.0, 2.0, 1.0])).expect("a column");
        let c = [add(), add()];
        let g = p.plot_columns(crate::template::Template::Line, &[c[1]]).unwrap();
        let s = &mut p.workbook_mut(b).unwrap().sheets[0];
        for id in c {
            put(s, id, 1, g);
            put(s, id, 3, g);
        }
        (Document::new(p), b, c)
    }

    fn put(s: &mut Worksheet, c: ColumnId, row: usize, g: WindowId) {
        s.set_note(c, row, "n");
        s.set_cell_graph(c, row, Some(g));
        s.set_cell_sparkline(c, row, Some(c));
        s.set_cell_image(c, row, Some(Arc::new(vec![1])));
        s.set_cell_arrow(c, row, Some(true));
    }

    /// The rows of `c` that have a note, a graph, a sparkline, a picture and an arrow.
    fn rows(s: &Worksheet, c: ColumnId) -> [Vec<usize>; 5] {
        let sorted = |mut v: Vec<usize>| {
            v.sort_unstable();
            v
        };
        [
            sorted(s.notes.iter().filter(|x| x.column == c).map(|x| x.row).collect()),
            sorted(s.cell_graphs.iter().filter(|x| x.column == c).map(|x| x.row).collect()),
            sorted(s.cell_sparklines.iter().filter(|x| x.column == c).map(|x| x.row).collect()),
            sorted(s.cell_images.iter().filter(|x| x.column == c).map(|x| x.row).collect()),
            sorted(s.cell_arrows.iter().filter(|x| x.column == c).map(|x| x.row).collect()),
        ]
    }

    fn rows_of_values(c: &Column, wanted: &[f64]) -> Vec<usize> {
        let v = c.numeric().unwrap();
        v.iter().enumerate().filter(|(_, x)| wanted.contains(x)).map(|(r, _)| r).collect()
    }

    #[test]
    fn everything_in_a_cell_moves_with_its_row() {
        type Edit = fn(&mut Project, WindowId, [ColumnId; 2]);
        let edits: [(&str, Edit); 10] = [
            ("insert", |p, b, _| _ = p.insert_rows(b, 0, &[0, 1], 0, 2)),
            ("insert in one column", |p, b, _| _ = p.insert_rows(b, 0, &[0], 1, 1)),
            ("delete above", |p, b, _| _ = p.delete_rows(b, 0, &[0, 1], 0..1)),
            ("delete it", |p, b, _| _ = p.delete_rows(b, 0, &[0, 1], 1..2)),
            ("sort", |p, b, c| p.sort_sheet(b, 0, c[0], false).unwrap()),
            ("sort a range", |p, b, c| p.sort_range_in_rows(b, 0, c[1], &[c[1]], false, 0..3).unwrap()),
            ("sort columns", |p, b, c| p.sort_columns(b, 0, &c, false).unwrap()),
            ("sort nested", |p, b, c| {
                p.sort_nested(b, 0, &[SortKey { column: c[1], descending: false }], &[]).unwrap()
            }),
            ("reverse", |p, _, c| _ = p.reverse_columns(&[c[1]])),
            ("filter", |p, b, _| _ = p.filter_sheet(b, 0, "col(A)<4 && col(A)>1", false).unwrap()),
        ];
        for (name, edit) in edits {
            let (mut doc, b, c) = sheet();
            let before = doc.project().clone();
            doc.apply(name, |p| edit(p, b, c));
            let s = &doc.project().workbook(b).unwrap().sheets[0];
            for id in c {
                let want = rows_of_values(s.column(id).unwrap(), &[3.0, 1.0]);
                for (what, got) in ["note", "graph", "sparkline", "picture", "arrow"].iter().zip(rows(s, id)) {
                    assert_eq!(got, want, "{name}: {what} of {id:?}");
                }
            }
            assert_eq!(doc.undo().as_deref(), Some(name));
            assert!(doc.project() == &before, "{name}: one undo step");
        }
    }

    /// A calculated column and a mirror have no rows of their own: what stands in their cells goes where their
    /// values go.
    #[test]
    fn what_stands_in_a_calculated_column_follows_its_values() {
        type Edit = fn(&mut Project, WindowId, [ColumnId; 2]);
        let edits: [(&str, Edit); 5] = [
            ("insert", |p, b, _| _ = p.insert_rows(b, 0, &[0, 1, 2], 0, 2)),
            ("delete above", |p, b, _| _ = p.delete_rows(b, 0, &[0, 1, 2], 0..1)),
            ("delete it", |p, b, _| _ = p.delete_rows(b, 0, &[0, 1, 2], 1..2)),
            ("sort", |p, b, c| p.sort_sheet(b, 0, c[0], false).unwrap()),
            ("filter", |p, b, _| _ = p.filter_sheet(b, 0, "col(A)<4 && col(A)>1", false).unwrap()),
        ];
        for (name, edit) in edits {
            let (mut doc, b, c) = sheet();
            let g = doc.project().graphs().next().unwrap().id;
            let (doubled, mirror, at) = doc.apply("more", |p| {
                let d = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
                p.set_column_values_with(d, "col(B)*10", None, RecalcMode::Auto).unwrap();
                let at = p.mirror_sheet(b, 0).unwrap();
                let m = p.workbook(b).unwrap().sheets[at].columns[1].id;
                let sheets = &mut p.workbook_mut(b).unwrap().sheets;
                put(&mut sheets[0], d, 1, g);
                put(&mut sheets[0], d, 3, g);
                put(&mut sheets[at], m, 1, g);
                put(&mut sheets[at], m, 3, g);
                (d, m, at)
            });
            doc.apply(name, |p| edit(p, b, c));
            let sheets = &doc.project().workbook(b).unwrap().sheets;
            for (s, id, factor) in [(&sheets[0], doubled, 10.0), (&sheets[at], mirror, 1.0)] {
                let want = rows_of_values(s.column(id).unwrap(), &[3.0 * factor, factor]);
                assert_eq!(rows(s, id), std::array::from_fn(|_| want.clone()), "{name}: factor {factor}");
            }
        }
    }
}

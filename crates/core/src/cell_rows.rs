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
    /// inserting and deleting rows leaves such a column alone, it follows the columns its formula reads. Beside a
    /// formula that fills only some rows, what stands at the user's own values stays with them; what stood at a value
    /// that the formula no longer fills goes with it.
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
                follow.insert(c.id, (c.clone(), list));
            }
        }
        if follow.is_empty() {
            return;
        }
        for w in &mut self.windows {
            let Window::Workbook(b) = w else { continue };
            for s in b.sheets.iter_mut().filter(|s| s.columns.iter().any(|c| follow.contains_key(&c.id))) {
                s.move_cell_objects(&|column, row| match follow.get(&column) {
                    Some((c, list)) => moves.value_row(c, list, row),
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

    /// Below the rows that a formula fills stand the user's own values, which inserting and deleting leave where
    /// they are: what stands beside them stays with them, and so does a link to one of them.
    #[test]
    fn beside_a_formula_that_fills_some_rows_the_rest_stays() {
        type Edit = fn(&mut Project, WindowId);
        // The edit, the filled values, and the rows of what stands at 12, 10, 8 and at 80.
        let edits: [(&str, Edit, &str, &[usize]); 3] = [
            ("insert", |p, b| _ = p.insert_rows(b, 0, &[0, 1], 0, 1), "-- 12 10 70 80 90", &[1, 2, 4]),
            ("delete", |p, b| _ = p.delete_rows(b, 0, &[0, 1], 0..1), "10 8 6 70 80 90", &[0, 1, 4]),
            ("insert below", |p, b| _ = p.insert_rows(b, 0, &[0, 1], 3, 1), "12 10 8 70 80 90", &[0, 1, 2, 4]),
        ];
        for (name, edit, want, at) in edits {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let mut add = |v: &[f64]| p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
            add(&[6.0, 5.0, 4.0, 3.0, 2.0, 1.0]);
            let c = add(&[0.0, 0.0, 0.0, 70.0, 80.0, 90.0]);
            let linked = add(&[0.0; 2]);
            let g = p.plot_columns(crate::template::Template::Line, &[c]).unwrap();
            p.set_column_values_with(c, "col(A)*2", Some(0..3), RecalcMode::Auto).unwrap();
            let s = &mut p.workbook_mut(b).unwrap().sheets[0];
            [0, 1, 2, 4].into_iter().for_each(|row| put(s, c, row, g));
            let mut doc = Document::new(p);
            doc.apply("Paste Link", |p| {
                let s = &mut p.workbook_mut(b).unwrap().sheets[0];
                s.set_cell_link(linked, 0, Some((c, 1)));
                s.set_cell_link(linked, 1, Some((c, 4)));
            });
            doc.apply(name, |p| edit(p, b));
            let text = |c: ColumnId| {
                let c = doc.project().column(c).unwrap();
                (0..c.len()).map(|r| c.cell_text(r)).collect::<Vec<_>>().join(" ")
            };
            assert_eq!((text(c).as_str(), text(linked).as_str()), (want, "10 80"), "{name}");
            let s = &doc.project().workbook(b).unwrap().sheets[0];
            assert_eq!(rows(s, c), std::array::from_fn(|_| at.to_vec()), "{name}");
        }
    }

    /// A formula that reads the row's own cell and one fixed cell elsewhere belongs to its row: it can be sorted by,
    /// and what stands in its cells goes along.
    #[test]
    fn a_column_scaled_by_one_cell_of_another_sheet_goes_with_its_rows() {
        type Edit = fn(&mut Project, WindowId, [ColumnId; 2]);
        let edits: [(&str, Edit, &[f64]); 5] = [
            ("sort", |p, b, c| p.sort_sheet(b, 0, c[0], false).unwrap(), &[10.0, 20.0, 30.0]),
            ("sort by it", |p, b, c| p.sort_sheet(b, 0, c[1], true).unwrap(), &[30.0, 20.0, 10.0]),
            ("sort both", |p, b, c| p.sort_range(b, 0, c[1], &c, false).unwrap(), &[10.0, 20.0, 30.0]),
            ("filter", |p, b, _| _ = p.filter_sheet(b, 0, "col(A)<3", false).unwrap(), &[10.0, 20.0]),
            ("insert", |p, b, _| _ = p.insert_rows(b, 0, &[0, 1], 0, 1), &[f64::NAN, 30.0, 10.0, 20.0]),
        ];
        let formulas = [
            "col(A)*[Scale]Sheet1!col(A)[1]",
            "col(A)*cell(1,3)",
            "col(A)*max([Scale]Sheet1!col(A))",
            "col(A)*lookup(1, [Scale]Sheet1!col(B), [Scale]Sheet1!col(A))",
        ];
        for formula in formulas {
            for (name, edit, want) in edits {
                let mut p = Project::new();
                let b = p.add_workbook("");
                let scale = p.add_workbook("Scale");
                let mut add =
                    |b, v: &[f64]| p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
                let a = add(b, &[3.0, 1.0, 2.0]);
                let c = add(b, &[]);
                add(b, &[10.0, 10.0, 10.0]);
                add(scale, &[10.0, 5.0]);
                add(scale, &[1.0, 2.0]);
                p.workbook_mut(scale).unwrap().sheets[0].name = "Sheet1".into();
                p.set_column_values_with(c, formula, None, RecalcMode::Auto).unwrap();
                let s = &mut p.workbook_mut(b).unwrap().sheets[0];
                for (row, text) in ["30", "10", "20"].into_iter().enumerate() {
                    s.set_note(c, row, text);
                }
                let mut doc = Document::new(p);
                doc.apply(name, |p| edit(p, b, [a, c]));
                let s = &doc.project().workbook(b).unwrap().sheets[0];
                let shown = s.column(c).unwrap();
                // `cell(1,3)` reads the empty cell that the inserted row brings.
                if !(name == "insert" && formula.contains("cell")) {
                    let same = |(x, y): (&f64, &f64)| x == y || (x.is_nan() && y.is_nan());
                    let v = shown.numeric().unwrap();
                    assert!(v.len() == want.len() && v.iter().zip(want).all(same), "{formula}, {name}: {v:?}");
                }
                let notes: Vec<(usize, &str)> = s.notes.iter().map(|n| (n.row, n.text.as_str())).collect();
                let beside: Vec<(usize, String)> =
                    want.iter().enumerate().filter(|(_, x)| !x.is_nan()).map(|(r, x)| (r, x.to_string())).collect();
                assert_eq!(
                    notes,
                    beside.iter().map(|(r, t)| (*r, t.as_str())).collect::<Vec<_>>(),
                    "{formula}, {name}"
                );
            }
        }
    }
}

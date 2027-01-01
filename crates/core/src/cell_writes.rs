//! What takes a cell's value from elsewhere ends when something else writes into the cell (T821): its cell link
//! (T211) and its cell formula (T448). Whatever writes, a paste, a fill, Clear, Replace, Set Column Values or an
//! import, stays. Moving rows, another type or another format is no writing.
//!
//! Two things find the writing. A command that writes a range of cells says so with [`Worksheet::cells_written`],
//! which also ends the link or formula of a cell that gets the value it shows already. And
//! [`crate::Document`] compares, after each edit, the cells with what their links and formulas had put there, so a
//! command that says nothing cannot leave a link or a formula that writes over the user's value.

use crate::cell_links::{Value, read, same, written};
use crate::column::{Column, Storage};
use crate::ids::ColumnId;
use crate::project::{Project, Window};
use crate::row_moves::Moves;
use crate::worksheet::Worksheet;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// The value a cell formula last put into its cell, and the column's type then. It is no part of the project: it
/// is not saved, and formulas that differ only in it are equal.
#[derive(Clone, Debug, Default)]
pub struct Shown(Option<(Storage, Value)>);

impl PartialEq for Shown {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

impl Eq for Shown {}

impl Shown {
    fn of(c: &Column, row: usize) -> Self {
        Shown(Some((c.storage(), read(c, row))))
    }

    /// Whether the cell has another value now; `None` when this cannot tell (another type, or never noted).
    fn written_over(&self, c: &Column, row: usize) -> Option<bool> {
        let (storage, value) = self.0.as_ref()?;
        (*storage == c.storage()).then(|| !same(value, &read(c, row)))
    }
}

impl Worksheet {
    /// Tells that a command wrote into the cells of `columns` in `rows` (all their rows with `None`): their links
    /// and formulas end.
    pub fn cells_written(&mut self, columns: &[ColumnId], rows: Option<Range<usize>>) {
        let stays = |c: ColumnId, row: usize| !(columns.contains(&c) && rows.as_ref().is_none_or(|r| r.contains(&row)));
        self.cell_links.retain(|l| stays(l.column, l.row));
        self.cell_formulas.retain(|f| stays(f.column, f.row));
    }
}

impl Worksheet {
    /// [`Project::note_shown_values`] for one sheet.
    pub(crate) fn note_shown_values(&mut self) {
        if self.cell_formulas.is_empty() {
            return;
        }
        let columns: HashMap<ColumnId, &Column> = self.columns.iter().map(|c| (c.id, c)).collect();
        for f in &mut self.cell_formulas {
            f.shown = columns.get(&f.column).map_or_else(Shown::default, |c| Shown::of(c, f.row));
        }
    }
}

impl Project {
    /// [`Worksheet::cells_written`] for one column, whichever sheet has it.
    pub fn cells_written(&mut self, column: ColumnId, rows: Option<Range<usize>>) {
        if let Some(sheet) = self.sheet_of_mut(column) {
            sheet.cells_written(&[column], rows);
        }
    }

    /// The same for single cells.
    pub fn cells_written_at(&mut self, cells: &HashSet<(ColumnId, usize)>) {
        for s in self.sheets_mut() {
            s.cell_links.retain(|l| !cells.contains(&(l.column, l.row)));
            s.cell_formulas.retain(|f| !cells.contains(&(f.column, f.row)));
        }
    }

    /// Writes texts into cells as typed ones: a text that is no number is a missing value in a numeric column, and
    /// the links and formulas of the cells end.
    pub fn set_cell_texts(&mut self, cells: &[(ColumnId, usize, String)]) {
        for (column, row, text) in cells {
            if let Some(c) = self.column_mut(*column) {
                c.set_cell_text(*row, text);
            }
        }
        self.cells_written_at(&cells.iter().map(|(c, row, _)| (*c, *row)).collect());
    }

    pub(crate) fn has_cell_formulas(&self) -> bool {
        self.sheets().any(|s| !s.cell_formulas.is_empty())
    }

    /// A cell takes its value from one thing. A project saved before T821 can have a cell with both a link and a
    /// formula, because Paste Link left the formula; there the formula won, so the link goes and the cell keeps the
    /// value it shows.
    pub fn repair_cell_sources(&mut self) {
        for s in self.sheets_mut().filter(|s| !s.cell_links.is_empty() && !s.cell_formulas.is_empty()) {
            let formulas: HashSet<(ColumnId, usize)> = s.cell_formulas.iter().map(|f| (f.column, f.row)).collect();
            s.cell_links.retain(|l| !formulas.contains(&(l.column, l.row)));
        }
    }

    /// Notes the values that the cell formulas show now.
    pub(crate) fn note_shown_values(&mut self) {
        self.sheets_mut().for_each(Worksheet::note_shown_values);
    }

    /// Ends the cell formulas whose cell has another value than the one the formula put there.
    pub(crate) fn end_formulas_written_over(&mut self) {
        for s in self.sheets_mut().filter(|s| !s.cell_formulas.is_empty()) {
            let columns: HashMap<ColumnId, &Column> = s.columns.iter().map(|c| (c.id, c)).collect();
            s.cell_formulas
                .retain(|f| columns.get(&f.column).is_none_or(|c| f.shown.written_over(c, f.row) != Some(true)));
        }
    }

    /// The same after an edit of `before` that moved rows by `moves`, also for a column that has another type now.
    pub(crate) fn end_formulas_written_since(&mut self, before: &Project, moves: &Moves) {
        if !self.has_cell_formulas() {
            return;
        }
        self.end_formulas_written_over();
        let new = self.columns_by_id();
        let unsure: HashSet<(ColumnId, usize)> = self
            .sheets()
            .flat_map(|s| &s.cell_formulas)
            .filter(|f| new.get(&f.column).is_some_and(|c| f.shown.written_over(c, f.row).is_none()))
            .map(|f| (f.column, f.row))
            .collect();
        if unsure.is_empty() {
            return;
        }
        let old = before.columns_by_id();
        let mut ended: HashSet<(ColumnId, usize)> = HashSet::new();
        for f in before.sheets().flat_map(|s| &s.cell_formulas) {
            if let Some(row) = moves.row(f.column, f.row).filter(|row| unsure.contains(&(f.column, *row)))
                && let (Some(a), Some(b)) = (old.get(&f.column), new.get(&f.column))
                && written((a, f.row), (b, row))
            {
                ended.insert((f.column, row));
            }
        }
        if !ended.is_empty() {
            for s in self.sheets_mut() {
                s.cell_formulas.retain(|f| !ended.contains(&(f.column, f.row)));
            }
        }
    }

    pub(crate) fn sheets_mut(&mut self) -> impl Iterator<Item = &mut Worksheet> {
        self.windows
            .iter_mut()
            .filter_map(|w| if let Window::Workbook(b) = w { Some(b) } else { None })
            .flat_map(|b| &mut b.sheets)
    }
}

#[cfg(test)]
mod tests {
    use crate::column::{Column, ColumnData, Designation, RecalcMode, Storage};
    use crate::copy_columns::{CopyDestination, CopyParts};
    use crate::graph_data::DataCell;
    use crate::{ColumnId, Document, Project, WindowId};

    struct Sheet {
        doc: Document,
        book: WindowId,
        a: ColumnId,
        b: ColumnId,
        other: ColumnId,
    }

    /// A is 1, 2, 3; B is 10, 20, 30, of which 20 is the cell formula `=A2*10`; C is 7, 8, 9.
    fn sheet() -> Sheet {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let mut add = |v: &[f64]| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
        let (a, b, other) = (add(&[1.0, 2.0, 3.0]), add(&[10.0, 0.0, 30.0]), add(&[7.0, 8.0, 9.0]));
        let mut doc = Document::new(p);
        doc.edit("Cell Formula", |p| p.set_cell_formula(b, 1, "A2*10")).unwrap();
        let s = Sheet { doc, book, a, b, other };
        assert_eq!(s.shown(), "10 20 30");
        s
    }

    impl Sheet {
        fn shown(&self) -> String {
            let c = self.doc.project().column(self.b).unwrap();
            (0..c.len()).map(|r| c.cell_text(r)).collect::<Vec<_>>().join(" ")
        }

        fn formulas(&self) -> Vec<(ColumnId, usize)> {
            let s = &self.doc.project().workbook(self.book).unwrap().sheets[0];
            s.cell_formulas.iter().map(|f| (f.column, f.row)).collect()
        }
    }

    /// Whatever writes into a formula cell stays, and ends its formula.
    #[test]
    fn writing_into_a_formula_cell_ends_its_formula() {
        type Edit = fn(&mut Project, &At);
        struct At {
            book: WindowId,
            b: ColumnId,
            other: ColumnId,
        }
        let cases: [(&str, Edit, &str); 20] = [
            ("type", |p, s| _ = p.column_mut(s.b).unwrap().set_cell_text(1, "5"), "10 5 30"),
            ("paste", |p, s| _ = p.paste_text(s.book, 0, 1, 0, "5\n6").unwrap(), "5 6 30"),
            ("paste its value", |p, s| _ = p.paste_text(s.book, 0, 1, 1, "20").unwrap(), "10 20 30"),
            ("paste transposed", |p, s| _ = p.paste_text_transposed(s.book, 0, 1, 0, "5\t6").unwrap(), "5 6 30"),
            ("clear or cut", |p, s| _ = p.workbook_mut(s.book).unwrap().sheets[0].clear_cells(&[1], 1..2), "10 -- 30"),
            ("clear worksheet", |p, s| _ = p.clear_sheet(s.book, 0), ""),
            (
                "fill or replace",
                |p, s| {
                    for r in 0..3 {
                        p.column_mut(s.b).unwrap().set_cell_text(r, "7");
                    }
                },
                "7 7 7",
            ),
            (
                "row numbers",
                |p, s| _ = p.fill_quick(s.b, crate::fill_pattern::QuickFill::RowNumbers, 1).unwrap(),
                "1 2 3",
            ),
            (
                "row numbers in rows",
                |p, s| _ = p.fill_quick_rows(s.b, crate::fill_pattern::QuickFill::RowNumbers, 1..2, 1).unwrap(),
                "10 2 30",
            ),
            (
                "patterned numbers",
                |p, s| {
                    let pattern = crate::fill_pattern::FillPattern::Numbers {
                        from: 20.0,
                        to: 40.0,
                        inc: 10.0,
                        mode: crate::fill_pattern::FillMode::Repeat,
                        each: 1,
                        sequence: 1,
                        size: 0,
                    };
                    p.fill_pattern(s.b, &pattern, 1).unwrap();
                },
                "20 30 40",
            ),
            ("set values", |p, s| p.set_column_values(s.b, "col(C)*2", None).unwrap(), "14 16 18"),
            ("set the shown value", |p, s| p.set_column_values(s.b, "20", None).unwrap(), "20 20 20"),
            ("set some rows", |p, s| p.set_column_values(s.b, "20", Some(1..3)).unwrap(), "10 20 20"),
            (
                "calculated column",
                |p, s| p.set_column_values_with(s.b, "col(C)", None, RecalcMode::Auto).unwrap(),
                "7 8 9",
            ),
            (
                "import again",
                |p, s| {
                    let mut file = p.workbook(s.book).unwrap().clone();
                    file.sheets[0].columns[1].data = ColumnData::numeric(vec![4.0, 5.0, 6.0]);
                    file.sheets[0].cell_formulas.clear();
                    p.replace_book_data(s.book, &file).unwrap();
                },
                "4 5 6",
            ),
            (
                "import again, the shown value",
                |p, s| {
                    let mut file = p.workbook(s.book).unwrap().clone();
                    file.sheets[0].cell_formulas.clear();
                    p.replace_book_data(s.book, &file).unwrap();
                },
                "10 20 30",
            ),
            (
                "delete a point",
                |p, s| _ = p.set_cells_missing(&[DataCell { column: s.b, row: 1 }]).unwrap(),
                "10 -- 30",
            ),
            (
                "move a point",
                |p, s| _ = p.set_cell_numbers(&[(DataCell { column: s.b, row: 1 }, 5.0)]).unwrap(),
                "10 5 30",
            ),
            (
                "copy a column over it",
                |p, s| {
                    let dest = CopyDestination::Sheet { book: s.book, sheet: 0, at: Some(1) };
                    p.copy_columns_to(&[s.other], dest, CopyParts::default()).unwrap();
                },
                "7 8 9",
            ),
            (
                "paste a link",
                |p, s| p.workbook_mut(s.book).unwrap().sheets[0].set_cell_link(s.b, 1, Some((s.other, 0))),
                "10 7 30",
            ),
        ];
        let mut wrong = Vec::new();
        for (name, edit, want) in cases {
            let mut s = sheet();
            let at = At { book: s.book, b: s.b, other: s.other };
            let before = s.doc.project().clone();
            s.doc.apply(name, |p| edit(p, &at));
            let (written, left) = (s.shown(), s.formulas().len());
            let steps = s.doc.undo();
            let undone = s.doc.project() == &before;
            s.doc.redo();
            let a = s.a;
            s.doc.apply("input", |p| p.column_mut(a).unwrap().set_cell_text(1, "99"));
            let later = s.shown();
            if (written.as_str(), left, later.as_str(), steps.as_deref(), undone) != (want, 0, want, Some(name), true) {
                wrong.push(format!("{name}: '{written}', {left} formula(s), then '{later}', want '{want}'"));
            }
        }
        assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
    }

    /// Moving rows, another type or format, and the formula's own new value are no writing.
    #[test]
    fn a_formula_stays_when_nothing_is_written_into_its_cell() {
        type Edit = fn(&mut Project, &Sheet2);
        struct Sheet2 {
            book: WindowId,
            a: ColumnId,
            b: ColumnId,
            other: ColumnId,
        }
        let cases: [(&str, Edit, usize, &str); 12] = [
            ("insert", |p, s| _ = p.insert_rows(s.book, 0, &[0, 1, 2], 0, 1), 2, "20"),
            ("delete", |p, s| _ = p.delete_rows(s.book, 0, &[0, 1, 2], 0..1), 0, "20"),
            ("reverse another", |p, s| _ = p.reverse_columns(&[s.other]), 1, "20"),
            ("sort alone", |p, s| p.sort_columns(s.book, 0, &[s.b], true).unwrap(), 1, "20"),
            ("text", |p, s| p.column_mut(s.b).unwrap().convert_storage(Storage::Text), 1, "20"),
            ("text and numbers", |p, s| p.column_mut(s.b).unwrap().convert_storage(Storage::Mixed), 1, "20"),
            ("format", |p, s| p.column_mut(s.b).unwrap().format = crate::format::NumberFormat::Decimal(1), 1, "20.0"),
            ("input", |p, s| _ = p.column_mut(s.a).unwrap().set_cell_text(1, "3"), 1, "30"),
            ("type beside it", |p, s| _ = p.column_mut(s.b).unwrap().set_cell_text(0, "3"), 1, "20"),
            (
                "input, and a formula elsewhere",
                |p, s| {
                    p.column_mut(s.a).unwrap().set_cell_text(1, "3");
                    p.set_cell_formula(s.other, 0, "A1").unwrap();
                },
                1,
                "30",
            ),
            ("another formula", |p, s| p.set_cell_formula(s.b, 1, "A2+1").unwrap(), 1, "3"),
            ("copy without data", |p, s| _ = p.duplicate_sheet_without_data(s.book, 0).unwrap(), 1, "20"),
        ];
        for (name, edit, row, want) in cases {
            let mut s = sheet();
            let at = Sheet2 { book: s.book, a: s.a, b: s.b, other: s.other };
            s.doc.apply(name, |p| edit(p, &at));
            let text = |s: &Sheet| s.doc.project().column(s.b).unwrap().cell_text(row);
            assert!(s.formulas().contains(&(s.b, row)), "{name}: {:?}", s.formulas());
            assert_eq!(text(&s), want, "{name}");
            // A second edit does not take the formula's own value for something written either.
            s.doc.apply("rename", |p| p.workbook_mut(at.book).unwrap().long_name = "x".into());
            assert!(s.formulas().contains(&(s.b, row)), "{name}, and another edit");
        }
    }

    /// Paste reads the block's own formulas; the cells beside them are values.
    #[test]
    fn pasted_formulas_and_values_side_by_side() {
        let mut s = sheet();
        let book = s.book;
        let report = s.doc.edit("Paste", |p| p.paste_text(book, 0, 1, 0, "=A1*2\n5\n=A3*2")).unwrap();
        assert_eq!((report.formulas, s.shown().as_str()), (2, "2 5 6"));
        assert_eq!(s.formulas(), [(s.b, 0), (s.b, 2)]);
        let a = s.a;
        s.doc.apply("input", |p| {
            let c: &mut Column = p.column_mut(a).unwrap();
            for r in 0..3 {
                c.set_cell_text(r, "10");
            }
        });
        assert_eq!(s.shown(), "20 5 20");
    }

    /// Projects saved before T821 can hold a cell with a link and a formula. The formula won there, and still does.
    #[test]
    fn a_cell_of_an_old_project_with_a_link_and_a_formula_keeps_the_formula() {
        let mut s = sheet();
        let (a, b, book) = (s.a, s.b, s.book);
        let mut p = s.doc.project().clone();
        let link = crate::cell_links::CellLink { column: b, row: 1, source: a, source_row: 0 };
        let beside = crate::cell_links::CellLink { row: 2, ..link };
        p.workbook_mut(book).unwrap().sheets[0].cell_links = vec![link, beside];
        for replace in [false, true] {
            if replace {
                s.doc.replace(p.clone());
            } else {
                s.doc = Document::new(p.clone());
            }
            assert_eq!(s.doc.project().workbook(book).unwrap().sheets[0].cell_links, [beside]);
            assert_eq!(s.formulas(), [(b, 1)]);
            s.doc.apply("input", |p| p.column_mut(a).unwrap().set_cell_text(1, "9"));
            assert_eq!(s.shown(), "10 90 1");
        }
    }

    /// Clear Worksheet leaves a calculated column alone, with the links and formulas below the rows it fills.
    #[test]
    fn clear_worksheet_ends_nothing_in_the_columns_it_leaves() {
        let mut s = sheet();
        let (a, b, other, book) = (s.a, s.b, s.other, s.book);
        s.doc
            .edit("set up", |p| {
                p.drop_cell_formula(b, 1);
                p.set_column_values_with(b, "i*2", Some(0..1), RecalcMode::Auto).unwrap();
                let elsewhere = p.add_workbook("");
                let source = p.add_column(elsewhere, 0, Designation::Y, ColumnData::numeric(vec![7.0])).unwrap();
                let sheet = &mut p.workbook_mut(book).unwrap().sheets[0];
                sheet.set_cell_link(b, 2, Some((source, 0)));
                sheet.set_cell_link(other, 0, Some((source, 0)));
                p.set_cell_formula(b, 1, "B3*2")?;
                p.set_cell_formula(a, 0, "B3")
            })
            .unwrap();
        assert_eq!(s.shown(), "2 14 7");
        assert_eq!(s.doc.apply("Clear Worksheet", |p| p.clear_sheet(book, 0)), 2);
        assert_eq!((s.shown().as_str(), s.formulas()), ("2 14 7", vec![(b, 1)]));
        let source = s.doc.project().workbooks().nth(1).unwrap().sheets[0].columns[0].id;
        s.doc.apply("source", |p| p.column_mut(source).unwrap().set_cell_text(0, "8"));
        assert_eq!(s.shown(), "2 16 8");
        assert!(s.doc.project().column(a).unwrap().is_empty() && s.doc.project().column(other).unwrap().is_empty());
    }
}

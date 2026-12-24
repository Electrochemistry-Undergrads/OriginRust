//! File > Import > Re-Import Directly and Re-Import... (T98): the data of a workbook read again from its
//! source file, as Origin 2016's `reimport`. Measured on 2026-11-16 (`docs/spec/workbook-model.md`,
//! "Re-Import"):
//!
//! - The values are replaced by the file's (three rows became four); the graphs of the book follow.
//! - The book keeps its columns: a column the file now has in addition was not added (the book stayed at
//!   three columns when the file grew a fourth).
//! - Labels the user gave that the file does not hold stay (a comment and units typed on column B were
//!   still there); the long name read from the file's header stays the file's.
//!
//! Argos's rules for what was not measured: a column the file no longer has is emptied; extra sheets are
//! left alone. The links and formulas of the cells that the file fills end, for the file's values stay; those of
//! other cells (a total under the file's column, a column of the user's own beside it) stay with their values (T821).

use crate::cell_links::{read, write};
use crate::column::{Column, ColumnData};
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::worksheet::{Workbook, Worksheet};
use std::collections::HashMap;

/// What a re-import changed, for the status line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReimportReport {
    pub columns: usize,
    pub rows: usize,
    /// Columns of the file beyond the book's, which are not added.
    pub ignored: usize,
    /// Columns of the book the file no longer has, now empty.
    pub emptied: usize,
    /// Cell links and cell formulas that ended because the file filled their cells.
    pub ended: usize,
}

impl Project {
    /// Replaces the data of `book` with that of `fresh` (the same file read again), sheet by sheet and
    /// column by column, keeping the book's columns, their ids (so plots keep their data) and the labels
    /// the file does not give. This is the user's Re-Import; see [`Project::fill_book_data`] for opening a project.
    pub fn replace_book_data(&mut self, book: WindowId, fresh: &Workbook) -> Result<ReimportReport, ProjectError> {
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let mut report = ReimportReport::default();
        for (old, new) in b.sheets.iter_mut().zip(&fresh.sheets) {
            let filled: HashMap<ColumnId, usize> =
                old.columns.iter().zip(&new.columns).map(|(mine, src)| (mine.id, src.data.len())).collect();
            let stays = |c: ColumnId, row: usize| filled.get(&c).is_none_or(|rows| row >= *rows);
            let before = old.cell_links.len() + old.cell_formulas.len();
            old.cell_links.retain(|l| stays(l.column, l.row));
            old.cell_formulas.retain(|f| stays(f.column, f.row));
            report.ended += before - old.cell_links.len() - old.cell_formulas.len();
            // The other linked cells and formula cells keep their values, so nothing takes them for written over.
            let kept: Vec<(ColumnId, usize)> = old.cell_links.iter().map(|l| (l.column, l.row)).collect();
            let kept = kept.into_iter().chain(old.cell_formulas.iter().map(|f| (f.column, f.row)));
            let columns: HashMap<ColumnId, &Column> = old.columns.iter().map(|c| (c.id, c)).collect();
            let mut values: HashMap<ColumnId, Vec<_>> = HashMap::new();
            for (c, row) in kept {
                if let Some(column) = columns.get(&c) {
                    values.entry(c).or_default().push((row, read(column, row)));
                }
            }
            fill_sheet(old, new, &mut report);
            for c in &mut old.columns {
                c.formula = None;
                c.before_formula = None;
                c.mask.clear();
                for (row, value) in values.remove(&c.id).unwrap_or_default() {
                    write(c, row, &value);
                }
            }
        }
        Ok(report)
    }

    /// Fills the columns of `book`, which the project file keeps without their data (T534), from `fresh`, its source
    /// file read again on opening the project. The user has changed nothing, so everything that the project says about
    /// the cells and columns stays: links, formulas, masks. [`Project::settle_read_books`] works out what is
    /// calculated.
    pub fn fill_book_data(&mut self, book: WindowId, fresh: &Workbook) -> Result<ReimportReport, ProjectError> {
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let mut report = ReimportReport::default();
        for (old, new) in b.sheets.iter_mut().zip(&fresh.sheets) {
            fill_sheet(old, new, &mut report);
        }
        Ok(report)
    }
}

/// Puts the values and labels of `new` into the columns of `old`.
fn fill_sheet(old: &mut Worksheet, new: &Worksheet, report: &mut ReimportReport) {
    report.ignored += new.columns.len().saturating_sub(old.columns.len());
    for (j, col) in old.columns.iter_mut().enumerate() {
        match new.columns.get(j) {
            Some(src) => {
                col.data = src.data.clone();
                for (mine, theirs) in [
                    (&mut col.long_name, &src.long_name),
                    (&mut col.units, &src.units),
                    (&mut col.comments, &src.comments),
                ] {
                    if !theirs.is_empty() {
                        mine.clone_from(theirs);
                    }
                }
                report.columns += 1;
                report.rows = report.rows.max(src.data.len());
            }
            None => {
                col.data = match col.data {
                    ColumnData::Text(_) => ColumnData::text(Vec::new()),
                    _ => ColumnData::numeric(Vec::new()),
                };
                report.emptied += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{Column, Designation};
    use crate::ids::ColumnId;
    use crate::template::Template;
    use crate::worksheet::Worksheet;

    fn file(cols: &[(&str, Vec<f64>)]) -> Workbook {
        let mut b = Workbook::new(WindowId(0), "a");
        let mut s = Worksheet::new("a");
        for (k, (name, v)) in cols.iter().enumerate() {
            let d = if k == 0 { Designation::X } else { Designation::Y };
            let mut c = Column::new(
                ColumnId(k as u64 + 1),
                crate::column::default_short_name(k),
                d,
                ColumnData::numeric(v.clone()),
            );
            c.long_name = (*name).into();
            s.columns.push(c);
        }
        b.sheets = vec![s];
        b
    }

    #[test]
    fn values_change_columns_and_user_labels_stay_as_origin() {
        // Origin's probe: x,y,z with three rows; the user typed a comment and units on B and plotted it;
        // the file then held x,y,z,w with four rows.
        let mut p = Project::new();
        let first =
            file(&[("x", vec![1.0, 2.0, 3.0]), ("y", vec![10.0, 20.0, 30.0]), ("z", vec![100.0, 200.0, 300.0])]);
        let book = p.adopt_workbook(first);
        let ids: Vec<ColumnId> = p.workbook(book).unwrap().sheets[0].columns.iter().map(|c| c.id).collect();
        p.column_mut(ids[1]).unwrap().comments = "my note".into();
        p.column_mut(ids[1]).unwrap().units = "mA".into();
        let g = p.plot_columns(Template::Line, &[ids[1]]).unwrap();
        let again = file(&[
            ("x", vec![1.0, 2.0, 3.0, 4.0]),
            ("y", vec![11.0, 21.0, 31.0, 41.0]),
            ("z", vec![101.0, 201.0, 301.0, 401.0]),
            ("w", vec![7.0, 8.0, 9.0, 10.0]),
        ]);
        let r = p.replace_book_data(book, &again).unwrap();
        assert_eq!(r, ReimportReport { columns: 3, rows: 4, ignored: 1, emptied: 0, ended: 0 });
        let s = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(s.columns.len(), 3, "the fourth column is not added");
        assert_eq!(s.columns[1].numeric().unwrap(), [11.0, 21.0, 31.0, 41.0]);
        let b = &s.columns[1];
        assert_eq!((b.long_name.as_str(), b.comments.as_str(), b.units.as_str()), ("y", "my note", "mA"));
        assert_eq!(b.id, ids[1], "the plot keeps its column");
        assert_eq!(p.graph(g).unwrap().layers[0].plots[0].y, ids[1]);
        // A file with fewer columns empties the rest.
        let fewer = file(&[("x", vec![1.0]), ("y", vec![5.0])]);
        let r = p.replace_book_data(book, &fewer).unwrap();
        assert_eq!((r.columns, r.emptied), (2, 1));
        assert!(p.workbook(book).unwrap().sheets[0].columns[2].data.is_empty());
    }

    /// T821: a total under the file's column and a column of the user's own beside it live on; a link and a formula
    /// where the file has values end, and the report counts them.
    #[test]
    fn only_links_and_formulas_where_the_file_has_values_end() {
        let mut p = Project::new();
        let first = file(&[("x", vec![1.0, 2.0, 3.0]), ("y", vec![10.0, 20.0, 30.0])]);
        let book = p.adopt_workbook(first);
        let own = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0; 2])).unwrap();
        let ids: Vec<ColumnId> = p.workbook(book).unwrap().sheets[0].columns.iter().map(|c| c.id).collect();
        let mut d = crate::Document::new(p);
        d.edit("formulas and links", |p| {
            p.set_cell_formula(ids[1], 5, "sum(B1:B4)")?;
            p.set_cell_formula(ids[1], 0, "2+3")?;
            p.set_cell_formula(own, 0, "sum(B1:B4)")?;
            let s = &mut p.workbook_mut(book).unwrap().sheets[0];
            s.set_cell_link(own, 1, Some((ids[1], 2)));
            s.set_cell_link(ids[0], 1, Some((ids[1], 0)));
            Ok::<_, ProjectError>(())
        })
        .unwrap();
        let again = file(&[("x", vec![1.0, 2.0, 3.0, 4.0]), ("y", vec![11.0, 21.0, 31.0, 41.0])]);
        let r = d.edit("Re-import", |p| p.replace_book_data(book, &again)).unwrap();
        assert_eq!((r.ended, d.take_ended_links()), (2, 0));
        let shown = |d: &crate::Document, c: ColumnId| {
            let c = d.project().column(c).unwrap();
            (0..c.len()).map(|r| c.cell_text(r)).collect::<Vec<_>>().join(" ")
        };
        assert_eq!([shown(&d, ids[0]), shown(&d, ids[1]), shown(&d, own)], ["1 2 3 4", "11 21 31 41 -- 104", "104 31"]);
        d.apply("type", |p| p.column_mut(ids[1]).unwrap().set_cell_text(2, "1"));
        assert_eq!([shown(&d, ids[1]), shown(&d, own)], ["11 21 1 41 -- 74", "74 1"]);
    }
}

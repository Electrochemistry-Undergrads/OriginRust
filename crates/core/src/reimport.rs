//! File > Import > Re-Import Directly and Re-Import... (T98): the data of a workbook read again from its
//! source file, as Origin's `reimport`. Measured (`docs/spec/workbook-model.md`, 13l):
//!
//! - The values are replaced by the file's and the graphs of the book follow.
//! - A text file fills the columns it filled before: a column the file now has in addition is not added,
//!   and columns the user added beyond them are left as they are. One the file no longer has is emptied
//!   and loses its long name; its units and comments stay.
//! - An Excel file writes all its columns, adding those the sheet does not have. Sheets are filled in
//!   order (the first sheet read into the book's first), take the file's names, and one the file no longer
//!   has is emptied; new sheets of the file are not added.
//! - Labels the file does not give stay, and so does a column's formula. A text file is not read over a
//!   column that recalculates.

use crate::column::{Column, ColumnData};
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::worksheet::{ImportedSheet, Workbook};

/// What a re-import changed, for the status line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReimportReport {
    pub columns: usize,
    pub rows: usize,
    /// Columns of the file beyond those it filled before, which are not added (text files).
    pub ignored: usize,
    /// Columns of the book the file no longer has, now empty.
    pub emptied: usize,
    /// Columns added for an Excel file that grew wider.
    pub added: usize,
    /// Sheets of the book the Excel file no longer has, now empty.
    pub missing_sheets: Vec<String>,
}

impl Project {
    /// Why `book`'s file cannot be read into it again: a column a text file filled recalculates its formula
    /// (Origin refuses the re-import then; with Recalculate None it goes on and keeps the formula).
    pub fn check_reimport(&self, book: WindowId) -> Result<(), ProjectError> {
        let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let Some(source) = b.source.as_ref().filter(|s| s.importer != "excel") else { return Ok(()) };
        for (i, sheet) in b.sheets.iter().enumerate() {
            let width = match source.imported.get(i) {
                Some(r) => r.columns,
                None if source.imported.is_empty() => sheet.columns.len(),
                None => 0,
            };
            if let Some(c) = sheet.columns.iter().take(width).find(|c| c.is_locked()) {
                return Err(ProjectError::ReimportFormula(c.short_name.clone()));
            }
        }
        Ok(())
    }

    /// Replaces the data of `book` with that of `fresh` (the same file read again), sheet by sheet and
    /// column by column, keeping the book's columns, their ids (so plots keep their data) and the labels
    /// the file does not give. A `fresh` with a source also becomes the book's source.
    pub fn replace_book_data(&mut self, book: WindowId, fresh: &Workbook) -> Result<ReimportReport, ProjectError> {
        let source = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?.source.clone();
        let excel = source.as_ref().is_some_and(|s| s.importer == "excel");
        let recorded = source.map(|s| s.imported).unwrap_or_default();
        // A column id for each column an Excel file may add.
        let wider: usize = if excel { fresh.sheets.iter().map(|s| s.columns.len()).sum() } else { 0 };
        let mut spare: Vec<ColumnId> = (0..wider).map(|_| ColumnId(self.fresh_id())).collect();

        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let mut report = ReimportReport::default();
        let mut now = Vec::new();
        for i in 0..b.sheets.len() {
            let old_len = b.sheets[i].columns.len();
            let was = match recorded.get(i) {
                Some(r) => r.clone(),
                // Saved before the columns were noted: every column of the sheet is the file's.
                None if recorded.is_empty() => ImportedSheet { name: b.sheets[i].name.clone(), columns: old_len },
                // A sheet added since the import.
                None => break,
            };
            let new = fresh.sheets.get(i);
            if new.is_none() {
                if recorded.is_empty() {
                    break;
                }
                report.missing_sheets.push(b.sheets[i].name.clone());
            }
            let new_len = new.map_or(0, |s| s.columns.len());
            let width = if excel { was.columns.max(new_len) } else { was.columns };
            for j in 0..width {
                match new.and_then(|s| s.columns.get(j)) {
                    Some(src) => {
                        let sheet = &mut b.sheets[i];
                        if j >= sheet.columns.len() {
                            let Some(id) = spare.pop() else { break };
                            let name = sheet.next_short_name();
                            sheet.columns.push(Column::new(id, name, src.designation, src.data.clone()));
                            report.added += 1;
                        }
                        let col = &mut sheet.columns[j];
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
                        col.mask.clear();
                        report.columns += 1;
                        report.rows = report.rows.max(src.data.len());
                    }
                    None => {
                        let Some(col) = b.sheets[i].columns.get_mut(j) else { continue };
                        col.data = match col.data {
                            ColumnData::Text(_) => ColumnData::text(Vec::new()),
                            _ => ColumnData::numeric(Vec::new()),
                        };
                        // A text file's header sets the long names, also to nothing.
                        if !excel {
                            col.long_name.clear();
                        }
                        col.mask.clear();
                        report.emptied += 1;
                    }
                }
            }
            report.ignored += new_len.saturating_sub(width);
            // An Excel sheet takes the file's name; one the file lost keeps it, to be found again.
            let mut name = was.name.clone();
            if excel && let Some(new) = new {
                name.clone_from(&new.name);
                let free = std::iter::once(new.name.clone())
                    .chain((1..).map(|n| format!("{}{n}", new.name)))
                    .find(|n| !b.sheets.iter().enumerate().any(|(k, s)| k != i && s.name.eq_ignore_ascii_case(n)))
                    .expect("the name sequence is unbounded");
                // As Origin: a name a later sheet still has gets a number (swapped names give One1).
                b.sheets[i].name = free;
            }
            now.push(ImportedSheet { name, columns: width });
        }
        if let Some(source) = b.source.as_mut() {
            if let Some(fresh) = &fresh.source {
                source.clone_from(fresh);
            }
            source.imported = now;
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{Designation, RecalcMode};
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
        assert_eq!(r, ReimportReport { columns: 3, rows: 4, ignored: 1, ..Default::default() });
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

    /// Adopts `file` as imported by `importer`.
    fn import(p: &mut Project, mut file: Workbook, importer: &str) -> WindowId {
        file.source = Some(crate::worksheet::ImportSource::new("f", importer));
        p.adopt_workbook(file)
    }

    #[test]
    fn a_text_file_leaves_added_columns_and_drops_the_long_name_of_one_it_lost() {
        // Origin: x,y,z,w imported, the file then held x,y,z; D had a long name, units and a comment typed.
        let mut p = Project::new();
        let four = file(&[("x", vec![1.0]), ("y", vec![2.0]), ("z", vec![3.0]), ("w", vec![4.0])]);
        let book = import(&mut p, four, "ascii");
        let added = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![7.0])).unwrap();
        let d = p.workbook(book).unwrap().sheets[0].columns[3].id;
        let c = p.column_mut(d).unwrap();
        (c.units, c.comments) = ("du".into(), "dc".into());
        let three = file(&[("x", vec![5.0]), ("y", vec![6.0]), ("z", vec![8.0])]);
        let r = p.replace_book_data(book, &three).unwrap();
        assert_eq!((r.columns, r.emptied, r.ignored), (3, 1, 0));
        let c = p.column(d).unwrap();
        assert!(c.data.is_empty());
        assert_eq!((c.long_name.as_str(), c.units.as_str(), c.comments.as_str()), ("", "du", "dc"));
        assert_eq!(p.column(added).unwrap().numeric().unwrap(), [7.0], "the user's column stays");
    }

    #[test]
    fn a_recalculating_column_of_a_text_file_refuses_the_re_import() {
        let mut p = Project::new();
        let book = import(&mut p, file(&[("x", vec![1.0]), ("y", vec![2.0])]), "ascii");
        let y = p.workbook(book).unwrap().sheets[0].columns[1].id;
        let c = p.column_mut(y).unwrap();
        c.formula = Some("col(A)*3".into());
        assert!(p.check_reimport(book).is_ok(), "Recalculate None goes on");
        for mode in [RecalcMode::Auto, RecalcMode::Manual] {
            p.column_mut(y).unwrap().recalc = mode;
            assert!(matches!(p.check_reimport(book), Err(ProjectError::ReimportFormula(n)) if n == "B"));
        }
        // A column the user added may recalculate.
        p.column_mut(y).unwrap().recalc = RecalcMode::None;
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        let c = p.column_mut(c).unwrap();
        (c.formula, c.recalc) = (Some("col(A)".into()), RecalcMode::Auto);
        assert!(p.check_reimport(book).is_ok());
        // And the formula text stays on a column read again.
        p.replace_book_data(book, &file(&[("x", vec![3.0]), ("y", vec![4.0])])).unwrap();
        assert_eq!(p.column(y).unwrap().formula.as_deref(), Some("col(A)*3"));
        assert_eq!(p.column(y).unwrap().numeric().unwrap(), [4.0]);
    }

    /// An Excel file: each sheet's name and its columns' first values.
    fn excel(sheets: &[(&str, &[f64])]) -> Workbook {
        let mut b = file(&[]);
        b.sheets = sheets
            .iter()
            .map(|(name, v)| {
                let mut s = file(&v.iter().map(|&v| ("", vec![v])).collect::<Vec<_>>()).sheets.remove(0);
                s.name = (*name).into();
                s
            })
            .collect();
        b
    }

    fn values(p: &Project, book: WindowId) -> Vec<(String, Vec<Option<f64>>)> {
        let b = p.workbook(book).unwrap();
        let first = |c: &Column| c.numeric().and_then(|v| v.first().copied());
        b.sheets.iter().map(|s| (s.name.clone(), s.columns.iter().map(first).collect())).collect()
    }

    #[test]
    fn an_excel_file_adds_columns_fills_sheets_in_order_and_empties_lost_ones() {
        let mut p = Project::new();
        let first = excel(&[("One", &[1.0, 2.0]), ("Two", &[3.0, 4.0])]);
        let book = import(&mut p, first, "excel");
        // Wider and renamed by the user: the first sheet read goes into the first, under the file's name.
        p.workbook_mut(book).unwrap().sheets[1].name = "Mine".into();
        let wider = excel(&[("One", &[11.0, 12.0, 13.0]), ("Two", &[14.0, 15.0, 16.0])]);
        let r = p.replace_book_data(book, &wider).unwrap();
        assert_eq!((r.added, r.ignored), (2, 0));
        assert_eq!(values(&p, book)[1], ("Two".to_string(), vec![Some(14.0), Some(15.0), Some(16.0)]));
        // Narrower and one sheet fewer: what the file lost is emptied and the report names the sheet.
        let r = p.replace_book_data(book, &excel(&[("One", &[21.0])])).unwrap();
        assert_eq!(r.missing_sheets, ["Two"]);
        assert_eq!(values(&p, book)[0].1, [Some(21.0), None, None]);
        assert_eq!(values(&p, book)[1].1, [None, None, None]);
        // The sheet comes back.
        p.replace_book_data(book, &wider).unwrap();
        assert_eq!(values(&p, book)[1].1, [Some(14.0), Some(15.0), Some(16.0)]);
    }

    #[test]
    fn swapped_excel_sheet_names_get_a_number_as_in_origin() {
        let mut p = Project::new();
        let book = import(&mut p, excel(&[("One", &[1.0]), ("Two", &[2.0])]), "excel");
        let b = p.workbook_mut(book).unwrap();
        (b.sheets[0].name, b.sheets[1].name) = ("Two".into(), "One".into());
        p.replace_book_data(book, &excel(&[("One", &[5.0]), ("Two", &[6.0])])).unwrap();
        let names: Vec<String> = values(&p, book).into_iter().map(|v| v.0).collect();
        assert_eq!(names, ["One1", "Two"]);
    }
}

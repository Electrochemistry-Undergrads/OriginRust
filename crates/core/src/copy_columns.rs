//! Copy Columns to... (T89), as Origin 2016's `colcopy` (Copy Data, Copy Format, Long Name, Units,
//! Comments, User-Defined Parameters; destination a new book, a new sheet of a book, or a column of
//! a sheet). Measured on 2026-11-16 (`docs/spec/workbook-model.md`, "Copy Columns to"):
//!
//! - With no destination (`<new>!<new>`) the copies go to a new sheet of the source's book (Sheet2,
//!   Sheet3, ...; re-measured 2026-12-02, T89), named A, B, ... from the first column, with their
//!   designation (a Y-error column stays one), long name, units, comments and display format; the
//!   formula is not copied (the values are). A new book is the window's other choice.
//! - User-Defined Parameters (`usrdef`) are matched by name (measured 2026-12-02): the source's
//!   parameter overwrites the one of the same name, a name the destination lacks is added, and the
//!   destination's other parameters keep their values. Unticked, the destination keeps its own.
//! - Into a column of a sheet the copies overwrite that column and the ones to its right, adding
//!   columns where the sheet ends; an overwritten column keeps its short name, a new one takes the
//!   next free letter. The sheet grows to the rows of the copies.
//! - To `<new>` the copies are added after the last column; to `<new>!<new>` they fill a new sheet.

use crate::analysis::{free_sheet_name, take_rows};
use crate::column::{Column, ColumnData, Designation, RecalcMode};
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::worksheet::Worksheet;
use std::collections::HashMap;
use std::sync::Arc;

/// Where Copy Columns to puts the copies.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyDestination {
    /// A new workbook.
    NewBook,
    /// A new sheet added to this workbook (Origin's default, `<new>!<new>`, in the source's book).
    NewSheet(WindowId),
    /// Sheet `sheet` of a workbook, from column position `at` (overwriting); `None` adds them after
    /// the last column.
    Sheet { book: WindowId, sheet: usize, at: Option<usize> },
}

/// What is copied of each column (Origin's check boxes; all on by default).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CopyParts {
    pub data: bool,
    /// Copy only source rows shown by the worksheet filter.
    pub ignore_hidden_rows: bool,
    pub format: bool,
    pub long_name: bool,
    pub units: bool,
    pub comments: bool,
    pub params: bool,
}

impl Default for CopyParts {
    fn default() -> Self {
        CopyParts {
            data: true,
            ignore_hidden_rows: true,
            format: true,
            long_name: true,
            units: true,
            comments: true,
            params: true,
        }
    }
}

impl Project {
    /// Copies `sources` (in this order) to `dest`. Returns the workbook and the ids of the columns
    /// written.
    pub fn copy_columns_to(
        &mut self,
        sources: &[ColumnId],
        dest: CopyDestination,
        parts: CopyParts,
    ) -> Result<(WindowId, Vec<ColumnId>), ProjectError> {
        // Snapshot all sources before touching the destination, which can overlap them.
        let mut shown_by_sheet = HashMap::new();
        let copies: Vec<Column> = sources
            .iter()
            .map(|&c| -> Result<Column, ProjectError> {
                let (_, sheet, source) = self.locate(c).ok_or(ProjectError::NoSuchColumn(c))?;
                let mut copy = source.clone();
                // A copy is the user's column, not one Re-Import fills (T98).
                copy.imported_sheet = None;
                copy.made_up = false;
                if parts.data
                    && parts.ignore_hidden_rows
                    && let Some(shown) = shown_by_sheet
                        .entry(std::ptr::from_ref(sheet))
                        .or_insert_with(|| sheet.shown_rows(sheet.row_count()))
                {
                    let len = source.data.len();
                    // The visible row order is shared by all columns of this sheet. A short
                    // column stops after its last stored row.
                    let end = shown.partition_point(|&r| r < len);
                    if end < len {
                        copy.data = take_rows(&source.data, &shown[..end], len);
                    }
                }
                Ok(copy)
            })
            .collect::<Result<_, _>>()?;
        let (book, sheet, at) = match dest {
            CopyDestination::NewBook => {
                let long = self.locate(sources[0]).map(|(b, _, _)| b.long_name.clone()).unwrap_or_default();
                (self.add_workbook(&long), 0, Some(0))
            }
            CopyDestination::NewSheet(book) => {
                let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
                let name = free_sheet_name(&b.sheets, "Sheet");
                b.sheets.push(Worksheet::new(&name));
                (book, b.sheets.len() - 1, Some(0))
            }
            CopyDestination::Sheet { book, sheet, at } => (book, sheet, at),
        };
        let mut ids = Vec::new();
        for (k, src) in copies.into_iter().enumerate() {
            let fresh = ColumnId(self.fresh_id());
            let ws = self
                .workbook_mut(book)
                .ok_or(ProjectError::NoSuchWindow(book))?
                .sheets
                .get_mut(sheet)
                .ok_or(ProjectError::NoSuchLayer(sheet))?;
            let pos = at.map(|a| a + k).filter(|&p| p < ws.columns.len());
            let target = match pos {
                Some(p) => &mut ws.columns[p],
                None => {
                    let name = ws.next_short_name();
                    // A new column is Y unless Copy Format passes the source's designation on (measured).
                    let designation = if parts.format { src.designation } else { Designation::Y };
                    ws.columns.push(Column::new(fresh, name, designation, ColumnData::default()));
                    ws.columns.last_mut().expect("just pushed")
                }
            };
            if parts.data {
                target.data = src.data.clone();
                target.formula = None;
                target.before_formula = None;
            } else {
                // Measured: with Copy Data cleared the destination column is emptied (its labels and format
                // follow the other boxes).
                target.data = ColumnData::default();
            }
            let id = target.id;
            ws.cells_written(&[id], None);
            let target = ws.column_mut(id).expect("the column just written");
            if parts.format {
                // Copy Format carries the designation and the display format, not the column width (measured).
                target.designation = src.designation;
                target.format = src.format;
            }
            if parts.long_name {
                target.long_name = src.long_name.clone();
            }
            if parts.units {
                target.units = src.units.clone();
            }
            if parts.comments {
                target.comments = src.comments.clone();
            }
            if parts.params {
                // By name, as Origin's `usrdef`: the destination's other parameters stay.
                target.params.extend(src.params.clone());
            }
            ids.push(target.id);
        }
        Ok((book, ids))
    }
}

impl Project {
    /// Mirror Columns (T435, Origin 2026b's mirror columns; Argos's own design): copies `sources` to
    /// `dest` as [`Project::copy_columns_to`] does (every row), then gives each copy the reference
    /// `["Book"]"Sheet"!col(A)` to its source with Recalculate Auto, so it follows every change of the
    /// source and cannot be edited by hand. The copies remember their source (`Column::mirror_of`).
    pub fn mirror_columns_to(
        &mut self,
        sources: &[ColumnId],
        dest: CopyDestination,
        parts: CopyParts,
    ) -> Result<(WindowId, Vec<ColumnId>), String> {
        let refs: Vec<String> = sources
            .iter()
            .map(|&c| self.mirror_reference(c).ok_or_else(|| format!("there is no column with id {c:?}")))
            .collect::<Result<_, String>>()?;
        let parts = CopyParts { data: true, ignore_hidden_rows: false, ..parts };
        let (book, ids) = self.copy_columns_to(sources, dest, parts).map_err(|e| e.to_string())?;
        for ((id, reference), &source) in ids.iter().zip(&refs).zip(sources) {
            self.set_column_values_with(*id, reference, None, RecalcMode::Auto).map_err(|e| e.to_string())?;
            if let Some(c) = self.column_mut(*id) {
                c.mirror_of = Some(source);
                if c.comments.is_empty() {
                    c.comments = format!("Mirror of {reference}");
                }
            }
        }
        Ok((book, ids))
    }

    /// The column that `id` mirrors, while its mirror formula stays (Recalculate Auto, a formula
    /// that names the source); `None` for any other column.
    pub fn mirror_source(&self, id: ColumnId) -> Option<ColumnId> {
        let c = self.column(id)?;
        let source = c.mirror_of?;
        let (_, _, src) = self.locate(source)?;
        let formula = c.formula.as_deref()?;
        (c.recalc == RecalcMode::Auto && formula.ends_with(&format!("!col({})", src.short_name))).then_some(source)
    }

    /// Mirror Sheet (T586): a new last sheet of `book` whose columns mirror every column of sheet
    /// `sheet` ([`Project::mirror_columns_to`], with their labels and formats), named after the
    /// source with `_Mirror` (then a number when that name is taken) and made active. Columns
    /// added to the source later are not mirrored. Returns the new sheet's index.
    pub fn mirror_sheet(&mut self, book: WindowId, sheet: usize) -> Result<usize, String> {
        let b = self.workbook(book).ok_or_else(|| format!("there is no workbook with id {book:?}"))?;
        let src = b.sheets.get(sheet).ok_or_else(|| format!("the workbook has no sheet {}", sheet + 1))?;
        if src.columns.is_empty() {
            return Err(format!("sheet {} has no columns to mirror", src.name));
        }
        let sources: Vec<ColumnId> = src.columns.iter().map(|c| c.id).collect();
        let base = format!("{}_Mirror", src.name);
        let name = std::iter::once(base.clone())
            .chain((2..).map(|n| format!("{base}{n}")))
            .find(|n| !b.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(n)))
            .expect("the sequence is unbounded");
        let long = if src.long_name.is_empty() { String::new() } else { format!("{} (mirror)", src.long_name) };
        self.mirror_columns_to(&sources, CopyDestination::NewSheet(book), CopyParts::default())?;
        let b = self.workbook_mut(book).ok_or_else(|| format!("there is no workbook with id {book:?}"))?;
        let at = b.sheets.len() - 1;
        b.sheets[at].name = name;
        b.sheets[at].long_name = long;
        b.sheets[at].mirror_sheet = true;
        b.active_sheet = at;
        Ok(at)
    }

    /// The reference a mirror of `source` reads: `["Book1"]"Sheet1"!col(A)`.
    fn mirror_reference(&self, source: ColumnId) -> Option<String> {
        let (b, s, col) = self.locate(source)?;
        Some(format!("[\"{}\"]\"{}\"!col({})", b.name, s.name, col.short_name))
    }

    /// Keeps mirrors in step after every edit (T615; [`crate::Document`] calls it before the
    /// recalculation): a mirror whose source book, sheet or column was renamed reads the new
    /// reference, and a sheet made by Mirror Sheet takes mirrors of the columns added to its source
    /// sheet, kept in the source's column order. A mirror whose source column was deleted stops mirroring
    /// (T638): it keeps its values as plain data, as Stop Mirroring does, instead of a formula that cannot
    /// run. Returns whether anything changed.
    pub fn sync_mirrors(&mut self) -> bool {
        let mirrors: Vec<(ColumnId, ColumnId)> = self
            .workbooks()
            .flat_map(|b| b.sheets.iter().flat_map(|s| &s.columns))
            .filter(|c| c.recalc == RecalcMode::Auto && c.formula.as_deref().is_some_and(is_mirror_formula))
            .filter_map(|c| Some((c.id, c.mirror_of?)))
            .collect();
        if mirrors.is_empty() {
            return false;
        }
        let mut changed = false;
        for (id, source) in mirrors {
            let Some(reference) = self.mirror_reference(source) else {
                // T638: the source column is gone; this runs before the recalculation, so the values stay.
                if self.column(source).is_none() {
                    let c = self.column_mut(id).expect("listed above");
                    c.recalc = RecalcMode::None;
                    c.mirror_of = None;
                    changed = true;
                }
                continue;
            };
            let c = self.column_mut(id).expect("listed above");
            if c.formula.as_deref() != Some(reference.as_str()) {
                c.formula = Some(reference);
                changed = true;
            }
        }
        // Mirror sheets: the source columns no column of the sheet mirrors yet.
        let mut jobs = Vec::new();
        for b in self.workbooks() {
            for (i, s) in b.sheets.iter().enumerate().filter(|(_, s)| s.mirror_sheet) {
                let mirrored: Vec<ColumnId> = s.columns.iter().filter_map(|c| self.mirror_source(c.id)).collect();
                let Some((_, source_sheet, _)) = mirrored.first().and_then(|&c| self.locate(c)) else { continue };
                let order: Vec<ColumnId> = source_sheet.columns.iter().map(|c| c.id).collect();
                let missing: Vec<ColumnId> = order.iter().copied().filter(|c| !mirrored.contains(c)).collect();
                if !missing.is_empty() {
                    jobs.push((b.id, i, missing, order));
                }
            }
        }
        for (book, sheet, missing, order) in jobs {
            let dest = CopyDestination::Sheet { book, sheet, at: None };
            if self.mirror_columns_to(&missing, dest, CopyParts::default()).is_err() {
                continue;
            }
            changed = true;
            let rank = |p: &Project, c: ColumnId| {
                p.mirror_source(c).and_then(|s| order.iter().position(|&o| o == s)).unwrap_or(usize::MAX)
            };
            let ranks: HashMap<ColumnId, usize> = self.workbook(book).expect("the job's book").sheets[sheet]
                .columns
                .iter()
                .map(|c| (c.id, rank(self, c.id)))
                .collect();
            let s = &mut self.workbook_mut(book).expect("the job's book").sheets[sheet];
            s.columns.sort_by_key(|c| ranks[&c.id]);
        }
        changed
    }

    /// A column's place as the Column Properties window shows it: `[Book1]Sheet1!A`.
    pub fn column_place(&self, id: ColumnId) -> Option<String> {
        let (b, s, c) = self.locate(id)?;
        Some(format!("[{}]{}!{}", b.name, s.name, c.short_name))
    }

    /// Stop Mirroring (T586): the mirror keeps its values as plain data (Recalculate None, the
    /// formula kept as history, as for any formula set to None) and forgets its source. Returns
    /// whether `id` was a mirror.
    pub fn stop_mirroring(&mut self, id: ColumnId) -> bool {
        if self.mirror_source(id).is_none() {
            return false;
        }
        let c = self.column_mut(id).expect("mirror_source found it");
        c.recalc = RecalcMode::None;
        c.mirror_of = None;
        true
    }

    /// Fills every live mirror with its source's values (T639): a project file stores a mirror's values once,
    /// in its source, and reading it calls this. A number in a masked row of the source is missing in the mirror,
    /// as its formula reads it (T821). Mirrors of mirrors settle over a few passes. Returns whether any column changed.
    pub fn refill_mirrors(&mut self) -> bool {
        // Loading calls this before the document gives the columns the project's masking switch.
        self.apply_mask_switch();
        let mut changed = false;
        for _ in 0..8 {
            let jobs: Vec<(ColumnId, ColumnId)> = self
                .workbooks()
                .flat_map(|b| b.sheets.iter().flat_map(|s| &s.columns))
                .filter_map(|c| Some((c.id, self.mirror_source(c.id)?)))
                .collect();
            let mut pass = false;
            for (mirror, source) in jobs {
                let Some(data) = self.column(source).map(mirrored_data) else { continue };
                if let Some(c) = self.column_mut(mirror)
                    && c.data != data
                {
                    c.data = data;
                    pass = true;
                }
            }
            changed |= pass;
            if !pass {
                break;
            }
        }
        changed
    }

    /// The columns that mirror `id` (in project order).
    pub fn mirrors_of(&self, id: ColumnId) -> Vec<ColumnId> {
        self.workbooks()
            .flat_map(|b| b.sheets.iter().flat_map(|s| &s.columns))
            .filter(|c| c.mirror_of == Some(id))
            .map(|c| c.id)
            .filter(|&m| self.mirror_source(m) == Some(id))
            .collect()
    }
}

/// The values a mirror of `source` holds: its cells, the numbers in masked rows missing and the texts as they are.
fn mirrored_data(source: &Column) -> ColumnData {
    let mut data = source.data.clone();
    let masked: Vec<usize> = source.masked_in_data().collect();
    if !masked.is_empty()
        && let ColumnData::Numeric(numbers) | ColumnData::Mixed { numbers, .. } = &mut data
    {
        let numbers = Arc::make_mut(numbers);
        for row in masked {
            if let Some(x) = numbers.get_mut(row) {
                *x = f64::NAN;
            }
        }
    }
    data
}

/// Whether `formula` is a mirror's whole-column reference `["Book"]"Sheet"!col(A)`.
fn is_mirror_formula(formula: &str) -> bool {
    formula.starts_with("[\"") && formula.ends_with(')') && formula.contains("\"!col(")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::NumberFormat;

    /// Origin's probe book Src: A 1..4 (X), B 10..40 (Bee, mA), C = i*2 (Y error), D 7..9.
    fn src() -> (Project, WindowId, Vec<ColumnId>) {
        let mut p = Project::new();
        let b = p.add_workbook("Src");
        let a = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let bb = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0, 30.0, 40.0])).unwrap();
        let c = p.add_column(b, 0, Designation::YError, ColumnData::numeric(vec![2.0, 4.0, 6.0, 8.0])).unwrap();
        let d = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![7.0, 8.0, 9.0])).unwrap();
        {
            let col = p.column_mut(bb).unwrap();
            col.long_name = "Bee".into();
            col.units = "mA".into();
        }
        p.column_mut(c).unwrap().formula = Some("i*2".into());
        (p, b, vec![a, bb, c, d])
    }

    fn names(p: &Project, book: WindowId, sheet: usize) -> Vec<(String, Designation)> {
        p.workbook(book).unwrap().sheets[sheet].columns.iter().map(|c| (c.short_name.clone(), c.designation)).collect()
    }

    /// T435: a mirror follows its source through every edit, cannot be typed into, and both sides
    /// know the relationship.
    #[test]
    fn mirrors_follow_their_source_and_know_it() {
        let (p, src_book, c) = src();
        let mut doc = crate::Document::new(p);
        let (book, ids) = doc
            .edit("Mirror columns", |p| {
                p.mirror_columns_to(&[c[1], c[3]], CopyDestination::NewBook, CopyParts::default())
            })
            .unwrap();
        assert_ne!(book, src_book);
        assert_eq!(doc.project().numeric(ids[0]).unwrap(), [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(doc.project().column(ids[0]).unwrap().long_name, "Bee");
        assert_eq!(doc.project().mirror_source(ids[0]), Some(c[1]));
        assert_eq!(doc.project().mirrors_of(c[1]), [ids[0]]);
        assert!(doc.project().column(ids[1]).unwrap().comments.starts_with("Mirror of [\"Book1\"]\"Sheet1\"!col(D)"));
        // The source changes; the mirror follows in the same undo step.
        doc.edit("Edit", |p| -> Result<(), String> {
            p.column_mut(c[1]).unwrap().data = ColumnData::numeric(vec![1.0, 2.0]);
            Ok(())
        })
        .unwrap();
        assert_eq!(doc.project().numeric(ids[0]).unwrap(), [1.0, 2.0]);
        // A new formula on the mirror ends the relationship.
        doc.edit("Set", |p| p.set_column_values(ids[0], "i", None)).unwrap();
        assert_eq!(doc.project().mirror_source(ids[0]), None);
        assert!(doc.project().mirrors_of(c[1]).is_empty());
    }

    /// T639: emptied mirrors (as a project file stores them) are refilled from their sources, also through
    /// a mirror of a mirror.
    #[test]
    fn refill_mirrors_copies_the_source_values_back() {
        let (mut p, _, c) = src();
        let (_, ids) = p.mirror_columns_to(&[c[1]], CopyDestination::NewBook, CopyParts::default()).unwrap();
        let (_, again) = p.mirror_columns_to(&[ids[0]], CopyDestination::NewBook, CopyParts::default()).unwrap();
        for id in [ids[0], again[0]] {
            p.column_mut(id).unwrap().data = ColumnData::numeric(Vec::new());
        }
        assert!(p.refill_mirrors());
        assert_eq!(p.numeric(ids[0]).unwrap(), [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(p.numeric(again[0]).unwrap(), [10.0, 20.0, 30.0, 40.0]);
        assert!(!p.refill_mirrors(), "nothing left to fill");
    }

    /// T638: deleting a mirror's source column leaves the mirror as plain data with its values.
    #[test]
    fn a_mirror_whose_source_is_deleted_keeps_its_values() {
        let (p, _, c) = src();
        let mut doc = crate::Document::new(p);
        let (_, ids) = doc
            .edit("Mirror columns", |p| p.mirror_columns_to(&[c[1]], CopyDestination::NewBook, CopyParts::default()))
            .unwrap();
        assert_eq!(doc.project().mirror_source(ids[0]), Some(c[1]));
        doc.edit("Delete", |p| -> Result<(), String> {
            for b in p.windows.iter_mut() {
                if let crate::project::Window::Workbook(b) = b {
                    for s in &mut b.sheets {
                        s.columns.retain(|col| col.id != c[1]);
                    }
                }
            }
            Ok(())
        })
        .unwrap();
        let m = doc.project().column(ids[0]).unwrap();
        assert_eq!(m.recalc, RecalcMode::None, "no longer recalculated from a missing source");
        assert_eq!(m.mirror_of, None);
        assert_eq!(doc.project().numeric(ids[0]).unwrap(), [10.0, 20.0, 30.0, 40.0], "its values stay");
        // Undo brings the source and the relationship back.
        doc.undo();
        assert_eq!(doc.project().mirror_source(ids[0]), Some(c[1]));
    }

    /// T821: the rows of a mirror are those of its source: sorting or filtering them where the mirror stands is
    /// refused and names the source, and nothing changes.
    #[test]
    fn a_mirror_is_not_sorted_or_filtered_away_from_its_source() {
        use crate::sheetops::SortKey;
        type Edit = fn(&mut Project, WindowId, usize, &[ColumnId]) -> Result<(), crate::analysis::AnalysisError>;
        let edits: [(&str, Edit); 6] = [
            ("sort sheet", |p, b, s, c| p.sort_sheet(b, s, c[0], true)),
            ("sort range", |p, b, s, c| p.sort_range(b, s, c[0], &c[..2], true)),
            ("sort rows of a range", |p, b, s, c| p.sort_range_in_rows(b, s, c[0], c, true, 1..3)),
            ("sort columns", |p, b, s, c| p.sort_columns(b, s, &c[..2], true)),
            ("nested sort", |p, b, s, c| p.sort_nested(b, s, &[SortKey { column: c[0], descending: true }], &[])),
            ("filter", |p, b, s, _| p.filter_sheet(b, s, "col(A)>2 && col(A)!=30", false).map(|_| ())),
        ];
        let (mut p, b, c) = src();
        // Sheet2 is a mirror sheet; Book2 has two columns of the user's and a mirror of the source's first column.
        let at = p.mirror_sheet(b, 0).unwrap();
        let mirrors: Vec<ColumnId> = p.workbook(b).unwrap().sheets[at].columns.iter().map(|c| c.id).collect();
        let own = p.add_workbook("");
        let data = || ColumnData::numeric(vec![10.0, 20.0, 30.0, 40.0]);
        let x = p.add_column(own, 0, Designation::X, data()).unwrap();
        let y = p.add_column(own, 0, Designation::Y, data()).unwrap();
        let dest = CopyDestination::Sheet { book: own, sheet: 0, at: None };
        let single = p.mirror_columns_to(&[c[0]], dest, CopyParts::default()).unwrap().1[0];
        let mut doc = crate::Document::new(p);
        let before = doc.project().clone();
        for (name, edit) in edits {
            for (book, sheet, columns) in [(b, at, mirrors.clone()), (own, 0, vec![x, single, y])] {
                let said = doc.edit(name, |p| edit(p, book, sheet, &columns)).map_err(|e| e.to_string());
                let said = said.expect_err(name);
                assert!(said.contains("[Book1]Sheet1"), "{name}: {said}");
                assert!(doc.project() == &before && doc.undo_label().is_none(), "{name}: nothing changed");
            }
        }
        // The user's own columns can be sorted beside the mirror, and rows can be copied to a new sheet.
        doc.edit("sort range", |p| p.sort_range(own, 0, x, &[x, y], true)).unwrap();
        assert_eq!(doc.project().numeric(y).unwrap(), [40.0, 30.0, 20.0, 10.0]);
        assert_eq!(doc.project().numeric(single), before.numeric(single));
        doc.edit("filter", |p| p.filter_sheet(b, at, "col(B)>15", true)).unwrap();
        // The source is sorted and its mirrors follow.
        doc.edit("sort", |p| p.sort_sheet(b, 0, c[1], true)).unwrap();
        assert_eq!(doc.project().numeric(mirrors[1]).unwrap(), [40.0, 30.0, 20.0, 10.0]);
        // After Stop Mirroring the column is the user's.
        doc.apply("Stop mirroring", |p| p.stop_mirroring(single));
        doc.edit("sort", |p| p.sort_sheet(own, 0, x, false)).unwrap();
    }

    /// T821: a mirror in the same sheet as its source moves with it, and a calculated column of the sheet's own
    /// columns does too; a column calculated from another sheet keeps the order of that sheet.
    #[test]
    fn a_calculated_column_is_sorted_with_the_columns_it_reads() {
        let (mut p, b, c) = src();
        let dest = CopyDestination::Sheet { book: b, sheet: 0, at: None };
        let mirror = p.mirror_columns_to(&[c[1]], dest, CopyParts::default()).unwrap().1[0];
        let mut doc = crate::Document::new(p);
        for descending in [true, false] {
            doc.edit("sort", |p| p.sort_sheet(b, 0, mirror, descending)).unwrap();
            assert_eq!(doc.project().numeric(mirror).unwrap(), doc.project().numeric(c[1]).unwrap());
            assert_eq!(doc.project().numeric(mirror).unwrap()[0], if descending { 40.0 } else { 10.0 });
        }
        doc.edit("filter", |p| p.filter_sheet(b, 0, "col(B)>15", false)).unwrap();
        assert_eq!(doc.project().numeric(mirror).unwrap(), [20.0, 30.0, 40.0]);
        assert!(doc.edit("sort", |p| p.sort_columns(b, 0, &[mirror], true)).is_err(), "without its source");
        let other = doc.apply("book", |p| {
            let k = p.add_workbook("");
            let own = p.add_column(k, 0, Designation::Y, ColumnData::numeric(vec![1.0, 3.0, 2.0])).unwrap();
            let far = p.add_column(k, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
            p.set_column_values_with(far, "[Book1]Sheet1!col(B)*2", None, RecalcMode::Auto).unwrap();
            p.workbook_mut(k).unwrap().sheets[0].set_note(far, 0, "beside 20");
            let own_twice = p.add_column(k, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
            p.set_column_values_with(own_twice, "col(A)*2", None, RecalcMode::Manual).unwrap();
            (k, own, far, own_twice)
        });
        doc.edit("sort", |p| p.sort_sheet(other.0, 0, other.1, true)).unwrap();
        assert_eq!(doc.project().numeric(other.1).unwrap(), [3.0, 2.0, 1.0]);
        assert_eq!(doc.project().numeric(other.2).unwrap(), [40.0, 60.0, 80.0]);
        assert_eq!(doc.project().workbook(other.0).unwrap().sheets[0].note(other.2, 0), Some("beside 20"));
        assert_eq!(doc.project().numeric(other.3).unwrap(), [6.0, 4.0, 2.0]);
        // Sorting by it would give an order that it does not show; sorted alone it goes with the column it reads.
        let before = doc.project().clone();
        for refused in [
            doc.edit("sort", |p| p.sort_sheet(other.0, 0, other.2, true)),
            doc.edit("sort", |p| p.sort_range(other.0, 0, other.3, &[other.3], false)),
            doc.edit("sort", |p| p.sort_columns(other.0, 0, &[other.3], false)),
        ] {
            let said = refused.unwrap_err().to_string();
            assert!(said.contains("is calculated from"), "{said}");
        }
        assert!(doc.project() == &before);
        doc.edit("sort", |p| p.sort_columns(other.0, 0, &[other.1, other.3], false)).unwrap();
        assert_eq!(doc.project().numeric(other.1).unwrap(), [1.0, 2.0, 3.0]);
    }

    /// T586: Mirror Sheet mirrors every column of a sheet into a new last sheet, which follows the
    /// source; Stop Mirroring keeps the values and ends the relationship.
    #[test]
    fn a_mirror_sheet_follows_every_column_of_its_source() {
        let (p, b, c) = src();
        let mut doc = crate::Document::new(p);
        let at = doc.edit("Mirror sheet", |p| p.mirror_sheet(b, 0)).unwrap();
        let project = doc.project();
        let book = project.workbook(b).unwrap();
        assert_eq!((at, book.sheets.len(), book.active_sheet), (1, 2, 1));
        assert_eq!(book.sheets[1].name, "Sheet1_Mirror");
        let ids: Vec<ColumnId> = book.sheets[1].columns.iter().map(|m| m.id).collect();
        assert_eq!(ids.len(), book.sheets[0].columns.len());
        for (m, s) in ids.iter().zip(&c) {
            assert_eq!(project.mirror_source(*m), Some(*s));
            assert_eq!(project.column(*m).unwrap().short_name, project.column(*s).unwrap().short_name);
        }
        assert_eq!(project.column_place(ids[1]).unwrap(), "[Book1]Sheet1_Mirror!B");
        // A second mirror of the same sheet gets the next free name.
        let again = doc.edit("Mirror sheet", |p| p.mirror_sheet(b, 0)).unwrap();
        assert_eq!(doc.project().workbook(b).unwrap().sheets[again].name, "Sheet1_Mirror2");
        assert_eq!(doc.project().mirrors_of(c[1]).len(), 2);
        // The source changes: the mirror follows.
        doc.edit("Edit", |p| -> Result<(), String> {
            p.column_mut(c[1]).unwrap().data = ColumnData::numeric(vec![5.0, 6.0, 7.0]);
            Ok(())
        })
        .unwrap();
        assert_eq!(doc.project().numeric(ids[1]).unwrap(), [5.0, 6.0, 7.0]);
        // Stop Mirroring keeps the values and no longer follows.
        assert!(doc.edit("Stop mirroring", |p| -> Result<bool, String> { Ok(p.stop_mirroring(ids[1])) }).unwrap());
        assert_eq!(doc.project().mirror_source(ids[1]), None);
        assert!(!doc.project().column(ids[1]).unwrap().is_locked());
        doc.edit("Edit", |p| -> Result<(), String> {
            p.column_mut(c[1]).unwrap().data = ColumnData::numeric(vec![9.0]);
            Ok(())
        })
        .unwrap();
        assert_eq!(doc.project().numeric(ids[1]).unwrap(), [5.0, 6.0, 7.0]);
        assert!(!doc.edit("Again", |p| -> Result<bool, String> { Ok(p.stop_mirroring(ids[1])) }).unwrap());
    }

    /// T615: a mirror sheet takes mirrors of columns added to its source, in the source's order;
    /// mirrors follow renames of their source sheet and column.
    #[test]
    fn a_mirror_sheet_takes_new_source_columns_and_follows_renames() {
        let (p, b, c) = src();
        let mut doc = crate::Document::new(p);
        let at = doc.edit("Mirror sheet", |p| p.mirror_sheet(b, 0)).unwrap();
        assert!(doc.project().workbook(b).unwrap().sheets[at].mirror_sheet);
        // A column inserted second in the source gets its mirror second in the mirror sheet.
        let new = doc
            .edit("Insert", |p| -> Result<ColumnId, String> {
                let id = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.5, 1.5])).unwrap();
                let s = &mut p.workbook_mut(b).unwrap().sheets[0];
                let col = s.columns.pop().unwrap();
                s.columns.insert(1, col);
                Ok(id)
            })
            .unwrap();
        let project = doc.project();
        let mirror = &project.workbook(b).unwrap().sheets[at];
        let sources: Vec<Option<ColumnId>> = mirror.columns.iter().map(|m| project.mirror_source(m.id)).collect();
        assert_eq!(sources, [Some(c[0]), Some(new), Some(c[1]), Some(c[2]), Some(c[3])]);
        assert_eq!(project.numeric(mirror.columns[1].id).unwrap(), [0.5, 1.5]);
        // Renaming the source sheet and a source column keeps every mirror following.
        let m = mirror.columns[2].id;
        doc.edit("Rename", |p| -> Result<(), String> {
            p.workbook_mut(b).unwrap().sheets[0].name = "Raw".into();
            p.column_mut(c[1]).unwrap().short_name = "Bee".into();
            Ok(())
        })
        .unwrap();
        assert_eq!(doc.project().column(m).unwrap().formula.as_deref(), Some("[\"Book1\"]\"Raw\"!col(Bee)"));
        assert_eq!(doc.project().mirror_source(m), Some(c[1]));
        doc.edit("Edit", |p| -> Result<(), String> {
            p.column_mut(c[1]).unwrap().data = ColumnData::numeric(vec![3.0]);
            Ok(())
        })
        .unwrap();
        assert_eq!(doc.project().numeric(m).unwrap(), [3.0]);
        // Nothing to do: no change, no undo step.
        let mut p = doc.project().clone();
        assert!(!p.sync_mirrors());
    }

    /// Mirrors made by Copy Columns to are not a mirror sheet: new source columns are not added.
    #[test]
    fn copy_columns_mirrors_do_not_take_new_columns() {
        let (p, b, c) = src();
        let mut doc = crate::Document::new(p);
        let (book, _) = doc
            .edit("Mirror", |p| p.mirror_columns_to(&[c[1]], CopyDestination::NewBook, CopyParts::default()))
            .unwrap();
        doc.edit("Add", |p| p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0]))).unwrap();
        assert_eq!(doc.project().workbook(book).unwrap().sheets[0].columns.len(), 1);
    }

    /// A sheet without columns has nothing to mirror.
    #[test]
    fn an_empty_sheet_cannot_be_mirrored() {
        let mut p = Project::new();
        let b = p.add_workbook("Book1");
        assert!(p.mirror_sheet(b, 0).unwrap_err().contains("no columns"));
        assert!(p.mirror_sheet(b, 5).is_err());
    }

    /// A text column's mirror shows the same text (a Text & Numeric column whose cells are text).
    #[test]
    fn a_text_column_mirror_keeps_the_text() {
        let (mut p, b, _) = src();
        let t = p.add_column(b, 0, Designation::Label, ColumnData::text(vec!["x".into(), "y".into()])).unwrap();
        let (_, ids) = p.mirror_columns_to(&[t], CopyDestination::NewBook, CopyParts::default()).unwrap();
        let m = p.column(ids[0]).unwrap();
        assert_eq!((m.cell_text(0), m.cell_text(1)), ("x".to_string(), "y".to_string()));
        assert_eq!(p.mirror_source(ids[0]), Some(t));
    }

    #[test]
    fn a_new_book_gets_the_columns_renamed_from_a_with_labels_but_no_formula() {
        let (mut p, _, c) = src();
        let (book, ids) = p.copy_columns_to(&[c[1], c[2]], CopyDestination::NewBook, CopyParts::default()).unwrap();
        assert_eq!(names(&p, book, 0), [("A".into(), Designation::Y), ("B".into(), Designation::YError)]);
        let first = p.column(ids[0]).unwrap();
        assert_eq!((first.long_name.as_str(), first.units.as_str()), ("Bee", "mA"));
        let second = p.column(ids[1]).unwrap();
        assert_eq!(second.formula, None, "Origin copies the values, not the formula");
        assert_eq!(p.numeric(ids[1]).unwrap(), [2.0, 4.0, 6.0, 8.0]);
    }

    #[test]
    fn into_a_column_the_copies_overwrite_rightward_and_add_columns() {
        let (mut p, _, c) = src();
        let dst = p.add_workbook("Dst");
        p.add_column(dst, 0, Designation::X, ColumnData::numeric(vec![100.0, 101.0, 102.0])).unwrap();
        p.add_column(dst, 0, Designation::Y, ColumnData::numeric(vec![200.0, 201.0, 202.0])).unwrap();
        let to_b = CopyDestination::Sheet { book: dst, sheet: 0, at: Some(1) };
        p.copy_columns_to(&[c[1], c[2]], to_b, CopyParts::default()).unwrap();
        // Origin: A 100..102, B 10..40 (Bee), C 2..8 (Y error).
        assert_eq!(
            names(&p, dst, 0),
            [("A".into(), Designation::X), ("B".into(), Designation::Y), ("C".into(), Designation::YError)]
        );
        let ws = &p.workbook(dst).unwrap().sheets[0];
        assert_eq!(ws.columns[1].numeric().unwrap(), [10.0, 20.0, 30.0, 40.0]);
        assert_eq!(ws.columns[1].long_name, "Bee");
        // <new>: after the last column, the next letter.
        let append = CopyDestination::Sheet { book: dst, sheet: 0, at: None };
        let (_, ids) = p.copy_columns_to(&[c[3]], append, CopyParts::default()).unwrap();
        assert_eq!(p.column(ids[0]).unwrap().short_name, "D");
        assert_eq!(p.numeric(ids[0]).unwrap(), [7.0, 8.0, 9.0]);
        // <new>!<new>: a new sheet.
        let (_, ids) = p.copy_columns_to(&[c[1]], CopyDestination::NewSheet(dst), CopyParts::default()).unwrap();
        let book = p.workbook(dst).unwrap();
        assert_eq!(book.sheets.len(), 2);
        assert_eq!(book.sheets[1].name, "Sheet2");
        assert_eq!(book.sheets[1].columns[0].id, ids[0]);
    }

    #[test]
    fn user_parameters_are_copied_by_name_and_others_are_kept() {
        // Measured 2026-12-02 (re-workspace/scratch/t89/c8, c9): source Temp = 25C into a column with
        // Other = dstu gives Other = dstu and Temp = 25C; into one with Temp = dstu gives Temp = 25C.
        let (mut p, _, c) = src();
        p.column_mut(c[1]).unwrap().params.insert("Temp".into(), "25C".into());
        let dst = p.add_workbook("Dst");
        let keep = p.add_column(dst, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        p.column_mut(keep).unwrap().params.insert("Other".into(), "dstu".into());
        let into = CopyDestination::Sheet { book: dst, sheet: 0, at: Some(0) };
        p.copy_columns_to(&[c[1]], into, CopyParts::default()).unwrap();
        let params = &p.column(keep).unwrap().params;
        assert_eq!(params.get("Other").map(String::as_str), Some("dstu"));
        assert_eq!(params.get("Temp").map(String::as_str), Some("25C"));
        p.column_mut(keep).unwrap().params.insert("Temp".into(), "mine".into());
        let off = CopyParts { params: false, ..CopyParts::default() };
        p.copy_columns_to(&[c[1]], into, off).unwrap();
        assert_eq!(p.column(keep).unwrap().params.get("Temp").map(String::as_str), Some("mine"), "unticked");
    }

    #[test]
    fn unticked_labels_are_left_as_they_were() {
        // Measured 2026-12-12 (re-workspace/scratch/t89-copycols/b3): each of Long Name, Units and Comments
        // unticked keeps the destination's own text; the other two are copied.
        let (mut p, _, c) = src();
        p.column_mut(c[1]).unwrap().comments = "note".into();
        let dst = p.add_workbook("Dst");
        let keep = p.add_column(dst, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        let reset = |p: &mut Project| {
            let col = p.column_mut(keep).unwrap();
            col.long_name = "DstLong".into();
            col.units = "V".into();
            col.comments = "own".into();
        };
        let into = CopyDestination::Sheet { book: dst, sheet: 0, at: Some(0) };
        let labels = |p: &Project| {
            let col = p.column(keep).unwrap();
            (col.long_name.clone(), col.units.clone(), col.comments.clone())
        };
        let t = |a: &str, b: &str, c: &str| (a.to_string(), b.to_string(), c.to_string());
        reset(&mut p);
        let parts = CopyParts { long_name: false, ..CopyParts::default() };
        p.copy_columns_to(&[c[1]], into, parts).unwrap();
        assert_eq!(labels(&p), t("DstLong", "mA", "note"));
        assert_eq!(p.column(keep).unwrap().numeric().unwrap(), [10.0, 20.0, 30.0, 40.0]);
        reset(&mut p);
        p.copy_columns_to(&[c[1]], into, CopyParts { units: false, ..CopyParts::default() }).unwrap();
        assert_eq!(labels(&p), t("Bee", "V", "note"));
        reset(&mut p);
        p.copy_columns_to(&[c[1]], into, CopyParts { comments: false, ..CopyParts::default() }).unwrap();
        assert_eq!(labels(&p), t("Bee", "mA", "own"));
    }

    #[test]
    fn unticked_data_empties_the_destination_column_but_copies_the_rest() {
        // Measured 2026-12-12 (b3, b4): data:=0 leaves the destination column empty (a new column too) with
        // the labels and format of the other boxes.
        let (mut p, _, c) = src();
        let dst = p.add_workbook("Dst");
        let keep = p.add_column(dst, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let parts = CopyParts { data: false, ..CopyParts::default() };
        p.copy_columns_to(&[c[1]], CopyDestination::Sheet { book: dst, sheet: 0, at: Some(0) }, parts).unwrap();
        let col = p.column(keep).unwrap();
        assert_eq!(col.long_name, "Bee");
        assert_eq!(col.data.len(), 0);
        let (_, ids) = p.copy_columns_to(&[c[1]], CopyDestination::NewSheet(dst), parts).unwrap();
        let new = p.column(ids[0]).unwrap();
        assert_eq!((new.data.len(), new.long_name.as_str()), (0, "Bee"));
    }

    #[test]
    fn copy_format_carries_designation_and_display_format_but_not_width() {
        // Measured 2026-12-12 (b3-b6): Copy Format on passes the designation (an X source gives an X copy) and
        // the display format (3 decimals) but not the width (15 stayed 8); off, a new column is Y with the
        // default display and an overwritten column keeps its own designation and display.
        let (mut p, _, c) = src();
        let source = c[1];
        {
            let col = p.column_mut(source).unwrap();
            col.designation = Designation::X;
            col.width = Some(15);
            col.format = NumberFormat::Decimal(3);
        }
        let dst = p.add_workbook("Dst");
        let keep = p.add_column(dst, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        p.column_mut(keep).unwrap().format = NumberFormat::Decimal(5);
        let into = CopyDestination::Sheet { book: dst, sheet: 0, at: Some(0) };
        let off = CopyParts { format: false, ..CopyParts::default() };
        p.copy_columns_to(&[source], into, off).unwrap();
        let kept = p.column(keep).unwrap();
        assert_eq!((kept.designation, kept.format), (Designation::Y, NumberFormat::Decimal(5)));
        let (_, ids) = p.copy_columns_to(&[source], CopyDestination::NewSheet(dst), off).unwrap();
        let fresh = p.column(ids[0]).unwrap();
        assert_eq!(fresh.designation, Designation::Y);
        assert_eq!(fresh.format, NumberFormat::General);
        p.copy_columns_to(&[source], into, CopyParts::default()).unwrap();
        let on = p.column(keep).unwrap();
        assert_eq!((on.designation, on.format, on.width), (Designation::X, NumberFormat::Decimal(3), None));
    }

    #[test]
    fn visible_column_copy_keeps_numeric_text_and_mixed_rows_aligned() {
        use std::collections::BTreeMap;

        let (mut p, book, c) = src();
        p.column_mut(c[2]).unwrap().data = ColumnData::text(vec!["first".into(), "hidden".into(), "third".into()]);
        p.column_mut(c[3]).unwrap().data =
            ColumnData::mixed(vec![7.0, 8.0, f64::NAN, 9.0], BTreeMap::from([(2, "label".into())]));
        p.set_row_filter(book, 0, "col(A) != 2").unwrap();
        let source = p.workbook(book).unwrap().clone();

        let (_, copied) = p.copy_columns_to(&c[1..], CopyDestination::NewBook, CopyParts::default()).unwrap();
        assert_eq!(p.numeric(copied[0]).unwrap(), [10.0, 30.0, 40.0]);
        assert_eq!(p.column(copied[1]).unwrap().text().unwrap(), ["first", "third"]);
        let mixed = &p.column(copied[2]).unwrap().data;
        assert_eq!(mixed.len(), 3);
        assert_eq!(mixed.text_cell(1), Some("label"));
        assert_eq!(p.numeric(copied[2]).unwrap()[2], 9.0);
        assert_eq!(p.workbook(book), Some(&source));

        let all = CopyParts { ignore_hidden_rows: false, ..CopyParts::default() };
        let (_, copied) = p.copy_columns_to(&[c[1]], CopyDestination::NewBook, all).unwrap();
        assert_eq!(p.numeric(copied[0]).unwrap(), [10.0, 20.0, 30.0, 40.0]);
        p.workbook_mut(book).unwrap().sheets[0].filter.as_mut().unwrap().enabled = false;
        let (_, copied) = p.copy_columns_to(&[c[1]], CopyDestination::NewBook, CopyParts::default()).unwrap();
        assert_eq!(p.numeric(copied[0]).unwrap(), [10.0, 20.0, 30.0, 40.0]);
    }

    #[test]
    fn column_copy_uses_each_source_filter_before_overwriting_any_column() {
        let (mut p, book, c) = src();
        let other = p.add_workbook("Other");
        let y = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![100.0, 200.0])).unwrap();
        p.set_row_filter(book, 0, "col(A) > 1").unwrap();
        p.set_row_filter(other, 0, "col(A) > 200").unwrap();
        let to_a = CopyDestination::Sheet { book, sheet: 0, at: Some(0) };
        p.copy_columns_to(&[c[1], c[0], y], to_a, CopyParts::default()).unwrap();
        assert_eq!(p.numeric(c[0]).unwrap(), [20.0, 30.0, 40.0]);
        assert_eq!(p.numeric(c[1]).unwrap(), [2.0, 3.0, 4.0]);
        assert!(p.numeric(c[2]).unwrap().is_empty());
        assert_eq!(p.numeric(y).unwrap(), [100.0, 200.0]);
    }

    /// T821: Copy Columns with Copy Data off empties the destination column (measured), so the links and formulas of
    /// its cells end.
    #[test]
    fn a_column_emptied_by_copy_columns_keeps_no_links_and_formulas() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut add = |v: &[f64]| p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
        let (a, c) = (add(&[1.0, 2.0]), add(&[0.0, 0.0]));
        let mut d = crate::Document::new(p);
        d.edit("set up", |p| {
            p.workbook_mut(b).unwrap().sheets[0].set_cell_link(c, 0, Some((a, 1)));
            p.set_cell_formula(c, 1, "A2*2")
        })
        .unwrap();
        assert_eq!(d.project().numeric(c).unwrap(), [2.0, 4.0]);
        let into = CopyDestination::Sheet { book: b, sheet: 0, at: Some(1) };
        let parts = CopyParts { data: false, ..CopyParts::default() };
        d.edit("Copy Columns", |p| p.copy_columns_to(&[a], into, parts)).unwrap();
        let s = &d.project().workbook(b).unwrap().sheets[0];
        assert!(s.cell_links.is_empty() && s.cell_formulas.is_empty() && s.columns[1].is_empty());
    }

    /// T821: a mirror that holds texts takes a source that is numbers now, also a shorter one.
    #[test]
    fn a_mirror_of_texts_follows_when_the_source_becomes_numbers() {
        for numbers in [vec![5.0], vec![5.0, 6.0, 7.0, 8.0]] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let texts = ColumnData::text(vec!["abc".into(), "def".into(), "ghi".into()]);
            let t = p.add_column(b, 0, Designation::Y, texts).unwrap();
            let at = p.mirror_sheet(b, 0).unwrap();
            // As it is after opening a project file.
            p.refill_mirrors();
            let m = p.workbook(b).unwrap().sheets[at].columns[0].id;
            assert_eq!(p.column(m).unwrap().storage(), crate::column::Storage::Text);
            let mut d = crate::Document::new(p);
            d.apply("copy over it", |p| p.column_mut(t).unwrap().data = ColumnData::numeric(numbers.clone()));
            let m = d.project().column(m).unwrap();
            assert_eq!((m.numeric().unwrap(), m.formula_state), (&numbers[..], crate::column::FormulaState::Current));
        }
    }
}

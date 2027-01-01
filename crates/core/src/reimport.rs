//! File > Import > Re-Import Directly and Re-Import... (T98): the data of a workbook read again from its
//! source file, as Origin's `reimport`. Measured (`docs/spec/workbook-model.md`, 13l):
//!
//! - The values are replaced by the file's and the graphs of the book follow.
//! - A text file fills the columns it filled before, in order: a column the file now has in addition is not
//!   added, and columns the user added beyond them are left as they are. One the file no longer has is emptied
//!   and loses its long name; its units and comments stay. Columns the user deleted are made up at the end;
//!   the made-up ones do not count as the import's own when it decides whether to refuse.
//! - An Excel file writes all its columns, adding those the sheet does not have; what a narrower file lost is
//!   emptied, and is the user's from then on. Each sheet of the import takes the k-th sheet read, wherever the
//!   user moved it, and its name; one the file no longer has is emptied, and so are those after it; new sheets
//!   of the file are not added. Other importers with several sheets (HDF5, TDMS ...) pair by name when the names no
//!   longer match in order, each fresh sheet going to one entry (T665; Argos's choice, not measured). An HDF5 dataset takes only the sheet
//!   of its own name: one the file lost is emptied. Datasets of one name in several groups are numbered in the
//!   order of the file (x, x2), so losing the first moves the next into its sheet; the column comment has the path.
//! - Labels the file does not give stay, and so does a column's formula. A text file is not read over a
//!   column that recalculates.
//! - Nothing is read when a sheet of the import was deleted, when a column of the user's stands first in the
//!   first sheet (in a later one it is stepped over), or among the file's columns after one of them was deleted.
//!
//! Argos's rule for what was not measured: the links and formulas of the cells that the file fills end, for the
//! file's values stay; those of other cells (a total under the file's column, a column of the user's own beside it)
//! stay with their values (T821).

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::cell_links::{Value, read, write};
use crate::column::{Column, ColumnData, Designation};
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::worksheet::{ImportSource, ImportedSheet, Workbook, Worksheet, netcdf_root_is_first};

/// What a re-import changed, for the status line.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReimportReport {
    pub columns: usize,
    pub rows: usize,
    /// Columns of the file beyond those it filled before, which are not added (text files).
    pub ignored: usize,
    /// Columns of the book the file no longer has, now empty.
    pub emptied: usize,
    /// Columns added: those an Excel file grew by, and deleted ones made up again.
    pub added: usize,
    /// Sheets of the book the Excel file no longer has, now empty.
    pub missing_sheets: Vec<String>,
    /// Sheets of the book left unticked in the Re-Import window, which keep their data.
    pub kept_sheets: Vec<String>,
    /// Sheets of the file that were read but have no sheet of the import to go into.
    pub ignored_sheets: Vec<String>,
    /// Cell links and cell formulas that ended because the file filled their cells.
    pub ended: usize,
}

/// Why a book is filled from its file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Reason {
    /// Re-Import of the whole file.
    Whole,
    /// Re-Import of the sheets the user ticked.
    Picked,
    /// The project is opened, and the book keeps its data out of the project file.
    Opening,
}

/// The book sheet that holds sheet `k` of the import: the one whose columns say so, wherever the user moved it.
/// A sheet the file never gave a column is found by its place.
fn sheet_of_import(sheets: &[Worksheet], k: usize, entry: &ImportedSheet) -> Option<usize> {
    let first_mark = |s: &Worksheet| s.columns.iter().find_map(|c| c.imported_sheet);
    sheets
        .iter()
        .position(|s| first_mark(s) == Some(k))
        .or_else(|| (entry.columns == 0 && sheets.get(k).is_some_and(|s| first_mark(s).is_none())).then_some(k))
}

impl Worksheet {
    /// Ends the links and formulas of the cells of a column that a file fills, the first `rows`, and gives the
    /// values of its other linked cells and formula cells, which stay. `ended` counts.
    fn end_where_filled(&mut self, column: ColumnId, rows: usize, ended: &mut usize) -> Vec<(usize, Value)> {
        let before = self.cell_links.len() + self.cell_formulas.len();
        self.cell_links.retain(|l| l.column != column || l.row >= rows);
        self.cell_formulas.retain(|f| f.column != column || f.row >= rows);
        *ended += before - self.cell_links.len() - self.cell_formulas.len();
        let links = self.cell_links.iter().filter(|l| l.column == column).map(|l| l.row);
        let kept = links.chain(self.cell_formulas.iter().filter(|f| f.column == column).map(|f| f.row));
        self.column(column).map(|c| kept.map(|row| (row, read(c, row))).collect()).unwrap_or_default()
    }

    /// The columns stop being ones Re-Import fills: a copy of a sheet, or a sheet from another book, is the
    /// user's (T98).
    pub(crate) fn forget_import(&mut self) {
        for c in &mut self.columns {
            c.imported_sheet = None;
            c.made_up = false;
        }
    }
}

/// A column the import itself filled: not one of the user's, nor one a re-import made up.
fn is_own(c: &Column) -> bool {
    c.imported_sheet.is_some() && !c.made_up
}

/// The column a sheet's data starts at. In a sheet of an Excel file other than the first of the import,
/// Origin steps over the columns of the user's that stand first; elsewhere the data starts at the first column.
fn start(columns: &[Column], steps_over: bool) -> usize {
    if steps_over { columns.iter().position(is_own).unwrap_or(0) } else { 0 }
}

/// The file's cell formats of the `width` columns from `from`, read again (Import Cell Formats, T826): the ones
/// read before are replaced and go below the user's own, which stay on top. Row heights the sheet has are kept
/// and the file's fill the other rows.
fn refresh_formats(sheet: &mut Worksheet, fresh: &Worksheet, from: usize, width: usize) {
    let filled: HashSet<ColumnId> = sheet.columns.iter().skip(from).take(width).map(|c| c.id).collect();
    if sheet.cell_formats.iter().any(|r| r.imported) {
        let formats = std::sync::Arc::make_mut(&mut sheet.cell_formats);
        for range in formats.iter_mut().filter(|r| r.imported) {
            range.target.retain_columns(|c| !filled.contains(&c));
        }
        formats.retain(|r| !r.target.columns().is_empty());
    }
    let places: HashMap<ColumnId, ColumnId> =
        fresh.columns.iter().zip(sheet.columns.iter().skip(from)).map(|(f, mine)| (f.id, mine.id)).collect();
    let mut file = Worksheet::new("");
    file.cell_formats.clone_from(&fresh.cell_formats);
    file.remap_format_columns(&|c| places.get(&c).copied());
    if !file.cell_formats.is_empty() {
        std::sync::Arc::make_mut(&mut file.cell_formats).extend(sheet.cell_formats.iter().cloned());
        sheet.cell_formats = file.cell_formats;
    }
    if !fresh.row_sizes.is_empty() {
        let mut sizes = fresh.row_sizes.clone();
        sizes.overlay(&sheet.row_sizes, 0);
        sheet.row_sizes = sizes;
    }
}

/// Which sheet of `fresh` goes into each sheet of the import. Read again as a whole, they go in order, as long as
/// the names say they are the same sheets in the same order: a sheet the file gained or lost would otherwise shift
/// every later sheet onto the wrong entry (T665). Otherwise, and with sheets picked by the user, they go by name,
/// then the rest into the entries left over.
fn pair_sheets(imported: &[ImportedSheet], fresh: &[Worksheet], picked: bool) -> Vec<Option<usize>> {
    let in_order = imported.iter().filter(|e| !e.skipped).zip(fresh).all(|(e, s)| e.name.eq_ignore_ascii_case(&s.name));
    if !picked && in_order {
        let mut next = 0..fresh.len();
        return imported.iter().map(|e| if e.skipped { None } else { next.next() }).collect();
    }
    // A fresh sheet goes to one entry only: names may repeat (a TDMS file cuts its group names to 31 characters).
    let mut taken = vec![false; fresh.len()];
    let mut pairs: Vec<Option<usize>> = imported
        .iter()
        .map(|e| {
            if !picked && e.skipped {
                return None;
            }
            let n = fresh.iter().enumerate().position(|(n, s)| !taken[n] && s.name.eq_ignore_ascii_case(&e.name))?;
            taken[n] = true;
            Some(n)
        })
        .collect();
    let mut left: Vec<usize> = (0..fresh.len()).filter(|n| !pairs.contains(&Some(*n))).collect();
    left.reverse();
    for (pair, _) in pairs.iter_mut().zip(imported).filter(|(p, e)| p.is_none() && (picked || !e.skipped)) {
        *pair = left.pop();
    }
    pairs
}

/// [`pair_sheets`] for a book of this importer. The sheets of an HDF5 file are named after its datasets, so a sheet of
/// another name is other data: a lost dataset stays without one, and is reported (T665).
fn pair_for(importer: &str, imported: &[ImportedSheet], fresh: &[Worksheet], picked: bool) -> Vec<Option<usize>> {
    // A NetCDF-4 book of more than one sheet read (T666); a book of one sheet is read as before.
    if importer == "netcdf" && imported.iter().filter(|e| !e.skipped).count() > 1 {
        return pair_netcdf(imported, fresh, picked);
    }
    let mut pairs = pair_sheets(imported, fresh, picked);
    if importer == "hdf5" {
        for (pair, entry) in pairs.iter_mut().zip(imported) {
            *pair = pair.filter(|&n| fresh[n].name.eq_ignore_ascii_case(&entry.name));
        }
    }
    pairs
}

/// The pairs of a NetCDF-4 book read again (T666). Its root sheet is named after one of its variables, which the file
/// may have changed, so it goes with the fresh root sheet whatever its name. A group's sheet is named after its path,
/// so it goes only with a group sheet of the same name; a group sheet is never given a leftover one.
fn pair_netcdf(imported: &[ImportedSheet], fresh: &[Worksheet], picked: bool) -> Vec<Option<usize>> {
    let mut fresh_root = netcdf_root_is_first(fresh).then_some(0);
    let mut taken: Vec<bool> = (0..fresh.len()).map(|n| Some(n) == fresh_root).collect();
    imported
        .iter()
        .map(|e| {
            if e.skipped && !picked {
                return None;
            }
            if e.root {
                // To one entry only.
                return fresh_root.take();
            }
            let n = (0..fresh.len()).find(|&n| !taken[n] && fresh[n].name.eq_ignore_ascii_case(&e.name))?;
            taken[n] = true;
            Some(n)
        })
        .collect()
}

impl ImportSource {
    /// The columns to leave out of `fresh`, the whole file read again, by the place of their sheet in it. They are
    /// saved by the place among the sheets of the last import, and the file may have gained or lost sheets since
    /// (T665). What a lost sheet left out is not among them. An Excel file is read again as the sheets of the last
    /// import, so its places are the same.
    pub fn exclusions_for(&self, fresh: &[Worksheet]) -> BTreeMap<usize, Vec<usize>> {
        if self.importer == "excel" || self.imported.is_empty() {
            return self.excluded_columns.clone();
        }
        let pairs = pair_for(&self.importer, &self.imported, fresh, false);
        let read = self.imported.iter().zip(pairs).filter(|(e, _)| !e.skipped);
        read.enumerate()
            .filter_map(|(place, (_, pair))| Some((pair?, self.excluded_columns.get(&place)?.clone())))
            .collect()
    }
}

impl Project {
    /// Why `book`'s file cannot be read into it again, as Origin refuses it (`reimport` returns False): a sheet
    /// of the import was deleted; a column of the user's stands first in the first sheet, or where the file's
    /// data goes while a column of the import is deleted; or a column a text file filled recalculates its
    /// formula (with Recalculate None it goes on and keeps the formula).
    pub fn check_reimport(&self, book: WindowId) -> Result<(), ProjectError> {
        let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let Some(source) = &b.source else { return Ok(()) };
        let excel = source.importer == "excel";
        let locked = |columns: &[Column]| match columns.iter().find(|c| c.is_locked()) {
            Some(c) if !excel => Err(ProjectError::ReimportFormula(c.short_name.clone())),
            _ => Ok(()),
        };
        // Saved before the columns were noted: every column is taken as the file's.
        if source.imported.is_empty() {
            return b.sheets.iter().try_for_each(|s| locked(&s.columns));
        }
        let first = source.imported.iter().position(|e| !e.skipped);
        for (k, entry) in source.imported.iter().enumerate().filter(|(_, e)| !e.skipped) {
            let Some(at) = sheet_of_import(&b.sheets, k, entry) else {
                return Err(ProjectError::ReimportSheetDeleted(entry.name.clone()));
            };
            let columns = &b.sheets[at].columns;
            if entry.columns == 0 {
                continue;
            }
            let steps_over = excel && Some(k) != first;
            let from = start(columns, steps_over);
            let filled = &columns[from..(from + entry.columns).min(columns.len())];
            // Origin writes over a user's column inserted among the file's, but not over one that stands first
            // in the first sheet, or one that was there when a column of the import was deleted. Argos cannot
            // tell whether it was added before or after, and refuses both.
            let own = columns.iter().filter(|c| is_own(c)).count();
            let deleted = own < entry.registered.unwrap_or(entry.columns);
            let users_first = !steps_over && !columns.first().is_some_and(is_own);
            if users_first || (deleted && !filled.iter().all(is_own)) {
                return Err(ProjectError::ReimportColumnsChanged(b.sheets[at].name.clone()));
            }
            locked(filled)?;
        }
        Ok(())
    }

    /// Replaces the data of `book` with that of `fresh` (the same file read again), sheet by sheet and
    /// column by column, keeping the book's columns, their ids (so plots keep their data) and the labels
    /// the file does not give. A `fresh` with a source also becomes the book's source. Callers that must
    /// refuse as Origin does ask [`Project::check_reimport`] first. This is the user's Re-Import; see
    /// [`Project::fill_book_data`] for opening a project.
    pub fn replace_book_data(&mut self, book: WindowId, fresh: &Workbook) -> Result<ReimportReport, ProjectError> {
        self.replace(book, fresh, Reason::Whole)
    }

    /// [`Project::replace_book_data`] with the sheets the user ticked in the Re-Import window: a sheet of the
    /// book left unticked keeps its data.
    pub fn replace_book_sheets(&mut self, book: WindowId, fresh: &Workbook) -> Result<ReimportReport, ProjectError> {
        self.replace(book, fresh, Reason::Picked)
    }

    /// Fills `book`, which the project file keeps without its data (T534), from `fresh`, its source file read again
    /// on opening the project. The user has changed nothing, so the links, formulas and masks of its cells stay.
    /// [`Project::settle_read_books`] works out what is calculated.
    pub fn fill_book_data(&mut self, book: WindowId, fresh: &Workbook) -> Result<ReimportReport, ProjectError> {
        self.replace(book, fresh, Reason::Opening)
    }

    fn replace(&mut self, book: WindowId, fresh: &Workbook, reason: Reason) -> Result<ReimportReport, ProjectError> {
        let picked = reason == Reason::Picked;
        let source = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?.source.clone();
        let importer = source.as_ref().map(|s| s.importer.clone()).unwrap_or_default();
        let excel = importer == "excel";
        let edf = importer == "edf";
        let jcamp = importer == "jcamp";
        let excluded = source.as_ref().map(|s| s.excluded_columns.clone()).unwrap_or_default();
        let (mut imported, old_layout) = source.map(|s| (s.imported, s.layout)).unwrap_or_default();
        let legacy = imported.is_empty();
        // An id for each column that may be added.
        let spare: usize = if excel {
            fresh.sheets.iter().map(|s| s.columns.len()).sum()
        } else {
            imported.iter().map(|e| e.columns).sum()
        };
        let mut spare: Vec<ColumnId> = (0..spare).map(|_| ColumnId(self.fresh_id())).collect();

        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        if legacy {
            let root_first = importer == "netcdf" && netcdf_root_is_first(&b.sheets);
            imported = b
                .sheets
                .iter()
                .enumerate()
                .map(|(k, s)| {
                    let name = s.name.clone();
                    let root = root_first && k == 0;
                    ImportedSheet { name, columns: s.columns.len(), skipped: false, registered: None, root }
                })
                .collect();
        }
        let pairs = pair_for(&importer, &imported, &fresh.sheets, picked && excel);
        let places: Vec<Option<usize>> = imported
            .iter()
            .enumerate()
            .map(|(k, e)| if legacy { Some(k) } else { sheet_of_import(&b.sheets, k, e) })
            .collect();
        // An EDF book has Time columns before its data when its recording has gaps, one for each change of the
        // sampling rate, and none when it has not; a recording of only annotations gives only their sheet. A file
        // laid out otherwise would fill the book's columns by position with the wrong data, so it is refused first.
        // Compared is what the importer made: the user may have changed the designations since, and the unticked
        // columns are saved as places in the importer's sheets.
        // A JCAMP-DX book records a letter (X or Y) for each column the import made and marks the pages it skipped:
        // its NTUPLES pages decide the columns, and their X values can change with the data. A book saved before that
        // was recorded is read as before.
        // An SPSS book has one column for each variable, however long its strings are (T659). One without a `layout` was
        // saved when each very long string was several columns, its segments: a file whose strings are joined would
        // fill those by position with the wrong data, so it is refused.
        if importer == "spss" && old_layout.is_empty() {
            let joined = fresh.source.as_ref().is_some_and(|s| s.layout.iter().any(|l| l == "joined"));
            if joined {
                let name = b.sheets.first().map_or_else(String::new, |s| s.name.clone());
                return Err(ProjectError::ReimportLongStrings(name));
            }
        }
        if (edf || jcamp) && !legacy {
            let new_layout = fresh.source.as_ref().map_or(&[][..], |s| &s.layout);
            for k in (0..imported.len()).filter(|k| !imported[*k].skipped) {
                let (Some(n), Some(at)) = (pairs[k], places[k]) else { continue };
                let (old, new) = (old_layout.get(k), new_layout.get(n));
                if edf && !same_layout(old, new) {
                    return Err(ProjectError::ReimportGapsChanged(b.sheets[at].name.clone()));
                }
                if jcamp && !same_columns(old, new) {
                    return Err(ProjectError::ReimportLayoutChanged(b.sheets[at].name.clone()));
                }
            }
        }
        let mut report = ReimportReport::default();
        let mut now = imported.clone();
        // The fresh sheets read into the book, in the order of the import.
        let mut used = Vec::new();
        // For each sheet of the import that was read or lost, the fresh sheet it was read from.
        let mut keys = Vec::new();
        let first = imported.iter().position(|e| !e.skipped);
        for (k, was) in imported.iter().enumerate() {
            let new = pairs[k].map(|n| &fresh.sheets[n]);
            let Some(at) = places[k] else {
                if !was.skipped {
                    keys.push(pairs[k]);
                }
                continue;
            };
            if new.is_none() {
                // Saved before the sheets were noted: one the file lacks is left alone.
                if legacy {
                    continue;
                }
                if picked || was.skipped {
                    report.kept_sheets.push(b.sheets[at].name.clone());
                    now[k].skipped = true;
                    continue;
                }
                report.missing_sheets.push(b.sheets[at].name.clone());
            }
            used.extend(pairs[k]);
            keys.push(pairs[k]);
            let new_len = new.map_or(0, |s| s.columns.len());
            // An Excel sheet's data takes all the file's columns; a text file's those it filled before.
            let width = if excel { was.columns.max(new_len) } else { was.columns };
            let from = start(&b.sheets[at].columns, excel && !legacy && Some(k) != first);
            for j in 0..width {
                let src = new.and_then(|s| s.columns.get(j));
                let sheet = &mut b.sheets[at];
                if from + j >= sheet.columns.len() {
                    // Past the end of an Excel file there is nothing to make up; a text book gets its
                    // deleted columns again, empty when the file lost them too.
                    if excel && src.is_none() {
                        break;
                    }
                    let Some(id) = spare.pop() else { break };
                    let name = sheet.next_short_name();
                    let designation = src.map_or(Designation::Y, |c| c.designation);
                    let mut column = Column::new(id, name, designation, ColumnData::numeric(Vec::new()));
                    column.made_up = !excel;
                    sheet.columns.push(column);
                    report.added += 1;
                }
                let kept = if reason == Reason::Opening {
                    Vec::new()
                } else {
                    let rows = src.map_or(0, |c| c.data.len());
                    sheet.end_where_filled(sheet.columns[from + j].id, rows, &mut report.ended)
                };
                let col = &mut sheet.columns[from + j];
                if reason != Reason::Opening {
                    col.mask.clear();
                }
                // A width the book has is kept; the file's fills in for a column without one.
                col.width = col.width.or(src.and_then(|s| s.width));
                match src {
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
                        // A text file's header sets the long names, also to nothing.
                        if !excel && !legacy {
                            col.long_name.clear();
                        }
                        report.emptied += 1;
                    }
                }
                // Nothing takes these cells for written over.
                kept.iter().for_each(|(row, value)| _ = write(col, *row, value));
                // A lost sheet's columns stay as they were.
                if new.is_some() {
                    col.imported_sheet = Some(k);
                }
            }
            if let Some(new) = new {
                refresh_formats(&mut b.sheets[at], new, from, width);
            }
            if new.is_some() {
                // What was not written is the user's from now on, also what a narrower Excel file emptied. An
                // emptied sheet keeps one mark, by which it is found again.
                let end = from + if excel { new_len.max(1) } else { width };
                for (i, col) in b.sheets[at].columns.iter_mut().enumerate() {
                    if i < from || i >= end {
                        col.imported_sheet = None;
                        col.made_up = false;
                    }
                }
                now[k].registered = Some(b.sheets[at].columns.iter().filter(|c| is_own(c)).count());
            }
            report.ignored += new_len.saturating_sub(width);
            now[k].skipped = false;
            // Origin goes on emptying a narrower Excel file's columns only once; a lost sheet and a text file
            // keep their count.
            if excel && new.is_some() {
                now[k].columns = new_len;
            }
            // An Excel sheet takes the file's name; one the file lost keeps it, to be found again.
            if excel && let Some(new) = new {
                now[k].name.clone_from(&new.name);
                let free = std::iter::once(new.name.clone())
                    .chain((1..).map(|n| format!("{}{n}", new.name)))
                    .find(|n| !b.sheets.iter().enumerate().any(|(i, s)| i != at && s.name.eq_ignore_ascii_case(n)))
                    .expect("the name sequence is unbounded");
                // As Origin: a name a later sheet still has gets a number (swapped names give One1).
                b.sheets[at].name = free;
            }
        }
        if !legacy {
            let unread = fresh.sheets.iter().enumerate().filter(|(n, _)| !used.contains(n));
            report.ignored_sheets = unread.map(|(_, s)| s.name.clone()).collect();
        }
        if let Some(source) = b.source.as_mut() {
            if let Some(fresh) = &fresh.source {
                source.clone_from(fresh);
                renumber_exclusions(source, &excluded, &keys);
                // By the sheets of the import too; a lost sheet keeps its own, for when the file has it again.
                if edf || jcamp {
                    source.layout = (0..imported.len())
                        .map(|k| pairs[k].map_or(old_layout.get(k), |n| fresh.layout.get(n)))
                        .map(|sheet| sheet.cloned().unwrap_or_default())
                        .collect();
                }
                // The columns are still those of the first import. What a longer file has beyond them was not read,
                // so it is not recorded: the file may lose it again.
                if jcamp {
                    for (k, layout) in source.layout.iter_mut().enumerate() {
                        match old_layout.get(k).filter(|old| !old.is_empty()) {
                            Some(old) => layout.clone_from(old),
                            None => {
                                let unticked = pairs[k].and_then(|n| fresh.excluded_columns.get(&n));
                                let unticked = unticked.map_or(&[][..], Vec::as_slice);
                                layout.truncate(end_of_columns(layout, imported[k].columns, unticked));
                            }
                        }
                    }
                }
            }
            source.imported = now;
        }
        Ok(report)
    }
}

/// Whether a sheet of an EDF book and the file's (see [`ImportSource::layout`]) have the same kind of column in
/// each place both have. A book's sheet without a layout was saved before it was recorded and holds signals; a
/// file's without one is not an EDF file.
fn same_layout(old: Option<&String>, new: Option<&String>) -> bool {
    let Some(new) = new else { return false };
    match old.filter(|old| !old.is_empty()) {
        Some(old) => old.chars().zip(new.chars()).all(|(old, new)| old == new),
        None => new.chars().all(|c| c == 'S'),
    }
}

/// Whether the file of a JCAMP-DX book has all the columns of the book's sheet in the same places (see
/// [`ImportSource::layout`]); it may have more after them. One with fewer is another file too: a page taken out of the
/// middle moves those after it. The marks after the book's last column move none of its columns and are not compared.
/// A book's sheet without a layout was saved before it was recorded, and is read as before.
fn same_columns(old: Option<&String>, new: Option<&String>) -> bool {
    let old = old.map_or("", |old| old.trim_end_matches(['|', '-']));
    new.is_some_and(|new| new.starts_with(old))
}

/// Where the first `columns` columns that a book kept of a JCAMP-DX `layout` end. The layout has a letter for every
/// column the import made, also for the `unticked` ones, which the book does not have.
fn end_of_columns(layout: &str, columns: usize, unticked: &[usize]) -> usize {
    let Some(last) = columns.checked_sub(1) else { return 0 };
    let made = layout.match_indices(['X', 'Y']).enumerate();
    let mut kept = made.filter(|(place, _)| !unticked.contains(place));
    kept.nth(last).map_or(layout.len(), |(_, (at, _))| at + 1)
}

/// The excluded columns are kept by the place of their sheet among those of the import. The source just read has them
/// by the place in the file (`keys`). A lost sheet keeps those of `before`, for when the file has it again.
fn renumber_exclusions(source: &mut ImportSource, before: &BTreeMap<usize, Vec<usize>>, keys: &[Option<usize>]) {
    let mut kept = BTreeMap::new();
    for (place, n) in keys.iter().enumerate() {
        let columns = match n {
            Some(n) => source.excluded_columns.get(n),
            None => before.get(&place),
        };
        if let Some(columns) = columns {
            kept.insert(place, columns.clone());
        }
    }
    source.excluded_columns = kept;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::RecalcMode;
    use crate::template::Template;

    #[test]
    fn the_columns_of_a_jcamp_book_are_compared_up_to_its_last_one() {
        let same = |old: &str, new: &str| same_columns(Some(&old.to_string()), Some(&new.to_string()));
        for (old, new) in [("XY|-", "XY|XY"), ("XY|-", "XY"), ("|XY-", "|XYXY"), ("|XY-", "|XY"), ("XY", "XY|-")] {
            assert!(same(old, new), "{old} then {new}");
        }
        for (old, new) in [("|-XY", "|XYXY"), ("|XY-XY", "|XYXY"), ("XY|XY", "XY|-"), ("XY|XY", "XYXY"), ("XY|-", "XX")]
        {
            assert!(!same(old, new), "{old} then {new}");
        }
        assert!(same_columns(None, Some(&"XY".to_string())), "saved before it was recorded");
        assert!(!same_columns(Some(&"XY".to_string()), None));
    }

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
        file.source = Some(ImportSource::new("f", importer));
        p.adopt_workbook(file)
    }

    fn three(at: f64) -> Workbook {
        file(&[("p", vec![at]), ("q", vec![at + 1.0]), ("r", vec![at + 2.0])])
    }

    /// Short name, long name and first value of each column of a sheet.
    fn columns(p: &Project, book: WindowId, sheet: usize) -> Vec<(String, String, Option<f64>)> {
        let first = |c: &Column| c.numeric().and_then(|v| v.first().copied());
        p.workbook(book).unwrap().sheets[sheet]
            .columns
            .iter()
            .map(|c| (c.short_name.clone(), c.long_name.clone(), first(c)))
            .collect()
    }

    fn row(name: &str, long: &str, v: impl Into<Option<f64>>) -> (String, String, Option<f64>) {
        (name.into(), long.into(), v.into())
    }

    fn delete(p: &mut Project, book: WindowId, sheet: usize, column: usize) {
        p.workbook_mut(book).unwrap().sheets[sheet].columns.remove(column);
    }

    /// Adds a column of the user's to the first sheet, holding 901, and moves it to `at`.
    fn add_at(p: &mut Project, book: WindowId, at: usize) {
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![901.0])).unwrap();
        let s = &mut p.workbook_mut(book).unwrap().sheets[0];
        let c = s.columns.pop().unwrap();
        s.columns.insert(at, c);
    }

    #[test]
    fn deleted_columns_of_a_text_file_are_made_up_at_the_end_as_in_origin() {
        // Origin: p,q,r imported, `delete col(2)`, re-imported: A=p, C=q and a new B holding r.
        let mut p = Project::new();
        let book = import(&mut p, three(1.0), "ascii");
        delete(&mut p, book, 0, 1);
        assert!(p.check_reimport(book).is_ok());
        let r = p.replace_book_data(book, &three(11.0)).unwrap();
        assert_eq!((r.columns, r.added, r.emptied), (3, 1, 0));
        assert_eq!(columns(&p, book, 0), [row("A", "p", 11.0), row("C", "q", 12.0), row("B", "r", 13.0)]);
        // The last column deleted, and a file that has lost it too: the column is back, empty.
        delete(&mut p, book, 0, 2);
        let two = file(&[("p", vec![21.0]), ("q", vec![22.0])]);
        let r = p.replace_book_data(book, &two).unwrap();
        assert_eq!((r.columns, r.added, r.emptied), (2, 1, 1));
        assert_eq!(columns(&p, book, 0), [row("A", "p", 21.0), row("C", "q", 22.0), row("B", "", None)]);
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns[2].designation, Designation::Y);
        // The first column deleted: the names are the free ones.
        delete(&mut p, book, 0, 0);
        p.replace_book_data(book, &three(31.0)).unwrap();
        assert_eq!(columns(&p, book, 0), [row("C", "p", 31.0), row("B", "q", 32.0), row("A", "r", 33.0)]);
    }

    #[test]
    fn a_users_column_among_the_files_refuses_the_re_import_or_is_written_as_in_origin() {
        let fresh = |delete_one: Option<usize>, add: Option<usize>| {
            let mut p = Project::new();
            let book = import(&mut p, three(1.0), "ascii");
            if let Some(k) = delete_one {
                delete(&mut p, book, 0, k);
            }
            if let Some(at) = add {
                add_at(&mut p, book, at);
            }
            (p.check_reimport(book).is_ok(), p, book)
        };
        // Nothing deleted: a column added after the file's stays; one inserted between them is written over.
        assert!(fresh(None, Some(3)).0);
        let (ok, mut p, book) = fresh(None, Some(1));
        assert!(ok);
        p.replace_book_data(book, &three(11.0)).unwrap();
        let values: Vec<Option<f64>> = columns(&p, book, 0).iter().map(|c| c.2).collect();
        assert_eq!(values, [Some(11.0), Some(12.0), Some(13.0), Some(3.0)], "the fourth keeps r's old value");
        // First in the sheet: refused.
        assert!(!fresh(None, Some(0)).0);
        // A deleted column of the file's and the user's column among the first three: refused.
        for k in 0..3 {
            assert!(!fresh(Some(k), Some(2)).0, "column {k} deleted");
        }
        // Every column of the file deleted.
        let (_, mut p, book) = fresh(None, None);
        for _ in 0..3 {
            delete(&mut p, book, 0, 0);
        }
        assert!(matches!(
            p.check_reimport(book),
            Err(ProjectError::ReimportColumnsChanged(_)) | Err(ProjectError::ReimportSheetDeleted(_))
        ));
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
        let fewer = file(&[("x", vec![5.0]), ("y", vec![6.0]), ("z", vec![8.0])]);
        let r = p.replace_book_data(book, &fewer).unwrap();
        assert_eq!((r.columns, r.emptied, r.ignored), (3, 1, 0));
        let c = p.column(d).unwrap();
        assert!(c.data.is_empty());
        assert_eq!((c.long_name.as_str(), c.units.as_str(), c.comments.as_str()), ("", "du", "dc"));
        assert_eq!(p.column(added).unwrap().numeric().unwrap(), [7.0], "the user's column stays");
        // A text file's columns stay the file's: typed values in one it lost are emptied again (Origin).
        p.column_mut(d).unwrap().data = ColumnData::numeric(vec![9.0]);
        p.replace_book_data(book, &fewer).unwrap();
        assert!(p.column(d).unwrap().data.is_empty());
    }

    #[test]
    fn a_source_saved_before_the_columns_were_noted_keeps_the_long_names() {
        let mut p = Project::new();
        let book = import(&mut p, three(1.0), "ascii");
        p.workbook_mut(book).unwrap().source.as_mut().unwrap().imported.clear();
        let added = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![7.0])).unwrap();
        p.column_mut(added).unwrap().long_name = "mine".into();
        assert!(p.check_reimport(book).is_ok());
        p.replace_book_data(book, &three(11.0)).unwrap();
        assert!(p.column(added).unwrap().data.is_empty());
        assert_eq!(p.column(added).unwrap().long_name, "mine");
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

    /// A NetCDF-4 file's sheets: each is (name, columns as (long name, first value)). The root's variables are named
    /// plainly, a group's with its path ("/a/x").
    fn netcdf(sheets: &[(&str, &[(&str, f64)])]) -> Workbook {
        let mut b = file(&[]);
        b.sheets = sheets
            .iter()
            .map(|(name, cols)| {
                let mut s = file(&cols.iter().map(|&(_, v)| ("", vec![v])).collect::<Vec<_>>()).sheets.remove(0);
                s.name = (*name).into();
                for (c, &(long, _)) in s.columns.iter_mut().zip(cols.iter()) {
                    c.long_name = long.into();
                }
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

    fn sheet(name: &str, v: &[impl Into<Option<f64>> + Copy]) -> (String, Vec<Option<f64>>) {
        (name.into(), v.iter().map(|&v| v.into()).collect())
    }

    #[test]
    fn an_excel_file_adds_columns_fills_sheets_in_order_and_empties_lost_ones() {
        let mut p = Project::new();
        let first = excel(&[("One", &[1.0, 2.0]), ("Two", &[3.0, 4.0])]);
        let book = import(&mut p, first, "excel");
        // Wider and renamed by the user: the second sheet read goes into the second, under the file's name.
        p.workbook_mut(book).unwrap().sheets[1].name = "Mine".into();
        let wider = excel(&[("One", &[11.0, 12.0, 13.0]), ("Two", &[14.0, 15.0, 16.0])]);
        let r = p.replace_book_data(book, &wider).unwrap();
        assert_eq!((r.added, r.ignored), (2, 0));
        assert_eq!(values(&p, book)[1], sheet("Two", &[14.0, 15.0, 16.0]));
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
    fn a_column_a_narrower_excel_file_emptied_is_the_users_from_then_on() {
        // Origin: 4 columns imported, re-imported from 2 (C and D emptied), `col(3)={7}`, re-imported: C keeps it.
        let mut p = Project::new();
        let book = import(&mut p, excel(&[("P", &[1.0, 2.0, 3.0, 4.0])]), "excel");
        let two = excel(&[("P", &[11.0, 12.0])]);
        assert_eq!(p.replace_book_data(book, &two).unwrap().emptied, 2);
        let c = p.workbook(book).unwrap().sheets[0].columns[2].id;
        p.column_mut(c).unwrap().data = ColumnData::numeric(vec![7.0]);
        assert!(p.check_reimport(book).is_ok());
        let r = p.replace_book_data(book, &two).unwrap();
        assert_eq!(r.emptied, 0);
        assert_eq!(values(&p, book)[0].1, [Some(11.0), Some(12.0), Some(7.0), None]);
        // A wider file takes the columns again.
        p.replace_book_data(book, &excel(&[("P", &[21.0, 22.0, 23.0, 24.0])])).unwrap();
        assert_eq!(values(&p, book)[0].1, [Some(21.0), Some(22.0), Some(23.0), Some(24.0)]);
        // A lost sheet keeps its count: what is typed into it is emptied again.
        let other = excel(&[]);
        p.replace_book_data(book, &other).unwrap();
        p.column_mut(c).unwrap().data = ColumnData::numeric(vec![7.0]);
        p.replace_book_data(book, &other).unwrap();
        assert!(p.column(c).unwrap().data.is_empty());
    }

    #[test]
    fn a_deleted_sheet_of_an_excel_book_refuses_and_a_moved_one_is_still_found() {
        let three = excel(&[("P", &[1.0]), ("Q", &[2.0]), ("Rr", &[3.0])]);
        for gone in 0..3 {
            let mut p = Project::new();
            let book = import(&mut p, three.clone(), "excel");
            p.workbook_mut(book).unwrap().sheets.remove(gone);
            assert!(matches!(p.check_reimport(book), Err(ProjectError::ReimportSheetDeleted(_))), "{gone}");
            // Also with a new sheet in its place.
            let mut own = Worksheet::new("X");
            own.columns.push(Column::new(ColumnId(999), "A", Designation::X, ColumnData::numeric(vec![5.0])));
            p.workbook_mut(book).unwrap().sheets.push(own);
            assert!(matches!(p.check_reimport(book), Err(ProjectError::ReimportSheetDeleted(_))), "{gone}");
        }
        // Origin: the sheets moved, each still gets its own data, and a new sheet stays.
        let mut p = Project::new();
        let book = import(&mut p, three, "excel");
        let b = p.workbook_mut(book).unwrap();
        b.sheets.swap(0, 2);
        b.sheets.insert(0, Worksheet::new("X"));
        assert!(p.check_reimport(book).is_ok());
        p.replace_book_data(book, &excel(&[("P", &[11.0]), ("Q", &[12.0]), ("Rr", &[13.0])])).unwrap();
        let got = values(&p, book);
        assert_eq!(got[1..], [sheet("Rr", &[13.0]), sheet("Q", &[12.0]), sheet("P", &[11.0])]);
    }

    #[test]
    fn sheets_left_unticked_keep_their_data_and_extra_ones_are_reported() {
        let mut p = Project::new();
        let book = import(&mut p, excel(&[("P", &[1.0]), ("Q", &[2.0])]), "excel");
        let r = p.replace_book_sheets(book, &excel(&[("Q", &[12.0])])).unwrap();
        assert_eq!((r.kept_sheets.clone(), r.missing_sheets.len()), (vec!["P".to_string()], 0));
        assert_eq!(values(&p, book), [sheet("P", &[1.0]), sheet("Q", &[12.0])]);
        let entries = |p: &Project| {
            let source = p.workbook(book).unwrap().source.clone().unwrap();
            source.imported.into_iter().map(|e| (e.name, e.skipped)).collect::<Vec<_>>()
        };
        assert_eq!(entries(&p), [("P".to_string(), true), ("Q".to_string(), false)]);
        // Re-Import Directly reads the ticked sheet only.
        assert!(p.check_reimport(book).is_ok());
        let r = p.replace_book_data(book, &excel(&[("Q", &[22.0])])).unwrap();
        assert!(r.missing_sheets.is_empty());
        assert_eq!(values(&p, book), [sheet("P", &[1.0]), sheet("Q", &[22.0])]);
        // Ticked again, and a third sheet the book has no place for.
        let all = excel(&[("P", &[31.0]), ("Q", &[32.0]), ("Rr", &[33.0])]);
        let r = p.replace_book_sheets(book, &all).unwrap();
        assert_eq!(r.ignored_sheets, ["Rr"]);
        assert_eq!(values(&p, book), [sheet("P", &[31.0]), sheet("Q", &[32.0])]);
        assert_eq!(entries(&p), [("P".to_string(), false), ("Q".to_string(), false)]);
        // Another sheet ticked in place of one: it takes that one's sheet.
        p.replace_book_sheets(book, &excel(&[("Q", &[42.0]), ("Rr", &[43.0])])).unwrap();
        assert_eq!(values(&p, book), [sheet("Rr", &[43.0]), sheet("Q", &[42.0])]);
    }

    #[test]
    fn a_copy_of_the_imported_sheet_is_never_taken_for_it() {
        type Copy = fn(&mut Project, WindowId);
        let copies: [(&str, Copy); 3] = [
            ("filtered", |p, b| {
                p.filter_sheet(b, 0, "col(A)>1", true).unwrap();
            }),
            ("duplicated", |p, b| {
                p.duplicate_sheet(b, 0).unwrap();
            }),
            ("duplicated without data", |p, b| {
                p.duplicate_sheet_without_data(b, 0).unwrap();
            }),
        ];
        for importer in ["ascii", "excel"] {
            for (how, copy) in copies {
                // The imported sheet deleted: the copy does not stand in for it.
                let mut p = Project::new();
                let book = import(&mut p, excel(&[("P", &[1.0, 2.0])]), importer);
                copy(&mut p, book);
                p.workbook_mut(book).unwrap().sheets.remove(0);
                let got = p.check_reimport(book);
                assert!(matches!(got, Err(ProjectError::ReimportSheetDeleted(_))), "{importer} {how}: {got:?}");
                // The copy moved before it: the data goes into the imported sheet all the same.
                let mut p = Project::new();
                let book = import(&mut p, excel(&[("P", &[1.0, 2.0])]), importer);
                copy(&mut p, book);
                p.workbook_mut(book).unwrap().sheets.swap(0, 1);
                let before = p.workbook(book).unwrap().sheets[0].clone();
                assert!(p.check_reimport(book).is_ok(), "{importer} {how}");
                p.replace_book_data(book, &excel(&[("P", &[11.0, 12.0])])).unwrap();
                let sheets = &p.workbook(book).unwrap().sheets;
                assert_eq!(sheets[0], before, "{importer} {how}: the copy is untouched");
                assert_eq!(values(&p, book)[1], sheet("P", &[11.0, 12.0]), "{importer} {how}");
            }
        }
    }

    fn columns_of(p: &mut Project, book: WindowId, sheet: usize) -> &mut Vec<Column> {
        &mut p.workbook_mut(book).unwrap().sheets[sheet].columns
    }

    #[test]
    fn what_a_narrower_excel_file_emptied_no_longer_counts_after_a_deletion_or_a_move() {
        // Origin refused each of these after 5 columns were re-imported from 3.
        let five = excel(&[("P", &[1.0, 2.0, 3.0, 4.0, 5.0])]);
        let three = excel(&[("P", &[11.0, 12.0, 13.0])]);
        type Change = fn(&mut Vec<Column>);
        let changes: [Change; 4] =
            [|c| drop(c.remove(0)), |c| drop(c.remove(2)), |c| c.rotate_right(1), |c| c.swap(0, 3)];
        for (n, change) in changes.iter().enumerate() {
            let mut p = Project::new();
            let book = import(&mut p, five.clone(), "excel");
            p.replace_book_data(book, &three).unwrap();
            assert!(p.check_reimport(book).is_ok());
            change(columns_of(&mut p, book, 0));
            assert!(matches!(p.check_reimport(book), Err(ProjectError::ReimportColumnsChanged(_))), "{n}");
        }
        // Deleting an emptied column is deleting one of the user's.
        let mut p = Project::new();
        let book = import(&mut p, five, "excel");
        p.replace_book_data(book, &three).unwrap();
        columns_of(&mut p, book, 0).remove(4);
        assert!(p.check_reimport(book).is_ok());
    }

    #[test]
    fn a_column_made_up_in_a_text_book_is_not_one_of_the_imports_own() {
        let four = file(&[("a", vec![1.0]), ("b", vec![2.0]), ("c", vec![3.0]), ("d", vec![4.0])]);
        // Delete B; the re-import makes a column up at the end (A, C, D, new). Then, as Origin:
        let made_up = || {
            let mut p = Project::new();
            let book = import(&mut p, four.clone(), "ascii");
            columns_of(&mut p, book, 0).remove(1);
            p.replace_book_data(book, &four).unwrap();
            p.replace_book_data(book, &four).unwrap();
            assert!(p.check_reimport(book).is_ok());
            (p, book)
        };
        // Deleting a column of the import's own is refused, also after a plain re-import.
        for gone in 0..3 {
            let (mut p, book) = made_up();
            columns_of(&mut p, book, 0).remove(gone);
            assert!(p.check_reimport(book).is_err(), "{gone}");
        }
        // Deleting the made-up one is not, and it is made up again.
        let (mut p, book) = made_up();
        columns_of(&mut p, book, 0).remove(3);
        assert!(p.check_reimport(book).is_ok());
        assert_eq!(p.replace_book_data(book, &four).unwrap().added, 1);
        // Nor is deleting it together with one of the others: no column that is not the import's is left.
        let (mut p, book) = made_up();
        columns_of(&mut p, book, 0).remove(3);
        columns_of(&mut p, book, 0).remove(0);
        assert!(p.check_reimport(book).is_ok());
        // A column the user adds after the make-up is left alone.
        let (mut p, book) = made_up();
        let own = Column::new(ColumnId(999), "E", Designation::Y, ColumnData::numeric(vec![7.0]));
        columns_of(&mut p, book, 0).push(own);
        assert!(p.check_reimport(book).is_ok());
    }

    #[test]
    fn a_column_of_the_import_pushed_past_the_end_is_the_users() {
        // Origin: a column inserted second is written over and D is pushed out; deleting D is then no deletion,
        // moving D first is refused.
        let four = file(&[("a", vec![1.0]), ("b", vec![2.0]), ("c", vec![3.0]), ("d", vec![4.0])]);
        let pushed = || {
            let mut p = Project::new();
            let book = import(&mut p, four.clone(), "ascii");
            let own = Column::new(ColumnId(999), "zz", Designation::Y, ColumnData::numeric(Vec::new()));
            columns_of(&mut p, book, 0).insert(1, own);
            p.replace_book_data(book, &four).unwrap();
            (p, book)
        };
        for (gone, ok) in [(4, true), (1, false), (0, false)] {
            let (mut p, book) = pushed();
            columns_of(&mut p, book, 0).remove(gone);
            assert_eq!(p.check_reimport(book).is_ok(), ok, "{gone}");
        }
        let (mut p, book) = pushed();
        columns_of(&mut p, book, 0).rotate_right(1);
        assert!(p.check_reimport(book).is_err());
    }

    #[test]
    fn users_columns_first_in_a_later_excel_sheet_are_stepped_over() {
        let two = excel(&[("P", &[1.0, 2.0]), ("Q", &[3.0, 4.0])]);
        let mut p = Project::new();
        let book = import(&mut p, two, "excel");
        let own = Column::new(ColumnId(999), "zz", Designation::Y, ColumnData::numeric(vec![7.0]));
        columns_of(&mut p, book, 1).insert(0, own.clone());
        assert!(p.check_reimport(book).is_ok());
        p.replace_book_data(book, &excel(&[("P", &[11.0, 12.0]), ("Q", &[13.0, 14.0])])).unwrap();
        assert_eq!(values(&p, book)[1].1, [Some(7.0), Some(13.0), Some(14.0)]);
        // In the first sheet it is refused.
        columns_of(&mut p, book, 0).insert(0, own);
        assert!(p.check_reimport(book).is_err());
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

    /// T821: an Excel file writes over a column of the user's when it has grown a column (as in Origin); the links and
    /// formulas there end too. The formula and mask of a column of the user's that it does not reach stay.
    #[test]
    fn a_wider_excel_file_ends_the_links_and_formulas_it_writes_over() {
        let mut p = Project::new();
        let book = import(&mut p, three(1.0), "excel");
        let mut add =
            |rows: usize| p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0; rows])).unwrap();
        let (d, e) = (add(3), add(1));
        let a = p.workbook(book).unwrap().sheets[0].columns[0].id;
        p.column_mut(e).unwrap().mask.insert(0);
        let mut doc = crate::Document::new(p);
        doc.edit("formulas and links", |p| {
            p.set_cell_formula(d, 0, "A1+1")?;
            p.set_cell_formula(d, 2, "A1+3")?;
            let s = &mut p.workbook_mut(book).unwrap().sheets[0];
            s.set_cell_link(d, 1, Some((a, 0)));
            s.set_cell_link(e, 0, Some((a, 0)));
            Ok::<_, ProjectError>(())
        })
        .unwrap();
        let mut wider = three(11.0);
        let new = Column::new(ColumnId(9), "D", Designation::Y, ColumnData::numeric(vec![14.0, 15.0]));
        wider.sheets[0].columns.push(new);
        let r = doc.edit("Re-import", |p| p.replace_book_data(book, &wider)).unwrap();
        assert_eq!((r.columns, r.added, r.ended), (4, 0, 2));
        let shown = |c| doc.project().column(c).unwrap().numeric().unwrap().to_vec();
        assert_eq!((shown(d), shown(e)), (vec![14.0, 15.0, 14.0], vec![11.0]));
        assert!(doc.project().column(e).unwrap().mask.contains(&0));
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

    #[test]
    fn a_sheet_the_file_gains_does_not_shift_the_others() {
        // T665: an enum dataset that the file now gives sorts in before the old sheets. Read again as a whole, each
        // entry must go to the sheet of its own name, not to the one at its old place.
        let entry =
            |name: &str| ImportedSheet { name: name.into(), columns: 1, skipped: false, registered: None, root: false };
        let imported = [entry("a"), entry("b")];
        let sheets = |names: &[&str]| -> Vec<Worksheet> { names.iter().map(|n| Worksheet::new(*n)).collect() };
        assert_eq!(pair_sheets(&imported, &sheets(&["new", "a", "b"]), false), [Some(1), Some(2)]);
        // The same sheets in the same order, as before.
        assert_eq!(pair_sheets(&imported, &sheets(&["a", "b", "c"]), false), [Some(0), Some(1)]);
    }

    #[test]
    fn a_fresh_sheet_goes_to_one_entry_when_names_repeat() {
        // Two groups cut to the same 31 characters, then a third whose name changed: each equal name takes its own
        // sheet, and the changed one the sheet left over (a sheet is never given to two entries).
        let entry =
            |name: &str| ImportedSheet { name: name.into(), columns: 1, skipped: false, registered: None, root: false };
        let imported = [entry("G1"), entry("G1"), entry("b")];
        let sheets = |names: &[&str]| -> Vec<Worksheet> { names.iter().map(|n| Worksheet::new(*n)).collect() };
        assert_eq!(pair_sheets(&imported, &sheets(&["G1", "G1", "c"]), false), [Some(0), Some(1), Some(2)]);
    }

    #[test]
    fn a_lost_netcdf_group_sheet_is_emptied_not_filled_from_another() {
        // T666: the file lost the group "a" and keeps "b"; a sheet of one name is never filled from another.
        let mut p = Project::new();
        // The fresh file has a sheet "c" that no entry is named after: a leftover one is never given to "a".
        let book =
            import(&mut p, netcdf(&[("T", &[("T", 1.0)]), ("a", &[("/a/x", 2.0)]), ("b", &[("/b/x", 3.0)])]), "netcdf");
        let fresh = netcdf(&[("T", &[("T", 11.0)]), ("b", &[("/b/x", 13.0)]), ("c", &[("/c/x", 12.0)])]);
        let r = p.replace_book_data(book, &fresh).unwrap();
        assert_eq!(r.missing_sheets, vec!["a".to_string()]);
        assert_eq!(values(&p, book), [sheet("T", &[11.0]), sheet("a", &[None::<f64>]), sheet("b", &[13.0])]);
    }

    #[test]
    fn a_netcdf_root_sheet_is_filled_whatever_its_name_now_is() {
        // T666: the root sheet is named after its last variable; a variable the file gained after T makes the name
        // "U". The root sheet still holds T's data, and the group sheet "a" keeps its name.
        let mut p = Project::new();
        let book = import(&mut p, netcdf(&[("T", &[("time", 1.0), ("T", 2.0)]), ("a", &[("/a/x", 3.0)])]), "netcdf");
        let fresh = netcdf(&[("U", &[("time", 11.0), ("T", 12.0), ("U", 14.0)]), ("a", &[("/a/x", 13.0)])]);
        let r = p.replace_book_data(book, &fresh).unwrap();
        assert!(r.missing_sheets.is_empty(), "{:?}", r.missing_sheets);
        let got = values(&p, book);
        assert_eq!(got[0].0, "T");
        assert_eq!(&got[0].1[..2], [Some(11.0), Some(12.0)], "the root's columns are filled");
        assert_eq!(got[1], sheet("a", &[13.0]));
    }

    #[test]
    fn a_netcdf_group_sheet_of_only_a_root_coordinate_is_not_the_root_sheet() {
        // T666: the group "a" kept only the coordinate copied from the root. It takes the group's sheet again, the
        // root's sheet the root's, in a book that noted its sheets and in one saved before that.
        for noted in [true, false] {
            let mut p = Project::new();
            let first = netcdf(&[("T", &[("lat", 1.0), ("T", 2.0)]), ("a", &[("time", 3.0)])]);
            let book = import(&mut p, first, "netcdf");
            let source = p.workbook_mut(book).unwrap().source.as_mut().unwrap();
            assert_eq!(source.imported.iter().map(|e| e.root).collect::<Vec<_>>(), [true, false]);
            if !noted {
                source.imported.clear();
            }
            let fresh = netcdf(&[("T", &[("lat", 11.0), ("T", 12.0)]), ("a", &[("time", 13.0)])]);
            p.replace_book_data(book, &fresh).unwrap();
            assert_eq!(values(&p, book), [sheet("T", &[11.0, 12.0]), sheet("a", &[13.0])], "noted {noted}");
        }
        // Two root entries never take the same sheet.
        let entry =
            |name: &str| ImportedSheet { name: name.into(), columns: 1, skipped: false, registered: None, root: true };
        let fresh = netcdf(&[("T", &[("T", 1.0)]), ("a", &[("/a/x", 2.0)])]);
        assert_eq!(pair_netcdf(&[entry("T"), entry("a")], &fresh.sheets, false), [Some(0), None]);
    }

    #[test]
    fn a_netcdf_book_of_one_sheet_is_read_again_as_before() {
        // An older book has one sheet; its name may have changed with the file, and it is still filled.
        let mut p = Project::new();
        let book = import(&mut p, excel(&[("T", &[1.0])]), "netcdf");
        let r = p.replace_book_data(book, &excel(&[("time", &[5.0])])).unwrap();
        assert!(r.missing_sheets.is_empty(), "{:?}", r.missing_sheets);
        assert_eq!(values(&p, book), [sheet("T", &[5.0])], "the sheet keeps its name and takes the data");
    }

    #[test]
    fn a_lost_hdf5_dataset_is_emptied_not_filled_from_another() {
        // T665: the file lost /b and gives /flag, which an earlier version left out.
        let mut p = Project::new();
        let book = import(&mut p, excel(&[("a", &[1.0]), ("b", &[2.0])]), "hdf5");
        let r = p.replace_book_data(book, &excel(&[("a", &[11.0]), ("flag", &[7.0])])).unwrap();
        assert_eq!((r.missing_sheets, r.ignored_sheets), (vec!["b".to_string()], vec!["flag".to_string()]));
        assert_eq!(values(&p, book), [sheet("a", &[11.0]), sheet("b", &[None::<f64>])]);
        // Found again when the file has it.
        let r = p.replace_book_data(book, &excel(&[("a", &[11.0]), ("b", &[12.0]), ("flag", &[7.0])])).unwrap();
        assert!(r.missing_sheets.is_empty());
        assert_eq!(values(&p, book), [sheet("a", &[11.0]), sheet("b", &[12.0])]);
    }
}

//! The sheet tab's Sheet Name to Show and Duplicate Without Data (T90), as Origin 2016's. Measured on
//! 2026-11-16 (`docs/spec/workbook-model.md`, "Sheet tab names"):
//!
//! - A sheet has a short name and a long name (`wks.longname$`). Sheet Name to Show offers Long Name if
//!   available, Short Name (ticked for a new sheet) and Long Name; the choice is per sheet (choosing
//!   Long Name on Sheet1 left Sheet2's tab as "Sheet2" although Sheet2 had a long name).
//! - Duplicate Without Data adds the copy after the last sheet, named as a new sheet (Sheet3 next to
//!   Sheet1 and Sheet2), with the long name followed by " 1" ("Potential scan" gave "Potential scan 1"),
//!   and makes it the active sheet. It keeps the columns with their names, designations, labels and
//!   formulas; the cells are empty.

use crate::analysis::free_sheet_name;
use crate::column::ColumnData;
use crate::ids::WindowId;
use crate::project::{Project, ProjectError};
use crate::worksheet::{Workbook, Worksheet};
use serde::{Deserialize, Serialize};

/// What a sheet's tab shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SheetLabel {
    /// The long name, or the short name when there is none.
    LongIfAvailable,
    #[default]
    Short,
    /// The long name (the short name when it is empty, so the tab can still be found; Origin's
    /// empty case was not measured).
    Long,
}

impl SheetLabel {
    pub const ALL: [SheetLabel; 3] = [SheetLabel::LongIfAvailable, SheetLabel::Short, SheetLabel::Long];

    pub fn is_default(&self) -> bool {
        *self == SheetLabel::Short
    }

    /// The menu text, as Origin's.
    pub fn name(self) -> &'static str {
        match self {
            SheetLabel::LongIfAvailable => "Long Name if available",
            SheetLabel::Short => "Short Name",
            SheetLabel::Long => "Long Name",
        }
    }
}

impl Worksheet {
    /// The text on the sheet's tab. Long Name on a sheet without a long name shows nothing, as Origin 2016's
    /// empty tab (measured 2026-12-02); Long Name if available falls back to the short name.
    pub fn tab_text(&self) -> &str {
        match self.tab_label {
            SheetLabel::Short => &self.name,
            SheetLabel::LongIfAvailable if self.long_name.trim().is_empty() => &self.name,
            SheetLabel::Long if self.long_name.trim().is_empty() => "",
            SheetLabel::LongIfAvailable | SheetLabel::Long => &self.long_name,
        }
    }
}

/// Where Navigate Worksheets' Actions move the selected sheets (T93, as Origin 2016's Move Before,
/// Move to Begin and Move to End, measured 2026-12-02).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetMove {
    /// Right before the sheet of this index (Origin's Move Before submenu lists the sheets).
    Before(usize),
    /// Before every other sheet, in their present order.
    Begin,
    /// After every other sheet, in their present order.
    End,
}

impl Workbook {
    /// The sheet order (old indices) after moving the sheets `picked` as `to` says, for
    /// [`Workbook::reorder_sheets`]: the picked sheets go together, in their present order, before the
    /// target sheet, first or last. A target that is itself picked moves nothing; unknown indices are
    /// ignored.
    pub fn moved_order(&self, picked: &[usize], to: SheetMove) -> Vec<usize> {
        let n = self.sheets.len();
        let is_picked = |i: usize| picked.contains(&i);
        let moving: Vec<usize> = (0..n).filter(|&i| is_picked(i)).collect();
        let mut rest: Vec<usize> = (0..n).filter(|&i| !is_picked(i)).collect();
        match to {
            SheetMove::Before(target) => match rest.iter().position(|&i| i == target) {
                Some(at) => {
                    rest.splice(at..at, moving);
                    rest
                }
                None => (0..n).collect(),
            },
            SheetMove::Begin => moving.into_iter().chain(rest).collect(),
            SheetMove::End => {
                rest.extend(moving);
                rest
            }
        }
    }

    /// Whether moving `picked` as `to` says changes the order; Origin greys the items that do not (Move to
    /// Begin for sheets already first, Move Before a picked sheet or the one right after them).
    pub fn move_changes_order(&self, picked: &[usize], to: SheetMove) -> bool {
        self.moved_order(picked, to).into_iter().ne(0..self.sheets.len())
    }

    /// The name of a copy of the sheet named `name` (Duplicate, T93): its name without the digits at the
    /// end, followed by the first free number, as Origin 2016's ("Data" gives "Data1", "Sheet2" next to
    /// Sheet1 to Sheet3 gives "Sheet4").
    pub fn copy_name(&self, name: &str) -> String {
        let base = name.trim_end_matches(|c: char| c.is_ascii_digit());
        free_sheet_name(&self.sheets, if base.is_empty() { "Sheet" } else { base })
    }

    /// Reorders whole worksheets by their old indices, keeping the active worksheet selected.
    /// Returns whether the order changed. A malformed permutation leaves the workbook intact.
    pub fn reorder_sheets(&mut self, order: &[usize]) -> bool {
        let len = self.sheets.len();
        if order.len() != len || order.iter().copied().eq(0..len) {
            return false;
        }
        let mut seen = vec![false; len];
        for &index in order {
            if index >= len || seen[index] {
                return false;
            }
            seen[index] = true;
        }
        let active = self.active_sheet.min(len - 1);
        self.active_sheet = order.iter().position(|&index| index == active).expect("validated permutation");
        let mut sheets: Vec<_> = std::mem::take(&mut self.sheets).into_iter().map(Some).collect();
        self.sheets = order.iter().map(|&index| sheets[index].take().expect("validated permutation")).collect();
        true
    }
}

impl Project {
    /// Duplicate (T93): a copy of sheet `sheet` with its data and new columns after the last sheet, named
    /// by [`Workbook::copy_name`]. The active sheet does not change. Returns the copy's index.
    pub fn duplicate_sheet(&mut self, book: WindowId, sheet: usize) -> Result<usize, ProjectError> {
        let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let src = b.sheets.get(sheet).ok_or(ProjectError::NoSuchLayer(sheet))?.clone();
        let name = b.copy_name(&src.name);
        let mut copy = self.sheet_copy(&src);
        copy.name = name;
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        b.sheets.push(copy);
        Ok(b.sheets.len() - 1)
    }

    /// A copy of `src` whose columns have new ids; its cell formats, notes and conditional formats
    /// follow them. The copy is the user's: Re-Import does not fill it (T98).
    pub fn sheet_copy(&mut self, src: &Worksheet) -> Worksheet {
        let mut copy = src.clone();
        let mut renamed = std::collections::HashMap::new();
        for c in &mut copy.columns {
            let new = self.new_column_id();
            renamed.insert(c.id, new);
            c.id = new;
        }
        copy.remap_cond_format_columns(&|c| renamed.get(&c).copied());
        copy.remap_note_columns(&|c| renamed.get(&c).copied());
        copy.remap_format_columns(&|c| renamed.get(&c).copied());
        copy.forget_import();
        copy
    }

    /// Navigate Worksheets' Move to New Book (T184): sheets `sheets` of `book` go, in their order, to a
    /// new workbook, which is returned. Their columns keep their ids, so plots of them follow. Refused
    /// when every sheet of the book would go.
    pub fn move_sheets_to_new_book(&mut self, book: WindowId, sheets: &[usize]) -> Result<WindowId, ProjectError> {
        let long = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?.long_name.clone();
        let moved = self.take_sheets(book, sheets)?;
        let new = self.add_workbook(&long);
        let nb = self.workbook_mut(new).expect("just added");
        nb.sheets = moved;
        nb.active_sheet = 0;
        Ok(new)
    }

    /// Navigate Worksheets' Move to > a workbook (T191, Origin's Move to Selected Book): sheets `sheets`
    /// of `book` go, in their order, after the last sheet of workbook `to`; the first of them becomes
    /// its active sheet. A name `to` already has gets the next free number (`Sheet1` -> `Sheet11`).
    /// Their columns keep their ids, so plots of them follow. Refused when every sheet of `book`
    /// would go, or when `to` is `book` or not a workbook.
    pub fn move_sheets_to_book(&mut self, book: WindowId, sheets: &[usize], to: WindowId) -> Result<(), ProjectError> {
        if to == book {
            return Err(ProjectError::NotAWorkbook(format!("{to:?}")));
        }
        self.workbook(to).ok_or(ProjectError::NoSuchWindow(to))?;
        let moved = self.take_sheets(book, sheets)?;
        let dest = self.workbook_mut(to).expect("checked above");
        let first = dest.sheets.len();
        for mut sheet in moved {
            sheet.forget_import();
            if dest.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(&sheet.name)) {
                sheet.name = (1..)
                    .map(|n| format!("{}{n}", sheet.name))
                    .find(|name| !dest.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(name)))
                    .expect("the sequence is unbounded");
            }
            dest.sheets.push(sheet);
        }
        dest.active_sheet = first;
        Ok(())
    }

    /// Removes sheets `sheets` of `book` (in their order) and returns them; the active sheet stays
    /// active when it is kept, else the first sheet is. Refused when none or every sheet would go.
    fn take_sheets(&mut self, book: WindowId, sheets: &[usize]) -> Result<Vec<Worksheet>, ProjectError> {
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let picked: Vec<usize> = (0..b.sheets.len()).filter(|i| sheets.contains(i)).collect();
        if picked.is_empty() {
            return Err(ProjectError::NoSuchLayer(sheets.first().copied().unwrap_or(0)));
        }
        if picked.len() == b.sheets.len() {
            return Err(ProjectError::LastSheet);
        }
        let active = b.active_sheet;
        let mut moved = Vec::new();
        for &i in picked.iter().rev() {
            moved.push(b.sheets.remove(i));
        }
        moved.reverse();
        let before = picked.iter().filter(|&&i| i < active).count();
        b.active_sheet = if picked.contains(&active) { 0 } else { active - before };
        Ok(moved)
    }

    /// Navigate Worksheets' Duplicate to New Book (T184): copies of sheets `sheets` of `book`, with
    /// their data and new column ids, in a new workbook, which is returned.
    pub fn duplicate_sheets_to_new_book(&mut self, book: WindowId, sheets: &[usize]) -> Result<WindowId, ProjectError> {
        let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let sources: Vec<Worksheet> =
            b.sheets.iter().enumerate().filter(|(i, _)| sheets.contains(i)).map(|(_, s)| s.clone()).collect();
        if sources.is_empty() {
            return Err(ProjectError::NoSuchLayer(sheets.first().copied().unwrap_or(0)));
        }
        let long = b.long_name.clone();
        let copies: Vec<Worksheet> = sources.iter().map(|s| self.sheet_copy(s)).collect();
        let new = self.add_workbook(&long);
        let nb = self.workbook_mut(new).expect("just added");
        nb.sheets = copies;
        nb.active_sheet = 0;
        Ok(new)
    }

    /// Duplicate Without Data: a copy of sheet `sheet`'s columns and labels without values, added after
    /// the last sheet. Returns the new sheet's index.
    pub fn duplicate_sheet_without_data(&mut self, book: WindowId, sheet: usize) -> Result<usize, ProjectError> {
        let (mut copy, name, long) = {
            let b = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
            let src = b.sheets.get(sheet).ok_or(ProjectError::NoSuchLayer(sheet))?;
            let long = if src.long_name.is_empty() {
                String::new()
            } else {
                (1..)
                    .map(|n| format!("{} {n}", src.long_name))
                    .find(|l| !b.sheets.iter().any(|s| &s.long_name == l))
                    .expect("the sequence is unbounded")
            };
            (src.clone(), free_sheet_name(&b.sheets, "Sheet"), long)
        };
        copy.name = name;
        copy.long_name = long;
        copy.filter = None;
        copy.notes.clear();
        // The copies would name the original columns, and a formula would go on writing into them.
        copy.cell_links.clear();
        copy.cell_formulas.clear();
        copy.cell_graphs.clear();
        copy.cell_sparklines.clear();
        copy.cell_images.clear();
        copy.cell_arrows.clear();
        copy.comparison_source = None;
        copy.forget_import();
        let mut renamed = std::collections::HashMap::new();
        for c in &mut copy.columns {
            let new = self.new_column_id();
            renamed.insert(c.id, new);
            c.id = new;
            c.data = match c.data {
                ColumnData::Text(_) => ColumnData::text(Vec::new()),
                ColumnData::Mixed { .. } => ColumnData::mixed_numbers(Vec::new()),
                ColumnData::Numeric(_) => ColumnData::numeric(Vec::new()),
            };
            c.mask.clear();
            c.analysis = None;
        }
        copy.remap_cond_format_columns(&|c| renamed.get(&c).copied());
        copy.remap_format_columns(&|c| renamed.get(&c).copied());
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        b.sheets.push(copy);
        b.active_sheet = b.sheets.len() - 1;
        Ok(b.active_sheet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::Designation;

    /// Origin's probe book: Sheet1 "Potential scan" with A (X), B (Bee, mA), C (Y error, F(x) i*2),
    /// and an empty Sheet2.
    fn book() -> (Project, WindowId) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let bb = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0, 30.0, 40.0])).unwrap();
        let c = p.add_column(b, 0, Designation::YError, ColumnData::numeric(vec![2.0, 4.0, 6.0, 8.0])).unwrap();
        p.column_mut(bb).unwrap().long_name = "Bee".into();
        p.column_mut(bb).unwrap().units = "mA".into();
        p.column_mut(c).unwrap().formula = Some("i*2".into());
        let wb = p.workbook_mut(b).unwrap();
        wb.sheets[0].long_name = "Potential scan".into();
        wb.sheets.push(Worksheet::new("Sheet2"));
        (p, b)
    }

    #[test]
    fn duplicate_without_data_as_origin() {
        let (mut p, b) = book();
        let at = p.duplicate_sheet_without_data(b, 0).unwrap();
        let wb = p.workbook(b).unwrap();
        assert_eq!(at, 2, "after the last sheet");
        assert_eq!(wb.active_sheet, 2);
        let s = &wb.sheets[2];
        assert_eq!((s.name.as_str(), s.long_name.as_str()), ("Sheet3", "Potential scan 1"));
        let names: Vec<(&str, Designation)> =
            s.columns.iter().map(|c| (c.short_name.as_str(), c.designation)).collect();
        assert_eq!(names, [("A", Designation::X), ("B", Designation::Y), ("C", Designation::YError)]);
        assert_eq!((s.columns[1].long_name.as_str(), s.columns[1].units.as_str()), ("Bee", "mA"));
        assert_eq!(s.columns[2].formula.as_deref(), Some("i*2"));
        assert!(s.columns.iter().all(|c| c.data.is_empty()), "no values");
        // New column ids: the original is untouched.
        assert_ne!(s.columns[0].id, wb.sheets[0].columns[0].id);
        assert_eq!(wb.sheets[0].columns[1].numeric().unwrap(), [10.0, 20.0, 30.0, 40.0]);
        // A second copy takes the next long name.
        p.duplicate_sheet_without_data(b, 0).unwrap();
        assert_eq!(p.workbook(b).unwrap().sheets[3].long_name, "Potential scan 2");
    }

    #[test]
    fn reordering_sheets_preserves_their_contents_and_the_active_sheet() {
        let (mut project, book_id) = book();
        let book = project.workbook_mut(book_id).unwrap();
        book.sheets[0].comments = "Calibration notes".into();
        book.sheets.push(Worksheet::new("Sheet3"));
        let original = book.clone();
        for bad in [&[0, 1][..], &[2, 2, 0], &[1, 2, 3], &[0, 1, 2]] {
            assert!(!book.reorder_sheets(bad));
            assert_eq!(*book, original);
        }
        assert!(book.reorder_sheets(&[1, 2, 0]));
        assert_eq!(book.active_sheet, 2);
        assert_eq!(book.sheets, [original.sheets[1].clone(), original.sheets[2].clone(), original.sheets[0].clone()]);
    }

    #[test]
    fn the_tab_shows_the_chosen_name_per_sheet() {
        let (mut p, b) = book();
        let wb = p.workbook_mut(b).unwrap();
        wb.sheets[1].long_name = "Second".into();
        assert_eq!(wb.sheets[0].tab_text(), "Sheet1", "Short Name for a new sheet");
        wb.sheets[0].tab_label = SheetLabel::Long;
        assert_eq!((wb.sheets[0].tab_text(), wb.sheets[1].tab_text()), ("Potential scan", "Sheet2"));
        wb.sheets[1].tab_label = SheetLabel::LongIfAvailable;
        assert_eq!(wb.sheets[1].tab_text(), "Second");
        wb.sheets[1].long_name.clear();
        assert_eq!(wb.sheets[1].tab_text(), "Sheet2");
        // Long Name on a sheet without one: Origin 2016 shows an empty tab (measured 2026-12-02).
        wb.sheets[1].tab_label = SheetLabel::Long;
        assert_eq!(wb.sheets[1].tab_text(), "");
        let json = serde_json::to_string(&wb.sheets[0]).unwrap();
        let back: Worksheet = serde_json::from_str(&json).unwrap();
        assert_eq!((back.long_name.as_str(), back.tab_label), ("Potential scan", SheetLabel::Long));
        assert!(!serde_json::to_string(&Worksheet::new("S")).unwrap().contains("tab_label"));
    }

    #[test]
    fn moving_sheets_keeps_picked_blocks_together_and_stops_at_the_ends() {
        let mut b = Workbook::new(WindowId(1), "Book1");
        b.sheets = (1..=5).map(|k| crate::Worksheet::new(format!("Sheet{k}"))).collect();
        assert_eq!(b.moved_order(&[2], SheetMove::Before(0)), [2, 0, 1, 3, 4]);
        assert_eq!(b.moved_order(&[1, 3], SheetMove::Before(0)), [1, 3, 0, 2, 4]);
        assert_eq!(b.moved_order(&[0, 3], SheetMove::Before(2)), [1, 0, 3, 2, 4]);
        assert_eq!(b.moved_order(&[1], SheetMove::Before(1)), [0, 1, 2, 3, 4], "before itself");
        assert_eq!(b.moved_order(&[1, 3], SheetMove::Begin), [1, 3, 0, 2, 4]);
        assert_eq!(b.moved_order(&[0, 2], SheetMove::End), [1, 3, 4, 0, 2]);
        assert_eq!(b.moved_order(&[9], SheetMove::End), [0, 1, 2, 3, 4]);
        // Origin 2016's greying (measured 2026-12-02): with Sheet2 of three picked, Move Before lists
        // Sheet1 (enabled), Sheet2 and Sheet3 (greyed); the first sheets cannot move to the begin.
        let mut three = b.clone();
        three.sheets.truncate(3);
        let before = |t| three.move_changes_order(&[1], SheetMove::Before(t));
        assert_eq!([before(0), before(1), before(2)], [true, false, false]);
        assert!(!three.move_changes_order(&[0, 1], SheetMove::Begin));
        assert!(three.move_changes_order(&[0, 1], SheetMove::End));
        assert!(!three.move_changes_order(&[0, 1, 2], SheetMove::End));
        b.active_sheet = 2;
        assert!(b.reorder_sheets(&b.moved_order(&[2], SheetMove::End)));
        assert_eq!(b.sheets[4].name, "Sheet3");
        assert_eq!(b.active_sheet, 4, "the active sheet stays active");
    }

    #[test]
    fn a_copy_takes_the_name_without_its_number_and_the_first_free_one() {
        // Origin 2016 (measured 2026-12-02): with Sheet1, Sheet2, Data, a copy of Data is Data1 and one of
        // Sheet2 is Sheet3, added after the last sheet; the active sheet stays.
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let b = p.workbook_mut(book).unwrap();
        b.sheets = ["Sheet1", "Sheet2", "Data"].iter().map(|n| crate::Worksheet::new(*n)).collect();
        assert_eq!(b.copy_name("Data"), "Data1");
        assert_eq!(b.copy_name("Sheet2"), "Sheet3");
        assert_eq!(b.copy_name("42"), "Sheet3");
        assert_eq!(p.duplicate_sheet(book, 2).unwrap(), 3);
        assert_eq!(p.duplicate_sheet(book, 1).unwrap(), 4);
        let b = p.workbook(book).unwrap();
        let names: Vec<&str> = b.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["Sheet1", "Sheet2", "Data", "Data1", "Sheet3"]);
        assert_eq!(b.active_sheet, 0);
        assert!(p.duplicate_sheet(book, 9).is_err());
    }

    #[test]
    fn sheets_move_or_copy_to_a_new_book() {
        use crate::column::ColumnData;
        let mut p = Project::new();
        let book = p.add_workbook("Run");
        let mut ids = Vec::new();
        for k in 0..3 {
            if k > 0 {
                p.workbook_mut(book).unwrap().sheets.push(Worksheet::new(format!("Sheet{}", k + 1)));
            }
            p.workbook_mut(book).unwrap().active_sheet = k;
            ids.push(p.add_column(book, k, Designation::Y, ColumnData::numeric(vec![k as f64])).unwrap());
        }
        p.workbook_mut(book).unwrap().active_sheet = 2;
        // Every sheet cannot go.
        assert!(matches!(p.move_sheets_to_new_book(book, &[0, 1, 2]), Err(ProjectError::LastSheet)));
        let moved = p.move_sheets_to_new_book(book, &[0, 2]).unwrap();
        let names = |p: &Project, b| p.workbook(b).unwrap().sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&p, book), ["Sheet2"]);
        assert_eq!(names(&p, moved), ["Sheet1", "Sheet3"]);
        assert_eq!(p.workbook(moved).unwrap().long_name, "Run");
        // The columns kept their ids: plots of them follow.
        let (b, s, _) = p.locate(ids[2]).unwrap();
        assert_eq!((b.id, s.name.as_str()), (moved, "Sheet3"));
        assert_eq!(p.workbook(book).unwrap().active_sheet, 0);
        // A copy gets new ids and keeps the data.
        let copy = p.duplicate_sheets_to_new_book(moved, &[1]).unwrap();
        let c = &p.workbook(copy).unwrap().sheets[0].columns[0];
        assert_ne!(c.id, ids[2]);
        assert_eq!(c.numeric().unwrap(), [2.0]);
        assert_eq!(names(&p, moved), ["Sheet1", "Sheet3"], "the source keeps its sheets");
    }

    #[test]
    fn sheets_move_to_another_book_with_free_names() {
        use crate::column::ColumnData;
        let mut p = Project::new();
        let (a, b) = (p.add_workbook("A"), p.add_workbook("B"));
        p.workbook_mut(a).unwrap().sheets.push(Worksheet::new("Data"));
        let y = p.add_column(a, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        assert!(matches!(p.move_sheets_to_book(a, &[0], a), Err(ProjectError::NotAWorkbook(_))));
        p.move_sheets_to_book(a, &[0], b).unwrap();
        let names = |p: &Project, w| p.workbook(w).unwrap().sheets.iter().map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&p, a), ["Data"]);
        assert_eq!(names(&p, b), ["Sheet1", "Sheet11"], "B already had a Sheet1");
        assert_eq!(p.workbook(b).unwrap().active_sheet, 1);
        assert_eq!(p.locate(y).unwrap().0.id, b, "the column kept its id and moved");
        assert!(matches!(p.move_sheets_to_book(a, &[0], b), Err(ProjectError::LastSheet)));
    }
}

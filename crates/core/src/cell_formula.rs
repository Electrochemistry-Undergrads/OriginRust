//! Cell formulas (T448; Origin 2019's cell formulas and Origin 2021's Formula Bar, Argos's own rules): a worksheet
//! cell typed as `=expression` keeps the expression and shows its value, recalculated inside every edit's undo step
//! (as cell links are, T211). The expression is a column formula (`docs/spec/expression-language.md`) in which a
//! spreadsheet reference names a cell of the sheet:
//!
//! - `B3` is column B, row 3 (`col(B)[3]`); `A1:A5` is rows 1 to 5 of A (`col(A)[1:5]`, for `sum`, `mean` ...);
//! - `Sheet2!B3` is a cell of another sheet of the same workbook; `[Book2]Sheet1!B3` (and `[Book2]Sheet1!A1:A5`) a cell
//!   of a sheet of another workbook, named by its short name in any case (T632);
//! - a reference is a run of capital letters naming a column of the sheet followed by a row number, not inside quotes
//!   and not followed by `(` (so `LOG10(x)` stays a call);
//! - `sum(...)` is the total, as in a spreadsheet (`total`; in a column formula `sum` is Origin's running sum);
//! - `$A$1`, `A$1` and `$A1` are the same cell as `A1`; the `$` before the row keeps it when the formula is filled
//!   down (T455: Fill Down copies a cell's formula to the rows below with its other row numbers shifted).
//!
//! Argos's choices (Origin 2019 not measured here): formulas that read other formula cells are worked out until they
//! settle, and those that read themselves leave their cells as they are; a formula that cannot be read or run leaves
//! its cell empty; whatever writes into the cell ends its formula (`cell_writes.rs`). A formula cell moves with its row when rows are inserted, deleted or sorted (T462).
//! Its references to the sheet's own cells follow rows inserted or deleted there, as in a spreadsheet (T491): a
//! reference below the change moves with its row, a range grows or shrinks, a reference to a deleted cell becomes
//! `#REF!` (the formula then leaves its cell empty); `$` does not hold a reference still here, it only keeps its row in
//! Fill Down. Sorting rewrites no reference.
//!
//! **Across the book and across column edits** (T629): references from the book's other sheets (`Sheet1!B3`) follow
//! rows inserted or deleted in the sheet they name, as the sheet's own do. A reference names its column by short
//! name, so it already follows a column moved to another place; when the column's short name or the sheet's name is
//! changed the references are rewritten to the new name, and when the column is deleted they become `#REF!`. A new
//! name that a reference cannot spell (not capital letters for a column, not letters, digits and `_` for a sheet)
//! also turns them into `#REF!`.
//!
//! **Fill Right** (T630): a cell's formula copied to the cells on its right in the same row; in the copy `k` columns
//! to the right, each reference's column moves `k` columns along its sheet's column order (the sheet it names, else
//! the formula's own), except where `$` stands before the letters. A reference moved past the last column, or onto a
//! column whose short name a reference cannot spell, becomes `#REF!`. Rows stay.
//!
//! **Fill Block** (T633): the top-left cell's formula copied to every other cell of a block, each copy's relative rows
//! moved as Fill Down and its relative columns as Fill Right, by its distance from the top-left cell.
//!
//! **Across books** (T637): references that name another book (`[Book2]Sheet1!B3`) follow that book's inserted and
//! deleted rows, its column and sheet renames and deleted columns (`#REF!`), and the book's own rename, as references
//! inside a book follow its edits.

use crate::cell_links::{CellSet, Value, write_result};
use crate::column::ColumnData;
use crate::formula::SheetHost;
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError, Window};
use serde::{Deserialize, Serialize};

/// A cell formula: the cell of `column` at `row` (0-based) shows `formula` (without the `=`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellFormula {
    pub column: ColumnId,
    pub row: usize,
    pub formula: String,
    /// What the formula last put into the cell, to tell when something else wrote into it (T821).
    #[serde(skip)]
    pub(crate) shown: crate::cell_writes::Shown,
}

impl CellFormula {
    pub fn new(column: ColumnId, row: usize, formula: impl Into<String>) -> Self {
        CellFormula { column, row, formula: formula.into(), shown: Default::default() }
    }
}

/// `formula` with its spreadsheet references written as column formula references. `has_column(sheet, name)` says
/// whether a sheet (`None` the formula's own) has a column of that short name; `book` is the workbook's name.
pub fn translate(formula: &str, book: &str, has_column: &dyn Fn(Option<&str>, &str) -> bool) -> String {
    translate_with_books(formula, book, has_column, &|_, _, _| None)
}

/// [`translate`] with references to other workbooks (T632): `other(book, sheet, column)` gives the book's own name
/// when a workbook of that short name (any case) has a sheet of that name with a column of that short name.
pub fn translate_with_books(
    formula: &str,
    book: &str,
    has_column: &dyn Fn(Option<&str>, &str) -> bool,
    other: &dyn Fn(&str, &str, &str) -> Option<String>,
) -> String {
    let formula = strip_dollars(formula);
    let chars: Vec<char> = formula.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut quoted = false;
    let word = |c: char| c.is_alphanumeric() || c == '_';
    // A reference at `i`: capital letters then digits; returns (letters, row, end).
    let reference = |i: usize| -> Option<(String, usize, usize)> {
        if i > 0 && (word(chars[i - 1]) || chars[i - 1] == '$') {
            return None;
        }
        let mut k = i;
        while k < chars.len() && chars[k].is_ascii_uppercase() {
            k += 1;
        }
        let letters_end = k;
        while k < chars.len() && chars[k].is_ascii_digit() {
            k += 1;
        }
        if letters_end == i || k == letters_end || (k < chars.len() && (word(chars[k]) || chars[k] == '(')) {
            return None;
        }
        let row: usize = chars[letters_end..k].iter().collect::<String>().parse().ok()?;
        (row >= 1).then(|| (chars[i..letters_end].iter().collect(), row, k))
    };
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted {
            // `sum(` is the total in a cell, as in a spreadsheet (in a column formula it is Origin's running sum).
            let at_word_start = i == 0 || !word(chars[i - 1]);
            if at_word_start
                && chars.len() >= i + 4
                && chars[i..i + 3].iter().collect::<String>().eq_ignore_ascii_case("sum")
                && chars[i + 3] == '('
            {
                out.push_str("total(");
                i += 4;
                continue;
            }
            // `[Book2]Sheet1!B3` (T632): a workbook's short name in brackets, a sheet name, `!`, a reference.
            let book_ref = (|| {
                if c != '[' || (i > 0 && word(chars[i - 1])) {
                    return None;
                }
                let close = (i + 1..chars.len())
                    .take_while(|&k| word(chars[k]) || chars[k] == ']')
                    .find(|&k| chars[k] == ']')?;
                let other_book: String = chars[i + 1..close].iter().collect();
                let bang = (close + 1..chars.len())
                    .take_while(|&k| word(chars[k]) || chars[k] == '!')
                    .find(|&k| chars[k] == '!')?;
                let sheet: String = chars[close + 1..bang].iter().collect();
                if other_book.is_empty() || sheet.is_empty() {
                    return None;
                }
                let (letters, row, end) = reference(bang + 1)?;
                let name = other(&other_book, &sheet, &letters)?;
                Some((name, sheet, letters, row, end))
            })();
            if let Some((name, sheet, letters, row, end)) = book_ref {
                let (rows_text, end) = match range_end(&chars, end, &reference, &letters) {
                    Some((last, end)) => (format!("{row}:{last}"), end),
                    None => (rows(row, row), end),
                };
                out.push_str(&format!("[{name}]{sheet}!col({letters})[{rows_text}]"));
                i = end;
                continue;
            }
            // `Sheet2!B3`: a sheet name, `!`, a reference.
            let sheet_ref = (|| {
                if i > 0 && word(chars[i - 1]) {
                    return None;
                }
                let bang =
                    (i..chars.len()).take_while(|&k| word(chars[k]) || chars[k] == '!').find(|&k| chars[k] == '!')?;
                let sheet: String = chars[i..bang].iter().collect();
                if sheet.is_empty() {
                    return None;
                }
                let (letters, row, end) = reference(bang + 1)?;
                has_column(Some(&sheet), &letters).then_some((sheet, letters, row, end))
            })();
            if let Some((sheet, letters, row, end)) = sheet_ref {
                // An explicit range stays a range even over one row (`sum(A1:A1)`).
                let (rows_text, end) = match range_end(&chars, end, &reference, &letters) {
                    Some((last, end)) => (format!("{row}:{last}"), end),
                    None => (rows(row, row), end),
                };
                out.push_str(&format!("[{book}]{sheet}!col({letters})[{rows_text}]"));
                i = end;
                continue;
            }
            if let Some((letters, row, end)) = reference(i).filter(|(l, _, _)| has_column(None, l)) {
                let (rows_text, end) = match range_end(&chars, end, &reference, &letters) {
                    Some((last, end)) => (format!("{row}:{last}"), end),
                    None => (rows(row, row), end),
                };
                out.push_str(&format!("col({letters})[{rows_text}]"));
                i = end;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `formula` without the `$` markers of its references (`$A$1` is `A1`); a `$` before anything but a capital
/// letter or a digit (`col(A)$`, `$(...)`), after `)`, or inside quotes stays.
fn strip_dollars(formula: &str) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let mut out = String::new();
    let mut quoted = false;
    for (i, &c) in chars.iter().enumerate() {
        if c == '"' {
            quoted = !quoted;
        }
        let marker = c == '$'
            && !quoted
            && chars.get(i + 1).is_some_and(|n| n.is_ascii_uppercase() || n.is_ascii_digit())
            && (i == 0 || chars[i - 1] != ')');
        if !marker {
            out.push(c);
        }
    }
    out
}

/// `formula` with the row number of each reference moved by `offset` (Fill Down), except where `$` stands before
/// the row. `has_column(name)` says whether the formula's sheet has a column of that short name; a reference that
/// names its sheet (`Sheet2!E1`, `Sheet2!E1:E3`) moves without that question, as its column is the other sheet's.
pub fn shift_rows(formula: &str, offset: i64, has_column: &dyn Fn(&str) -> bool) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut i = 0;
    let mut quoted = false;
    // Where the last reference with a sheet name ended: the other end of its range follows after a `:`.
    let mut sheet_end = None;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        let starts = !quoted && (i == 0 || !(word(chars[i - 1]) || chars[i - 1] == '$'));
        if starts {
            let named = i > 1 && chars[i - 1] == '!' && word(chars[i - 2])
                || i > 0 && chars[i - 1] == ':' && sheet_end == Some(i - 1);
            // [$]LETTERS[$]DIGITS, not followed by a word character or `(`.
            let mut k = i;
            let col_abs = chars.get(k) == Some(&'$');
            if col_abs {
                k += 1;
            }
            let l0 = k;
            while k < chars.len() && chars[k].is_ascii_uppercase() {
                k += 1;
            }
            let letters: String = chars[l0..k].iter().collect();
            let row_abs = chars.get(k) == Some(&'$');
            if row_abs {
                k += 1;
            }
            let d0 = k;
            while k < chars.len() && chars[k].is_ascii_digit() {
                k += 1;
            }
            let ends = k == chars.len() || !(word(chars[k]) || chars[k] == '(');
            if !letters.is_empty() && k > d0 && ends && (named || has_column(&letters)) {
                if named {
                    sheet_end = Some(k);
                }
                let row: i64 = chars[d0..k].iter().collect::<String>().parse().unwrap_or(1);
                // T492: a relative row moved above row 1 names no cell (as a column moved off the sheet does).
                let row = if row_abs { row } else { row + offset };
                if row < 1 {
                    out.push_str("#REF!");
                } else {
                    out.push_str(&format!(
                        "{}{letters}{}{row}",
                        if col_abs { "$" } else { "" },
                        if row_abs { "$" } else { "" }
                    ));
                }
                i = k;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `formula` with each reference's column moved `offset` places along its sheet's column order (Fill Right, T630).
/// `order(sheet)` gives the short names of the named sheet's columns in order (`None` for the formula's own sheet);
/// a reference whose column is not in that order stays as written.
pub fn shift_columns(formula: &str, offset: i64, order: &dyn Fn(Option<&str>) -> Option<Vec<String>>) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let spells = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_uppercase());
    let moved = |sheet: Option<&str>, letters: &str, abs: bool| -> Option<Option<String>> {
        // Some(Some(new)): moved; Some(None): moved off the sheet; None: not a column of that sheet.
        let names = order(sheet)?;
        let at = names.iter().position(|n| n == letters)?;
        if abs {
            return Some(Some(letters.to_string()));
        }
        let to = at as i64 + offset;
        Some((0..names.len() as i64).contains(&to).then(|| names[to as usize].clone()).filter(|n| spells(n)))
    };
    let text = |abs: bool, letters: &str, row_abs: bool, row: usize| {
        format!("{}{letters}{}{row}", if abs { "$" } else { "" }, if row_abs { "$" } else { "" })
    };
    let mut out = String::new();
    let mut i = 0;
    let mut quoted = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && (i == 0 || !(word(chars[i - 1]) || chars[i - 1] == '$')) {
            let (sheet, at) = sheet_before(&chars, i);
            if let Some((ca, letters, ra, row, end)) = reference_at(&chars, at) {
                let range = (chars.get(end) == Some(&':'))
                    .then(|| reference_at(&chars, end + 1))
                    .flatten()
                    .filter(|(_, l2, _, r2, _)| *l2 == letters && *r2 >= row);
                let stop = range.as_ref().map_or(end, |r| r.4);
                // T632: another workbook's reference (after `]`) stays as written.
                let other_book = i > 0 && chars[i - 1] == ']';
                match if other_book { None } else { moved(sheet.as_deref(), &letters, ca) } {
                    None => out.extend(&chars[i..stop]),
                    Some(None) => out.push_str("#REF!"),
                    Some(Some(new)) => {
                        if let Some(s) = &sheet {
                            out.push_str(s);
                            out.push('!');
                        }
                        out.push_str(&text(ca, &new, ra, row));
                        if let Some((ca2, _, ra2, row2, _)) = range {
                            out.push(':');
                            out.push_str(&text(ca2, &new, ra2, row2));
                        }
                    }
                }
                i = stop;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// One reference that names a book (T637): `[book]sheet!` and the reference after it.
struct BookRef {
    book: String,
    sheet: String,
    col_abs: bool,
    letters: String,
    row_abs: bool,
    row: usize,
    /// The end of a range `A1:A5` of the same column: its `$` markers and its row.
    range: Option<(bool, bool, usize)>,
}

impl BookRef {
    fn text(&self, book: &str, sheet: &str, letters: &str, row: usize, row2: Option<usize>) -> String {
        let cell = |abs: bool, ra: bool, r: usize| {
            format!("{}{letters}{}{r}", if abs { "$" } else { "" }, if ra { "$" } else { "" })
        };
        let mut out = format!("[{book}]{sheet}!{}", cell(self.col_abs, self.row_abs, row));
        if let (Some((ca2, ra2, _)), Some(r2)) = (self.range, row2) {
            out.push(':');
            out.push_str(&cell(ca2, ra2, r2));
        }
        out
    }
}

/// `formula` with every book-naming reference passed to `f`, which gives its new text or `None` to keep it (T637).
fn each_book_reference(formula: &str, f: &mut dyn FnMut(&BookRef) -> Option<String>) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut i = 0;
    let mut quoted = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && c == '[' && (i == 0 || !word(chars[i - 1])) {
            let parsed = (|| {
                let close = (i + 1..chars.len())
                    .take_while(|&k| word(chars[k]) || chars[k] == ']')
                    .find(|&k| chars[k] == ']')?;
                let bang = (close + 1..chars.len())
                    .take_while(|&k| word(chars[k]) || chars[k] == '!')
                    .find(|&k| chars[k] == '!')?;
                let (book, sheet): (String, String) =
                    (chars[i + 1..close].iter().collect(), chars[close + 1..bang].iter().collect());
                if book.is_empty() || sheet.is_empty() {
                    return None;
                }
                let (ca, letters, ra, row, end) = reference_at(&chars, bang + 1)?;
                let range = (chars.get(end) == Some(&':'))
                    .then(|| reference_at(&chars, end + 1))
                    .flatten()
                    .filter(|(_, l2, _, r2, _)| *l2 == letters && *r2 >= row);
                let stop = range.as_ref().map_or(end, |r| r.4);
                let r = BookRef {
                    book,
                    sheet,
                    col_abs: ca,
                    letters,
                    row_abs: ra,
                    row,
                    range: range.map(|(ca2, _, ra2, r2, _)| (ca2, ra2, r2)),
                };
                Some((r, stop))
            })();
            if let Some((r, stop)) = parsed {
                match f(&r) {
                    Some(text) => out.push_str(&text),
                    None => out.extend(&chars[i..stop]),
                }
                i = stop;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `formula` with its references to the cells of `names` in sheet `sheet` of book `book` (any case) moved for
/// `edit` in that book (T637); a deleted cell, or a range all of whose rows were deleted, becomes `#REF!`.
pub(crate) fn move_book_references(formula: &str, edit: &RowEdit, book: &str, sheet: &str, names: &[String]) -> String {
    each_book_reference(formula, &mut |r| {
        if !(r.book.eq_ignore_ascii_case(book) && r.sheet.eq_ignore_ascii_case(sheet) && names.contains(&r.letters)) {
            return None;
        }
        Some(match r.range {
            Some((_, _, row2)) => match edit.range(r.row, row2) {
                Some((f, l)) => r.text(&r.book, &r.sheet, &r.letters, f, Some(l)),
                None => "#REF!".to_string(),
            },
            None => match edit.row(r.row) {
                Some(row) => r.text(&r.book, &r.sheet, &r.letters, row, None),
                None => "#REF!".to_string(),
            },
        })
    })
}

/// `formula` with the references to book `book` (any case), in sheet `sheet` and column `letters` where given,
/// rewritten to the new column, sheet or book name where given (T637); names a reference cannot spell give `#REF!`.
pub(crate) fn rename_book_references(
    formula: &str,
    book: &str,
    sheet: Option<&str>,
    letters: Option<&str>,
    to: (Option<&str>, Option<&str>, Option<&str>),
) -> String {
    let (to_letters, to_sheet, to_book) = to;
    let word = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_');
    let broken = to_letters.is_some_and(|l| l.is_empty() || !l.chars().all(|c| c.is_ascii_uppercase()))
        || to_sheet.is_some_and(|s| !word(s))
        || to_book.is_some_and(|b| !word(b));
    each_book_reference(formula, &mut |r| {
        let hit = r.book.eq_ignore_ascii_case(book)
            && sheet.is_none_or(|s| r.sheet.eq_ignore_ascii_case(s))
            && letters.is_none_or(|l| r.letters == l);
        if !hit {
            return None;
        }
        if broken {
            return Some("#REF!".to_string());
        }
        let row2 = r.range.map(|(_, _, r2)| r2);
        Some(r.text(
            to_book.unwrap_or(&r.book),
            to_sheet.unwrap_or(&r.sheet),
            to_letters.unwrap_or(&r.letters),
            r.row,
            row2,
        ))
    })
}

/// A change of a sheet's rows that references to its cells follow (T491); rows from 0.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RowEdit {
    /// `count` rows inserted before row `at`.
    Insert { at: usize, count: usize },
    /// These rows deleted.
    Delete(std::ops::Range<usize>),
}

impl RowEdit {
    /// Where the row numbered `r` (from 1) goes; `None` when it was deleted.
    pub(crate) fn row(&self, r: usize) -> Option<usize> {
        match self {
            RowEdit::Insert { at, count } => Some(if r > *at { r + count } else { r }),
            RowEdit::Delete(d) if r <= d.start => Some(r),
            RowEdit::Delete(d) if r > d.end => Some(r - d.len()),
            RowEdit::Delete(_) => None,
        }
    }

    /// Where the range of rows `first..=last` (from 1) goes: rows inserted inside it make it longer, deleted rows
    /// shorter; `None` when every row of it was deleted.
    fn range(&self, first: usize, last: usize) -> Option<(usize, usize)> {
        match self {
            RowEdit::Insert { .. } => Some((self.row(first)?, self.row(last)?)),
            RowEdit::Delete(d) => {
                let f = self.row(first).unwrap_or(d.start + 1);
                let l = self.row(last).unwrap_or(d.start);
                (l >= f && l >= 1).then_some((f, l))
            }
        }
    }
}

/// A reference `[$]LETTERS[$]DIGITS` at `i` (not inside a word, not followed by a word character or `(`): whether
/// `$` stands before the letters, the letters, whether `$` stands before the row, the row (from 1) and its end.
fn reference_at(chars: &[char], i: usize) -> Option<(bool, String, bool, usize, usize)> {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    if i > 0 && (word(chars[i - 1]) || chars[i - 1] == '$') {
        return None;
    }
    let mut k = i;
    let col_abs = chars.get(k) == Some(&'$');
    k += usize::from(col_abs);
    let l0 = k;
    while k < chars.len() && chars[k].is_ascii_uppercase() {
        k += 1;
    }
    let letters: String = chars[l0..k].iter().collect();
    let row_abs = chars.get(k) == Some(&'$');
    k += usize::from(row_abs);
    let d0 = k;
    while k < chars.len() && chars[k].is_ascii_digit() {
        k += 1;
    }
    if letters.is_empty() || k == d0 || (k < chars.len() && (word(chars[k]) || chars[k] == '(')) {
        return None;
    }
    let row: usize = chars[d0..k].iter().collect::<String>().parse().ok()?;
    (row >= 1).then_some((col_abs, letters, row_abs, row, k))
}

/// The sheet name of a `Sheet!` at `i`, if there is one, and where the reference after it starts. The `!` of `!=`
/// names no sheet (`A1!=0` compares A1, T492).
fn sheet_before(chars: &[char], i: usize) -> (Option<String>, usize) {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let bang = (i..chars.len()).find(|&k| !word(chars[k])).filter(|&k| k > i && chars[k] == '!');
    match bang {
        Some(b) if chars.get(b + 1) != Some(&'=') => (Some(chars[i..b].iter().collect()), b + 1),
        _ => (None, i),
    }
}

/// `formula` with its references to moved cells rewritten for `edit` (T491). `moved(sheet, letters)` says whether
/// the column of that short name (in the sheet named, `None` the formula's own) is one whose rows changed. A
/// reference to a deleted cell, or a range all of whose rows were deleted, becomes `#REF!`.
pub(crate) fn move_references(formula: &str, edit: &RowEdit, moved: &dyn Fn(Option<&str>, &str) -> bool) -> String {
    let chars: Vec<char> = formula.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let text = |abs: bool, letters: &str, row_abs: bool, row: usize| {
        format!("{}{letters}{}{row}", if abs { "$" } else { "" }, if row_abs { "$" } else { "" })
    };
    let mut out = String::new();
    let mut i = 0;
    let mut quoted = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && (i == 0 || !(word(chars[i - 1]) || chars[i - 1] == '$')) {
            // An optional `Sheet!` before the reference.
            let (sheet, at) = sheet_before(&chars, i);
            // T632: a sheet named after `]` is another workbook's; its references are not this book's to move.
            let other_book = i > 0 && chars[i - 1] == ']';
            if let Some((ca, letters, ra, row, end)) = reference_at(&chars, at)
                && !other_book
                && moved(sheet.as_deref(), &letters)
            {
                let prefix = sheet.as_ref().map(|s| format!("{s}!")).unwrap_or_default();
                // A range of the same column: `A1:A5`.
                let range = (chars.get(end) == Some(&':'))
                    .then(|| reference_at(&chars, end + 1))
                    .flatten()
                    .filter(|(_, l2, _, r2, _)| *l2 == letters && *r2 >= row);
                match range {
                    Some((ca2, _, ra2, row2, end2)) => {
                        match edit.range(row, row2) {
                            Some((f, l)) => out.push_str(&format!(
                                "{prefix}{}:{}",
                                text(ca, &letters, ra, f),
                                text(ca2, &letters, ra2, l)
                            )),
                            None => out.push_str("#REF!"),
                        }
                        i = end2;
                    }
                    None => {
                        match edit.row(row) {
                            Some(r) => out.push_str(&format!("{prefix}{}", text(ca, &letters, ra, r))),
                            None => out.push_str("#REF!"),
                        }
                        i = end;
                    }
                }
                continue;
            }
            // Not a moved reference: copy the sheet name and the reference as they are.
            if let Some((.., end)) = reference_at(&chars, at) {
                out.extend(&chars[i..end]);
                i = end;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `formula` with every reference that `matches(sheet, letters)` (the sheet as written, `None` for none) rewritten
/// (T629): its column to `to_letters` and its sheet prefix to `to_sheet` where given. A range `A1:A5` is rewritten as
/// one reference. Names a reference cannot spell (see the module notes) make it `#REF!`.
pub(crate) fn rename_references(
    formula: &str,
    matches: &dyn Fn(Option<&str>, &str) -> bool,
    to_letters: Option<&str>,
    to_sheet: Option<&str>,
) -> String {
    let spells_column = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_uppercase());
    let spells_sheet = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_');
    let broken = to_letters.is_some_and(|l| !spells_column(l)) || to_sheet.is_some_and(|s| !spells_sheet(s));
    let chars: Vec<char> = formula.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let text = |abs: bool, letters: &str, row_abs: bool, row: usize| {
        format!("{}{letters}{}{row}", if abs { "$" } else { "" }, if row_abs { "$" } else { "" })
    };
    let mut out = String::new();
    let mut i = 0;
    let mut quoted = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && (i == 0 || !(word(chars[i - 1]) || chars[i - 1] == '$')) {
            let (sheet, at) = sheet_before(&chars, i);
            if let Some((ca, letters, ra, row, end)) = reference_at(&chars, at) {
                let range = (chars.get(end) == Some(&':'))
                    .then(|| reference_at(&chars, end + 1))
                    .flatten()
                    .filter(|(_, l2, _, r2, _)| *l2 == letters && *r2 >= row);
                let stop = range.as_ref().map_or(end, |r| r.4);
                // T632: another workbook's reference (after `]`) is never this book's.
                let other_book = i > 0 && chars[i - 1] == ']';
                if !other_book && matches(sheet.as_deref(), &letters) {
                    if broken {
                        out.push_str("#REF!");
                    } else {
                        let new_letters = to_letters.unwrap_or(&letters);
                        if let Some(s) = to_sheet.or(sheet.as_deref()) {
                            out.push_str(s);
                            out.push('!');
                        }
                        out.push_str(&text(ca, new_letters, ra, row));
                        if let Some((ca2, _, ra2, row2, _)) = range {
                            out.push(':');
                            out.push_str(&text(ca2, new_letters, ra2, row2));
                        }
                    }
                } else {
                    out.extend(&chars[i..stop]);
                }
                i = stop;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// Spreadsheet function names that differ in Argos's cell formulas (T499; `AVERAGE` T492), any case. `INT` is left
/// alone: Argos has a function of that name (it truncates). `MOD` is `rmod2`, as in the Excel import (T785): Origin's
/// `mod` takes whole numbers and keeps the dividend's sign.
const SPREADSHEET_NAMES: [(&str, &str); 9] = [
    ("average", "mean"),
    ("stdev", "sd"),
    ("stdev.s", "sd"),
    ("stdevp", "stddevp"),
    ("stdev.p", "stddevp"),
    ("var.s", "var"),
    ("power", "pow"),
    ("trunc", "int"),
    ("mod", "rmod2"),
];

/// Excel's AND, OR, NOT and COUNT (T464, T499) in Argos's spelling: `AND(a, b)` is `((a)&&(b))`, `OR` the same with
/// `||`, `NOT(a)` is `(!(a))`, and `COUNT` of a range is `count(range,1)`, the numbers of the range (several ranges
/// are added). The other text stays as it is, quoted text too. `None` when one of these calls has an argument
/// Argos cannot read the same way: no argument, an empty one, a range or a bare cell reference among the arguments
/// of AND or OR (Excel skips blank and text cells there), and for COUNT anything but ranges in one column (a single
/// cell is refused, so that it is not counted as Argos counts a cell). Nesting deeper than [`MAX_NESTING`] is refused.
pub fn spreadsheet_calls(formula: &str) -> Option<String> {
    calls_at(formula, false, 0)
}

/// [`spreadsheet_calls`] for pasted text, which can also be a formula of Argos: its own calls of `count` (see
/// [`is_own_count`]) stay as they are.
fn pasted_calls(formula: &str) -> Option<String> {
    calls_at(formula, true, 0)
}

/// The deepest nesting of AND, OR, NOT and COUNT that is read: Excel's own limit of 64 levels. Deeper text is refused,
/// so that the rewrite cannot overflow the stack.
pub const MAX_NESTING: usize = 64;

/// [`spreadsheet_calls`], or with `own` [`pasted_calls`], for the arguments nested `depth` calls deep.
fn calls_at(formula: &str, own: bool, depth: usize) -> Option<String> {
    if depth > MAX_NESTING {
        return None;
    }
    let chars: Vec<char> = formula.chars().collect();
    let word = |c: char| c.is_alphanumeric() || matches!(c, '_' | '.');
    let mut out = String::new();
    let mut i = 0;
    let mut quoted = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if quoted || c == '"' || !word(c) {
            out.push(c);
            i += 1;
            continue;
        }
        let mut k = i;
        while k < chars.len() && word(chars[k]) {
            k += 1;
        }
        let name: String = chars[i..k].iter().collect::<String>().to_ascii_uppercase();
        let open = (k..chars.len()).find(|&j| !chars[j].is_whitespace());
        match open {
            Some(open) if chars[open] == '(' && matches!(name.as_str(), "AND" | "OR" | "NOT" | "COUNT") => {
                let (args, end) = call_args(&chars, open)?;
                if own && name == "COUNT" && is_own_count(chars[i] == 'c', &args) {
                    let args: Option<Vec<String>> = args.iter().map(|a| calls_at(a, own, depth + 1)).collect();
                    out.extend(&chars[i..=open]);
                    out.push_str(&args?.join(","));
                    out.push(')');
                } else {
                    out.push_str(&rewrite_call(&name, &args, own, depth)?);
                }
                i = end;
            }
            _ => {
                out.extend(&chars[i..k]);
                i = k;
            }
        }
    }
    Some(out)
}

/// The arguments of the call whose `(` is at `open`, as text (split at commas outside quotes and parentheses), and
/// the index after its `)`. No argument for `()`. `None` when the parentheses do not close.
pub fn call_args(chars: &[char], open: usize) -> Option<(Vec<String>, usize)> {
    let (mut args, mut cur) = (Vec::new(), String::new());
    let (mut depth, mut quoted) = (0usize, false);
    let mut i = open + 1;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        } else if !quoted {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => {
                    if !(args.is_empty() && cur.trim().is_empty()) {
                        args.push(cur);
                    }
                    return Some((args, i + 1));
                }
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    args.push(std::mem::take(&mut cur));
                    i += 1;
                    continue;
                }
                _ => {}
            }
        }
        cur.push(c);
        i += 1;
    }
    None
}

/// Whether the text has a `:` outside quotes and parentheses (a range).
fn has_top_colon(text: &str) -> bool {
    let (mut depth, mut quoted) = (0usize, false);
    for c in text.chars() {
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ':' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

/// A bare cell reference or range (`A1`, `$A$1:B2`): only capitals, digits, `$` and `:`, with a letter. Functions and
/// names are written in lower case by Argos, so they do not count here.
fn is_bare_reference(text: &str) -> bool {
    let t = text.trim();
    t.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || matches!(c, '$' | ':'))
        && t.chars().any(|c| c.is_ascii_uppercase())
}

/// `$?LETTERS$?ROW` (an Excel cell reference): its letters in capitals and its row, or `None`.
fn plain_reference(text: &str) -> Option<(String, usize)> {
    let t = text.trim().trim_start_matches('$');
    let letters: String = t.chars().take_while(|c| c.is_ascii_alphabetic()).collect();
    let rest = t[letters.len()..].trim_start_matches('$');
    if letters.is_empty() || rest.is_empty() || !rest.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    Some((letters.to_ascii_uppercase(), rest.parse().ok()?))
}

/// Whether a call of `count` with these arguments is Argos's own and not Excel's COUNT (T499): of a column
/// (`count(col(A))`, also with an option), or, in the small letters Argos writes (`small`), with an option that is a
/// number (`count(A1:A3, 2)`) or of a name alone. `COUNT(A1:A3,2)` in capitals is Excel's, which counts the 2 too.
fn is_own_count(small: bool, args: &[String]) -> bool {
    let column = |a: &String| a.to_ascii_lowercase().contains("col(");
    let option = |a: &String| a.trim().parse::<f64>().is_ok();
    let name = |a: &String| !a.trim().is_empty() && a.trim().chars().all(|c| c.is_alphabetic() || c == '_');
    match args {
        [of] => column(of) || small && name(of),
        [of, how] => option(how) && (column(of) || small && !option(of)),
        _ => false,
    }
}

/// The call of AND, OR, NOT or COUNT (upper case `name`) with these arguments in Argos's spelling (see
/// [`spreadsheet_calls`]; `own` as in [`calls_at`]).
fn rewrite_call(name: &str, args: &[String], own: bool, depth: usize) -> Option<String> {
    if args.is_empty() {
        return None;
    }
    match name {
        "NOT" => {
            let [arg] = args else { return None };
            if arg.trim().is_empty() || has_top_colon(arg) {
                return None;
            }
            Some(format!("(!({}))", calls_at(arg, own, depth + 1)?))
        }
        "AND" | "OR" => {
            let op = if name == "AND" { "&&" } else { "||" };
            let parts = args
                .iter()
                .map(|arg| {
                    if arg.trim().is_empty() || has_top_colon(arg) || is_bare_reference(arg) {
                        return None;
                    }
                    Some(format!("({})", calls_at(arg, own, depth + 1)?))
                })
                .collect::<Option<Vec<String>>>()?;
            Some(format!("({})", parts.join(op)))
        }
        _ => {
            let counts = args
                .iter()
                .map(|arg| {
                    let (first, last) = arg.trim().split_once(':')?;
                    let ((c1, _), (c2, _)) = (plain_reference(first)?, plain_reference(last)?);
                    (c1 == c2).then(|| format!("count({}:{},1)", first.trim(), last.trim()))
                })
                .collect::<Option<Vec<String>>>()?;
            Some(if let [one] = counts.as_slice() { one.clone() } else { format!("({})", counts.join("+")) })
        }
    }
}

/// A spreadsheet formula in the spelling of Argos's cell formulas (T492, T499): the function names of
/// [`SPREADSHEET_NAMES`] replaced, `PI()` written `pi`, the comparisons `=` and `<>` written `==` and `!=`; other
/// names are the same in both (any case: IF, MEDIAN, VAR, SQRT ...), text in quotes stays.
pub fn spreadsheet_names(formula: &str) -> String {
    let formula = pasted_calls(formula).unwrap_or_else(|| formula.to_string());
    let chars: Vec<char> = formula.chars().collect();
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let mut out = String::new();
    let mut i = 0;
    let mut quoted = false;
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            quoted = !quoted;
        }
        if !quoted && c == '<' && chars.get(i + 1) == Some(&'>') {
            out.push_str("!=");
            i += 2;
            continue;
        }
        // A lone `=` (not part of `==`, `<=`, `>=`, `!=`) is a comparison.
        if !quoted
            && c == '='
            && chars.get(i + 1) != Some(&'=')
            && (i == 0 || !matches!(chars[i - 1], '<' | '>' | '!' | '='))
        {
            out.push_str("==");
            i += 1;
            continue;
        }
        if !quoted && c.is_alphabetic() && (i == 0 || !word(chars[i - 1])) {
            let mut k = i;
            while k < chars.len() && word(chars[k]) {
                k += 1;
            }
            // `STDEV.S`: a dotted spreadsheet name.
            if chars.get(k) == Some(&'.') && chars.get(k + 1).is_some_and(|c| c.is_alphabetic()) {
                let mut e = k + 1;
                while e < chars.len() && word(chars[e]) {
                    e += 1;
                }
                let dotted: String = chars[i..e].iter().collect();
                if SPREADSHEET_NAMES.iter().any(|(n, _)| dotted.eq_ignore_ascii_case(n)) {
                    k = e;
                }
            }
            let name: String = chars[i..k].iter().collect();
            let mut after = k;
            while chars.get(after).is_some_and(|c| c.is_whitespace()) {
                after += 1;
            }
            if chars.get(after) == Some(&'(') {
                if let Some((_, argos)) = SPREADSHEET_NAMES.iter().find(|(n, _)| name.eq_ignore_ascii_case(n)) {
                    out.push_str(argos);
                    i = k;
                    continue;
                }
                let mut close = after + 1;
                while chars.get(close).is_some_and(|c| c.is_whitespace()) {
                    close += 1;
                }
                if name.eq_ignore_ascii_case("pi") && chars.get(close) == Some(&')') {
                    out.push_str("pi");
                    i = close + 1;
                    continue;
                }
            }
            out.extend(&chars[i..k]);
            i = k;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

/// `row` or `first:last`.
fn rows(first: usize, last: usize) -> String {
    if first == last { first.to_string() } else { format!("{first}:{last}") }
}

/// The end of a range `A1:A5` after its first reference ends at `end`: the last row and where the range ends.
fn range_end(
    chars: &[char],
    end: usize,
    reference: &dyn Fn(usize) -> Option<(String, usize, usize)>,
    letters: &str,
) -> Option<(usize, usize)> {
    if chars.get(end) != Some(&':') {
        return None;
    }
    let (l2, row2, end2) = reference(end + 1)?;
    (l2 == letters).then_some((row2, end2))
}

impl crate::worksheet::Worksheet {
    /// Gives the formula cells the columns' new ids (`None` drops a cell's formula), as an importer's workbook gets
    /// fresh ids when it joins a project (T464).
    pub(crate) fn remap_formula_columns(&mut self, map: &dyn Fn(ColumnId) -> Option<ColumnId>) {
        let old = std::mem::take(&mut self.cell_formulas);
        self.cell_formulas = old
            .into_iter()
            .filter_map(|mut f| {
                f.column = map(f.column)?;
                Some(f)
            })
            .collect();
    }

    /// The references of the sheet's formulas to the cells of these columns, for `count` rows inserted before row
    /// `at` (T491). The formula cells themselves move with everything else in a cell (T462, T821).
    pub(crate) fn formulas_follow_inserted_rows(&mut self, columns: &[ColumnId], at: usize, count: usize) {
        self.formulas_follow_rows(columns, &RowEdit::Insert { at, count });
    }

    /// The same for the deleted `rows`.
    pub(crate) fn formulas_follow_deleted_rows(&mut self, columns: &[ColumnId], rows: std::ops::Range<usize>) {
        self.formulas_follow_rows(columns, &RowEdit::Delete(rows));
    }

    /// Rewrites every formula's references to the cells of these columns of this sheet for `edit` (T491).
    fn formulas_follow_rows(&mut self, columns: &[ColumnId], edit: &RowEdit) {
        if self.cell_formulas.is_empty() {
            return;
        }
        let names: Vec<String> =
            self.columns.iter().filter(|c| columns.contains(&c.id)).map(|c| c.short_name.clone()).collect();
        let me = self.name.clone();
        let moved = |sheet: Option<&str>, letters: &str| {
            sheet.is_none_or(|s| s.eq_ignore_ascii_case(&me)) && names.iter().any(|n| n == letters)
        };
        for f in &mut self.cell_formulas {
            f.formula = move_references(&f.formula, edit, &moved);
        }
    }

    /// Rewrites this sheet's references to the cells of these columns of ANOTHER sheet of the book, named `sheet`,
    /// for `edit` there (T629): only references that name that sheet.
    fn formulas_follow_other_sheet(&mut self, sheet: &str, names: &[String], edit: &RowEdit) {
        let moved = |s: Option<&str>, letters: &str| {
            s.is_some_and(|s| s.eq_ignore_ascii_case(sheet)) && names.iter().any(|n| n == letters)
        };
        for f in &mut self.cell_formulas {
            f.formula = move_references(&f.formula, edit, &moved);
        }
    }
}

impl crate::worksheet::Workbook {
    /// [`crate::worksheet::Worksheet::insert_rows`] on sheet `sheet`, and the book's other sheets' references to
    /// those cells follow (T629). Returns how many formula columns were left alone.
    pub fn insert_rows(&mut self, sheet: usize, columns: &[usize], at: usize, count: usize) -> usize {
        let Some(s) = self.sheets.get_mut(sheet) else { return 0 };
        let names: Vec<String> = columns
            .iter()
            .filter_map(|i| s.columns.get(*i))
            .filter(|c| !c.is_locked())
            .map(|c| c.short_name.clone())
            .collect();
        let locked = s.insert_rows(columns, at, count);
        let name = s.name.clone();
        self.others_follow(sheet, &name, &names, &RowEdit::Insert { at, count });
        locked
    }

    /// [`crate::worksheet::Worksheet::delete_rows`] on sheet `sheet`, and the book's other sheets' references to
    /// those cells follow (T629). Returns how many formula columns were left alone.
    pub fn delete_rows(&mut self, sheet: usize, columns: &[usize], rows: std::ops::Range<usize>) -> usize {
        let Some(s) = self.sheets.get_mut(sheet) else { return 0 };
        let names: Vec<String> = columns
            .iter()
            .filter_map(|i| s.columns.get(*i))
            .filter(|c| !c.is_locked())
            .map(|c| c.short_name.clone())
            .collect();
        let locked = s.delete_rows(columns, rows.clone());
        let name = s.name.clone();
        if !rows.is_empty() {
            self.others_follow(sheet, &name, &names, &RowEdit::Delete(rows));
        }
        locked
    }

    fn others_follow(&mut self, sheet: usize, name: &str, names: &[String], edit: &RowEdit) {
        for (i, other) in self.sheets.iter_mut().enumerate() {
            if i != sheet {
                other.formulas_follow_other_sheet(name, names, edit);
            }
        }
    }
}

impl Project {
    /// Every cell formula of every workbook but `except` rewritten by `f` (T637).
    fn rewrite_other_books(&mut self, except: crate::ids::WindowId, f: &dyn Fn(&str) -> String) {
        for w in &mut self.windows {
            if let Window::Workbook(b) = w
                && b.id != except
            {
                for s in &mut b.sheets {
                    for cf in &mut s.cell_formulas {
                        cf.formula = f(&cf.formula);
                    }
                }
            }
        }
    }

    /// Rows inserted in sheet `sheet` of `book` ([`crate::worksheet::Workbook::insert_rows`]); the other books'
    /// references to those cells follow too (T637). Returns how many formula columns were left alone.
    pub fn insert_rows(
        &mut self,
        book: crate::ids::WindowId,
        sheet: usize,
        columns: &[usize],
        at: usize,
        count: usize,
    ) -> usize {
        self.rows_edited(book, sheet, columns, &RowEdit::Insert { at, count })
    }

    /// Rows deleted in sheet `sheet` of `book` ([`crate::worksheet::Workbook::delete_rows`]); the other books'
    /// references to those cells follow too (T637). Returns how many formula columns were left alone.
    pub fn delete_rows(
        &mut self,
        book: crate::ids::WindowId,
        sheet: usize,
        columns: &[usize],
        rows: std::ops::Range<usize>,
    ) -> usize {
        self.rows_edited(book, sheet, columns, &RowEdit::Delete(rows))
    }

    fn rows_edited(&mut self, book: crate::ids::WindowId, sheet: usize, columns: &[usize], edit: &RowEdit) -> usize {
        let Some(b) = self.workbook_mut(book) else { return 0 };
        let book_name = b.name.clone();
        let Some(s) = b.sheets.get(sheet) else { return 0 };
        let sheet_name = s.name.clone();
        let names: Vec<String> = columns
            .iter()
            .filter_map(|i| s.columns.get(*i))
            .filter(|c| !c.is_locked())
            .map(|c| c.short_name.clone())
            .collect();
        let locked = match edit {
            RowEdit::Insert { at, count } => b.insert_rows(sheet, columns, *at, *count),
            RowEdit::Delete(rows) => b.delete_rows(sheet, columns, rows.clone()),
        };
        if !matches!(edit, RowEdit::Delete(r) if r.is_empty()) {
            self.rewrite_other_books(book, &|f| move_book_references(f, edit, &book_name, &sheet_name, &names));
        }
        locked
    }

    /// When workbook `old` is renamed `new` (T637): every cell formula that names it follows.
    pub(crate) fn rename_book_in_cell_formulas(&mut self, old: &str, new: &str) {
        for w in &mut self.windows {
            if let Window::Workbook(b) = w {
                for s in &mut b.sheets {
                    for cf in &mut s.cell_formulas {
                        cf.formula = rename_book_references(&cf.formula, old, None, None, (None, None, Some(new)));
                    }
                }
            }
        }
    }

    /// Rewrites the cell formulas of the book holding `column`: `own` gets the formulas of the column's sheet and
    /// the others those of the other sheets, with the sheet's name (T629).
    fn rewrite_book_formulas(
        &mut self,
        column: ColumnId,
        own: &dyn Fn(&str, &str) -> String,
        other: &dyn Fn(&str, &str) -> String,
    ) {
        let Some((book, sheet, _)) = self.locate(column) else { return };
        let (book, sheet_name) = (book.id, sheet.name.clone());
        let Some(b) = self.workbook_mut(book) else { return };
        for s in &mut b.sheets {
            let mine = s.column(column).is_some();
            for f in &mut s.cell_formulas {
                f.formula = if mine { own(&f.formula, &sheet_name) } else { other(&f.formula, &sheet_name) };
            }
        }
    }

    /// Before these columns are deleted (T629): every cell formula of their books that reads them gets `#REF!` in
    /// place of the reference.
    pub fn break_column_references(&mut self, columns: &[ColumnId]) {
        let gone = RowEdit::Delete(0..usize::MAX);
        for &column in columns {
            let Some(letters) = self.column(column).map(|c| c.short_name.clone()) else { continue };
            let own = |f: &str, sheet: &str| {
                move_references(f, &gone, &|s, l| s.is_none_or(|s| s.eq_ignore_ascii_case(sheet)) && l == letters)
            };
            let other = |f: &str, sheet: &str| {
                move_references(f, &gone, &|s, l| s.is_some_and(|s| s.eq_ignore_ascii_case(sheet)) && l == letters)
            };
            self.rewrite_book_formulas(column, &own, &other);
            // T637: other books' references to it.
            if let Some((b, s, _)) = self.locate(column) {
                let (id, book, sheet) = (b.id, b.name.clone(), s.name.clone());
                let names = [letters.clone()];
                self.rewrite_other_books(id, &|f| move_book_references(f, &gone, &book, &sheet, &names));
            }
        }
    }

    /// Before `column`'s short name becomes `new` (T629): the cell formulas of its book that read it are rewritten
    /// to the new name (`#REF!` when a reference cannot spell it).
    pub fn rename_column_references(&mut self, column: ColumnId, new: &str) {
        let Some(old) = self.column(column).map(|c| c.short_name.clone()) else { return };
        if old == new {
            return;
        }
        let own = |f: &str, sheet: &str| {
            rename_references(f, &|s, l| s.is_none_or(|s| s.eq_ignore_ascii_case(sheet)) && l == old, Some(new), None)
        };
        let other = |f: &str, sheet: &str| {
            rename_references(f, &|s, l| s.is_some_and(|s| s.eq_ignore_ascii_case(sheet)) && l == old, Some(new), None)
        };
        self.rewrite_book_formulas(column, &own, &other);
        // T637: other books' references to it.
        if let Some((b, s, _)) = self.locate(column) {
            let (id, book, sheet) = (b.id, b.name.clone(), s.name.clone());
            self.rewrite_other_books(id, &|f| {
                rename_book_references(f, &book, Some(&sheet), Some(&old), (Some(new), None, None))
            });
        }
    }

    /// When sheet `old` of `book` is renamed `new` (T629): the book's cell formulas that name it are rewritten.
    pub fn rename_sheet_references(&mut self, book: crate::ids::WindowId, old: &str, new: &str) {
        if old == new {
            return;
        }
        let Some(b) = self.workbook_mut(book) else { return };
        let book_name = b.name.clone();
        for s in &mut b.sheets {
            for f in &mut s.cell_formulas {
                f.formula = rename_references(
                    &f.formula,
                    &|s, _| s.is_some_and(|s| s.eq_ignore_ascii_case(old)),
                    None,
                    Some(new),
                );
            }
        }
        // T637: other books' references to the sheet.
        self.rewrite_other_books(book, &|f| {
            rename_book_references(f, &book_name, Some(old), None, (None, Some(new), None))
        });
    }

    /// The formula of a cell, if it has one.
    pub fn cell_formula(&self, column: ColumnId, row: usize) -> Option<&str> {
        let (_, sheet, _) = self.locate(column)?;
        sheet.cell_formulas.iter().find(|f| f.column == column && f.row == row).map(|f| f.formula.as_str())
    }

    /// Gives the cell of `column` at `row` the formula `formula` (without the `=`) and works out every cell formula.
    /// The formula is checked first: one that cannot be read is refused.
    pub fn set_cell_formula(&mut self, column: ColumnId, row: usize, formula: &str) -> Result<(), ProjectError> {
        let src = self.translated(column, formula).ok_or(ProjectError::NoSuchColumn(column))?;
        argos_expr::Expr::parse(&src).map_err(|e| ProjectError::CellFormula(e.to_string()))?;
        let sheet = self.sheet_of_mut(column).ok_or(ProjectError::NoSuchColumn(column))?;
        sheet.cells_written(&[column], Some(row..row + 1));
        sheet.cell_formulas.push(CellFormula::new(column, row, formula.trim()));
        self.refresh_cell_formulas();
        Ok(())
    }

    /// Turns the text cells that begin with `=` in the Text & Numeric columns of `book` into cell formulas and works them
    /// out, which is how a project file of Origin's keeps them (T744). A text that cannot be read as a formula stays a
    /// text; returns how many did.
    pub fn read_cell_formulas(&mut self, book: WindowId) -> usize {
        let Some(sheets) = self.workbook(book).map(|b| &b.sheets) else { return 0 };
        let mut found: Vec<CellFormula> = Vec::new();
        for c in sheets.iter().flat_map(|s| &s.columns) {
            if let ColumnData::Mixed { texts, .. } = &c.data {
                found.extend(texts.iter().filter_map(|(row, t)| {
                    let formula = t.trim().strip_prefix('=')?.trim().to_string();
                    Some(CellFormula::new(c.id, *row, formula))
                }));
            }
        }
        let all = found.len();
        found
            .retain(|f| self.translated(f.column, &f.formula).is_some_and(|src| argos_expr::Expr::parse(&src).is_ok()));
        let left = all - found.len();
        if found.is_empty() {
            return left;
        }
        for f in found {
            if let Some(sheet) = self.sheet_of_mut(f.column) {
                sheet.cell_formulas.push(f);
            }
        }
        self.refresh_cell_formulas();
        left
    }

    /// Fill Down (T455): the formula of the cell of `column` at `row` copied to the rows below it up to `last`
    /// (0-based), each with its relative row numbers shifted by its distance. Returns how many cells were filled.
    pub fn fill_cell_formula_down(&mut self, column: ColumnId, row: usize, last: usize) -> Result<usize, ProjectError> {
        let formula = self.cell_formula(column, row).ok_or(ProjectError::NoCellFormula)?.to_string();
        let (_, sheet, _) = self.locate(column).ok_or(ProjectError::NoSuchColumn(column))?;
        let names: Vec<String> = sheet.columns.iter().map(|c| c.short_name.clone()).collect();
        let has = |n: &str| names.iter().any(|c| c == n);
        let filled: Vec<CellFormula> = (row + 1..=last)
            .map(|r| CellFormula::new(column, r, shift_rows(&formula, (r - row) as i64, &has)))
            .collect();
        let n = filled.len();
        let sheet = self.sheet_of_mut(column).ok_or(ProjectError::NoSuchColumn(column))?;
        sheet.cells_written(&[column], Some(row + 1..last + 1));
        sheet.cell_formulas.extend(filled);
        self.refresh_cell_formulas();
        Ok(n)
    }

    /// Fill Right (T630): the formula of the cell of `column` at `row` copied to the same row of every column on its
    /// right in its sheet, each with its relative columns moved by its distance. Returns how many cells were filled.
    pub fn fill_cell_formula_right(&mut self, column: ColumnId, row: usize) -> Result<usize, ProjectError> {
        let formula = self.cell_formula(column, row).ok_or(ProjectError::NoCellFormula)?.to_string();
        let (book, sheet, _) = self.locate(column).ok_or(ProjectError::NoSuchColumn(column))?;
        let ids: Vec<ColumnId> = sheet.columns.iter().map(|c| c.id).collect();
        let at = ids.iter().position(|c| *c == column).ok_or(ProjectError::NoSuchColumn(column))?;
        let own: Vec<String> = sheet.columns.iter().map(|c| c.short_name.clone()).collect();
        let order = |s: Option<&str>| match s {
            None => Some(own.clone()),
            Some(n) => book
                .sheets
                .iter()
                .find(|x| x.name.eq_ignore_ascii_case(n))
                .map(|x| x.columns.iter().map(|c| c.short_name.clone()).collect()),
        };
        let filled: Vec<CellFormula> = ids[at + 1..]
            .iter()
            .enumerate()
            .map(|(k, c)| CellFormula::new(*c, row, shift_columns(&formula, k as i64 + 1, &order)))
            .collect();
        let n = filled.len();
        let sheet = self.sheet_of_mut(column).ok_or(ProjectError::NoSuchColumn(column))?;
        sheet.cells_written(&ids[at + 1..], Some(row..row + 1));
        sheet.cell_formulas.extend(filled);
        self.refresh_cell_formulas();
        Ok(n)
    }

    /// Fill Block (T633): the formula of the cell of `column` at `row` copied to every other cell of the block from
    /// there to row `last_row` and column `last_column` (of the same sheet, on its right or the same), each with its
    /// relative rows and columns moved by its distance. Returns how many cells were filled.
    pub fn fill_cell_formula_block(
        &mut self,
        column: ColumnId,
        row: usize,
        last_row: usize,
        last_column: ColumnId,
    ) -> Result<usize, ProjectError> {
        let formula = self.cell_formula(column, row).ok_or(ProjectError::NoCellFormula)?.to_string();
        let (book, sheet, _) = self.locate(column).ok_or(ProjectError::NoSuchColumn(column))?;
        let ids: Vec<ColumnId> = sheet.columns.iter().map(|c| c.id).collect();
        let first = ids.iter().position(|c| *c == column).ok_or(ProjectError::NoSuchColumn(column))?;
        let last = ids.iter().position(|c| *c == last_column).ok_or(ProjectError::NoSuchColumn(last_column))?;
        let own: Vec<String> = sheet.columns.iter().map(|c| c.short_name.clone()).collect();
        let has = |n: &str| own.iter().any(|c| c == n);
        let order = |s: Option<&str>| match s {
            None => Some(own.clone()),
            Some(n) => book
                .sheets
                .iter()
                .find(|x| x.name.eq_ignore_ascii_case(n))
                .map(|x| x.columns.iter().map(|c| c.short_name.clone()).collect()),
        };
        let mut filled = Vec::new();
        for (dc, c) in ids.iter().enumerate().take(last.max(first) + 1).skip(first) {
            for r in row..=last_row.max(row) {
                if *c == column && r == row {
                    continue;
                }
                let down = shift_rows(&formula, (r - row) as i64, &has);
                let formula = shift_columns(&down, (dc - first) as i64, &order);
                filled.push(CellFormula::new(*c, r, formula));
            }
        }
        let n = filled.len();
        let sheet = self.sheet_of_mut(column).ok_or(ProjectError::NoSuchColumn(column))?;
        let own = sheet.cell_formulas.iter().find(|f| f.column == column && f.row == row).cloned();
        sheet.cells_written(&ids[first..=last.max(first)], Some(row..last_row.max(row) + 1));
        sheet.cell_formulas.extend(own);
        sheet.cell_formulas.extend(filled);
        self.refresh_cell_formulas();
        Ok(n)
    }

    /// Pasted spreadsheet formulas (T492): each `(column, row, formula, text)` whose formula (without `=`) can be
    /// read, after [`spreadsheet_names`], becomes that cell's formula; the others are written as their pasted `text`,
    /// as typed. Every cell formula is then worked out once. Returns how many became formulas.
    pub fn paste_cell_formulas(&mut self, cells: Vec<(ColumnId, usize, String, String)>) -> usize {
        let mut n = 0;
        for (column, row, formula, text) in cells {
            // A call that cannot be read (a COUNT of one cell, say) would be taken by Argos with another meaning, so
            // such a formula stays text as a whole (T499).
            let calls_read = pasted_calls(&formula).is_some();
            let formula = spreadsheet_names(&formula);
            let readable = calls_read
                && self.translated(column, &formula).is_some_and(|src| argos_expr::Expr::parse(&src).is_ok());
            if readable && let Some(sheet) = self.sheet_of_mut(column) {
                sheet.cells_written(&[column], Some(row..row + 1));
                sheet.cell_formulas.push(CellFormula::new(column, row, formula));
                n += 1;
            } else if let Some(c) = self.column_mut(column) {
                c.set_cell_text(row, &text);
            }
        }
        self.refresh_cell_formulas();
        n
    }

    /// Drops the formula of one cell (typing a value into it); its value stays.
    pub fn drop_cell_formula(&mut self, column: ColumnId, row: usize) -> bool {
        let Some(sheet) = self.sheet_of_mut(column) else { return false };
        let before = sheet.cell_formulas.len();
        sheet.cell_formulas.retain(|f| !(f.column == column && f.row == row));
        before != sheet.cell_formulas.len()
    }

    pub(crate) fn sheet_of_mut(&mut self, column: ColumnId) -> Option<&mut crate::worksheet::Worksheet> {
        self.windows.iter_mut().find_map(|w| match w {
            Window::Workbook(b) => b.sheets.iter_mut().find(|s| s.column(column).is_some()),
            _ => None,
        })
    }

    /// The formula of a cell of `column` as a column formula.
    fn translated(&self, column: ColumnId, formula: &str) -> Option<String> {
        let (book, sheet, _) = self.locate(column)?;
        let has = |other: Option<&str>, name: &str| {
            let s = match other {
                None => Some(sheet),
                Some(n) => book.sheets.iter().find(|s| s.name.eq_ignore_ascii_case(n)),
            };
            s.is_some_and(|s| s.columns.iter().any(|c| c.short_name == name))
        };
        // T632: another workbook's sheet and column.
        let other = |b: &str, sheet: &str, name: &str| {
            let wb = self.workbooks().find(|w| w.name.eq_ignore_ascii_case(b))?;
            let s = wb.sheets.iter().find(|s| s.name.eq_ignore_ascii_case(sheet))?;
            s.columns.iter().any(|c| c.short_name == name).then(|| wb.name.clone())
        };
        Some(translate_with_books(formula, &book.name, &has, &other))
    }

    /// Works out every cell formula of the project and writes the values; true when a cell changed. A formula whose
    /// cell something else wrote into since ends instead. Formulas that read formula cells settle in any order;
    /// those that read themselves, also through others, linked cells and calculated columns, leave their cells as they
    /// are (T821). Linked cells and calculated columns are not written here, [`Project::follow_edit`] does it.
    pub fn refresh_cell_formulas(&mut self) -> bool {
        if !self.has_cell_formulas() {
            return false;
        }
        self.end_formulas_written_over();
        let start = self.clone();
        let (still, moment) = (CellSet::new(), Moment::now());
        // What the formulas read can follow them itself, and then a first value must not start to count up.
        let through = self.has_cell_links() || self.sheets().flat_map(|s| &s.columns).any(|c| c.is_locked());
        let mut changed = CellSet::new();
        let mut settled = false;
        if !through && !self.columns_go_round(&still) {
            (changed, settled) = self.refresh_formulas_except(&still, moment);
        }
        if !settled {
            let formulas: CellSet = self.sheets().flat_map(|s| &s.cell_formulas).map(|f| (f.column, f.row)).collect();
            let mut values = crate::solve::solve(self, &start, &still, moment, through).values;
            values.retain(|(c, row, _)| formulas.contains(&(*c, *row)));
            changed.extend(self.write_cells(values));
        }
        self.note_shown_values();
        !changed.is_empty()
    }

    /// The cell formulas but those of the cells `still`, ready to run; one that cannot be read has none.
    pub(crate) fn readable_formulas(&self, still: &CellSet) -> Vec<(ColumnId, usize, Option<argos_expr::Expr>)> {
        let all = self.sheets().flat_map(|s| &s.cell_formulas).filter(|f| !still.contains(&(f.column, f.row)));
        all.map(|f| {
            let src = self.translated(f.column, &f.formula);
            (f.column, f.row, src.and_then(|src| argos_expr::Expr::parse(&src).ok()))
        })
        .collect()
    }

    /// Works out the cell formulas but those of the cells `still`, in up to ten passes. Returns the cells that
    /// changed and whether the last pass changed none.
    pub(crate) fn refresh_formulas_except(&mut self, still: &CellSet, moment: Moment) -> (CellSet, bool) {
        let mut changed = CellSet::new();
        if !self.has_cell_formulas() {
            return (changed, true);
        }
        let all = self.readable_formulas(still);
        for _ in 0..10 {
            let mut settled = true;
            for (column, row, expr) in &all {
                let value = expr.as_ref().and_then(|e| self.evaluate_cell((*column, *row), e, moment));
                let value = value.unwrap_or(Value::Number(f64::NAN));
                if let Some(c) = self.column_mut(*column)
                    && write_result(c, *row, &value)
                {
                    settled = false;
                    changed.insert((*column, *row));
                }
            }
            if settled {
                return (changed, true);
            }
        }
        (changed, false)
    }

    /// The value of a translated formula, read in `column`'s sheet.
    fn evaluate_cell(
        &self,
        (column, row): (ColumnId, usize),
        expr: &argos_expr::Expr,
        moment: Moment,
    ) -> Option<Value> {
        let host = SheetHost::of_cell(self, column, moment.now)?;
        expr.eval_values_seeded(&host, 1, moment.seed_of(column, row)).ok()?.into_iter().next().map(Value::from)
    }
}

/// The time and the random numbers of one calculation: a formula such as `now()` or `rnd()` has one value in it,
/// however often it is worked out. Each cell has random numbers of its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Moment {
    pub now: f64,
    pub seed: u64,
}

impl Moment {
    pub(crate) fn now() -> Self {
        let now = crate::formula::local_now();
        Moment { now, seed: now.to_bits() }
    }

    /// The seed of the random numbers of one cell.
    pub(crate) fn seed_of(&self, column: ColumnId, row: usize) -> u64 {
        [column.0, row as u64].into_iter().fold(self.seed, |seed, x| {
            let z = (seed ^ x).wrapping_add(0x9E37_79B9_7F4A_7C15);
            let z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        })
    }
}

impl From<argos_expr::Value> for Value {
    fn from(v: argos_expr::Value) -> Self {
        match v {
            argos_expr::Value::Num(x) => Value::Number(x),
            argos_expr::Value::Text(t) => Value::Text(t),
        }
    }
}

/// A column's cells as text, for tests.
#[cfg(test)]
fn texts(p: &Project, c: ColumnId) -> Vec<String> {
    let col = p.column(c).unwrap();
    (0..col.len()).map(|r| crate::indexed::level_text(col, r).unwrap_or_default()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};
    use crate::worksheet::Worksheet;

    #[test]
    fn references_become_column_formula_references() {
        let has = |sheet: Option<&str>, name: &str| ["A", "B", "AB"].contains(&name) && sheet != Some("Nope");
        assert_eq!(translate("B3*2", "Book1", &has), "col(B)[3]*2");
        assert_eq!(translate("sum(A1:A5)/AB2", "Book1", &has), "total(col(A)[1:5])/col(AB)[2]");
        assert_eq!(translate("Sheet2!A1 + 1", "Book1", &has), "[Book1]Sheet2!col(A)[1] + 1");
        assert_eq!(translate("LOG10(A1)", "Book1", &has), "LOG10(col(A)[1])", "a call stays a call");
        assert_eq!(translate("\"A1\" + Z9 + A0", "Book1", &has), "\"A1\" + Z9 + A0", "quotes, no column Z, row 0");
        assert_eq!(translate("$A$1 + A$2 + $B3", "Book1", &has), "col(A)[1] + col(A)[2] + col(B)[3]", "T455");
        assert_eq!(translate("col(A)$ + \"$A1\"", "Book1", &has), "col(A)$ + \"$A1\"", "a text suffix, quotes");
        let cols = |n: &str| ["A", "B"].contains(&n);
        assert_eq!(shift_rows("A1*$A$1 + B$2 + sum(A1:A3)", 2, &cols), "A3*$A$1 + B$2 + sum(A3:A5)");
        assert_eq!(shift_rows("LOG10(A1) + Z1", 1, &cols), "LOG10(A2) + Z1", "a call and an unknown column stay");
    }

    #[test]
    fn a_cell_formula_follows_its_inputs_and_drops_when_typed_over() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        p.set_cell_formula(c, 0, "sum(A1:A3)").unwrap();
        p.set_cell_formula(c, 1, "B1*10").unwrap();
        assert_eq!(texts(&p, c), ["6", "60", ""]);
        assert_eq!(p.cell_formula(c, 1), Some("B1*10"));
        // An input changes: both follow (the second reads the first).
        p.column_mut(a).unwrap().set_cell_text(2, "10");
        p.refresh_cell_formulas();
        assert_eq!(texts(&p, c), ["13", "130", ""]);
        // Another sheet of the book.
        p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("Sheet2"));
        let s2 = p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![7.0])).unwrap();
        p.set_cell_formula(s2, 0, "Sheet1!A1 + 100").unwrap();
        assert_eq!(texts(&p, s2), ["101"]);
        // Saved with the project.
        let back: Project = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(back.cell_formula(c, 0), Some("sum(A1:A3)"));
        // Fill Down (T455): C2 = A2 * $A$1 ... down to row 3.
        let d = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        p.set_cell_formula(d, 0, "A1*$A$1").unwrap();
        assert_eq!(p.fill_cell_formula_down(d, 0, 2).unwrap(), 2);
        assert_eq!(p.cell_formula(d, 2), Some("A3*$A$1"));
        assert_eq!(texts(&p, d), ["1", "2", "10"]);
        // Rows move (T462): a row inserted above moves the formula cell down and its references with their rows
        // (T491); deleting it moves them back.
        let sheet = &mut p.workbook_mut(b).unwrap().sheets[0];
        sheet.insert_rows(&[0, 1, 2], 0, 1);
        assert_eq!(p.cell_formula(d, 3), Some("A4*$A$2"), "row 3 became row 4");
        let sheet = &mut p.workbook_mut(b).unwrap().sheets[0];
        sheet.delete_rows(&[0, 1, 2], 0..1);
        assert_eq!(p.cell_formula(d, 2), Some("A3*$A$1"));
        // Typed over: the value stays, the formula goes.
        assert!(p.drop_cell_formula(c, 0));
        assert!(p.cell_formula(c, 0).is_none());
        assert!(p.set_cell_formula(c, 2, "A1 +* 2").is_err(), "not a formula");
    }

    #[test]
    fn pasted_spreadsheet_formulas_become_cell_formulas() {
        assert_eq!(spreadsheet_names("AVERAGE(A1:A3) + Pi() * average (B1:B2)"), "mean(A1:A3) + pi * mean (B1:B2)");
        // T499: comparisons and more names; Argos's own spelling stays.
        assert_eq!(spreadsheet_names("IF(A1=2, STDEV.S(B1:B3), A1<>3)"), "IF(A1==2, sd(B1:B3), A1!=3)");
        assert_eq!(
            spreadsheet_names("A1==2 + (A1<=1) + (A1>=1) + (A1!=1) + POWER(A1, 2)"),
            "A1==2 + (A1<=1) + (A1>=1) + (A1!=1) + pow(A1, 2)"
        );
        // T785: a spreadsheet's MOD is a remainder of real numbers with the divisor's sign, as in the Excel import.
        assert_eq!(
            spreadsheet_names("\"MOD(1=1)\" + MOD(A1, 2) + rmod(A1, 2) + mod2(A1, 2)"),
            "\"MOD(1=1)\" + rmod2(A1, 2) + rmod(A1, 2) + mod2(A1, 2)"
        );
        assert_eq!(
            spreadsheet_names("\"AVERAGE(x)\" + MYAVERAGE(A1) + SQRT(A1)"),
            "\"AVERAGE(x)\" + MYAVERAGE(A1) + SQRT(A1)"
        );
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![9.0; 3])).unwrap();
        p.set_cell_formula(c, 2, "A1*1000").unwrap();
        // Two rows into B: a formula, a number, Excel names, a formula Argos cannot read (stays as typed text).
        let r = p.paste_text(b, 0, 1, 0, "=A1*10\n5\n=AVERAGE(A1:A3)+PI()-pi").unwrap();
        assert_eq!(r.formulas, 2);
        assert_eq!(p.cell_formula(c, 0), Some("A1*10"));
        assert_eq!(p.cell_formula(c, 1), None);
        assert_eq!(p.cell_formula(c, 2), Some("mean(A1:A3)+pi-pi"), "the old formula of B3 was replaced");
        assert_eq!(texts(&p, c), ["10", "5", "2"]);
        // A pasted value over a formula cell drops the formula; an unreadable formula is pasted as text.
        p.paste_text(b, 0, 1, 0, "7\n=A1 +* 2").unwrap();
        assert_eq!(p.cell_formula(c, 0), None);
        assert_eq!(texts(&p, c)[0], "7");
        assert_eq!(p.cell_formula(c, 1), None, "not a formula");
        // T499: IF with an Excel comparison, and a sample standard deviation.
        p.paste_text(b, 0, 1, 0, "=IF(A1=1, STDEV(A1:A3), -1)").unwrap();
        assert_eq!(p.cell_formula(c, 0), Some("IF(A1==1, sd(A1:A3), -1)"));
        assert_eq!(texts(&p, c)[0], "1");
        // A pasted formula reads the cells pasted with it.
        p.paste_text(b, 0, 1, 0, "=MOD(7.5,2)\n=MOD(-7.5,2)\n=MOD(1.2,0.5)").unwrap();
        let v = p.numeric(c).unwrap();
        assert_eq!(v[..2], [1.5, 0.5], "as a spreadsheet gives it");
        assert!((v[2] - 0.2).abs() < 1e-15, "{}", v[2]);
        p.paste_text(b, 0, 0, 0, "4\t=A1+1").unwrap();
        assert_eq!(texts(&p, c)[0], "5");
        assert_eq!(p.column(a).unwrap().numeric().unwrap()[0], 4.0);
    }

    #[test]
    fn excel_and_or_not_and_count_paste_as_cell_formulas() {
        // T464, T499: the calls in Argos's spelling; quoted text and Argos's own count(range, 1) stay as they are.
        assert_eq!(spreadsheet_names("AND(A1=2,B1<>3)"), "((A1==2)&&(B1!=3))");
        assert_eq!(spreadsheet_names("OR(A1=1,NOT(B1<>2))"), "((A1==1)||((!(B1!=2))))");
        assert_eq!(
            spreadsheet_names("COUNT(A1:A3)+COUNT($A$1:A2,B1:B3)"),
            "count(A1:A3,1)+(count($A$1:A2,1)+count(B1:B3,1))"
        );
        assert_eq!(spreadsheet_names("\"AND(1,2)\" + count(A1:A3, 1)"), "\"AND(1,2)\" + count(A1:A3, 1)");
        // Unreadable calls stay as typed (COUNT of one cell, a bare cell reference in AND).
        assert_eq!(spreadsheet_names("COUNT(A1) + AND(A1,B1)"), "COUNT(A1) + AND(A1,B1)");
        assert_eq!(spreadsheet_calls("AND(A1:A3)"), None);
        assert_eq!(spreadsheet_calls("NOT()"), None);
        assert_eq!(spreadsheet_calls("COUNTIF(A1:A3,1)").as_deref(), Some("COUNTIF(A1:A3,1)"));
        assert_eq!(spreadsheet_calls("COUNT( A1 : A3 )").as_deref(), Some("count(A1:A3,1)"));
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, f64::NAN, 3.0])).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![9.0; 3])).unwrap();
        // COUNT ignores the missing cell; AND and NOT give 1 or 0 as Excel does.
        let r = p.paste_text(b, 0, 1, 0, "=COUNT(A1:A3)\n=AND(A1>0,A3>5)\n=NOT(A1>5)").unwrap();
        assert_eq!(r.formulas, 3);
        assert_eq!(p.numeric(c).unwrap(), [2.0, 0.0, 1.0]);
        // The formulas follow an edited input.
        p.column_mut(a).unwrap().set_cell_text(2, "10");
        p.refresh_cell_formulas();
        assert_eq!(p.numeric(c).unwrap(), [2.0, 1.0, 1.0]);
    }

    #[test]
    fn argos_own_count_calls_paste_as_cell_formulas() {
        // T499: a formula copied from Argos keeps its count with an option (1 the numbers, 2 the missing values, no
        // option the rows), also inside other calls; the Excel import reads the same text as Excel's COUNT.
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, f64::NAN, 3.0])).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![9.0; 3])).unwrap();
        for (text, want) in [
            ("count(A1:A3, 1)", 2.0),
            ("count(A1:A3,2)", 1.0),
            ("if(A1>0,count(A1:A3,1),0)", 2.0),
            ("NOT(count(A1:A3,2)>1)", 1.0),
            ("count(col(A))", 3.0),
            ("count(col(A), 1)", 2.0),
        ] {
            let r = p.paste_text(b, 0, 1, 0, &format!("={text}")).unwrap();
            assert_eq!(r.formulas, 1, "{text}");
            assert_eq!(p.numeric(c).unwrap()[0], want, "{text}");
        }
        assert_eq!(pasted_calls("count(A1:A3, 1)").as_deref(), Some("count(A1:A3, 1)"));
        // What Argos makes of Excel's COUNT can be pasted again.
        let made = pasted_calls("COUNT(A1:A3)").unwrap();
        assert_eq!(pasted_calls(&made), Some(made));
        // In capitals it is Excel's, which counts the number 1 as well (4 here): refused, as in the import.
        assert_eq!(p.paste_text(b, 0, 1, 0, "=COUNT(A1:A3,1)").unwrap().formulas, 0);
        assert_eq!(pasted_calls("count(A1)"), None);
        assert_eq!(spreadsheet_calls("count(A1:A3,1)"), None);
    }

    #[test]
    fn a_refused_count_keeps_the_pasted_formula_as_text() {
        // T499: a COUNT that cannot be read would be counted by Argos with another meaning (a single cell counts as
        // Argos counts a row), so the whole pasted formula stays text; a one-row range is read as Excel reads it.
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![f64::NAN, 1.0, 3.0])).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![9.0; 3])).unwrap();
        let r = p.paste_text(b, 0, 1, 0, "=COUNT(A1:A1)\n=COUNT(A1:A3)+COUNT(A2:A3)\n=COUNT(A1:A3)+COUNT(A1)").unwrap();
        assert_eq!(r.formulas, 2);
        assert_eq!(p.numeric(c).unwrap()[..2], [0.0, 4.0], "a blank one-row range counts 0; 2 + 2 numbers");
        assert_eq!(p.cell_formula(c, 2), None, "a COUNT of one cell keeps the whole formula as text");
        // Deeper nesting than Excel's 64 levels is refused, and nothing overflows.
        let deep = format!("{}A1{}", "NOT(".repeat(200), ")".repeat(200));
        assert_eq!(spreadsheet_calls(&deep), None);
        assert_eq!(spreadsheet_names("NOT(A1)"), "(!(A1))");
    }

    #[test]
    fn a_formula_without_a_result_shows_two_dashes_also_in_an_empty_cell() {
        // T825: a pasted formula starts as an empty cell, which shows nothing.
        let shown = |p: &Project, c: ColumnId| -> Vec<String> {
            let c = p.column(c).unwrap();
            (0..c.len()).map(|r| c.cell_text(r)).collect()
        };
        for data in [ColumnData::default(), ColumnData::mixed_numbers(Vec::new()), ColumnData::numeric(Vec::new())] {
            let mut p = Project::new();
            let b = p.add_workbook("");
            let c = p.add_column(b, 0, Designation::Y, data).unwrap();
            p.paste_text(b, 0, 0, 0, "=1/0\n=2+3\n=0/0\n5\n=1/0").unwrap();
            assert_eq!(shown(&p, c), ["--", "5", "--", "5", "--"]);
            assert!(!p.refresh_cell_formulas(), "nothing left to write");
            // Typed into an empty cell and past the end.
            p.column_mut(c).unwrap().set_empty_cell(1);
            p.set_cell_formula(c, 1, "1/0").unwrap();
            p.set_cell_formula(c, 6, "1/0").unwrap();
            let got = shown(&p, c);
            assert_eq!((got[1].as_str(), got[6].as_str()), ("--", "--"));
        }
    }

    #[test]
    fn references_from_other_sheets_and_to_renamed_or_deleted_columns_follow() {
        // T629: Sheet2's formulas read Sheet1's B; Sheet1 also reads its own C.
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, crate::Designation::X, crate::ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let bb = p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![10.0, 20.0, 30.0])).unwrap();
        let cc = p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![5.0, 6.0, 7.0])).unwrap();
        p.workbook_mut(b).unwrap().sheets.push(crate::worksheet::Worksheet::new("Sheet2"));
        let s2 = p.add_column(b, 1, crate::Designation::Y, crate::ColumnData::numeric(vec![0.0, 0.0])).unwrap();
        let s1 = p.workbook(b).unwrap().sheets[0].name.clone();
        p.set_cell_formula(s2, 0, &format!("{s1}!B2 + 1")).unwrap();
        p.set_cell_formula(s2, 1, &format!("sum({s1}!B1:B3)")).unwrap();
        p.set_cell_formula(a, 0, "C3 * 2").unwrap();
        assert_eq!(texts(&p, s2), ["21", "60"]);
        // A row inserted above row 2 of Sheet1's A, B and C: Sheet2's references move, the range grows.
        p.workbook_mut(b).unwrap().insert_rows(0, &[0, 1, 2], 1, 1);
        assert_eq!(p.cell_formula(s2, 0), Some(format!("{s1}!B3 + 1").as_str()));
        assert_eq!(p.cell_formula(s2, 1), Some(format!("sum({s1}!B1:B4)").as_str()));
        // Deleting that row moves them back.
        p.workbook_mut(b).unwrap().delete_rows(0, &[0, 1, 2], 1..2);
        assert_eq!(p.cell_formula(s2, 0), Some(format!("{s1}!B2 + 1").as_str()));
        // Renaming B to Q rewrites Sheet2's references; renaming Sheet1 rewrites the sheet prefix.
        p.rename_column_references(bb, "Q");
        p.column_mut(bb).unwrap().short_name = "Q".into();
        assert_eq!(p.cell_formula(s2, 1), Some(format!("sum({s1}!Q1:Q3)").as_str()));
        p.rename_sheet_references(b, &s1, "Raw");
        p.workbook_mut(b).unwrap().sheets[0].name = "Raw".into();
        assert_eq!(p.cell_formula(s2, 0), Some("Raw!Q2 + 1"));
        p.refresh_cell_formulas();
        assert_eq!(texts(&p, s2), ["21", "60"]);
        // A name a reference cannot spell breaks it; deleting C breaks Sheet1's own reference.
        assert_eq!(rename_references("Raw!Q2+Q1", &|s, l| s.is_some() && l == "Q", Some("Time"), None), "#REF!+Q1");
        p.break_column_references(&[cc]);
        assert_eq!(p.cell_formula(a, 0), Some("#REF! * 2"));
        // Quoted text and other columns stay.
        assert_eq!(
            rename_references("\"Raw!Q2\" & Raw!Q2 & Raw!A2", &|s, l| s == Some("Raw") && l == "Q", Some("B"), None),
            "\"Raw!Q2\" & Raw!B2 & Raw!A2"
        );
    }

    #[test]
    fn references_to_another_book_follow_its_edits() {
        // T637: Book1 reads Book2's Sheet1 column B.
        let mut p = Project::new();
        let b1 = p.add_workbook("");
        let a = p.add_column(b1, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 2])).unwrap();
        let b2 = p.add_workbook("");
        p.add_column(b2, 0, crate::Designation::X, crate::ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let bb =
            p.add_column(b2, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![10.0, 20.0, 30.0])).unwrap();
        let book2 = p.workbook(b2).unwrap().name.clone();
        let sheet = p.workbook(b2).unwrap().sheets[0].name.clone();
        p.set_cell_formula(a, 0, &format!("[{book2}]{sheet}!B2 + 1")).unwrap();
        p.set_cell_formula(a, 1, &format!("sum([{book2}]{sheet}!B1:B3)")).unwrap();
        assert_eq!(texts(&p, a), ["21", "60"]);
        // A row inserted above Book2's row 2 moves the reference and grows the range.
        p.insert_rows(b2, 0, &[0, 1], 1, 1);
        assert_eq!(p.cell_formula(a, 0), Some(format!("[{book2}]{sheet}!B3 + 1").as_str()));
        assert_eq!(p.cell_formula(a, 1), Some(format!("sum([{book2}]{sheet}!B1:B4)").as_str()));
        p.delete_rows(b2, 0, &[0, 1], 1..2);
        assert_eq!(p.cell_formula(a, 0), Some(format!("[{book2}]{sheet}!B2 + 1").as_str()));
        // Column, sheet and book renames.
        p.rename_column_references(bb, "Q");
        p.column_mut(bb).unwrap().short_name = "Q".into();
        p.rename_sheet_references(b2, &sheet, "Raw");
        p.workbook_mut(b2).unwrap().sheets[0].name = "Raw".into();
        let renamed = p.rename_window(b2, "Assay").unwrap();
        assert_eq!(p.cell_formula(a, 0), Some(format!("[{renamed}]Raw!Q2 + 1").as_str()));
        assert_eq!(p.cell_formula(a, 1), Some(format!("sum([{renamed}]Raw!Q1:Q3)").as_str()));
        p.refresh_cell_formulas();
        assert_eq!(texts(&p, a), ["21", "60"]);
        // Deleting Q breaks the references.
        p.break_column_references(&[bb]);
        assert_eq!(p.cell_formula(a, 0), Some("#REF! + 1"));
        // Only references to that book are touched; quoted text stays.
        let f = "[Other]Raw!Q2 + \"[Assay]Raw!Q2\"";
        assert_eq!(rename_book_references(f, "Assay", None, None, (None, None, Some("Z"))), f);
    }

    #[test]
    fn fill_block_moves_rows_and_columns_by_distance() {
        // T633: A, B hold numbers; C1 = A1 + B$1 filled over C1:D2.
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut ids = Vec::new();
        for (k, v) in [vec![1.0, 2.0], vec![10.0, 20.0], vec![f64::NAN; 2], vec![f64::NAN; 2]].into_iter().enumerate() {
            let d = if k == 0 { crate::Designation::X } else { crate::Designation::Y };
            ids.push(p.add_column(b, 0, d, crate::ColumnData::numeric(v)).unwrap());
        }
        p.set_cell_formula(ids[2], 0, "A1 + B$1").unwrap();
        assert_eq!(p.fill_cell_formula_block(ids[2], 0, 1, ids[3]).unwrap(), 3);
        assert_eq!(p.cell_formula(ids[2], 1), Some("A2 + B$1"));
        assert_eq!(p.cell_formula(ids[3], 0), Some("B1 + C$1"));
        assert_eq!(p.cell_formula(ids[3], 1), Some("B2 + C$1"));
        // C1 = 1 + 10, C2 = 2 + 10, D1 = 10 + 11, D2 = 20 + 11.
        assert_eq!(texts(&p, ids[2]), ["11", "12"]);
        assert_eq!(texts(&p, ids[3]), ["21", "31"]);
        // A one-cell block fills nothing.
        assert_eq!(p.fill_cell_formula_block(ids[2], 0, 0, ids[2]).unwrap(), 0);
    }

    #[test]
    fn a_cell_formula_reads_another_workbook() {
        // T632: Book2's Sheet1 holds B = 10, 20, 30; a cell of Book1 reads one cell and a range of it.
        let mut p = Project::new();
        let b1 = p.add_workbook("");
        let a = p.add_column(b1, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 2])).unwrap();
        let b2 = p.add_workbook("");
        p.add_column(b2, 0, crate::Designation::X, crate::ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        p.add_column(b2, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![10.0, 20.0, 30.0])).unwrap();
        let (book2, sheet) = (p.workbook(b2).unwrap().name.clone(), p.workbook(b2).unwrap().sheets[0].name.clone());
        p.set_cell_formula(a, 0, &format!("[{}]{sheet}!B2 * 2", book2.to_lowercase())).unwrap();
        p.set_cell_formula(a, 1, &format!("sum([{book2}]{sheet}!B1:B3)")).unwrap();
        assert_eq!(texts(&p, a), ["40", "60"]);
        // A book, sheet or column that does not exist leaves the text alone (the formula then cannot run).
        let none = |_: &str, _: &str, _: &str| None;
        assert_eq!(translate_with_books("[Nope]Sheet1!B2", "Book1", &|_, _| false, &none), "[Nope]Sheet1!B2");
        // Rows inserted in Book1's own Sheet1 do not move a reference to Book2's Sheet1, nor does a rename.
        let edit = RowEdit::Insert { at: 0, count: 1 };
        let f = format!("[{book2}]{sheet}!B2 + {sheet}!B2");
        let moved = move_references(&f, &edit, &|_, l| l == "B");
        assert_eq!(moved, format!("[{book2}]{sheet}!B2 + {sheet}!B3"));
        let renamed = rename_references(&f, &|_, l| l == "B", Some("C"), None);
        assert_eq!(renamed, format!("[{book2}]{sheet}!B2 + {sheet}!C2"));
    }

    #[test]
    fn fill_right_moves_relative_columns_along_the_sheet() {
        // T630: A, B, C hold numbers and D is empty.
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut ids = Vec::new();
        for (k, v) in [vec![1.0, 2.0], vec![10.0, 20.0], vec![100.0, 200.0], vec![f64::NAN]].into_iter().enumerate() {
            let d = if k == 0 { crate::Designation::X } else { crate::Designation::Y };
            ids.push(p.add_column(b, 0, d, crate::ColumnData::numeric(v)).unwrap());
        }
        // In B2: =A1 + $A1 + sum(A1:A2). Filled into C2 and D2.
        p.set_cell_formula(ids[1], 1, "A1 + $A1 + sum(A1:A2)").unwrap();
        assert_eq!(p.fill_cell_formula_right(ids[1], 1).unwrap(), 2);
        assert_eq!(p.cell_formula(ids[2], 1), Some("B1 + $A1 + sum(B1:B2)"));
        assert_eq!(p.cell_formula(ids[3], 1), Some("C1 + $A1 + sum(C1:C2)"));
        // B2 = 1 + 1 + 3 = 5, C2 = 10 + 1 + (10 + 5) = 26, D2 = 100 + 1 + (100 + 26) = 227: the filled cells are
        // formula cells themselves, so each reads the one before it.
        assert_eq!(texts(&p, ids[1])[1], "5");
        assert_eq!(texts(&p, ids[2])[1], "26");
        assert_eq!(texts(&p, ids[3])[1], "227");
        // Past the last column: #REF!.
        let names: Vec<String> = ["A", "B", "C", "D"].iter().map(|s| s.to_string()).collect();
        let order = |s: Option<&str>| s.is_none().then(|| names.clone());
        assert_eq!(shift_columns("D1 * 2 + \"C1\"", 1, &order), "#REF! * 2 + \"C1\"");
        // Another sheet's reference moves along that sheet's columns; unknown sheets stay.
        let other = |s: Option<&str>| match s {
            Some("Raw") => Some(vec!["X".to_string(), "Y".to_string()]),
            _ => None,
        };
        assert_eq!(shift_columns("Raw!X3 + Old!X3", 1, &other), "Raw!Y3 + Old!X3");
        // The cell on the far right has nothing to fill.
        assert_eq!(p.fill_cell_formula_right(ids[3], 1).unwrap(), 0);
    }

    #[test]
    fn references_follow_inserted_and_deleted_rows() {
        let moved = |sheet: Option<&str>, l: &str| ["A", "B"].contains(&l) && sheet.is_none_or(|s| s == "Sheet1");
        let ins = RowEdit::Insert { at: 2, count: 2 };
        // Rows 3 on move down 2; a range across the insertion grows; one above stays; C is not moved.
        assert_eq!(
            move_references("A1 + A3 + $B$5 + sum(A2:A4) + C9 + Sheet1!B3 + Sheet2!B3", &ins, &moved),
            "A1 + A5 + $B$7 + sum(A2:A6) + C9 + Sheet1!B5 + Sheet2!B3"
        );
        assert_eq!(move_references("sum(A3:A4) + \"A3\" + LOG10(A3)", &ins, &moved), "sum(A5:A6) + \"A3\" + LOG10(A5)");
        // Rows 3 and 4 deleted: below moves up, a range shrinks, a deleted cell or range is #REF!.
        let del = RowEdit::Delete(2..4);
        assert_eq!(
            move_references("A2 + A3 + A6 + sum(A1:A5) + sum(A3:A6) + sum(A3:A4)", &del, &moved),
            "A2 + #REF! + A4 + sum(A1:A3) + sum(A3:A4) + sum(#REF!)"
        );
        assert_eq!(move_references("sum(A1:A3)", &del, &moved), "sum(A1:A2)");
    }

    #[test]
    fn formula_cells_keep_reading_their_inputs_when_rows_move() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN; 4])).unwrap();
        p.set_cell_formula(c, 0, "A4*10").unwrap();
        p.set_cell_formula(c, 1, "sum(A2:A4)").unwrap();
        assert_eq!(texts(&p, c), ["40", "9", "", ""]);
        // A whole row inserted before row 3: A4 is now A5 and the sum covers the new row too.
        p.workbook_mut(b).unwrap().sheets[0].insert_rows(&[0, 1], 2, 1);
        p.column_mut(a).unwrap().set_cell_text(2, "100");
        p.refresh_cell_formulas();
        assert_eq!(p.cell_formula(c, 0), Some("A5*10"));
        assert_eq!(p.cell_formula(c, 1), Some("sum(A2:A5)"));
        assert_eq!(texts(&p, c)[..2], ["40", "109"]);
        // Cells of A only inserted: B's own cells stay, its references to A still move.
        p.workbook_mut(b).unwrap().sheets[0].insert_rows(&[0], 0, 1);
        assert_eq!(p.cell_formula(c, 0), Some("A6*10"));
        // The row A6 is on deleted: that reference is lost and its cell empty; the sum shrinks.
        p.workbook_mut(b).unwrap().sheets[0].delete_rows(&[0], 5..6);
        p.refresh_cell_formulas();
        assert_eq!(p.cell_formula(c, 0), Some("#REF!*10"));
        assert_eq!(p.cell_formula(c, 1), Some("sum(A3:A5)"));
        assert_eq!(texts(&p, c)[..2], ["", "105"]);
    }

    /// Each cell has random numbers of its own, which stay the same within an edit.
    #[test]
    fn random_numbers_differ_from_cell_to_cell() {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut add = || p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![0.0; 6])).unwrap();
        let (a, c, d) = (add(), add(), add());
        // A calculated column, so that the formulas are worked out cell by cell too.
        p.set_column_values_with(d, "col(B)*2", None, crate::column::RecalcMode::Auto).unwrap();
        let mut doc = crate::Document::new(p);
        doc.edit("Paste", |p| p.paste_text(b, 0, 0, 0, "=rnd()\n=rnd()\n=rnd()+0\n=grnd()\n=A1\n=A1+rnd()")).unwrap();
        doc.edit("Fill Down", |p| {
            p.set_cell_formula(c, 0, "grnd()")?;
            p.fill_cell_formula_down(c, 0, 5)
        })
        .unwrap();
        let values = |c: ColumnId| doc.project().column(c).unwrap().numeric().unwrap().to_vec();
        let distinct = |v: &[f64]| v.iter().map(|x| x.to_bits()).collect::<std::collections::HashSet<_>>().len();
        let a = values(a);
        assert_eq!((distinct(&a[..4]), a[4]), (4, a[0]), "{a:?}");
        let c = values(c);
        assert_eq!(distinct(&c), 6, "{c:?}");
        assert_eq!(values(d), c.iter().map(|x| x * 2.0).collect::<Vec<_>>());
    }

    /// The copy of `cols` and `rows` of the first sheet of `b` (as the app makes it: values, full precision).
    fn copy_of(
        p: &Project,
        b: crate::WindowId,
        cols: &[usize],
        rows: std::ops::Range<usize>,
    ) -> crate::clipboard::CopiedFormulas {
        let ws = &p.workbook(b).unwrap().sheets[0];
        let options = crate::clipboard::CopyOptions {
            full_precision: true,
            label_rows: false,
            part: crate::clipboard::CopyPart::Values,
        };
        let text = ws.copy_text(cols, rows.clone(), options);
        ws.copied_formulas(b, cols, rows, &text).expect("a copied formula")
    }

    /// Book1 with A = 1, 2, 3 and an empty B (numbers), as the T492 tests use it.
    fn a_123_and_b(p: &mut Project) -> (crate::WindowId, ColumnId, ColumnId) {
        let b = p.add_workbook("");
        let a = p.add_column(b, 0, crate::Designation::X, crate::ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let bb = p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        (b, a, bb)
    }

    #[test]
    fn a_copied_formula_is_pasted_moved_by_the_distance_of_the_paste() {
        // T492: B1 = A1*2 copied, pasted on B2 gives A2*2 (value 4), on C1 gives B1*2 (value 4).
        let mut p = Project::new();
        let (b, a, bb) = a_123_and_b(&mut p);
        p.set_cell_formula(bb, 0, "A1*2").unwrap();
        let copied = copy_of(&p, b, &[1], 0..1);
        assert_eq!(copied.cells, [(0, 0, "A1*2".to_string())]);
        assert!(copied.is_copy_of(&copied.text), "the text that was copied is the copy");
        p.paste_copied(b, 0, 1, 1, &copied, false).unwrap();
        assert_eq!(p.cell_formula(bb, 1), Some("A2*2"));
        assert_eq!(texts(&p, bb)[1], "4");
        p.paste_copied(b, 0, 2, 0, &copied, false).unwrap();
        let c = p.workbook(b).unwrap().sheets[0].columns[2].id;
        assert_eq!(p.cell_formula(c, 0), Some("B1*2"));
        assert_eq!(texts(&p, c)[0], "4");
        // The source is not changed, and A is still there.
        assert_eq!(p.cell_formula(bb, 0), Some("A1*2"));
        let _ = a;
    }

    #[test]
    fn a_copied_absolute_reference_stays_and_a_plain_cell_is_a_value() {
        // T492: B1 = A1*$A$1 pasted on B3 gives A3*$A$1 (3); B1:B2 (A1*2 and a plain 7) pasted on B2 gives B2 = A2*2
        // (4) and B3 = 7 without a formula.
        let mut p = Project::new();
        let (b, _, bb) = a_123_and_b(&mut p);
        p.set_cell_formula(bb, 0, "A1*$A$1").unwrap();
        let one = copy_of(&p, b, &[1], 0..1);
        p.paste_copied(b, 0, 1, 2, &one, false).unwrap();
        assert_eq!(p.cell_formula(bb, 2), Some("A3*$A$1"));
        assert_eq!(texts(&p, bb)[2], "3");

        let mut q = Project::new();
        let (qb, _, qbb) = a_123_and_b(&mut q);
        q.set_cell_formula(qbb, 0, "A1*2").unwrap();
        q.column_mut(qbb).unwrap().set_cell_text(1, "7");
        let two = copy_of(&q, qb, &[1], 0..2);
        assert_eq!(two.cells, [(0, 0, "A1*2".to_string())], "the plain 7 has no formula");
        q.paste_copied(qb, 0, 1, 1, &two, false).unwrap();
        assert_eq!(q.cell_formula(qbb, 1), Some("A2*2"));
        assert_eq!(texts(&q, qbb)[1], "4");
        assert_eq!(q.cell_formula(qbb, 2), None);
        assert_eq!(texts(&q, qbb)[2], "7");
    }

    #[test]
    fn a_reference_to_another_sheet_moves_by_rows_whatever_columns_the_own_sheet_has() {
        // T492: the own sheet has only A and B; E is a column of Sheet2. An operator `!` names no sheet.
        let own = |n: &str| n == "A" || n == "B";
        assert_eq!(shift_rows("Sheet2!E1+A1", 1, &own), "Sheet2!E2+A2");
        assert_eq!(shift_rows("sum(Sheet2!E1:E3)*Sheet2!E$1", 2, &own), "sum(Sheet2!E3:E5)*Sheet2!E$1");
        assert_eq!(shift_rows("[Book2]Sheet1!E1", 1, &own), "[Book2]Sheet1!E2");
        assert_eq!(shift_rows("!E1 + A1:E3", 1, &own), "!E1 + A2:E3", "unknown columns of the own sheet stay");

        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 2])).unwrap();
        p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("Sheet2"));
        for values in [vec![1.0, 2.0], vec![3.0, 4.0]] {
            p.add_column(b, 1, crate::Designation::Y, crate::ColumnData::numeric(values)).unwrap();
        }
        let cell = p.workbook(b).unwrap().sheets[0].columns[0].id;
        p.set_cell_formula(cell, 0, "Sheet2!B1").unwrap();
        let copied = copy_of(&p, b, &[0], 0..1);
        p.paste_copied(b, 0, 0, 1, &copied, false).unwrap();
        assert_eq!(p.cell_formula(cell, 1), Some("Sheet2!B2"));
        assert_eq!(texts(&p, cell), ["3", "4"]);
    }

    #[test]
    fn a_copied_formula_moves_up_and_above_row_one_is_ref() {
        // T492: B2 = A2*2 pasted on B1 gives A1*2 (2); B2 = A1*2 pasted on B1 points above row 1: #REF!*2, no value.
        let mut p = Project::new();
        let (b, _, bb) = a_123_and_b(&mut p);
        p.set_cell_formula(bb, 1, "A2*2").unwrap();
        let down = copy_of(&p, b, &[1], 1..2);
        p.paste_copied(b, 0, 1, 0, &down, false).unwrap();
        assert_eq!(p.cell_formula(bb, 0), Some("A1*2"));
        assert_eq!(texts(&p, bb)[0], "2");

        let mut q = Project::new();
        let (qb, _, qbb) = a_123_and_b(&mut q);
        q.set_cell_formula(qbb, 1, "A1*2").unwrap();
        let up = copy_of(&q, qb, &[1], 1..2);
        q.paste_copied(qb, 0, 1, 0, &up, false).unwrap();
        assert_eq!(q.cell_formula(qbb, 0), Some("#REF!*2"));
        assert!(q.column(qbb).unwrap().numeric().unwrap()[0].is_nan(), "a formula that names no cell has no value");
        // A range above row one is cut at its first end (Fill Block's rule for a moved range, T633).
        assert_eq!(shift_rows("SUM(A1:A3)", -1, &|n| n == "A"), "SUM(#REF!:A2)");
    }

    #[test]
    fn a_copy_of_two_columns_moves_each_formula_by_its_own_column() {
        // T492: A and C copied together, C1 = A1+1, pasted on D1: E1 (C moved 2 places) holds C1+1.
        let mut p = Project::new();
        let (b, _, _) = a_123_and_b(&mut p);
        let c = p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        p.set_cell_formula(c, 0, "A1+1").unwrap();
        let copied = copy_of(&p, b, &[0, 2], 0..1);
        assert_eq!(copied.cells, [(0, 1, "A1+1".to_string())]);
        p.paste_copied(b, 0, 3, 0, &copied, false).unwrap();
        let e = p.workbook(b).unwrap().sheets[0].columns[4].id;
        assert_eq!(p.cell_formula(e, 0), Some("C1+1"));
        assert_eq!(texts(&p, e)[0], "3");
    }

    #[test]
    fn a_transposed_paste_moves_each_formula_by_its_own_distance() {
        // T492: B1 = A1*2 and B2 = A2*2 pasted transposed on D1: D1 holds C1*2 and E1 holds D1*2 (its row moved -1).
        let mut p = Project::new();
        let (b, _, bb) = a_123_and_b(&mut p);
        p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        p.set_cell_formula(bb, 0, "A1*2").unwrap();
        p.set_cell_formula(bb, 1, "A2*2").unwrap();
        let copied = copy_of(&p, b, &[1], 0..2);
        p.paste_copied(b, 0, 3, 0, &copied, true).unwrap();
        let cols = &p.workbook(b).unwrap().sheets[0].columns;
        let (d, e) = (cols[3].id, cols[4].id);
        assert_eq!(p.cell_formula(d, 0), Some("C1*2"));
        assert_eq!(p.cell_formula(e, 0), Some("D1*2"));
    }

    #[test]
    fn a_sheet_name_is_not_moved_into_another_workbook_and_stays_a_value_there() {
        // T492: Sheet2!A1 copied: pasted one row lower in the same workbook it reads Sheet2!A2; into another
        // workbook only its value is pasted, as the name would mean that workbook's sheet.
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 2])).unwrap();
        p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("Sheet2"));
        let s2 = p.add_column(b, 1, crate::Designation::Y, crate::ColumnData::numeric(vec![5.0, 6.0])).unwrap();
        let cell = p.workbook(b).unwrap().sheets[0].columns[0].id;
        p.set_cell_formula(cell, 0, "Sheet2!A1").unwrap();
        assert_eq!(texts(&p, cell)[0], "5");
        let copied = copy_of(&p, b, &[0], 0..1);
        p.paste_copied(b, 0, 0, 1, &copied, false).unwrap();
        assert_eq!(p.cell_formula(cell, 1), Some("Sheet2!A2"));
        assert_eq!(texts(&p, cell)[1], "6");
        let _ = s2;
        let other = p.add_workbook("");
        p.add_column(other, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 2])).unwrap();
        let there = p.workbook(other).unwrap().sheets[0].columns[0].id;
        p.paste_copied(other, 0, 0, 1, &copied, false).unwrap();
        assert_eq!(p.cell_formula(there, 1), None, "only the value goes to the other workbook");
        assert_eq!(texts(&p, there)[1], "5");
    }

    #[test]
    fn an_operator_bang_is_no_sheet_and_a_book_named_reference_keeps_its_formula_in_another_workbook() {
        // T492: `!=` and the unary `!` name no sheet, so they are pasted as formulas into another workbook; a
        // reference named with its book (`[Book]Sheet1!A1`, T632) names the same cell everywhere and is kept too.
        let mut p = Project::new();
        let (b, _, bb) = a_123_and_b(&mut p);
        p.set_cell_formula(bb, 0, "A1!=0").unwrap();
        p.set_cell_formula(bb, 1, "!(A2>1)").unwrap();
        let copied = copy_of(&p, b, &[1], 0..2);
        let other = p.add_workbook("");
        p.add_column(other, 0, crate::Designation::X, crate::ColumnData::numeric(vec![f64::NAN; 2])).unwrap();
        let there =
            p.add_column(other, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 2])).unwrap();
        p.paste_copied(other, 0, 1, 0, &copied, false).unwrap();
        assert_eq!(p.cell_formula(there, 0), Some("A1!=0"));
        assert_eq!(p.cell_formula(there, 1), Some("!(A2>1)"));
        let (c, _, cc) = a_123_and_b(&mut p);
        p.set_cell_formula(cc, 0, "[Book3]Sheet1!A1").unwrap();
        let copied = copy_of(&p, c, &[1], 0..1);
        p.paste_copied(other, 0, 1, 2, &copied, false).unwrap();
        assert_eq!(p.cell_formula(there, 2), Some("[Book3]Sheet1!A3"), "the book-named reference moves by rows");
    }

    #[test]
    fn a_reference_before_not_equal_moves_like_any_other() {
        // T492: `A1!=0` in B1 pasted on C2 is `B2!=0` (not `A2!=0`, which is 1).
        let mut p = Project::new();
        let (b, _, bb) = a_123_and_b(&mut p);
        let c = p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        p.set_cell_formula(bb, 0, "A1!=0").unwrap();
        p.set_cell_formula(bb, 1, "A2-2").unwrap();
        let copied = copy_of(&p, b, &[1], 0..1);
        p.paste_copied(b, 0, 2, 1, &copied, false).unwrap();
        assert_eq!(p.cell_formula(c, 1), Some("B2!=0"));
        assert_eq!(texts(&p, c)[1], "0", "B2 is 2 - 2 = 0");
        // Fill Right, inserted rows and a renamed column read the same references.
        p.fill_cell_formula_right(bb, 0).unwrap();
        assert_eq!(p.cell_formula(c, 0), Some("B1!=0"));
        let insert = RowEdit::Insert { at: 0, count: 2 };
        assert_eq!(move_references("A1!=0 + Raw!A1!=A2", &insert, &|s, _| s.is_none()), "A3!=0 + Raw!A1!=A4");
        assert_eq!(rename_references("A1!=0", &|s, l| s.is_none() && l == "A", Some("X"), None), "X1!=0");
    }

    #[test]
    fn a_reference_to_a_column_the_paste_sheet_lacks_still_moves_by_rows() {
        // T492: C1 names a column of the copied sheet that the sheet pasted into does not have: its row still
        // moves (B1 to B3 gives C3), so a column C added later reads the row of the paste.
        let mut p = Project::new();
        let (b, _, bb) = a_123_and_b(&mut p);
        p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![5.0, 6.0, 7.0])).unwrap();
        p.set_cell_formula(bb, 0, "C1*2").unwrap();
        let copied = copy_of(&p, b, &[1], 0..1);
        p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("Sheet2"));
        p.add_column(b, 1, crate::Designation::X, crate::ColumnData::numeric(vec![1.0; 3])).unwrap();
        let sheet2 = p.add_column(b, 1, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        p.paste_copied(b, 1, 1, 2, &copied, false).unwrap();
        assert_eq!(p.cell_formula(sheet2, 2), Some("C3*2"));
    }

    #[test]
    fn a_locked_column_is_left_alone_and_a_text_from_elsewhere_is_not_a_copy() {
        // T492: a calculated column (Auto) takes no formula; text that is not the copy pastes as values only.
        let mut p = Project::new();
        let (b, _, bb) = a_123_and_b(&mut p);
        p.set_cell_formula(bb, 0, "A1*2").unwrap();
        let copied = copy_of(&p, b, &[1], 0..1);
        let locked = p.add_column(b, 0, crate::Designation::Y, crate::ColumnData::numeric(vec![f64::NAN; 3])).unwrap();
        {
            let c = p.column_mut(locked).unwrap();
            c.formula = Some("A1*3".into());
            c.recalc = crate::column::RecalcMode::Auto;
        }
        let before = p.workbook(b).unwrap().sheets[0].cell_formulas.len();
        // The locked column is the third one; the copy lands on it.
        p.paste_copied(b, 0, 2, 1, &copied, false).unwrap();
        assert_eq!(p.workbook(b).unwrap().sheets[0].cell_formulas.len(), before, "no formula in the locked column");
        assert_eq!(texts(&p, locked)[1], "", "the value of the locked column is not pasted over");
        // Text that is not the copy (another program's, or a changed copy) is pasted as values only.
        assert!(!copied.is_copy_of("4\n"));
        assert!(copied.is_copy_of(&copied.text.replace('\n', "\r\n")), "CRLF line ends read as the copy");
    }

    #[test]
    fn a_copied_formula_pasted_twice_moves_from_the_same_source_each_time() {
        // T492: the same copy pasted twice, each paste at its own cell; every paste moves the formula from the
        // same source (a paste into a larger selection is not a thing Argos does: it pastes at the top left).
        let mut p = Project::new();
        let (b, _, bb) = a_123_and_b(&mut p);
        p.set_cell_formula(bb, 0, "A1*2").unwrap();
        let copied = copy_of(&p, b, &[1], 0..1);
        for row in 1..3 {
            p.paste_copied(b, 0, 1, row, &copied, false).unwrap();
        }
        assert_eq!(p.cell_formula(bb, 1), Some("A2*2"));
        assert_eq!(p.cell_formula(bb, 2), Some("A3*2"));
        assert_eq!(texts(&p, bb)[2], "6");
    }
}

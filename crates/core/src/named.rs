//! Named cells (T396, Origin 2022's named ranges, the single-cell case): a workbook can give a cell a name, and a
//! formula of any column of that workbook reads the name as the cell's value (`col(B) * Rate`). The formula then
//! depends on the cell's column, so it is calculated again when that column changes. Rules:
//! `docs/spec/expression-language.md`, "Named cells".
//!
//! - A name starts with a letter and has letters, digits and underscores, up to 32 characters; it is unique in
//!   its workbook regardless of letter case, and `i`, `j` and `pi` (which formulas already use) are refused.
//! - A text cell, an empty cell or a cell past the column's end reads as missing; a name whose column was
//!   deleted no longer resolves (a formula using it then fails as with any unknown name).
//! - Named ranges (T400): a name can stand for several cells of one column (rows `row..=last`). A formula uses
//!   it where a column with a row range goes, `mean(Name)` meaning `mean(col(A)[first:last])`; on its own it
//!   is refused, as it is not one value.

use crate::column::Column;
use crate::formula::column_expr;
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, ProjectError};
use crate::worksheet::{Workbook, Worksheet};
use serde::{Deserialize, Serialize};

/// One named cell of a workbook.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct NamedCell {
    pub name: String,
    pub column: ColumnId,
    /// 0-based row (the first of a range).
    pub row: usize,
    /// The last row (0-based, inclusive) of a named range of several cells (T400); `None` for one cell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last: Option<usize>,
    /// The last column of a named block of several columns (T432): the block runs from `column` to this one in
    /// sheet order; `None` for one column.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_column: Option<ColumnId>,
}

impl NamedCell {
    /// The first and last rows (0-based, inclusive).
    pub fn rows(&self) -> (usize, usize) {
        (self.row, self.last.unwrap_or(self.row).max(self.row))
    }

    /// Whether the name stands for several cells of one column.
    pub fn is_range(&self) -> bool {
        self.last.is_some_and(|l| l > self.row) && !self.is_block()
    }

    /// Whether the name stands for a block of several columns (T432).
    pub fn is_block(&self) -> bool {
        self.last_column.is_some_and(|c| c != self.column)
    }
}

/// Names a formula already gives a meaning to.
const RESERVED: [&str; 3] = ["i", "j", "pi"];
const MAX_LEN: usize = 32;

/// Whether `name` can name a cell; the reason when not.
pub fn check_name(name: &str) -> Result<(), String> {
    let mut chars = name.chars();
    let Some(first) = chars.next() else { return Err("a name cannot be empty".into()) };
    if !first.is_ascii_alphabetic() {
        return Err(format!("{name:?} must start with a letter"));
    }
    if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(format!("{name:?} may hold only letters, digits and underscores"));
    }
    if name.len() > MAX_LEN {
        return Err(format!("{name:?} is longer than {MAX_LEN} characters"));
    }
    if RESERVED.iter().any(|r| r.eq_ignore_ascii_case(name)) {
        return Err(format!("{name:?} already means something in formulas"));
    }
    Ok(())
}

/// What a name is to stand for after a change: its column, the last column of a block, and its rows (T434).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Span {
    column: ColumnId,
    last_column: Option<ColumnId>,
    row: usize,
    last: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Quoted,
    Word,
    Number,
    Space,
    Other(char),
}

/// The tokens of a formula as (kind, text): quoted text, `[Book]` prefixes and row subscripts' text as they come,
/// names and numbers, spaces, `!=`, and other characters one by one. The lexer of the formulas cuts the names, so
/// `ΔT` is one word here too; its own tokens do not serve, as scripts and cell formulas such as `mean(B1:B5)` are no
/// formulas that it can read as a whole. A `[` after a column
/// reference such as `col(A)` starts a row subscript, not a book (T434). Inside quotes each `%( ... )` is code and
/// is tokenised as a formula, and so is the condition text of `countif` and the like.
fn tokens(f: &str) -> Vec<(Kind, &str)> {
    tokens_quoted_by(f, '"')
}

/// [`tokens`] of a text whose quotes are `quote`: in a condition, texts stand in single quotes.
fn tokens_quoted_by(f: &str, quote: char) -> Vec<(Kind, &str)> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < f.len() {
        let c = f[i..].chars().next().unwrap_or_default();
        let len = c.len_utf8();
        if c == quote {
            i = condition(f, i, &mut out).unwrap_or_else(|| quoted(f, i, quote, &mut out));
            continue;
        }
        let (kind, end) = if c == '[' && !after_column(&out) {
            (Kind::Quoted, f[i + 1..].find(']').map_or(f.len(), |p| i + 1 + p + 1))
        } else if let Some((word, end)) = argos_expr::word_at(f, i) {
            (if word == argos_expr::Word::Name { Kind::Word } else { Kind::Number }, end)
        } else if c.is_whitespace() {
            let run = f[i..].find(|d: char| !d.is_whitespace()).unwrap_or(f.len() - i);
            (Kind::Space, i + run)
        } else if f[i..].starts_with("!=") {
            (Kind::Other('='), i + 2)
        } else {
            (Kind::Other(c), i + len)
        };
        out.push((kind, &f[i..end]));
        i = end;
    }
    out
}

/// Whether the last token that is not a space closes a parenthesis, as `col(A)` does.
fn after_column(out: &[(Kind, &str)]) -> bool {
    out.iter().rev().find(|t| t.0 != Kind::Space).is_some_and(|t| t.0 == Kind::Other(')'))
}

/// Pushes the quoted condition of `countif` and the like that starts at `start` and returns the end of the quote.
/// `None`, with nothing pushed, when the quote is not such an argument or its text has no code. The column of a
/// short form (`>F`) stays quoted text.
fn condition<'a>(f: &'a str, start: usize, out: &mut Vec<(Kind, &'a str)>) -> Option<usize> {
    if !is_condition_argument(out) {
        return None;
    }
    let first = start + 1;
    let end = first + f[first..].find('"')?;
    // `%%` is one percent sign; a space in place of its second character keeps the positions.
    let text = f[first..end].replace("%%", "% ");
    if text.contains("%(") {
        return None;
    }
    let code = first + argos_expr::condition_code(&text)?;
    out.push((Kind::Quoted, &f[start..code]));
    out.extend(tokens_quoted_by(&f[code..end], '\''));
    out.push((Kind::Quoted, &f[end..end + 1]));
    Some(end + 1)
}

/// Whether what follows the tokens is the condition argument of `countif` and the like.
fn is_condition_argument(toks: &[(Kind, &str)]) -> bool {
    open_call(toks).is_some_and(|(open, commas)| {
        let function = last_written(&toks[..open]).filter(|t| t.0 == Kind::Word);
        function.is_some_and(|t| argos_expr::condition_argument(t.1) == Some(commas))
    })
}

/// The last token that is not a space.
fn last_written<'a>(toks: &[(Kind, &'a str)]) -> Option<(Kind, &'a str)> {
    toks.iter().rev().find(|t| t.0 != Kind::Space).copied()
}

/// The `(` that is still open after the tokens, and the number of commas since.
fn open_call(toks: &[(Kind, &str)]) -> Option<(usize, usize)> {
    let (mut depth, mut commas) = (0usize, 0usize);
    for (k, (kind, _)) in toks.iter().enumerate().rev() {
        match kind {
            Kind::Other(')' | ']') => depth += 1,
            Kind::Other('(' | '[') if depth > 0 => depth -= 1,
            Kind::Other('(') => return Some((k, commas)),
            Kind::Other(',') if depth == 0 => commas += 1,
            _ => {}
        }
    }
    None
}

/// Pushes the quoted text that starts at `start` (a `quote`) and returns the end of the quote. Each `%( ... )` inside
/// is code: its parts are tokenised as a formula, so a name read there is found (T434).
fn quoted<'a>(f: &'a str, start: usize, quote: char, out: &mut Vec<(Kind, &'a str)>) -> usize {
    let mut seg = start;
    let mut i = start + 1;
    while i < f.len() {
        let rest = &f[i..];
        if rest.starts_with("%%") {
            i += 2;
        } else if rest.starts_with("%(") {
            let open = i + 1;
            let close = argos_expr::substitution_close(f, i).unwrap_or(f.len());
            if argos_expr::substitution_keyword(&f[open + 1..close]).is_some() {
                i = close;
                continue;
            }
            if seg < i {
                out.push((Kind::Quoted, &f[seg..i]));
            }
            out.push((Kind::Other('%'), &f[i..open]));
            out.push((Kind::Other('('), &f[open..open + 1]));
            out.extend(tokens(&f[open + 1..close]));
            if close < f.len() {
                out.push((Kind::Other(')'), &f[close..close + 1]));
            }
            i = close + 1;
            seg = i.min(f.len());
        } else if rest.starts_with(quote) {
            out.push((Kind::Quoted, &f[seg..i + 1]));
            return i + 1;
        } else {
            i += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    if seg < f.len() {
        out.push((Kind::Quoted, &f[seg..]));
    }
    f.len()
}

/// Whether token `k` of `toks` reads the name `old` (letter case ignored). Not a read: a word followed by `(` (a
/// function), by `!` (a sheet name) or preceded by `Sheet!`, the column name in `col(...)` or `wcol(...)`, a header
/// or parameter row in a subscript, and a word that a call takes as it is written (T434).
fn is_read(toks: &[(Kind, &str)], k: usize, old: &str, keep: &[String]) -> bool {
    let (kind, text) = toks[k];
    if kind != Kind::Word || !text.eq_ignore_ascii_case(old) {
        return false;
    }
    let next = toks[k + 1..].iter().find(|t| t.0 != Kind::Space);
    let before: Vec<&(Kind, &str)> = toks[..k].iter().rev().filter(|t| t.0 != Kind::Space).take(2).collect();
    let names_a_column = matches!(
        before.as_slice(),
        [(Kind::Other('('), _), (Kind::Word, owner)]
            if owner.eq_ignore_ascii_case("col") || owner.eq_ignore_ascii_case("wcol")
    );
    // Without a sheet in front, `!` is "not".
    let after_a_sheet =
        matches!(before.as_slice(), [(Kind::Other('!'), _), (Kind::Word | Kind::Number | Kind::Quoted, _)]);
    let calls_or_sheet = matches!(next, Some((Kind::Other('(' | '!'), _)));
    !(names_a_column
        || after_a_sheet
        || calls_or_sheet
        || names_a_header(toks, k, keep)
        || is_taken_as_written(toks, k))
}

/// Whether word `k` is a header row in a subscript, or part of one: a label-row code (`[L]`), one of the parameter
/// row names `keep`, or a name of several words (`[Bath Temp]`), which the parser always reads as a parameter row.
fn names_a_header(toks: &[(Kind, &str)], k: usize, keep: &[String]) -> bool {
    let is_part = |t: &&(Kind, &str)| matches!(t.0, Kind::Word | Kind::Number | Kind::Space);
    let start = k - toks[..k].iter().rev().take_while(is_part).count();
    let end = k + toks[k..].iter().take_while(is_part).count();
    let whole =
        start > 0 && toks[start - 1].0 == Kind::Other('[') && toks.get(end).is_some_and(|t| t.0 == Kind::Other(']'));
    if !whole {
        return false;
    }
    let words: Vec<_> = toks[start..end].iter().filter(|t| t.0 != Kind::Space).collect();
    let text = toks[k].1;
    match words.len() {
        1 => argos_expr::ColumnLabel::from_code(text).is_some() || keep.iter().any(|p| p.eq_ignore_ascii_case(text)),
        _ => words[0].0 == Kind::Word,
    }
}

/// Whether word `k` is an argument that is no expression: the sheet, column or format of the worksheet cell
/// `%([Book]Sheet, column, row, format)`, and the part that `datepart(yyyy, ...)` gives.
fn is_taken_as_written(toks: &[(Kind, &str)], k: usize) -> bool {
    let Some((open, commas)) = open_call(&toks[..k]) else { return false };
    let after = |k: usize| toks[k + 1..].iter().find(|t| t.0 != Kind::Space);
    let before_comma = after(k).is_some_and(|t| t.0 == Kind::Other(','));
    match last_written(&toks[..open]) {
        Some((Kind::Other('%'), _)) => {
            let book = after(open).is_some_and(|t| t.0 == Kind::Quoted && t.1.starts_with('['));
            book && ((commas == 0 && before_comma) || commas == 1 || commas == 3)
        }
        Some((Kind::Word, function)) => {
            let first = last_written(&toks[..k]).is_some_and(|t| t.0 == Kind::Other('('));
            function.eq_ignore_ascii_case("datepart") && first && before_comma
        }
        _ => false,
    }
}

/// `f` with each read of the name `old` changed to `new` (T434). A read is a whole word equal to `old` (letter case
/// ignored) outside quotes and `[Book]` prefixes, but also in a row subscript, in a `%( )` of a quote and in the
/// condition of `countif` and the like; see [`is_read`]. `keep` holds the parameter row names of the workbook.
pub fn rename_in_formula(f: &str, old: &str, new: &str, keep: &[String]) -> String {
    let toks = tokens(f);
    let mut out = String::with_capacity(f.len());
    for (k, (_, text)) in toks.iter().enumerate() {
        out.push_str(if is_read(&toks, k, old, keep) { new } else { text });
    }
    out
}

/// Whether the formula `f` reads the name `name` (see [`rename_in_formula`]).
pub(crate) fn reads_name(f: &str, name: &str, keep: &[String]) -> bool {
    let toks = tokens(f);
    (0..toks.len()).any(|k| is_read(&toks, k, name, keep))
}

/// Whether the formula `f` has the word `word` outside quotes (letter case ignored): a new name of that spelling
/// would take its meaning there.
fn uses_word(f: &str, word: &str) -> bool {
    tokens(f).iter().any(|t| t.0 == Kind::Word && t.1.eq_ignore_ascii_case(word))
}

/// The names of a workbook that only have another spelling in `new` than in `old`, at the same cells: (old, new).
pub(crate) fn respelled_names<'a>(old: &'a [NamedCell], new: &'a [NamedCell]) -> Vec<(&'a str, &'a str)> {
    let has = |list: &[NamedCell], name: &str| list.iter().any(|n| n.name.eq_ignore_ascii_case(name));
    let same_cells = |o: &NamedCell, n: &NamedCell| {
        (o.column, o.last_column, o.row, o.last) == (n.column, n.last_column, n.row, n.last)
    };
    old.iter()
        .zip(new)
        .filter(|(o, n)| o.name != n.name && same_cells(o, n))
        .filter(|(o, n)| o.name.eq_ignore_ascii_case(&n.name) || (!has(new, &o.name) && !has(old, &n.name)))
        .map(|(o, n)| (o.name.as_str(), n.name.as_str()))
        .collect()
}

/// The names of a workbook whose meaning changed from `old` to `new` (T434): a name that is new, gone or now refers
/// to other cells. A rename at the same place (the same cells under another name) is no change, as the formulas
/// that read it read the same cells.
pub(crate) fn moved_names(old: &[NamedCell], new: &[NamedCell]) -> Vec<String> {
    let target = |n: &NamedCell| (n.column, n.last_column, n.row, n.last);
    let has = |list: &[NamedCell], name: &str| list.iter().any(|n| n.name.eq_ignore_ascii_case(name));
    let respelled = respelled_names(old, new);
    let mut moved = Vec::new();
    for o in old {
        match new.iter().find(|n| n.name.eq_ignore_ascii_case(&o.name)) {
            Some(n) if target(n) != target(o) => moved.push(o.name.clone()),
            Some(_) => {}
            None if !respelled.iter().any(|r| r.0 == o.name) => moved.push(o.name.clone()),
            None => {}
        }
    }
    for n in new {
        if !has(old, &n.name) && !respelled.iter().any(|r| r.1 == n.name) {
            moved.push(n.name.clone());
        }
    }
    moved
}

/// Whether the formula of a column or its scripts read the name `name`.
fn column_reads(c: &Column, name: &str) -> bool {
    column_expr(c).is_ok_and(|e| e.variables().iter().any(|v| v.eq_ignore_ascii_case(name)))
}

/// The cell `text` (`B2`, a column's short name and a 1-based row) of `sheet` as (column, 0-based row). A short
/// name may end in digits, so the longest short name that the rest of the text follows with digits wins.
fn parse_cell(sheet: &Worksheet, text: &str) -> Result<(ColumnId, usize), String> {
    let t = text.trim();
    let column = sheet
        .columns
        .iter()
        .filter(|c| {
            let n = c.short_name.len();
            n > 0
                && t.get(..n).is_some_and(|p| p.eq_ignore_ascii_case(&c.short_name))
                && t.get(n..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()))
        })
        .max_by_key(|c| c.short_name.len())
        .ok_or_else(|| format!("{t:?} is not a cell of sheet {}", sheet.name))?;
    let row: usize = t[column.short_name.len()..].parse().map_err(|_| format!("{t:?} is not a cell"))?;
    if row == 0 {
        return Err(format!("{t:?}: rows start at 1"));
    }
    Ok((column.id, row - 1))
}

impl Workbook {
    /// Whether `name` may be the new name of a name of this workbook (T434, a rename): [`check_name`], and not a
    /// word the formulas give a meaning: a function, the constant `e`, `col` or `wcol`, a column's short name or a
    /// cell of one (`B2`), what a row subscript reads as a header (`L`, a parameter row), or a word that a formula or script of the workbook already uses (a script's local `k`).
    pub(crate) fn check_new_name(&self, name: &str) -> Result<(), String> {
        check_name(name)?;
        let same = |word: &str| name.eq_ignore_ascii_case(word);
        if ["e", "col", "wcol"].iter().any(|w| same(w)) || argos_expr::is_function_name(name) {
            return Err(format!("{name:?} means a function or constant in formulas"));
        }
        // `col(B)[L]` is the Long Name of B, whatever a name L stands for.
        if argos_expr::ColumnLabel::from_code(name).is_some() {
            return Err(format!("{name:?} means a header row in formulas, as in col(B)[{name}]"));
        }
        if self.parameter_rows().iter().any(|p| same(p)) {
            return Err(format!("{name:?} means a parameter row in formulas, as in col(B)[{name}]"));
        }
        for c in self.sheets.iter().flat_map(|s| &s.columns) {
            let short = c.short_name.as_str();
            let cell_of = name.get(..short.len()).is_some_and(|p| p.eq_ignore_ascii_case(short))
                && name.get(short.len()..).is_some_and(|r| !r.is_empty() && r.bytes().all(|b| b.is_ascii_digit()));
            if !short.is_empty() && (same(short) || cell_of) {
                return Err(format!("{name:?} reads as column {short} or one of its cells"));
            }
        }
        let texts = self.sheets.iter().flat_map(|s| {
            let formulas = s.columns.iter().flat_map(|c| [c.formula.as_deref(), c.before_formula.as_deref()]);
            formulas.flatten().chain(s.cell_formulas.iter().map(|f| f.formula.as_str()))
        });
        if texts.into_iter().any(|t| uses_word(t, name)) {
            return Err(format!("{name:?} is already a word of the formulas or scripts of this workbook"));
        }
        Ok(())
    }

    /// The parameter row names of the columns, and `D1`, `D2`, ... for them: a lone word of a row subscript that
    /// names one is not a read of a name.
    pub(crate) fn parameter_rows(&self) -> Vec<String> {
        let rows = self.sheets.iter().map(Worksheet::parameter_names);
        rows.flat_map(|names| (1..=names.len()).map(|k| format!("D{k}")).chain(names).collect::<Vec<_>>()).collect()
    }

    /// The named cell called `name` (letter case ignored).
    pub fn named_cell(&self, name: &str) -> Option<&NamedCell> {
        self.names.iter().find(|n| n.name.eq_ignore_ascii_case(name))
    }

    /// What a name stands for, as `Sheet1!B2`, `Sheet1!B2:B4` or `Sheet1!A1:C3` (short names, 1-based rows; T434);
    /// `None` when its column is gone.
    pub fn name_reference(&self, n: &NamedCell) -> Option<String> {
        let sheet = self.sheets.iter().find(|s| s.columns.iter().any(|c| c.id == n.column))?;
        let short = |id: ColumnId| sheet.columns.iter().find(|c| c.id == id).map(|c| c.short_name.clone());
        let (first, last) = n.rows();
        let left = short(n.column)?;
        let right = match n.last_column.filter(|_| n.is_block()) {
            Some(c) => short(c)?,
            None => left.clone(),
        };
        Some(if first == last && left == right {
            format!("{}!{left}{}", sheet.name, first + 1)
        } else {
            format!("{}!{left}{}:{right}{}", sheet.name, first + 1, last + 1)
        })
    }

    /// Reads a reference as [`Workbook::name_reference`] writes it (T434): `Sheet1!B2`, `Sheet1!B2:B4`, or a
    /// block `Sheet1!A1:C3`. Without a sheet name the active sheet is meant. Returns the two columns (either order)
    /// and the two 0-based rows; the reasons are those of a user's typing.
    pub fn parse_name_reference(&self, text: &str) -> Result<(ColumnId, ColumnId, usize, usize), String> {
        let text = text.trim();
        let (sheet, cells) = match text.rfind('!') {
            Some(i) => {
                let sheet = text[..i].trim();
                let found = self
                    .sheets
                    .iter()
                    .find(|s| s.name.eq_ignore_ascii_case(sheet))
                    .ok_or_else(|| format!("there is no sheet {sheet} in this workbook"))?;
                (found, &text[i + 1..])
            }
            None => (self.sheet(), text),
        };
        let mut parts = cells.split(':');
        let first = parts.next().unwrap_or_default();
        let (a, r1) = parse_cell(sheet, first)?;
        let (b, r2) = match parts.next() {
            Some(second) => parse_cell(sheet, second)?,
            None => (a, r1),
        };
        if parts.next().is_some() {
            return Err(format!("{text:?} names more than two cells"));
        }
        Ok((a, b, r1, r2))
    }

    /// The columns a name reads (T432): its column, or every column of its block in sheet order.
    pub fn named_columns(&self, name: &str) -> Vec<ColumnId> {
        let Some(n) = self.named_cell(name) else { return Vec::new() };
        let Some(last) = n.last_column.filter(|_| n.is_block()) else { return vec![n.column] };
        for s in &self.sheets {
            let pos = |id: ColumnId| s.columns.iter().position(|c| c.id == id);
            if let (Some(a), Some(b)) = (pos(n.column), pos(last)) {
                return s.columns[a.min(b)..=a.max(b)].iter().map(|c| c.id).collect();
            }
        }
        Vec::new()
    }

    /// The value of the named cell `name`: its number, missing for text, an empty cell or a row past the end;
    /// `None` when there is no such name or its column is gone.
    pub fn named_value(&self, name: &str) -> Option<f64> {
        let n = self.named_cell(name).filter(|n| !n.is_range() && !n.is_block())?;
        let column = self.sheets.iter().find_map(|s| s.columns.iter().find(|c| c.id == n.column))?;
        Some(column.numeric().and_then(|v| v.get(n.row).copied()).unwrap_or(f64::NAN))
    }
}

impl Project {
    /// Renames the name `old` of workbook `book` to `new` (T434). The formulas of that workbook that read it are
    /// rewritten (see [`rename_in_formula`]); the name keeps its place in the list. Refused, with nothing changed,
    /// when the new name is not allowed or another name of the workbook has it (letter case ignored).
    pub fn rename_name(&mut self, book: WindowId, old: &str, new: &str) -> Result<(), ProjectError> {
        let w = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        // A new spelling is checked for what formulas already mean; a change of letter case alone is not.
        let checked = if new.eq_ignore_ascii_case(old) { check_name(new) } else { w.check_new_name(new) };
        checked.map_err(ProjectError::BadName)?;
        let at = w
            .names
            .iter()
            .position(|n| n.name.eq_ignore_ascii_case(old))
            .ok_or_else(|| ProjectError::BadName(format!("there is no name {old} in this workbook")))?;
        if w.names.iter().enumerate().any(|(i, n)| i != at && n.name.eq_ignore_ascii_case(new)) {
            return Err(ProjectError::BadName(format!("{new} is already a name of this workbook")));
        }
        let keep = w.parameter_rows();
        let w = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        w.names[at].name = new.to_string();
        for sheet in &mut w.sheets {
            for c in &mut sheet.columns {
                for f in [c.formula.as_mut(), c.before_formula.as_mut()].into_iter().flatten() {
                    let renamed = rename_in_formula(f, old, new, &keep);
                    *f = renamed;
                }
            }
            for cf in &mut sheet.cell_formulas {
                cf.formula = rename_in_formula(&cf.formula, old, new, &keep);
            }
        }
        Ok(())
    }

    /// Checks a reference typed for the name `name` of `book` and gives what it stands for (T434). Refused: a
    /// reference that is not a cell or block of the workbook, and one that makes the name one of its own inputs,
    /// through the formulas of columns or of cells.
    fn resolve_name_reference(&self, book: WindowId, name: &str, text: &str) -> Result<Span, ProjectError> {
        let w = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let (a, b, r1, r2) = w.parse_name_reference(text).map_err(ProjectError::BadName)?;
        let sheet = w
            .sheets
            .iter()
            .find(|s| s.columns.iter().any(|c| c.id == a))
            .ok_or_else(|| ProjectError::BadName(format!("{text:?} is not a cell of this workbook")))?;
        let pos = |id: ColumnId| sheet.columns.iter().position(|c| c.id == id);
        let (pa, pb) = (pos(a).unwrap_or_default(), pos(b).unwrap_or_default());
        let (lo, hi) = (pa.min(pb), pa.max(pb));
        let (first, last) = (r1.min(r2), r1.max(r2));
        let keep = w.parameter_rows();
        let short =
            |id: ColumnId| sheet.columns.iter().find(|c| c.id == id).map_or_else(String::new, |c| c.short_name.clone());
        let refuse = |target: ColumnId, reader: ColumnId| {
            let t = short(target);
            let how = if target == reader {
                "whose formula reads".to_string()
            } else {
                format!("through {}, whose formula reads", self.label_from(sheet, reader))
            };
            ProjectError::BadName(format!("{name} cannot refer to the cells of {t}, {how} {name}"))
        };
        // The name is one of its own inputs when a formula that keeps running reads it, directly or through the
        // columns it reads, also those of other workbooks, where the same word is another name. A column that is
        // only data reads nothing (T434).
        let mut pending: Vec<(ColumnId, ColumnId)> = sheet.columns[lo..=hi].iter().map(|c| (c.id, c.id)).collect();
        let mut seen = std::collections::HashSet::new();
        while let Some((id, target)) = pending.pop() {
            if !seen.insert(id) {
                continue;
            }
            let Some((of, _, c)) = self.locate(id) else { continue };
            if !c.is_locked() {
                continue;
            }
            if of.id == book && column_reads(c, name) {
                return Err(refuse(target, id));
            }
            pending.extend(self.formula_sources(id).into_iter().map(|s| (s, target)));
        }
        // A cell formula in the target cells that reads the name is one of its own inputs too (T434).
        for f in &sheet.cell_formulas {
            let in_target = sheet.columns[lo..=hi].iter().any(|c| c.id == f.column) && (first..=last).contains(&f.row);
            if in_target && reads_name(&f.formula, name, &keep) {
                return Err(ProjectError::BadName(format!(
                    "{name} cannot refer to the cell {}{}, whose formula reads {name}",
                    short(f.column),
                    f.row + 1
                )));
            }
        }
        let (left, right) = (sheet.columns[lo].id, sheet.columns[hi].id);
        let span = Span {
            column: left,
            last_column: (left != right).then_some(right),
            row: first,
            last: (last > first).then_some(last),
        };
        if let Some((column, row)) = self.circle_of_name(book, name, span) {
            let cell = format!("{}{}", self.label_from(sheet, column), row + 1);
            let reads = self.cell_formula(column, row).is_some_and(|f| reads_name(f, name, &keep));
            let how = if reads && self.locate(column).is_some_and(|(b, _, _)| b.id == book) {
                format!("through {cell}, whose formula reads {name}")
            } else {
                format!("through {cell}, which reads {name} back")
            };
            return Err(ProjectError::BadName(format!("{name} cannot refer to {}, {how}", text.trim())));
        }
        Ok(span)
    }

    /// The short name of a column as somebody in `sheet` reads it, with its sheet's name when that is another one.
    fn label_from(&self, sheet: &Worksheet, column: ColumnId) -> String {
        match self.locate(column) {
            Some((_, of, c)) if std::ptr::eq(of, sheet) => c.short_name.clone(),
            Some((_, of, c)) => format!("{}!{}", of.name, c.short_name),
            None => String::new(),
        }
    }

    /// A cell with a formula or a link that reads itself once the name `name` of `book` stands for `span`, and did
    /// not before; one whose formula reads the name if there is one (T434). It is worked out cell by cell, so a
    /// formula elsewhere in a column that is read is no circle.
    fn circle_of_name(&self, book: WindowId, name: &str, span: Span) -> Option<(ColumnId, usize)> {
        if !self.has_cell_formulas() && !self.has_cell_links() {
            return None;
        }
        let mut now = self.clone();
        // Analyses keep their results here, and Manual columns count as what they will be once calculated.
        now.analysis_links.clear();
        let locked: Vec<ColumnId> =
            self.sheets().flat_map(|s| &s.columns).filter(|c| c.is_locked()).map(|c| c.id).collect();
        for c in locked {
            let c = now.column_mut(c)?;
            c.recalc = crate::column::RecalcMode::Auto;
            c.formula_state = crate::column::FormulaState::Current;
        }
        let mut then = now.clone();
        then.set_name_span(book, name, span).ok()?;
        let circles = crate::solve::cells_in_circles(&then);
        if circles.is_empty() {
            return None;
        }
        let old = crate::solve::cells_in_circles(&now);
        let keep = self.workbook(book)?.parameter_rows();
        let reads = |(column, row): (ColumnId, usize)| {
            self.locate(column).is_some_and(|(b, _, _)| b.id == book)
                && self.cell_formula(column, row).is_some_and(|f| reads_name(f, name, &keep))
        };
        circles.difference(&old).copied().min_by_key(|at| (!reads(*at), *at))
    }

    /// Sets what the name `name` of `book` stands for, keeping its place in the list.
    fn set_name_span(&mut self, book: WindowId, name: &str, span: Span) -> Result<(), ProjectError> {
        let w = self.workbook_mut(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let n = w
            .names
            .iter_mut()
            .find(|n| n.name.eq_ignore_ascii_case(name))
            .ok_or_else(|| ProjectError::BadName(format!("there is no name {name} in this workbook")))?;
        n.column = span.column;
        n.last_column = span.last_column;
        n.row = span.row;
        n.last = span.last;
        Ok(())
    }

    /// Makes the name `name` of `book` refer to `reference` (`Sheet1!B2`, `Sheet1!B2:B4`, a block), as
    /// [`Workbook::name_reference`] writes it (T434). Refused with nothing changed; see [`Project::rename_name`].
    pub fn redefine_name(&mut self, book: WindowId, name: &str, reference: &str) -> Result<(), ProjectError> {
        let span = self.resolve_name_reference(book, name, reference)?;
        self.set_name_span(book, name, span)
    }

    /// Renames the name `old` to `name` and makes it refer to `reference`, as one change (T434: the Name Manager's
    /// Edit). Everything is checked before anything changes, so a refused change leaves the workbook as it was.
    pub fn change_name(&mut self, book: WindowId, old: &str, name: &str, reference: &str) -> Result<(), ProjectError> {
        let w = self.workbook(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let current = w
            .named_cell(old)
            .ok_or_else(|| ProjectError::BadName(format!("there is no name {old} in this workbook")))?;
        let unchanged = w.name_reference(current).is_some_and(|r| r == reference.trim());
        let span = if unchanged { None } else { Some(self.resolve_name_reference(book, old, reference)?) };
        if name != old {
            self.rename_name(book, old, name)?;
        }
        match span {
            Some(span) => self.set_name_span(book, name, span),
            None => Ok(()),
        }
    }

    /// Gives the cell at `row` of `column` the name `name` in its workbook, replacing the cell an existing name of
    /// the same spelling pointed at.
    pub fn define_name(&mut self, name: &str, column: ColumnId, row: usize) -> Result<WindowId, ProjectError> {
        self.define_range(name, column, row, row)
    }

    /// Gives rows `first..=last` (0-based) of `column` the name `name` in its workbook (T400); one row names a
    /// single cell. An existing name of the same spelling is replaced.
    pub fn define_range(
        &mut self,
        name: &str,
        column: ColumnId,
        first: usize,
        last: usize,
    ) -> Result<WindowId, ProjectError> {
        check_name(name).map_err(ProjectError::BadName)?;
        let (row, last) = (first.min(last), first.max(last));
        let book = self.locate(column).map(|(b, _, _)| b.id).ok_or(ProjectError::NoSuchColumn(column))?;
        let b = self.workbook_mut(book).ok_or(ProjectError::NoSuchColumn(column))?;
        b.names.retain(|n| !n.name.eq_ignore_ascii_case(name));
        b.names.push(NamedCell {
            name: name.to_string(),
            column,
            row,
            last: (last > row).then_some(last),
            last_column: None,
        });
        Ok(book)
    }

    /// Removes the name `name` from workbook `book`; false when there was none.
    pub fn delete_name(&mut self, book: WindowId, name: &str) -> bool {
        let Some(b) = self.workbook_mut(book) else { return false };
        let before = b.names.len();
        b.names.retain(|n| !n.name.eq_ignore_ascii_case(name));
        b.names.len() < before
    }

    /// The name of the cell at `row` of `column`, if it has one.
    pub fn name_of_cell(&self, column: ColumnId, row: usize) -> Option<&str> {
        self.name_of_range(column, row, row)
    }

    /// Gives the block of rows `first..=last` (0-based) of the columns from `from` to `to` (one sheet, either order)
    /// the name `name` (T432); one column names a range or a cell.
    pub fn define_block(
        &mut self,
        name: &str,
        from: ColumnId,
        to: ColumnId,
        first: usize,
        last: usize,
    ) -> Result<WindowId, ProjectError> {
        if from == to {
            return self.define_range(name, from, first, last);
        }
        check_name(name).map_err(ProjectError::BadName)?;
        let (book, sheet, _) = self.locate(from).ok_or(ProjectError::NoSuchColumn(from))?;
        let pos = |id: ColumnId| sheet.columns.iter().position(|c| c.id == id);
        let (a, b) =
            (pos(from).ok_or(ProjectError::NoSuchColumn(from))?, pos(to).ok_or(ProjectError::NoSuchColumn(to))?);
        let (left, right) = (sheet.columns[a.min(b)].id, sheet.columns[a.max(b)].id);
        let book = book.id;
        let (row, last) = (first.min(last), first.max(last));
        let w = self.workbook_mut(book).ok_or(ProjectError::NoSuchColumn(from))?;
        w.names.retain(|n| !n.name.eq_ignore_ascii_case(name));
        w.names.push(NamedCell {
            name: name.to_string(),
            column: left,
            row,
            last: Some(last),
            last_column: Some(right),
        });
        Ok(book)
    }

    /// The name of exactly the block of rows `first..=last` of the columns `from` to `to` (T432), if it has one.
    pub fn name_of_block(&self, from: ColumnId, to: ColumnId, first: usize, last: usize) -> Option<&str> {
        if from == to {
            return self.name_of_range(from, first, last);
        }
        let (b, sheet, _) = self.locate(from)?;
        let pos = |id: ColumnId| sheet.columns.iter().position(|c| c.id == id);
        let (a, z) = (pos(from)?, pos(to)?);
        let (left, right) = (sheet.columns[a.min(z)].id, sheet.columns[a.max(z)].id);
        let rows = (first.min(last), first.max(last));
        b.names
            .iter()
            .find(|n| n.column == left && n.last_column == Some(right) && n.rows() == rows)
            .map(|n| n.name.as_str())
    }

    /// The name of exactly rows `first..=last` of `column` (T400), if they have one.
    pub fn name_of_range(&self, column: ColumnId, first: usize, last: usize) -> Option<&str> {
        let (b, _, _) = self.locate(column)?;
        let rows = (first.min(last), first.max(last));
        b.names.iter().find(|n| n.column == column && !n.is_block() && n.rows() == rows).map(|n| n.name.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};

    #[test]
    fn names_follow_the_rules() {
        assert!(check_name("Rate").is_ok() && check_name("k_2").is_ok());
        for bad in ["", "2x", "a-b", "i", "J", "Pi", &"a".repeat(33)] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_formula_reads_a_named_cell_and_follows_it() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 0.5])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a, 1).unwrap();
        assert_eq!(p.name_of_cell(a, 1), Some("Rate"));
        p.set_column_values_with(c, "col(B)*rate", None, crate::column::RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(c).unwrap(), [0.5, 1.0, 1.5], "a name is read regardless of case");
        // Changing the named cell changes the result (the formula depends on its column).
        let before = p.clone();
        p.column_mut(a).unwrap().numeric_mut().unwrap()[1] = 10.0;
        p.recalculate_since(&before);
        assert_eq!(p.numeric(c).unwrap(), [10.0, 20.0, 30.0]);
        // Same name again: the latest cell; a bad name is refused.
        p.define_name("RATE", a, 0).unwrap();
        assert_eq!(p.workbook(book).unwrap().names.len(), 1);
        assert!(p.define_name("j", a, 0).is_err());
        assert!(p.delete_name(book, "rate"));
        let _ = b;
    }

    #[test]
    fn a_name_says_what_it_stands_for() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        p.define_name("One", b, 1).unwrap();
        p.define_range("Two", b, 1, 3).unwrap();
        p.define_block("Three", a, b, 0, 2).unwrap();
        let w = p.workbook(book).unwrap();
        let refs: Vec<String> = w.names.iter().map(|n| w.name_reference(n).unwrap()).collect();
        assert_eq!(refs, ["Sheet1!B2", "Sheet1!B2:B4", "Sheet1!A1:B3"]);
    }

    #[test]
    fn a_named_block_feeds_statistics_and_follows_all_its_columns() {
        // T432: rows 1..2 of B and C (named right to left) on one sheet; D sums them.
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0, 30.0])).unwrap();
        let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_block("Blk", c, b, 2, 1).unwrap();
        assert_eq!(p.name_of_block(b, c, 1, 2), Some("Blk"));
        assert_eq!(p.name_of_range(b, 1, 2), None, "not the range of B alone");
        let w = p.workbook(book).unwrap();
        assert_eq!(w.named_columns("blk"), [b, c]);
        assert_eq!(w.named_value("Blk"), None);
        p.set_column_values_with(d, "col(A) + total(Blk)", None, crate::column::RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(d).unwrap(), [56.0, 57.0, 58.0]);
        // A change in either column of the block recalculates.
        let before = p.clone();
        p.column_mut(c).unwrap().numeric_mut().unwrap()[2] = 130.0;
        p.recalculate_since(&before);
        assert_eq!(p.numeric(d).unwrap()[0], 156.0);
        let before = p.clone();
        p.column_mut(b).unwrap().numeric_mut().unwrap()[1] = 0.0;
        p.recalculate_since(&before);
        assert_eq!(p.numeric(d).unwrap()[0], 154.0);
        // One column names a range again.
        p.define_block("Blk", b, b, 0, 1).unwrap();
        assert_eq!(p.name_of_range(b, 0, 1), Some("Blk"));
        let _ = a;
    }

    #[test]
    fn a_named_range_feeds_statistics_and_follows_its_column() {
        // T400: rows 2..4 of A on sheet 2 are named; a formula on sheet 1 sums them.
        let mut p = Project::new();
        let book = p.add_workbook("");
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.workbook_mut(book).unwrap().sheets.push(crate::worksheet::Worksheet::new("Data"));
        let sheet = 1;
        let a = p.add_column(book, sheet, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
        p.define_range("Mid", a, 3, 1).unwrap();
        assert_eq!(p.name_of_range(a, 1, 3), Some("Mid"));
        assert_eq!(p.name_of_cell(a, 1), None, "the range is not its first cell");
        let named = p.workbook(book).unwrap().named_cell("mid").unwrap();
        assert_eq!((named.rows(), named.is_range()), ((1, 3), true));
        assert_eq!(p.workbook(book).unwrap().named_value("Mid"), None, "a range is not one value");
        p.set_column_values_with(c, "col(A) + total(Mid)", None, crate::column::RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(c).unwrap()[..2], [10.0, 11.0]);
        let before = p.clone();
        p.column_mut(a).unwrap().numeric_mut().unwrap()[2] = 30.0;
        p.recalculate_since(&before);
        assert_eq!(p.numeric(c).unwrap()[..2], [37.0, 38.0], "the formula follows the range's column");
        // A bare range is refused; one row names a single cell again.
        assert!(p.set_column_values_with(c, "Mid * 2", None, crate::column::RecalcMode::None).is_err());
        p.define_range("Mid", a, 4, 4).unwrap();
        assert_eq!(p.workbook(book).unwrap().named_value("Mid"), Some(5.0));
        // Saved and read back with the project.
        p.define_range("Top", a, 0, 1).unwrap();
        let json = serde_json::to_string(&p.workbook(book).unwrap().names).unwrap();
        let back: Vec<NamedCell> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, p.workbook(book).unwrap().names);
        let _ = b;
    }

    #[test]
    fn a_read_of_the_name_is_renamed_and_nothing_else() {
        assert_eq!(
            rename_in_formula("col(B)*rate + col(Rate) + Rate2", "Rate", "Speed", &[]),
            "col(B)*Speed + col(Rate) + Rate2"
        );
        // Quotes, [Book] prefixes, function names, sheet names and a name after `!` stay as they are.
        assert_eq!(
            rename_in_formula(
                "\"rate\" + [Rate]Sheet1!col(B) + rate(2) + Sheet1!rate + mean(RATE)",
                "rate",
                "Speed",
                &[]
            ),
            "\"rate\" + [Rate]Sheet1!col(B) + rate(2) + Sheet1!rate + mean(Speed)"
        );
    }

    #[test]
    fn a_name_is_renamed_in_its_formulas_and_keeps_its_place() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        p.define_name("Other", b, 0).unwrap();
        p.column_mut(c).unwrap().formula = Some("col(B)*rate + col(Rate) + Rate2".into());
        p.column_mut(c).unwrap().before_formula = Some("rate".into());
        p.workbook_mut(book).unwrap().sheets[0]
            .cell_formulas
            .push(crate::cell_formula::CellFormula::new(c, 0, "rate*2"));
        // Another workbook's formulas that read a name of the same spelling are not touched.
        let other = p.add_workbook("");
        let d = p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
        p.column_mut(d).unwrap().formula = Some("col(A)*rate".into());

        p.rename_name(book, "Rate", "Speed").unwrap();
        let col = p.column(c).unwrap();
        assert_eq!(col.formula.as_deref(), Some("col(B)*Speed + col(Rate) + Rate2"));
        assert_eq!(col.before_formula.as_deref(), Some("Speed"));
        assert_eq!(p.workbook(book).unwrap().sheets[0].cell_formulas[0].formula, "Speed*2");
        assert_eq!(p.column(d).unwrap().formula.as_deref(), Some("col(A)*rate"), "only this workbook");
        let names: Vec<&str> = p.workbook(book).unwrap().names.iter().map(|n| n.name.as_str()).collect();
        assert_eq!(names, ["Speed", "Other"], "the name keeps its place");

        assert!(p.rename_name(book, "Speed", "other").is_err(), "taken in any letter case");
        assert!(p.rename_name(book, "Speed", "i").is_err());
        assert!(p.rename_name(book, "Nope", "Fine").is_err());
        assert_eq!(
            p.column(c).unwrap().formula.as_deref(),
            Some("col(B)*Speed + col(Rate) + Rate2"),
            "a refused rename changes nothing"
        );
        p.rename_name(book, "Speed", "SPEED").unwrap();
        assert_eq!(p.workbook(book).unwrap().names[0].name, "SPEED", "a change of letter case alone is allowed");
    }

    #[test]
    fn a_reference_is_read_back_as_the_name_stands_for() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        p.define_name("One", b, 1).unwrap();
        p.define_range("Two", b, 1, 3).unwrap();
        p.define_block("Three", a, b, 0, 2).unwrap();
        let w = p.workbook(book).unwrap();
        for n in &w.names {
            let text = w.name_reference(n).unwrap();
            let (x, y, r1, r2) = w.parse_name_reference(&text).unwrap();
            assert_eq!((x, y), (n.column, n.last_column.unwrap_or(n.column)), "{text}");
            assert_eq!((r1.min(r2), r1.max(r2)), n.rows(), "{text}");
        }
        assert_eq!(w.parse_name_reference("b2").unwrap(), (b, b, 1, 1), "the active sheet; letter case ignored");
        assert!(w.parse_name_reference("Sheet1!Z1").is_err());
        assert!(w.parse_name_reference("Sheet1!B0").is_err());
        assert!(w.parse_name_reference("Data!B2").is_err(), "no such sheet");
        assert!(w.parse_name_reference("Sheet1!B2:B3:B4").is_err());
    }

    #[test]
    fn a_name_moved_to_other_cells_recalculates_the_formulas_that_read_it() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        p.set_column_values_with(c, "col(A) * rate", None, crate::column::RecalcMode::Auto).unwrap();
        assert_eq!(p.numeric(c).unwrap(), [1.0, 2.0, 3.0]);
        let before = p.clone();
        p.redefine_name(book, "Rate", "Sheet1!A2").unwrap();
        p.recalculate_since(&before);
        assert_eq!(p.numeric(c).unwrap(), [2.0, 4.0, 6.0], "the name now reads A2");
        // A reference into the column whose formula reads the name is refused, and nothing changes.
        assert!(p.redefine_name(book, "Rate", "Sheet1!B1").is_err());
        assert!(p.redefine_name(book, "Rate", "Sheet1!Q1").is_err(), "a missing column");
        assert_eq!(p.workbook(book).unwrap().named_cell("Rate").unwrap().row, 1);
    }

    #[test]
    fn a_change_of_name_and_reference_is_checked_before_anything_changes() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        p.define_name("Other", b, 0).unwrap();
        p.set_column_values_with(c, "col(A) * rate", None, crate::column::RecalcMode::Auto).unwrap();
        let before = p.clone();
        assert!(p.change_name(book, "Rate", "Speed", "Sheet1!Z9").is_err());
        assert!(p.change_name(book, "Rate", "Other", "Sheet1!A2").is_err(), "the new name is taken");
        assert_eq!(p, before, "a refused change leaves the workbook as it was");

        p.change_name(book, "Rate", "Speed", "Sheet1!A3").unwrap();
        p.recalculate_since(&before);
        let w = p.workbook(book).unwrap();
        assert_eq!(w.name_reference(w.named_cell("Speed").unwrap()).as_deref(), Some("Sheet1!A3"));
        assert_eq!(p.column(c).unwrap().formula.as_deref(), Some("col(A) * Speed"));
        assert_eq!(p.numeric(c).unwrap(), [3.0, 6.0, 9.0], "the formula reads the new cell at once");
    }

    #[test]
    fn a_read_in_a_row_subscript_or_in_a_substitution_is_renamed() {
        // `[...]` after a column is a row subscript, and `%( )` in quotes is code (T434).
        assert_eq!(rename_in_formula("col(B)[Rate+1]", "Rate", "Speed", &[]), "col(B)[Speed+1]");
        assert_eq!(rename_in_formula("mean(col(A)[1:Rate])", "Rate", "Speed", &[]), "mean(col(A)[1:Speed])");
        assert_eq!(rename_in_formula("\"rate %(Rate)\"", "Rate", "Speed", &[]), "\"rate %(Speed)\"");
        assert_eq!(rename_in_formula("\"Rate %%(Rate)\"", "Rate", "Speed", &[]), "\"Rate %%(Rate)\"", "%% is text");
        // A book prefix and a text are not reads; a lone label code or a parameter row name of a subscript is not one.
        assert_eq!(rename_in_formula("[Rate]Sheet1!col(A)", "Rate", "Speed", &[]), "[Rate]Sheet1!col(A)");
        assert_eq!(rename_in_formula("\"Rate\" + Rate", "Rate", "Speed", &[]), "\"Rate\" + Speed");
        assert_eq!(rename_in_formula("col(B)[Rate]", "Rate", "Speed", &["Rate".into()]), "col(B)[Rate]");
        assert_eq!(rename_in_formula("col(B)[L]", "L", "Speed", &[]), "col(B)[L]");
    }

    #[test]
    fn a_word_is_what_the_formula_reads_as_one() {
        let renamed = |f: &str| rename_in_formula(f, "T", "Temp", &[]);
        for (from, to) in [
            ("col(ΔT) - T", "col(ΔT) - Temp"),
            ("ΔT + Tµ*T² + T", "ΔT + Tµ*T² + Temp"),
            ("T != 2 && !T", "Temp != 2 && !Temp"),
            ("2*T", "2*Temp"),
        ] {
            assert_eq!(renamed(from), to);
        }
        assert_eq!(rename_in_formula("col(µRate)*Rate + Rate²", "Rate", "Speed", &[]), "col(µRate)*Speed + Rate²");
        assert_eq!(rename_in_formula("2e3 + e3", "e3", "x", &[]), "2e3 + x");
        assert_eq!(rename_in_formula("stdev.s(col(A))", "s", "x", &[]), "stdev.s(col(A))");
        assert!(!uses_word("col(ΔT)", "T"), "T is still free as a new name");
    }

    #[test]
    fn a_word_of_a_longer_parameter_name_is_no_read() {
        for f in ["col(B)[Bath Temp]", "col(B)[ Temp 2 ]$"] {
            assert_eq!(rename_in_formula(f, "Temp", "Speed", &[]), f);
            assert!(!reads_name(f, "Temp", &[]));
        }
        assert_eq!(rename_in_formula("col(B)[Bath Temp]+Temp", "Temp", "Speed", &[]), "col(B)[Bath Temp]+Speed");
    }

    #[test]
    fn a_word_that_a_call_takes_as_written_is_no_read() {
        for (from, to) in [
            ("%([Rate]Rate, Rate, Rate, Rate)", "%([Rate]Rate, Rate, Speed, Rate)"),
            ("%([Book1]Sheet1!col(A)[Rate])", "%([Book1]Sheet1!col(A)[Speed])"),
            ("datepart(Rate, Rate)", "datepart(Rate, Speed)"),
            ("\"%(col(\"a) Rate\")[Rate])\"", "\"%(col(\"a) Rate\")[Speed])\""),
        ] {
            assert_eq!(rename_in_formula(from, "Rate", "Speed", &[]), to);
        }
        let tab = "\"%(Tab)\" + Tab";
        assert_eq!(rename_in_formula(tab, "Tab", "Speed", &[]), "\"%(Tab)\" + Speed", "in quotes it is a tab");
    }

    #[test]
    fn a_cell_that_reads_a_parameter_row_of_several_words_makes_no_circle() {
        let mut p = Project::new();
        let (book, c) = book_of(&mut p, &[&[1.0, 2.0], &[3.0, 4.0]]);
        p.column_mut(c[1]).unwrap().params.insert("Bath Temp".into(), "300".into());
        p.define_name("Temp", c[0], 0).unwrap();
        p.set_cell_formula(c[0], 1, "col(B)[Bath Temp]").unwrap();
        p.redefine_name(book, "Temp", "Sheet1!A2").unwrap();
    }

    #[test]
    fn a_name_is_renamed_where_a_subscript_or_a_substitution_reads_it() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let _b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a, 1).unwrap();
        p.set_column_values_with(c, "col(B)[Rate] + mean(col(A)[1:Rate])", None, crate::column::RecalcMode::Auto)
            .unwrap();
        let before = p.numeric(c).unwrap().to_vec();
        p.rename_name(book, "Rate", "Speed").unwrap();
        assert_eq!(p.column(c).unwrap().formula.as_deref(), Some("col(B)[Speed] + mean(col(A)[1:Speed])"));
        assert_eq!(p.numeric(c).unwrap(), before, "the renamed formula still reads the same cell");
    }

    #[test]
    fn a_new_name_that_formulas_already_give_a_meaning_is_refused_with_the_reason() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let _b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        p.column_mut(c).unwrap().before_formula = Some("k = 10".into());
        p.column_mut(a).unwrap().params.insert("Temp".into(), "300".into());
        p.column_mut(c).unwrap().formula = Some("col(A)*k*Rate".into());
        let before = p.clone();
        // `L`, `U`, `G`, `O` are header rows in `col(B)[L]`; `Temp` is a parameter row and `D1` its other name.
        for taken in ["k", "e", "E", "mean", "B", "b", "B2", "col", "A1", "L", "u", "G", "O", "C", "Temp", "temp", "D1"]
        {
            let err = p.rename_name(book, "Rate", taken).unwrap_err();
            assert!(matches!(err, ProjectError::BadName(_)), "{taken}: {err:?}");
        }
        assert_eq!(p, before, "a refused rename changes nothing");
        // A name of the formulas reason is given, and a fresh spelling is still allowed.
        let ProjectError::BadName(reason) = p.rename_name(book, "Rate", "k").unwrap_err() else { panic!() };
        assert!(reason.contains("formulas"), "{reason}");
        let ProjectError::BadName(reason) = p.rename_name(book, "Rate", "L").unwrap_err() else { panic!() };
        assert!(reason.contains("header row"), "{reason}");
        let ProjectError::BadName(reason) = p.rename_name(book, "Rate", "Temp").unwrap_err() else { panic!() };
        assert!(reason.contains("parameter row"), "{reason}");
        p.rename_name(book, "Rate", "Speed").unwrap();
        assert_eq!(p.column(c).unwrap().formula.as_deref(), Some("col(A)*k*Speed"));
    }

    /// Columns A, B, ... of sheet 1 of a new workbook with these numbers.
    fn book_of(p: &mut Project, columns: &[&[f64]]) -> (WindowId, Vec<ColumnId>) {
        let book = p.add_workbook("");
        let add = |v: &&[f64]| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
        (book, columns.iter().map(add).collect())
    }

    fn auto(p: &mut Project, column: ColumnId, formula: &str) {
        p.set_column_values_with(column, formula, None, crate::column::RecalcMode::Auto).unwrap();
    }

    #[test]
    fn a_read_in_a_condition_text_is_renamed() {
        let renamed = |f: &str| rename_in_formula(f, "Rate", "Speed", &[]);
        for (from, to) in [
            (r#"countif(col(A), "col(A)>Rate")"#, r#"countif(col(A), "col(A)>Speed")"#),
            (r#"SumIf(col(A)[1:3], " >2*rate")+Rate"#, r#"SumIf(col(A)[1:3], " >2*Speed")+Speed"#),
            // A bare word after the leading sign is a column; the names after it are not.
            (r#"countif(col(A), ">Rate")"#, r#"countif(col(A), ">Rate")"#),
            (r#"countif(col(A), ">Rate && col(B)<Rate")"#, r#"countif(col(A), ">Rate && col(B)<Speed")"#),
            // Texts to be equal to, and texts in single quotes.
            (r#"countif(col(A), "Rate")"#, r#"countif(col(A), "Rate")"#),
            (r#"countif(col(A), "=Rate limit")"#, r#"countif(col(A), "=Rate limit")"#),
            (r#"countif(col(A), "='Rate' || col(B)>Rate")"#, r#"countif(col(A), "='Rate' || col(B)>Speed")"#),
            (r#"countif(col(A), "i%%2==Rate")"#, r#"countif(col(A), "i%%2==Speed")"#),
            // Other texts of the same look are no conditions.
            (r#"len("col(A)>Rate")"#, r#"len("col(A)>Rate")"#),
            (r#"countif(col("x>Rate"), ">1")"#, r#"countif(col("x>Rate"), ">1")"#),
        ] {
            assert_eq!(renamed(from), to);
        }
        assert!(uses_word(r#"countif(col(A), "col(A)>k")"#, "k"));
    }

    #[test]
    fn a_name_in_the_condition_of_countif_and_sumif_keeps_its_cell() {
        let mut p = Project::new();
        let (book, c) = book_of(&mut p, &[&[1.0, 2.0, 3.0], &[2.0], &[]]);
        p.define_name("Rate", c[1], 0).unwrap();
        auto(&mut p, c[2], r#"countif(col(A), "col(A)>=Rate") + 10*sumif(col(A), ">Rate+0") + 0*col(A)"#);
        assert_eq!(p.numeric(c[2]).unwrap(), [32.0; 3]);
        p.rename_name(book, "Rate", "Speed").unwrap();
        let before = p.clone();
        p.column_mut(c[1]).unwrap().numeric_mut().unwrap()[0] = 3.0;
        assert!(p.recalculate_since(&before).is_empty(), "the formula still finds its name");
        assert_eq!(p.numeric(c[2]).unwrap(), [1.0; 3]);
    }

    #[test]
    fn a_reference_that_cell_formulas_read_back_is_refused() {
        // A2 is B1, and B1 reads the name.
        let mut p = Project::new();
        let (book, c) = book_of(&mut p, &[&[1.0, 2.0, 3.0], &[0.0, 7.0, 0.0], &[]]);
        p.define_name("Rate", c[0], 0).unwrap();
        p.set_cell_formula(c[0], 1, "B1").unwrap();
        p.set_cell_formula(c[1], 0, "Rate*2").unwrap();
        let before = p.clone();
        let err = p.redefine_name(book, "Rate", "Sheet1!A2").unwrap_err().to_string();
        assert!(err.contains("through B1, whose formula reads Rate"), "{err}");
        assert_eq!(p, before);
        // B2 is a number: that another cell of B reads the name makes no circle.
        p.set_cell_formula(c[0], 2, "B2").unwrap();
        p.redefine_name(book, "Rate", "Sheet1!A3").unwrap();

        // C is the values of B, also when it waits for Recalculate or has random numbers.
        for (formula, mode) in [
            ("col(B)", crate::column::RecalcMode::Auto),
            ("col(B)", crate::column::RecalcMode::Manual),
            ("col(B)+rnd()", crate::column::RecalcMode::Auto),
        ] {
            p.set_column_values_with(c[2], formula, None, mode).unwrap();
            let err = p.redefine_name(book, "Rate", "Sheet1!C1").unwrap_err().to_string();
            assert!(err.contains("through B1"), "{formula}: {err}");
            assert!(p.redefine_name(book, "Rate", "Sheet1!C2").is_ok(), "{formula}: C2 is B2");
        }
    }

    #[test]
    fn the_same_name_in_another_workbook_makes_no_circle() {
        let mut p = Project::new();
        let (one, a) = book_of(&mut p, &[&[1.0, 2.0], &[1.0, 2.0], &[]]);
        let (two, b) = book_of(&mut p, &[&[1.0, 2.0], &[]]);
        p.define_name("Rate", a[0], 0).unwrap();
        p.define_name("Rate", b[0], 1).unwrap();
        auto(&mut p, b[1], "col(A)*Rate");
        let other = p.workbook(two).unwrap().name.clone();
        auto(&mut p, a[2], &format!("[{other}]Sheet1!col(B)"));
        p.redefine_name(one, "Rate", "Sheet1!C1").unwrap();
        // Back through the other workbook it is a circle: its column reads B here, which reads the name here.
        p.redefine_name(one, "Rate", "Sheet1!A1").unwrap();
        auto(&mut p, a[1], "col(A)*Rate");
        let here = p.workbook(one).unwrap().name.clone();
        auto(&mut p, b[1], &format!("[{here}]Sheet1!col(B)"));
        let err = p.redefine_name(one, "Rate", "Sheet1!C1").unwrap_err().to_string();
        assert!(err.contains("through B, whose formula reads Rate"), "{err}");
    }

    #[test]
    fn a_circle_through_another_sheet_names_that_sheet() {
        let mut p = Project::new();
        let (book, a) = book_of(&mut p, &[&[1.0, 2.0], &[]]);
        p.workbook_mut(book).unwrap().sheets.push(Worksheet::new("Data"));
        let d = p.add_column(book, 1, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a[0], 0).unwrap();
        auto(&mut p, d, "Sheet1!col(A)*Rate");
        auto(&mut p, a[1], "Data!col(A)");
        let err = p.redefine_name(book, "Rate", "Sheet1!B1").unwrap_err().to_string();
        assert!(err.contains("the cells of B, through Data!A, whose formula reads Rate"), "{err}");
    }

    #[test]
    fn a_rename_leaves_the_columns_that_read_a_renamed_formula_alone() {
        use crate::column::{FormulaState, RecalcMode};
        let mut p = Project::new();
        let (book, c) = book_of(&mut p, &[&[1.0, 2.0, 3.0], &[], &[], &[], &[]]);
        p.define_name("Rate", c[0], 1).unwrap();
        auto(&mut p, c[1], "col(A)*Rate");
        p.set_column_values_with(c[2], "col(B)*2", None, RecalcMode::Manual).unwrap();
        auto(&mut p, c[3], "col(B)+rnd()");
        // The text of B's formula and its Long Name.
        auto(&mut p, c[4], "col(B)[O]$");
        let random = p.numeric(c[3]).unwrap().to_vec();
        let before = p.clone();
        p.rename_name(book, "Rate", "Speed").unwrap();
        p.recalculate_since(&before);
        assert_eq!(p.column(c[2]).unwrap().formula_state, FormulaState::Current);
        assert_eq!(p.numeric(c[3]).unwrap(), random, "no new random numbers");
        let ColumnData::Mixed { texts, .. } = &p.column(c[4]).unwrap().data else { panic!("the formula is a text") };
        assert_eq!(texts[&0], "col(A)*Speed");
        // Another formula in B is a change, as before.
        let before = p.clone();
        p.column_mut(c[1]).unwrap().formula = Some("col(A)*Speed*1".into());
        p.recalculate_since(&before);
        assert_eq!(p.column(c[2]).unwrap().formula_state, FormulaState::Pending);
    }

    #[test]
    fn a_reference_whose_cells_are_read_back_by_a_formula_that_keeps_running_is_refused() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 0.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 0.0])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        // A cell of A whose formula reads the name itself.
        p.workbook_mut(book).unwrap().sheets[0]
            .cell_formulas
            .push(crate::cell_formula::CellFormula::new(a, 1, "Rate*2"));
        assert!(p.redefine_name(book, "Rate", "Sheet1!A2").is_err(), "a cell reads the name");
        assert!(p.redefine_name(book, "Rate", "Sheet1!A3").is_ok(), "another cell is fine");

        // Through a chain: C is B's values, B is a formula that reads the name.
        p.set_column_values_with(b, "rate*2", None, crate::column::RecalcMode::Auto).unwrap();
        p.set_column_values_with(c, "col(B)", None, crate::column::RecalcMode::Auto).unwrap();
        let err = p.redefine_name(book, "Rate", "Sheet1!C1").unwrap_err().to_string();
        assert!(err.contains("through B"), "{err}");
    }

    #[test]
    fn a_column_of_plain_values_does_not_refuse_a_reference_it_reads() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 0.0])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        // The values of C were worked out once and are plain data: they read nothing any more.
        p.set_column_values_with(c, "col(A)*rate", None, crate::column::RecalcMode::None).unwrap();
        assert!(p.redefine_name(book, "Rate", "Sheet1!B1").is_ok(), "the column of C is B in this sheet");
    }

    #[test]
    fn a_rename_alone_is_no_change_of_what_a_name_stands_for() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.define_name("Rate", a, 0).unwrap();
        p.set_column_values_with(c, "col(A) * rate", None, crate::column::RecalcMode::Manual).unwrap();
        let before = p.clone();
        p.rename_name(book, "Rate", "Speed").unwrap();
        p.recalculate_since(&before);
        assert_eq!(p.column(c).unwrap().formula_state, crate::column::FormulaState::Current);
        // Moving the name to other cells does make the column pending, as before.
        let before = p.clone();
        p.redefine_name(book, "Speed", "Sheet1!A2").unwrap();
        p.recalculate_since(&before);
        assert_eq!(p.column(c).unwrap().formula_state, crate::column::FormulaState::Pending);
    }
}

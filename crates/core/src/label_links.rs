//! Worksheet cells named in a graph's text labels and tables (T756): Origin's worksheet cell
//! substitution `%([Book]Sheet,column,row[,format])`, which Edit > Paste Link writes into a graph.
//!
//! The label keeps the notation and the value is read when the graph is drawn, so it follows the
//! cell. A link that cannot be read stays as it is typed, like the other tokens of a label. The
//! notation names its cell, so the document rewrites it when the book, sheet or column gets another
//! name or the cell another row (as it does for cell formulas, T629 and T637).

use crate::cell_formula::RowEdit;
use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, Window};
use std::borrow::Cow;
use std::ops::Range;

/// The parts of one link as they are written, without quotes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LabelLink {
    pub book: String,
    /// The sheet's name, or its number from 1 when `sheet_is_number`.
    pub sheet: String,
    sheet_is_number: bool,
    pub column: String,
    /// A quoted column is a long name; a bare one a short name or a number.
    column_quoted: bool,
    pub row: String,
    /// The format after the third comma, as typed.
    format: Option<String>,
}

/// What a change of the project does to a link.
pub(crate) enum Follow {
    Same,
    Changed,
    /// The cell was deleted.
    Gone,
}

/// The formula language reads a bare name only when it is a word; other names are quoted.
fn is_word(name: &str) -> bool {
    name.chars().next().is_some_and(|c| c == '_' || c.is_alphabetic())
        && name.chars().all(|c| c == '_' || c.is_alphanumeric())
}

/// `name` bare or in quotes; `None` when neither can spell it.
fn spelled(name: &str) -> Option<String> {
    if is_word(name) {
        Some(name.to_string())
    } else if name.is_empty() || name.contains(['"', '%', '\n', '\t']) {
        None
    } else {
        Some(format!("\"{name}\""))
    }
}

/// `text` without its quotes, and whether it had them.
fn unquoted(text: &str) -> (String, bool) {
    let text = text.trim();
    match text.strip_prefix('"').and_then(|t| t.strip_suffix('"')) {
        Some(inner) => (inner.to_string(), true),
        None => (text.to_string(), false),
    }
}

impl LabelLink {
    /// Reads the inside of `%(...)`; `None` when it is not a worksheet cell.
    fn parse(body: &str) -> Option<Self> {
        let rest = body.trim().strip_prefix('[')?;
        let close = rest.find(']')?;
        let (book, _) = unquoted(&rest[..close]);
        let mut parts = vec![String::new()];
        let mut quoted = false;
        for c in rest[close + 1..].chars() {
            if c == '"' {
                quoted = !quoted;
            }
            // The format is one part, whatever it holds.
            if c == ',' && !quoted && parts.len() < 4 {
                parts.push(String::new());
            } else {
                parts.last_mut()?.push(c);
            }
        }
        let format = if parts.len() == 4 { parts.pop() } else { None };
        let [sheet, column, row] = parts.as_slice() else { return None };
        let ((sheet, sheet_quoted), (column, column_quoted)) = (unquoted(sheet), unquoted(column));
        let row = row.trim().to_string();
        if book.is_empty() || sheet.is_empty() || column.is_empty() || row.is_empty() {
            return None;
        }
        let sheet_is_number = !sheet_quoted && sheet.chars().all(|c| c.is_ascii_digit());
        Some(LabelLink { book, sheet, sheet_is_number, column, column_quoted, row, format })
    }

    fn text(&self) -> Option<String> {
        let sheet = if self.sheet_is_number { self.sheet.clone() } else { spelled(&self.sheet)? };
        let column = if self.column_quoted { format!("\"{}\"", self.column) } else { self.column.clone() };
        let format = self.format.as_ref().map(|f| format!(",{f}")).unwrap_or_default();
        Some(format!("%([{}]{sheet},{column},{}{format})", spelled(&self.book)?, self.row))
    }

    fn is_book(&self, name: &str) -> bool {
        self.book.eq_ignore_ascii_case(name)
    }

    fn is_sheet(&self, name: &str, index: usize) -> bool {
        if self.sheet_is_number { self.sheet.parse() == Ok(index + 1) } else { self.sheet.eq_ignore_ascii_case(name) }
    }

    fn is_column(&self, short_name: &str) -> bool {
        !self.column_quoted && self.column.eq_ignore_ascii_case(short_name)
    }
}

/// The length of `text`'s parenthesis up to its end, `text` starting after the opening one; those in
/// quotes do not count when `quotes`.
fn closing(text: &str, quotes: bool) -> Option<usize> {
    let (mut depth, mut quoted) = (1usize, false);
    for (i, b) in text.bytes().enumerate() {
        match b {
            b'"' if quotes => quoted = !quoted,
            b'(' if !quoted => depth += 1,
            b')' if !quoted => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// The worksheet cell links of a label's text and where they are. As with the label's other tokens,
/// the inside of `\v(...)`, `\h(...)` and `\ww(...)` is literal and a doubled backslash is no escape.
fn links(text: &str) -> Vec<(Range<usize>, LabelLink)> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(rest) = text.get(at..).filter(|r| !r.is_empty()) {
        if rest.starts_with(r"\\") {
            at += 2;
        } else if let Some(open) = [r"\v(", r"\h(", r"\ww("].into_iter().find(|open| rest.starts_with(open)) {
            at += closing(&rest[open.len()..], false).map_or(rest.len(), |k| open.len() + k + 1);
        } else if let Some(body) = rest.strip_prefix("%(")
            && let Some(len) = closing(body, true)
            && let Some(link) = LabelLink::parse(&body[..len])
        {
            found.push((at..at + len + 3, link));
            at += len + 3;
        } else {
            at += rest.chars().next().map_or(1, char::len_utf8);
        }
    }
    found
}

/// `text` with its links changed by `follow`; `None` when none changed. A deleted cell, or a name the
/// notation cannot spell, gives `#REF!`, as in a cell formula.
fn rewritten(text: &str, follow: &dyn Fn(&mut LabelLink) -> Follow) -> Option<String> {
    let mut out = String::new();
    let mut from = 0;
    for (range, mut link) in links(text) {
        let new = match follow(&mut link) {
            Follow::Same => continue,
            Follow::Changed => link.text().unwrap_or_else(|| "#REF!".into()),
            Follow::Gone => "#REF!".into(),
        };
        out.push_str(&text[from..range.start]);
        out.push_str(&new);
        from = range.end;
    }
    (from > 0).then(|| out + &text[from..])
}

impl Project {
    /// The notation of the cell of `column` at `row` (from 0) for a graph's text, shown as the
    /// worksheet shows it (the format `W`).
    pub fn label_link(&self, column: ColumnId, row: usize) -> Option<String> {
        let (book, sheet, c) = self.locate(column)?;
        let sheet_text = spelled(&sheet.name).or_else(|| {
            let number = book.sheets.iter().position(|s| std::ptr::eq(s, sheet))? + 1;
            Some(number.to_string())
        })?;
        // A short name is a word; an unusual one from a file is named by its place.
        let column_text = if is_word(&c.short_name) {
            c.short_name.clone()
        } else {
            (sheet.columns.iter().position(|x| x.id == column)? + 1).to_string()
        };
        Some(format!("%([{}]{sheet_text},{column_text},{},W)", spelled(&book.name)?, row + 1))
    }

    /// `text` with its worksheet cell links replaced by the cells' values; a link that cannot be read
    /// stays as typed. With `table`, line breaks and tabs in a value become spaces: they part a
    /// table's cells.
    pub fn resolve_label_links<'a>(&self, text: &'a str, table: bool) -> Cow<'a, str> {
        if !text.contains("%(") {
            return Cow::Borrowed(text);
        }
        let mut out = String::new();
        let mut from = 0;
        for (range, _) in links(text) {
            // In quotes the formula language gives the substituted text, not the number read from it.
            let Ok(value) = self.evaluate_link(&format!("\"{}\"", &text[range.clone()])) else { continue };
            out.push_str(&text[from..range.start]);
            if table {
                out.push_str(&value.replace(['\t', '\n', '\r'], " "));
            } else {
                out.push_str(&value);
            }
            from = range.end;
        }
        if from == 0 {
            return Cow::Borrowed(text);
        }
        out.push_str(&text[from..]);
        Cow::Owned(out)
    }

    /// The workbooks whose cells graph `id`'s labels and tables name, in project order.
    pub fn label_linked_books(&self, id: WindowId) -> Vec<WindowId> {
        let Some(g) = self.graph(id) else { return Vec::new() };
        let named: Vec<LabelLink> =
            g.layers.iter().flat_map(|l| &l.labels).flat_map(|t| links(&t.text)).map(|(_, link)| link).collect();
        self.workbooks().filter(|b| named.iter().any(|l| l.is_book(&b.name))).map(|b| b.id).collect()
    }

    /// The workbook was renamed.
    pub(crate) fn rename_book_in_labels(&mut self, old: &str, new: &str) {
        let renames = [(old.to_string(), new.to_string())];
        rename_books(&mut self.windows, &renames);
    }

    /// Before sheet `old` of `book` is renamed `new`.
    pub(crate) fn rename_sheet_in_labels(&mut self, book: &str, old: &str, new: &str) {
        follow_all(&mut self.windows, &|l| {
            if !l.sheet_is_number && l.is_book(book) && l.sheet.eq_ignore_ascii_case(old) {
                l.sheet = new.to_string();
                return Follow::Changed;
            }
            Follow::Same
        });
    }

    /// Before the short name of `column` becomes `new`.
    pub(crate) fn rename_column_in_labels(&mut self, column: ColumnId, new: &str) {
        let Some((book, sheet, c)) = self.locate(column) else { return };
        let index = book.sheets.iter().position(|s| std::ptr::eq(s, sheet)).unwrap_or(0);
        let (book, sheet, old) = (book.name.clone(), sheet.name.clone(), c.short_name.clone());
        follow_all(&mut self.windows, &|l| {
            if l.is_book(&book) && l.is_sheet(&sheet, index) && l.is_column(&old) {
                l.column = new.to_string();
                return if is_word(new) { Follow::Changed } else { Follow::Gone };
            }
            Follow::Same
        });
    }

    /// Rows were inserted into or deleted from the columns named `columns` of a sheet.
    pub(crate) fn rows_edited_in_labels(
        &mut self,
        book: &str,
        sheet: (&str, usize),
        columns: &[String],
        edit: &RowEdit,
    ) {
        follow_all(&mut self.windows, &|l| {
            let Ok(row) = l.row.parse::<usize>() else { return Follow::Same };
            if !(l.is_book(book) && l.is_sheet(sheet.0, sheet.1) && columns.iter().any(|c| l.is_column(c))) {
                return Follow::Same;
            }
            match edit.row(row) {
                Some(r) if r == row => Follow::Same,
                Some(r) => {
                    l.row = r.to_string();
                    Follow::Changed
                }
                None => Follow::Gone,
            }
        });
    }
}

fn follow_all(windows: &mut [Window], follow: &dyn Fn(&mut LabelLink) -> Follow) {
    for w in windows {
        let Window::Graph(g) = w else { continue };
        for label in g.layers.iter_mut().flat_map(|l| &mut l.labels) {
            if let Some(text) = rewritten(&label.text, follow) {
                label.text = text;
            }
        }
    }
}

/// Every `(old, new)` book name in the labels of these windows, in one pass (File > Append).
pub(crate) fn rename_books(windows: &mut [Window], renames: &[(String, String)]) {
    follow_all(windows, &|l| match renames.iter().find(|(old, _)| l.is_book(old)) {
        Some((_, new)) => {
            l.book = new.clone();
            Follow::Changed
        }
        None => Follow::Same,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};
    use crate::graph::{Font, TextLabel};
    use crate::template::Template;

    /// Book "Data" with A = 1, 2, 3, B = 10.25, 20.5, missing and the text column C, and a graph of B.
    fn sample() -> (Project, WindowId, WindowId, [ColumnId; 3]) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        p.rename_window(b, "Data").unwrap();
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.25, 20.5, f64::NAN])).unwrap();
        let t = p.add_column(b, 0, Designation::Y, ColumnData::text(vec!["Zn, pure".into(), "x\ty".into()])).unwrap();
        let g = p.plot_columns(Template::Line, &[y]).unwrap();
        (p, b, g, [x, y, t])
    }

    fn put(p: &mut Project, g: WindowId, text: &str) {
        p.graph_mut(g).unwrap().layers[0].labels = vec![TextLabel::new(text, 0.1, 0.1, Font::new("Arial", 12.0))];
    }

    fn text(p: &Project, g: WindowId) -> &str {
        &p.graph(g).unwrap().layers[0].labels[0].text
    }

    #[test]
    fn a_link_shows_its_cell_as_the_sheet_does_and_other_text_stays() {
        let (mut p, _, _, [_, y, t]) = sample();
        p.column_mut(y).unwrap().format = crate::format::NumberFormat::Decimal(1);
        let link = p.label_link(y, 1).unwrap();
        assert_eq!(link, "%([Data]Sheet1,B,2,W)");
        assert_eq!(p.resolve_label_links(&format!("E = {link} V"), false), "E = 20.5 V");
        assert_eq!(p.resolve_label_links("%([data]sheet1,2,1)", false), "10.25", "no format: every digit");
        assert_eq!(p.resolve_label_links("%([Data]1,B,1,.3)", false), "10.250");
        assert_eq!(p.resolve_label_links("%([Data]Sheet1,B,3)", false), "--", "a missing value");
        let texts = format!("{}|{}", p.label_link(t, 0).unwrap(), p.label_link(t, 1).unwrap());
        assert_eq!(p.resolve_label_links(&texts, false), "Zn, pure|x\ty");
        assert_eq!(p.resolve_label_links(&texts, true), "Zn, pure|x y", "a tab would part a table's cells");
        for same in [
            "50 %(v/v)",
            "%(1) and %(?Y)",
            "%([Other]Sheet1,B,1)",
            "%([Data]Sheet1,B)",
            r"\v(%([Data]Sheet1,B,1))",
            r"\ww(%([Data]Sheet1,B,1))",
            "%([Data]Sheet1,B,1",
        ] {
            assert_eq!(p.resolve_label_links(same, false), same);
        }
    }

    #[test]
    fn a_link_to_a_sheet_with_spaces_or_quotes_in_its_name_can_be_read() {
        let (mut p, b, _, [_, y, _]) = sample();
        for (name, written) in [
            ("My run (2), b", "%([Data]\"My run (2), b\",B,1,W)"),
            ("2nd", "%([Data]\"2nd\",B,1,W)"),
            ("5\" disk", "%([Data]1,B,1,W)"),
        ] {
            p.workbook_mut(b).unwrap().sheets[0].name = name.into();
            let link = p.label_link(y, 0).unwrap();
            assert_eq!(link, written);
            assert_eq!(p.resolve_label_links(&link, false), "10.25", "{name}");
        }
    }

    #[test]
    fn links_follow_new_names_and_moved_rows() {
        let (mut p, b, g, [_, y, _]) = sample();
        put(&mut p, g, r"a %([Data]Sheet1,B,2,.1) b %([Other]Sheet1,B,2) \v(%([Data]Sheet1,B,2))");
        p.rename_window(b, "Run").unwrap();
        p.rename_sheet_references(b, "Sheet1", "Raw data");
        p.workbook_mut(b).unwrap().sheets[0].name = "Raw data".into();
        p.rename_column_references(y, "Q");
        p.column_mut(y).unwrap().short_name = "Q".into();
        let kept = r" b %([Other]Sheet1,B,2) \v(%([Data]Sheet1,B,2))";
        assert_eq!(text(&p, g), format!("a %([Run]\"Raw data\",Q,2,.1){kept}"));
        assert!(p.resolve_label_links(text(&p, g), false).starts_with("a 20.5 b"));
        p.insert_rows(b, 0, &[1], 0, 3);
        assert_eq!(text(&p, g), format!("a %([Run]\"Raw data\",Q,5,.1){kept}"));
        assert!(p.resolve_label_links(text(&p, g), false).starts_with("a 20.5 b"));
        p.insert_rows(b, 0, &[0], 0, 1);
        p.insert_rows(b, 0, &[1], 5, 1);
        assert!(text(&p, g).contains(",Q,5,"), "rows of another column, or below the cell");
        p.delete_rows(b, 0, &[1], 0..1);
        assert!(text(&p, g).contains(",Q,4,"));
        p.delete_rows(b, 0, &[1], 3..4);
        assert_eq!(text(&p, g), format!("a #REF!{kept}"), "the cell is gone, not replaced by its neighbour");
    }

    #[test]
    fn an_appended_graph_keeps_its_own_book_and_a_saved_one_takes_it_along() {
        let (mut p, b, g, _) = sample();
        // A second book that the graph only names in a label.
        let other = p.add_workbook("");
        p.rename_window(other, "Fit").unwrap();
        p.add_column(other, 0, Designation::Y, ColumnData::numeric(vec![7.0])).unwrap();
        put(&mut p, g, "%([Fit]Sheet1,A,1) %([Data]Sheet1,B,1)");
        assert_eq!(p.label_linked_books(g), [b, other]);
        assert_eq!(p.dependents(other), [g]);
        let saved = p.extract_window(g).unwrap().project;
        assert_eq!(saved.resolve_label_links("%([Fit]Sheet1,A,1)", false), "7");
        let (ids, _) = p.append(saved, "x");
        let new = ids.into_iter().find(|id| p.graph(*id).is_some()).unwrap();
        assert!(!text(&p, new).contains("[Fit]") && !text(&p, new).contains("[Data]"), "{}", text(&p, new));
        assert_eq!(p.resolve_label_links(text(&p, new), false), "7 10.25");
        assert_eq!(text(&p, g), "%([Fit]Sheet1,A,1) %([Data]Sheet1,B,1)", "the graph already here keeps its books");
    }
}

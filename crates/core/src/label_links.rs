//! Worksheet cells named in a graph's text labels and tables (T756) and in a layout page's (T823): Origin's worksheet cell
//! substitution `%([Book]Sheet,column,row[,format])`, which Edit > Paste Link writes into a graph.
//!
//! The label keeps the notation and the value is read when the graph is drawn, so it follows the
//! cell. A link that cannot be read stays as it is typed, like the other tokens of a label.
//!
//! The notation names its cell, and a name can come to mean another cell: a column is renamed or moved, a
//! deleted sheet is made again. So after each edit [`Project::follow_label_links`] looks up which cell every
//! link meant before the edit, and writes the link again when it no longer means that cell, or as `#REF!`
//! when the cell is gone.

use crate::ids::{ColumnId, WindowId};
use crate::project::{Project, Window};
use crate::row_moves::Moves;
use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

/// What a link to a deleted cell becomes, as in a cell formula.
const GONE: &str = "#REF!";

/// The parts of one link as they are written, with their quotes.
#[derive(Clone, Debug, PartialEq, Eq)]
struct LabelLink {
    book: String,
    /// The sheet's name, or its number from 1.
    sheet: String,
    /// A quoted column is a long name; a bare one a short name or a number.
    column: String,
    row: String,
    /// The format after the third comma, as typed.
    format: Option<String>,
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
    } else if name.is_empty() || name.contains(['"', '\n', '\t']) || name.contains("%(") {
        None
    } else {
        Some(format!("\"{name}\""))
    }
}

/// A name or number written on its own: a number stays one when it has to be written again.
fn is_number(text: &str) -> bool {
    text.chars().all(|c| c.is_ascii_digit())
}

impl LabelLink {
    /// Reads the inside of `%(...)`; `None` when it is not a worksheet cell.
    fn parse(body: &str) -> Option<Self> {
        let rest = body.trim().strip_prefix('[')?;
        let close = rest.find(']')?;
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
        let part = |text: &str| Some(text.trim()).filter(|t| !t.is_empty() && *t != "\"\"").map(str::to_string);
        Some(LabelLink {
            book: part(&rest[..close])?,
            sheet: part(sheet)?,
            column: part(column)?,
            row: part(row)?,
            format,
        })
    }

    fn text(&self) -> String {
        let format = self.format.as_ref().map(|f| format!(",{f}")).unwrap_or_default();
        format!("%([{}]{},{},{}{format})", self.book, self.sheet, self.column, self.row)
    }

    /// The number of decimals and the like after the row; `W` is the cell as the worksheet shows it.
    fn as_shown(&self) -> bool {
        self.format.as_ref().is_some_and(|f| f.trim().eq_ignore_ascii_case("W"))
    }
}

/// The length of `text`'s parenthesis up to its end, `text` starting after the opening one; those in
/// quotes do not count when `quotes`.
pub(crate) fn closing(text: &str, quotes: bool) -> Option<usize> {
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

/// `text` with each link for which `new` gives a text replaced by it; `None` when there is none.
fn rewritten(text: &str, new: &mut dyn FnMut(&str, &LabelLink) -> Option<String>) -> Option<String> {
    if !text.contains("%(") {
        return None;
    }
    let mut out = String::new();
    let mut from = 0;
    for (range, link) in links(text) {
        let Some(new) = new(&text[range.clone()], &link) else { continue };
        out.push_str(&text[from..range.start]);
        out.push_str(&new);
        from = range.end;
    }
    (from > 0).then(|| out + &text[from..])
}

/// A cell's text in a label. A text such as `%(1)` or `\l(1)` would be read as the label's own token (a plot's
/// name or symbol), so it is marked to be taken as it is.
fn as_label_text(value: String) -> String {
    let token = value.contains("%(") || value.contains(r"\l(");
    if token && !value.contains(r"\v(") && closing(&format!("{value})"), false) == Some(value.len()) {
        format!(r"\v({value})")
    } else {
        value
    }
}

/// The texts of the graphs' labels and tables and of the layout pages' (T823).
fn labels(windows: &[Window]) -> impl Iterator<Item = &String> {
    windows.iter().flat_map(texts_of)
}

fn texts_of(window: &Window) -> Box<dyn Iterator<Item = &String> + '_> {
    match window {
        Window::Graph(g) => Box::new(g.layers.iter().flat_map(|l| &l.labels).map(|l| &l.text)),
        Window::Layout(l) => Box::new(l.items.iter().filter_map(|i| i.content.text())),
        _ => Box::new(std::iter::empty()),
    }
}

fn labels_mut(windows: &mut [Window]) -> impl Iterator<Item = &mut String> {
    windows.iter_mut().flat_map(|w| -> Box<dyn Iterator<Item = &mut String> + '_> {
        match w {
            Window::Graph(g) => Box::new(g.layers.iter_mut().flat_map(|l| &mut l.labels).map(|l| &mut l.text)),
            Window::Layout(l) => Box::new(l.items.iter_mut().filter_map(|i| i.content.text_mut())),
            _ => Box::new(std::iter::empty()),
        }
    })
}

impl Project {
    /// The notation of the cell of `column` at `row` (from 0) for a graph's text, shown as the
    /// worksheet shows it (the format `W`).
    pub fn label_link(&self, column: ColumnId, row: usize) -> Option<String> {
        self.link_to(column, &(row + 1).to_string(), Some("W"), None)
    }

    /// A link to `column`, written so that it is read as that very column. Names that other books, sheets or
    /// columns share, or that the notation cannot spell, are left for the next form. The parts that `typed` has
    /// are tried first, and a sheet or column it gives by number stays a number.
    fn link_to(&self, column: ColumnId, row: &str, format: Option<&str>, typed: Option<&LabelLink>) -> Option<String> {
        let (book, sheet, c) = self.locate(column)?;
        let sheet_number = book.sheets.iter().position(|s| std::ptr::eq(s, sheet))? + 1;
        let column_number = sheet.columns.iter().position(|x| x.id == column)? + 1;
        // The typed part, then the name and the number, the number first when a number was typed.
        let forms = |typed: Option<&String>, names: Vec<Option<String>>, number: usize| {
            let mut all = vec![typed.cloned()];
            let numbers = [Some(number.to_string())];
            if typed.is_some_and(|t| is_number(t)) {
                all.extend(numbers.into_iter().chain(names));
            } else {
                all.extend(names.into_iter().chain(numbers));
            }
            all.into_iter().flatten()
        };
        // A bare column name is a word; an unusual one from a file is given by its place.
        let short = is_word(&c.short_name).then(|| c.short_name.clone());
        let long = (!c.long_name.is_empty() && !c.long_name.contains('"')).then(|| format!("\"{}\"", c.long_name));
        let names = match typed {
            Some(t) if t.column.starts_with('"') => vec![long, short],
            _ => vec![short],
        };
        let columns: Vec<String> = forms(typed.map(|t| &t.column), names, column_number).collect();
        let sheets: Vec<String> = forms(typed.map(|t| &t.sheet), vec![spelled(&sheet.name)], sheet_number).collect();
        let books = [typed.map(|t| t.book.clone()), spelled(&book.name)];
        for book in books.into_iter().flatten() {
            for sheet in &sheets {
                for column_text in &columns {
                    let link = LabelLink {
                        book: book.clone(),
                        sheet: sheet.clone(),
                        column: column_text.clone(),
                        row: row.to_string(),
                        format: format.map(str::to_string),
                    };
                    let text = link.text();
                    if self.cell_reference(&text).is_some_and(|c| c.id == column) {
                        return Some(text);
                    }
                }
            }
        }
        None
    }

    /// The row a link names, from 0; `None` when it depends on the data.
    fn link_row(&self, link: &LabelLink) -> Option<usize> {
        let row = match link.row.parse::<f64>() {
            Ok(row) => row,
            Err(_) => self.constant(&link.row)?,
        };
        (1.0..=4.0e15).contains(&row).then(|| row.round() as usize - 1)
    }

    /// The cell that `text`, one whole `%(...)`, names: its column, its row from 0 and whether the link has a
    /// format.
    pub(crate) fn linked_cell(&self, text: &str) -> Option<(ColumnId, usize, bool)> {
        let link = LabelLink::parse(text.trim().strip_prefix("%(")?.strip_suffix(')')?)?;
        let format = link.format.as_ref().is_some_and(|f| !f.trim().is_empty());
        Some((self.cell_reference(text)?.id, self.link_row(&link)?, format))
    }

    /// After an edit of `before` that moved rows by `moves`: the links of the graphs' labels name the same cells
    /// as before it, or `#REF!` when their cell is gone. A label whose text the edit itself wrote stays.
    pub(crate) fn follow_label_links(&mut self, before: &Project, moves: &Moves) {
        let linked = |l: &&String| l.contains("%(") && !links(l).is_empty();
        if !labels(&self.windows).any(|l| linked(&l)) || (moves.is_empty() && self.same_names(before)) {
            return;
        }
        let known: HashSet<&str> = labels(&before.windows).filter(linked).map(String::as_str).collect();
        // A table can name the same cell, and a big one the same column, many times.
        let mut done: HashMap<String, Option<String>> = HashMap::new();
        let mut new_texts: HashMap<String, String> = HashMap::new();
        for text in known {
            let new = rewritten(text, &mut |typed, link| {
                if let Some(new) = done.get(typed) {
                    return new.clone();
                }
                let new = self.followed_link(before, moves, typed, link);
                done.insert(typed.to_string(), new.clone());
                new
            });
            if let Some(new) = new {
                new_texts.insert(text.to_string(), new);
            }
        }
        if !new_texts.is_empty() {
            for label in labels_mut(&mut self.windows) {
                if let Some(new) = new_texts.get(label) {
                    label.clone_from(new);
                }
            }
        }
    }

    /// The new text of a link that `before` could read; `None` when it stays as `typed`.
    fn followed_link(&self, before: &Project, moves: &Moves, typed: &str, link: &LabelLink) -> Option<String> {
        let column = before.cell_reference(typed)?.id;
        let now = self.cell_reference(typed).map(|c| c.id);
        if self.column(column).is_none() {
            // An analysis that ran again, or a file read again, put a new column in the place of the old one.
            let replaced = now.is_some_and(|c| before.column(c).is_none());
            return (!replaced).then(|| GONE.into());
        }
        let row = if moves.is_empty() { None } else { before.link_row(link) };
        let moved = match row {
            Some(row) => match moves.source_row(self, column, row) {
                Some(to) => (to != row).then_some(to),
                None => return Some(GONE.into()),
            },
            None => None,
        };
        if moved.is_none() && now == Some(column) {
            return None;
        }
        let row = moved.map_or_else(|| link.row.clone(), |r| (r + 1).to_string());
        Some(self.link_to(column, &row, link.format.as_deref(), Some(link)).unwrap_or_else(|| GONE.into()))
    }

    /// Whether every book, sheet and column has the names and places it has in `other`.
    fn same_names(&self, other: &Project) -> bool {
        fn names(p: &Project) -> impl Iterator<Item = (u64, &str, &str)> {
            p.workbooks().flat_map(|b| {
                let sheets = b.sheets.iter().flat_map(|s| {
                    let columns = s.columns.iter().map(|c| (c.id.0, c.short_name.as_str(), c.long_name.as_str()));
                    std::iter::once((u64::MAX, s.name.as_str(), "")).chain(columns)
                });
                std::iter::once((b.id.0, b.name.as_str(), b.long_name.as_str())).chain(sheets)
            })
        }
        names(self).eq(names(other))
    }

    /// What the labels of this project's graphs link to, by the text of the link (File > Append).
    pub(crate) fn label_link_columns(&self) -> HashMap<String, ColumnId> {
        let mut found = HashMap::new();
        for label in labels(&self.windows).filter(|l| l.contains("%(")) {
            for (range, _) in links(label) {
                let text = &label[range];
                if let Some(c) = self.cell_reference(text) {
                    found.insert(text.to_string(), c.id);
                }
            }
        }
        found
    }

    /// The windows from `first` on came from another project, whose labels linked to `columns` (with their ids
    /// here). A link that could not be read there must not find a cell of this project: it becomes `#REF!`.
    pub(crate) fn adopt_label_links(&mut self, first: usize, columns: &HashMap<String, ColumnId>) {
        let texts: Vec<Option<String>> = labels(&self.windows[first..])
            .map(|label| {
                rewritten(label, &mut |typed, link| {
                    let new = columns
                        .get(typed)
                        .and_then(|c| self.link_to(*c, &link.row, link.format.as_deref(), Some(link)));
                    Some(new.unwrap_or_else(|| GONE.into()))
                })
            })
            .collect();
        for (label, text) in labels_mut(&mut self.windows[first..]).zip(texts) {
            if let Some(text) = text {
                *label = text;
            }
        }
    }

    /// `text` with its worksheet cell links replaced by the cells' values; a link that cannot be read
    /// stays as typed. With `table`, line breaks and tabs in a value become spaces: they part a
    /// table's cells.
    pub fn resolve_label_links<'a>(&self, text: &'a str, table: bool) -> Cow<'a, str> {
        let new = rewritten(text, &mut |typed, link| {
            let shown = link.as_shown().then(|| {
                let row = self.link_row(link)?;
                Some(self.cell_reference(typed)?.shown_text(row))
            });
            let value = match shown.flatten() {
                Some(value) => value,
                // In quotes the formula language gives the substituted text, not the number read from it.
                None => self.evaluate_link(&format!("\"{typed}\"")).ok()?,
            };
            let value = if table { value.replace(['\t', '\n', '\r'], " ") } else { value };
            Some(as_label_text(value))
        });
        new.map_or(Cow::Borrowed(text), Cow::Owned)
    }

    /// The workbooks whose cells the texts and tables of graph or layout page `id` name, in project order.
    pub fn label_linked_books(&self, id: WindowId) -> Vec<WindowId> {
        let Some(window) = self.window(id) else { return Vec::new() };
        let mut named: HashSet<WindowId> = HashSet::new();
        for text in texts_of(window).filter(|t| t.contains("%(")) {
            for (range, _) in links(text) {
                named.extend(self.cell_reference(&text[range]).and_then(|c| self.locate(c.id)).map(|(b, ..)| b.id));
            }
        }
        self.workbooks().filter(|b| named.contains(&b.id)).map(|b| b.id).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};
    use crate::graph::{Font, TextLabel};
    use crate::history::Document;
    use crate::template::Template;
    use crate::worksheet::Worksheet;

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

    fn rename_sheet(p: &mut Project, b: WindowId, name: &str) {
        let old = p.workbook(b).unwrap().sheets[0].name.clone();
        p.rename_sheet_references(b, &old, name);
        p.workbook_mut(b).unwrap().sheets[0].name = name.into();
    }

    fn rename_column(p: &mut Project, c: ColumnId, name: &str) {
        p.rename_column_references(c, name);
        p.column_mut(c).unwrap().short_name = name.into();
    }

    fn delete_columns(p: &mut Project, ids: &[ColumnId]) {
        for w in &mut p.windows {
            let Window::Workbook(b) = w else { continue };
            for s in &mut b.sheets {
                s.columns.retain(|c| !ids.contains(&c.id));
                s.remap_note_columns(&|c| (!ids.contains(&c)).then_some(c));
            }
        }
    }

    #[test]
    fn links_follow_new_names_and_moved_rows() {
        let (mut p, b, g, [_, y, _]) = sample();
        put(&mut p, g, r"a %([Data]Sheet1,B,2,.1) b %([Other]Sheet1,B,2) \v(%([Data]Sheet1,B,2))");
        let mut d = Document::new(p);
        d.apply("names", |p| {
            p.rename_window(b, "Run").unwrap();
            rename_sheet(p, b, "Raw data");
            rename_column(p, y, "Q");
        });
        let kept = r" b %([Other]Sheet1,B,2) \v(%([Data]Sheet1,B,2))";
        assert_eq!(text(d.project(), g), format!("a %([Run]\"Raw data\",Q,2,.1){kept}"));
        d.apply("insert", |p| p.insert_rows(b, 0, &[1], 0, 3));
        assert_eq!(text(d.project(), g), format!("a %([Run]\"Raw data\",Q,5,.1){kept}"));
        d.apply("insert", |p| {
            p.insert_rows(b, 0, &[0], 0, 1);
            p.insert_rows(b, 0, &[1], 5, 1);
        });
        assert!(text(d.project(), g).contains(",Q,5,"), "rows of another column, or below the cell");
        d.apply("delete", |p| p.delete_rows(b, 0, &[1], 0..1));
        assert!(text(d.project(), g).contains(",Q,4,"));
        d.apply("delete", |p| p.delete_rows(b, 0, &[1], 3..4));
        assert_eq!(text(d.project(), g), format!("a #REF!{kept}"), "the cell is gone, not replaced by its neighbour");
        d.undo();
        assert_eq!(text(d.project(), g), format!("a %([Run]\"Raw data\",Q,4,.1){kept}"));
    }

    /// A document with book "Book1": Sheet1 with A = 3, 1, 2, 4, B = 30, 10, 20, 40 and the text column C, and
    /// Sheet2 with other numbers; and a graph with a label.
    struct Doc {
        d: Document,
        b: WindowId,
        g: WindowId,
        a: ColumnId,
        y: ColumnId,
        t: ColumnId,
    }

    fn doc() -> Doc {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let mut add = |sheet, v: &[f64]| {
            if p.workbook(b).unwrap().sheets.len() <= sheet {
                p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("Sheet2"));
            }
            p.add_column(b, sheet, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap()
        };
        let (a, y) = (add(0, &[3.0, 1.0, 2.0, 4.0]), add(0, &[30.0, 10.0, 20.0, 40.0]));
        add(1, &[-1.0, -2.0]);
        add(1, &[-10.0, -20.0]);
        let texts = ["t3", "t1", "t2", "t4"].map(String::from).to_vec();
        let t = p.add_column(b, 0, Designation::Y, ColumnData::text(texts)).unwrap();
        let g = p.plot_columns(Template::Line, &[y]).unwrap();
        Doc { d: Document::new(p), b, g, a, y, t }
    }

    impl Doc {
        fn put(&mut self, text: &str) {
            let g = self.g;
            self.d.apply("label", |p| put(p, g, text));
        }

        /// Edit > Paste Link of the cell B2 (10).
        fn paste(mut self) -> Self {
            let link = self.d.project().label_link(self.y, 1).unwrap();
            self.put(&link);
            assert_eq!(self.shown(), "10");
            self
        }

        fn typed(mut self, text: &str) -> Self {
            self.put(text);
            assert_eq!(self.shown(), "10", "{text}");
            self
        }

        fn shown(&self) -> String {
            self.d.project().resolve_label_links(text(self.d.project(), self.g), false).into_owned()
        }

        /// The edit, what the label shows after it, and undo and redo.
        #[track_caller]
        fn check(&mut self, name: &str, want: &str, edit: impl FnOnce(&mut Project)) {
            self.d.apply(name, edit);
            assert_eq!(self.shown(), want, "{name}: {}", text(self.d.project(), self.g));
            let after = self.d.project().clone();
            self.d.undo();
            assert_eq!(self.shown(), "10", "{name} undone");
            self.d.redo();
            assert!(self.d.project() == &after);
        }
    }

    /// Findings of the review: every one of these showed another cell without a sign.
    #[test]
    fn a_link_never_shows_the_cell_that_took_its_place() {
        let mut s = doc().paste();
        let y = s.y;
        s.check("delete column", GONE, |p| delete_columns(p, &[y]));
        let b = s.b;
        s.d.apply("new column", |p| {
            let c = p.insert_columns(b, 0, 1, 1).unwrap()[0];
            assert_eq!(p.column(c).unwrap().short_name, "B");
            p.column_mut(c).unwrap().data = ColumnData::numeric(vec![-7.0; 4]);
        });
        assert_eq!(s.shown(), GONE);
        // Another column has the deleted one's name as its long name.
        let mut s = doc().paste();
        let (y, t) = (s.y, s.t);
        s.d.apply("long name", |p| p.column_mut(t).unwrap().long_name = "B".into());
        s.check("delete column", GONE, |p| delete_columns(p, &[y]));
        // The same for a sheet and a book.
        let mut s = doc().paste();
        let new_sheet = |p: &mut Project, b, name: &str| {
            p.workbook_mut(b).unwrap().sheets.push(Worksheet::new(name));
            let at = p.workbook(b).unwrap().sheets.len() - 1;
            for v in [7.0, 77.0] {
                p.add_column(b, at, Designation::Y, ColumnData::numeric(vec![v; 2])).unwrap();
            }
        };
        s.check("delete sheet", GONE, |p| _ = p.workbook_mut(b).unwrap().sheets.remove(0));
        s.d.apply("new sheet", |p| new_sheet(p, b, "Sheet1"));
        assert_eq!(s.shown(), GONE);
        let mut s = doc().paste();
        s.check("delete book", GONE, |p| _ = p.remove_window(b));
        s.d.apply("new book", |p| {
            let b = p.add_workbook("");
            assert_eq!(p.workbook(b).unwrap().name, "Book1");
            p.workbook_mut(b).unwrap().sheets.clear();
            new_sheet(p, b, "Sheet1");
        });
        assert_eq!(s.shown(), GONE);
    }

    #[test]
    fn a_link_follows_its_cell_in_every_notation_and_through_every_row_command() {
        type Edit = fn(&mut Project, WindowId, ColumnId, ColumnId);
        let edits: [(&str, Edit, &str); 14] = [
            ("insert rows", |p, b, _, _| _ = p.insert_rows(b, 0, &[0, 1, 2], 0, 2), "10"),
            ("delete a row above", |p, b, _, _| _ = p.delete_rows(b, 0, &[0, 1, 2], 0..1), "10"),
            ("delete its row", |p, b, _, _| _ = p.delete_rows(b, 0, &[0, 1, 2], 1..2), GONE),
            ("sort", |p, b, a, _| p.sort_sheet(b, 0, a, true).unwrap(), "10"),
            ("reverse", |p, _, _, y| _ = p.reverse_columns(&[y]), "10"),
            ("filter", |p, b, _, _| _ = p.filter_sheet(b, 0, "col(B)<25", false).unwrap(), "10"),
            ("filtered out", |p, b, _, _| _ = p.filter_sheet(b, 0, "col(B)>15", false).unwrap(), GONE),
            ("insert column", |p, b, _, _| _ = p.insert_columns(b, 0, 0, 1).unwrap(), "10"),
            ("swap", |p, b, a, y| _ = p.workbook_mut(b).unwrap().sheets[0].swap_columns(a, y), "10"),
            ("rename", |p, _, _, y| rename_column(p, y, "Q"), "10"),
            (
                "names exchanged",
                |p, _, a, y| {
                    rename_column(p, a, "Z");
                    rename_column(p, y, "A");
                    rename_column(p, a, "B");
                },
                "10",
            ),
            ("long name", |p, _, _, y| p.column_mut(y).unwrap().long_name = "Other".into(), "10"),
            ("sheets reordered", |p, b, _, _| _ = p.workbook_mut(b).unwrap().reorder_sheets(&[1, 0]), "10"),
            ("moved to a new book", |p, b, _, _| _ = p.move_sheets_to_new_book(b, &[0]).unwrap(), "10"),
        ];
        for link in [
            "%([Book1]Sheet1,B,2,W)",
            "%([Book1]Sheet1,2,2)",
            "%([Book1]1,B,2)",
            "%([Book1]1,2,2)",
            "%([Book1]Sheet1,\"Energy\",2)",
            "%([Book1]Sheet1,Energy,2)",
            "%([\"Run A\"]Sheet1,B,2)",
            "%( [book1] SHEET1 , b , 1+1 )",
            "%([Book1]Sheet1,B,2.0)",
        ] {
            for (name, edit, want) in edits {
                let mut s = doc();
                let (b, a, y) = (s.b, s.a, s.y);
                s.d.apply("names", |p| {
                    p.column_mut(y).unwrap().long_name = "Energy".into();
                    p.workbook_mut(b).unwrap().long_name = "Run A".into();
                });
                let mut s = s.typed(link);
                s.check(&format!("{link}, {name}"), want, |p| edit(p, b, a, y));
            }
        }
        // A form that still names the cell stays as typed, and a number stays a number.
        let mut s = doc().typed("%([book1]1,2,2,W)");
        let b = s.b;
        s.d.apply("insert", |p| p.insert_rows(b, 0, &[0, 1, 2], 0, 1));
        assert_eq!(text(s.d.project(), s.g), "%([book1]1,2,3,W)");
        s.d.apply("insert column", |p| p.insert_columns(b, 0, 0, 1).unwrap());
        assert_eq!(text(s.d.project(), s.g), "%([book1]1,3,3,W)");
    }

    #[test]
    fn names_that_the_notation_cannot_spell_are_written_as_numbers() {
        for name in ["Zn.1", "2nd", "µ", "pi", "i", "j", "A"] {
            let mut s = doc().paste();
            let (b, a, y) = (s.b, s.a, s.y);
            s.check(name, "10", |p| rename_column(p, y, name));
            s.check("then swapped", "10", |p| _ = p.workbook_mut(b).unwrap().sheets[0].swap_columns(a, y));
            s.check("then a row", "10", |p| _ = p.insert_rows(b, 0, &[0, 1, 2], 0, 1));
        }
        for name in ["5% Zn", "a\"b", "a]b", "[x]", "a,b", "1", "2", "a(b", "a%(b", "%(1)", "Sheet2"] {
            let mut s = doc().paste();
            let (b, y) = (s.b, s.y);
            s.check(name, "10", |p| rename_sheet(p, b, name));
            s.check("then reordered", "10", |p| _ = p.workbook_mut(b).unwrap().reorder_sheets(&[1, 0]));
            // A new Paste Link reads the same cell too.
            let link = s.d.project().label_link(y, 1).unwrap();
            assert_eq!(s.d.project().resolve_label_links(&link, false), "10", "{link}");
        }
        // Two columns whose names differ only in letter case.
        let mut s = doc();
        let t = s.t;
        s.d.apply("b", |p| p.column_mut(t).unwrap().short_name = "b".into());
        let link = s.d.project().label_link(t, 1).unwrap();
        assert_eq!(s.d.project().resolve_label_links(&link, false), "t1", "{link}");
    }

    #[test]
    fn a_sheet_moved_to_a_book_with_its_name_in_other_letters_gets_a_name_of_its_own() {
        let mut s = doc().paste();
        let b = s.b;
        let other = s.d.apply("book", |p| {
            let o = p.add_workbook("");
            p.workbook_mut(o).unwrap().sheets[0].name = "SHEET1".into();
            for v in [5.0, 55.0] {
                p.add_column(o, 0, Designation::Y, ColumnData::numeric(vec![v; 2])).unwrap();
            }
            o
        });
        s.check("move", "10", |p| p.move_sheets_to_book(b, &[0], other).unwrap());
        assert_eq!(s.d.project().workbook(other).unwrap().sheets[1].name, "Sheet11");
        assert_eq!(text(s.d.project(), s.g), "%([Book2]Sheet11,B,2,W)");
    }

    #[test]
    fn calculated_columns_and_mirrors_are_followed_through_their_sources() {
        for mirror in [false, true] {
            let mut s = doc();
            let (b, a) = (s.b, s.a);
            let c = s.d.apply("column", |p| {
                if mirror {
                    let at = p.mirror_sheet(b, 0).unwrap();
                    return p.workbook(b).unwrap().sheets[at].columns[1].id;
                }
                let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
                p.set_column_values_with(c, "col(B)+0", None, crate::column::RecalcMode::Auto).unwrap();
                c
            });
            let link = s.d.project().label_link(c, 1).unwrap();
            let mut s = s.typed(&link);
            let all: Vec<usize> = (0..s.d.project().workbook(b).unwrap().sheets[0].columns.len()).collect();
            s.check("insert", "10", |p| _ = p.insert_rows(b, 0, &all, 0, 1));
            s.check("sort", "10", |p| p.sort_sheet(b, 0, a, false).unwrap());
            let link = text(s.d.project(), s.g).to_string();
            let (_, row, _) = s.d.project().linked_cell(&link).unwrap();
            s.check("delete", GONE, |p| _ = p.delete_rows(b, 0, &all, row..row + 1));
        }
    }

    #[test]
    fn a_text_the_edit_wrote_and_a_link_that_was_never_read_stay() {
        // An edit that moves the rows and writes the label's link itself.
        let mut s = doc().paste();
        let (b, g) = (s.b, s.g);
        s.d.apply("both", |p| {
            p.insert_rows(b, 0, &[0, 1, 2], 0, 1);
            put(p, g, "x %([Book1]Sheet1,B,3,W)");
        });
        assert_eq!(s.shown(), "x 10");
        // A link typed before its book exists.
        s.put("%([Later]Sheet1,A,1)");
        s.d.apply("book", |p| {
            let b = p.add_workbook("");
            p.rename_window(b, "Later").unwrap();
            p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![5.0])).unwrap();
        });
        assert_eq!(s.shown(), "5");
        // An analysis that runs again puts a new column in the place of the old one.
        let mut s = doc().paste();
        let (b, y) = (s.b, s.y);
        s.d.apply("again", |p| {
            delete_columns(p, &[y]);
            let c = p.insert_columns(b, 0, 1, 1).unwrap()[0];
            p.column_mut(c).unwrap().data = ColumnData::numeric(vec![31.0, 11.0]);
        });
        assert_eq!(s.shown(), "11");
    }

    #[test]
    fn a_pasted_link_shows_what_the_worksheet_shows() {
        use crate::format::NumberFormat as N;
        let mut p = Project::new();
        let b = p.add_workbook("");
        let v = [12.345678, 99999.4, 1234567.0, 6543210.5, 20261223.0, 0.00012345, 1e20, -0.0, f64::NAN, 45000.5];
        let c = p.add_column(b, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
        for f in [N::General, N::Decimal(2), N::Scientific(3), N::Date(Default::default()), N::Time(Default::default())]
        {
            p.column_mut(c).unwrap().format = f;
            for masked in [false, true] {
                p.column_mut(c).unwrap().mask = if masked { (0..v.len()).collect() } else { Default::default() };
                for r in 0..=v.len() {
                    let link = p.label_link(c, r).unwrap();
                    let sheet = p.column(c).unwrap().shown_text(r);
                    assert_eq!(p.resolve_label_links(&link, false), sheet, "{f:?} row {r}");
                }
            }
        }
        p.column_mut(c).unwrap().format = N::General;
        assert_eq!(p.resolve_label_links("%([Book1]Sheet1,A,3,W)", false), "1234567");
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

    #[test]
    fn a_link_that_could_not_be_read_does_not_find_a_cell_of_the_project_it_is_appended_to() {
        let mut s = doc().paste();
        let b = s.b;
        s.put("%([Book1]Sheet1,B,2,W) %([Gone]Sheet1,B,2)");
        let mut here = doc().d.project().clone();
        let gone = here.add_workbook("");
        here.rename_window(gone, "Gone").unwrap();
        for _ in 0..2 {
            here.add_column(gone, 0, Designation::Y, ColumnData::numeric(vec![9.0; 3])).unwrap();
        }
        let graph = |p: &Project, ids: Vec<WindowId>| ids.into_iter().find(|id| p.graph(*id).is_some()).unwrap();
        let mut p = here.clone();
        let (ids, _) = p.append(s.d.project().clone(), "x");
        let g = graph(&p, ids);
        assert_eq!(p.resolve_label_links(text(&p, g), false), "10 #REF!", "{}", text(&p, g));
        // Its own book was deleted before.
        s.d.apply("delete book", |p| p.remove_window(b));
        let mut p = here;
        let (ids, _) = p.append(s.d.project().clone(), "x");
        let g = graph(&p, ids);
        assert_eq!(text(&p, g), "#REF! #REF!");
    }

    #[test]
    fn a_book_named_by_its_long_name_is_taken_along() {
        let mut s = doc();
        let g = s.g;
        let other = s.d.apply("book", |p| {
            let o = p.add_workbook("Other data");
            p.add_column(o, 0, Designation::Y, ColumnData::numeric(vec![123.0])).unwrap();
            put(p, g, "%([\"Other data\"]Sheet1,A,1)");
            o
        });
        assert!(s.d.project().label_linked_books(g).contains(&other));
        let saved = s.d.project().extract_window(g).unwrap().project;
        assert_eq!(saved.resolve_label_links("%([\"Other data\"]Sheet1,A,1)", false), "123");
    }

    #[test]
    fn a_cells_text_is_not_read_as_a_token_of_the_label() {
        let mut s = doc();
        let t = s.t;
        for (cell, shown) in [
            ("Zn 50 %(1)", r"\v(Zn 50 %(1))"),
            (r"x \l(1)", r"\v(x \l(1))"),
            (r"m\+(2)", r"m\+(2)"),
            ("50 %(", "50 %("),
        ] {
            s.d.apply("cell", |p| p.column_mut(t).unwrap().set_cell_text(0, cell));
            let link = s.d.project().label_link(t, 0).unwrap();
            assert_eq!(s.d.project().resolve_label_links(&link, false), shown);
        }
    }

    /// T823: a layout page's texts and tables follow the cells they name, as a graph's do.
    #[test]
    fn the_links_of_a_layout_page_follow_their_cells() {
        use crate::layout_page::LayoutContent;
        let (mut p, book, _, [_, y, _]) = sample();
        let id = p.add_layout();
        let link = |row| p.label_link(y, row).unwrap();
        let table = format!("{}\t{}", link(0), link(1));
        let text = link(1);
        let page = p.layout_mut(id).unwrap();
        page.add_at(LayoutContent::Table { text: table, size: 12 }, (0.1, 0.1, 0.2, 0.1));
        page.add_at(LayoutContent::Text { text, size: 22 }, (0.1, 0.5, 0.2, 0.1));
        let mut d = Document::new(p);
        let shown = |d: &Document, i: usize, table| {
            let text = d.project().layout(id).unwrap().items[i].content.text().unwrap();
            d.project().resolve_label_links(text, table).into_owned()
        };
        assert_eq!((shown(&d, 0, true).as_str(), shown(&d, 1, false).as_str()), ("10.25\t20.5", "20.5"));
        assert_eq!(d.project().label_linked_books(id), [book]);
        d.apply("Rename", |p| p.rename_window(book, "Other").unwrap());
        assert_eq!((shown(&d, 0, true).as_str(), shown(&d, 1, false).as_str()), ("10.25\t20.5", "20.5"));
        assert!(d.project().layout(id).unwrap().items[1].content.text().unwrap().contains("[Other]"));
        d.apply("Delete", |p| delete_columns(p, &[y]));
        assert_eq!(shown(&d, 1, false), "#REF!");
    }
}

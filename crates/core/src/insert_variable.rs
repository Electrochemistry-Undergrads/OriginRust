//! A data cell's Insert Variables... (T820): facts about the project, the workbook, the sheet, the column and the
//! imported file, and the values of named cells, as a fixed text or number for the cell. Rules:
//! `docs/spec/workbook-model.md`, "Insert Variables".
//!
//! What the list shows is what the cell gets: [`Project::insertable`] settles for each entry, from the column it goes
//! into, whether it is written as a number or as a text, and [`Project::insert_cell_value`] writes exactly that.

use crate::clipboard::full_text;
use crate::column::{Column, ColumnData, Storage};
use crate::format::NumberFormat;
use crate::ids::ColumnId;
use crate::project::Project;
use std::path::Path;
use std::sync::Arc;

/// What an entry puts into the cell.
#[derive(Clone, Debug, PartialEq)]
pub enum Inserted {
    /// Exactly this text, also when it reads as a number, a date or a formula.
    Text(String),
    /// A number with all its digits; the column's format shows it.
    Number(f64),
}

/// One line of the window's list.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub group: &'static str,
    pub name: String,
    /// The value as the list shows it.
    pub shown: String,
    pub value: Inserted,
}

/// What the numbers of a column mean. A number keeps its meaning only among columns of one kind.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Plain,
    Date,
    Time,
    Month,
    Weekday,
}

fn kind(c: &Column) -> Kind {
    match c.format {
        NumberFormat::Date(_) | NumberFormat::DateTime(..) => Kind::Date,
        NumberFormat::Time(_) => Kind::Time,
        NumberFormat::Custom(code) if code.is_calendar_date() => Kind::Date,
        NumberFormat::Custom(code) if code.is_date_time() => Kind::Time,
        NumberFormat::Custom(code) if code.is_month() => Kind::Month,
        NumberFormat::Custom(code) if code.is_weekday() => Kind::Weekday,
        NumberFormat::Month(_) => Kind::Month,
        NumberFormat::Weekday(_) => Kind::Weekday,
        _ => Kind::Plain,
    }
}

/// A text for a cell of `to`: a number only when its digits are the text and `to` shows them just so. A sheet
/// called `007`, `1e5` or `nan` stays that text; `2024` is a number, except where it would show as `2024.00`.
fn text_value(to: &Column, text: &str) -> Inserted {
    if to.data.is_numeric()
        && kind(to) == Kind::Plain
        && let Ok(x) = text.parse::<f64>()
        && x.is_finite()
        && x.to_string() == text
    {
        let mut shown = Column::new(to.id, "", to.designation, ColumnData::numeric(vec![x]));
        shown.format = to.format;
        if shown.shown_text(0) == text {
            return Inserted::Number(x);
        }
    }
    Inserted::Text(text.to_string())
}

/// The number `x` of a column of the kind `from`, which shows as `text` there, for a cell of `to`. A date in a column
/// of plain numbers would be a bare day number, and a plain number in a date column some date: both go as text.
fn number_entry(to: &Column, from: Kind, x: f64, text: String) -> (String, Inserted) {
    if !to.data.is_numeric() || kind(to) != from {
        return (text.clone(), Inserted::Text(text));
    }
    let shown = if from == Kind::Plain { text } else { to.format.format(x) };
    (shown, Inserted::Number(x))
}

/// The part of a path after its last separator. The path can come from another system, so both separators count.
fn file_name(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or_default()
}

impl Column {
    /// Why nothing can be put into this column's cells by hand: its values are calculated and the next calculation
    /// would replace them. `None` for a column of the user's own values.
    pub fn calculated(&self) -> Option<&'static str> {
        if self.is_locked() {
            Some("That column is calculated from a formula; change the formula in Set Column Values")
        } else if self.analysis.is_some() {
            Some("That column is the result of an analysis that recalculates, which would replace the cell")
        } else {
            None
        }
    }

    /// Whether `value` makes this Numeric column a Text & Numeric one.
    pub fn gets_text_from(&self, value: &Inserted) -> bool {
        self.storage() == Storage::Numeric && matches!(value, Inserted::Text(_))
    }
}

impl Project {
    /// What Insert Variables... offers for the cell of `column` at `row`; `path` is the project's file, if it has one.
    /// Facts without a value are left out. Empty when the column is gone.
    pub fn insertable(&self, path: Option<&Path>, column: ColumnId, row: usize) -> Vec<Entry> {
        let Some((book, sheet, to)) = self.locate(column) else { return Vec::new() };
        let mut list = Vec::new();
        let mut text = |group, name: &str, text: &str| {
            if !text.trim().is_empty() {
                let value = text_value(to, text);
                list.push(Entry { group, name: name.to_string(), shown: text.to_string(), value });
            }
        };
        if let Some(path) = path {
            text("Project", "Project Name", &path.file_stem().unwrap_or_default().to_string_lossy());
            text("Project", "Project Path", &path.to_string_lossy());
        }
        text("Workbook", "Short Name", &book.name);
        text("Workbook", "Long Name", &book.long_name);
        text("Workbook", "Comments", self.window_comments(book.id));
        text("Sheet", "Sheet Name", &sheet.name);
        text("Sheet", "Long Name", &sheet.long_name);
        text("Sheet", "Comments", &sheet.comments);
        text("Column", "Short Name", &to.short_name);
        text("Column", "Long Name", &to.long_name);
        text("Column", "Units", &to.units);
        text("Column", "Comments", &to.comments);
        if let Some(source) = &book.source {
            text("Imported File", "File Name", file_name(&source.path));
            text("Imported File", "File Path", &source.path);
            text("Imported File", "Importer", &source.importer);
        }
        let mut index = |group, name: &str, i: Option<usize>, after: &str| {
            let Some(i) = i else { return };
            let (shown, value) = number_entry(to, Kind::Plain, (i + 1) as f64, (i + 1).to_string());
            let at =
                list.iter().rposition(|e: &Entry| e.group == group && e.name == after).map_or(list.len(), |p| p + 1);
            list.insert(at, Entry { group, name: name.to_string(), shown, value });
        };
        index("Sheet", "Sheet Index", book.sheets.iter().position(|s| s.column(column).is_some()), "Sheet Name");
        index("Column", "Column Index", sheet.columns.iter().position(|c| c.id == column), "Short Name");
        for n in book.names.iter().filter(|n| !n.is_range() && !n.is_block()) {
            // The cell itself: there is nothing to insert.
            if (n.column, n.row) == (column, row) {
                continue;
            }
            let Some(from) = book.sheets.iter().find_map(|s| s.column(n.column)) else { continue };
            let (shown, value) = match from.data.text_cell(n.row) {
                Some(t) if !t.trim().is_empty() => (t.to_string(), text_value(to, t)),
                Some(_) => continue,
                None => match from.numeric().and_then(|v| v.get(n.row)) {
                    Some(&x) if !x.is_nan() => {
                        let kind = kind(from);
                        let text = if kind == Kind::Plain { full_text(x) } else { from.cell_text(n.row) };
                        // A month or weekday number out of its range shows nothing.
                        if text.is_empty() {
                            continue;
                        }
                        number_entry(to, kind, x, text)
                    }
                    _ => continue,
                },
            };
            list.push(Entry { group: "Names", name: n.name.clone(), shown, value });
        }
        list
    }

    /// Puts `value` into the cell of `column` at `row` and ends the cell's link or formula. Every other value of the
    /// column stays: a Numeric column that gets a text becomes Text & Numeric with the same numbers. Refused for a
    /// calculated column and one that is gone.
    pub fn insert_cell_value(&mut self, column: ColumnId, row: usize, value: &Inserted) -> Result<(), String> {
        let c = self.column(column).ok_or("The cell's column was deleted; nothing was inserted")?;
        if let Some(reason) = c.calculated() {
            return Err(reason.to_string());
        }
        self.drop_cell_link(column, row);
        self.drop_cell_formula(column, row);
        let c = self.column_mut(column).expect("found above");
        if c.gets_text_from(value) {
            c.data = ColumnData::mixed_numbers(c.numeric().unwrap_or_default().to_vec());
        }
        let grow = |numbers: &mut Vec<f64>| {
            if row >= numbers.len() {
                numbers.resize(row + 1, f64::NAN);
            }
        };
        match (&mut c.data, value) {
            (ColumnData::Text(texts), value) => {
                let texts = Arc::make_mut(texts);
                if row >= texts.len() {
                    texts.resize(row + 1, String::new());
                }
                texts[row] = match value {
                    Inserted::Text(t) => t.clone(),
                    Inserted::Number(x) => full_text(*x),
                };
            }
            // Not `Column::set_cell_text`, which reads a text as typed: `1e5` as a number, `nan` as nothing.
            (ColumnData::Mixed { numbers, texts }, Inserted::Text(t)) => {
                let numbers = Arc::make_mut(numbers);
                grow(numbers);
                numbers[row] = f64::NAN;
                Arc::make_mut(texts).insert(row, t.clone());
            }
            (ColumnData::Mixed { numbers, texts }, Inserted::Number(x)) => {
                let numbers = Arc::make_mut(numbers);
                grow(numbers);
                numbers[row] = *x;
                Arc::make_mut(texts).remove(&row);
            }
            (ColumnData::Numeric(numbers), Inserted::Number(x)) => {
                let numbers = Arc::make_mut(numbers);
                grow(numbers);
                numbers[row] = *x;
            }
            (ColumnData::Numeric(_), Inserted::Text(_)) => unreachable!("made Text & Numeric above"),
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{AnalysisMark, Designation, FormulaState, RecalcMode};
    use crate::datetime::{DatePattern, TimePattern};
    use crate::format::FormatCode;
    use crate::history::Document;
    use crate::ids::WindowId;
    use crate::worksheet::ImportSource;

    /// A book with a column of `data`.
    fn book(data: ColumnData) -> (Project, WindowId, ColumnId) {
        let mut p = Project::new();
        let b = p.add_workbook("");
        let c = p.add_column(b, 0, Designation::Y, data).unwrap();
        (p, b, c)
    }

    fn find(p: &Project, column: ColumnId, group: &str, name: &str) -> Option<Entry> {
        p.insertable(None, column, 0).into_iter().find(|e| e.group == group && e.name == name)
    }

    /// Inserts an entry into the cell and gives the cell's text as the grid shows it.
    fn insert(p: &mut Project, column: ColumnId, row: usize, group: &str, name: &str) -> String {
        let e = find(p, column, group, name).unwrap_or_else(|| panic!("no {group} {name}"));
        p.insert_cell_value(column, row, &e.value).unwrap();
        let text = p.column(column).unwrap().shown_text(row);
        assert_eq!(text, e.shown, "the cell gets what the list shows");
        text
    }

    fn bits(c: &Column) -> Vec<u64> {
        c.numeric().unwrap().iter().map(|x| x.to_bits()).collect()
    }

    #[test]
    fn a_text_in_a_numeric_column_changes_no_other_value() {
        let odd = f64::from_bits(0x7ff8_0000_0000_1234);
        let values = vec![0.1 + 0.2, -0.0, 46_000.75, odd, f64::INFINITY, 1e-300];
        for format in [NumberFormat::General, NumberFormat::Decimal(2), NumberFormat::Date(DatePattern::default())] {
            let (mut p, b, c) = book(ColumnData::numeric(values.clone()));
            p.column_mut(c).unwrap().format = format;
            p.column_mut(c).unwrap().mask.insert(2);
            p.workbook_mut(b).unwrap().long_name = "Run A".into();
            let before = p.column(c).unwrap().clone();
            assert_eq!(insert(&mut p, c, 2, "Workbook", "Long Name"), "Run A");
            let after = p.column(c).unwrap();
            assert_eq!(after.storage(), Storage::Mixed);
            for r in [0, 1, 3, 4, 5] {
                assert_eq!(bits(after)[r], bits(&before)[r], "row {r} in {format:?}");
                assert_eq!(after.shown_text(r), before.shown_text(r), "row {r} in {format:?}");
            }
            assert!(after.numeric().unwrap()[2].is_nan(), "calculations read the text as missing");
            assert_eq!((after.len(), &after.format, &after.mask), (6, &before.format, &before.mask));
        }
    }

    #[test]
    fn a_text_that_reads_as_a_number_stays_what_the_list_shows() {
        let texts = ["007", "1e5", "nan", "inf", "-inf", "NaN", "+5", "5.", "1E+23", "--", " 7", "0.123456789", "=1+1"];
        let columns = [
            ColumnData::numeric(vec![1.0, 2.0]),
            ColumnData::mixed_numbers(vec![1.0, 2.0]),
            ColumnData::text(vec!["1".into(), "2".into()]),
        ];
        for data in columns {
            for t in texts {
                let (mut p, b, c) = book(data.clone());
                p.workbook_mut(b).unwrap().sheets[0].name = t.into();
                assert_eq!(insert(&mut p, c, 0, "Sheet", "Sheet Name"), t);
                let col = p.column(c).unwrap();
                assert_eq!(col.data.text_cell(0), Some(t));
                assert_eq!(col.shown_text(1), "2");
                assert_eq!(p.cell_formula(c, 0), None, "never a cell formula");
            }
            let (mut p, b, c) = book(data.clone());
            p.workbook_mut(b).unwrap().sheets[0].name = "2024".into();
            insert(&mut p, c, 0, "Sheet", "Sheet Name");
            assert_eq!(p.column(c).unwrap().numeric().map(|v| v[0]), data.is_numeric().then_some(2024.0));
            assert_eq!(
                p.column(c).unwrap().storage(),
                book(data).0.workbooks().next().unwrap().sheets[0].columns[0].storage()
            );
        }
        // Where the number would show as something else, the text goes in.
        for format in [
            NumberFormat::Decimal(2),
            NumberFormat::Date(DatePattern::default()),
            NumberFormat::Month(Default::default()),
        ] {
            let (mut p, b, c) = book(ColumnData::numeric(vec![1.0, 2.0]));
            p.column_mut(c).unwrap().format = format;
            for name in ["2024", "1000000000"] {
                p.workbook_mut(b).unwrap().sheets[0].name = name.into();
                assert_eq!(insert(&mut p, c, 0, "Sheet", "Sheet Name"), name);
            }
        }
    }

    #[test]
    fn an_index_is_a_number_but_never_a_date_a_month_or_a_weekday() {
        let (mut p, _, c) = book(ColumnData::numeric(vec![5.0]));
        assert_eq!(insert(&mut p, c, 3, "Column", "Column Index"), "1");
        let v = p.column(c).unwrap().numeric().unwrap();
        assert!(v.len() == 4 && v[0] == 5.0 && v[1].is_nan() && v[2].is_nan() && v[3] == 1.0, "{v:?}");
        assert_eq!(p.column(c).unwrap().storage(), Storage::Numeric);
        for format in [
            NumberFormat::Date(DatePattern::default()),
            NumberFormat::Time(TimePattern::default()),
            NumberFormat::DateTime(DatePattern::default(), TimePattern::default()),
            NumberFormat::Month(Default::default()),
            NumberFormat::Weekday(Default::default()),
            // Custom date and time formats: a `D` form is a date, and an elapsed time `TDDD:HH` is a time.
            NumberFormat::Custom(FormatCode::new("Dyyyy-MM-dd").unwrap()),
            NumberFormat::Custom(FormatCode::new("TDDD:HH").unwrap()),
            // Custom month and weekday forms: a number in them is a month or a weekday name, not a plain number.
            NumberFormat::Custom(FormatCode::new("CM0").unwrap()),
            NumberFormat::Custom(FormatCode::new("CD2").unwrap()),
        ] {
            p.column_mut(c).unwrap().format = format;
            assert_eq!(insert(&mut p, c, 1, "Sheet", "Sheet Index"), "1", "{format:?}");
        }
        let (mut p, _, c) = book(ColumnData::text(vec!["x".into()]));
        assert_eq!(insert(&mut p, c, 2, "Column", "Column Index"), "1");
        assert_eq!(p.column(c).unwrap().text().unwrap(), ["x", "", "1"]);
    }

    #[test]
    fn empty_cells_and_texts_of_the_column_stay() {
        let data = ColumnData::mixed_with_blanks(
            vec![1.0, f64::NAN, f64::NAN, f64::NAN],
            [(1, String::new()), (2, "nan".to_string()), (6, "end".to_string())].into(),
        );
        let (mut p, _, c) = book(data);
        insert(&mut p, c, 3, "Sheet", "Sheet Name");
        let col = p.column(c).unwrap();
        assert!(col.data.is_empty_cell(1));
        assert_eq!((0..7).map(|r| col.shown_text(r)).collect::<Vec<_>>(), ["1", "", "nan", "Sheet1", "", "", "end"]);
        assert_eq!(insert(&mut p, c, 2, "Sheet", "Sheet Index"), "1", "a number over a text");
        assert_eq!(p.column(c).unwrap().data.text_cell(2), None);
    }

    #[test]
    fn a_linked_and_a_formula_cell_become_plain_cells() {
        let (mut p, b, c) = book(ColumnData::numeric(vec![1.0, 2.0, 3.0]));
        let from = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![7.0, 8.0])).unwrap();
        let mut doc = Document::new(p);
        doc.edit("links", |p| {
            let s = &mut p.workbook_mut(b).unwrap().sheets[0];
            s.set_cell_link(c, 0, Some((from, 0)));
            s.set_cell_link(c, 2, Some((from, 1)));
            p.set_cell_formula(c, 1, "B1*2")
        })
        .unwrap();
        let shown =
            |d: &Document| -> Vec<String> { (0..3).map(|r| d.project().column(c).unwrap().shown_text(r)).collect() };
        assert_eq!(shown(&doc), ["7", "14", "8"]);
        let before = doc.project().clone();
        for row in [0, 1] {
            let value = find(doc.project(), c, "Sheet", "Sheet Name").unwrap().value;
            doc.edit("Insert Variable", |p| p.insert_cell_value(c, row, &value)).unwrap();
        }
        doc.apply("source", |p| p.column_mut(from).unwrap().set_cell_text(0, "50"));
        assert_eq!(shown(&doc), ["Sheet1", "Sheet1", "8"]);
        let s = &doc.project().workbook(b).unwrap().sheets[0];
        assert!(s.cell_formulas.is_empty() && s.cell_links.len() == 1, "the other link stays");
        for _ in 0..3 {
            doc.undo();
        }
        assert!(doc.project() == &before);
    }

    #[test]
    fn a_named_cell_of_a_custom_month_or_weekday_gives_its_name() {
        let (mut p, b, c) = book(ColumnData::numeric(vec![1.0]));
        let month = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![3.0])).unwrap();
        p.column_mut(month).unwrap().format = NumberFormat::Custom(FormatCode::new("CM0").unwrap());
        let shown = p.column(month).unwrap().shown_text(0);
        assert!(shown.chars().all(|ch| ch.is_alphabetic()), "a month name, not a number: {shown}");
        p.define_name("Month", month, 0).unwrap();
        let e = find(&p, c, "Names", "Month").unwrap();
        assert_eq!(e.shown, shown);
        assert_eq!(e.value, Inserted::Text(shown));
    }

    #[test]
    fn named_cells_give_their_text_number_or_date() {
        let long = 0.123_456_789_012_345_68;
        let (mut p, b, c) = book(ColumnData::numeric(vec![1.0]));
        let from = ColumnData::mixed(vec![long, f64::NAN, f64::NAN, 1e300], [(1, "007".to_string())].into());
        let from = p.add_column(b, 0, Designation::Y, from).unwrap();
        let days = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![2_460_432.0])).unwrap();
        let date = NumberFormat::Date(DatePattern::default());
        p.column_mut(days).unwrap().format = date;
        let day = p.column(days).unwrap().shown_text(0);
        for (name, column, row) in [
            ("Rate", from, 0),
            ("Code", from, 1),
            ("Missing", from, 2),
            ("Huge", from, 3),
            ("Past", from, 90),
            ("Day", days, 0),
            ("Self", c, 0),
        ] {
            p.define_name(name, column, row).unwrap();
        }
        p.define_range("Several", from, 0, 2).unwrap();
        p.define_block("Block", from, days, 0, 1).unwrap();
        let names = |p: &Project, c, row| -> Vec<(String, String)> {
            let list = p.insertable(None, c, row).into_iter().filter(|e| e.group == "Names");
            list.map(|e| (e.name, e.shown)).collect()
        };
        let want = [("Rate", "0.12345678901234568"), ("Code", "007"), ("Huge", "1e300"), ("Day", day.as_str())];
        assert_eq!(
            names(&p, c, 0),
            want.map(|(a, b)| (a.to_string(), b.to_string())),
            "no empty cells, no ranges, not itself"
        );
        assert_eq!(names(&p, c, 1).last().unwrap(), &("Self".to_string(), "1".to_string()));

        let value = |p: &Project, to, name: &str| find(p, to, "Names", name).unwrap().value;
        assert_eq!(value(&p, c, "Rate"), Inserted::Number(long));
        assert_eq!(value(&p, c, "Code"), Inserted::Text("007".into()));
        assert_eq!(value(&p, c, "Day"), Inserted::Text(day.clone()), "not a bare day number");
        // Into other dates it is the day, shown in their format; plain numbers go there as text.
        assert_eq!(value(&p, days, "Rate"), Inserted::Text("0.12345678901234568".into()));
        p.define_name("Rate", c, 0).unwrap();
        for format in [NumberFormat::DateTime(DatePattern::default(), TimePattern::default()), date] {
            p.column_mut(c).unwrap().format = format;
            assert_eq!(value(&p, c, "Day"), Inserted::Number(2_460_432.0));
            insert(&mut p, c, 0, "Names", "Day");
        }
        p.column_mut(c).unwrap().format = NumberFormat::Time(TimePattern::default());
        assert_eq!(value(&p, c, "Day"), Inserted::Text(day.clone()), "a time of day cannot show a day");
        // A name whose column is gone is not listed.
        p.workbook_mut(b).unwrap().sheets[0].columns.retain(|c| c.id != from);
        assert!(find(&p, days, "Names", "Code").is_none());
    }

    #[test]
    fn facts_without_a_value_are_not_listed() {
        let (mut p, b, c) = book(ColumnData::default());
        let list = |p: &Project, path: Option<&str>| -> Vec<String> {
            let list = p.insertable(path.map(Path::new), c, 0);
            list.into_iter().map(|e| format!("{}/{}={}", e.group, e.name, e.shown)).collect()
        };
        assert_eq!(
            list(&p, None),
            [
                "Workbook/Short Name=Book1",
                "Sheet/Sheet Name=Sheet1",
                "Sheet/Sheet Index=1",
                "Column/Short Name=A",
                "Column/Column Index=1"
            ]
        );
        p.set_window_comments(b, "first\nsecond");
        let w = p.workbook_mut(b).unwrap();
        w.long_name = "Book".into();
        w.source = Some(ImportSource::new("C:\\Data\\run 7.csv", "ascii"));
        w.sheets[0].long_name = "Sheet".into();
        w.sheets[0].comments = " \n".into();
        let col = p.column_mut(c).unwrap();
        (col.long_name, col.units, col.comments) = ("Force".into(), "N".into(), "raw".into());
        let sep = std::path::MAIN_SEPARATOR;
        assert_eq!(
            list(&p, Some(&format!("dir{sep}my.work.argos"))),
            [
                "Project/Project Name=my.work".to_string(),
                format!("Project/Project Path=dir{sep}my.work.argos"),
                "Workbook/Short Name=Book1".into(),
                "Workbook/Long Name=Book".into(),
                "Workbook/Comments=first\nsecond".into(),
                "Sheet/Sheet Name=Sheet1".into(),
                "Sheet/Sheet Index=1".into(),
                "Sheet/Long Name=Sheet".into(),
                "Column/Short Name=A".into(),
                "Column/Column Index=1".into(),
                "Column/Long Name=Force".into(),
                "Column/Units=N".into(),
                "Column/Comments=raw".into(),
                "Imported File/File Name=run 7.csv".into(),
                "Imported File/File Path=C:\\Data\\run 7.csv".into(),
                "Imported File/Importer=ascii".into(),
            ]
        );
        assert_eq!(insert(&mut p, c, 0, "Workbook", "Comments"), "first\nsecond");
        assert_eq!(file_name("/data/a b.csv"), "a b.csv");
        assert_eq!(p.insertable(None, ColumnId(999), 0), []);
    }

    #[test]
    fn calculated_and_deleted_columns_are_refused_unchanged() {
        let (mut p, b, a) = book(ColumnData::numeric(vec![1.0, 2.0]));
        let f = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![])).unwrap();
        p.set_column_values_with(f, "col(A)*2", None, RecalcMode::Auto).unwrap();
        let r = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![3.0])).unwrap();
        p.column_mut(r).unwrap().analysis = Some(AnalysisMark { mode: RecalcMode::Auto, state: FormulaState::Current });
        let before = p.clone();
        let text = Inserted::Text("x".into());
        assert!(p.insert_cell_value(f, 0, &text).unwrap_err().contains("formula"));
        assert!(p.insert_cell_value(r, 0, &text).unwrap_err().contains("analysis"));
        assert!(p.insert_cell_value(ColumnId(999), 0, &text).unwrap_err().contains("deleted"));
        assert!(p == before);
        assert_eq!(p.column(a).unwrap().calculated(), None);
        // The formula reads the text as it reads any text cell; the other rows stay.
        let mut doc = Document::new(p);
        doc.edit("Insert Variable", |p| p.insert_cell_value(a, 0, &text)).unwrap();
        assert_eq!(doc.project().column(f).unwrap().numeric().unwrap()[1], 4.0);
    }
}

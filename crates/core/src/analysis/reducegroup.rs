//! Data Manipulation > Reduce by Group as a tool of `Project::analyze` (T801; Origin's `reducexy`). The numerics are
//! in `argos_calc::reducegroup`; the rules and their evidence are in `docs/spec/analysis-tools.md` section 12.4.

use std::collections::HashMap;

use super::*;
use calc::{GroupMethod, GroupReduceOptions, reduce_by_group};

/// What [`Tool::ReduceByGroup`] does.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReduceByGroupSpec {
    pub options: GroupReduceOptions,
    /// The reference columns of By Reference Column(s), in the sheet of the input.
    pub reference: Vec<ColumnId>,
    /// Also write the values of the reference columns, one per group (Origin's "Output Group Info").
    pub group_info: bool,
}

impl Default for ReduceByGroupSpec {
    fn default() -> Self {
        ReduceByGroupSpec { options: GroupReduceOptions::default(), reference: Vec::new(), group_info: true }
    }
}

impl ReduceByGroupSpec {
    /// The reference columns the run reads: none unless the groups come from them.
    pub fn used_reference(&self) -> &[ColumnId] {
        if self.options.method == GroupMethod::Reference { &self.reference } else { &[] }
    }
}

/// Reads a length of X typed in the window or on the command line: a number, or for date-time X a number with a unit
/// ("1 hour", "30min", "0.5 day"), given in days. `None` when it is neither.
pub fn parse_x_length(text: &str) -> Option<f64> {
    let t = text.trim().to_ascii_lowercase();
    if let Ok(v) = t.parse::<f64>() {
        return Some(v);
    }
    let at = t.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+')))?;
    let number: f64 = t[..at].trim().parse().ok()?;
    // Per day, so that whole parts of a day come out as the date-time columns hold them.
    let per_day = match t[at..].trim() {
        "week" | "weeks" => return Some(number * 7.0),
        "d" | "day" | "days" => 1.0,
        "h" | "hr" | "hrs" | "hour" | "hours" => 24.0,
        "min" | "mins" | "minute" | "minutes" => 1440.0,
        "s" | "sec" | "secs" | "second" | "seconds" => 86_400.0,
        "ms" | "millisecond" | "milliseconds" => 86_400_000.0,
        _ => return None,
    };
    Some(number / per_day)
}

/// Reads an X value: a number, a date, a time or both in any form a worksheet cell takes. A date that could be day or
/// month first is refused.
pub fn parse_x_value(text: &str) -> Option<f64> {
    let t = text.trim();
    t.parse::<f64>().ok().or_else(|| {
        crate::datetime::parse(t, crate::datetime::DateOrder::Mdy).filter(|p| !p.ambiguous).map(|p| p.value)
    })
}

/// The columns of the run, each with its number format, in the order they are written, and the notes. `first_number`
/// is the number of the first pair: `ReducedX1` and `ReducedY1`.
pub(super) fn run(
    spec: &ReduceByGroupSpec,
    sheet: &Worksheet,
    inputs: &[Input<'_>],
    first_number: usize,
) -> Result<(Vec<(SheetColumn, NumberFormat)>, Vec<String>), AnalysisError> {
    let opts = &spec.options;
    let reference = spec
        .used_reference()
        .iter()
        .map(|&id| Reference::read(sheet, id))
        .collect::<Result<Vec<Reference<'_>>, AnalysisError>>()?;
    if opts.method == GroupMethod::Reference && reference.is_empty() {
        return Err(AnalysisError::BadOption("choose at least one reference column".into()));
    }
    let mut out = Vec::new();
    let mut notes = Vec::new();
    for (k, inp) in inputs.iter().enumerate() {
        let n = first_number + k;
        let rows = inp.first..=inp.last;
        // Groups of reference values are numbered in the order they appear in the rows that have data.
        let mut numbers: HashMap<Vec<RefKey>, usize> = HashMap::new();
        let keys: Vec<Option<usize>> = rows
            .clone()
            .map(|row| {
                if reference.is_empty() || !(inp.x[row].is_finite() && inp.y[row].is_finite()) {
                    return None;
                }
                let key: Vec<RefKey> = reference.iter().map(|r| r.key(row)).collect::<Option<_>>()?;
                let next = numbers.len();
                Some(*numbers.entry(key).or_insert(next))
            })
            .collect();
        let r = reduce_by_group(inp.xs(), inp.ys(), &keys, opts)
            .map_err(|e| AnalysisError::BadOption(format!("column {} cannot be reduced: {e}", inp.short)))?;

        let source = sheet.column(inp.id);
        // Origin puts a long name in quotes and gives the short name as it is.
        let name = match source.map(|c| c.long_name.as_str()) {
            Some(long) if !long.is_empty() => format!("\"{long}\""),
            _ => inp.short.clone(),
        };
        // Dates and times stay readable.
        let x_format = sheet
            .column_index(inp.id)
            .filter(|_| source.is_some_and(|c| c.sampling.is_none()))
            .and_then(|i| sheet.x_for(i))
            .map(|c| c.format)
            .filter(NumberFormat::is_date_time)
            .unwrap_or_default();
        notes.push(format!("{}: {} input points, {} output points", inp.short, r.points, r.x.len()));
        let ranges = |n: usize| if n == 1 { "1 X range holds".to_string() } else { format!("{n} X ranges hold") };
        if r.skipped > 0 {
            notes.push(format!("{}: {} no point and have no row", inp.short, ranges(r.skipped)));
        }
        if r.empty() > 0 {
            notes.push(if opts.divide == GroupDivide::SourceX {
                format!(
                    "{}: {} no point; the Y there is 0, as Origin's help shows it (missing with Divide XY by Binning X)",
                    inp.short,
                    ranges(r.empty())
                )
            } else {
                format!("{}: {} no point; the Y there is missing", inp.short, ranges(r.empty()))
            });
        }
        if r.outside > 0 {
            let one = r.outside == 1;
            let why = match (opts.method == GroupMethod::Reference, one) {
                (true, true) => "it has no reference value",
                (true, false) => "they have no reference value",
                (false, true) => "it lies outside the X ranges",
                (false, false) => "they lie outside the X ranges",
            };
            let points = if one { "point" } else { "points" };
            notes.push(format!("{}: {} {points} left out: {why}", inp.short, r.outside));
        }
        let first_rows: Vec<usize> = r.first_row.iter().flatten().map(|i| inp.first + i).collect();
        out.push((
            SheetColumn {
                designation: Designation::X,
                long_name: format!("ReducedX{n}"),
                units: inp.x_units.clone(),
                comments: String::new(),
                data: ColumnData::numeric(r.x),
            },
            x_format,
        ));
        out.push((
            SheetColumn {
                designation: Designation::Y,
                long_name: format!("ReducedY{n}"),
                units: inp.units.clone(),
                comments: format!("Reduction with {} of {name}{}", opts.merged_y.word(), inp.range_note()),
                data: ColumnData::numeric(r.y),
            },
            NumberFormat::General,
        ));
        if spec.group_info {
            for r in &reference {
                out.push((
                    SheetColumn {
                        designation: Designation::Label,
                        long_name: r.column.display_name().to_string(),
                        units: r.column.units.clone(),
                        comments: "Group information".to_string(),
                        data: r.values_at(&first_rows),
                    },
                    r.column.format,
                ));
            }
        }
    }
    Ok((out, notes))
}

/// The value of a reference cell as a key of its group.
#[derive(PartialEq, Eq, Hash)]
enum RefKey {
    Number(u64),
    Text(String),
}

/// A reference column with its numbers as analysis reads them.
struct Reference<'a> {
    column: &'a Column,
    numbers: Option<Cow<'a, [f64]>>,
}

impl<'a> Reference<'a> {
    fn read(sheet: &'a Worksheet, id: ColumnId) -> Result<Self, AnalysisError> {
        let column = sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id))?;
        Ok(Reference { column, numbers: sheet.values_of(column) })
    }

    fn text(&self, row: usize) -> Option<&str> {
        let masked = !self.column.mask_disabled && self.column.mask.contains(&row);
        self.column.data.text_cell(row).filter(|_| !masked).map(str::trim).filter(|t| !t.is_empty())
    }

    fn number(&self, row: usize) -> Option<f64> {
        self.numbers.as_ref()?.get(row).copied().filter(|v| !v.is_nan())
    }

    /// `None` for a missing cell.
    fn key(&self, row: usize) -> Option<RefKey> {
        // 0 and -0 are one value.
        let number = |v: f64| RefKey::Number((v + 0.0).to_bits());
        self.text(row).map(|t| RefKey::Text(t.to_string())).or_else(|| self.number(row).map(number))
    }

    /// The cells at `rows`: numbers when all are numbers.
    fn values_at(&self, rows: &[usize]) -> ColumnData {
        if rows.iter().all(|&r| self.text(r).is_none()) {
            return ColumnData::numeric(rows.iter().map(|&r| self.number(r).unwrap_or(f64::NAN)).collect());
        }
        ColumnData::text(
            rows.iter()
                .map(|&r| match (self.text(r), self.number(r)) {
                    (Some(t), _) => t.to_string(),
                    (None, Some(v)) => self.column.format.format(v),
                    (None, None) => String::new(),
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{FormulaState, RecalcMode};
    use crate::datetime;
    use calc::{MergedX, MergedY};

    /// A(X), B(Y) "Signal", C text, D numbers.
    fn setup() -> (Project, Vec<ColumnId>, WindowId) {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let v = |v: &[f64]| ColumnData::numeric(v.to_vec());
        let ids = vec![
            p.add_column(book, 0, Designation::X, v(&[0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0])).unwrap(),
            p.add_column(book, 0, Designation::Y, v(&[1.0, 3.0, 5.0, 7.0, 9.0, 11.0, f64::NAN])).unwrap(),
            p.add_column(
                book,
                0,
                Designation::Y,
                ColumnData::text(["b", "a", "b", "", " a", "b", "z"].map(String::from).to_vec()),
            )
            .unwrap(),
            p.add_column(book, 0, Designation::Y, v(&[1.0, 1.0, 2.0, 2.0, 1.0, 1.0, 9.0])).unwrap(),
        ];
        p.column_mut(ids[1]).unwrap().long_name = "Signal".into();
        p.column_mut(ids[1]).unwrap().units = "V".into();
        (p, ids, book)
    }

    fn by_reference(reference: Vec<ColumnId>) -> ReduceByGroupSpec {
        let options = GroupReduceOptions { method: GroupMethod::Reference, ..Default::default() };
        ReduceByGroupSpec { options, reference, group_info: true }
    }

    fn req(y: ColumnId, spec: ReduceByGroupSpec) -> Request {
        Request { columns: vec![y], rows: RowRange::All, tool: Tool::ReduceByGroup(spec) }
    }

    #[test]
    fn the_columns_go_to_the_end_of_the_sheet_and_count_up() {
        let (mut p, ids, book) = setup();
        let mut spec = ReduceByGroupSpec::default();
        spec.options.points = Some(3);
        let r = p.analyze(&req(ids[1], spec.clone())).unwrap();
        let sheet = &p.workbook(book).unwrap().sheets[0];
        let (x, y) = (&sheet.columns[4], &sheet.columns[5]);
        assert_eq!((x.numeric().unwrap(), y.numeric().unwrap()), (&[1.0, 4.0][..], &[3.0, 9.0][..]));
        assert_eq!((x.long_name.as_str(), y.long_name.as_str()), ("ReducedX1", "ReducedY1"));
        assert_eq!((x.designation, y.designation), (Designation::X, Designation::Y));
        assert_eq!((y.units.as_str(), y.comments.as_str()), ("V", "Reduction with Average of \"Signal\""));
        assert_eq!(r.notes, ["B: 6 input points, 2 output points"]);
        spec.options.merged_y = MergedY::First;
        p.analyze(&req(ids[3], spec)).unwrap();
        let sheet = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(sheet.columns[7].long_name, "ReducedY2");
        assert_eq!(sheet.columns[7].comments, "Reduction with First of D", "without a long name");
    }

    #[test]
    fn reference_columns_group_by_text_and_number_and_come_with_the_result() {
        let (mut p, ids, book) = setup();
        p.analyze(&req(ids[1], by_reference(vec![ids[2], ids[3]]))).unwrap();
        // (b, 1) rows 1 and 6, (a, 1) rows 2 and 5, (b, 2) row 3; row 4 has no text, row 7 no Y.
        let sheet = &p.workbook(book).unwrap().sheets[0];
        let c = &sheet.columns[4..];
        assert_eq!(c.len(), 4);
        assert_eq!(c[0].numeric().unwrap(), [2.5, 2.5, 2.0]);
        assert_eq!(c[1].numeric().unwrap(), [6.0, 6.0, 5.0]);
        assert_eq!(
            (c[2].designation, c[2].data.text_cell(0), c[2].data.text_cell(1)),
            (Designation::Label, Some("b"), Some("a"))
        );
        assert_eq!(c[3].numeric().unwrap(), [1.0, 1.0, 2.0]);
        // Without the group information, and the refusals.
        let spec = ReduceByGroupSpec { group_info: false, ..by_reference(vec![ids[3]]) };
        assert_eq!(p.analyze(&req(ids[1], spec)).unwrap().new_columns.len(), 2);
        assert!(p.analyze(&req(ids[1], by_reference(vec![]))).unwrap_err().to_string().contains("reference column"));
        // Chosen columns do not count while the groups come from something else.
        let spec = ReduceByGroupSpec { reference: vec![ids[2]], ..Default::default() };
        assert_eq!(p.analyze(&req(ids[1], spec)).unwrap().new_columns.len(), 2);
    }

    #[test]
    fn an_auto_run_follows_the_data_and_its_reference_column() {
        let (mut p, ids, book) = setup();
        let request = req(ids[1], by_reference(vec![ids[2]]));
        let out = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap().new_columns;
        assert_eq!(p.numeric(out[1]).unwrap(), [17.0 / 3.0, 6.0]);
        let before = p.clone();
        p.column_mut(ids[2]).unwrap().data = ColumnData::text(vec!["c".into(); 7]);
        assert!(p.update_analysis_links(&before).is_empty());
        assert_eq!(p.numeric(out[1]).unwrap(), [6.0], "the same column, one group");
        assert_eq!(p.column(out[2]).unwrap().data.text_cell(0), Some("c"));
        assert_eq!(p.column(out[0]).unwrap().analysis.unwrap().state, FormulaState::Current);
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns.len(), 7);
        assert_eq!(p.analysis_links[0].sources(), [ids[1], ids[2]]);
        // An analysis template keeps the run with the new book's own columns.
        let t = crate::book_template::BookTemplate::analysis_from_workbook("t", &p, book).unwrap();
        let made = p.new_workbook_from_template(&t);
        let new_ids: Vec<ColumnId> = p.workbook(made).unwrap().sheets[0].columns.iter().map(|c| c.id).collect();
        assert_eq!(p.analysis_links[1].sources(), [new_ids[1], new_ids[2]]);
        // Saved and read again it is the same run; settings of another build read with defaults.
        let tool = &p.analysis_links[0].tool;
        let text = serde_json::to_string(tool).unwrap();
        assert_eq!(&serde_json::from_str::<crate::analysis_link::LinkTool>(&text).unwrap(), tool);
        let bare: ReduceByGroupSpec = serde_json::from_str("{}").unwrap();
        assert_eq!(bare, ReduceByGroupSpec::default());
    }

    #[test]
    fn hours_of_date_time_data_as_in_origins_example() {
        let mut p = Project::new();
        let book = p.add_workbook("Book1");
        let times = ["01:05:30", "01:30:30", "02:02:30", "04:22:30", "07:00:00"];
        let x: Vec<f64> = times.iter().map(|t| parse_x_value(&format!("2022-02-02 {t}")).unwrap()).collect();
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let format = datetime::parse("2022-02-02 01:05:30", datetime::DateOrder::Mdy).unwrap().format;
        p.column_mut(a).unwrap().format = format;
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0, 5.0])).unwrap();
        let options = GroupReduceOptions {
            method: GroupMethod::Increment,
            increment: parse_x_length("1hour"),
            start: parse_x_value("2022-02-02 01:00"),
            merged_x: MergedX::Begin,
            divide: GroupDivide::BinningX,
            ..Default::default()
        };
        let mut spec = ReduceByGroupSpec { options, ..Default::default() };
        for output in [OutputTarget::NextToInput, OutputTarget::NewSheet] {
            let r = p.analyze_to(&req(y, spec.clone()), &output).unwrap();
            let c = p.column(r.new_columns[0]).unwrap();
            assert_eq!(c.format, format);
            let shown: Vec<String> = c.numeric().unwrap().iter().map(|v| format.format(*v)).collect();
            let want: Vec<String> =
                (1..=7).map(|h| format.format(parse_x_value(&format!("2022-02-02 0{h}:00:00")).unwrap())).collect();
            assert_eq!(shown, want);
            let y = p.numeric(r.new_columns[1]).unwrap();
            assert_eq!((y[0], y[1], y[3], y[6]), (1.5, 3.0, 4.0, 5.0));
            assert!(y[2].is_nan() && y[4].is_nan() && y[5].is_nan());
            assert!(r.notes[1].contains("3 X ranges hold no point"), "{:?}", r.notes);
        }
        spec.options.divide = GroupDivide::SourceX;
        let r = p.analyze(&req(y, spec)).unwrap();
        assert_eq!(p.numeric(r.new_columns[1]).unwrap(), [2.0, 0.0, 0.0, 4.0, 0.0, 5.0, 0.0]);
        assert!(r.notes[1].contains("4 X ranges hold no point; the Y there is 0"), "{:?}", r.notes);
    }

    #[test]
    fn lengths_and_values_of_x_as_text() {
        for (text, want) in [
            ("0.25", 0.25),
            ("1e-3", 1e-3),
            (" 1 hour ", 1.0 / 24.0),
            ("30min", 30.0 / 1440.0),
            ("90 s", 90.0 / 86400.0),
            ("2 weeks", 14.0),
            ("1.5D", 1.5),
        ] {
            assert_eq!(parse_x_length(text), Some(want), "{text}");
        }
        for text in ["", "hour", "1 month", "1.2.3 s", "abc"] {
            assert_eq!(parse_x_length(text), None, "{text}");
        }
        assert_eq!(parse_x_value("-2.5"), Some(-2.5));
        assert_eq!(parse_x_value("12:00"), Some(0.5));
        assert_eq!(parse_x_value("05/06/2022"), None, "day or month first");
    }
}

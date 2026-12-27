//! Statistics > Stability Study as a tool of `Project::analyze` (T368; Origin 2027's Quality improvement app for
//! stability studies, not in Origin 2016, so the layout is Argos's own). The numerics are in
//! `argos_calc::stability`; `docs/spec/statistics.md` section 38 says what is computed and written.
//!
//! The chosen columns are the time, the response and, optionally, the batch (numbers or text). A time column in a date
//! or date-time format gives ages: days since the batch's own first date. Any other time column counts from its 0.

use super::dist::{GraphPlot, Output, XyGraph};
use super::statistics::num;
use super::survival::group_cell;
use super::*;
use crate::datetime::{DatePattern, TimePattern};
use crate::format::{Meaning, NumberFormat};
use crate::graph::{PlotKind, ScaleKind};
use calc::stability::{HORIZON, StabilityError, StabilityOptions, stability};
use std::collections::HashMap;

/// What [`Tool::Stability`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilitySpec {
    pub lower: Option<f64>,
    pub upper: Option<f64>,
    /// Confidence level of the bounds (0.95).
    pub confidence: f64,
    /// Significance level of the poolability tests (0.25, ICH Q1E).
    pub alpha: f64,
    pub graph: bool,
}

impl Default for StabilitySpec {
    fn default() -> Self {
        StabilitySpec { lower: None, upper: None, confidence: 0.95, alpha: 0.25, graph: true }
    }
}

fn column_of(name: &str, comments: &str, designation: Designation, values: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.to_string(),
        units: String::new(),
        comments: comments.to_string(),
        data: ColumnData::numeric(values),
    }
}

fn shelf(v: f64, unit: &str) -> String {
    if v.is_finite() { format!("{}{unit}", num(v)) } else { format!("beyond {HORIZON} times the longest time") }
}

/// The format of the start and expiry dates: the time column's own when it shows the whole date.
fn whole_date(format: NumberFormat) -> NumberFormat {
    let whole = |d: DatePattern| if d.is_whole() { d } else { DatePattern::Iso };
    match format {
        NumberFormat::Date(d) => NumberFormat::Date(whole(d)),
        NumberFormat::DateTime(d, t) => NumberFormat::DateTime(whole(d), t),
        NumberFormat::Custom(code) if !code.is_whole_date() => match code.meaning() {
            Meaning::Date => NumberFormat::Date(DatePattern::Iso),
            _ => NumberFormat::DateTime(DatePattern::Iso, TimePattern::Hms),
        },
        other => other,
    }
}

/// The study, and the formats of the sheet columns that hold dates (by position).
pub(super) fn run(
    spec: &StabilitySpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<(Output, Vec<(usize, NumberFormat)>), AnalysisError> {
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let (tc, yc, bc) = match columns {
        [t, y] => (column(*t)?, column(*y)?, None),
        [t, y, b] => (column(*t)?, column(*y)?, Some(column(*b)?)),
        _ => {
            return Err(AnalysisError::BadOption(
                "the stability study takes two or three columns: time, response and, optionally, batch".into(),
            ));
        }
    };
    let ts = sheet.values_of(tc).ok_or_else(|| AnalysisError::NotNumeric(tc.short_name.clone()))?;
    let ys = sheet.values_of(yc).ok_or_else(|| AnalysisError::NotNumeric(yc.short_name.clone()))?;
    let n = ts.len().max(ys.len()).max(bc.map_or(0, |b| b.data.len()));
    if n == 0 {
        return Err(AnalysisError::Empty(yc.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &yc.short_name, &[], n)?;
    let mut labels: Vec<String> = Vec::new();
    let mut points: Vec<(usize, f64, f64)> = Vec::new();
    // Dates: every batch ages from its own first date, also when the response of that row is missing or masked.
    let dates = tc.format.is_calendar_date();
    let mut first_dates: HashMap<String, f64> = HashMap::new();
    for r in first..=last {
        let Some(&t) = ts.get(r).filter(|t| t.is_finite()) else { continue };
        let label = match bc {
            Some(b) => match group_cell(b, r) {
                Some(l) => l,
                None => continue,
            },
            None => column_label(yc),
        };
        first_dates.entry(label.clone()).and_modify(|s| *s = s.min(t)).or_insert(t);
        let Some(&y) = ys.get(r).filter(|y| y.is_finite()) else { continue };
        let k = match labels.iter().position(|l| *l == label) {
            Some(k) => k,
            None => {
                labels.push(label);
                labels.len() - 1
            }
        };
        points.push((k, t, y));
    }
    // Numeric batch labels in increasing order.
    if labels.iter().all(|l| l.parse::<f64>().is_ok()) {
        let mut order: Vec<usize> = (0..labels.len()).collect();
        order.sort_by(|a, b| {
            labels[*a].parse::<f64>().unwrap_or(0.0).total_cmp(&labels[*b].parse::<f64>().unwrap_or(0.0))
        });
        let mut new_index = vec![0; labels.len()];
        for (new, old) in order.iter().enumerate() {
            new_index[*old] = new;
        }
        for p in &mut points {
            p.0 = new_index[p.0];
        }
        labels = order.iter().map(|i| labels[*i].clone()).collect();
    }
    let starts: Vec<f64> = labels.iter().map(|l| if dates { first_dates[l] } else { 0.0 }).collect();
    let ages: Vec<(usize, f64, f64)> = points.iter().map(|&(b, t, y)| (b, t - starts[b], y)).collect();
    // Times that lie farther from 0 than the study is long: dates kept as plain numbers, a calendar year, a clock.
    let earliest = ages.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
    let latest = ages.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let far = (!dates && earliest.max(-latest) > latest - earliest).then(|| {
        format!(
            "the times lie between {} and {}, farther from 0 than the study is long, and the shelf life counts from time 0; if they are dates or clock readings, give the column a date format or use the time since the start",
            num(earliest),
            num(latest)
        )
    });
    let opts =
        StabilityOptions { lower: spec.lower, upper: spec.upper, confidence: spec.confidence, alpha: spec.alpha };
    let s = stability(&ages, opts).map_err(|e| {
        AnalysisError::BadOption(match (&e, &far) {
            (StabilityError::OutAtStart, Some(why)) => format!("{e}: {why}"),
            (StabilityError::OutAtStart, None) if dates => format!("{e} (the first date of a batch)"),
            _ => e.to_string(),
        })
    })?;
    let mut table =
        ResultTable::new(&["N", "Intercept", "Slope", "Shelf life", "Prob (equal slopes)", "Prob (equal intercepts)"]);
    let slope_units = if dates { unit_ratio(&yc.units, "day", 1) } else { String::new() };
    let time_units = if dates { "days" } else { &tc.units };
    let row = |first: [f64; 4], start: f64, p: [f64; 2]| {
        let life = if first[3].is_finite() { first[3] } else { f64::NAN };
        let mut values = vec![first[0], first[1], first[2], life];
        if dates {
            values.extend([start, start + life]);
        }
        values.extend(p);
        values
    };
    let blank = vec![String::new(); if dates { 8 } else { 6 }];
    if dates {
        for (at, name) in [(4, "Start date"), (5, "Expiry date")] {
            table.headers.insert(at, name.into());
            table.date_columns.push((at, whole_date(tc.format)));
        }
    }
    for ((label, b), start) in labels.iter().zip(&s.batches).zip(&starts) {
        let mut units = blank.clone();
        units[1].clone_from(&yc.units);
        units[2].clone_from(&slope_units);
        units[3] = time_units.to_string();
        table.push_row(
            format!("Batch {label}"),
            row([b.n as f64, b.intercept, b.slope, b.shelf_life], *start, [f64::NAN; 2]),
            units,
        );
    }
    // Batches that started on different dates share a shelf life but no start and no expiry date.
    let same_start = starts.iter().all(|t| *t == starts[0]);
    let start = if same_start { starts[0] } else { f64::NAN };
    let mut units = blank.clone();
    units[2] = slope_units;
    units[3] = time_units.to_string();
    table.push_row(
        "All batches".into(),
        row([points.len() as f64, f64::NAN, f64::NAN, s.shelf_life], start, [s.p_slopes, s.p_intercepts]),
        units,
    );
    let pct = num(100.0 * spec.confidence);
    let sided = if spec.lower.is_some() && spec.upper.is_some() { "two-sided" } else { "one-sided" };
    let mut notes = vec![format!(
        "{} batch(es), {} points; model: {} (residual MSE {}, {} df); shelf life {} (the first time a {sided} {pct}% confidence bound of a batch mean reaches a limit).",
        labels.len(),
        points.len(),
        s.model.name(),
        num(s.mse),
        s.df,
        shelf(s.shelf_life, if dates { " days" } else { "" })
    )];
    if dates {
        let mut note = String::from(
            "Times are dates: the age of a batch is counted in days from its own first date; expiry date = start date + shelf life of the row.",
        );
        if same_start && s.shelf_life.is_finite() {
            note.push_str(&format!(" The shelf life ends on {}.", whole_date(tc.format).format(start + s.shelf_life)));
        } else if !same_start {
            note.push_str(" The batches start on different dates, so the study has a shelf life but no single expiry date: add it to the start date of a batch.");
        }
        notes.push(note);
    }
    if let Some(why) = far {
        notes.push(format!("Note: {why}."));
    }
    if labels.len() > 1 {
        notes.push(format!(
            "Poolability at {}: equal slopes Prob > F = {}{}.",
            num(spec.alpha),
            num(s.p_slopes),
            if s.p_intercepts.is_nan() {
                " (rejected: separate lines)".to_string()
            } else {
                format!(", equal intercepts Prob > F = {}", num(s.p_intercepts))
            }
        ));
    }
    let mut on_sheet = Vec::new();
    // The columns of the graph data that hold dates.
    let mut date_columns: Vec<usize> = Vec::new();
    let mut graph = None;
    if spec.graph {
        let begin = ages.iter().map(|p| p.1).fold(0.0, f64::min);
        let last_t = latest.max(0.0);
        let end = if s.shelf_life.is_finite() { s.shelf_life.max(last_t) } else { last_t } * 1.1;
        let curve: Vec<f64> = (0..=100).map(|i| begin + (end - begin) * f64::from(i) / 100.0).collect();
        let first_start = starts.iter().copied().fold(f64::INFINITY, f64::min);
        let last_start = starts.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let mut plots = Vec::new();
        for (b, label) in labels.iter().enumerate() {
            let comment = format!("Batch {label}");
            let (px, py): (Vec<f64>, Vec<f64>) = points.iter().filter(|p| p.0 == b).map(|p| (p.1, p.2)).unzip();
            let x = on_sheet.len();
            on_sheet.push(column_of(&column_label(tc), &comment, Designation::X, px));
            on_sheet.push(column_of(&column_label(yc), &comment, Designation::Y, py));
            let first = plots.len();
            plots.push(GraphPlot { x, y: x + 1, kind: PlotKind::Scatter, label: comment.clone(), line_of: None });
            let x2 = on_sheet.len();
            date_columns.extend([x, x2]);
            on_sheet.push(column_of(
                if dates { "Date" } else { "Time" },
                &comment,
                Designation::X,
                curve.iter().map(|t| starts[b] + t).collect(),
            ));
            on_sheet.push(column_of(
                "Fitted mean",
                &comment,
                Designation::Y,
                curve.iter().map(|t| s.mean(b, *t)).collect(),
            ));
            plots.push(GraphPlot {
                x: x2,
                y: x2 + 1,
                kind: PlotKind::Line,
                label: format!("Fit, {comment}"),
                line_of: Some(first),
            });
            for (side, sign, wanted) in [("Lower", -1.0, spec.lower.is_some()), ("Upper", 1.0, spec.upper.is_some())] {
                if !wanted {
                    continue;
                }
                let name = format!("{side} {pct}% bound");
                on_sheet.push(column_of(
                    &name,
                    &comment,
                    Designation::Y,
                    curve.iter().map(|t| s.mean(b, *t) + sign * s.half_width(b, *t)).collect(),
                ));
                plots.push(GraphPlot {
                    x: x2,
                    y: on_sheet.len() - 1,
                    kind: PlotKind::Line,
                    label: format!("{name}, {comment}"),
                    line_of: Some(first),
                });
            }
        }
        for (name, limit) in [("Lower limit", spec.lower), ("Upper limit", spec.upper)] {
            let Some(l) = limit else { continue };
            let x = on_sheet.len();
            date_columns.push(x);
            on_sheet.push(column_of(
                &format!("{name} X"),
                "Specification",
                Designation::X,
                vec![first_start + begin, last_start + end],
            ));
            on_sheet.push(column_of(name, "Specification", Designation::Y, vec![l, l]));
            plots.push(GraphPlot {
                x,
                y: x + 1,
                kind: PlotKind::Line,
                label: format!("{name} = {}", num(l)),
                line_of: None,
            });
        }
        graph = Some(XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: column_label(tc),
            y_title: column_label(yc),
            look: Default::default(),
        });
    }
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Batch".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        let mut column = column_of(h, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect());
        column.units = table.unit(0, i).to_string();
        sheet_cols.push(column);
    }
    let shift = sheet_cols.len();
    sheet_cols.extend(on_sheet);
    let mut formats: Vec<(usize, NumberFormat)> = table.date_columns.iter().map(|(i, f)| (i + 1, *f)).collect();
    if dates {
        formats.extend(date_columns.iter().map(|i| (i + shift, tc.format)));
    }
    let out = Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs: Vec::new() };
    Ok((out.shift_graphs(shift), formats))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(columns: Vec<ColumnId>, spec: StabilitySpec) -> Request {
        Request { columns, rows: RowRange::All, tool: Tool::Stability(spec) }
    }

    #[test]
    fn batches_pool_and_the_graph_draws_its_columns() {
        let mut p = Project::new();
        let book = p.add_workbook("stab");
        let times = [0.0, 3.0, 6.0, 9.0, 12.0];
        let mut t = Vec::new();
        let mut y = Vec::new();
        let mut batch = Vec::new();
        for (b, start) in [(2.0, 100.0), (1.0, 100.0)] {
            for (i, ti) in times.iter().enumerate() {
                t.push(*ti);
                y.push(start - 0.5 * ti + if i % 2 == 0 { 0.1 } else { -0.1 } * b);
                batch.push(b);
            }
        }
        let tc = p.add_column(book, 0, Designation::X, ColumnData::numeric(t)).unwrap();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let bc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(batch)).unwrap();
        let spec = StabilitySpec { lower: Some(90.0), ..Default::default() };
        let out = p.analyze(&request(vec![tc, yc, bc], spec)).unwrap();
        let t = out.table.as_ref().unwrap();
        assert_eq!(t.rows.iter().map(|r| r.0.as_str()).collect::<Vec<_>>(), ["Batch 1", "Batch 2", "All batches"]);
        assert!((t.rows[0].1[2] + 0.5).abs() < 0.05, "{:?}", t.rows[0]);
        let life = t.rows[2].1[3];
        assert!(life > 15.0 && life < 20.0, "the line meets 90 at 20: {life}");
        assert!(out.notes[0].contains("one line for all batches"), "{:?}", out.notes);
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(
            (cols[1].0.as_str(), cols[1].1.as_str(), cols[2].1.as_str()),
            ("Time", "Fitted mean", "Lower 95% bound")
        );
        assert_eq!(cols.last().unwrap().1, "Lower limit");
        assert!(p.analyze(&request(vec![tc, yc, bc], StabilitySpec::default())).is_err(), "no limit");
        assert!(p.analyze(&request(vec![tc], spec)).is_err());
    }

    /// Response per batch start: `100 - 0.01 age`, plus a zigzag and one missing value.
    fn assay(age: f64, i: usize) -> f64 {
        100.0 - 0.01 * age + if i.is_multiple_of(2) { 0.1 } else { -0.1 }
    }

    const AGES: [f64; 6] = [0.0, 90.0, 180.0, 270.0, 365.0, 540.0];

    /// A sheet of batches A, B, ... with the given start dates: columns date, age, response, batch.
    fn dated(starts: &[f64], format: NumberFormat) -> (Project, [ColumnId; 4]) {
        let mut p = Project::new();
        let book = p.add_workbook("dates");
        let (mut date, mut age, mut y, mut batch) = (vec![], vec![], vec![], vec![]);
        // Latest first: the order of the rows does not matter.
        for i in (0..AGES.len()).rev() {
            for (b, start) in starts.iter().enumerate() {
                date.push(start + AGES[i]);
                age.push(AGES[i]);
                y.push(assay(AGES[i], i + b));
                batch.push(char::from(b'A' + b as u8).to_string());
            }
        }
        let d = p.add_column(book, 0, Designation::X, ColumnData::numeric(date)).unwrap();
        let a = p.add_column(book, 0, Designation::X, ColumnData::numeric(age)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::text(batch)).unwrap();
        p.column_mut(d).unwrap().format = format;
        (p, [d, a, y, b])
    }

    const BOTH: StabilitySpec =
        StabilitySpec { lower: Some(95.0), upper: Some(105.0), confidence: 0.95, alpha: 0.25, graph: true };

    #[test]
    fn dates_give_the_study_of_the_ages_and_an_expiry_date() {
        let start = crate::datetime::date_value(2025, 1, 15).unwrap();
        for starts in [vec![start], vec![start, start], vec![start, start + 40.0, start + 100.0]] {
            let (mut p, [d, a, y, b]) = dated(&starts, NumberFormat::Date(DatePattern::Iso));
            let ages = p.analyze(&request(vec![a, y, b], BOTH)).unwrap().table.unwrap();
            let out = p.analyze(&request(vec![d, y, b], BOTH)).unwrap();
            let t = out.table.as_ref().unwrap();
            assert_eq!(
                t.headers,
                [
                    "N",
                    "Intercept",
                    "Slope",
                    "Shelf life",
                    "Start date",
                    "Expiry date",
                    "Prob (equal slopes)",
                    "Prob (equal intercepts)"
                ]
            );
            assert_eq!(ages.headers.len(), 6, "plain times have no dates");
            for (row, want) in t.rows.iter().zip(&ages.rows) {
                let (got, want) = (&row.1, &want.1);
                for (i, k) in [(0, 0), (1, 1), (2, 2), (3, 3), (6, 4), (7, 5)] {
                    assert!(got[i] == want[k] || (got[i].is_nan() && want[k].is_nan()), "{}: {got:?} {want:?}", row.0);
                }
            }
            let life = ages.rows.last().unwrap().1[3];
            assert!(life > 400.0 && life < 500.0, "{life}");
            for (row, start) in t.rows.iter().zip(&starts) {
                assert_eq!((row.1[4], row.1[5]), (*start, start + life));
            }
            let all = &t.rows.last().unwrap().1;
            assert_eq!(all[4].is_nan(), starts.len() == 3, "no single start date");
            assert_eq!(all[5].is_nan(), starts.len() == 3, "no single expiry date");
            assert_eq!(t.date_text(4, start).unwrap(), "2025-01-15");
            assert_eq!((t.date_text(3, start), t.date_text(5, f64::NAN)), (None, None));
            assert_eq!(t.unit(0, 3), "days");
            assert!(out.notes[0].contains(" days (the first time"), "{:?}", out.notes);
            let dates = out.notes.iter().find(|n| n.starts_with("Times are dates")).unwrap();
            assert_eq!(dates.contains("The shelf life ends on 2026-"), starts.len() < 3, "{dates}");
            // The sheet and the graph data hold dates in the format of the input.
            let ws = &p.workbooks().next().unwrap().sheets[out.new_sheet.unwrap()];
            for name in ["Start date", "Expiry date", "Date", "Lower limit X", "Upper limit X"] {
                let c = ws.columns.iter().find(|c| c.long_name == name).unwrap();
                assert_eq!(c.format, NumberFormat::Date(DatePattern::Iso), "{name}");
            }
            assert_eq!(ws.columns.iter().find(|c| c.long_name == "Shelf life").unwrap().units, "days");
            let layer = &p.graph(out.new_graph.unwrap()).unwrap().layers[0];
            for plot in &layer.plots {
                let x = p.column(plot.x.unwrap()).unwrap();
                assert_eq!(x.format, NumberFormat::Date(DatePattern::Iso));
                assert!(x.numeric().unwrap().iter().all(|v| *v >= start && *v < start + 800.0), "{x:?}");
            }
        }
    }

    #[test]
    fn a_custom_date_format_is_a_date_column() {
        let start = crate::datetime::date_value(2025, 1, 15).unwrap();
        let custom = NumberFormat::Custom(crate::format::FormatCode::new("Dyyyy-MM-dd").unwrap());
        assert!(custom.is_calendar_date());
        for code in ["THH:mm", "T0", ".2", "DMS", "TDDD:HH", "TDDD:HH:mm:ss:##"] {
            assert!(!NumberFormat::Custom(crate::format::FormatCode::new(code).unwrap()).is_calendar_date(), "{code}");
        }
        let (mut p, [d, _, y, b]) = dated(&[start], custom);
        let t = p.analyze(&request(vec![d, y, b], BOTH)).unwrap().table.unwrap();
        assert_eq!(t.rows[0].1[4], start);
    }

    #[test]
    fn a_custom_format_without_the_whole_date_gives_way_to_one_that_has_it() {
        use crate::format::FormatCode;
        let custom = |code| NumberFormat::Custom(FormatCode::new(code).unwrap());
        for code in ["Dyyyy-MM-dd", "Dd MMM yy", "D0", "D9", "DM/d/yyyy HH:mm"] {
            assert_eq!(whole_date(custom(code)), custom(code), "{code}");
        }
        for code in ["DMMM", "D6", "D3", "Dyyyy", "Dddd M yyyy"] {
            assert_eq!(whole_date(custom(code)), NumberFormat::Date(DatePattern::Iso), "{code}");
        }
        assert_eq!(whole_date(custom("DMMM HH")), NumberFormat::DateTime(DatePattern::Iso, TimePattern::Hms));
    }

    #[test]
    fn an_elapsed_time_with_days_is_a_duration_as_t12_is() {
        // Batch B starts at 6 days, not at 0: a duration is not aged from each batch's own first value, so
        // `TDDD:HH` (which has a D in it) must give the same study as the time format `T12` and as General.
        let study = |format: &str| {
            let format = if format.is_empty() {
                NumberFormat::General
            } else {
                NumberFormat::Custom(crate::format::FormatCode::new(format).unwrap())
            };
            let (mut p, [d, _, y, b]) = dated(&[0.0, 6.0], format);
            p.analyze(&request(vec![d, y, b], BOTH)).unwrap().table.unwrap().rows
        };
        let want = format!("{:?}", study("T12"));
        assert_eq!(format!("{:?}", study("")), want);
        assert_eq!(format!("{:?}", study("TDDD:HH")), want);
    }

    #[test]
    fn a_batch_starts_at_its_first_date_also_without_a_response() {
        let start = crate::datetime::date_value(2025, 1, 15).unwrap();
        let (mut p, [d, a, y, b]) = dated(&[start], NumberFormat::DateTime(DatePattern::YearOnly, Default::default()));
        // The first date (the last row) masked, then missing.
        for missing in [false, true] {
            if missing {
                p.column_mut(y).unwrap().mask.clear();
                p.column_mut(y).unwrap().numeric_mut().unwrap()[AGES.len() - 1] = f64::NAN;
            } else {
                p.column_mut(y).unwrap().mask.insert(AGES.len() - 1);
            }
            let ages = p.analyze(&request(vec![a, y, b], BOTH)).unwrap().table.unwrap();
            let t = p.analyze(&request(vec![d, y, b], BOTH)).unwrap().table.unwrap();
            assert_eq!((t.rows[0].1[0], t.rows[0].1[4]), (5.0, start));
            assert_eq!(t.rows[0].1[3], ages.rows[0].1[3]);
            // A format that shows the year only does not say when a batch expires.
            assert_eq!(t.date_text(4, start).unwrap(), "2025-01-15 00:00:00");
        }
    }

    #[test]
    fn plain_times_keep_time_0_and_dates_kept_as_numbers_are_named() {
        let (mut p, [d, _, y, b]) = dated(&[45_672.0], NumberFormat::General);
        let e = p.analyze(&request(vec![d, y, b], BOTH)).unwrap_err().to_string();
        assert!(e.contains("time 0") && e.contains("between 45672 and 46212") && e.contains("date format"), "{e}");
        let lower = StabilitySpec { upper: None, ..BOTH };
        let out = p.analyze(&request(vec![d, y, b], lower)).unwrap();
        assert!(out.notes.iter().any(|n| n.contains("farther from 0 than the study is long")), "{:?}", out.notes);
        assert!(out.table.unwrap().rows[0].1[3] > 45_672.0);
        // First sample at 3 months: time 0 stays the start, and there is nothing to say about it.
        *p.column_mut(d).unwrap().numeric_mut().unwrap() = [18.0, 12.0, 9.0, 6.0, 4.0, 3.0].into();
        let out = p.analyze(&request(vec![d, y, b], StabilitySpec { lower: Some(90.0), ..lower })).unwrap();
        assert_eq!(out.notes.len(), 1, "{:?}", out.notes);
        assert_eq!(out.table.unwrap().headers.len(), 6);
    }
}

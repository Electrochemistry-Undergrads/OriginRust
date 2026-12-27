//! Statistics > Statistical Process Control > Control Chart (T792) as a tool of `Project::analyze`. The numerics and
//! the tests for special causes are in `argos_calc::controlchart`; `docs/spec/statistics.md` section 59 says what is
//! computed and written.
//!
//! Every chosen data column is a chart of its own: a result table, the failed points of the tests and, for each plot
//! of the chart, the points with their centre line and limits, drawn as one graph with the plots above one another.

use super::dist::{GraphPlot, Look, Output, XyGraph};
use super::statistics::{num, number_column};
use super::*;
use crate::color::Color;
use crate::graph::{Connect, Font, LabelForm, LabelPosition, PlotKind, ScaleKind, SymbolShape, TextLabel};
use calc::controlchart::{Chart, ControlError, Data, Panel, chart, point_list, test_text};
pub use calc::controlchart::{
    ChartType, Options as ControlOptions, SigmaMethod as ControlSigma, Tests as ControlTests,
    parse_tests as parse_control_tests,
};

/// What [`Tool::ControlChart`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ControlChartSpec {
    pub options: ControlOptions,
    /// The subgroup size of every data column: measurements per subgroup, or items per subgroup of an attribute chart.
    pub subgroup: usize,
    /// The last chosen column holds the subgroups instead: IDs for measurements (consecutive rows with the same ID are
    /// one subgroup), the subgroup sizes for counts.
    pub last_column: bool,
    pub graph: bool,
}

impl Default for ControlChartSpec {
    fn default() -> Self {
        ControlChartSpec { options: ControlOptions::default(), subgroup: 1, last_column: false, graph: true }
    }
}

const POINTS: Color = Color::rgb(31, 110, 220);
const CENTER: Color = Color::rgb(0, 140, 70);
const LIMIT: Color = Color::rgb(220, 50, 50);
const FAILED: Color = Color::rgb(235, 45, 45);
/// The size of the texts of the lines, and an upper estimate of the width of one of their characters (Arial's digits
/// are 0.556 of the size).
const SIDE_PT: f64 = 14.0;
const CHAR_EM: f64 = 0.6;
/// Where the texts start, as a part of the frame's width.
const SIDE_X: f64 = 1.01;

/// What a panel of a control chart draws beside its plots: the range of the vertical axis, the names and values of
/// the lines right of the frame, the title above it and the numbers of the tests above failed points.
#[derive(Default)]
pub(super) struct ControlLook {
    y_range: (f64, f64),
    side: Vec<(f64, String, Color)>,
    /// The characters of the longest such text of all plots of the graph: they share their width.
    side_chars: usize,
    title: Option<String>,
    /// Plots drawn as steps (limits and centre lines that differ between subgroups).
    steps: Vec<usize>,
    /// The plot of failed points and the column with their test numbers.
    labels: Option<(usize, usize)>,
}

impl ControlLook {
    pub(super) fn shift(&mut self, by: usize) {
        if let Some((_, c)) = &mut self.labels {
            *c += by;
        }
    }

    pub(super) fn apply(&self, l: &mut crate::graph::Layer, ids: &[ColumnId]) {
        let (lo, hi) = self.y_range;
        l.y_axis.min = Some(lo);
        l.y_axis.max = Some(hi);
        // Room on the page for the texts of the lines: the frame is narrower for long ones.
        let room = side_width(self.side_chars);
        l.frame.width = (l.frame.width * 0.86).min((0.995 - l.frame.left - room) / SIDE_X);
        for &i in &self.steps {
            if let Some(p) = l.plots.get_mut(i) {
                p.line.connect = Connect::StepHorizontalCenter;
            }
        }
        for (value, text, color) in &self.side {
            let mut font = Font::new("Arial", SIDE_PT);
            font.color = *color;
            let y = (hi - value) / (hi - lo);
            l.labels.push(TextLabel::new(text.clone(), SIDE_X, y, font));
        }
        if let Some(title) = &self.title {
            let lines = title.lines().count() as f64;
            // Roughly centred: a label is placed by its left end.
            let chars = title.lines().map(|t| t.chars().count()).max().unwrap_or(0) as f64;
            let x = (0.5 - 0.0095 * chars).max(0.0);
            // A line of the title is the same part of the page above a tall and a short frame.
            let y = -0.045 * lines / l.frame.height;
            l.labels.push(TextLabel::new(title.clone(), x, y, Font::new("Arial", 18.0)));
        }
        if let Some((plot, column)) = self.labels
            && let Some(p) = l.plots.get_mut(plot)
        {
            let mut font = Font::new("Arial", 14.0);
            font.color = FAILED;
            p.decor.labels = crate::graph::DataLabels {
                enable: true,
                form: LabelForm::Column { column: ids[column] },
                position: LabelPosition::Above,
                font,
                ..Default::default()
            };
        }
    }
}

/// The estimated width of a text right of the frame, as a part of the page's width.
fn side_width(chars: usize) -> f64 {
    chars as f64 * CHAR_EM * SIDE_PT / (crate::template::ORIGIN_PAGE_IN.0 * 72.0)
}

/// The subgroups of measurements: the finite values and the size of each subgroup.
fn measurements(input: &Input<'_>, ids: Option<&[Option<String>]>, size: usize) -> (Vec<f64>, Vec<usize>) {
    let (mut values, mut sizes) = (Vec::new(), Vec::<usize>::new());
    match ids {
        Some(ids) => {
            let mut last: Option<&String> = None;
            for r in input.first..=input.last {
                let v = input.y.get(r).copied().unwrap_or(f64::NAN);
                let Some(id) = ids.get(r).and_then(Option::as_ref) else { continue };
                if !v.is_finite() {
                    continue;
                }
                values.push(v);
                match (last, sizes.last_mut()) {
                    (Some(l), Some(n)) if l == id => *n += 1,
                    _ => sizes.push(1),
                }
                last = Some(id);
            }
        }
        None => {
            values = input.ys().iter().copied().filter(|v| v.is_finite()).collect();
            sizes = values.chunks(size).map(<[f64]>::len).collect();
        }
    }
    (values, sizes)
}

/// The counts and subgroup sizes of an attribute chart, one per row that has both.
fn counts(
    input: &Input<'_>,
    ids: Option<&[Option<String>]>,
    size: usize,
    needs_size: bool,
) -> Result<(Vec<f64>, Vec<f64>), AnalysisError> {
    let (mut counts, mut sizes) = (Vec::new(), Vec::new());
    for r in input.first..=input.last {
        let v = input.y.get(r).copied().unwrap_or(f64::NAN);
        if !v.is_finite() {
            continue;
        }
        let n = match ids {
            Some(ids) if needs_size => match ids.get(r).and_then(Option::as_ref) {
                Some(t) => t.parse::<f64>().map_err(|_| {
                    AnalysisError::BadOption(format!("the subgroup size {t:?} in row {} is not a number", r + 1))
                })?,
                None => continue,
            },
            _ => size as f64,
        };
        counts.push(v);
        sizes.push(n);
    }
    Ok((counts, sizes))
}

/// A limit or centre value as the graph writes it: three decimals, more for a chart with a narrower range, and fewer
/// for a value of five digits or more (seven digits in all, as long as the range is still told apart).
fn line_value(v: f64, spread: f64) -> String {
    if !(spread.is_finite() && spread > 0.0) || v.abs() >= 1e9 {
        return num(v);
    }
    let digits = if v == 0.0 { 1 } else { v.abs().log10().floor() as i32 + 1 };
    let needed = (-spread.log10()).ceil() as i32 + 1;
    let decimals = needed.max((7 - digits).min(3)).clamp(0, 12) as usize;
    let text = format!("{v:.decimals$}");
    let text = if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.') } else { &text };
    if text == "-0" { "0".into() } else { text.to_string() }
}

/// The last value of a line that is one.
fn last_finite(v: &[f64]) -> f64 {
    v.iter().rev().copied().find(|x| x.is_finite()).unwrap_or(f64::NAN)
}

fn extent(panel: &Panel) -> (f64, f64) {
    let all = [&panel.points, &panel.lower, &panel.center, &panel.lcl, &panel.ucl];
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in all.iter().flat_map(|v| v.iter()).filter(|v| v.is_finite()) {
        (lo, hi) = (lo.min(*v), hi.max(*v));
    }
    let pad = if hi > lo { 0.14 * (hi - lo) } else { 0.5 * hi.abs().max(1.0) };
    (lo - pad, hi + pad)
}

/// The columns and the graph layer of one plot of a chart, its columns added to `sheet`.
fn layer_of(panel: &Panel, c: &Chart, label: &str, name: &str, sheet: &mut Vec<SheetColumn>) -> XyGraph {
    let n = panel.points.len();
    let column = |long: String, designation: Designation, data: ColumnData| SheetColumn {
        designation,
        long_name: long,
        units: String::new(),
        comments: label.to_string(),
        data,
    };
    let x = sheet.len();
    let samples: Vec<f64> = (1..=n).map(|i| i as f64).collect();
    sheet.push(column("Sample".into(), Designation::X, ColumnData::numeric(samples)));
    let cusum = !panel.lower.is_empty();
    let mut add = |long: &str, v: &[f64]| {
        sheet.push(column(long.to_string(), Designation::Y, ColumnData::numeric(v.to_vec())));
        sheet.len() - 1
    };
    let points = add(if cusum { "Upper sum" } else { panel.axis }, &panel.points);
    let lower = cusum.then(|| add("Lower sum", &panel.lower));
    let center = add("Center line", &panel.center);
    let lcl = add("LCL", &panel.lcl);
    let ucl = add("UCL", &panel.ucl);
    // The failed points, each with the lowest number of the tests it fails.
    let mut failed = vec![f64::NAN; n];
    let mut lower_failed = vec![f64::NAN; n];
    let mut marks = vec![String::new(); n];
    for (test, points) in &panel.failed {
        for &i in points {
            let upper = !cusum || panel.points[i] > panel.ucl[i];
            if upper {
                failed[i] = panel.points[i];
            }
            if cusum && panel.lower[i] < panel.lcl[i] {
                lower_failed[i] = panel.lower[i];
            }
            if marks[i].is_empty() && !cusum {
                marks[i] = test.to_string();
            }
        }
    }
    let any = !panel.failed.is_empty();
    let failed_column = any.then(|| add("Failed", &failed));
    let lower_column = (any && cusum).then(|| add("Failed lower sum", &lower_failed));
    let marks_column = (any && !cusum).then(|| {
        sheet.push(column("Test".into(), Designation::Label, ColumnData::text(marks)));
        sheet.len() - 1
    });

    let mut plots = Vec::new();
    let mut colors = Vec::new();
    let mut symbols = Vec::new();
    let mut plot = |y: usize, kind: PlotKind, label: &str, color: Color, shape: Option<SymbolShape>| {
        if let Some(shape) = shape {
            symbols.push((plots.len(), shape, 6.0, None));
        }
        colors.push((plots.len(), color));
        plots.push(GraphPlot { x, y, kind, label: label.to_string(), line_of: None });
        plots.len() - 1
    };
    let upper_shape = if cusum { SymbolShape::TriangleUp } else { SymbolShape::Circle };
    plot(points, PlotKind::LineSymbol, name, POINTS, Some(upper_shape));
    if let Some(l) = lower {
        plot(l, PlotKind::LineSymbol, "Lower sum", POINTS, Some(SymbolShape::Circle));
    }
    let center_plot = plot(center, PlotKind::Line, "Center line", CENTER, None);
    let step_lcl = plot(lcl, PlotKind::Line, "LCL", LIMIT, None);
    let step_ucl = plot(ucl, PlotKind::Line, "UCL", LIMIT, None);
    let labelled = failed_column.map(|f| plot(f, PlotKind::Scatter, "Failed points", FAILED, Some(upper_shape)));
    if let Some(f) = lower_column {
        plot(f, PlotKind::Scatter, "Failed points", FAILED, Some(SymbolShape::Circle));
    }

    let range = extent(panel);
    let spread = {
        let width = |i: usize| panel.ucl[i] - panel.lcl[i];
        (0..n).map(width).filter(|w| w.is_finite()).fold(0.0, f64::max)
    };
    let value = |v: &[f64]| (last_finite(v), line_value(last_finite(v), spread));
    let mut side = Vec::new();
    for (text, v, color) in
        [("UCL", &panel.ucl, LIMIT), (panel.center_name, &panel.center, CENTER), ("LCL", &panel.lcl, LIMIT)]
    {
        let (at, shown) = value(v);
        if at.is_finite() {
            side.push((at, format!("{text}={shown}"), color));
        }
    }
    let look = Look {
        colors,
        symbols,
        no_legend: true,
        box_frame: true,
        x_range: Some((0.0, n as f64 + 1.0)),
        control: Some(Box::new(ControlLook {
            y_range: range,
            side,
            side_chars: 0,
            title: None,
            steps: if c.unequal { vec![center_plot, step_lcl, step_ucl] } else { Vec::new() },
            labels: labelled.zip(marks_column),
        })),
        ..Default::default()
    };
    XyGraph {
        plots,
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: "Sample".into(),
        y_title: panel.axis.into(),
        look,
    }
}

pub(super) fn run(
    spec: &ControlChartSpec,
    inputs: &[Input<'_>],
    ids: Option<&[Option<String>]>,
) -> Result<Output, AnalysisError> {
    let o = &spec.options;
    let kind = o.chart;
    if spec.last_column && ids.is_none() {
        return Err(AnalysisError::BadOption("choose the data column(s), then the subgroup column".into()));
    }
    // A C chart counts defects in subgroups that are all alike.
    let needs_size = kind.is_attribute() && kind != ChartType::C;
    if needs_size && !spec.last_column && spec.subgroup < 2 {
        return Err(AnalysisError::BadOption(format!(
            "a {} chart needs the subgroup size: give it, or choose a column of sizes",
            kind.name()
        )));
    }
    if kind.is_attribute() && o.sigma.is_some() {
        return Err(AnalysisError::BadOption(format!(
            "a historical sigma is for measurements: a {} chart takes its limits from the counts",
            kind.name()
        )));
    }
    if spec.subgroup == 0 {
        return Err(AnalysisError::BadOption("the subgroup size must be 1 or more".into()));
    }
    let ids = ids.filter(|_| spec.last_column);
    let mut charts = Vec::new();
    for input in inputs {
        let made = if kind.is_attribute() {
            let (x, n) = counts(input, ids, spec.subgroup, needs_size)?;
            chart(Data::Counts { counts: &x, sizes: &n }, o)
        } else {
            let (values, sizes) = measurements(input, ids, spec.subgroup);
            chart(Data::Values { values: &values, sizes: &sizes }, o)
        };
        charts.push(made.map_err(|e| {
            // With a subgroup column there is no subgroup size to change.
            let why = if e == ControlError::NeedsSingles && spec.last_column {
                "this chart plots single values: leave out the subgroup column (--subgroup-column), or choose an Xbar \
                 chart"
                    .to_string()
            } else {
                e.to_string()
            };
            AnalysisError::BadOption(format!("{}: {why}", input.label))
        })?);
    }

    let headers = ["Samples", "Mean", "Sigma within", "Sigma overall", "Sigma Z", "Failed points"];
    let row = |c: &Chart| {
        let mut failed: Vec<(usize, usize)> = Vec::new();
        for (p, panel) in c.panels.iter().enumerate() {
            failed.extend(panel.failed.iter().flat_map(|(_, v)| v.iter().map(move |&i| (p, i))));
        }
        failed.sort_unstable();
        failed.dedup();
        [
            c.points as f64,
            c.mean,
            c.sigma_within.unwrap_or(f64::NAN),
            c.sigma_overall.unwrap_or(f64::NAN),
            c.sigma_z.unwrap_or(f64::NAN),
            failed.len() as f64,
        ]
    };
    let rows: Vec<[f64; 6]> = charts.iter().map(row).collect();
    let kept: Vec<usize> = (0..headers.len()).filter(|&i| rows.iter().any(|r| !r[i].is_nan())).collect();
    let mut table = ResultTable::new(&kept.iter().map(|&i| headers[i]).collect::<Vec<_>>());
    for (input, r) in inputs.iter().zip(&rows) {
        let units = kept
            .iter()
            .map(|&i| if !kind.is_attribute() && (1..4).contains(&i) { input.units.clone() } else { String::new() })
            .collect();
        table.push_row(input.label.clone(), kept.iter().map(|&i| r[i]).collect(), units);
    }

    let mut notes = Vec::new();
    // The failed points of all charts: data, chart, test and points.
    let mut tests: [Vec<String>; 4] = Default::default();
    for (input, c) in inputs.iter().zip(&charts) {
        let mut head = format!("{}: {} chart of {} samples", input.label, kind.name(), c.points);
        if let Some(s) = c.sigma_within {
            head.push_str(&format!(", sigma within {}", num(s)));
        }
        if let Some(s) = c.sigma_z {
            head.push_str(&format!(", Sigma Z {s:.5}"));
        }
        let lines: Vec<String> = c
            .panels
            .iter()
            .map(|p| {
                let (l, m, u) = (last_finite(&p.lcl), last_finite(&p.center), last_finite(&p.ucl));
                format!("{} LCL {}, CL {}, UCL {}", p.code, num(l), num(m), num(u))
            })
            .collect();
        head.push_str(&format!("; {}{}.", lines.join("; "), if c.unequal { " (last sample)" } else { "" }));
        notes.push(head);
        let mut any = false;
        for p in &c.panels {
            for (test, points) in &p.failed {
                any = true;
                let (text, list) = (test_text(*test, o.tests.k[test - 1], kind), point_list(points));
                notes.push(format!("{}: {} {text}: {list}", input.label, p.code));
                for (column, value) in tests.iter_mut().zip([input.label.clone(), p.code.to_string(), text, list]) {
                    column.push(value);
                }
            }
        }
        if !any {
            notes.push(format!("{}: no point failed the tests.", input.label));
        }
    }
    // A CUSUM with a target of its own makes no use of the mean.
    let mean_used = o.mean.is_some() && !(kind == ChartType::Cusum && o.target.is_some());
    if mean_used || o.sigma.is_some() {
        notes.push("The calculation is using at least one historical parameter.".into());
    }
    if charts.iter().any(|c| c.unequal) {
        notes.push("Tests are performed with unequal sample sizes.".into());
    }
    if kind == ChartType::Cusum && o.target.is_none() && o.mean.is_none() {
        notes.push("No target was given: the sums are taken about the mean of the data.".into());
    }

    let mut sheet = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Data".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet.push(number_column(h, "", table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    if !tests[0].is_empty() {
        for (name, values) in ["Test data", "Chart", "Test", "Points"].iter().zip(tests) {
            sheet.push(SheetColumn {
                designation: Designation::Label,
                long_name: (*name).into(),
                units: String::new(),
                comments: "Failed points".into(),
                data: ColumnData::text(values),
            });
        }
    }

    let mut graphs = Vec::new();
    for (input, c) in inputs.iter().zip(&charts) {
        let label = format!("{} chart of {}", kind.name(), input.name);
        let mut panels: Vec<XyGraph> =
            c.panels.iter().map(|p| layer_of(p, c, &label, &input.name, &mut sheet)).collect();
        // Plots above one another keep their frames as wide as each other.
        let texts = panels.iter().filter_map(|p| p.look.control.as_ref()).flat_map(|l| l.side.iter());
        let longest = texts.map(|(_, t, _)| t.chars().count()).max().unwrap_or(0);
        for look in panels.iter_mut().filter_map(|p| p.look.control.as_mut()) {
            look.side_chars = longest;
        }
        if let Some(first) = panels.first_mut()
            && let Some(look) = &mut first.look.control
        {
            let mut title = format!("{} Chart for {}", kind.name(), input.name);
            if let Some(s) = c.sigma_z {
                title.push_str(&format!("\nSigma Z = {s:.5}"));
            }
            look.title = Some(title);
        }
        // The plots share the samples: only the lowest one names them.
        let last = panels.len().saturating_sub(1);
        for p in panels.iter_mut().take(last) {
            p.x_title.clear();
        }
        let plan = Look { panels, stacked: true, title: Some(label), ..Default::default() };
        graphs.push(XyGraph {
            plots: Vec::new(),
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: String::new(),
            y_title: String::new(),
            look: plan,
        });
    }
    let mut graphs = if spec.graph { graphs } else { Vec::new() }.into_iter();
    Ok(Output { table: Some(table), on_sheet: sheet, notes, graph: graphs.next(), more_graphs: graphs.collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_values_have_at_most_seven_digits_unless_the_range_needs_more() {
        assert_eq!(line_value(520.344, 16.0), "520.344");
        assert_eq!(line_value(5.011, 0.023), "5.011");
        assert_eq!(line_value(25358.23456, 9.0), "25358.23");
        assert_eq!(line_value(2_715_237.838, 450_000.0), "2715238");
        assert_eq!(line_value(1_000_000.003_2, 0.01), "1000000.003");
        assert_eq!(line_value(0.0, 3.0), "0");
    }

    #[test]
    fn the_texts_of_the_lines_stay_on_the_page() {
        // Values near 500, near 2.5 million, and near a million with a range of thousandths (long texts).
        for (mean, sd) in [(520.0, 4.0), (2.5e6, 6e4), (1e6, 1e-3)] {
            let mut p = Project::new();
            let book = p.add_workbook("chart");
            let y = (0..40).map(|i| mean + sd * (f64::from(i) * 1.7).sin()).collect();
            let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
            let spec = ControlChartSpec {
                options: ControlOptions { chart: ChartType::Imr, ..Default::default() },
                ..Default::default()
            };
            let request = Request { columns: vec![y], rows: RowRange::All, tool: Tool::ControlChart(spec) };
            let made = p.analyze(&request).unwrap().new_graph.unwrap();
            let graph = p.graph(made).unwrap();
            assert_eq!(graph.page.width_pt, crate::template::ORIGIN_PAGE_IN.0 * 72.0);
            let mut widths = Vec::new();
            for l in &graph.layers {
                let side: Vec<&TextLabel> = l.labels.iter().filter(|t| t.x == SIDE_X).collect();
                assert_eq!(side.len(), 3);
                for t in side {
                    let end = l.frame.left + l.frame.width * t.x + side_width(t.text.chars().count());
                    assert!(end <= 1.0, "{mean}: {} ends at {end}", t.text);
                }
                widths.push(l.frame.width);
                assert!(l.frame.width > 0.5, "{}", l.frame.width);
            }
            assert_eq!(widths[0], widths[1], "stacked plots are as wide as each other");
        }
    }

    #[test]
    fn a_data_column_cannot_be_its_own_subgroup_column() {
        let mut p = Project::new();
        let book = p.add_workbook("chart");
        let values = vec![1.0, 2.0, 3.0, 4.0, 5.0, 7.0];
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(values)).unwrap();
        for tool in [
            Tool::ControlChart(ControlChartSpec { last_column: true, ..Default::default() }),
            Tool::ControlChart(ControlChartSpec {
                options: ControlOptions { chart: ChartType::P, ..Default::default() },
                last_column: true,
                ..Default::default()
            }),
            Tool::Capability(crate::analysis::CapabilitySpec { subgroup_column: true, ..Default::default() }),
        ] {
            let request = Request { columns: vec![y, y], rows: RowRange::All, tool };
            let err = p.analyze(&request).unwrap_err().to_string();
            assert!(err.contains("also a data column"), "{err}");
        }
    }
}

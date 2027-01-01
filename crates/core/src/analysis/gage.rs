//! Statistics > Statistical Process Control > Gage Study (T795) as a tool of `Project::analyze`: the gage R&R (crossed
//! by ANOVA or by Xbar and R, nested), the Type 1 gage study and the gage linearity and bias. The numerics are in
//! `argos_calc::gage`; the formulas and what is written are in `docs/spec/statistics.md`, section 60. The layout of
//! the sheets is Argos's own: the Gage R&R table is the main sheet, and the ANOVA tables, the regression and the bias
//! per reference value are sheets of their own.

use super::dist::{GraphPlot, Look, XyGraph};
use super::statistics::num as shown;
use super::survival::group_cell;
use super::*;
use crate::color::Color;
use crate::graph::{PlotKind, ScaleKind, SymbolShape};
use calc::gage::{
    Crossed, GageError, GageOptions, GageRow, LinearityOptions, RepeatabilityMethod, Resolution, Type1Options,
    crossed_anova, crossed_xbar_r, linearity, nested_anova, type1,
};

/// The kind of gage study a tool runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GageKind {
    /// Crossed, by ANOVA (the interaction is left out when its p is at or above the level).
    #[default]
    Crossed,
    /// Crossed, by Xbar and R with Hartley's d2*.
    CrossedXbarR,
    /// Nested: every operator measures its own parts.
    Nested,
    /// Type 1: one reference, one column of measurements.
    Type1,
    /// Linearity and bias: part, reference and measurement columns.
    Linearity,
}

/// What [`Tool::Gage`] does.
#[derive(Debug, Clone, PartialEq)]
pub struct GageSpec {
    pub kind: GageKind,
    /// The study variation multiplier (6), the tolerance, the historical SD and the level of the interaction test.
    pub study_k: f64,
    pub tolerance: Option<f64>,
    pub historical_sd: Option<f64>,
    pub alpha: f64,
    /// Type 1: the reference value, K (percent of the tolerance), and the gage resolution.
    pub reference: f64,
    pub k_percent: f64,
    pub resolution: Option<f64>,
    /// Linearity: the process variation (None leaves the linearity out) and the repeatability method.
    pub process_variation: Option<f64>,
    pub range_method: bool,
    /// The graphs of the study: the first one is the components graph, the rest follow (see `docs/spec/statistics.md` section 60).
    pub graph: bool,
}

impl Default for GageSpec {
    fn default() -> Self {
        GageSpec {
            kind: GageKind::Crossed,
            study_k: 6.0,
            tolerance: None,
            historical_sd: None,
            alpha: 0.05,
            reference: 0.0,
            k_percent: 20.0,
            resolution: None,
            process_variation: None,
            range_method: false,
            graph: true,
        }
    }
}

/// What the tool writes: the main sheet, further sheets with their names, and the notes.
pub(super) struct GageOutput {
    pub main: Vec<SheetColumn>,
    pub more: Vec<(&'static str, Vec<SheetColumn>)>,
    pub notes: Vec<String>,
    /// The graphs: the first one is the graph of the study, the others come after it. Their columns are in `main`.
    pub graph: Option<XyGraph>,
    pub more_graphs: Vec<XyGraph>,
}

/// Appends a numeric column to the sheet of the study, and returns its position (the graphs refer to positions).
fn push_numbers(main: &mut Vec<SheetColumn>, name: &str, label: &str, desig: Designation, v: Vec<f64>) -> usize {
    let data = v.into_iter().map(|x| if x.is_finite() { x } else { f64::NAN }).collect();
    main.push(SheetColumn {
        designation: desig,
        long_name: name.to_string(),
        units: String::new(),
        comments: label.to_string(),
        data: ColumnData::numeric(data),
    });
    main.len() - 1
}

/// Appends the names of the groups 1, 2, ... of a graph, which its axis may have no room for.
fn push_names(main: &mut Vec<SheetColumn>, name: &str, label: &str, names: &[String]) {
    main.push(SheetColumn {
        designation: Designation::Label,
        long_name: name.to_string(),
        units: String::new(),
        comments: label.to_string(),
        data: ColumnData::text(names.to_vec()),
    });
}

fn plot(x: usize, y: usize, kind: PlotKind, label: &str) -> GraphPlot {
    GraphPlot { x, y, kind, label: label.to_string(), line_of: None }
}

fn xy(plots: Vec<GraphPlot>, look: Look, x_title: &str, y_title: &str) -> XyGraph {
    XyGraph {
        plots,
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: x_title.into(),
        y_title: y_title.into(),
        look,
    }
}

fn red() -> Color {
    Color::rgb(214, 39, 40)
}

fn green() -> Color {
    Color::rgb(44, 140, 60)
}

/// The groups of a study: the names of its parts and operators (sorted, the tick labels of the graphs), the group of each
/// measurement, and whether the study is crossed (the interaction graph needs every part measured by every operator).
struct StudyGroups<'a> {
    parts: &'a [String],
    operators: &'a [String],
    part: &'a [usize],
    operator: &'a [usize],
    crossed: bool,
}

/// The most labels on a graph's axis.
const MAX_TICK_LABELS: usize = 20;

/// The labels that fit on the axis of a study graph (about 560 px at the app's default size): each label takes its
/// characters at about 7.5 px and 10 px of space; at least one is written.
fn labels_that_fit(names: &[String]) -> usize {
    let longest = names.iter().map(|n| n.chars().count()).max().unwrap_or(0) as f64;
    ((560.0 / (7.5 * longest + 10.0)).floor() as usize).clamp(1, MAX_TICK_LABELS)
}

/// The labelled ticks of groups 1, 2, ...: every k-th group is labelled when the names would overlap (at most
/// [`labels_that_fit`] of them, evenly spread).
fn group_ticks(names: &[String]) -> Vec<crate::graph::SpecialTick> {
    let step = names.len().div_ceil(labels_that_fit(names)).max(1);
    names
        .iter()
        .enumerate()
        .step_by(step)
        .map(|(g, name)| crate::graph::SpecialTick { value: (g + 1) as f64, label: name.clone() })
        .collect()
}

/// The components of variation (grouped columns: %Contribution, %Study Var and, with a tolerance, %Tolerance, of four
/// groups), the measurements by part and by operator with the mean of each group, and for a crossed study the interaction
/// of part and operator: one line per operator over the parts (Origin's Gage graphs, T795).
fn study_graphs(
    main: &mut Vec<SheetColumn>,
    rows: &[(String, Vec<f64>)],
    y: &[f64],
    groups: &StudyGroups,
    tolerance: bool,
) -> Vec<XyGraph> {
    let mut graphs = Vec::new();
    // Four bars per series: the gage, its repeatability and reproducibility, and the part-to-part variation.
    let wanted = [
        ("Total Gage R&R", "Gage R&R"),
        ("Repeatability", "Repeat"),
        ("Reproducibility", "Reprod"),
        ("Part-To-Part", "Part-to-Part"),
    ];
    let pick = |column: usize| -> Vec<f64> {
        wanted
            .iter()
            .map(|(row, _)| {
                rows.iter().find(|r| r.0 == *row).and_then(|r| r.1.get(column).copied()).unwrap_or(f64::NAN)
            })
            .collect()
    };
    let label = "Components of variation";
    let x: Vec<f64> = (1..=wanted.len()).map(|i| i as f64).collect();
    let names: Vec<String> = wanted.iter().map(|(_, short)| short.to_string()).collect();
    let xi = push_numbers(main, "Group", label, Designation::X, x);
    let ci = push_numbers(main, "%Contribution", label, Designation::Y, pick(1));
    let si = push_numbers(main, "%Study Var", label, Designation::Y, pick(4));
    let mut plots = vec![plot(xi, ci, PlotKind::Column, "%Contribution"), plot(xi, si, PlotKind::Column, "%Study Var")];
    let mut look = Look { x_ticks: group_ticks(&names), colors: vec![(0, red()), (1, green())], ..Default::default() };
    if tolerance {
        // %Tolerance is the column after %Study Var (the tolerance is given).
        let ti = push_numbers(main, "%Tolerance", label, Designation::Y, pick(5));
        plots.push(plot(xi, ti, PlotKind::Column, "%Tolerance"));
        look.colors.push((2, Color::rgb(31, 119, 180)));
    }
    let bars = pick(1).into_iter().chain(pick(4)).chain(if tolerance { pick(5) } else { Vec::new() });
    legend_above(&mut look, &plots, bars.chain([0.0]));
    // The bars stand on zero.
    look.y_range = look.y_range.map(|(_, top)| (0.0, top));
    graphs.push(xy(plots, look, "Source", "Percent"));
    for (group, what, name) in
        [(groups.part, "Part", "Measurements by part"), (groups.operator, "Operator", "Measurements by operator")]
    {
        let names = if what == "Part" { groups.parts } else { groups.operators };
        let k = names.len();
        let mut sums = vec![0.0; k];
        let mut counts = vec![0usize; k];
        for (g, v) in group.iter().zip(y) {
            if v.is_finite() {
                sums[*g] += v;
                counts[*g] += 1;
            }
        }
        let means: Vec<f64> =
            (0..k).map(|g| if counts[g] > 0 { sums[g] / counts[g] as f64 } else { f64::NAN }).collect();
        let xs: Vec<f64> = group.iter().map(|g| (*g + 1) as f64).collect();
        let gx: Vec<f64> = (1..=k).map(|g| g as f64).collect();
        let xi = push_numbers(main, what, name, Designation::X, xs);
        let yi = push_numbers(main, "Measurement", name, Designation::Y, y.to_vec());
        let mxi = push_numbers(main, &format!("{what} mean X"), name, Designation::X, gx);
        let myi = push_numbers(main, "Mean", name, Designation::Y, means);
        push_names(main, &format!("{what} name"), name, names);
        let plots = vec![plot(xi, yi, PlotKind::Scatter, "Measurement"), plot(mxi, myi, PlotKind::LineSymbol, "Mean")];
        let mut look = Look { x_ticks: group_ticks(names), colors: vec![(1, red())], ..Default::default() };
        legend_above(&mut look, &plots, y.iter().copied());
        graphs.push(xy(plots, look, what, "Measurement"));
    }
    if groups.crossed {
        // The cell means: one line per operator over the parts, with the operators' names in the legend.
        let (p, o) = (groups.parts.len(), groups.operators.len());
        let mut sums = vec![vec![0.0; p]; o];
        let mut counts = vec![vec![0usize; p]; o];
        for ((pi, oi), v) in groups.part.iter().zip(groups.operator).zip(y) {
            if v.is_finite() {
                sums[*oi][*pi] += v;
                counts[*oi][*pi] += 1;
            }
        }
        let name = "Interaction of part and operator";
        let gx: Vec<f64> = (1..=p).map(|g| g as f64).collect();
        let xi = push_numbers(main, "Part", name, Designation::X, gx);
        let mut plots = Vec::new();
        let mut look = Look { x_ticks: group_ticks(groups.parts), ..Default::default() };
        let mut shown = Vec::new();
        for (j, operator) in groups.operators.iter().enumerate() {
            let means: Vec<f64> =
                (0..p).map(|i| if counts[j][i] > 0 { sums[j][i] / counts[j][i] as f64 } else { f64::NAN }).collect();
            shown.extend(means.iter().copied());
            let yi = push_numbers(main, &format!("Mean {operator}"), name, Designation::Y, means);
            look.colors.push((plots.len(), graph_colour(j)));
            if let Some(shape) = graph_symbol(j) {
                look.symbols.push((plots.len(), shape, SYMBOL_PT, None));
            }
            plots.push(plot(xi, yi, PlotKind::LineSymbol, operator));
        }
        push_names(main, "Part name", name, groups.parts);
        legend_above(&mut look, &plots, shown.into_iter());
        graphs.push(xy(plots, look, "Part", "Mean measurement"));
    }
    graphs
}

/// The colours of the operators of an interaction graph, in turn: the palette of the app's graphs.
const PALETTE: [(u8, u8, u8); 6] =
    [(31, 119, 180), (214, 39, 40), (44, 160, 44), (148, 103, 189), (255, 127, 14), (140, 86, 75)];

/// The symbol size (pt) of the lines of an interaction graph: the size of a plain graph's symbols.
const SYMBOL_PT: f64 = 9.0;

/// A colour of the series `j` (the operators of an interaction graph).
fn graph_colour(j: usize) -> Color {
    let (r, g, b) = PALETTE[j % PALETTE.len()];
    Color::rgb(r, g, b)
}

/// The symbol shape of the series `j` from the seventh on (T795): it changes with every round of the colours, so
/// each line stays recognisable. `None` keeps the plain graph's symbol (a square) for the first six; the shapes
/// here leave the square out.
fn graph_symbol(j: usize) -> Option<SymbolShape> {
    const SHAPES: [SymbolShape; 6] = [
        SymbolShape::TriangleUp,
        SymbolShape::Circle,
        SymbolShape::Diamond,
        SymbolShape::TriangleDown,
        SymbolShape::Pentagon,
        SymbolShape::Hexagon,
    ];
    (j >= PALETTE.len()).then(|| SHAPES[(j / PALETTE.len() - 1) % SHAPES.len()])
}

/// The run chart of a Type 1 study: the measurements in row order, the reference, and the lines at 10 % of the tolerance
/// on either side of it (when there is a tolerance).
fn type1_graph(main: &mut Vec<SheetColumn>, y: &[f64], reference: f64, tolerance: Option<f64>) -> XyGraph {
    let name = "Type 1 run chart";
    let n = y.len();
    let xi = push_numbers(main, "Run", name, Designation::X, (1..=n).map(|i| i as f64).collect());
    let yi = push_numbers(main, "Measurement", name, Designation::Y, y.to_vec());
    let mut plots = vec![plot(xi, yi, PlotKind::LineSymbol, "Measurement")];
    let mut look = Look::default();
    let mut lines = vec![("Reference", reference, green())];
    if let Some(t) = tolerance {
        lines.push(("-10 % of tolerance", reference - 0.1 * t, red()));
        lines.push(("+10 % of tolerance", reference + 0.1 * t, red()));
    }
    for (label, value, color) in lines {
        let lx = push_numbers(main, label, name, Designation::X, vec![1.0, n.max(1) as f64]);
        let ly = push_numbers(main, label, name, Designation::Y, vec![value, value]);
        look.colors.push((plots.len(), color));
        look.dotted.push(plots.len());
        plots.push(plot(lx, ly, PlotKind::Line, &format!("{label} = {}", shown(value))));
    }
    let t = tolerance.unwrap_or(0.0);
    legend_above(&mut look, &plots, y.iter().copied().chain([reference - 0.1 * t, reference + 0.1 * t]));
    xy(plots, look, "Run", "Measurement")
}

/// The legend's font size over the height of the frame of a new graph, and the width of that frame over the font size.
const LEGEND_FONT: f64 = 0.0517;
const FRAME_WIDTH: f64 = 23.0;

/// Puts the legend of `plots` in the upper left corner and ends the vertical axis so far above the data (`values`: all that is
/// drawn) that it stands clear of them. The sizes are those of a legend in `argos_plot`, over its font size: 0.8 from the
/// frame, 0.4 inside its border and 1.3 a line; another 0.8 keeps a symbol clear. More than four entries (an interaction
/// graph has one per operator) stand in as many columns as the frame has room for.
fn legend_above(look: &mut Look, plots: &[GraphPlot], values: impl Iterator<Item = f64>) {
    let entries = plots.len();
    // A column: the sample with its gaps, and the longest name at 0.6 a character.
    let longest = plots.iter().map(|p| p.label.chars().count()).max().unwrap_or(0) as f64;
    let fit = ((FRAME_WIDTH - 1.6) / (3.7 + 0.6 * longest)).floor().clamp(1.0, 8.0) as usize;
    let columns = if entries > 4 { fit } else { 1 };
    look.legend_columns = Some(columns as u32);
    let (lo, hi) =
        values.filter(|v| v.is_finite()).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    if lo > hi {
        return;
    }
    // Equal values (up to rounding) have no span of their own.
    let size = lo.abs().max(hi.abs());
    let span = match hi - lo {
        d if d > 1e-9 * size => d,
        _ if size > 0.0 => 0.1 * size,
        _ => 1.0,
    };
    // The share of the frame that the legend takes; many long names leave the data at least a quarter of it.
    let share = (LEGEND_FONT * (2.4 + 1.3 * entries.div_ceil(columns) as f64)).min(0.75);
    let bottom = lo - 0.05 * span;
    let top = hi + (hi - bottom).max(span) * share / (1.0 - share);
    look.y_range = (bottom.is_finite() && top.is_finite()).then_some((bottom, top));
}

/// The bias of each measurement against its reference, with the line of the regression of the bias on the reference.
fn linearity_graph(main: &mut Vec<SheetColumn>, refs: &[f64], y: &[f64], slope: f64, intercept: f64) -> XyGraph {
    let name = "Bias by reference";
    let bias: Vec<f64> = refs.iter().zip(y).map(|(r, v)| v - r).collect();
    // The mean bias of each reference value, in the order of the values.
    let mut values: Vec<f64> = refs.iter().copied().filter(|v| v.is_finite()).collect();
    values.sort_by(|a, b| a.total_cmp(b));
    values.dedup();
    let means: Vec<f64> = values
        .iter()
        .map(|v| {
            let (sum, count) =
                refs.iter().zip(&bias).filter(|(r, _)| *r == v).fold((0.0, 0usize), |(s, c), (_, b)| (s + b, c + 1));
            sum / count as f64
        })
        .collect();
    let xi = push_numbers(main, "Reference", name, Designation::X, refs.to_vec());
    let yi = push_numbers(main, "Bias", name, Designation::Y, bias.clone());
    let mxi = push_numbers(main, "Reference mean X", name, Designation::X, values.clone());
    let myi = push_numbers(main, "Mean bias", name, Designation::Y, means);
    let lo = values.first().copied().unwrap_or(f64::NAN);
    let hi = values.last().copied().unwrap_or(f64::NAN);
    let line = [intercept + slope * lo, intercept + slope * hi];
    let lx = push_numbers(main, "Fit X", name, Designation::X, vec![lo, hi]);
    let ly = push_numbers(main, "Fit", name, Designation::Y, line.to_vec());
    // The zero line: no bias.
    let zx = push_numbers(main, "Zero X", name, Designation::X, vec![lo, hi]);
    let zy = push_numbers(main, "Zero", name, Designation::Y, vec![0.0, 0.0]);
    let mut look = Look { colors: vec![(1, red()), (2, green())], ..Default::default() };
    look.dotted.push(3);
    look.colors.push((3, Color::rgb(90, 90, 90)));
    let plots = vec![
        plot(xi, yi, PlotKind::Scatter, "Bias"),
        plot(lx, ly, PlotKind::Line, "Regression of the bias"),
        plot(mxi, myi, PlotKind::Scatter, "Mean bias of each reference"),
        plot(zx, zy, PlotKind::Line, "Zero"),
    ];
    legend_above(&mut look, &plots, bias.into_iter().chain(line).chain([0.0]));
    xy(plots, look, "Reference", "Bias")
}

/// The name of the tool in the menu-style status line.
pub(super) fn tool_name(spec: &GageSpec) -> &'static str {
    match spec.kind {
        GageKind::Crossed => "Gage R&R (ANOVA)",
        GageKind::CrossedXbarR => "Gage R&R (Xbar and R)",
        GageKind::Nested => "Nested gage R&R",
        GageKind::Type1 => "Type 1 gage study",
        GageKind::Linearity => "Gage linearity and bias",
    }
}

/// The name prefix of the main result sheet of a study.
pub(super) fn sheet_prefix(spec: &GageSpec) -> &'static str {
    match spec.kind {
        GageKind::Crossed | GageKind::CrossedXbarR | GageKind::Nested => "GageRR",
        GageKind::Type1 => "GageType1",
        GageKind::Linearity => "GageLinearity",
    }
}

fn label_column(name: &str, values: Vec<String>) -> SheetColumn {
    SheetColumn {
        designation: Designation::Label,
        long_name: name.to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(values),
    }
}

fn number_column(name: &str, values: Vec<f64>) -> SheetColumn {
    // Infinite values are missing values: a file stores NaN, not infinity.
    let values = values.into_iter().map(|v| if v.is_finite() { v } else { f64::NAN }).collect();
    SheetColumn {
        designation: Designation::Y,
        long_name: name.to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::numeric(values),
    }
}

/// A table: names in the first column, one numeric column per header.
fn table(first: &str, names: Vec<String>, headers: &[&str], rows: &[Vec<f64>]) -> Vec<SheetColumn> {
    let mut out = vec![label_column(first, names)];
    for (c, h) in headers.iter().enumerate() {
        out.push(number_column(h, rows.iter().map(|r| r[c]).collect()));
    }
    out
}

fn anova_rows(a: &calc::gage::Anova) -> (Vec<String>, Vec<Vec<f64>>) {
    let mut names = Vec::new();
    let mut rows = Vec::new();
    let mut push = |name: &str, r: &calc::gage::AnovaRow| {
        names.push(name.to_string());
        rows.push(vec![r.df, r.ss, r.ms, r.f, r.p]);
    };
    push("Part", &a.part);
    push("Operator", &a.operator);
    if let Some(i) = &a.interaction {
        push("Part*Operator", i);
    }
    push("Repeatability", &a.repeatability);
    names.push("Total".to_string());
    rows.push(vec![a.total.df, a.total.ss, f64::NAN, f64::NAN, f64::NAN]);
    (names, rows)
}

/// The Gage R&R table of a study: the names and the numbers that Origin prints in its order.
fn gage_table(rows: &[GageRow], tolerance: bool, process: bool) -> (Vec<String>, Vec<Vec<f64>>, Vec<&'static str>) {
    let mut headers = vec!["VarComp", "%Contribution", "StdDev", "Study Var", "%Study Var"];
    if tolerance {
        headers.push("%Tolerance");
    }
    if process {
        headers.push("%Process");
    }
    let names = rows.iter().map(|r| r.name.to_string()).collect();
    let values = rows
        .iter()
        .map(|r| {
            let mut v = vec![
                r.varcomp,
                r.contribution.unwrap_or(f64::NAN),
                r.stddev,
                r.study_var,
                r.study_pct.unwrap_or(f64::NAN),
            ];
            if tolerance {
                v.push(r.pct_tolerance.unwrap_or(f64::NAN));
            }
            if process {
                v.push(r.pct_process.unwrap_or(f64::NAN));
            }
            v
        })
        .collect();
    (names, values, headers)
}

/// The rows of the chosen range that have every key and every number, as indices of the keys (first appearance).
struct Keyed {
    /// Each key column's labels, one per kept row, and the index of each kept row's key.
    labels: Vec<Vec<String>>,
    numbers: Vec<Vec<f64>>,
    left_out: usize,
}

fn read_rows(
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
    keys: usize,
    numeric_cols: &[usize],
) -> Result<Keyed, AnalysisError> {
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let mut lengths = Vec::new();
    for id in columns {
        lengths.push(column(*id)?.len());
    }
    let len = lengths.iter().copied().max().unwrap_or(0);
    if len == 0 {
        return Err(AnalysisError::Empty(columns.first().map_or(String::new(), |id| format!("{id:?}"))));
    }
    let (first, last) = match rows {
        RowRange::All => (0, len - 1),
        RowRange::Rows(..) => super::resolve_rows(rows, "the gage study", &[], len)?,
        RowRange::XBetween(..) => {
            return Err(AnalysisError::BadOption(
                "the gage study has no X column to limit; choose rows with a row range".into(),
            ));
        }
    };
    let mut nums: Vec<Vec<f64>> = Vec::new();
    for (k, id) in columns.iter().enumerate() {
        let c = column(*id)?;
        if numeric_cols.contains(&k) {
            let v = sheet.values_of(c).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))?;
            nums.push(v.to_vec());
        } else {
            nums.push(Vec::new());
        }
    }
    let mut labels: Vec<Vec<String>> = vec![Vec::new(); keys];
    let mut numbers: Vec<Vec<f64>> = vec![Vec::new(); numeric_cols.len()];
    let mut left_out = 0usize;
    for row in first..=last.min(len - 1) {
        let mut key_vals = Vec::with_capacity(keys);
        let mut ok = true;
        for id in columns.iter().take(keys) {
            match group_cell(column(*id)?, row) {
                Some(s) => key_vals.push(s),
                None => ok = false,
            }
        }
        let mut num_vals = Vec::with_capacity(numeric_cols.len());
        for &k in numeric_cols {
            let v = nums[k].get(row).copied().unwrap_or(f64::NAN);
            if !v.is_finite() {
                ok = false;
            }
            num_vals.push(v);
        }
        if ok {
            for (k, s) in key_vals.into_iter().enumerate() {
                labels[k].push(s);
            }
            for (k, v) in num_vals.into_iter().enumerate() {
                numbers[k].push(v);
            }
        } else {
            left_out += 1;
        }
    }
    Ok(Keyed { labels, numbers, left_out })
}

/// Dense indices (0, 1, ...) of the labels, and the label of each index. The labels are sorted: by value when every one of
/// them is a number, else alphabetically, so that the groups of a graph come in an order a reader expects.
fn index(labels: &[String]) -> (Vec<usize>, Vec<String>) {
    let mut names: Vec<String> = labels.to_vec();
    names.sort();
    names.dedup();
    let numbers: Option<Vec<f64>> = names.iter().map(|s| s.trim().parse::<f64>().ok()).collect();
    if let Some(v) = numbers {
        let mut pairs: Vec<(f64, String)> = v.into_iter().zip(names).collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        names = pairs.into_iter().map(|(_, s)| s).collect();
    }
    let position: std::collections::HashMap<&str, usize> =
        names.iter().enumerate().map(|(i, s)| (s.as_str(), i)).collect();
    let idx = labels.iter().map(|s| position[s.as_str()]).collect();
    (idx, names)
}

/// The error of the study with the labels of its parts and operators in place of their positions.
fn named_error(e: GageError, parts: &[String], operators: &[String]) -> AnalysisError {
    let text = match e {
        GageError::EmptyCell { part, operator } => format!(
            "part {} has no measurement by operator {}; a crossed study needs every part measured by every operator",
            parts[part], operators[operator]
        ),
        GageError::ReferenceNotConstant(p) => format!("part {} has more than one reference value", parts[p]),
        GageError::PartInTwoOperators(p) => format!(
            "part {} is measured by more than one operator; in a nested study each operator has parts of its own, so \
             label the parts within each operator",
            parts[p]
        ),
        GageError::RangeNeedsEqualCounts { part, count, other, other_count } => {
            calc::gage::range_counts_text(&parts[part], count, &parts[other], other_count)
        }
        other => other.to_string(),
    };
    AnalysisError::BadOption(text)
}

fn gage_error(e: GageError) -> AnalysisError {
    AnalysisError::BadOption(e.to_string())
}

fn options(spec: &GageSpec) -> GageOptions {
    GageOptions {
        study_k: spec.study_k,
        tolerance: spec.tolerance,
        historical_sd: spec.historical_sd,
        alpha: spec.alpha,
    }
}

/// Runs the study on the chosen columns: factors first, then the measurements (Type 1: the measurements only; linearity:
/// part, reference, measurement).
pub(super) fn run(
    spec: &GageSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<GageOutput, AnalysisError> {
    let o = options(spec);
    let mut notes = Vec::new();
    // Which column is which role, by its name (the order of the chosen columns is the order of the roles).
    let name =
        |k: usize| columns.get(k).and_then(|id| sheet.column(*id)).map_or(String::new(), |c| c.short_name.clone());
    let roles: &[&str] = match spec.kind {
        GageKind::Type1 => &["measurement"],
        GageKind::Linearity => &["part", "reference", "measurement"],
        _ => &["part", "operator", "measurement"],
    };
    let described: Vec<String> = roles.iter().enumerate().map(|(k, role)| format!("{role} = {}", name(k))).collect();
    notes.push(format!("Columns: {}.", described.join(", ")));
    match spec.kind {
        GageKind::Crossed | GageKind::CrossedXbarR | GageKind::Nested => {
            if columns.len() != 3 {
                return Err(AnalysisError::BadOption(format!(
                    "a gage R&R needs three columns (part, operator, measurement); {} were chosen",
                    columns.len()
                )));
            }
            let read = read_rows(sheet, columns, rows, 2, &[2])?;
            if read.left_out > 0 {
                notes.push(format!(
                    "{} rows with a missing part, operator or measurement were left out.",
                    read.left_out
                ));
            }
            let y = &read.numbers[0];
            let (op, operator_names) = index(&read.labels[1]);
            let (part_rank, part_labels) = index(&read.labels[0]);
            // The parts of a nested study are numbered within their operator: the same label under two operators is two
            // parts, and each is named by its operator and its label.
            let (part, part_names) = if spec.kind == GageKind::Nested {
                let mut keys: Vec<(usize, usize)> = op.iter().copied().zip(part_rank.iter().copied()).collect();
                keys.sort();
                keys.dedup();
                let position: std::collections::HashMap<(usize, usize), usize> =
                    keys.iter().enumerate().map(|(i, k)| (*k, i)).collect();
                let part = op.iter().copied().zip(part_rank.iter().copied()).map(|k| position[&k]).collect();
                let names = keys
                    .iter()
                    .map(|(o, r)| format!("{}:{}", operator_names[*o], part_labels[*r]))
                    .collect::<Vec<String>>();
                (part, names)
            } else {
                (part_rank, part_labels)
            };
            let (main_names, main_rows, headers, extra);
            match spec.kind {
                GageKind::Crossed => {
                    let c: Crossed =
                        crossed_anova(&part, &op, y, &o).map_err(|e| named_error(e, &part_names, &operator_names))?;
                    let (n, v, h) = gage_table(&c.table.rows, o.tolerance.is_some(), o.historical_sd.is_some());
                    main_names = n;
                    main_rows = v;
                    headers = h;
                    notes.push(format!("{} parts, {} operators, {} trials each.", c.parts, c.operators, c.trials));
                    notes.extend(c.table.notes.iter().cloned());
                    let mut more = Vec::new();
                    if let Some(a) = &c.all_terms {
                        let (names, rows_) = anova_rows(a);
                        more.push((
                            "GageANOVAAll",
                            table(
                                "Source",
                                names,
                                &["DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"],
                                &rows_,
                            ),
                        ));
                    }
                    if let Some(a) = &c.for_gage {
                        let (names, rows_) = anova_rows(a);
                        more.push((
                            "GageANOVA",
                            table(
                                "Source",
                                names,
                                &["DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"],
                                &rows_,
                            ),
                        ));
                    }
                    if let Some(n) = c.table.distinct_categories {
                        notes.push(format!("Number of Distinct Categories = {n}."));
                    }
                    extra = more;
                }
                GageKind::CrossedXbarR => {
                    let c: Crossed =
                        crossed_xbar_r(&part, &op, y, &o).map_err(|e| named_error(e, &part_names, &operator_names))?;
                    let (n, v, h) = gage_table(&c.table.rows, o.tolerance.is_some(), o.historical_sd.is_some());
                    main_names = n;
                    main_rows = v;
                    headers = h;
                    notes.push(format!(
                        "{} parts, {} operators, {} trials each (Xbar and R).",
                        c.parts, c.operators, c.trials
                    ));
                    notes.extend(c.table.notes.iter().cloned());
                    if let Some(n) = c.table.distinct_categories {
                        notes.push(format!("Number of Distinct Categories = {n}."));
                    }
                    extra = Vec::new();
                }
                _ => {
                    let n =
                        nested_anova(&part, &op, y, &o).map_err(|e| named_error(e, &part_names, &operator_names))?;
                    let (names, v, h) = gage_table(&n.table.rows, o.tolerance.is_some(), o.historical_sd.is_some());
                    main_names = names;
                    main_rows = v;
                    headers = h;
                    notes.push(format!(
                        "{} operators, {} parts each, {} trials each (nested).",
                        n.operators, n.parts_per_operator, n.trials
                    ));
                    notes.extend(n.table.notes.iter().cloned());
                    if let Some(d) = n.table.distinct_categories {
                        notes.push(format!("Number of Distinct Categories = {d}."));
                    }
                    let (an, ar) = anova_rows_nested(&n.anova);
                    extra = vec![(
                        "GageANOVA",
                        table("Source", an, &["DF", "Sum of Squares", "Mean Square", "F Value", "Prob>F"], &ar),
                    )];
                }
            }
            let rows_for_graph: Vec<(String, Vec<f64>)> =
                main_names.iter().cloned().zip(main_rows.iter().cloned()).collect();
            let mut main = table("Source", main_names, &headers, &main_rows);
            let crossed = spec.kind != GageKind::Nested;
            let groups =
                StudyGroups { parts: &part_names, operators: &operator_names, part: &part, operator: &op, crossed };
            let mut graphs = if spec.graph {
                study_graphs(&mut main, &rows_for_graph, y, &groups, spec.tolerance.is_some())
            } else {
                Vec::new()
            }
            .into_iter();
            Ok(GageOutput { main, more: extra, notes, graph: graphs.next(), more_graphs: graphs.collect() })
        }
        GageKind::Type1 => {
            if columns.len() != 1 {
                return Err(AnalysisError::BadOption(format!(
                    "the Type 1 study needs one column of measurements; {} were chosen",
                    columns.len()
                )));
            }
            let read = read_rows(sheet, columns, rows, 0, &[0])?;
            if read.left_out > 0 {
                notes.push(format!("{} missing measurements were left out.", read.left_out));
            }
            let t = type1(
                &read.numbers[0],
                spec.reference,
                &Type1Options {
                    k_percent: spec.k_percent,
                    study_k: spec.study_k,
                    tolerance: spec.tolerance,
                    resolution: spec.resolution,
                    alpha: spec.alpha,
                },
            )
            .map_err(gage_error)?;
            let items: Vec<(&str, f64)> = vec![
                ("n", t.n as f64),
                ("Mean", t.mean),
                ("StdDev", t.sd),
                ("Reference", t.reference),
                ("Bias", t.bias),
                ("Study Var", t.study_var),
                ("t (bias = 0)", t.t),
                ("Prob>|t|", t.p),
                ("Cg", t.cg.unwrap_or(f64::NAN)),
                ("Cgk", t.cgk.unwrap_or(f64::NAN)),
                ("%Var (Repeatability)", t.pct_var_repeatability.unwrap_or(f64::NAN)),
                ("%Var (Repeatability and Bias)", t.pct_var_bias.unwrap_or(f64::NAN)),
                ("Resolution (% of Tolerance)", t.resolution_pct.unwrap_or(f64::NAN)),
            ];
            let names = items.iter().map(|(n, _)| n.to_string()).collect();
            let vals = items.iter().map(|(_, v)| vec![*v]).collect::<Vec<_>>();
            if let Some(r) = t.resolution {
                notes.push(match r {
                    Resolution::Good => "Resolution is less than 5 % of the tolerance (good).".into(),
                    Resolution::Equal => "Resolution is equal to 5 % of the tolerance.".into(),
                    Resolution::Bad => "Resolution is more than 5 % of the tolerance (bad).".into(),
                });
            }
            notes.extend(t.notes.iter().cloned());
            let mut main = table("Statistic", names, &["Value"], &vals);
            let graph = spec.graph.then(|| type1_graph(&mut main, &read.numbers[0], spec.reference, spec.tolerance));
            Ok(GageOutput { main, more: Vec::new(), notes, graph, more_graphs: Vec::new() })
        }
        GageKind::Linearity => {
            if columns.len() != 3 {
                return Err(AnalysisError::BadOption(format!(
                    "the linearity study needs three columns (part, reference, measurement); {} were chosen",
                    columns.len()
                )));
            }
            let read = read_rows(sheet, columns, rows, 1, &[1, 2])?;
            if read.left_out > 0 {
                notes.push(format!(
                    "{} rows with a missing part, reference or measurement were left out.",
                    read.left_out
                ));
            }
            let (part, part_names) = index(&read.labels[0]);
            let refs = &read.numbers[0];
            let y = &read.numbers[1];
            let method =
                if spec.range_method { RepeatabilityMethod::SampleRange } else { RepeatabilityMethod::SampleSd };
            let l = linearity(&part, refs, y, &LinearityOptions { process_variation: spec.process_variation, method })
                .map_err(|e| named_error(e, &part_names, &[]))?;
            let reg = [
                ("Intercept", l.intercept, l.intercept_se, l.intercept_t, l.intercept_p),
                ("Slope", l.slope, l.slope_se, l.slope_t, l.slope_p),
            ];
            let names = reg.iter().map(|r| r.0.to_string()).collect();
            let vals = reg.iter().map(|r| vec![r.1, r.2, r.3, r.4]).collect::<Vec<_>>();
            let mut main = table("Term", names, &["Coefficient", "Standard Error", "T", "Prob>|t|"], &vals);
            let mut bias_names: Vec<String> = l.rows.iter().map(|r| shown(r.reference)).collect();
            bias_names.push("Average".into());
            let mut bias_vals: Vec<Vec<f64>> = l
                .rows
                .iter()
                .map(|r| vec![r.parts as f64, r.count as f64, r.bias, r.pct_bias.unwrap_or(f64::NAN), r.t, r.p])
                .collect();
            let a = &l.average;
            bias_vals.push(vec![a.parts as f64, a.count as f64, a.bias, a.pct_bias.unwrap_or(f64::NAN), a.t, a.p]);
            let bias =
                table("Reference", bias_names, &["Parts", "Count", "Bias", "%Bias", "T", "Prob>|t|"], &bias_vals);
            notes.push(format!(
                "S = {}, R-Squared = {} (regression of the bias on the reference, {} measurements).",
                shown(l.s),
                shown(l.r_squared),
                l.count
            ));
            if let (Some(lin), Some(pct)) = (l.linearity, l.pct_linearity) {
                notes.push(format!("Linearity = {} and %Linearity = {}.", shown(lin), shown(pct)));
            } else {
                notes.push("Linearity and %Linearity need a process variation; none was given.".into());
            }
            notes.push(format!("Repeatability standard deviation = {}.", shown(l.repeatability_sd)));
            notes.extend(l.notes.iter().cloned());
            let graph = spec.graph.then(|| linearity_graph(&mut main, refs, y, l.slope, l.intercept));
            Ok(GageOutput { main, more: vec![("GageBias", bias)], notes, graph, more_graphs: Vec::new() })
        }
    }
}

fn anova_rows_nested(a: &calc::gage::Anova) -> (Vec<String>, Vec<Vec<f64>>) {
    let mut names = Vec::new();
    let mut rows = Vec::new();
    for (name, r) in [("Operator", &a.operator), ("Part(Operator)", &a.part), ("Repeatability", &a.repeatability)] {
        names.push(name.to_string());
        rows.push(vec![r.df, r.ss, r.ms, r.f, r.p]);
    }
    names.push("Total".to_string());
    rows.push(vec![a.total.df, a.total.ss, f64::NAN, f64::NAN, f64::NAN]);
    (names, rows)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A balanced crossed study: 4 parts, 2 operators, 3 trials, as (part, operator, value) rows in worksheet order.
    fn crossed_rows() -> Vec<(String, String, f64)> {
        let mut rows = Vec::new();
        for i in 0..4 {
            for j in 0..2 {
                for k in 0..3 {
                    let v = 10.0 + 1.5 * i as f64 + 0.3 * j as f64 + 0.2 * ((i + 2 * j + k) % 3) as f64;
                    rows.push((format!("P{}", i + 1), format!("Op{}", j + 1), v));
                }
            }
        }
        rows
    }

    fn project_with(rows: &[(String, String, f64)], numeric_factors: bool) -> (Project, WindowId, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("gage");
        let parts: Vec<String> = rows.iter().map(|r| r.0.clone()).collect();
        let ops: Vec<String> = rows.iter().map(|r| r.1.clone()).collect();
        let y: Vec<f64> = rows.iter().map(|r| r.2).collect();
        let (pc, oc) = if numeric_factors {
            let num = |v: &[String]| {
                v.iter()
                    .map(|s| s.trim_start_matches(|c: char| c.is_alphabetic()).parse::<f64>().unwrap())
                    .collect::<Vec<f64>>()
            };
            (ColumnData::numeric(num(&parts)), ColumnData::numeric(num(&ops)))
        } else {
            (ColumnData::text(parts), ColumnData::text(ops))
        };
        let a = p.add_column(book, 0, Designation::Y, pc).unwrap();
        let b = p.add_column(book, 0, Designation::Y, oc).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        (p, book, vec![a, b, c])
    }

    fn analyze(p: &mut Project, cols: &[ColumnId], spec: GageSpec) -> Result<Report, AnalysisError> {
        p.analyze(&Request { columns: cols.to_vec(), rows: RowRange::All, tool: Tool::Gage(spec) })
    }

    fn main_sheet(p: &Project, book: WindowId, r: &Report) -> Vec<Vec<f64>> {
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        ws.columns.iter().skip(1).filter(|c| c.comments.is_empty()).map(|c| c.numeric().unwrap().to_vec()).collect()
    }

    #[test]
    fn text_and_numeric_factors_give_the_same_table() {
        let rows = crossed_rows();
        let (mut p, book, cols) = project_with(&rows, false);
        let text = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        let (mut q, book2, cols2) = project_with(&rows, true);
        let numeric = analyze(&mut q, &cols2, GageSpec::default()).unwrap();
        assert_eq!(main_sheet(&p, book, &text), main_sheet(&q, book2, &numeric));
    }

    #[test]
    fn rows_in_any_order_give_the_same_table() {
        let rows = crossed_rows();
        let mut reversed = rows.clone();
        reversed.reverse();
        let (mut p, book, cols) = project_with(&rows, false);
        let (mut q, book2, cols2) = project_with(&reversed, false);
        let a = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        let b = analyze(&mut q, &cols2, GageSpec::default()).unwrap();
        let (x, y) = (main_sheet(&p, book, &a), main_sheet(&q, book2, &b));
        for (cx, cy) in x.iter().zip(&y) {
            for (u, v) in cx.iter().zip(cy) {
                assert!((u - v).abs() <= 1e-9 * u.abs().max(1.0), "{u} vs {v}");
            }
        }
    }

    #[test]
    fn a_missing_measurement_is_left_out_and_said() {
        let mut rows = crossed_rows();
        rows.push(("P1".into(), "Op1".into(), f64::NAN));
        let (mut p, _, cols) = project_with(&rows, false);
        let r = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        assert!(r.notes.iter().any(|n| n.contains("1 rows with a missing")), "{:?}", r.notes);
    }

    #[test]
    fn one_operator_and_an_unbalanced_design_are_refused_with_the_reason() {
        let one: Vec<_> = crossed_rows().into_iter().filter(|r| r.1 == "Op1").collect();
        let (mut p, _, cols) = project_with(&one, false);
        let e = analyze(&mut p, &cols, GageSpec::default()).unwrap_err();
        assert!(e.to_string().contains("two operators"), "{e}");
        let mut unbalanced = crossed_rows();
        unbalanced.pop();
        let (mut q, _, cols2) = project_with(&unbalanced, false);
        let e2 = analyze(&mut q, &cols2, GageSpec::default()).unwrap_err();
        assert!(e2.to_string().contains("not balanced"), "{e2}");
    }

    #[test]
    fn the_crossed_report_has_the_anova_sheets_and_no_infinity() {
        let rows = crossed_rows();
        let (mut p, book, cols) = project_with(&rows, false);
        let r = analyze(&mut p, &cols, GageSpec { tolerance: Some(10.0), ..GageSpec::default() }).unwrap();
        assert_eq!(r.more_sheets.len(), 2, "two ANOVA tables");
        let w = p.workbook(book).unwrap();
        for i in std::iter::once(r.new_sheet.unwrap()).chain(r.more_sheets.iter().copied()) {
            for c in &w.sheets[i].columns {
                if let Some(v) = c.numeric() {
                    assert!(v.iter().all(|x| !x.is_infinite()), "{}", c.long_name);
                }
            }
        }
    }

    #[test]
    fn the_graphs_point_at_columns_of_the_sheet() {
        let rows = crossed_rows();
        let (mut p, book, cols) = project_with(&rows, false);
        let r = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        let w = p.workbook(book).unwrap();
        let _ = w;
        let graphs: Vec<_> = r.new_graph.into_iter().chain(r.more_graphs.iter().copied()).collect();
        assert_eq!(graphs.len(), 4, "components, by part, by operator, interaction");
        for g in graphs {
            for plot in &p.graph(g).unwrap().layers[0].plots {
                assert!(plot.x.is_some_and(|c| p.column(c).is_some()) && p.column(plot.y).is_some(), "{plot:?}");
            }
        }
        // The components graph names its four groups on the axis, in place of numbers (the group column is 1 to 4).
        let first = p.graph(r.new_graph.expect("the components graph")).unwrap();
        let ticks: Vec<&str> = first.layers[0].x_axis.special_ticks.iter().map(|t| t.label.as_str()).collect();
        assert_eq!(ticks, ["Gage R&R", "Repeat", "Reprod", "Part-to-Part"], "{ticks:?}");
    }

    /// The names on the horizontal axis of a graph, in order, with their positions.
    fn axis_names(p: &Project, g: WindowId) -> Vec<(f64, String)> {
        let axis = &p.graph(g).unwrap().layers[0].x_axis;
        assert!(axis.special_ticks_only);
        axis.special_ticks.iter().map(|t| (t.value, t.label.clone())).collect()
    }

    /// The column of a sheet with this long name, of the graph data with this comment.
    fn graph_column<'a>(p: &'a Project, book: WindowId, r: &Report, name: &str, graph: &str) -> &'a crate::Column {
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        ws.columns
            .iter()
            .find(|c| c.long_name == name && c.comments == graph)
            .unwrap_or_else(|| panic!("no column {name} of {graph}"))
    }

    /// Two operators, three parts, two trials, in an order that is not that of the names.
    fn named_rows() -> Vec<(String, String, f64)> {
        let mut rows = Vec::new();
        for (i, part) in ["Zinc", "Brass", "Steel"].iter().enumerate() {
            for (j, operator) in ["Cy", "Ann"].iter().enumerate() {
                for k in 0..2 {
                    rows.push((part.to_string(), operator.to_string(), (10 + 3 * i + j) as f64 + 0.25 * k as f64));
                }
            }
        }
        rows
    }

    /// The graphs by part, by operator and of the interaction say on their axes which part and which operator is where, and
    /// the measurements stand at the place of their name (T795).
    #[test]
    fn the_graphs_name_their_parts_and_operators() {
        let rows = named_rows();
        let (mut p, book, cols) = project_with(&rows, false);
        let r = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        let named = |names: &[&str]| -> Vec<(f64, String)> {
            names.iter().enumerate().map(|(i, n)| ((i + 1) as f64, n.to_string())).collect()
        };
        let [by_part, by_operator, interaction] = r.more_graphs[..] else { panic!("{:?}", r.more_graphs) };
        assert_eq!(axis_names(&p, by_part), named(&["Brass", "Steel", "Zinc"]));
        assert_eq!(axis_names(&p, by_operator), named(&["Ann", "Cy"]));
        assert_eq!(axis_names(&p, interaction), named(&["Brass", "Steel", "Zinc"]));
        let x = graph_column(&p, book, &r, "Part", "Measurements by part").numeric().unwrap().to_vec();
        assert_eq!(x[..12], [3.0, 3.0, 3.0, 3.0, 1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0]);
        let lines: Vec<_> =
            p.graph(interaction).unwrap().layers[0].plots.iter().map(|l| l.label.clone().unwrap()).collect();
        assert_eq!(lines, ["Ann", "Cy"]);
        // A nested study names each part with its operator.
        let nested: Vec<_> = rows
            .iter()
            .map(|(part, operator, v)| (part.clone(), operator.clone(), v + 0.5 * f64::from(part.starts_with('S'))))
            .collect();
        let (mut q, _, cols) = project_with(&nested, false);
        let r = analyze(&mut q, &cols, GageSpec { kind: GageKind::Nested, ..GageSpec::default() }).unwrap();
        assert_eq!(r.more_graphs.len(), 2);
        assert_eq!(
            axis_names(&q, r.more_graphs[0]),
            named(&["Ann:Brass", "Ann:Steel", "Ann:Zinc", "Cy:Brass", "Cy:Steel", "Cy:Zinc"])
        );
    }

    /// With long names the axis has room for some only: the sheet lists all of them beside the group means.
    #[test]
    fn the_sheet_lists_every_name_of_the_groups() {
        let long = |s: &str| format!("Turbine blade of {s} steel");
        let rows: Vec<_> = crossed_rows().into_iter().map(|(part, op, v)| (long(&part), op, v)).collect();
        let (mut p, book, cols) = project_with(&rows, false);
        let r = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        assert!(axis_names(&p, r.more_graphs[0]).len() < 4, "the names do not all fit");
        let parts: Vec<String> = ["P1", "P2", "P3", "P4"].map(long).to_vec();
        for graph in ["Measurements by part", "Interaction of part and operator"] {
            let names = graph_column(&p, book, &r, "Part name", graph);
            assert_eq!((names.designation, names.text().unwrap()), (Designation::Label, &parts[..]), "{graph}");
        }
        let operators = graph_column(&p, book, &r, "Operator name", "Measurements by operator");
        assert_eq!(operators.text().unwrap(), ["Op1", "Op2"]);
    }

    /// The refusals name the part and the operator of the sheet, not their positions.
    #[test]
    fn a_refused_study_names_the_part_and_the_operator() {
        // Part 5 is the second of 3, 5, 7 and operator Cy the second of Ann, Cy.
        let mut rows: Vec<_> = named_rows();
        for r in &mut rows {
            r.0 = match r.0.as_str() {
                "Zinc" => "7",
                "Brass" => "3",
                _ => "5",
            }
            .into();
        }
        rows.retain(|r| !(r.0 == "5" && r.1 == "Cy"));
        for kind in [GageKind::Crossed, GageKind::CrossedXbarR] {
            let (mut p, _, cols) = project_with(&rows, false);
            let e = analyze(&mut p, &cols, GageSpec { kind, ..GageSpec::default() }).unwrap_err().to_string();
            assert!(e.contains("part 5 has no measurement by operator Cy;"), "{e}");
        }
        let linear = |rows: &[(String, f64, f64)], range_method| {
            let mut p = Project::new();
            let book = p.add_workbook("lin");
            let mut add = |data| p.add_column(book, 0, Designation::Y, data).unwrap();
            let cols = [
                add(ColumnData::text(rows.iter().map(|r| r.0.clone()).collect())),
                add(ColumnData::numeric(rows.iter().map(|r| r.1).collect())),
                add(ColumnData::numeric(rows.iter().map(|r| r.2).collect())),
            ];
            let spec = GageSpec { kind: GageKind::Linearity, range_method, ..GageSpec::default() };
            analyze(&mut p, &cols, spec).unwrap_err().to_string()
        };
        let mut rows: Vec<(String, f64, f64)> = Vec::new();
        for (part, reference) in [("Zinc", 2.0), ("Brass", 4.0), ("Steel", 6.0)] {
            rows.extend((0..3).map(|k| (part.to_string(), reference, reference + 0.1 * f64::from(k))));
        }
        // Unequal numbers of measurements between parts at different references, with the method of the ranges.
        let e = linear(&rows[..8], true);
        assert!(
            e.contains("the same number of measurements for every part, but part Brass has 3 and part Steel has 2"),
            "{e}"
        );
        rows[1].1 = 3.0;
        let e = linear(&rows, false);
        assert!(e.contains("part Zinc has more than one reference value"), "{e}");
    }

    /// The notes say which column was taken for which role, and why a p value is missing.
    #[test]
    fn the_notes_name_the_columns_and_the_missing_p() {
        let (mut p, _, cols) = project_with(&crossed_rows(), false);
        let names: Vec<String> = cols.iter().map(|c| p.column(*c).unwrap().short_name.clone()).collect();
        let r = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        let want = format!("Columns: part = {}, operator = {}, measurement = {}.", names[0], names[1], names[2]);
        assert_eq!(r.notes[0], want);
        let r = analyze(&mut p, &cols[2..], GageSpec { kind: GageKind::Type1, reference: 12.0, ..Default::default() });
        assert_eq!(r.unwrap().notes[0], format!("Columns: measurement = {}.", names[2]));
        // Every operator reads the same value each time: no repeatability, so the interaction cannot be tested.
        let mut exact = crossed_rows();
        for (part, operator, v) in &mut exact {
            let (i, j) = (part[1..].parse::<f64>().unwrap(), operator[2..].parse::<f64>().unwrap());
            *v = 10.0 + 1.5 * i + 0.25 * i * j;
        }
        let (mut p, book, cols) = project_with(&exact, false);
        let r = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        let said = r.notes.iter().filter(|n| n.contains("its p cannot be computed (no repeatability)")).count();
        assert_eq!(said, 1, "{:?}", r.notes);
        assert!(r.notes.iter().all(|n| !n.contains("n/a")), "{:?}", r.notes);
        // Rows of the table with all terms: Part, Operator, Part*Operator.
        let all = &p.workbook(book).unwrap().sheets[r.more_sheets[0]];
        let last = all.columns.last().unwrap();
        assert!(last.long_name == "Prob>F" && last.numeric().unwrap()[2].is_nan());
    }

    /// Several parts at one reference value: the standard error is the pooled SD of the parts over the square root of all
    /// measurements at the reference. Expected numbers from scipy (the t test written out), three parts at each of three
    /// references, three to five measurements each.
    #[test]
    fn several_parts_at_one_reference_share_their_repeatability() {
        let mut p = Project::new();
        let book = p.add_workbook("lin");
        let (part, reference, y) = shared_references();
        let cols = [ColumnData::numeric(part), ColumnData::numeric(reference), ColumnData::numeric(y)]
            .map(|d| p.add_column(book, 0, Designation::Y, d).unwrap());
        let r = analyze(&mut p, &cols, GageSpec { kind: GageKind::Linearity, ..GageSpec::default() }).unwrap();
        let bias = &p.workbook(book).unwrap().sheets[r.more_sheets[0]];
        let column =
            |name: &str| bias.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
        assert_eq!(column("Parts"), [3.0, 3.0, 3.0, 9.0]);
        assert_eq!(column("Count"), [12.0, 12.0, 12.0, 36.0]);
        for (name, want) in SHARED_WANT {
            for (got, w) in column(name).iter().zip(want) {
                assert!((got - w).abs() <= 1e-9 * w.abs(), "{name}: {got}, scipy {w}");
            }
        }
    }

    /// Bias, T and p of the references 5, 10 and 15 and of the average of [`shared_references`], from numpy and scipy.
    const SHARED_WANT: [(&str, [f64; 4]); 3] = [
        ("Bias", [0.093333333333333, 0.068333333333333, 0.05, 0.070555555555556]),
        ("T", [4.4749908138636, 3.50286639663876, 2.59305702101442, 6.1427248184426]),
        ("Prob>|t|", [0.00154352158557353, 0.00669327239033487, 0.0290673570067274, 1.453733116808e-06]),
    ];

    /// Part, reference and measurement: parts 1 to 9, three at each of the references 5, 10 and 15, with 3, 4 and 5 readings.
    fn shared_references() -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let (mut part, mut reference, mut y) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..9 {
            for k in 0..3 + i % 3 {
                let rv = 5.0 * (1 + i / 3) as f64;
                part.push((i + 1) as f64);
                reference.push(rv);
                y.push(rv + 0.02 * (i % 4) as f64 + 0.03 * ((i * 5 + k * 3) % 7) as f64 - 0.004 * rv);
            }
        }
        (part, reference, y)
    }

    /// The graph of the bias has the zero line and the mean of each reference beside the points and the regression.
    #[test]
    fn the_bias_graph_has_the_zero_line_and_the_means() {
        let mut p = Project::new();
        let book = p.add_workbook("lin");
        let (part, reference, y) = shared_references();
        let cols = [ColumnData::numeric(part), ColumnData::numeric(reference), ColumnData::numeric(y)]
            .map(|d| p.add_column(book, 0, Designation::Y, d).unwrap());
        let r = analyze(&mut p, &cols, GageSpec { kind: GageKind::Linearity, ..GageSpec::default() }).unwrap();
        let means = p.workbook(book).unwrap().sheets[r.more_sheets[0]].columns[3].numeric().unwrap()[..3].to_vec();
        let layer = &p.graph(r.new_graph.unwrap()).unwrap().layers[0];
        let drawn = |label: &str| {
            let l =
                layer.plots.iter().find(|l| l.label.as_deref() == Some(label)).unwrap_or_else(|| panic!("no {label}"));
            let of = |c: ColumnId| {
                p.column(c).unwrap().numeric().unwrap().iter().copied().filter(|v| v.is_finite()).collect::<Vec<f64>>()
            };
            (l.kind, of(l.x.unwrap()), of(l.y))
        };
        assert_eq!(drawn("Zero"), (PlotKind::Line, vec![5.0, 15.0], vec![0.0, 0.0]));
        let (kind, x, y) = drawn("Mean bias of each reference");
        assert_eq!((kind, x), (PlotKind::Scatter, vec![5.0, 10.0, 15.0]));
        assert!(y.iter().zip(&means).all(|(a, b)| (a - b).abs() < 1e-12), "{y:?} {means:?}");
        assert_eq!(drawn("Bias").2.len(), 36);
    }

    /// With a tolerance the components graph has bars of %Tolerance, the numbers of the table.
    #[test]
    fn a_tolerance_adds_its_bars_to_the_components() {
        let (mut p, book, cols) = project_with(&crossed_rows(), false);
        let labels = |p: &Project, r: &Report| -> Vec<String> {
            p.graph(r.new_graph.unwrap()).unwrap().layers[0].plots.iter().map(|l| l.label.clone().unwrap()).collect()
        };
        let without = analyze(&mut p, &cols, GageSpec::default()).unwrap();
        assert_eq!(labels(&p, &without), ["%Contribution", "%Study Var"]);
        let r = analyze(&mut p, &cols, GageSpec { tolerance: Some(10.0), ..GageSpec::default() }).unwrap();
        assert_eq!(labels(&p, &r), ["%Contribution", "%Study Var", "%Tolerance"]);
        let bars = graph_column(&p, book, &r, "%Tolerance", "Components of variation").numeric().unwrap()[..4].to_vec();
        let table = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let of_table = graph_column(&p, book, &r, "%Tolerance", "").numeric().unwrap();
        for (bar, name) in bars.iter().zip(["Total Gage R&R", "Repeatability", "Reproducibility", "Part-To-Part"]) {
            let row = table.columns[0].text().unwrap().iter().position(|n| n == name).unwrap();
            assert_eq!(*bar, of_table[row], "{name}");
        }
    }

    #[test]
    fn groups_are_sorted_by_value_or_by_name() {
        let labels: Vec<String> = ["10", "9", "100", "9"].iter().map(|s| s.to_string()).collect();
        let (idx, names) = index(&labels);
        assert_eq!(names, ["9", "10", "100"]);
        assert_eq!(idx, [1, 0, 2, 0]);
        let text: Vec<String> = ["Steel", "Brass", "Zinc"].iter().map(|s| s.to_string()).collect();
        assert_eq!(index(&text).1, ["Brass", "Steel", "Zinc"]);
    }

    #[test]
    fn errors_name_the_labels_not_the_positions() {
        let parts: Vec<String> = ["Brass", "Steel", "Zinc"].iter().map(|s| s.to_string()).collect();
        let ops = vec!["A".to_string(), "B".to_string()];
        let e = named_error(GageError::EmptyCell { part: 0, operator: 1 }, &parts, &ops).to_string();
        assert!(e.contains("part Brass") && e.contains("operator B"), "{e}");
        let e = named_error(GageError::ReferenceNotConstant(2), &parts, &[]).to_string();
        assert!(e.contains("part Zinc has more than one reference value"), "{e}");
        let e = named_error(GageError::PartInTwoOperators(1), &parts, &ops).to_string();
        assert!(e.contains("part Steel is measured by more than one operator"), "{e}");
    }

    #[test]
    fn many_groups_get_at_most_twenty_readable_labels() {
        let names: Vec<String> = (1..=30).map(|i| format!("Part {i}")).collect();
        let ticks = group_ticks(&names);
        assert!(ticks.len() <= MAX_TICK_LABELS && ticks.len() > 1, "{}", ticks.len());
        assert_eq!(ticks[0].value, 1.0);
        assert!(ticks.iter().all(|t| names[t.value as usize - 1] == t.label));
        let long: Vec<String> = (1..=200).map(|i| format!("Long part name number {i}")).collect();
        assert!(group_ticks(&long).len() <= MAX_TICK_LABELS);
        assert_eq!(group_ticks(&names[..3]).len(), 3);
        // Six long names (20 characters) take fewer labels than six: the labels must not run into one another.
        let six: Vec<String> = (0..6).map(|i| format!("Long name of part {i:02}")).collect();
        let ticks = group_ticks(&six);
        assert!(ticks.len() < 6 && !ticks.is_empty(), "{}", ticks.len());
    }

    #[test]
    fn the_nested_report_gives_its_distinct_categories_and_the_interaction_graph_its_operators() {
        // Nested: each operator has its own parts, labelled 1 to 3 within the operator.
        let mut nested = Vec::new();
        for j in 0..2 {
            for i in 0..3 {
                for k in 0..2 {
                    let v = 10.0 + 0.5 * (j * 3 + i) as f64 + 0.2 * ((i + k) % 2) as f64 + 0.1 * j as f64;
                    nested.push((format!("P{}", i + 1), format!("Op{}", j + 1), v));
                }
            }
        }
        let (mut p, _, cols) = project_with(&nested, false);
        let n = analyze(&mut p, &cols, GageSpec { kind: GageKind::Nested, ..GageSpec::default() }).unwrap();
        // The value is floor() of the ratio (the printed nested report gives 1: calc's test checks that one).
        let distinct =
            n.notes.iter().find_map(|t| t.strip_prefix("Number of Distinct Categories = ")).expect("the note");
        assert!(distinct.trim_end_matches('.').parse::<u32>().is_ok(), "{distinct}");
        // The crossed study: four graphs, the interaction graph last with one line per operator.
        let rows = crossed_rows();
        let (mut q, _, cols2) = project_with(&rows, false);
        let c = analyze(&mut q, &cols2, GageSpec::default()).unwrap();
        let interaction = q.graph(c.more_graphs[2]).unwrap();
        assert_eq!(interaction.layers[0].plots.len(), 2, "one line per operator");
    }

    #[test]
    fn the_interaction_graph_tells_operators_beyond_the_sixth_apart_by_their_symbol() {
        // Fourteen operators, three parts, two trials: the colours come round again from the seventh, the shapes from the thirteenth.
        let mut rows = Vec::new();
        for j in 0..14 {
            for i in 0..3 {
                for k in 0..2 {
                    let v = 10.0 + 1.0 * i as f64 + 0.2 * j as f64 + 0.1 * ((i + k + j) % 3) as f64;
                    rows.push((format!("P{}", i + 1), format!("Op{}", j + 1), v));
                }
            }
        }
        let (mut q, _, cols) = project_with(&rows, false);
        let c = analyze(&mut q, &cols, GageSpec::default()).unwrap();
        let interaction = q.graph(c.more_graphs[2]).unwrap();
        let symbols: Vec<_> = interaction.layers[0].plots.iter().map(|p| p.symbol.clone()).collect();
        assert_eq!(symbols.len(), 14, "one line per operator");
        for (a, sa) in symbols.iter().enumerate() {
            for sb in &symbols[a + 1..] {
                assert!(
                    (sa.color, sa.shape) != (sb.color, sb.shape),
                    "two operators look alike: {:?} and {:?}",
                    sa.shape,
                    sb.shape
                );
            }
        }
        assert_eq!(symbols[6].color, symbols[0].color, "the seventh has the first colour again");
        assert_ne!(symbols[6].shape, symbols[0].shape, "and another shape");
        assert!(symbols.iter().all(|s| s.size_pt == symbols[0].size_pt), "all symbols of one size");
    }

    #[test]
    fn type1_and_linearity_write_their_sheets() {
        let vals: Vec<f64> = (0..30).map(|k| 5.0 + 0.001 * ((k * 7 % 11) as f64 - 5.0)).collect();
        let mut p = Project::new();
        let book = p.add_workbook("t1");
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vals)).unwrap();
        let spec = GageSpec {
            kind: GageKind::Type1,
            reference: 5.0,
            tolerance: Some(0.1),
            resolution: Some(0.0005),
            ..GageSpec::default()
        };
        let r = analyze(&mut p, &[c], spec).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[0].text().unwrap().len(), 13);
        assert!(r.notes.iter().any(|n| n.contains("good")), "{:?}", r.notes);

        let mut q = Project::new();
        let book = q.add_workbook("lin");
        let mut parts = Vec::new();
        let mut refs = Vec::new();
        let mut ys = Vec::new();
        for i in 0..6 {
            let rv = 2.0 + 4.0 * i as f64;
            for k in 0..4 {
                parts.push(format!("{}", i + 1));
                refs.push(rv);
                ys.push(rv + 0.1 + 0.02 * (rv - 12.0) + 0.05 * ((k * 3 + i) % 4) as f64);
            }
        }
        let a = q.add_column(book, 0, Designation::Y, ColumnData::text(parts)).unwrap();
        let b = q.add_column(book, 0, Designation::Y, ColumnData::numeric(refs)).unwrap();
        let cc = q.add_column(book, 0, Designation::Y, ColumnData::numeric(ys)).unwrap();
        let spec = GageSpec { kind: GageKind::Linearity, process_variation: Some(0.083), ..GageSpec::default() };
        let r = analyze(&mut q, &[a, b, cc], spec).unwrap();
        assert_eq!(r.more_sheets.len(), 1);
        let bias = &q.workbook(book).unwrap().sheets[r.more_sheets[0]];
        // six reference values and the average
        assert_eq!(bias.columns[0].text().unwrap().last().map(String::as_str), Some("Average"));
        assert!(r.notes.iter().any(|n| n.starts_with("Linearity = ")), "{:?}", r.notes);
    }
}

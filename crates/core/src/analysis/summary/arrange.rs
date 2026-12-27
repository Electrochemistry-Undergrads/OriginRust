//! The arrangements of Graphical Summary other than Separate Graphs: Per Variable, Per Group and All in One
//! (Origin's "Graph Arrangement"). Each variable-group is a subset. A graph (a page) has one panel row per subset:
//! the histogram with the normal curve, a horizontal box chart with outliers and the mean mark, and the intervals of
//! the mean (blue) and the median (red). Within a column the panels of one variable are linked: they share the X
//! scale of the column's first panel. Under the panels is the table with Origin's columns and order. A graph holds
//! at most [`MAX_ROWS`] rows; more rows continue on further graphs. The arrangements are described in
//! `docs/spec/statistics.md`, section 22.

use super::*;
use crate::graph::{
    AxisSide, DataLabels, Font, Frame, LabelForm, LabelPosition, LayerLink, LinkUnit, PlotKind, ScaleLink, SymbolShape,
    TextLabel,
};

/// The most rows (panel rows and table rows) one graph holds. A variable-group beyond it goes on the next graph of
/// the same arrangement, named with "(2)", "(3)" and so on; no row is left out.
pub(super) const MAX_ROWS: usize = 40;

// Page geometry in inches (Argos's layout, not Origin's): the title and the column headings above the first row,
// then one band per subset, then the table.
const PAGE_W_IN: f64 = 11.0;
const TOP_IN: f64 = 1.25;
const BAND_IN: f64 = 1.4;
const LABEL_IN: f64 = 0.3;
const FRAME_IN: f64 = 0.7;
const ROW_IN: f64 = 0.26;
/// The room under the last row of a variable for its X tick labels and X title, before the next variable's row.
const TICKS_IN: f64 = 0.4;
/// Left edge and width of the histogram, box chart and interval plot columns.
const COLUMNS_IN: [(f64, f64); 3] = [(1.0, 3.8), (5.3, 3.0), (8.8, 2.0)];
/// The width of the table's first column, in inches (its other columns are as wide as their numbers).
const TABLE_LABEL_IN: f64 = 2.6;
/// Average width of a character as a fraction of the font size: a generous estimate for Arial, so that a text
/// shortened to its estimated width fits its space.
const CHAR_EM: f64 = 0.65;

/// The numbers of one subset that the arrangements' table shows, in Origin's order: N, Mean, Mean upper, Mean
/// lower, SD, SD upper, SD lower, Minimum, Median, Maximum, A-Squared, P-Value. Upper before lower, as Origin.
pub(super) const ROW_HEADERS: [&str; 12] = [
    "N",
    "Mean",
    "Mean upper",
    "Mean lower",
    "SD",
    "SD upper",
    "SD lower",
    "Minimum",
    "Median",
    "Maximum",
    "A-Squared",
    "P-Value",
];

/// One variable-group of the arrangements.
#[derive(Clone, Debug)]
pub(super) struct Subset {
    /// The variable's position among the chosen columns.
    pub var: usize,
    /// The variable's display name.
    pub var_label: String,
    /// The variable's units (empty when it has none).
    pub units: String,
    /// The table name: the variable and the group values, for example "Weight Luxury=N" in the report table.
    pub title: String,
    /// The group columns' names and the group's values, one each per group column (empty without groups).
    pub group_names: Vec<String>,
    pub group_values: Vec<String>,
    /// The numbers of [`ROW_HEADERS`].
    pub row: [f64; 12],
}

impl Subset {
    /// "Luxury=N" (or "Luxury=N, Sex=M"): the text that names the group. Empty without groups.
    pub fn band(&self) -> String {
        self.group_names.iter().zip(&self.group_values).map(|(n, v)| format!("{n}={v}")).collect::<Vec<_>>().join(", ")
    }

    /// "Weight Luxury=N": the variable and its group, the name of a panel row of All in One and of the table row.
    pub fn subset_label(&self) -> String {
        let band = self.band();
        if band.is_empty() { self.var_label.clone() } else { format!("{} {band}", self.var_label) }
    }
}

/// Origin's table of the arrangements: one row per subset, in the order the subsets were made (variable by
/// variable, group by group). The headers are the names of [`ROW_HEADERS`].
pub(super) fn origin_table(subsets: &[Subset]) -> ResultTable {
    let mut table = ResultTable::new(&ROW_HEADERS);
    for s in subsets {
        table.push_row(s.title.clone(), s.row.to_vec(), vec![String::new(); ROW_HEADERS.len()]);
    }
    table
}

/// What a plot of a panel shows: the histogram column (the bars and the normal curve), the box chart (the box, its
/// median, the whiskers and their caps, the outliers and the mean mark) and the interval plot (the two intervals,
/// their caps and the two estimates).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::analysis) enum Role {
    Bars,
    Curve,
    BoxOutline,
    BoxMedian,
    Whisker,
    Outliers,
    MeanMark,
    MeanInterval,
    MedianInterval,
    MeanEstimate,
    MedianEstimate,
    /// The short end caps of the whiskers (black) and of the two intervals (blue, red).
    WhiskerCap,
    MeanCap,
    MedianCap,
}

impl Role {
    /// The panel column (0 histogram, 1 box chart, 2 intervals) the plot belongs to.
    fn column(self) -> usize {
        match self {
            Role::Bars | Role::Curve => 0,
            Role::BoxOutline | Role::BoxMedian | Role::Whisker | Role::Outliers | Role::MeanMark | Role::WhiskerCap => {
                1
            }
            _ => 2,
        }
    }
}

/// One plot of a panel: its X and Y columns (positions on the result sheet) and, for an estimate, the column of
/// its label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::analysis) struct Plot {
    pub x: usize,
    pub y: usize,
    pub role: Role,
    pub label: Option<usize>,
}

/// What the columns of one subset are made from.
pub(super) struct BandInput<'a> {
    pub title: &'a str,
    pub units: &'a str,
    /// The numbers without the missing ones, ascending.
    pub sorted: &'a [f64],
    pub mean: f64,
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
    pub mean_ci: (f64, f64),
    pub median_ci: (f64, f64),
}

/// The plots of one subset's panel row.
#[derive(Clone, Debug)]
pub(in crate::analysis) struct Band {
    pub plots: Vec<Plot>,
}

/// One panel row of a graph: the text of its label, the X title of its columns, the variable it belongs to (rows
/// of one variable share an X scale) and its plots.
#[derive(Clone, Debug)]
pub(in crate::analysis) struct PanelRow {
    pub label: String,
    pub x_title: String,
    pub var: usize,
    pub band: Band,
}

/// One graph of an arrangement: its name, title, the panel rows and the table under them.
pub(in crate::analysis) struct Page {
    /// The graph's name in the project.
    pub name: String,
    /// The title printed above the panels.
    pub title: String,
    /// The level of the intervals in percent, as the headings print it ("95").
    pub level_pct: String,
    /// One panel row per subset of this graph.
    pub rows: Vec<PanelRow>,
    /// The table under the panels: the header row, then one row per subset.
    pub table: Vec<Vec<String>>,
}

impl Page {
    /// Moves every column position by `by` (the columns are added to the result sheet after the report columns).
    pub(super) fn shift(&mut self, by: usize) {
        for row in &mut self.rows {
            for p in &mut row.band.plots {
                p.x += by;
                p.y += by;
                p.label = p.label.map(|l| l + by);
            }
        }
    }
}

fn value_pair(
    cols: &mut Vec<SheetColumn>,
    name: &str,
    title: &str,
    units: &str,
    xs: Vec<f64>,
    ys: Vec<f64>,
) -> (usize, usize) {
    let at = cols.len();
    cols.push(value_column(&format!("{name} X"), title, units, Designation::X, xs));
    cols.push(value_column(&format!("{name} Y"), title, "", Designation::Y, ys));
    (at, at + 1)
}

/// Pushes the histogram (`hist`: its columns, the normal curve's X and Y last) and the box and interval columns of
/// one subset onto `cols`, and returns the subset's plots. Positions are indexes of `cols`.
pub(super) fn push_band(cols: &mut Vec<SheetColumn>, hist: Vec<SheetColumn>, d: &BandInput) -> Vec<Plot> {
    let mut plots = Vec::new();
    let n_hist = hist.len() - 2;
    let base = cols.len();
    // The histogram's bin centres and counts are its first and third columns (see `histogram_and_curve`).
    plots.push(Plot { x: base, y: base + 2, role: Role::Bars, label: None });
    plots.push(Plot { x: base + n_hist, y: base + n_hist + 1, role: Role::Curve, label: None });
    cols.extend(hist);

    // The box chart: a horizontal box at height 1 (the box runs from 0.7 to 1.3), whiskers to the most extreme
    // numbers within 1.5 interquartile ranges of the box (Tukey's rule), and the numbers beyond as outliers.
    let (t, u) = (d.title, d.units);
    let iqr = d.q3 - d.q1;
    let (fence_lo, fence_hi) = (d.q1 - 1.5 * iqr, d.q3 + 1.5 * iqr);
    let lower = d.sorted.iter().copied().find(|v| *v >= fence_lo).unwrap_or(d.q1).min(d.q1);
    let upper = d.sorted.iter().rev().copied().find(|v| *v <= fence_hi).unwrap_or(d.q3).max(d.q3);
    let outliers: Vec<f64> = d.sorted.iter().copied().filter(|v| *v < fence_lo || *v > fence_hi).collect();
    let (x, y) = value_pair(cols, "Box", t, u, vec![d.q1, d.q3, d.q3, d.q1, d.q1], vec![0.7, 0.7, 1.3, 1.3, 0.7]);
    plots.push(Plot { x, y, role: Role::BoxOutline, label: None });
    let (x, y) = value_pair(cols, "Median", t, u, vec![d.median, d.median], vec![0.7, 1.3]);
    plots.push(Plot { x, y, role: Role::BoxMedian, label: None });
    let (x, y) = value_pair(cols, "Lower whisker", t, u, vec![lower, d.q1], vec![1.0, 1.0]);
    plots.push(Plot { x, y, role: Role::Whisker, label: None });
    let (x, y) = value_pair(cols, "Upper whisker", t, u, vec![d.q3, upper], vec![1.0, 1.0]);
    plots.push(Plot { x, y, role: Role::Whisker, label: None });
    if !outliers.is_empty() {
        let n = outliers.len();
        let (x, y) = value_pair(cols, "Outliers", t, u, outliers, vec![1.0; n]);
        plots.push(Plot { x, y, role: Role::Outliers, label: None });
    }
    let (x, y) = value_pair(cols, "Mean mark", t, u, vec![d.mean], vec![1.0]);
    plots.push(Plot { x, y, role: Role::MeanMark, label: None });

    // The intervals: the mean at height 2 (blue), the median at height 1 (red), each estimate marked and named.
    let (x, y) = value_pair(cols, "Mean interval", t, u, vec![d.mean_ci.0, d.mean_ci.1], vec![2.0, 2.0]);
    plots.push(Plot { x, y, role: Role::MeanInterval, label: None });
    let (x, y) = value_pair(cols, "Median interval", t, u, vec![d.median_ci.0, d.median_ci.1], vec![1.0, 1.0]);
    plots.push(Plot { x, y, role: Role::MedianInterval, label: None });
    let (x, y) = value_pair(cols, "Mean estimate", t, u, vec![d.mean], vec![2.0]);
    let label = cols.len();
    cols.push(label_column("Mean estimate label", vec!["Mean".into()]));
    plots.push(Plot { x, y, role: Role::MeanEstimate, label: Some(label) });
    let (x, y) = value_pair(cols, "Median estimate", t, u, vec![d.median], vec![1.0]);
    let label = cols.len();
    cols.push(label_column("Median estimate label", vec!["Median".into()]));
    plots.push(Plot { x, y, role: Role::MedianEstimate, label: Some(label) });

    // End caps: a short upright line at each end of the whiskers and of the two intervals. They come last, so the
    // positions of the plots above do not change.
    const CAP: f64 = 0.12;
    for v in [lower, upper] {
        let (x, y) = value_pair(cols, "Whisker cap", t, u, vec![v, v], vec![1.0 - CAP, 1.0 + CAP]);
        plots.push(Plot { x, y, role: Role::WhiskerCap, label: None });
    }
    for v in [d.mean_ci.0, d.mean_ci.1] {
        let (x, y) = value_pair(cols, "Mean cap", t, u, vec![v, v], vec![2.0 - CAP, 2.0 + CAP]);
        plots.push(Plot { x, y, role: Role::MeanCap, label: None });
    }
    for v in [d.median_ci.0, d.median_ci.1] {
        let (x, y) = value_pair(cols, "Median cap", t, u, vec![v, v], vec![1.0 - CAP, 1.0 + CAP]);
        plots.push(Plot { x, y, role: Role::MedianCap, label: None });
    }
    plots
}

/// Removes the zeros that end a number's decimals ("1270.5000" to "1270.5", "3.00000E-6" to "3E-6").
fn trim_zeros(text: &str) -> String {
    let (mantissa, exponent) = match text.split_once('E') {
        Some((m, e)) => (m, Some(e)),
        None => (text, None),
    };
    let mantissa = if mantissa.contains('.') { mantissa.trim_end_matches('0').trim_end_matches('.') } else { mantissa };
    match exponent {
        Some(e) => format!("{mantissa}E{e}"),
        None => mantissa.to_string(),
    }
}

/// The number as Origin's table prints it, readable at any size: N whole; the other numbers with four decimals
/// (the A-Squared and the P-value with five), and in exponent form below 0.0001, from 10 million up, and for a
/// P-value below 0.001 ("8.68148E-4"). No zeros that add nothing ("746", "1270.5"). Empty for a missing number.
fn cell(role: &str, v: f64) -> String {
    if v.is_nan() {
        return String::new();
    }
    if role == "N" {
        return format!("{v:.0}");
    }
    let a = v.abs();
    let exponent_form = (a != 0.0 && (a < 1e-4 || a >= 1e7)) || (role == "P" && a < 1e-3);
    if exponent_form {
        return trim_zeros(&format!("{v:.5E}"));
    }
    let decimals = if matches!(role, "P" | "AD") { 5 } else { 4 };
    trim_zeros(&format!("{v:.decimals$}"))
}

/// The text shortened with "..." so that, at `pt` points, it is about `width_in` inches wide.
pub(super) fn fit(text: &str, width_in: f64, pt: f64) -> String {
    let max = ((width_in * 72.0 / (pt * CHAR_EM)).floor() as usize).max(4);
    if text.chars().count() <= max {
        text.to_string()
    } else {
        format!("{}...", text.chars().take(max - 3).collect::<String>())
    }
}

/// The cells of one table row: the row label and the twelve numbers.
fn table_row(label: String, row: &[f64; 12]) -> Vec<String> {
    let names = ["N", "Mean", "Mean UCI", "Mean LCI", "SD", "SD UCI", "SD LCI", "Min", "Median", "Max", "AD", "P"];
    std::iter::once(label).chain(row.iter().zip(names).map(|(v, n)| cell(n, *v))).collect()
}

/// The table's header row, with the interval headers named by level as Origin names them.
fn table_header(first: &str, level_pct: &str) -> Vec<String> {
    let ci = |name: &str| format!("{level_pct}% {name}");
    vec![
        fit(first, TABLE_LABEL_IN, 8.0),
        "N".into(),
        "Mean".into(),
        ci("UCI"),
        ci("LCI"),
        "SD".into(),
        ci("UCI"),
        ci("LCI"),
        "Min".into(),
        "Median".into(),
        "Max".into(),
        "AD".into(),
        "P".into(),
    ]
}

/// One row of a graph before it is cut into graphs: the subset, its panel label and the table's label.
struct Entry {
    label: String,
    x_title: String,
    table_label: String,
    subset: usize,
}

/// The graphs of an arrangement: the subsets (in table order) and the plots of each subset that has a panel
/// (`None` for the others, whose rows stay in the table). Every row is in one graph; more than [`MAX_ROWS`] rows make
/// further graphs, and a note says so.
pub(super) fn pages(
    arrangement: GraphArrangement,
    subsets: &[Subset],
    panels: &[Option<Vec<Plot>>],
    level_pct: &str,
    notes: &mut Vec<String>,
) -> Vec<Page> {
    let entry = |i: usize, label: String, table_label: String| Entry {
        label,
        x_title: axis_title(&subsets[i]),
        table_label,
        subset: i,
    };
    let mut out = Vec::new();
    match arrangement {
        GraphArrangement::PerVariable => {
            let mut vars: Vec<usize> = subsets.iter().map(|s| s.var).collect();
            vars.dedup();
            for v in vars {
                let members: Vec<usize> = (0..subsets.len()).filter(|i| subsets[*i].var == v).collect();
                let name = subsets[members[0]].var_label.clone();
                let first = if subsets[members[0]].group_names.is_empty() {
                    "Variable".to_string()
                } else {
                    subsets[members[0]].group_names.join(", ")
                };
                let entries: Vec<Entry> = members
                    .iter()
                    .map(|&i| {
                        let s = &subsets[i];
                        if s.group_values.is_empty() {
                            entry(i, s.var_label.clone(), s.var_label.clone())
                        } else {
                            entry(i, s.band(), s.group_values.join(", "))
                        }
                    })
                    .collect();
                out.extend(paged(
                    &name,
                    &format!("Summary of {name}"),
                    &first,
                    level_pct,
                    &entries,
                    subsets,
                    panels,
                    notes,
                ));
            }
        }
        GraphArrangement::PerGroup => {
            let mut keys: Vec<Vec<String>> = Vec::new();
            for s in subsets {
                if !keys.contains(&s.group_values) {
                    keys.push(s.group_values.clone());
                }
            }
            for key in keys {
                let members: Vec<usize> = (0..subsets.len()).filter(|i| subsets[*i].group_values == key).collect();
                let band = subsets[members[0]].band();
                let name = if band.is_empty() { "Summary".to_string() } else { band };
                let entries: Vec<Entry> = members
                    .iter()
                    .map(|&i| entry(i, subsets[i].var_label.clone(), subsets[i].var_label.clone()))
                    .collect();
                out.extend(paged(
                    &name,
                    &format!("Summary of {name}"),
                    "Variable",
                    level_pct,
                    &entries,
                    subsets,
                    panels,
                    notes,
                ));
            }
        }
        GraphArrangement::AllInOne => {
            if !subsets.is_empty() {
                let entries: Vec<Entry> = (0..subsets.len())
                    .map(|i| entry(i, subsets[i].subset_label(), subsets[i].subset_label()))
                    .collect();
                let title = "Summary of all variables and groups";
                out.extend(paged("Graphical Summary", title, "Subset", level_pct, &entries, subsets, panels, notes));
            }
        }
        GraphArrangement::SeparateGraphs => {}
    }
    out
}

/// The entries of one arrangement's group of graphs, cut into graphs of at most [`MAX_ROWS`] rows. The second and
/// later graphs carry " (2)", " (3)" and so on in their names and titles.
#[allow(clippy::too_many_arguments)]
fn paged(
    base: &str,
    title: &str,
    first: &str,
    level_pct: &str,
    entries: &[Entry],
    subsets: &[Subset],
    panels: &[Option<Vec<Plot>>],
    notes: &mut Vec<String>,
) -> Vec<Page> {
    let chunks: Vec<&[Entry]> = entries.chunks(MAX_ROWS).collect();
    if chunks.len() > 1 {
        notes.push(format!(
            "{base}: its {} rows are drawn on {} graphs of at most {MAX_ROWS} rows each; each graph's table has its own rows.",
            entries.len(),
            chunks.len()
        ));
    }
    chunks
        .iter()
        .enumerate()
        .map(|(k, chunk)| {
            let suffix = if k == 0 { String::new() } else { format!(" ({})", k + 1) };
            let rows = chunk
                .iter()
                .map(|e| PanelRow {
                    label: e.label.clone(),
                    x_title: e.x_title.clone(),
                    var: subsets[e.subset].var,
                    band: Band { plots: panels[e.subset].clone().unwrap_or_default() },
                })
                .collect();
            let table = std::iter::once(table_header(first, level_pct))
                .chain(
                    chunk.iter().map(|e| table_row(fit(&e.table_label, TABLE_LABEL_IN, 8.0), &subsets[e.subset].row)),
                )
                .collect();
            Page {
                name: format!("{base}{suffix}"),
                title: format!("{title}{suffix}"),
                level_pct: level_pct.to_string(),
                rows,
                table,
            }
        })
        .collect()
}

/// The X title of a subset's panels: the variable's name and its units in brackets.
fn axis_title(s: &Subset) -> String {
    if s.units.is_empty() { s.var_label.clone() } else { format!("{} ({})", s.var_label, s.units) }
}

/// The height of a text's top edge above the panels' frames, in fractions of the frame height: `y_in` is the
/// text's top on the page, in inches.
fn at_page(y_in: f64) -> f64 {
    (y_in - (TOP_IN + LABEL_IN)) / FRAME_IN
}

/// Plot style of one role, as the existing summary graph uses it: blue for the mean, red for the median.
fn style(plot: &mut crate::graph::Plot, role: Role, label: Option<ColumnId>, font: &Font) {
    use crate::color::Color;
    let blue = super::BLUE;
    let red = super::RED;
    let (kind, color, width, name) = match role {
        Role::Bars => (PlotKind::Column, blue, 1.0, "Histogram"),
        Role::Curve => (PlotKind::Line, red, 1.5, "Normal"),
        Role::BoxOutline => (PlotKind::Line, Color::BLACK, 1.0, "Box"),
        Role::BoxMedian => (PlotKind::Line, Color::BLACK, 2.0, "Median"),
        Role::Whisker => (PlotKind::Line, Color::BLACK, 1.0, "Whisker"),
        Role::Outliers => (PlotKind::Scatter, red, 1.0, "Outliers"),
        Role::MeanMark => (PlotKind::Scatter, blue, 1.0, "Mean"),
        Role::MeanInterval => (PlotKind::Line, blue, 2.5, "Mean interval"),
        Role::MedianInterval => (PlotKind::Line, red, 2.5, "Median interval"),
        Role::MeanEstimate => (PlotKind::Scatter, blue, 1.0, "Mean"),
        Role::MedianEstimate => (PlotKind::Scatter, red, 1.0, "Median"),
        Role::WhiskerCap => (PlotKind::Line, Color::BLACK, 1.0, "Whisker end"),
        Role::MeanCap => (PlotKind::Line, blue, 2.5, "Mean interval end"),
        Role::MedianCap => (PlotKind::Line, red, 2.5, "Median interval end"),
    };
    plot.kind = kind;
    plot.label = Some(name.into());
    plot.line.color = color;
    plot.line.width_pt = width;
    plot.symbol.color = color;
    plot.symbol.shape = match role {
        Role::MeanMark => SymbolShape::Square,
        Role::MedianEstimate => SymbolShape::Diamond,
        _ => SymbolShape::Circle,
    };
    plot.symbol.size_pt = match role {
        Role::Outliers => 5.0,
        Role::MeanMark | Role::MeanEstimate | Role::MedianEstimate => 6.0,
        _ => plot.symbol.size_pt,
    };
    plot.auto_color = false;
    if let (Some(column), Role::MeanEstimate | Role::MedianEstimate) = (label, role) {
        let mut font = font.clone();
        font.color = Color::BLACK;
        plot.decor.labels = DataLabels {
            enable: true,
            form: LabelForm::Column { column },
            position: LabelPosition::Above,
            font,
            ..Default::default()
        };
    }
}

impl Project {
    /// The graph of one page: one layer per panel (three per row), the table in a last layer, and the layers of a
    /// column linked to the column's first panel of the same variable, so that they share its X scale.
    pub(super) fn arrangement_graph(&mut self, ids: &[ColumnId], page: &Page) -> WindowId {
        let rows = page.rows.len();
        let table_layer = 3 * rows;
        // The row whose X scale each row follows: see below. The last row of each variable names its X axis and shows
        // the X tick labels; the rows above it do not.
        let last_of_var: Vec<bool> =
            (0..rows).map(|b| b + 1 == rows || page.rows[b + 1].var != page.rows[b].var).collect();
        // The top of each row's band: a row starts a band after the last one, and after the last row of a variable
        // it starts a little lower, for the X tick labels and X title.
        let mut tops = vec![TOP_IN];
        for b in 1..rows {
            let gap = if last_of_var[b - 1] { TICKS_IN } else { 0.0 };
            tops.push(tops[b - 1] + BAND_IN + gap);
        }
        // The table starts below the last panel's tick labels and X title (about 0.75 in under its frame).
        let table_top = tops[rows - 1] + LABEL_IN + FRAME_IN + 0.8;
        // The row whose X scale each row follows: the first row of the same variable (rows of one variable share
        // the units of their X axis; rows of different variables do not, even when their names are the same).
        let root_row: Vec<usize> =
            (0..rows).map(|b| page.rows.iter().position(|r| r.var == page.rows[b].var).unwrap_or(b)).collect();
        let table_h = page.table.len() as f64 * ROW_IN + 0.05;
        let height = table_top + table_h + 0.4;
        let (w, h) = (PAGE_W_IN, height);
        let small = |size: f64| Font::new("Arial", size);
        let graph = self.add_graph(crate::template::Template::Scatter);
        if let Some(gr) = self.graph_mut(graph) {
            gr.long_name = page.name.clone();
            gr.page = crate::graph::Page::inches(w, h);
            let base = gr.layers[0].clone();
            gr.layers = (0..table_layer + 1).map(|_| base.clone()).collect();
            for (k, layer) in gr.layers.iter_mut().enumerate() {
                layer.legend.visible = false;
                if k == table_layer {
                    layer.frame = Frame { left: 1.0 / w, top: table_top / h, width: 9.8 / w, height: table_h / h };
                    layer.x_axis.side = AxisSide::Hidden;
                    layer.y_axis.side = AxisSide::Hidden;
                    continue;
                }
                let (band, col) = (k / 3, k % 3);
                let (left, width) = COLUMNS_IN[col];
                let top = tops[band] + LABEL_IN;
                layer.frame = Frame { left: left / w, top: top / h, width: width / w, height: FRAME_IN / h };
                if root_row[band] != band {
                    // Units "Page": the panel keeps its own place on the page and only its X scale follows the
                    // first panel of its variable in the column (the default, "% of Linked Layer", would put it
                    // inside that panel). Panels of different variables have their own X scales.
                    let parent = 3 * root_row[band] + col;
                    layer.link = Some(LayerLink { parent, x: ScaleLink::Straight, y: ScaleLink::None });
                    layer.link_options.units = LinkUnit::Page;
                }
                for a in [&mut layer.x_axis, &mut layer.y_axis] {
                    a.title_font = small(9.0);
                    a.tick_font = small(8.0);
                }
                // The X title and its tick labels only under the last row of a variable. An empty title (not none,
                // which would show the column's name); the title is shortened to the column's width.
                layer.x_axis.show_tick_labels = last_of_var[band];
                layer.x_axis.title =
                    Some(if last_of_var[band] { fit(&page.rows[band].x_title, width, 9.0) } else { String::new() });
                match col {
                    0 => {
                        layer.y_axis.title = Some("Count".into());
                        layer.y_axis.min = Some(0.0);
                    }
                    1 | 2 => {
                        layer.y_axis.min = Some(0.0);
                        layer.y_axis.max = Some(if col == 1 { 2.0 } else { 3.0 });
                        layer.y_axis.show_tick_labels = false;
                        layer.y_axis.title = None;
                        layer.y_axis.show_title = false;
                        layer.y_axis.major_step = Some(1.0);
                        layer.y_axis.minor_ticks = 0;
                    }
                    _ => {}
                }
            }
            let bold = {
                let mut f = small(10.0);
                f.bold = true;
                f
            };
            // Each row's label above each of its three panels, shortened to the panel's width.
            for (band, row) in page.rows.iter().enumerate() {
                for col in 0..3 {
                    let text = fit(&row.label, COLUMNS_IN[col].1, 10.0);
                    gr.layers[3 * band + col].labels.push(TextLabel::new(
                        text,
                        0.0,
                        -(LABEL_IN - 0.05) / FRAME_IN,
                        bold.clone(),
                    ));
                }
            }
            // The column headings and, under the last one, the legend of the mean and the median (Origin's
            // "Distribution", "Detect Outliers" and "95% CI" above the first row).
            let heading = {
                let mut f = small(9.0);
                f.bold = true;
                f
            };
            let headings = ["Distribution", "Detect Outliers", &format!("{}% CI", page.level_pct)];
            for (col, text) in headings.iter().enumerate() {
                gr.layers[col].labels.push(TextLabel::new(*text, 0.0, at_page(0.7), heading.clone()));
            }
            let legend = |text: &str, color| {
                let mut f = small(8.0);
                f.color = color;
                TextLabel::new(text, 0.0, at_page(0.9), f)
            };
            gr.layers[2].labels.push(legend("Mean", super::BLUE));
            let mut median = legend("Median", super::RED);
            median.x = 0.5;
            gr.layers[2].labels.push(median);
            let mut title = TextLabel::new(fit(&page.title, 9.8, 14.0), 0.0, at_page(0.35), bold.clone());
            title.font.size_pt = 14.0;
            gr.layers[0].labels.push(title);
            let table_font = small(8.0);
            gr.layers[table_layer].labels.push(TextLabel::table(&page.table, 0.0, 0.0, table_font));
        }
        for (band, row) in page.rows.iter().enumerate() {
            for p in &row.band.plots {
                let layer = 3 * band + p.role.column();
                let label_col = p.label.map(|l| ids[l]);
                self.add_plot_xy(graph, layer, Some(ids[p.x]), ids[p.y], None)
                    .expect("the graph and the new columns exist");
                if let Some(gr) = self.graph_mut(graph)
                    && let Some(plot) = gr.layers[layer].plots.last_mut()
                {
                    style(plot, p.role, label_col, &small(9.0));
                }
            }
        }
        graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Printed cells: readable at any size, no zeros that add nothing, exponent form for very small and very large
    /// numbers and for a P-value below 0.001.
    #[test]
    fn cells_are_readable_at_any_size() {
        let cases: [(&str, f64, &str); 14] = [
            ("N", 226.0, "226"),
            ("Mean", 1339.6592, "1339.6592"),
            ("Median", 1270.5, "1270.5"),
            ("Min", 746.0, "746"),
            ("SD", 3e-6, "3E-6"),
            ("SD", 0.00012345, "0.0001"),
            ("SD", 1.5e-5, "1.5E-5"),
            ("Mean", 1e7, "1E7"),
            ("Mean", 12345678.0, "1.23457E7"),
            ("AD", 1.45853, "1.45853"),
            ("AD", 1.3753, "1.3753"),
            ("P", 0.00143, "0.00143"),
            ("P", 8.68148e-4, "8.68148E-4"),
            ("P", 1.085e-16, "1.085E-16"),
        ];
        for (role, v, want) in cases {
            assert_eq!(cell(role, v), want, "{role} of {v}");
        }
        assert_eq!(cell("SD", f64::NAN), "");
        assert_eq!(cell("SD", 0.0), "0");
    }

    /// A text shortened to its width keeps its start and ends with "...", and a short one stays as it is.
    #[test]
    fn long_texts_are_shortened_to_their_width() {
        assert_eq!(fit("Height Lot=a", 3.0, 10.0), "Height Lot=a");
        let long = "Northern plant line number one (night shift) Height";
        let short = fit(long, 2.0, 10.0);
        assert!(short.ends_with("..."), "{short}");
        assert!(short.starts_with("Northern plant"), "{short}");
        assert!(short.chars().count() as f64 * 10.0 * CHAR_EM / 72.0 <= 2.0 + 1e-9, "{short}");
    }
}

//! The arrangements of Graphical Summary other than Separate Graphs: Per Variable, Per Group and All in One
//! (Origin's "Graph Arrangement"). Each variable-group is a subset. A graph (a page) has one panel row per subset:
//! the histogram with the normal curve, a horizontal box chart with outliers and the mean mark, and the intervals of
//! the mean (blue) and the median (red). Within a column the panels of one variable are linked: they share the X
//! scale of the column's first panel. Under the panels is the table with Origin's columns and order. A graph holds
//! at most [`MAX_ROWS`] rows; more rows continue on further graphs. The arrangements are described in
//! `docs/spec/statistics.md`, section 22.

use super::labels::{Name, fit, fit_with_unit, literal, shortened, text_em};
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
/// The width of the table, and the most its first column takes of it (its other columns are as wide as their numbers).
const TABLE_IN: f64 = 9.8;
const TABLE_LABEL_IN: f64 = 2.6;
/// The size of the page title in points.
const TITLE_PT: f64 = 14.0;
/// The size of the X tick labels of the panels, for their room.
const TICK_PT: f64 = 8.0;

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
    /// "Weight Luxury=N" (or "Weight Luxury=N, Sex=M"): the variable and its group.
    fn name(&self) -> Name {
        Name { var: self.var_label.clone(), ..self.band() }
    }

    /// "Luxury=N": the group alone. Empty without groups.
    fn band(&self) -> Name {
        Name { var: String::new(), group_names: self.group_names.clone(), values: self.group_values.clone() }
    }

    /// "Weight": the variable alone.
    fn variable(&self) -> Name {
        Name { var: self.var_label.clone(), ..Name::default() }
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

/// One panel row of a graph: its label as it fits above each of the three panels, the variable's name and units (the X
/// title of its columns), the variable it belongs to (rows of one variable share an X scale) and its plots.
#[derive(Clone, Debug)]
pub(in crate::analysis) struct PanelRow {
    pub labels: [String; 3],
    pub x_name: String,
    pub x_units: String,
    pub var: usize,
    /// No plots for a subset without panels (a constant group): its place stays empty but for the label.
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
    /// The font size of the table, in points.
    pub table_pt: f64,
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
/// (the A-Squared and the P-value with five) and below 0.1 with six significant digits ("0.000315233"), in exponent
/// form below 0.0001 and from 1E10 up. From 10 million up ten significant digits, so that a small spread about a large
/// mean still shows. A P-value has five decimals as the page prints it ("0.00143") and the
/// exponent form below 0.001 ("8.68148E-4"). No zeros that add nothing ("746", "1270.5"). Empty for a missing number.
fn cell(role: &str, v: f64) -> String {
    if v.is_nan() {
        return String::new();
    }
    if role == "N" {
        return format!("{v:.0}");
    }
    let a = v.abs();
    let exponent_form = (a != 0.0 && (a < 1e-4 || a >= 1e10)) || (role == "P" && a < 1e-3);
    if exponent_form {
        return trim_zeros(&format!("{v:.5E}"));
    }
    let decimals = match role {
        "P" => 5,
        // The first digit stands at the decimal -log10(a) rounded up; five more follow it.
        _ if a != 0.0 && a < 0.1 => (-a.log10()).ceil() as usize + 5,
        "AD" => 5,
        _ if a >= 1e7 => 9 - a.log10() as usize,
        _ => 4,
    };
    trim_zeros(&format!("{v:.decimals$}"))
}

/// The cells of one table row: the row label and the twelve numbers.
fn table_row(label: String, row: &[f64; 12]) -> Vec<String> {
    let names = ["N", "Mean", "Mean UCI", "Mean LCI", "SD", "SD UCI", "SD LCI", "Min", "Median", "Max", "AD", "P"];
    std::iter::once(label).chain(row.iter().zip(names).map(|(v, n)| cell(n, *v))).collect()
}

/// The table's font size in points and the width of its first column in inches: `cells` are its rows and `names` the
/// uncut texts of the first column. The table stays in its width: long numbers leave the names less room, and when it
/// is short the type is smaller.
fn table_size(cells: &[Vec<String>], names: &[Name]) -> (f64, f64) {
    const SIZES: [f64; 5] = [8.0, 7.5, 7.0, 6.5, 6.0];
    // As the plot crate draws a table: a column is at least 2.5 em wide, with 0.4 em on each side.
    const PAD_EM: f64 = 0.8;
    let numbers_em: f64 =
        (1..ROW_HEADERS.len() + 1).map(|c| cells.iter().map(|r| text_em(&r[c])).fold(2.5, f64::max) + PAD_EM).sum();
    let longest_em = names.iter().map(|n| text_em(&n.full())).fold(0.0, f64::max);
    let room = |pt: f64| (TABLE_IN - (numbers_em + PAD_EM) * pt / 72.0).min(TABLE_LABEL_IN);
    let pt = SIZES.into_iter().find(|pt| room(*pt) >= (longest_em * pt / 72.0).min(1.6));
    let pt = pt.unwrap_or(SIZES[SIZES.len() - 1]);
    (pt, room(pt))
}

/// The table's header row, with the interval headers named by level as Origin names them.
fn table_header(first: &str, level_pct: &str) -> Vec<String> {
    let ci = |name: &str| format!("{level_pct}% {name}");
    vec![
        first.to_string(),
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

/// One row of a graph before it is cut into graphs: the subset, and its name above the panels and in the table.
struct Entry {
    label: Name,
    table_label: Name,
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
    // Each graph's name, the subsets it shows, and the name of the table's first column.
    let mut graphs: Vec<(Name, Vec<usize>, String)> = Vec::new();
    let all = 0..subsets.len();
    match arrangement {
        GraphArrangement::PerVariable => {
            let mut vars: Vec<usize> = subsets.iter().map(|s| s.var).collect();
            vars.dedup();
            for v in vars {
                let members: Vec<usize> = all.clone().filter(|i| subsets[*i].var == v).collect();
                let s = &subsets[members[0]];
                let first = if s.group_names.is_empty() { "Variable".into() } else { s.group_names.join(", ") };
                graphs.push((s.variable(), members, first));
            }
        }
        GraphArrangement::PerGroup => {
            let mut keys: Vec<&Vec<String>> = Vec::new();
            for s in subsets {
                if !keys.contains(&&s.group_values) {
                    keys.push(&s.group_values);
                }
            }
            for key in keys {
                let members: Vec<usize> = all.clone().filter(|i| subsets[*i].group_values == *key).collect();
                graphs.push((subsets[members[0]].band(), members, "Variable".into()));
            }
        }
        GraphArrangement::AllInOne if !subsets.is_empty() => {
            graphs.push((Name::default(), all.collect(), "Subset".into()));
        }
        GraphArrangement::AllInOne | GraphArrangement::SeparateGraphs => {}
    }
    // Room for "Summary of " before the name and " (12)" after it.
    let names: Vec<Name> = graphs.iter().map(|g| g.0.clone()).collect();
    let titles = shortened(&names, 9.8 - text_em("Summary of  (12)") * TITLE_PT / 72.0, TITLE_PT);
    let mut out = Vec::new();
    for ((name, members, first), title) in graphs.into_iter().zip(titles) {
        let entries: Vec<Entry> = members
            .iter()
            .map(|&subset| {
                let s = &subsets[subset];
                let (label, table_label) = match arrangement {
                    GraphArrangement::PerVariable if !s.group_values.is_empty() => {
                        (s.band(), Name { group_names: Vec::new(), ..s.band() })
                    }
                    GraphArrangement::AllInOne => (s.name(), s.name()),
                    _ => (s.variable(), s.variable()),
                };
                Entry { label, table_label, subset }
            })
            .collect();
        let (name, title) = match arrangement {
            GraphArrangement::AllInOne => ("Graphical Summary".into(), "Summary of all variables and groups".into()),
            _ if name.full().is_empty() => ("Summary".into(), "Summary of Summary".into()),
            _ => (name.full(), format!("Summary of {title}")),
        };
        out.extend(paged(&name, &title, &first, level_pct, &entries, subsets, panels, notes));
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
    let graphs = entries.len().div_ceil(MAX_ROWS);
    if graphs > 1 {
        notes.push(format!(
            "{base}: its {} rows are drawn on {graphs} graphs of at most {MAX_ROWS} rows each; each graph's table has its own rows.",
            entries.len(),
        ));
    }
    // The names are shortened together, so that no two rows look the same, on whichever graph they are.
    let names: Vec<Name> = entries.iter().map(|e| e.label.clone()).collect();
    let labels = COLUMNS_IN.map(|(_, width)| shortened(&names, width, 10.0));
    let names: Vec<Name> = entries.iter().map(|e| e.table_label.clone()).collect();
    let mut table = vec![table_header(first, level_pct)];
    table.extend(entries.iter().map(|e| table_row(String::new(), &subsets[e.subset].row)));
    let (table_pt, width) = table_size(&table, &names);
    table[0][0] = literal(&fit(first, width, table_pt));
    for (row, name) in table[1..].iter_mut().zip(shortened(&names, width, table_pt)) {
        row[0] = literal(&name);
    }
    let rows: Vec<PanelRow> = entries
        .iter()
        .enumerate()
        .map(|(k, e)| PanelRow {
            labels: std::array::from_fn(|col| labels[col][k].clone()),
            x_name: subsets[e.subset].var_label.clone(),
            x_units: subsets[e.subset].units.clone(),
            var: subsets[e.subset].var,
            band: Band { plots: panels[e.subset].clone().unwrap_or_default() },
        })
        .collect();
    rows.chunks(MAX_ROWS)
        .zip(table[1..].chunks(MAX_ROWS))
        .enumerate()
        .map(|(k, (rows, cells))| {
            let suffix = if k == 0 { String::new() } else { format!(" ({})", k + 1) };
            Page {
                name: format!("{base}{suffix}"),
                title: format!("{title}{suffix}"),
                level_pct: level_pct.to_string(),
                rows: rows.to_vec(),
                table: table[..1].iter().chain(cells).cloned().collect(),
                table_pt,
            }
        })
        .collect()
}

/// The place of a text on the page, `y_in` inches from its top, in the coordinates of the panels of a row whose band
/// starts at `band_top` inches: fractions of the frame height from the frame's top edge.
fn at_page(y_in: f64, band_top: f64) -> f64 {
    (y_in - (band_top + LABEL_IN)) / FRAME_IN
}

/// The most X tick labels under a box chart and under an interval plot, and under the histogram no most: the room of
/// the labels limits them (a label like "1.2x10^-6" is about 0.45 in wide).
const TICK_LABELS: [(usize, f64); 3] = [(0, f64::INFINITY), (1, 6.0), (2, 4.0)];

/// The width in inches of the widest X tick label that `linear_labels` writes for the numbers from `lo` to `hi` with
/// the step `step`, at `pt` points: a mantissa with an exponent from 1e6 up (or for steps below 1e-4) with as many digits
/// as tell the steps apart, else the integer digits and the decimals of the step.
fn label_width_in(lo: f64, hi: f64, step: f64, pt: f64) -> f64 {
    let m = lo.abs().max(hi.abs());
    let sign = if lo < 0.0 { "-" } else { "" };
    let exp_m = if m > 0.0 { m.log10().floor() as i32 } else { 0 };
    let exp_s = step.log10().floor() as i32;
    let text = if m >= 1e6 || step < 1e-4 {
        let digits = (exp_m - exp_s + 1).clamp(1, 10) as usize;
        let mantissa = if digits > 1 { format!("8.{}", "8".repeat(digits - 1)) } else { "8".to_string() };
        let exponent = if exp_m < 0 { format!("-{}", -exp_m) } else { exp_m.to_string() };
        format!("{sign}{mantissa}x10{exponent}")
    } else {
        let decimals = (-exp_s).max(0) as usize;
        let int_digits = (exp_m + 1).max(1) as usize;
        let decimal = if decimals > 0 { format!(".{}", "8".repeat(decimals)) } else { String::new() };
        format!("{sign}{}{decimal}", "8".repeat(int_digits))
    };
    text_em(&text) * pt / 72.0
}

/// An X tick step for numbers from `lo` to `hi` in a panel `width_in` inches wide at `pt` points: the step of
/// `tick_step` for `most` labels (none: the axis' own), and a larger one only where the labels of that step would run
/// into each other, with less than 1.15 label widths each.
pub(super) fn room_step(lo: f64, hi: f64, most: f64, width_in: f64, pt: f64, margin_pct: f64) -> Option<f64> {
    if !(lo.is_finite() && hi.is_finite()) {
        return None;
    }
    let (_, _, own) = crate::autorange::linear_range_edges(lo, hi, margin_pct, true, true);
    let label = label_width_in(lo, hi, own, pt);
    let room = (width_in / (1.15 * label)).max(1.0);
    let mut step = tick_step(lo, hi, most, margin_pct).or_else(|| tick_step(lo, hi, room, margin_pct))?;
    // A step of its own draws the multiples of the step around the data, not the margined range, so it can put more
    // intervals under the panel than the margined range did: the step grows until its labels fit those intervals.
    let limit = 1e3 * lo.abs().max(hi.abs()).max(hi - lo);
    while step < limit && !fits(lo, hi, step, width_in, pt) {
        step = next_round(step);
    }
    Some(step)
}

/// Whether the labels of the step `step`, at the multiples of it around `lo` to `hi` (as the plot draws them), fit a
/// panel `width_in` inches wide: each interval at least 1.15 label widths, unless one interval is left. The count of
/// labels is not limited here: `tick_step` has done that on the margined range.
fn fits(lo: f64, hi: f64, step: f64, width_in: f64, pt: f64) -> bool {
    let intervals = (hi / step - 1e-9).ceil() - (lo / step + 1e-9).floor();
    intervals <= 1.0 || width_in / intervals >= 1.15 * label_width_in(lo, hi, step, pt)
}

/// The next step of the 1, 2, 5 series (and 10 times the last one).
fn next_round(step: f64) -> f64 {
    let power = 10f64.powf(step.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * power).find(|s| *s > step * (1.0 + 1e-9)).unwrap_or(2.0 * step)
}

/// An X tick step for the panels of one variable, whose numbers reach from `lo` to `hi`, when the axis' own step makes
/// more than `most` labels: the least round one that does not.
fn tick_step(lo: f64, hi: f64, most: f64, margin_pct: f64) -> Option<f64> {
    let (min, max, step) = crate::autorange::linear_range_edges(lo, hi, margin_pct, true, true);
    let least = (max - min) / most;
    if !(least.is_finite() && step < least) {
        return None;
    }
    let power = 10f64.powf(least.log10().floor());
    [1.0, 2.0, 5.0, 10.0].into_iter().map(|m| m * power).find(|s| *s >= least)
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
        // The rows with panels: a constant group has none, and nothing but its label is drawn in its place.
        let drawn: Vec<bool> = page.rows.iter().map(|r| !r.band.plots.is_empty()).collect();
        // The last row with panels of each variable names its X axis and shows the X tick labels; the rows above it
        // do not.
        let last_of_var: Vec<bool> = (0..rows)
            .map(|b| drawn[b] && !(b + 1..rows).any(|k| drawn[k] && page.rows[k].var == page.rows[b].var))
            .collect();
        // The top of each row's band: a row starts a band after the last one, and after the last row of a variable
        // it starts a little lower, for the X tick labels and X title.
        let mut tops = vec![TOP_IN];
        for b in 1..rows {
            let gap = if last_of_var[b - 1] { TICKS_IN } else { 0.0 };
            tops.push(tops[b - 1] + BAND_IN + gap);
        }
        // The table starts below the last panel's tick labels and X title (about 0.75 in under its frame).
        let table_top = tops[rows - 1] + LABEL_IN + FRAME_IN + 0.8;
        // The row whose X scale each row follows: the first row with panels of the same variable (rows of one variable
        // share the units of their X axis; rows of different variables do not, even when their names are the same).
        let root_row: Vec<usize> = (0..rows)
            .map(|b| (0..b).find(|&k| drawn[b] && drawn[k] && page.rows[k].var == page.rows[b].var).unwrap_or(b))
            .collect();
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
                    layer.frame = Frame { left: 1.0 / w, top: table_top / h, width: TABLE_IN / w, height: table_h / h };
                    layer.x_axis.side = AxisSide::Hidden;
                    layer.y_axis.side = AxisSide::Hidden;
                    continue;
                }
                let (band, col) = (k / 3, k % 3);
                let (left, width) = COLUMNS_IN[col];
                let top = tops[band] + LABEL_IN;
                layer.frame = Frame { left: left / w, top: top / h, width: width / w, height: FRAME_IN / h };
                if !drawn[band] {
                    layer.x_axis.side = AxisSide::Hidden;
                    layer.y_axis.side = AxisSide::Hidden;
                    continue;
                }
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
                layer.x_axis.title = Some(if last_of_var[band] {
                    literal(&fit_with_unit(&page.rows[band].x_name, &page.rows[band].x_units, width, 9.0))
                } else {
                    String::new()
                });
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
            // Each row's label above each of its three panels.
            for (band, row) in page.rows.iter().enumerate() {
                for (col, text) in row.labels.iter().enumerate() {
                    gr.layers[3 * band + col].labels.push(TextLabel::new(
                        literal(text),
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
                gr.layers[col].labels.push(TextLabel::new(*text, 0.0, at_page(0.7, TOP_IN), heading.clone()));
            }
            // The legend has the marks of the two estimates before their names: it belongs to the first row with
            // panels, whose third panel has these plots (none is needed when no row has panels).
            if let Some(first) = drawn.iter().position(|d| *d) {
                let mark = |role| {
                    page.rows[first].band.plots.iter().filter(|p| p.role.column() == 2).position(|p| p.role == role)
                };
                for (role, text, x) in [(Role::MeanEstimate, "Mean", 0.0), (Role::MedianEstimate, "Median", 0.45)] {
                    let Some(k) = mark(role) else { continue };
                    let text = format!(r"\l({}) {text}", k + 1);
                    gr.layers[3 * first + 2].labels.push(TextLabel::new(
                        text,
                        x,
                        at_page(0.9, tops[first]),
                        small(8.0),
                    ));
                }
            }
            let mut title = TextLabel::new(literal(&page.title), 0.0, at_page(0.35, TOP_IN), bold.clone());
            title.font.size_pt = TITLE_PT;
            gr.layers[0].labels.push(title);
            let table_font = small(page.table_pt);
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
        // The X ticks of the panels of each column, whose labels must fit under them: one step for a variable.
        for b in (0..rows).filter(|b| drawn[*b] && root_row[*b] == *b) {
            let rows_of: Vec<usize> = (0..rows).filter(|k| root_row[*k] == b).collect();
            for (col, most) in TICK_LABELS {
                let width = COLUMNS_IN[col].1;
                let plots = rows_of.iter().flat_map(|k| &page.rows[*k].band.plots).filter(|p| p.role.column() == col);
                let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
                for v in plots.filter_map(|p| self.column(ids[p.x])?.numeric()).flatten() {
                    (lo, hi) = (lo.min(*v), hi.max(*v));
                }
                let Some(gr) = self.graph_mut(graph) else { continue };
                for k in &rows_of {
                    let axis = &mut gr.layers[3 * k + col].x_axis;
                    axis.major_step = room_step(lo, hi, most, width, TICK_PT, axis.rescale_margin_pct);
                }
            }
        }
        graph
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step of the count limit stays where its labels have room, also when it draws one interval more than the limit.
    #[test]
    fn a_tick_step_changes_only_where_its_labels_collide() {
        // Drawn as 0 to 50 and as 150 to 200: five short labels under an interval plot.
        assert_eq!(room_step(9.0, 41.0, 4.0, 2.0, 8.0, 8.0), Some(10.0));
        assert_eq!(room_step(157.0, 191.0, 4.0, 2.0, 8.0, 8.0), Some(10.0));
        // The axis' own step 0.5 has longer labels (1.2345675x10^6) than the step 1 of the count limit, which has room.
        assert_eq!(room_step(1_234_567.05, 1_234_568.95, 4.0, 2.0, 8.0, 8.0), Some(1.0));
        // Long labels: the step of the count limit, 5, draws three intervals of 0.67 in for labels 0.8 in wide.
        assert_eq!(tick_step(123_456_368.56, 123_456_375.99, 4.0, 8.0), Some(5.0));
        assert!(room_step(123_456_368.56, 123_456_375.99, 4.0, 2.0, 8.0, 8.0).unwrap() > 5.0);
    }

    /// Ordinary whole numbers from 0 to 300: every step is the one of the count limit alone.
    #[test]
    fn ordinary_numbers_keep_their_tick_step() {
        for (most, width) in [(6.0, 3.0), (4.0, 2.0)] {
            for (lo, span) in (0..200).flat_map(|lo| (5..100).map(move |span| (f64::from(lo), f64::from(span)))) {
                let hi = lo + span;
                assert_eq!(room_step(lo, hi, most, width, 8.0, 8.0), tick_step(lo, hi, most, 8.0), "{lo} to {hi}");
            }
        }
    }

    /// Printed cells: readable at any size, no zeros that add nothing, exponent form for very small and very large
    /// numbers and for a P-value below 0.001.
    #[test]
    fn cells_are_readable_at_any_size() {
        let cases: [(&str, f64, &str); 25] = [
            ("N", 226.0, "226"),
            ("Mean", 1339.6592, "1339.6592"),
            ("Median", 1270.5, "1270.5"),
            ("Min", 746.0, "746"),
            ("SD", 3e-6, "3E-6"),
            // Below 0.1 four decimals would leave too few digits: six significant digits instead.
            ("SD", 0.00012345, "0.00012345"),
            ("Mean", 3.15233e-4, "0.000315233"),
            ("Mean UCI", 3.182_456_7e-4, "0.000318246"),
            ("Min", -0.012_345_678, "-0.0123457"),
            ("AD", 0.098_765_432, "0.0987654"),
            ("Mean", 0.1, "0.1"),
            ("Mean", 0.123_456, "0.1235"),
            ("Mean", 0.001, "0.001"),
            ("SD", 1.5e-5, "1.5E-5"),
            ("Mean", 1e7, "10000000"),
            ("Mean", 12_345_678.901, "12345678.9"),
            // 38 about 123 million: the limits of the mean must differ from it.
            ("Mean", 123_456_789.26, "123456789.3"),
            ("Max", -9_999_999_999.0, "-9999999999"),
            ("Mean", 1e10, "1E10"),
            ("Mean", 12_345_678_901.0, "1.23457E10"),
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
}

//! The arrangements of Graphical Summary other than Separate Graphs: Per Variable, Per Group and All in One
//! (Origin's "Graph Arrangement"). Each variable-group is a subset. A graph (a page) has one panel row, a band,
//! per subset: the histogram with the normal curve, a horizontal box chart with outliers and the mean mark, and
//! the intervals of the mean (blue) and the median (red). Within a column the panels are linked: they share the X
//! scale of the column's first panel. Under the panels is the table with Origin's columns and order. The
//! arrangements are described in `docs/spec/statistics.md`, section 22.

use super::*;
use crate::graph::{
    AxisSide, DataLabels, Font, Frame, LabelForm, LabelPosition, LayerLink, LinkUnit, PlotKind, ScaleLink, SymbolShape,
    TextLabel,
};

/// The most panel rows one graph shows. More subsets are left out of the graph, with a note; the table
/// (on the result sheet) keeps every row.
pub(super) const MAX_BANDS: usize = 8;

// Page geometry in inches (Argos's layout, not Origin's): a title area, then one band per subset, then the table.
const PAGE_W_IN: f64 = 11.0;
const TOP_IN: f64 = 0.9;
const BAND_IN: f64 = 1.4;
const LABEL_IN: f64 = 0.3;
const FRAME_IN: f64 = 0.7;
const ROW_IN: f64 = 0.26;
/// Left edge and width of the histogram, box chart and interval plot columns.
const COLUMNS_IN: [(f64, f64); 3] = [(1.0, 3.8), (5.3, 3.0), (8.8, 2.0)];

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

/// What a plot of a panel shows. The first three are the histogram column, the next five the box chart, the
/// last four the interval plot.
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
}

impl Role {
    /// The panel column (0 histogram, 1 box chart, 2 intervals) the plot belongs to.
    fn column(self) -> usize {
        match self {
            Role::Bars | Role::Curve => 0,
            Role::BoxOutline | Role::BoxMedian | Role::Whisker | Role::Outliers | Role::MeanMark => 1,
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

/// The panel row of one subset, with the subset's place in the table.
#[derive(Clone, Debug)]
pub(in crate::analysis) struct Band {
    pub plots: Vec<Plot>,
}

/// One graph of an arrangement: its name, title, the panel rows and the table under them.
pub(in crate::analysis) struct Page {
    /// The graph's name in the project.
    pub name: String,
    /// The title printed above the panels.
    pub title: String,
    /// One panel row per band, and the text of its label and the X title of its column.
    pub rows: Vec<(String, String, Band)>,
    /// The table under the panels: the header row, then one row per band.
    pub table: Vec<Vec<String>>,
}

impl Page {
    /// Moves every column position by `by` (the columns are added to the result sheet after the report columns).
    pub(super) fn shift(&mut self, by: usize) {
        for (_, _, band) in &mut self.rows {
            for p in &mut band.plots {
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
    plots
}

/// The number as Origin's table prints it: N whole, the rest with four decimals, the P-value with five decimals or
/// in exponent form below 0.001 ("8.68148E-4"). Empty for a missing number.
fn cell(role: &str, v: f64) -> String {
    if v.is_nan() {
        return String::new();
    }
    match role {
        "N" => format!("{v:.0}"),
        "P" if v < 0.001 => format!("{v:.5E}"),
        "P" => format!("{v:.5}"),
        _ => format!("{v:.4}"),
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

/// The graphs of an arrangement, from the subsets (in table order) and the plots of each subset that has a panel
/// (`None` for the others). Notes say which subsets were left out of a graph.
pub(super) fn pages(
    arrangement: GraphArrangement,
    subsets: &[Subset],
    panels: &[Option<Vec<Plot>>],
    level_pct: &str,
    notes: &mut Vec<String>,
) -> Vec<Page> {
    let drawn = |i: &usize| panels[*i].is_some();
    let mut out = Vec::new();
    match arrangement {
        GraphArrangement::PerVariable => {
            let mut vars: Vec<usize> = subsets.iter().map(|s| s.var).collect();
            vars.dedup();
            for v in vars {
                let members: Vec<usize> = (0..subsets.len()).filter(|i| subsets[*i].var == v && drawn(i)).collect();
                if members.is_empty() {
                    continue;
                }
                let name = subsets[members[0]].var_label.clone();
                let first = if subsets[members[0]].group_names.is_empty() {
                    "Variable".to_string()
                } else {
                    subsets[members[0]].group_names.join(", ")
                };
                let shown = limit(members, &name, notes);
                let rows: Vec<(String, String, Band)> = shown
                    .iter()
                    .map(|i| {
                        let s = &subsets[*i];
                        let label = if s.group_values.is_empty() { s.var_label.clone() } else { s.band() };
                        let x_title = axis_title(s);
                        (label.clone(), x_title, Band { plots: panels[*i].clone().unwrap_or_default() })
                    })
                    .collect();
                let table = std::iter::once(table_header(&first, level_pct))
                    .chain(shown.iter().map(|i| {
                        let s = &subsets[*i];
                        let label =
                            if s.group_values.is_empty() { s.var_label.clone() } else { s.group_values.join(", ") };
                        table_row(label, &s.row)
                    }))
                    .collect();
                out.push(Page { name: name.clone(), title: format!("Summary of {name}"), rows, table });
            }
        }
        GraphArrangement::PerGroup => {
            let mut keys: Vec<Vec<String>> = Vec::new();
            for i in (0..subsets.len()).filter(drawn) {
                if !keys.contains(&subsets[i].group_values) {
                    keys.push(subsets[i].group_values.clone());
                }
            }
            for key in keys {
                let members: Vec<usize> =
                    (0..subsets.len()).filter(|i| drawn(i) && subsets[*i].group_values == key).collect();
                let band = subsets[members[0]].band();
                let name = if band.is_empty() { "Summary".to_string() } else { band.clone() };
                let shown = limit(members, &name, notes);
                let rows: Vec<(String, String, Band)> = shown
                    .iter()
                    .map(|i| {
                        let s = &subsets[*i];
                        (s.var_label.clone(), axis_title(s), Band { plots: panels[*i].clone().unwrap_or_default() })
                    })
                    .collect();
                let table = std::iter::once(table_header("Variable", level_pct))
                    .chain(shown.iter().map(|i| table_row(subsets[*i].var_label.clone(), &subsets[*i].row)))
                    .collect();
                out.push(Page { name: name.clone(), title: format!("Summary of {name}"), rows, table });
            }
        }
        GraphArrangement::AllInOne => {
            let members: Vec<usize> = (0..subsets.len()).filter(drawn).collect();
            if !members.is_empty() {
                let name = "Graphical Summary".to_string();
                let shown = limit(members, "All in One", notes);
                let rows: Vec<(String, String, Band)> = shown
                    .iter()
                    .map(|i| {
                        let s = &subsets[*i];
                        (s.subset_label(), axis_title(s), Band { plots: panels[*i].clone().unwrap_or_default() })
                    })
                    .collect();
                let table = std::iter::once(table_header("Subset", level_pct))
                    .chain(shown.iter().map(|i| table_row(subsets[*i].subset_label(), &subsets[*i].row)))
                    .collect();
                out.push(Page { name, title: "Summary of all variables and groups".into(), rows, table });
            }
        }
        GraphArrangement::SeparateGraphs => {}
    }
    out
}

/// The first [`MAX_BANDS`] members; the others are left out of the graph, and a note says so.
fn limit(members: Vec<usize>, what: &str, notes: &mut Vec<String>) -> Vec<usize> {
    if members.len() <= MAX_BANDS {
        return members;
    }
    notes.push(format!(
        "{what}: the graph shows {MAX_BANDS} of its {} rows; the others are in the table on the result sheet and are not drawn.",
        members.len()
    ));
    members[..MAX_BANDS].to_vec()
}

/// The X title of a subset's panels: the variable's name and units.
fn axis_title(s: &Subset) -> String {
    s.var_label.clone()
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
    /// The graph of one page: one layer per panel (three per band), the table in a last layer, and the layers of a
    /// column linked to the column's first panel, so that they share its X scale.
    pub(super) fn arrangement_graph(&mut self, ids: &[ColumnId], page: &Page) -> WindowId {
        let rows = page.rows.len();
        let table_layer = 3 * rows;
        // The table starts below the last panel's tick labels and X title (about 0.75 in under its frame).
        let table_top = TOP_IN + (rows.max(1) - 1) as f64 * BAND_IN + LABEL_IN + FRAME_IN + 0.8;
        // The row whose X scale each row follows: the first row of the same variable (rows of one variable share
        // the units of their X axis; rows of different variables do not).
        let root_row: Vec<usize> =
            (0..rows).map(|b| page.rows.iter().position(|r| r.1 == page.rows[b].1).unwrap_or(b)).collect();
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
                let top = TOP_IN + band as f64 * BAND_IN + LABEL_IN;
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
                // An empty title (not none, which would show the column's name): only the last row of a column names its X.
                layer.x_axis.title = Some(String::new());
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
            // Band labels above each panel row, the page title above the first, the table in its own layer.
            let font = {
                let mut f = small(10.0);
                f.bold = true;
                f
            };
            for (band, (label, x_title, _)) in page.rows.iter().enumerate() {
                let y = -(LABEL_IN - 0.05) / FRAME_IN;
                gr.layers[3 * band].labels.push(TextLabel::new(label.clone(), 0.0, y, font.clone()));
                if band + 1 == rows {
                    gr.layers[3 * band].x_axis.title = Some(x_title.clone());
                    gr.layers[3 * band + 1].x_axis.title = Some(x_title.clone());
                    gr.layers[3 * band + 2].x_axis.title = Some(format!("{x_title} (confidence intervals)"));
                }
            }
            let mut title =
                TextLabel::new(page.title.clone(), 0.0, -(TOP_IN + LABEL_IN - 0.4) / FRAME_IN, font.clone());
            title.font.size_pt = 14.0;
            gr.layers[0].labels.push(title);
            let table_font = small(8.0);
            let cells: Vec<Vec<String>> = page.table.clone();
            gr.layers[table_layer].labels.push(TextLabel::table(&cells, 0.0, 0.0, table_font));
        }
        for (band, (_, _, b)) in page.rows.iter().enumerate() {
            for p in &b.plots {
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

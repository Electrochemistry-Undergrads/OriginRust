//! The means plot of the ANOVAs (T840): a line and symbol graph of the group means with error bars, one X position per
//! level and one line per group of the other factors. Origin's dialogs offer it; the layout of the numbers is Argos's
//! own choice (Origin's help does not give it): X positions 1, 2, 3, ... with the level names as tick labels, error bars
//! of the numbers of each group itself. See `docs/spec/statistics.md`, section 2.6.

use super::anova_extras::MeansError;
use super::dist::{GraphPlot, Look, XyGraph};
use super::statistics::label_column;
use super::*;
use crate::graph::{PlotKind, ScaleKind, SpecialTick};

/// The most lines of one graph; a factor with more groups gets no graph, only a note.
pub(super) const MAX_LINES: usize = 30;

fn numeric(designation: Designation, long_name: &str, units: &str, comments: &str, values: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: long_name.to_string(),
        units: units.to_string(),
        comments: comments.to_string(),
        data: ColumnData::numeric(values),
    }
}

/// What a means plot is made of: the effect's name, its X axis, the lines (name and statistics of each X position)
/// and the error kinds, one graph for each. Nothing is added when `errors` is empty.
#[derive(Clone, Copy)]
pub(super) struct MeansPlot<'a> {
    pub effect: &'a str,
    pub x_name: &'a str,
    pub x_levels: &'a [String],
    pub lines: &'a [(String, Vec<calc::SampleStats>)],
    pub errors: &'a [MeansError],
    pub units: &'a str,
}

/// Appends the plot data and one graph for each error kind. Positions in `on_sheet` are those the graphs use, so the
/// data go last and no existing column moves. A factor with more than [`MAX_LINES`] lines gets a note and no graph.
pub(super) fn add(
    plot: &MeansPlot<'_>,
    on_sheet: &mut Vec<SheetColumn>,
    graphs: &mut Vec<XyGraph>,
    notes: &mut Vec<String>,
) {
    let MeansPlot { effect, x_name, x_levels, lines, errors, units } = *plot;
    if errors.is_empty() || x_levels.is_empty() || lines.is_empty() {
        return;
    }
    if lines.len() > MAX_LINES {
        notes.push(format!(
            "The means plot of {effect} has {} lines; a graph has at most {MAX_LINES}, so no graph is made.",
            lines.len()
        ));
        return;
    }
    let k = x_levels.len();
    let y_title = if units.is_empty() { "Mean".to_string() } else { format!("Mean ({units})") };
    let x_ticks: Vec<SpecialTick> = x_levels
        .iter()
        .enumerate()
        .map(|(i, name)| SpecialTick { value: (i + 1) as f64, label: name.clone() })
        .collect();
    for error in errors {
        let kind = match error {
            MeansError::Sd => "SD",
            MeansError::Se => "SE",
        };
        let title = format!("Means Plot ({kind} as Error): {effect}");
        on_sheet.push(label_column(&title, x_levels.to_vec()));
        let pos_col = on_sheet.len();
        on_sheet.push(numeric(Designation::X, "Position", "", "", (1..=k).map(|i| i as f64).collect()));
        let (mut plots, mut y_errors) = (Vec::new(), Vec::new());
        for (name, stats) in lines {
            let mean_col = on_sheet.len();
            on_sheet.push(numeric(Designation::Y, "Mean", units, name, stats.iter().map(|s| s.mean).collect()));
            let spread = stats
                .iter()
                .map(|s| match error {
                    MeansError::Sd => s.sd,
                    MeansError::Se => s.sem,
                })
                .collect();
            let err_col = on_sheet.len();
            on_sheet.push(numeric(Designation::YError, kind, units, "", spread));
            plots.push(GraphPlot {
                x: pos_col,
                y: mean_col,
                kind: PlotKind::LineSymbol,
                label: name.clone(),
                line_of: None,
            });
            y_errors.push((plots.len() - 1, err_col));
        }
        graphs.push(XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: x_name.to_string(),
            y_title: y_title.clone(),
            look: Look {
                x_range: Some((0.5, k as f64 + 0.5)),
                x_ticks: x_ticks.clone(),
                y_errors,
                no_legend: lines.len() == 1,
                title: Some(title),
                ..Default::default()
            },
        });
    }
}

/// Most pairs of one means comparison plot; a comparison with more gets a note and no graph.
pub(super) const MAX_PAIRS: usize = 100;

/// Pairs times the length of the longest label up to which the labels stay horizontal; more are turned by 90 degrees.
/// Argos's own choice (Origin's layout is not measured): a horizontal label needs about 8 pt per character, and the
/// slot of a pair about 35 pt in a graph of the usual width.
const HORIZONTAL_LABEL_CHARS: usize = 70;

/// Most pair labels shown; with more, every n-th label is shown and the others are left blank (their tick marks stay).
const MAX_SHOWN_LABELS: usize = 25;

/// The means comparison plot (T840): one point per pair at the difference of its means (later minus earlier), with the
/// confidence interval as error bar, and a line at zero. Significant pairs are red, the others black. The data go last
/// on the sheet; one graph for the comparison. Nothing is made for no pair; a method without intervals (the Holm ones)
/// gets a note only, and so does a comparison of more than [`MAX_PAIRS`] pairs.
#[allow(clippy::too_many_arguments)]
pub(super) fn add_comparison(
    effect: &str,
    method: &str,
    pairs: &[calc::Comparison],
    names: &[String],
    units: &str,
    on_sheet: &mut Vec<SheetColumn>,
    graphs: &mut Vec<XyGraph>,
    notes: &mut Vec<String>,
) {
    if pairs.is_empty() {
        return;
    }
    if pairs.iter().all(|c| c.lcl.is_nan()) {
        notes.push(format!("The means comparison plot needs confidence intervals; {method} gives none."));
        return;
    }
    if pairs.len() > MAX_PAIRS {
        notes.push(format!(
            "The means comparison plot of {effect} has {} pairs; a graph has at most {MAX_PAIRS}, so no graph is made.",
            pairs.len()
        ));
        return;
    }
    let k = pairs.len();
    let title = format!("Means Comparison Plot ({method}): {effect}");
    let labels: Vec<String> = pairs.iter().map(|c| format!("{} - {}", names[c.j], names[c.i])).collect();
    on_sheet.push(label_column(&title, labels.clone()));
    let longest = labels.iter().map(|l| l.chars().count()).max().unwrap_or(0);
    let tick_angle = (k * longest > HORIZONTAL_LABEL_CHARS).then_some(90.0);
    let step = k.div_ceil(MAX_SHOWN_LABELS).max(1);
    let x_ticks: Vec<SpecialTick> = labels
        .into_iter()
        .enumerate()
        .map(|(i, label)| SpecialTick {
            value: (i + 1) as f64,
            // A space, not an empty text: an empty label of a special tick stands for its number.
            label: if i % step == 0 { label } else { " ".to_string() },
        })
        .collect();
    let pos = on_sheet.len();
    on_sheet.push(numeric(Designation::X, "Position", "", "", (1..=k).map(|i| i as f64).collect()));
    let black = crate::Color::rgb(0, 0, 0);
    let red = crate::Color::rgb(255, 0, 0);
    let mut plots = Vec::new();
    let mut y_errors = Vec::new();
    let mut colors = Vec::new();
    for (significant, name, color) in [(false, "Not significant", black), (true, "Significant", red)] {
        if !pairs.iter().any(|c| c.significant == significant) {
            continue;
        }
        let y: Vec<f64> = pairs.iter().map(|c| if c.significant == significant { c.diff } else { f64::NAN }).collect();
        let half = pairs
            .iter()
            .map(|c| if c.significant == significant { c.ucl - c.diff } else { f64::NAN })
            .collect::<Vec<f64>>();
        let y_col = on_sheet.len();
        on_sheet.push(numeric(Designation::Y, name, units, "", y));
        let err_col = on_sheet.len();
        on_sheet.push(numeric(Designation::YError, "Half width", units, "", half));
        plots.push(GraphPlot { x: pos, y: y_col, kind: PlotKind::Scatter, label: name.to_string(), line_of: None });
        let index = plots.len() - 1;
        y_errors.push((index, err_col));
        colors.push((index, color));
    }
    let zero_pos = on_sheet.len();
    on_sheet.push(numeric(Designation::X, "Zero position", "", "", vec![0.5, k as f64 + 0.5]));
    let zero_y = on_sheet.len();
    on_sheet.push(numeric(Designation::Y, "Zero", units, "", vec![0.0, 0.0]));
    plots.push(GraphPlot { x: zero_pos, y: zero_y, kind: PlotKind::Line, label: "Zero".to_string(), line_of: None });
    let zero = plots.len() - 1;
    colors.push((zero, black));
    let y_title =
        if units.is_empty() { "Difference of Means".to_string() } else { format!("Difference of Means ({units})") };
    graphs.push(XyGraph {
        plots,
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: String::new(),
        y_title,
        look: Look {
            x_range: Some((0.5, k as f64 + 0.5)),
            x_ticks,
            y_errors,
            colors,
            dotted: vec![zero],
            x_tick_angle: tick_angle,
            title: Some(title),
            ..Default::default()
        },
    });
}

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

//! The automatic ranges of cumulative layers measured in Origin (graphing spec 13.15), against the range this
//! crate takes: `tests/data/origin_cumulative.json`.

use crate::data::{self, Dim};
use argos_core::graph::{Coords, PolarCoords, RadiusColumn, ScaleKind, Stack, StatPlot};
use argos_core::template::Template;
use argos_core::{ColumnData, Designation, Project, WindowId};
use serde_json::Value;

/// A cumulative line layer with the `[X, Y]` pairs of a case (`null` is a missing value).
fn layer_of(plots: &Value) -> (Project, WindowId) {
    let numbers = |cells: &Value| -> Vec<f64> {
        cells.as_array().unwrap().iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect()
    };
    let mut project = Project::new();
    let book = project.add_workbook("cumulative");
    let mut ys = Vec::new();
    for plot in plots.as_array().unwrap() {
        project.add_column(book, 0, Designation::X, ColumnData::numeric(numbers(&plot[0]))).unwrap();
        ys.push(project.add_column(book, 0, Designation::Y, ColumnData::numeric(numbers(&plot[1]))).unwrap());
        // A case with error bars names an X error and a Y error column, "-" where the plot has none.
        for (at, designation) in [(2, Designation::XError), (3, Designation::YError)] {
            if plot[at].is_array() {
                project.add_column(book, 0, designation, ColumnData::numeric(numbers(&plot[at]))).unwrap();
            }
        }
    }
    let graph = project.plot_columns(Template::Line, &ys).unwrap();
    project.graph_mut(graph).unwrap().layers[0].stack = Stack::Cumulative;
    (project, graph)
}

fn cases(key: &str) -> Vec<Value> {
    let text = include_str!("../tests/data/origin_cumulative.json");
    serde_json::from_str::<Value>(text).unwrap()[key].as_array().unwrap().clone()
}

/// The same number up to the rounding of the two ways to reach it (0.9 v - 1 for a constant).
fn same(ours: f64, origin: &Value) -> bool {
    origin.as_f64().is_none_or(|o| (ours - o).abs() <= 1e-12 * o.abs().max(1.0))
}

/// The tags of the cases of `all` whose ranges differ from Origin's, and what differs.
fn differing(all: &[Value]) -> (Vec<String>, Vec<String>) {
    let mut tags = Vec::new();
    let mut wrong = Vec::new();
    for case in all {
        let (project, graph) = layer_of(&case[1]);
        let layer = &project.graph(graph).unwrap().layers[0];
        let pds = data::collect(&project, layer).plots;
        let range = |dim| {
            let (lo, hi) = data::axis_range(pds.iter(), dim, layer.y_axis.scale).unwrap();
            // What the axis makes of data with one value (T689).
            match argos_core::autorange::constant_range(lo) {
                Some((from, to, _)) if lo == hi => (from, to),
                _ => (lo, hi),
            }
        };
        let (y, x) = (range(Dim::Y), range(Dim::X));
        let before = wrong.len();
        if !(same(y.0, &case[2]) && same(y.1, &case[3])) {
            wrong.push(format!("{} Y {y:?} Origin {} {}", case[0], case[2], case[3]));
        }
        if !(same(x.0, &case[4]) && same(x.1, &case[5])) {
            wrong.push(format!("{} X {x:?} Origin {} {}", case[0], case[4], case[5]));
        }
        if wrong.len() > before {
            tags.push(case[0].as_str().unwrap().to_owned());
        }
    }
    (tags, wrong)
}

#[test]
fn every_measured_cumulative_range_is_reproduced() {
    let all = cases("cases");
    let (tags, wrong) = differing(&all);
    // Known: in two or more plots that hold nothing but zeros, Origin pads X (10..40 gives 7..43, 11..12 gives
    // 10.75..12.25) although the margin is 0. Its Y, -1..1, is that of a constant axis.
    assert_eq!(tags, ["two7", "r5"], "of {} cases: {wrong:#?}", all.len());
}

#[test]
fn measured_cumulative_ranges_with_error_bars_are_reproduced() {
    let all = cases("error_bars");
    let (tags, wrong) = differing(&all);
    assert_eq!(tags, [""; 0], "of {} cases: {wrong:#?}", all.len());
}

#[test]
fn default_margin_ranges_of_cumulative_layers_are_origins() {
    let all = cases("default_margins");
    let mut wrong = Vec::new();
    for case in &all {
        let (project, graph) = layer_of(&case[1]);
        let layer = &project.graph(graph).unwrap().layers[0];
        let pds = data::collect(&project, layer).plots;
        let sources: Vec<&data::PlotData> = pds.iter().collect();
        for (dim, axis, at, step) in [(Dim::Y, &layer.y_axis, 2, 6), (Dim::X, &layer.x_axis, 4, 7)] {
            let r = crate::layout::resolve_dim(&project, axis, dim, &sources, (layer, 0.0), &[]);
            if !(same(r.min, &case[at]) && same(r.max, &case[at + 1]) && same(r.step, &case[step])) {
                wrong.push(format!("{} {dim:?} {}..{} by {}, Origin {case}", case[0], r.min, r.max, r.step));
            }
        }
    }
    // Known: Argos adds the margin to the union of the data. Origin's limits in these cases are those of a margin
    // added to each plot's own range before the union (graphing spec 13.15), and its step differs from Argos's;
    // the step rule is not found.
    let known: Vec<&str> = wrong.iter().map(|w| w.split(' ').next().unwrap()).collect();
    let cases_known = ["\"d5\"", "\"d5\"", "\"d6\"", "\"d7\"", "\"d8\"", "\"d9\""];
    assert_eq!(known, cases_known, "{wrong:#?}");
}

/// A cumulative graph from `template` of two columns over X = 1..4.
fn two_plots(template: Template) -> (Project, WindowId) {
    let mut project = Project::new();
    let book = project.add_workbook("cumulative");
    let mut add = |d, v: [f64; 4]| project.add_column(book, 0, d, ColumnData::numeric(v.to_vec())).unwrap();
    add(Designation::X, [1.0, 2.0, 3.0, 4.0]);
    let ys = [add(Designation::Y, [1.0, 2.0, 3.0, 4.0]), add(Designation::Y, [2.0; 4])];
    let graph = project.plot_columns(template, &ys).unwrap();
    project.graph_mut(graph).unwrap().layers[0].stack = Stack::Cumulative;
    (project, graph)
}

/// Other coordinates and statistics replace the values of a plot, so its column's values before stacking do not
/// belong beside them: a radar polygon has one point more than its column, a cumulative histogram a point per bin.
#[test]
fn plots_with_replaced_values_keep_no_values_from_before_stacking() {
    let mut graphs = vec![two_plots(Template::Radar)];
    for radius in [RadiusColumn::X, RadiusColumn::Y] {
        let (mut project, graph) = two_plots(Template::Line);
        let coords = Coords::Polar(PolarCoords { radius, ..PolarCoords::default() });
        project.graph_mut(graph).unwrap().layers[0].coords = coords;
        graphs.push((project, graph));
    }
    for coords in [Coords::Smith(Default::default()), Coords::Ternary(Default::default())] {
        let (mut project, graph) = two_plots(Template::Line);
        project.graph_mut(graph).unwrap().layers[0].coords = coords;
        graphs.push((project, graph));
    }
    let (mut project, graph) = two_plots(Template::Line);
    for plot in &mut project.graph_mut(graph).unwrap().layers[0].plots {
        plot.stat = Some(StatPlot::HistogramCumulative);
        // More bins than the column has rows.
        plot.hist.bin_size = Some(0.25);
    }
    graphs.push((project, graph));
    for (project, graph) in graphs {
        let layer = &project.graph(graph).unwrap().layers[0];
        let pds = data::collect(&project, layer).plots;
        assert_eq!(pds.len(), 2, "{:?}", layer.coords);
        assert!(pds.iter().all(|pd| pd.stacked_raw.is_none()), "{:?}", layer.coords);
        for dim in [Dim::X, Dim::Y] {
            data::axis_range(pds.iter(), dim, ScaleKind::Linear);
        }
        crate::render_svg(&project, graph).unwrap();
    }
}

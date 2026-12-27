//! The graphs of the gage studies (T795) as they are drawn: the legend stands clear of every point, line and bar.

use argos_core::analysis::{GageKind, GageSpec, Request, RowRange, Tool};
use argos_core::graph::PlotKind;
use argos_core::{ColumnData, Designation, Project};
use argos_plot::scene::ObjectKind;

/// Runs a study on these columns and checks every graph of it: no symbol, line or bar of a plot is under the legend.
fn legends_are_clear(columns: Vec<ColumnData>, spec: GageSpec, graphs: usize, what: &str) {
    let mut p = Project::new();
    let book = p.add_workbook("gage");
    let columns = columns.into_iter().map(|c| p.add_column(book, 0, Designation::Y, c).unwrap()).collect();
    let r = p.analyze(&Request { columns, rows: RowRange::All, tool: Tool::Gage(spec) }).unwrap();
    let ids: Vec<_> = r.new_graph.into_iter().chain(r.more_graphs).collect();
    assert_eq!(ids.len(), graphs, "{what}");
    for (n, g) in ids.into_iter().enumerate() {
        let what = format!("{what}, graph {}", n + 1);
        let scene = argos_plot::graph_scene(&p, g).unwrap();
        let legend = scene.layers[0].objects.iter().find(|o| o.kind == ObjectKind::Legend).expect("a legend").bounds;
        let geometry = &argos_plot::layout_geometry(&p, g).unwrap()[0];
        let frame = geometry.frame;
        assert!(legend.x + legend.w <= frame.x + frame.w, "{what}: the legend is wider than the frame");
        assert!(legend.y + legend.h < frame.y + 0.8 * frame.h, "{what}: the data have too little room");
        let layer = &p.graph(g).unwrap().layers[0];
        for plot in &layer.plots {
            let numbers = |c| p.column(c).unwrap().numeric().unwrap().to_vec();
            let (x, y) = (numbers(plot.x.unwrap()), numbers(plot.y));
            // Half a symbol; the bars of a group stand beside its tick.
            let up =
                if plot.kind.has_line() || plot.kind == PlotKind::Scatter { plot.symbol.size_pt / 2.0 } else { 0.0 };
            let side = if plot.kind == PlotKind::Column { frame.w / 8.0 } else { up };
            for (x, y) in x.into_iter().zip(y).filter(|(x, y)| x.is_finite() && y.is_finite()) {
                let (px, py) = geometry.data_to_page(x, y);
                let label = plot.label.as_deref().unwrap_or("");
                assert!(py >= frame.y && py <= frame.y + frame.h + 0.01, "{what}: {label} {y} is outside the frame");
                let beside = px - side > legend.x + legend.w;
                assert!(beside || py - up > legend.y + legend.h, "{what}: the legend covers {label} at {x}, {y}");
            }
        }
    }
}

/// `value(part, operator, trial)` of a crossed study.
fn study(parts: usize, operators: &[String], value: impl Fn(usize, usize, usize) -> f64) -> Vec<ColumnData> {
    let (mut part, mut operator, mut y) = (Vec::new(), Vec::new(), Vec::new());
    for i in 0..parts {
        for (j, name) in operators.iter().enumerate() {
            for k in 0..2 {
                part.push((i + 1) as f64);
                operator.push(name.clone());
                y.push(value(i, j, k));
            }
        }
    }
    vec![ColumnData::numeric(part), ColumnData::text(operator), ColumnData::numeric(y)]
}

#[test]
fn no_legend_of_a_gage_study_covers_a_point() {
    let names = |n: usize| (1..=n).map(|j| format!("Operator {j}")).collect::<Vec<_>>();
    let noise = |i: usize, j: usize, k: usize| 0.1 * ((i * 7 + j * 3 + k * 5) % 11) as f64;
    let tolerance = GageSpec { tolerance: Some(4.0), ..GageSpec::default() };
    let rising = |i: usize, j: usize, k: usize| 20.0 + 0.5 * i as f64 + noise(i, j, k);
    legends_are_clear(study(30, &names(3), rising), tolerance.clone(), 4, "rising");
    let falling = |i: usize, j: usize, k: usize| 1e-6 * (20.0 - 0.5 * i as f64 + noise(i, j, k));
    legends_are_clear(study(6, &names(2), falling), GageSpec::default(), 4, "falling and small");
    legends_are_clear(study(5, &names(9), |i, j, k| -1e6 + noise(i, j, k)), tolerance.clone(), 4, "nine operators");
    // Nearly all of the variation is the gage: its bars are the highest and stand under the legend.
    let gage = |_: usize, j: usize, k: usize| 5.0 + j as f64 + 0.3 * k as f64;
    legends_are_clear(study(4, &names(3), gage), tolerance, 4, "all gage");

    let run = |f: fn(usize) -> f64| vec![ColumnData::numeric((0..40).map(f).collect())];
    let type1 = |tolerance| GageSpec { kind: GageKind::Type1, reference: 5.0, tolerance, ..GageSpec::default() };
    legends_are_clear(run(|k| 5.2 - 0.01 * k as f64), type1(Some(0.2)), 1, "Type 1, high at the start");
    legends_are_clear(run(|k| 5.0 + 1e-3 * (k % 5) as f64), type1(Some(40.0)), 1, "Type 1, a wide tolerance");
    legends_are_clear(run(|k| 9.0 + 0.1 * (k % 5) as f64), type1(None), 1, "Type 1, far above the reference");

    let spec = GageSpec { kind: GageKind::Linearity, ..GageSpec::default() };
    let linear = |slope: f64, start: f64| {
        let part: Vec<f64> = (0..24).map(|k| (k / 4 + 1) as f64).collect();
        let reference: Vec<f64> = part.iter().map(|p| p * p).collect();
        let y = reference.iter().enumerate().map(|(k, r)| r + start + slope * r + 0.01 * (k % 4) as f64).collect();
        vec![ColumnData::numeric(part), ColumnData::numeric(reference.clone()), ColumnData::numeric(y)]
    };
    legends_are_clear(linear(-0.01, 0.2), spec.clone(), 1, "a falling bias");
    legends_are_clear(linear(0.02, -3.0), spec, 1, "a bias below zero");
}

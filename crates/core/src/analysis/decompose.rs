//! Statistics > Time Series Analysis > Seasonal Decomposition as a tool of `Project::analyze` (T370; Origin 2024b's
//! Time Series Analysis app, not in Origin 2016). The numerics are in `argos_calc::timeseries` (T776, Origin's method),
//! `argos_calc::decompose` and `argos_calc::stl`;
//! `docs/spec/statistics.md` section 40 says what is computed and written.
//!
//! Every chosen column is a series of its own, in row order; it must be complete in the chosen rows.

use super::dist::{GraphPlot, Look, Output, XyGraph};
use super::statistics::num;
use super::timeseries::{
    COEFFICIENT_HEADERS, accuracy_text, check_horizon, column_of as series_column, exact_note, finish, graph_of,
    next_x, plot, push_accuracy, push_coefficients,
};
use super::*;
use crate::graph::{PlotKind, ScaleKind};
pub use calc::decompose::DecomposeModel;
use calc::decompose::{Decomposition, decompose, snap};
use calc::stl::{StlSpec, stl};
use calc::timeseries::decompose_line;

/// STL instead of the classical moving averages (T498): the seasonal smoother's length (odd, at least 3) and the
/// robust passes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StlOptions {
    pub seasonal: usize,
    pub robust: bool,
}

impl Default for StlOptions {
    fn default() -> Self {
        StlOptions { seasonal: 7, robust: false }
    }
}

/// What [`Tool::Decompose`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DecomposeSpec {
    /// Points per season (12 for monthly data with a yearly pattern).
    pub period: usize,
    pub model: DecomposeModel,
    /// Make the graphs: data with trend, seasonal and residual.
    pub graph: bool,
    /// Decompose by STL (T498, additive only) instead of the methods below.
    pub stl: Option<StlOptions>,
    /// Origin's method (T776, default): medians per season and a straight trend line. Otherwise the classical one:
    /// means per season and the moving average as the trend.
    pub trend_line: bool,
    /// Origin's method without a trend ("Seasonal Only").
    pub seasonal_only: bool,
    /// Steps to forecast after the last value (Origin's method).
    pub horizon: usize,
}

impl Default for DecomposeSpec {
    fn default() -> Self {
        DecomposeSpec {
            period: 12,
            model: DecomposeModel::Additive,
            graph: true,
            stl: None,
            trend_line: true,
            seasonal_only: false,
            horizon: 0,
        }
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

/// Origin's method (T776): the coefficients, accuracy measures and seasonal indices in one table; per series the parts,
/// the forecasts and the seasonal table; a graph of the fit and two of four and two panels.
fn run_line(spec: &DecomposeSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    check_horizon(spec.horizon)?;
    let additive = spec.model == DecomposeModel::Additive;
    let mut table = ResultTable::new(&COEFFICIENT_HEADERS);
    let (mut notes, mut on_sheet, mut graphs) = (Vec::new(), Vec::new(), Vec::new());
    for input in inputs {
        let d = decompose_line(input.ys(), spec.period, spec.model, !spec.seasonal_only, spec.horizon)
            .map_err(|e| AnalysisError::BadOption(format!("{}: {e}", input.label)))?;
        let names: &[&str] = if spec.seasonal_only { &["Mean"] } else { &["Intercept", "Slope"] };
        push_coefficients(&mut table, &input.label, names, &d.coefficients);
        push_accuracy(&mut table, &input.label, &input.units, &d.accuracy);
        let u = input.units.as_str();
        let iu = if additive { u } else { "" };
        for (k, v) in d.indices.iter().enumerate() {
            let values = vec![*v, f64::NAN, f64::NAN, f64::NAN];
            let units = vec![iu.to_string(), String::new(), String::new(), String::new()];
            table.push_row(format!("{}, seasonal index {}", input.label, k + 1), values, units);
        }
        let (lo, hi) = d.indices.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
        let c = |i: usize| d.coefficients[i].value;
        notes.push(format!(
            "{}: {} decomposition with period {}; {}; seasonal indices from {} to {}; {}{}.{}",
            input.label,
            if additive { "additive" } else { "multiplicative" },
            spec.period,
            if spec.seasonal_only {
                format!("no trend, mean {}", num(c(0)))
            } else {
                let sign = if c(1) < 0.0 { "-" } else { "+" };
                format!("trend {} {sign} {} t (t = 1 for the first value)", num(c(0)), num(c(1).abs()))
            },
            num(lo),
            num(hi),
            accuracy_text(&d.accuracy),
            match (d.forecast.first(), d.forecast.last()) {
                (Some(a), Some(b)) => format!("; {} forecast(s) from {} to {}", spec.horizon, num(*a), num(*b)),
                _ => String::new(),
            },
            exact_note(&d.coefficients)
        ));
        let comment = format!("Decomposition of {}", input.name);
        let x = on_sheet.len();
        let mut add = |name: &str, units: &str, designation: Designation, values: Vec<f64>| {
            on_sheet.push(series_column(name, units, &comment, designation, values));
            on_sheet.len() - 1
        };
        add(&input.x_name, &input.x_units, Designation::X, input.xs().to_vec());
        let data = add(&input.name, u, Designation::Y, input.ys().to_vec());
        let trend = add("Trend", u, Designation::Y, d.trend);
        add("Seasonal", iu, Designation::Y, d.seasonal);
        // The season of each row (1 to the period), the group of the box charts by season (T776).
        let season_of_row = add(
            "Season of row",
            "",
            Designation::Group,
            (0..input.ys().len()).map(|i| (i % spec.period + 1) as f64).collect(),
        );
        let detrended = add("Detrended", iu, Designation::Y, d.detrended);
        let adjusted = add("Seasonally adjusted", u, Designation::Y, d.adjusted);
        let fit = add("Fit", u, Designation::Y, d.fitted);
        let residual = add("Residual", u, Designation::Y, d.residual);
        let mut main = vec![
            plot(x, data, PlotKind::LineSymbol, &input.label),
            plot(x, fit, PlotKind::LineSymbol, "Fit"),
            plot(x, trend, PlotKind::Line, "Trend"),
        ];
        if spec.horizon > 0 {
            let fx = add(
                &format!("Forecast {}", input.x_name),
                &input.x_units,
                Designation::X,
                next_x(input.xs(), spec.horizon),
            );
            let f = add("Forecast", u, Designation::Y, d.forecast);
            main.push(plot(fx, f, PlotKind::LineSymbol, "Forecast"));
        }
        let season = add("Season", "", Designation::X, (1..=spec.period).map(|k| k as f64).collect());
        let index = add("Seasonal index", iu, Designation::Y, d.indices);
        // The bars of a multiplicative pattern stand on 1.
        let base = (!additive).then(|| add("Base", "", Designation::Y, vec![1.0; spec.period]));
        let variation = add("Percent variation", "%", Designation::Y, d.variation);
        if spec.graph {
            let titled = |title: String| Look { title: Some(title), ..Default::default() };
            let panel = |y: usize, name: &str| {
                let plots = vec![plot(x, y, PlotKind::LineSymbol, name)];
                graph_of(plots, &input.x_name, name, Look { no_legend: true, ..Default::default() })
            };
            graphs.push(graph_of(
                main,
                &input.x_name,
                &input.name,
                Look { legend_top_left: true, ..Default::default() },
            ));
            let panels = vec![
                panel(data, &input.name),
                panel(detrended, "Detrended"),
                panel(adjusted, "Seasonally adjusted"),
                panel(residual, "Residual"),
            ];
            let look = Look { panels, ..titled(format!("Component Analysis of {}", input.name)) };
            graphs.push(graph_of(Vec::new(), "", "", look));
            let bars = |y: usize, name: &str, base: Option<usize>| {
                let kind = if base.is_some() { PlotKind::FloatingColumn } else { PlotKind::Column };
                let bases = base.map(|b| (0, b)).into_iter().collect();
                let look = Look { no_legend: true, bases, ..Default::default() };
                graph_of(vec![plot(season, y, kind, name)], "Season", name, look)
            };
            // The box charts by season of the detrended data and of the residuals (T776).
            let boxes = |y: usize, name: &str| {
                let look = Look {
                    no_legend: true,
                    groups: vec![(0, season_of_row)],
                    x_step: (spec.period > 24).then(|| spec.period.div_ceil(12) as f64),
                    ..Default::default()
                };
                graph_of(vec![plot(season_of_row, y, PlotKind::Box, name)], "Season", name, look)
            };
            let panels = vec![
                bars(index, "Seasonal index", base),
                bars(variation, "Percent variation (%)", None),
                boxes(detrended, "Detrended"),
                boxes(residual, "Residual"),
            ];
            let look = Look { panels, ..titled(format!("Seasonal Analysis of {}", input.name)) };
            graphs.push(graph_of(Vec::new(), "", "", look));
        }
    }
    Ok(finish(table, on_sheet, notes, graphs))
}

pub(super) fn run(spec: &DecomposeSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    if spec.trend_line && spec.stl.is_none() {
        return run_line(spec, inputs);
    }
    let model = match spec.model {
        DecomposeModel::Additive => "additive",
        DecomposeModel::Multiplicative => "multiplicative",
    };
    let mut table = ResultTable::new(&["Position", "Seasonal index"]);
    let mut notes = Vec::new();
    let mut on_sheet = Vec::new();
    let mut graphs = Vec::new();
    if spec.stl.is_some() && spec.model == DecomposeModel::Multiplicative {
        return Err(AnalysisError::BadOption(
            "STL decomposes additively; decompose the logarithm of the series for a multiplicative pattern".into(),
        ));
    }
    for input in inputs {
        let bad = |e: String| AnalysisError::BadOption(format!("{}: {e}", input.label));
        // T498: STL gives seasonal values that change from cycle to cycle; its indices are their means by position.
        let (d, weights, method) = match spec.stl {
            Some(o) => {
                let s = stl(input.ys(), StlSpec { period: spec.period, seasonal: o.seasonal, robust: o.robust })
                    .map_err(|e| bad(e.to_string()))?;
                let mut indices: Vec<f64> = (0..spec.period)
                    .map(|k| {
                        let v: Vec<f64> = s.seasonal.iter().skip(k).step_by(spec.period).copied().collect();
                        v.iter().sum::<f64>() / v.len() as f64
                    })
                    .collect();
                // Values that are the rounding of the data are 0.
                let level = input.ys().iter().fold(0.0_f64, |m, v| m.max(v.abs()));
                let (mut seasonal, mut residual) = (s.seasonal, s.residual);
                snap(&mut indices, 0.0, level);
                snap(&mut seasonal, 0.0, level);
                snap(&mut residual, 0.0, level);
                let method = format!(
                    "STL (seasonal smoother {}, trend {}, low-pass {}{})",
                    o.seasonal,
                    s.trend_length,
                    s.low_pass_length,
                    if o.robust { ", robust" } else { "" }
                );
                let weights = o.robust.then_some(s.weights);
                (Decomposition { trend: s.trend, seasonal, residual, indices }, weights, method)
            }
            None => (
                decompose(input.ys(), spec.period, spec.model).map_err(|e| bad(e.to_string()))?,
                None,
                format!("{model} decomposition"),
            ),
        };
        for (k, v) in d.indices.iter().enumerate() {
            let unit = if spec.model == DecomposeModel::Additive { input.units.clone() } else { String::new() };
            table.push_row(
                format!("{}, position {}", input.label, k + 1),
                vec![(k + 1) as f64, *v],
                vec![String::new(), unit],
            );
        }
        let resid: Vec<f64> = d.residual.iter().copied().filter(|v| v.is_finite()).collect();
        let centre = if spec.model == DecomposeModel::Additive { 0.0 } else { 1.0 };
        let rms = (resid.iter().map(|v| (v - centre).powi(2)).sum::<f64>() / resid.len() as f64).sqrt();
        let (lo, hi) = d.indices.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
        notes.push(format!(
            "{}: {method} with period {}; seasonal indices from {} to {}{}; residual RMS about {} is {} ({} points without a trend at the ends).",
            input.label,
            spec.period,
            num(lo),
            num(hi),
            if spec.stl.is_some() { " (mean seasonal value by position)" } else { "" },
            num(centre),
            num(rms),
            if spec.stl.is_some() { 0 } else { 2 * (spec.period / 2) }
        ));
        let comment = format!("Decomposition of {}", input.name);
        let x = on_sheet.len();
        on_sheet.push(column_of(&input.x_name, &comment, Designation::X, input.xs().to_vec()));
        on_sheet.push(column_of(&input.name, &comment, Designation::Y, input.ys().to_vec()));
        on_sheet.push(column_of("Trend", &comment, Designation::Y, d.trend));
        on_sheet.push(column_of("Seasonal", &comment, Designation::Y, d.seasonal));
        on_sheet.push(column_of("Residual", &comment, Designation::Y, d.residual));
        if let Some(w) = weights {
            on_sheet.push(column_of("Robustness weight", &comment, Designation::Y, w));
        }
        if spec.graph {
            let graph = |plots: Vec<GraphPlot>, y_title: &str| XyGraph {
                plots,
                x_scale: ScaleKind::Linear,
                y_scale: ScaleKind::Linear,
                x_title: input.x_name.clone(),
                y_title: y_title.to_string(),
                look: Default::default(),
            };
            graphs.push(graph(
                vec![
                    GraphPlot { x, y: x + 1, kind: PlotKind::Line, label: input.label.clone(), line_of: None },
                    GraphPlot { x, y: x + 2, kind: PlotKind::Line, label: "Trend".into(), line_of: None },
                ],
                &input.name,
            ));
            graphs.push(graph(
                vec![GraphPlot { x, y: x + 3, kind: PlotKind::Line, label: "Seasonal".into(), line_of: None }],
                "Seasonal",
            ));
            graphs.push(graph(
                vec![GraphPlot { x, y: x + 4, kind: PlotKind::Scatter, label: "Residual".into(), line_of: None }],
                "Residual",
            ));
        }
    }
    let mut sheet = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Data".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet.push(column_of(h, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet.len();
    sheet.extend(on_sheet);
    let (graph, more_graphs) = if graphs.is_empty() {
        (None, Vec::new())
    } else {
        let first = graphs.remove(0);
        (Some(first), graphs)
    };
    Ok(Output { table: Some(table), on_sheet: sheet, notes, graph, more_graphs }.shift_graphs(shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(columns: Vec<ColumnId>, spec: DecomposeSpec) -> Request {
        Request { columns, rows: RowRange::All, tool: Tool::Decompose(spec) }
    }

    fn ends_with(p: &Project, book: WindowId, names: &[&str]) {
        let columns = &p.workbook(book).unwrap().sheets.last().unwrap().columns;
        let got: Vec<&str> = columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(got[got.len() - names.len()..], *names);
    }

    #[test]
    fn origins_method_has_the_line_the_measures_the_indices_and_panels() {
        let mut p = Project::new();
        let book = p.add_workbook("ts");
        let pattern = [1.2, 0.8, 1.05, 0.95];
        let y: Vec<f64> = (0..16).map(|i| (3.0 + 0.5 * f64::from(i)) * pattern[i as usize % 4]).collect();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y.clone())).unwrap();
        let spec = DecomposeSpec { period: 4, model: DecomposeModel::Multiplicative, horizon: 2, ..Default::default() };
        let out = p.analyze(&request(vec![yc], spec)).unwrap();
        let t = out.table.as_ref().unwrap();
        let names: Vec<&str> = t.rows.iter().map(|(l, _)| l.rsplit(", ").next().unwrap()).collect();
        assert_eq!(names[..6], ["Intercept", "Slope", "MAPE", "MAD", "MSD", "seasonal index 1"]);
        let d = decompose_line(&y, 4, DecomposeModel::Multiplicative, true, 2).unwrap();
        assert_eq!(t.rows[0].1[1], d.coefficients[0].se);
        assert_eq!((t.rows[4].1[0], t.rows[6].1[0]), (d.accuracy.msd, d.indices[1]));
        ends_with(
            &p,
            book,
            &["Residual", "Forecast Row", "Forecast", "Season", "Seasonal index", "Base", "Percent variation"],
        );
        let main = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(main[3], ("Forecast Row".to_string(), "Forecast".to_string()), "{main:?}");
        let parts = p.graph(out.more_graphs[0]).unwrap();
        assert_eq!((parts.layers.len(), parts.long_name.contains("Component Analysis")), (4, true));
        let long = |id: ColumnId| p.column(id).unwrap().long_name.clone();
        assert_eq!(long(parts.layers[3].plots[0].y), "Residual");
        let bars = &p.graph(out.more_graphs[1]).unwrap().layers[0].plots[0];
        assert_eq!((long(bars.x.unwrap()), long(bars.y_base.unwrap())), ("Season".to_string(), "Base".to_string()));
        assert_eq!(bars.kind, PlotKind::FloatingColumn);
        // Without a trend: the mean, and no forecast columns when none are asked for.
        let spec = DecomposeSpec { seasonal_only: true, horizon: 0, graph: false, period: 4, ..Default::default() };
        let out = p.analyze(&request(vec![yc], spec)).unwrap();
        assert!(out.new_graph.is_none() && out.notes[0].contains("no trend, mean"), "{:?}", out.notes);
        ends_with(&p, book, &["Residual", "Season", "Seasonal index", "Percent variation"]);
    }

    #[test]
    fn the_seasonal_analysis_has_box_charts_by_season_of_the_detrended_data_and_the_residuals() {
        let mut p = Project::new();
        let book = p.add_workbook("ts");
        // 18 values: not a whole number of seasons (period 4), so the last season has two values.
        let pattern = [1.2, 0.8, 1.05, 0.95];
        let y: Vec<f64> =
            (0..18).map(|i| (3.0 + 0.5 * f64::from(i)) * pattern[i as usize % 4] + f64::from(i % 3)).collect();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let spec = DecomposeSpec { period: 4, model: DecomposeModel::Multiplicative, horizon: 0, ..Default::default() };
        let out = p.analyze(&request(vec![yc], spec)).unwrap();
        let seasonal = p.graph(out.more_graphs[1]).unwrap();
        assert_eq!(seasonal.layers.len(), 4);
        let long = |id: ColumnId| p.column(id).unwrap().long_name.clone();
        // The bar panels stay; the box charts follow them.
        assert_eq!(seasonal.layers[0].plots[0].kind, PlotKind::FloatingColumn);
        assert_eq!(seasonal.layers[1].plots[0].kind, PlotKind::Column);
        let seasons: Vec<f64> = (0..18).map(|i| (i % 4 + 1) as f64).collect();
        for (layer, name) in [(2, "Detrended"), (3, "Residual")] {
            let plots = &seasonal.layers[layer].plots;
            assert_eq!(plots.len(), 1, "layer {layer}");
            assert_eq!(plots[0].kind, PlotKind::Box);
            assert_eq!(long(plots[0].y), name);
            let indexed = plots[0].indexed.as_ref().expect("grouped by season");
            assert_eq!(long(indexed.group), "Season of row");
            assert_eq!(p.column(indexed.group).unwrap().numeric().unwrap(), seasons.as_slice());
        }
    }

    #[test]
    fn indices_rows_and_three_graphs_of_their_own_columns() {
        let mut p = Project::new();
        let book = p.add_workbook("ts");
        let pattern = [1.0, -2.0, 0.5, 0.5];
        let y: Vec<f64> = (0..16).map(|i| 3.0 + 0.5 * f64::from(i) + pattern[i as usize % 4]).collect();
        let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let out = p
            .analyze(&request(vec![yc], DecomposeSpec { period: 4, trend_line: false, ..Default::default() }))
            .unwrap();
        let t = out.table.as_ref().unwrap();
        assert_eq!(t.rows.len(), 4);
        assert!((t.rows[1].1[1] + 2.0).abs() < 1e-12, "{:?}", t.rows[1]);
        assert_eq!(out.more_graphs.len(), 2);
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(cols[1].1, "Trend", "{cols:?}");
        let cols = super::super::dist::plot_columns(&p, out.more_graphs[1]);
        assert_eq!(cols[0].1, "Residual");
        assert!(p.analyze(&request(vec![yc], DecomposeSpec { period: 9, ..Default::default() })).is_err());
        // T498: STL, its columns the same as calc's, a weight column when robust; multiplicative refused.
        let stl_spec = DecomposeSpec {
            period: 4,
            stl: Some(StlOptions { seasonal: 7, robust: true }),
            graph: false,
            ..Default::default()
        };
        let out = p.analyze(&request(vec![yc], stl_spec)).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[out.new_sheet.unwrap()];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names[names.len() - 4..], ["Trend", "Seasonal", "Residual", "Robustness weight"]);
        let direct = calc::stl::stl(p.numeric(yc).unwrap(), StlSpec { period: 4, seasonal: 7, robust: true }).unwrap();
        let trend = ws.columns.iter().find(|c| c.long_name == "Trend").unwrap().numeric().unwrap().to_vec();
        assert_eq!(trend, direct.trend);
        assert!(out.notes[0].contains("STL (seasonal smoother 7, trend 9, low-pass 5, robust)"), "{:?}", out.notes);
        let mult = DecomposeSpec { model: DecomposeModel::Multiplicative, ..stl_spec };
        assert!(p.analyze(&request(vec![yc], mult)).unwrap_err().to_string().contains("additively"));
    }
}

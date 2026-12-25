//! Trend Analysis and Moving Average Smoothing as tools of `Project::analyze` (T776), after Origin's Time Series
//! Analysis app, and what they share with the decomposition and the exponential smoothing. The numerics are in
//! `argos_calc::timeseries`; `docs/spec/statistics.md` sections 57 and 58 say what is computed and written.
//!
//! Every chosen column is a series of its own, in row order; it must be complete in the chosen rows.

use super::dist::{GraphPlot, Look, Output, XyGraph};
use super::statistics::num;
use super::*;
use crate::graph::{PlotKind, ScaleKind};
pub use calc::timeseries::TrendModel;
use calc::timeseries::{Accuracy, Coefficient, moving_average, trend_analysis};

/// The most steps that the time series tools forecast.
pub const MAX_FORECASTS: usize = 100_000;

pub(super) fn check_horizon(h: usize) -> Result<(), AnalysisError> {
    if h > MAX_FORECASTS {
        return Err(AnalysisError::BadOption(format!("at most {MAX_FORECASTS} steps can be forecast (got {h})")));
    }
    Ok(())
}

/// What [`Tool::TrendAnalysis`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrendAnalysisSpec {
    pub model: TrendModel,
    /// Steps to forecast after the last value.
    pub horizon: usize,
    pub graph: bool,
}

impl Default for TrendAnalysisSpec {
    fn default() -> Self {
        TrendAnalysisSpec { model: TrendModel::Linear, horizon: 0, graph: true }
    }
}

/// What [`Tool::MovingAverage`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MovingAverageSpec {
    /// Values per average.
    pub length: usize,
    /// Put each average at the centre of its values instead of at the last of them.
    pub centre: bool,
    /// Steps to forecast after the last value.
    pub horizon: usize,
    /// The level of the limits around the forecasts.
    pub confidence: f64,
    pub graph: bool,
    /// Draw the one-step forecasts ("fits") instead of the averages.
    pub plot_fits: bool,
}

impl Default for MovingAverageSpec {
    fn default() -> Self {
        MovingAverageSpec { length: 3, centre: false, horizon: 0, confidence: 0.95, graph: true, plot_fits: false }
    }
}

/// The table of a model with coefficients: what an estimate, its error, t and probability are called.
pub(super) const COEFFICIENT_HEADERS: [&str; 4] = ["Value", "Standard Error", "t-Value", "Prob>|t|"];

/// Adds a row per coefficient to a table with [`COEFFICIENT_HEADERS`].
pub(super) fn push_coefficients(table: &mut ResultTable, label: &str, names: &[&str], coefficients: &[Coefficient]) {
    for (name, c) in names.iter().zip(coefficients) {
        table.push_row(format!("{label}, {name}"), vec![c.value, c.se, c.t, c.p], vec![String::new(); 4]);
    }
}

/// Why an exact fit shows a standard error of 0 beside an infinite t and a probability of 0; empty for any other fit.
pub(super) fn exact_note(coefficients: &[Coefficient]) -> &'static str {
    // An exact fit has every error 0; a mean alone and a `B1` beyond the range of numbers have none.
    let mut errors = coefficients.iter().map(|c| c.se).filter(|se| !se.is_nan()).peekable();
    if errors.peek().is_some() && errors.all(|se| se == 0.0) {
        " The fit is exact, so each standard error is 0; a t-Value is then infinite and its probability 0, and a \
         coefficient of 0 has neither."
    } else {
        ""
    }
}

/// Adds the rows of the accuracy measures to a table with [`COEFFICIENT_HEADERS`].
pub(super) fn push_accuracy(table: &mut ResultTable, label: &str, units: &str, a: &Accuracy) {
    for (name, v, unit) in
        [("MAPE", a.mape, "%".to_string()), ("MAD", a.mad, units.to_string()), ("MSD", a.msd, String::new())]
    {
        let mut row = vec![f64::NAN; 4];
        row[0] = v;
        table.push_row(format!("{label}, {name}"), row, vec![unit, String::new(), String::new(), String::new()]);
    }
}

/// "MAPE 5.44 %, MAD 13.1, MSD 286".
pub(super) fn accuracy_text(a: &Accuracy) -> String {
    let mape = if a.mape.is_finite() { format!("{} %", num(a.mape)) } else { "undefined (a value is 0)".to_string() };
    format!("MAPE {mape}, MAD {}, MSD {}", num(a.mad), num(a.msd))
}

pub(super) fn column_of(
    name: &str,
    units: &str,
    comments: &str,
    designation: Designation,
    values: Vec<f64>,
) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.to_string(),
        units: units.to_string(),
        comments: comments.to_string(),
        data: ColumnData::numeric(values),
    }
}

/// The X of the `h` rows after the last one: the last step goes on.
pub(super) fn next_x(xs: &[f64], h: usize) -> Vec<f64> {
    let step = if xs.len() >= 2 { xs[xs.len() - 1] - xs[xs.len() - 2] } else { 1.0 };
    let step = if step.is_finite() && step != 0.0 { step } else { 1.0 };
    let last = xs.last().copied().unwrap_or(0.0);
    (1..=h).map(|k| last + step * k as f64).collect()
}

pub(super) fn plot(x: usize, y: usize, kind: PlotKind, label: &str) -> GraphPlot {
    GraphPlot { x, y, kind, label: label.to_string(), line_of: None }
}

pub(super) fn graph_of(plots: Vec<GraphPlot>, x_title: &str, y_title: &str, look: Look) -> XyGraph {
    XyGraph {
        plots,
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: x_title.to_string(),
        y_title: y_title.to_string(),
        look,
    }
}

/// The result sheet (the table, then the columns of the series) with the graphs, whose plots count from the series'
/// columns.
pub(super) fn finish(
    table: ResultTable,
    on_sheet: Vec<SheetColumn>,
    notes: Vec<String>,
    mut graphs: Vec<XyGraph>,
) -> Output {
    let mut sheet = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Data".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        let values = table.rows.iter().map(|(_, v)| v[i]).collect();
        sheet.push(column_of(h, "", "", Designation::Y, values));
    }
    let shift = sheet.len();
    sheet.extend(on_sheet);
    let graph = if graphs.is_empty() { None } else { Some(graphs.remove(0)) };
    Output { table: Some(table), on_sheet: sheet, notes, graph, more_graphs: graphs }.shift_graphs(shift)
}

/// The fitted curve as text: `y = 88.4158 + 2.64471 t`.
fn equation(model: TrendModel, c: &[Coefficient]) -> String {
    let v = |i: usize| num(c[i].value);
    let term = |i: usize| {
        let x = c[i].value;
        if x < 0.0 { format!("- {}", num(-x)) } else { format!("+ {}", num(x)) }
    };
    match model {
        TrendModel::Linear => format!("y = {} {} t", v(0), term(1)),
        TrendModel::Quadratic => format!("y = {} {} t {} t^2", v(0), term(1), term(2)),
        TrendModel::Exponential => format!("y = {} * {}^t", v(0), v(1)),
        TrendModel::Logistic if c[1].value.is_nan() => format!("y = 1 / ({} + B1 * {}^t)", v(0), v(2)),
        TrendModel::Logistic => format!("y = 1 / ({} {} * {}^t)", v(0), term(1), v(2)),
    }
}

pub(super) fn run_trend(spec: &TrendAnalysisSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    check_horizon(spec.horizon)?;
    let mut table = ResultTable::new(&COEFFICIENT_HEADERS);
    let (mut notes, mut on_sheet, mut graphs) = (Vec::new(), Vec::new(), Vec::new());
    for input in inputs {
        let t = trend_analysis(input.ys(), spec.model, spec.horizon)
            .map_err(|e| AnalysisError::BadOption(format!("{}: {e}", input.label)))?;
        push_coefficients(&mut table, &input.label, spec.model.coefficients(), &t.coefficients);
        push_accuracy(&mut table, &input.label, &input.units, &t.accuracy);
        let beyond = if t.coefficients.iter().any(|c| c.value.is_nan()) {
            " B1 is too large or too small to be written as a number, as the curve turns far from t = 0; the fit and \
             the forecasts do not need it."
        } else {
            ""
        };
        notes.push(format!(
            "{}: {} trend {} (t = 1 for the first value); {}{}.{}{beyond}",
            input.label,
            spec.model.name(),
            equation(spec.model, &t.coefficients),
            accuracy_text(&t.accuracy),
            t.forecast.last().map_or(String::new(), |v| format!(
                "; {} forecast(s), the last {}",
                spec.horizon,
                num(*v)
            )),
            exact_note(&t.coefficients)
        ));
        let comment = format!("Trend of {}", input.name);
        let u = input.units.as_str();
        let x = on_sheet.len();
        on_sheet.push(column_of(&input.x_name, &input.x_units, &comment, Designation::X, input.xs().to_vec()));
        on_sheet.push(column_of(&input.name, u, &comment, Designation::Y, input.ys().to_vec()));
        on_sheet.push(column_of("Fit", u, &comment, Designation::Y, t.fitted));
        on_sheet.push(column_of("Residual", u, &comment, Designation::Y, t.residual));
        let mut plots = vec![
            plot(x, x + 1, PlotKind::LineSymbol, &input.label),
            plot(x, x + 2, PlotKind::Line, &format!("{} trend", spec.model.name())),
        ];
        if spec.horizon > 0 {
            let fx = on_sheet.len();
            let name = format!("Forecast {}", input.x_name);
            on_sheet.push(column_of(&name, &input.x_units, &comment, Designation::X, next_x(input.xs(), spec.horizon)));
            on_sheet.push(column_of("Forecast", u, &comment, Designation::Y, t.forecast));
            plots.push(plot(fx, fx + 1, PlotKind::LineSymbol, "Forecast"));
        }
        if spec.graph {
            graphs.push(graph_of(
                plots,
                &input.x_name,
                &input.name,
                Look { legend_top_left: true, ..Default::default() },
            ));
        }
    }
    Ok(finish(table, on_sheet, notes, graphs))
}

pub(super) fn run_moving(spec: &MovingAverageSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    check_horizon(spec.horizon)?;
    if !(spec.confidence > 0.0 && spec.confidence < 1.0) {
        return Err(AnalysisError::BadOption("the confidence level must lie between 0 and 100 %".into()));
    }
    let pct = num(100.0 * spec.confidence);
    let (lower, upper) = (format!("Lower {pct}%"), format!("Upper {pct}%"));
    let mut table = ResultTable::new(&["Length", "MAPE", "MAD", "MSD"]);
    let (mut notes, mut on_sheet, mut graphs) = (Vec::new(), Vec::new(), Vec::new());
    for input in inputs {
        let m = moving_average(input.ys(), spec.length, spec.centre, spec.horizon, spec.confidence)
            .map_err(|e| AnalysisError::BadOption(format!("{}: {e}", input.label)))?;
        let u = input.units.as_str();
        table.push_row(
            input.label.clone(),
            vec![spec.length as f64, m.accuracy.mape, m.accuracy.mad, m.accuracy.msd],
            ["", "%", u, ""].map(str::to_string).to_vec(),
        );
        notes.push(format!(
            "{}: moving average of {} values{}; each value against the mean of the {} before it: {}{}.",
            input.label,
            spec.length,
            if spec.centre { ", centred" } else { "" },
            spec.length,
            accuracy_text(&m.accuracy),
            m.forecast.first().map_or(String::new(), |v| format!(
                "; every forecast is {}, with {pct} % limits {} and {}",
                num(*v),
                num(m.lower[0]),
                num(m.upper[0])
            ))
        ));
        let comment = format!("Moving average of {}", input.name);
        let x = on_sheet.len();
        on_sheet.push(column_of(&input.x_name, &input.x_units, &comment, Designation::X, input.xs().to_vec()));
        on_sheet.push(column_of(&input.name, u, &comment, Designation::Y, input.ys().to_vec()));
        on_sheet.push(column_of("Smoothed", u, &comment, Designation::Y, m.smoothed));
        on_sheet.push(column_of("Fit", u, &comment, Designation::Y, m.fitted));
        on_sheet.push(column_of("Residual", u, &comment, Designation::Y, m.residual));
        let (offset, name) = if spec.plot_fits { (3, "Fit") } else { (2, "Smoothed") };
        let mut plots =
            vec![plot(x, x + 1, PlotKind::LineSymbol, &input.label), plot(x, x + offset, PlotKind::LineSymbol, name)];
        if spec.horizon > 0 {
            let fx = on_sheet.len();
            let name = format!("Forecast {}", input.x_name);
            on_sheet.push(column_of(&name, &input.x_units, &comment, Designation::X, next_x(input.xs(), spec.horizon)));
            for (k, (name, values)) in
                [("Forecast", m.forecast), (lower.as_str(), m.lower), (upper.as_str(), m.upper)].into_iter().enumerate()
            {
                on_sheet.push(column_of(name, u, &comment, Designation::Y, values));
                let label = if k == 0 { name.to_string() } else { format!("{name} limit") };
                let kind = if k == 0 { PlotKind::LineSymbol } else { PlotKind::Line };
                plots.push(plot(fx, fx + 1 + k, kind, &label));
            }
        }
        if spec.graph {
            graphs.push(graph_of(
                plots,
                &input.x_name,
                &input.name,
                Look { legend_top_left: true, ..Default::default() },
            ));
        }
    }
    Ok(finish(table, on_sheet, notes, graphs))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(y: Vec<f64>) -> (Project, WindowId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("ts");
        let x = (0..y.len()).map(|i| 1990.0 + 2.0 * i as f64).collect();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        (p, book, y)
    }

    fn column(p: &Project, book: WindowId, name: &str) -> Vec<f64> {
        let sheet = p.workbook(book).unwrap().sheets.last().unwrap();
        sheet.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec()
    }

    #[test]
    fn an_exact_fit_says_why_t_is_infinite() {
        let season = [1.0, -1.0, 2.0, -2.0];
        let exact: Vec<f64> = (0..16).map(|i| 10.0 + 0.25 * (i + 1) as f64 + season[i % 4]).collect();
        let logistic: Vec<f64> = (1..=16).map(|t| 1.0 / (0.02 + 0.2 * 0.7_f64.powi(t))).collect();
        let trend = |model| Tool::TrendAnalysis(TrendAnalysisSpec { model, ..Default::default() });
        let split = |seasonal_only| {
            let spec =
                DecomposeSpec { period: 4, model: DecomposeModel::Additive, seasonal_only, ..Default::default() };
            Tool::Decompose(spec)
        };
        let note = |y: &[f64], tool: Tool| {
            let (mut p, _, y) = project(y.to_vec());
            p.analyze(&Request { columns: vec![y], rows: RowRange::All, tool }).unwrap().notes.join(" ")
        };
        for (y, tool) in [
            (vec![7.0; 16], trend(TrendModel::Exponential)),
            (vec![7.0; 16], trend(TrendModel::Linear)),
            (vec![7.0; 16], split(false)),
            (exact.clone(), split(false)),
            (logistic, trend(TrendModel::Logistic)),
        ] {
            let n = note(&y, tool.clone());
            assert!(n.contains("The fit is exact, so each standard error is 0"), "{tool:?}: {n}");
        }
        // Neither a fit with scatter nor a mean without a standard error says so.
        for (y, tool) in [(exact, trend(TrendModel::Linear)), (vec![7.0; 16], split(true))] {
            let n = note(&y, tool.clone());
            assert!(!n.contains("exact"), "{tool:?}: {n}");
        }
    }

    #[test]
    fn a_coefficient_beyond_the_range_of_numbers_is_left_empty() {
        // The curve turns at t = 1000.3 with rate 1.8, so B1 is about e^-1800.
        let y: Vec<f64> = (1..=2000)
            .map(|t| 1.0 / (1.0 + 0.5 * (1.8 * (f64::from(t) - 1000.3)).exp()) + 0.01 + 0.001 * f64::from(t % 7 - 3))
            .collect();
        let (mut p, _, y) = project(y);
        let tool = Tool::TrendAnalysis(TrendAnalysisSpec { model: TrendModel::Logistic, ..Default::default() });
        let out = p.analyze(&Request { columns: vec![y], rows: RowRange::All, tool }).unwrap();
        let note = out.notes.join(" ");
        assert!(note.contains("B1 is too large or too small") && note.contains("+ B1 *"), "{note}");
        assert!(!note.contains("exact") && !note.contains("NaN"), "{note}");
    }

    #[test]
    fn a_trend_has_its_coefficients_measures_and_forecasts() {
        let (mut p, book, y) = project(vec![3.0, 5.0, 7.0, 9.0, 13.0]);
        let spec = TrendAnalysisSpec { horizon: 2, ..Default::default() };
        let out =
            p.analyze(&Request { columns: vec![y], rows: RowRange::All, tool: Tool::TrendAnalysis(spec) }).unwrap();
        let t = out.table.unwrap();
        let labels: Vec<&str> = t.rows.iter().map(|(l, _)| l.rsplit(", ").next().unwrap()).collect();
        assert_eq!(labels, ["Intercept", "Slope", "MAPE", "MAD", "MSD"]);
        assert!((t.rows[1].1[0] - 2.4).abs() < 1e-12 && (t.rows[0].1[0] - 0.2).abs() < 1e-12, "{t:?}");
        assert!((t.rows[4].1[0] - 1.6 / 5.0).abs() < 1e-12 && t.rows[4].1[1].is_nan());
        assert!(out.notes[0].contains("y = 0.2 + 2.4 t"), "{:?}", out.notes);
        assert_eq!(column(&p, book, "Forecast A"), [2000.0, 2002.0], "the X step goes on");
        assert!((column(&p, book, "Forecast")[1] - 17.0).abs() < 1e-12);
        assert_eq!(super::super::dist::plot_columns(&p, out.new_graph.unwrap()).len(), 3);
        let bad = Tool::TrendAnalysis(TrendAnalysisSpec { model: TrendModel::Logistic, ..spec });
        let (mut p, _, y) = project(vec![1.0, -1.0, 2.0, 3.0, 4.0]);
        let e = p.analyze(&Request { columns: vec![y], rows: RowRange::All, tool: bad }).unwrap_err();
        assert!(e.to_string().contains("value 2 is not above 0"), "{e}");
    }

    #[test]
    fn a_moving_average_has_its_measures_limits_and_the_chosen_curve() {
        let (mut p, book, y) = project(vec![1.0, 2.0, 3.0, 5.0]);
        let spec = MovingAverageSpec { length: 2, horizon: 3, ..Default::default() };
        let run = |p: &mut Project, spec| {
            p.analyze(&Request { columns: vec![y], rows: RowRange::All, tool: Tool::MovingAverage(spec) }).unwrap()
        };
        let out = run(&mut p, spec);
        // Fits 1.5 and 2.5 against 3 and 5.
        let row = &out.table.as_ref().unwrap().rows[0].1;
        assert!((row[2] - 2.0).abs() < 1e-12 && (row[3] - (2.25 + 6.25) / 2.0).abs() < 1e-12, "{row:?}");
        assert_eq!(column(&p, book, "Forecast"), [4.0; 3]);
        assert_eq!(column(&p, book, "Smoothed")[1..], [1.5, 2.5, 4.0]);
        let plots = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!((plots.len(), plots[1].1.as_str()), (5, "Smoothed"));
        let legend = &p.graph(out.new_graph.unwrap()).unwrap().layers[0].legend;
        assert_eq!(legend.position, crate::graph::LegendPosition::TopLeft, "clear of the forecasts");
        let out = run(&mut p, MovingAverageSpec { centre: true, plot_fits: true, horizon: 0, ..spec });
        assert_eq!(column(&p, book, "Smoothed")[1..3], [2.0, 3.25]);
        let plots = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!((plots.len(), plots[1].1.as_str()), (2, "Fit"), "no forecasts asked for");
        let bad = Request {
            columns: vec![y],
            rows: RowRange::All,
            tool: Tool::MovingAverage(MovingAverageSpec { length: 4, ..spec }),
        };
        assert!(p.analyze(&bad).unwrap_err().to_string().contains("at least 5"));
    }
}

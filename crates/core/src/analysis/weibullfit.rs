//! Statistics > Survival Analysis > Weibull Fit as a tool of `Project::analyze`. The numerics are in `argos_calc`
//! (`weibullfit`); the report is written down in `docs/spec/statistics.md`, section 20.5.
//!
//! The chosen columns are the time column and the censor column (and, on request, the frequency column last).

use super::dist::{GraphPlot, Look, Output, XyGraph};
use super::statistics::{cell_left_out, num};
use super::survival::{censoring_values, is_censoring_value};
use super::*;
use crate::graph::{PlotKind, ScaleKind};

/// The points of the survival and hazard curves.
const CURVE_POINTS: usize = 200;

/// What [`Tool::WeibullFit`] does.
#[derive(Debug, Clone, PartialEq)]
pub struct WeibullFitSpec {
    /// The censoring value of the censor column, or several separated by commas.
    pub censor: String,
    /// Confidence level of the limits, in percent.
    pub confidence: f64,
    /// Write the covariance matrix of the intercept and the scale.
    pub covariance: bool,
    /// The survival curve with its limits, as columns and a graph.
    pub survival_plot: bool,
    /// The hazard curve as columns and a graph.
    pub hazard_plot: bool,
    /// The last chosen column holds each row's frequency (count).
    pub frequency: bool,
}

impl Default for WeibullFitSpec {
    fn default() -> Self {
        WeibullFitSpec {
            censor: "1".into(),
            confidence: 95.0,
            covariance: false,
            survival_plot: true,
            hazard_plot: false,
            frequency: false,
        }
    }
}

fn label_column(name: &str, comments: &str, values: Vec<String>) -> SheetColumn {
    SheetColumn {
        designation: Designation::Label,
        long_name: name.into(),
        units: String::new(),
        comments: comments.into(),
        data: ColumnData::text(values),
    }
}

fn number_column(name: &str, comments: &str, designation: Designation, values: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.into(),
        units: String::new(),
        comments: comments.into(),
        data: ColumnData::numeric(values),
    }
}

pub(super) fn run(
    spec: &WeibullFitSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    let censor = spec.censor.trim();
    let censor_values = censoring_values(censor)?;
    if !(spec.confidence > 0.0 && spec.confidence < 100.0) {
        return Err(AnalysisError::BadOption("the confidence level must lie between 0 and 100 percent".into()));
    }
    let (columns, counts) = super::lifedist::split_frequency(sheet, columns, spec.frequency)?;
    if columns.len() != 2 {
        return Err(AnalysisError::BadOption(
            "the Weibull fit takes two columns: time and censor (and the frequency last)".into(),
        ));
    }
    if matches!(rows, RowRange::XBetween(..)) {
        return Err(AnalysisError::BadOption(
            "the Weibull fit has no X range to limit; choose rows with a row range".into(),
        ));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let time_col = column(columns[0])?;
    let censor_col = column(columns[1])?;
    let times = sheet.values_of(time_col).ok_or_else(|| AnalysisError::NotNumeric(time_col.short_name.clone()))?;
    let n = time_col.data.len().max(censor_col.data.len());
    if n == 0 {
        return Err(AnalysisError::Empty(time_col.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &time_col.short_name, &[], n)?;
    let (mut t, mut c) = (Vec::new(), Vec::new());
    for row in first..=last {
        let v = times.get(row).copied().unwrap_or(f64::NAN);
        // Missing values leave the whole case out (Origin's help).
        if v.is_nan() || cell_left_out(sheet, censor_col, row) {
            continue;
        }
        let Some(is_censored) = is_censoring_value(censor_col, row, &censor_values) else { continue };
        if !v.is_finite() || v <= 0.0 {
            return Err(AnalysisError::BadOption(format!(
                "row {}: a Weibull time must be a finite number above 0 (got {v})",
                row + 1
            )));
        }
        for _ in 0..super::lifedist::count_of(&counts, row)? {
            t.push(v);
            c.push(is_censored);
        }
        super::lifedist::check_total(t.len())?;
    }
    if t.is_empty() {
        return Err(AnalysisError::Empty(time_col.short_name.clone()));
    }
    let fit =
        calc::weibullfit::weibull_fit(&t, &c, spec.confidence).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let level = if spec.confidence.fract() == 0.0 {
        format!("{}", spec.confidence as i64)
    } else {
        format!("{}", spec.confidence)
    };
    let (low, high) = (format!("{level}% LCL"), format!("{level}% UCL"));
    let estimates = [
        ("Intercept", fit.intercept),
        ("Scale", fit.scale),
        ("Weibull Scale", fit.weibull_scale),
        ("Weibull Shape", fit.weibull_shape),
    ];
    let mut table = ResultTable::new(&["DF", "Estimate", "Standard Error", &low, &high]);
    for (name, e) in estimates {
        table.push_row(name.into(), vec![1.0, e.value, e.se, e.lower, e.upper], vec![String::new(); 5]);
    }

    const SUMMARY: &str = "Summary of Event and Censored Values";
    let censored = fit.n - fit.failures;
    let mut on_sheet = Vec::new();
    for (name, v) in [
        ("Total", fit.n as f64),
        ("Events", fit.failures as f64),
        ("Censored", censored as f64),
        ("Percent Censored", censored as f64 / fit.n as f64),
    ] {
        on_sheet.push(number_column(name, SUMMARY, Designation::Y, vec![v]));
    }
    const PARAMETERS: &str = "Analysis of parameter estimates";
    on_sheet.push(label_column("Parameter", PARAMETERS, table.rows.iter().map(|(l, _)| l.clone()).collect()));
    for (i, h) in table.headers.iter().enumerate() {
        on_sheet.push(number_column(h, PARAMETERS, Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    if spec.covariance {
        const COVARIANCE: &str = "Covariance Matrix";
        on_sheet.push(label_column("Covariance", COVARIANCE, vec!["Intercept".into(), "Scale".into()]));
        for (j, name) in ["Intercept", "Scale"].into_iter().enumerate() {
            let column = vec![fit.covariance[0][j], fit.covariance[1][j]];
            on_sheet.push(number_column(&format!("Cov {name}"), COVARIANCE, Designation::Y, column));
        }
    }

    let mut graphs = Vec::new();
    if spec.survival_plot || spec.hazard_plot {
        let (lo, hi) = fit.range;
        let time: Vec<f64> =
            (0..CURVE_POINTS).map(|k| lo + (hi - lo) * (k as f64 / (CURVE_POINTS - 1) as f64)).collect();
        let time_title =
            if time_col.long_name.is_empty() { time_col.short_name.clone() } else { time_col.long_name.clone() };
        let x = on_sheet.len();
        on_sheet.push(number_column("Curve time", "Fitted curves", Designation::X, time.clone()));
        if spec.survival_plot {
            let values: Vec<(f64, f64, f64)> = time.iter().map(|&v| fit.survival(v)).collect();
            let mut plots = Vec::new();
            let mut dotted = Vec::new();
            for (name, label, pick) in [
                ("Survival", "Survival Function", 0),
                ("Survival lower", "Lower limit", 1),
                ("Survival upper", "Upper limit", 2),
            ] {
                let y = on_sheet.len();
                let column = values.iter().map(|v| [v.0, v.1, v.2][pick]).collect();
                on_sheet.push(number_column(name, "Fitted curves", Designation::Y, column));
                if pick > 0 {
                    dotted.push(plots.len());
                }
                let line_of = (pick > 0).then_some(0);
                plots.push(GraphPlot { x, y, kind: PlotKind::Line, label: label.into(), line_of });
            }
            graphs.push(XyGraph {
                plots,
                x_scale: ScaleKind::Linear,
                y_scale: ScaleKind::Linear,
                x_title: time_title.clone(),
                y_title: "Survival Function".into(),
                look: Look {
                    y_range: Some((-0.02, 1.02)),
                    dotted,
                    title: Some("Survival Function".into()),
                    ..Default::default()
                },
            });
        }
        if spec.hazard_plot {
            let y = on_sheet.len();
            let column = time.iter().map(|&v| fit.hazard(v)).collect();
            on_sheet.push(number_column("Hazard", "Fitted curves", Designation::Y, column));
            graphs.push(XyGraph {
                plots: vec![GraphPlot { x, y, kind: PlotKind::Line, label: "Hazard Function".into(), line_of: None }],
                x_scale: ScaleKind::Linear,
                y_scale: ScaleKind::Linear,
                x_title: time_title,
                y_title: "Hazard Function".into(),
                look: Look { title: Some("Hazard Function".into()), ..Default::default() },
            });
        }
    }

    let line = |e: calc::weibullfit::Estimate| {
        format!("{} (standard error {}, {level}% limits {} to {})", num(e.value), num(e.se), num(e.lower), num(e.upper))
    };
    let mut notes = vec![format!(
        "Weibull fit of {}: {} cases, {} events, {censored} censored; censoring value(s): {censor}.",
        column_label(time_col),
        fit.n,
        fit.failures
    )];
    notes.extend(estimates.map(|(name, e)| format!("{name} {}.", line(e))));
    notes.push(format!(
        "Estimation method: maximum likelihood; log-likelihood (of ln time) {}. S(t) = exp(-(t / Weibull Scale)^Weibull \
         Shape); Intercept is ln(Weibull Scale) and Scale is 1 / Weibull Shape. The limits of the positive parameters \
         are symmetric on the log scale.",
        num(fit.log_likelihood)
    ));
    let mut graphs = graphs.into_iter();
    let graph = graphs.next();
    Ok(Output { table: Some(table), on_sheet, notes, graph, more_graphs: graphs.collect() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> (Project, Vec<ColumnId>) {
        let time = vec![3.0, 5.0, 8.0, 12.0, 15.0, 21.0, 30.0, 34.0, 40.0, 55.0];
        let censor = vec![0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0];
        let mut p = Project::new();
        let book = p.add_workbook("w");
        let t = p.add_column(book, 0, Designation::Y, ColumnData::numeric(time)).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(censor)).unwrap();
        (p, vec![t, c])
    }

    fn request(columns: Vec<ColumnId>, spec: WeibullFitSpec) -> Request {
        Request { columns, rows: RowRange::All, tool: Tool::WeibullFit(spec) }
    }

    #[test]
    fn the_report_has_the_table_the_matrix_and_the_two_curves() {
        let (mut p, ids) = project();
        let spec = WeibullFitSpec { covariance: true, hazard_plot: true, ..Default::default() };
        let r = p.analyze(&request(ids, spec)).unwrap();
        let t = r.table.unwrap();
        assert_eq!(
            t.rows.iter().map(|(l, _)| l.as_str()).collect::<Vec<_>>(),
            ["Intercept", "Scale", "Weibull Scale", "Weibull Shape"]
        );
        let direct = calc::weibullfit::weibull_fit(
            &[3.0, 5.0, 8.0, 12.0, 15.0, 21.0, 30.0, 34.0, 40.0, 55.0],
            &[false, false, false, false, true, false, true, false, true, false],
            95.0,
        )
        .unwrap();
        assert_eq!(t.rows[2].1[1], direct.weibull_scale.value);
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let col = |n: &str| sheet.columns.iter().find(|c| c.long_name == n).unwrap().numeric().unwrap().to_vec();
        assert_eq!((col("Total"), col("Censored")), (vec![10.0], vec![3.0]));
        assert_eq!(col("Cov Scale")[1], direct.covariance[1][1]);
        assert_eq!((col("Curve time").first(), col("Curve time").last()), (Some(&3.0), Some(&55.0)));
        assert_eq!(col("Hazard").len(), CURVE_POINTS);
        assert_eq!(p.graph(r.new_graph.unwrap()).unwrap().layers[0].plots.len(), 3, "curve and limits");
    }

    #[test]
    fn options_and_refusals() {
        let (mut p, ids) = project();
        let none = WeibullFitSpec { survival_plot: false, ..Default::default() };
        let r = p.analyze(&request(ids.clone(), none)).unwrap();
        assert!(r.new_graph.is_none());
        // Every case censored: nothing to fit.
        let all = WeibullFitSpec { censor: "0, 1".into(), ..Default::default() };
        assert!(p.analyze(&request(ids.clone(), all)).is_err());
        assert!(
            p.analyze(&request(ids.clone(), WeibullFitSpec { censor: " , ".into(), ..Default::default() })).is_err()
        );
        assert!(p.analyze(&request(ids.clone(), WeibullFitSpec { confidence: 0.0, ..Default::default() })).is_err());
        assert!(p.analyze(&request(ids[..1].to_vec(), WeibullFitSpec::default())).is_err());
        let mut q = p.clone();
        q.column_mut(ids[0]).unwrap().data = ColumnData::numeric(vec![0.0, 1.0, 2.0]);
        let e = q.analyze(&request(ids, WeibullFitSpec::default())).unwrap_err();
        assert!(e.to_string().contains("above 0"), "{e}");
    }
}

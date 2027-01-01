//! Statistics > Survival Analysis > Distribution Overview Plot as a tool of `Project::analyze` (T366; Origin
//! 2026b, not in Origin 2016, so the layout is Argos's own). The numerics are in `argos_calc::lifedata`;
//! `docs/spec/statistics.md` section 37 says what is computed and written.
//!
//! The chosen columns are the time column and the censor column, as for the Kaplan-Meier estimator: a case is
//! right-censored when its censor cell equals the censoring value.

use super::dist::{GraphPlot, Output, XyGraph};
use super::roc::is_positive as cell_equals;
use super::statistics::{cell_left_out, num};
use super::*;
use crate::graph::{PlotKind, ScaleKind};
pub use calc::lifedata::LifeDist;
use calc::lifedata::{Obs, fit_arbitrary, fit_right_censored, percentile_limits, plotting_positions};

/// What [`Tool::LifeDist`] does.
#[derive(Debug, Clone, PartialEq)]
pub struct LifeDistSpec {
    pub dist: LifeDist,
    /// The value of the censor column that marks a censored case (default 1, as the Kaplan-Meier estimator).
    pub censor: String,
    /// Make the four graphs: probability plot, density, survival and hazard.
    pub graph: bool,
    /// The last chosen column holds each row's frequency (count) (T394).
    pub frequency: bool,
    /// Draw the confidence limits of the percentile times on the probability plot (T366). Off by default.
    pub band: bool,
    /// The level of those limits, between 0 and 1 (0.95 is 95 %).
    pub confidence: f64,
}

impl Default for LifeDistSpec {
    fn default() -> Self {
        LifeDistSpec {
            dist: LifeDist::Weibull,
            censor: "1".into(),
            graph: true,
            frequency: false,
            band: false,
            confidence: 0.95,
        }
    }
}

/// What [`Tool::LifeDistArbitrary`] does: the chosen columns are the start and the end of each failure window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LifeDistArbitrarySpec {
    pub dist: LifeDist,
    pub graph: bool,
    /// The last chosen column holds each row's frequency (count) (T394).
    pub frequency: bool,
}

impl Default for LifeDistArbitrarySpec {
    fn default() -> Self {
        LifeDistArbitrarySpec { dist: LifeDist::Weibull, graph: true, frequency: false }
    }
}

/// Whether the time axis of a distribution's probability plot is logarithmic (T366).
fn x_scale_is_log(dist: LifeDist) -> bool {
    !matches!(dist, LifeDist::Normal)
}

/// What [`Tool::LifeRegression`] does: the chosen columns are the covariates, then the time and the censor column.
#[derive(Debug, Clone, PartialEq)]
pub struct LifeRegressionSpec {
    /// Weibull, lognormal or exponential.
    pub dist: LifeDist,
    /// The value of the censor column that marks a censored case (default 1).
    pub censor: String,
    /// The last chosen column holds each row's frequency (count) (T394).
    pub frequency: bool,
    /// Fractions failed whose percentile life is predicted (T437); empty for none.
    pub percentiles: Vec<f64>,
    /// The covariate values of the prediction, one per covariate; `None`: the covariate means.
    pub at: Option<Vec<f64>>,
    /// Further covariate settings to predict at, each one value per covariate (T504).
    pub also_at: Vec<Vec<f64>>,
    /// A graph of the percentile lives against the first covariate over its range, the others at their means (T509).
    pub graph: bool,
    /// The covariate the graph is drawn against (T509): a short name, long name or label, or a design column such as
    /// `A: mid`; empty for the first.
    pub graph_against: String,
    /// The level of the percentile intervals.
    pub confidence: f64,
    /// The last two columns (before the frequency) are the start and end of each failure window, as for
    /// [`Tool::LifeDistArbitrary`], instead of the time and censor columns (T515).
    pub windows: bool,
    /// Reference (baseline) levels of the text covariates (T524): a text covariate with one of these levels is
    /// compared against it instead of its first level.
    pub reference: Vec<String>,
    /// Numeric covariates (by short name, long name or label) taken as factors, one indicator per value (T526).
    pub as_factor: Vec<String>,
    /// Interaction terms `A*B` of two covariates (T527): the products of their design columns.
    pub interactions: Vec<String>,
    /// Write the standardized and Cox-Snell residuals of each case (T532; time and censor data).
    pub residuals: bool,
    /// A probability plot of the Cox-Snell residuals against the exponential line (T532; time and censor data).
    pub residual_plot: bool,
}

impl Default for LifeRegressionSpec {
    fn default() -> Self {
        LifeRegressionSpec {
            dist: LifeDist::Weibull,
            censor: "1".into(),
            frequency: false,
            percentiles: vec![0.1, 0.5, 0.9],
            at: None,
            also_at: Vec::new(),
            graph: false,
            graph_against: String::new(),
            confidence: 0.95,
            windows: false,
            reference: Vec::new(),
            as_factor: Vec::new(),
            interactions: Vec::new(),
            residuals: false,
            residual_plot: false,
        }
    }
}

/// What [`Tool::Cox`] does: the chosen columns are the covariates, then the time and the censor column (T408).
#[derive(Debug, Clone, PartialEq)]
pub struct CoxSpec {
    /// The value of the censor column that marks a censored case (default 1).
    pub censor: String,
    /// Confidence level of the hazard-ratio intervals (0.95).
    pub confidence: f64,
    /// Make the graph of the survival at the covariate means.
    pub graph: bool,
    /// The last chosen column holds each row's frequency (count) (T429).
    pub frequency: bool,
    /// Efron's handling of tied failure times instead of Breslow's (T445).
    pub efron: bool,
    /// A stratum column follows the censor column (T451): risk sets and baselines within strata.
    pub strata: bool,
    /// Also draw the survival at these covariate values, one per covariate (T457).
    pub at: Option<Vec<f64>>,
    /// Write the martingale, deviance and Schoenfeld residuals (T457).
    pub residuals: bool,
    /// Test the proportional-hazards assumption (T458).
    pub ph_test: bool,
    /// The time scale of that test (T503): rank (default), Kaplan-Meier, identity or log.
    pub ph_transform: calc::cox::PhTransform,
    /// Graphs of the scaled Schoenfeld residuals of each covariate against the test's time scale, with their
    /// least-squares line and the coefficient dotted (T503); with `ph_test`.
    pub ph_graph: bool,
    /// Reference (baseline) levels of the text covariates (T524), as for [`LifeRegressionSpec::reference`].
    pub reference: Vec<String>,
    /// Numeric covariates taken as factors (T526), as for [`LifeRegressionSpec::as_factor`].
    pub as_factor: Vec<String>,
    /// Interaction terms (T527), as for [`LifeRegressionSpec::interactions`].
    pub interactions: Vec<String>,
}

impl Default for CoxSpec {
    fn default() -> Self {
        CoxSpec {
            censor: "1".into(),
            confidence: 0.95,
            graph: true,
            frequency: false,
            efron: false,
            strata: false,
            at: None,
            residuals: false,
            ph_test: false,
            ph_transform: calc::cox::PhTransform::Rank,
            ph_graph: false,
            reference: Vec::new(),
            as_factor: Vec::new(),
            interactions: Vec::new(),
        }
    }
}

/// What [`Tool::Turnbull`] does: the chosen columns are the start and the end of each failure window, as for
/// [`Tool::LifeDistArbitrary`] (T409).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TurnbullSpec {
    /// Make the survival graph.
    pub graph: bool,
    /// The last chosen column holds each row's frequency (count).
    pub frequency: bool,
    /// The level of the survival's confidence limits, between 0 and 1 (T518).
    pub confidence: f64,
    /// Draw the confidence limits on the survival graph (T518).
    pub band: bool,
    /// Log-log limits instead of the linear ones (T530).
    pub loglog: bool,
}

impl Default for TurnbullSpec {
    fn default() -> Self {
        TurnbullSpec { graph: true, frequency: false, confidence: 0.95, band: false, loglog: false }
    }
}

/// The design column that the percentile graph is drawn against (T509): the first one for an empty name; else a
/// design column of that name, or a chosen covariate (short name, long name or label) whose own design column is
/// named by its label. A covariate with levels is refused, as it has no one column to draw against.
fn graph_against_index(text: &str, xcs: &[&Column], names: &[String]) -> Result<usize, AnalysisError> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(0);
    }
    if let Some(j) = names.iter().position(|n| n.as_str() == text) {
        return Ok(j);
    }
    let Some(c) = xcs.iter().find(|c| c.short_name == text || c.long_name == text || column_label(c) == text) else {
        return Err(AnalysisError::BadOption(format!("{text:?} is not one of the chosen covariates")));
    };
    let label = column_label(c);
    match names.iter().position(|n| *n == label) {
        Some(j) => Ok(j),
        None => {
            let level = format!("{label}: ");
            let first = names.iter().find(|n| n.starts_with(&level)).cloned().unwrap_or_default();
            Err(AnalysisError::BadOption(format!(
                "{text:?} is a covariate with levels; name one of its columns, such as {first:?}"
            )))
        }
    }
}

/// The design columns and, for each text covariate, its label and reference level.
type Design = (Vec<String>, Vec<Vec<f64>>, Vec<(String, String)>);

/// The covariate columns as design columns (T516): a numeric column as itself, a text column as one 0/1 column per
/// level after the first (levels sorted, numbers by value), named "label: level". A level named in `reference`
/// (T524) comes first instead, so it is the baseline; a name that is no level of any text covariate is refused. A
/// missing cell is missing in every one of its columns. A numeric covariate named in `as_factor` (by short name, long
/// name or label, T526) is taken as a factor too, its levels its values (written as the sheet's numbers, ordered by
/// value); a name that is no chosen covariate is refused. Each interaction `A*B` (T527) adds the products of every
/// design column of covariate A with every one of B, named "a * b" (a missing value in either is missing). Returns the
/// names, the values (column by column, `n` rows) and each text covariate's baseline.
fn design(
    sheet: &Worksheet,
    xcs: &[&Column],
    n: usize,
    reference: &[String],
    as_factor: &[String],
    interactions: &[String],
) -> Result<Design, AnalysisError> {
    // The covariate each design column comes from.
    let mut origin: Vec<usize> = Vec::new();
    let (mut names, mut values, mut baselines) = (Vec::new(), Vec::new(), Vec::new());
    let wanted: Vec<&str> = reference.iter().map(|r| r.trim()).filter(|r| !r.is_empty()).collect();
    let mut used = vec![false; wanted.len()];
    let factors: Vec<&str> = as_factor.iter().map(|r| r.trim()).filter(|r| !r.is_empty()).collect();
    let named = |c: &Column, f: &str| c.short_name == f || c.long_name == f || column_label(c) == f;
    if let Some(f) = factors.iter().find(|f| !xcs.iter().any(|c| named(c, f))) {
        return Err(AnalysisError::BadOption(format!("{f:?} is not one of the chosen covariates")));
    }
    for (ci, c) in xcs.iter().enumerate() {
        let as_factor = factors.iter().any(|f| named(c, f));
        let numbers = sheet.values_of(c);
        if let (Some(v), false) = (&numbers, as_factor) {
            names.push(column_label(c));
            values.push(v.to_vec());
            origin.push(ci);
            continue;
        }
        let cells: Vec<Option<String>> = match &numbers {
            // A numeric covariate as a factor: its values (masked cells missing) as levels.
            Some(v) => (0..n).map(|r| v.get(r).copied().filter(|x| !x.is_nan()).map(num)).collect(),
            None => (0..n).map(|r| super::survival::group_cell(c, r)).collect(),
        };
        let mut levels: Vec<String> = cells.iter().flatten().cloned().collect();
        levels.sort();
        levels.dedup();
        if levels.iter().all(|l| l.parse::<f64>().is_ok()) {
            levels.sort_by(|a, b| a.parse::<f64>().unwrap_or(0.0).total_cmp(&b.parse::<f64>().unwrap_or(0.0)));
        }
        if let Some(k) = wanted.iter().position(|w| levels.iter().any(|l| l == w)) {
            used[k] = true;
            let at = levels.iter().position(|l| l == wanted[k]).expect("found above");
            let level = levels.remove(at);
            levels.insert(0, level);
        }
        if levels.len() < 2 {
            return Err(AnalysisError::BadOption(format!(
                "the covariate {} has fewer than two levels",
                column_label(c)
            )));
        }
        if levels.len() > 50 {
            return Err(AnalysisError::BadOption(format!(
                "the covariate {} has more than 50 levels; choose a column with fewer",
                column_label(c)
            )));
        }
        baselines.push((column_label(c), levels[0].clone()));
        for level in &levels[1..] {
            origin.push(ci);
            names.push(format!("{}: {level}", column_label(c)));
            values.push(
                cells
                    .iter()
                    .map(|cell| match cell {
                        Some(l) => f64::from(u8::from(l == level)),
                        None => f64::NAN,
                    })
                    .collect(),
            );
        }
    }
    if let Some(k) = used.iter().position(|u| !u) {
        return Err(AnalysisError::BadOption(format!(
            "the reference level {:?} is not a level of any text covariate",
            wanted[k]
        )));
    }
    let main = names.len();
    for term in interactions.iter().map(|t| t.trim()).filter(|t| !t.is_empty()) {
        let parts: Vec<&str> = term.split('*').map(str::trim).collect();
        let find = |f: &str| xcs.iter().position(|c| named(c, f));
        let (Some(a), Some(b)) = (parts.first().and_then(|f| find(f)), parts.get(1).and_then(|f| find(f))) else {
            return Err(AnalysisError::BadOption(format!(
                "the interaction {term:?} must name two chosen covariates as A*B"
            )));
        };
        if parts.len() != 2 || a == b {
            return Err(AnalysisError::BadOption(format!(
                "the interaction {term:?} must name two different chosen covariates as A*B"
            )));
        }
        for p in (0..main).filter(|&p| origin[p] == a) {
            for q in (0..main).filter(|&q| origin[q] == b) {
                names.push(format!("{} * {}", names[p], names[q]));
                let product = values[p].iter().zip(&values[q]).map(|(x, y): (&f64, &f64)| x * y).collect();
                values.push(product);
            }
        }
    }
    Ok((names, values, baselines))
}

/// A note naming each text covariate's baseline (T524), if there is any text covariate.
fn baseline_note(baselines: &[(String, String)]) -> Option<String> {
    (!baselines.is_empty()).then(|| {
        let each: Vec<String> = baselines.iter().map(|(c, l)| format!("{c} against {l}")).collect();
        format!("Text covariates as indicators: {}.", each.join(", "))
    })
}

/// The chosen columns without the frequency column, and the frequencies by row when the last chosen column holds them
/// (T394; `None`: every row counts once).
pub(super) fn split_frequency<'a>(
    sheet: &Worksheet,
    columns: &'a [ColumnId],
    on: bool,
) -> Result<(&'a [ColumnId], Option<Vec<f64>>), AnalysisError> {
    if !on {
        return Ok((columns, None));
    }
    let Some((last, rest)) = columns.split_last() else {
        return Err(AnalysisError::BadOption("choose the frequency column last".into()));
    };
    let c = sheet.column(*last).ok_or(AnalysisError::NoSuchColumn(*last))?;
    let v = sheet.values_of(c).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))?.into_owned();
    Ok((rest, Some(v)))
}

/// How many times row `r` counts: once without frequencies; a missing, negative or fractional frequency is refused.
pub(super) fn count_of(counts: &Option<Vec<f64>>, r: usize) -> Result<usize, AnalysisError> {
    let Some(v) = counts else { return Ok(1) };
    let c = v.get(r).copied().unwrap_or(f64::NAN);
    if c >= 0.0 && c.fract() == 0.0 && c <= 1e6 {
        Ok(c as usize)
    } else {
        Err(AnalysisError::BadOption(format!(
            "row {}: the frequency must be a whole number of 0 or more (got {c})",
            r + 1
        )))
    }
}

/// The frequencies may not add up to more than a million rows.
pub(super) fn check_total(n: usize) -> Result<(), AnalysisError> {
    if n > 1_000_000 {
        return Err(AnalysisError::BadOption("the frequencies add up to more than 1,000,000 rows".into()));
    }
    Ok(())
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

pub(super) fn run(
    spec: &LifeDistSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    let censor = spec.censor.trim();
    if censor.is_empty() {
        return Err(AnalysisError::BadOption("give the value of the censor column that marks a censored case".into()));
    }
    let (columns, counts) = split_frequency(sheet, columns, spec.frequency)?;
    let [time_id, censor_id] = columns else {
        return Err(AnalysisError::BadOption(
            "the distribution overview takes two columns: the time and the censor column (and the frequency last)"
                .into(),
        ));
    };
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let time_col = column(*time_id)?;
    let censor_col = column(*censor_id)?;
    let times = sheet.values_of(time_col).ok_or_else(|| AnalysisError::NotNumeric(time_col.short_name.clone()))?;
    let n = time_col.data.len().max(censor_col.data.len());
    if n == 0 {
        return Err(AnalysisError::Empty(time_col.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &time_col.short_name, &[], n)?;
    let censor_number = censor.parse::<f64>().ok();
    let (mut t, mut c) = (Vec::new(), Vec::new());
    for row in first..=last {
        let v = times.get(row).copied().unwrap_or(f64::NAN);
        if v.is_nan() || cell_left_out(sheet, censor_col, row) {
            continue;
        }
        let Some(is_censored) = cell_equals(censor_col, row, censor, censor_number) else { continue };
        for _ in 0..count_of(&counts, row)? {
            t.push(v);
            c.push(is_censored);
        }
        check_total(t.len())?;
    }
    if spec.band && !(spec.confidence > 0.0 && spec.confidence < 1.0) {
        return Err(AnalysisError::BadOption("the confidence level must lie between 0 and 1".into()));
    }
    let fit = fit_right_censored(&t, &c, spec.dist).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let label = column_label(time_col);
    let units = time_col.units.clone();
    let k = fit.params.len() as f64;
    let mut table = ResultTable::new(&[
        "N",
        "Failures",
        "Censored",
        "Parameter 1",
        "Parameter 2",
        "Log-likelihood",
        "AIC",
        "Mean",
        "Median",
    ]);
    table.push_row(
        label.clone(),
        vec![
            fit.n as f64,
            fit.failures as f64,
            (fit.n - fit.failures) as f64,
            fit.params[0],
            fit.params.get(1).copied().unwrap_or(f64::NAN),
            fit.log_likelihood,
            2.0 * k - 2.0 * fit.log_likelihood,
            fit.mean,
            fit.median,
        ],
        vec![
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            String::new(),
            units.clone(),
            units.clone(),
        ],
    );
    let names = spec.dist.param_names();
    let params: Vec<String> = names.iter().zip(&fit.params).map(|(n, v)| format!("{n} {}", num(*v))).collect();
    let mut notes = vec![
        format!(
            "{label}: {} fit to {} cases ({} failures, {} right-censored): {}; log-likelihood {}, mean {}, median {}.",
            spec.dist.name(),
            fit.n,
            fit.failures,
            fit.n - fit.failures,
            params.join(", "),
            num(fit.log_likelihood),
            num(fit.mean),
            num(fit.median)
        ),
        "Maximum likelihood with right censoring; points at the modified Kaplan-Meier failure probabilities.".into(),
    ];
    if names.len() == 1 {
        notes.push("Parameter 2 is not used by the exponential distribution.".into());
    }
    let mut on_sheet = Vec::new();
    let mut graphs = Vec::new();
    if spec.graph {
        let positions = plotting_positions(&t, &c);
        let comment = format!("Distribution overview of {label}");
        let lo_t = t.iter().copied().fold(f64::INFINITY, f64::min);
        let hi_t = t.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let normal = spec.dist == LifeDist::Normal;
        // Curve times: from half the smallest time (or below the data for the normal) to past the largest.
        let (a, b) = if normal {
            let pad = 0.1 * (hi_t - lo_t).max(fit.params[1]);
            (lo_t - pad, hi_t + pad)
        } else {
            (lo_t * 0.5, hi_t * 1.1)
        };
        let curve: Vec<f64> = (0..=200)
            .map(|i| {
                let f = f64::from(i) / 200.0;
                if normal { a + (b - a) * f } else { a * (b / a).powf(f) }
            })
            .collect();
        let mut add_curve = |name: &str, xs: Vec<f64>, ys: Vec<f64>, extra: Option<(Vec<f64>, Vec<f64>)>| {
            let x = on_sheet.len();
            on_sheet.push(column_of("Time", &comment, Designation::X, xs));
            on_sheet.push(column_of(name, &comment, Designation::Y, ys));
            let mut plots = Vec::new();
            if let Some((px, py)) = extra {
                let x0 = on_sheet.len();
                on_sheet.push(column_of("Failure time", &comment, Designation::X, px));
                on_sheet.push(column_of(&format!("{name} (Kaplan-Meier)"), &comment, Designation::Y, py));
                plots.push(GraphPlot {
                    x: x0,
                    y: x0 + 1,
                    kind: PlotKind::Scatter,
                    label: label.clone(),
                    line_of: None,
                });
            }
            plots.push(GraphPlot {
                x,
                y: x + 1,
                kind: PlotKind::Line,
                label: format!("Fitted {}", spec.dist.name()),
                line_of: None,
            });
            plots
        };
        // Probability plot: percent on the distribution's own probability axis, the fitted line kept to the part of
        // it the axis can show (a probability axis has no 0 or 100).
        let (fit_x, fit_pct): (Vec<f64>, Vec<f64>) =
            curve.iter().map(|t| (*t, 100.0 * fit.cdf(*t))).filter(|(_, p)| (0.001..=99.999).contains(p)).unzip();
        let pts: (Vec<f64>, Vec<f64>) = positions.iter().map(|(t, f)| (*t, 100.0 * f)).unzip();
        let (x_scale, y_scale) = match spec.dist {
            LifeDist::Weibull | LifeDist::Exponential => (ScaleKind::Log10, ScaleKind::Weibull),
            LifeDist::Lognormal => (ScaleKind::Log10, ScaleKind::Probability),
            LifeDist::Normal => (ScaleKind::Linear, ScaleKind::Probability),
        };
        let x_title = if units.is_empty() { label.clone() } else { format!("{label} ({units})") };
        let graph = |plots: Vec<GraphPlot>, x_scale, y_scale, y_title: &str| XyGraph {
            plots,
            x_scale,
            y_scale,
            x_title: x_title.clone(),
            y_title: y_title.into(),
            look: Default::default(),
        };
        let plots = add_curve("Percent failed", fit_x, fit_pct, Some(pts));
        graphs.push(graph(plots, x_scale, y_scale, "Percent"));
        let plots = add_curve("Probability density", curve.clone(), curve.iter().map(|t| fit.pdf(*t)).collect(), None);
        graphs.push(graph(plots, ScaleKind::Linear, ScaleKind::Linear, "Probability density"));
        let surv: (Vec<f64>, Vec<f64>) = positions.iter().map(|(t, f)| (*t, 100.0 * (1.0 - f))).unzip();
        let plots = add_curve(
            "Percent surviving",
            curve.clone(),
            curve.iter().map(|t| 100.0 * fit.survival(*t)).collect(),
            Some(surv),
        );
        graphs.push(graph(plots, ScaleKind::Linear, ScaleKind::Linear, "Percent surviving"));
        let plots = add_curve("Hazard rate", curve.clone(), curve.iter().map(|t| fit.hazard(*t)).collect(), None);
        graphs.push(graph(plots, ScaleKind::Linear, ScaleKind::Linear, "Hazard rate"));
        if spec.band {
            // The limits (T366) at the probabilities of the fitted curve: X the limit time, Y the percent failed.
            let probs: Vec<f64> =
                curve.iter().map(|&t| fit.cdf(t)).filter(|p| (0.001..=99.999).contains(&(100.0 * p))).collect();
            match percentile_limits(&t, &c, spec.dist, &probs, spec.confidence) {
                Some(limits) => {
                    let log_axis = x_scale_is_log(spec.dist);
                    let keep = |v: f64| v.is_finite() && (!log_axis || v > 0.0);
                    let pct = num(100.0 * spec.confidence);
                    let pairs: Vec<(f64, f64, f64)> = limits
                        .iter()
                        .zip(&probs)
                        .map(|(&(lo, hi), &p)| (lo, hi, 100.0 * p))
                        .filter(|&(lo, hi, _)| keep(lo) && keep(hi))
                        .collect();
                    let band_comment = format!("Confidence limits of {label}");
                    let lower_x: Vec<f64> = pairs.iter().map(|q| q.0).collect();
                    let upper_x: Vec<f64> = pairs.iter().map(|q| q.1).collect();
                    let pcts: Vec<f64> = pairs.iter().map(|q| q.2).collect();
                    let x_lo = on_sheet.len();
                    on_sheet.push(column_of(&format!("Lower limit ({pct}%)"), &band_comment, Designation::X, lower_x));
                    on_sheet.push(column_of(
                        "Percent failed (lower limit)",
                        &band_comment,
                        Designation::Y,
                        pcts.clone(),
                    ));
                    let x_hi = on_sheet.len();
                    on_sheet.push(column_of(&format!("Upper limit ({pct}%)"), &band_comment, Designation::X, upper_x));
                    on_sheet.push(column_of("Percent failed (upper limit)", &band_comment, Designation::Y, pcts));
                    let fitted = graphs[0].plots.len() - 1;
                    let first_band = graphs[0].plots.len();
                    for x in [x_lo, x_hi] {
                        graphs[0].plots.push(GraphPlot {
                            x,
                            y: x + 1,
                            kind: PlotKind::Line,
                            label: format!("{pct}% limits"),
                            line_of: Some(fitted),
                        });
                    }
                    graphs[0].look.dotted = (first_band..graphs[0].plots.len()).collect();
                    let scale = if spec.dist == LifeDist::Normal { "time" } else { "log time" };
                    notes.push(format!(
                        "Confidence limits of the percentile times at {pct}%: normal approximation on the {scale}, dotted on the probability plot."
                    ));
                }
                None => notes.push("The confidence limits could not be calculated.".into()),
            }
        }
    }
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Data".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(vec![label]),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet_cols.len();
    sheet_cols.extend(on_sheet);
    let (graph, more_graphs) = if graphs.is_empty() {
        (None, Vec::new())
    } else {
        let first = graphs.remove(0);
        (Some(first), graphs)
    };
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs }.shift_graphs(shift))
}

pub(super) fn run_regression(
    spec: &LifeRegressionSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    let censor = spec.censor.trim();
    if censor.is_empty() && !spec.windows {
        return Err(AnalysisError::BadOption("give the value of the censor column that marks a censored case".into()));
    }
    let (columns, counts) = split_frequency(sheet, columns, spec.frequency)?;
    if columns.len() < 3 {
        return Err(AnalysisError::BadOption(if spec.windows {
            "life-data regression with failure windows takes the covariate column(s), then the start and the end of each window (and the frequency last)".into()
        } else {
            "life-data regression takes the covariate column(s), then the time and the censor column (and the frequency last)".into()
        }));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let k = columns.len() - 2;
    let xcs: Vec<&Column> = columns[..k].iter().map(|id| column(*id)).collect::<Result<_, _>>()?;
    let tc = column(columns[k])?;
    let cc = column(columns[k + 1])?;
    let t_all = read(tc)?;
    let n = xcs.iter().map(|c| c.data.len()).chain([t_all.len(), cc.data.len()]).max().unwrap_or(0);
    if n == 0 {
        return Err(AnalysisError::Empty(tc.short_name.clone()));
    }
    // Text covariates become indicator columns (T516).
    let (names, x_all, baselines) = design(sheet, &xcs, n, &spec.reference, &spec.as_factor, &spec.interactions)?;
    let k = names.len();
    let graph_column = if spec.graph { graph_against_index(&spec.graph_against, &xcs, &names)? } else { 0 };
    let (first, last) = resolve_rows(rows, &tc.short_name, &[], n)?;
    let censor_number = censor.parse::<f64>().ok();
    let (mut x, mut t, mut failed, mut obs) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    // With failure windows the "censor" column is the end of each window (T515).
    let ends = if spec.windows { read(cc)? } else { Vec::new() };
    for r in first..=last {
        let row: Vec<f64> = x_all.iter().map(|c| c.get(r).copied().unwrap_or(f64::NAN)).collect();
        if spec.windows {
            let a = t_all.get(r).copied().unwrap_or(f64::NAN);
            let b = ends.get(r).copied().unwrap_or(f64::NAN);
            if (a.is_nan() && b.is_nan()) || row.iter().any(|v| !v.is_finite()) {
                continue;
            }
            let Some(o) = Obs::from_columns(a, b) else {
                return Err(AnalysisError::BadOption(format!("row {}: the start {a} is after the end {b}", r + 1)));
            };
            for _ in 0..count_of(&counts, r)? {
                x.push(row.clone());
                obs.push(o);
            }
            check_total(obs.len())?;
            continue;
        }
        let v = t_all.get(r).copied().unwrap_or(f64::NAN);
        if !v.is_finite() || row.iter().any(|a| !a.is_finite()) || cell_left_out(sheet, cc, r) {
            continue;
        }
        let Some(is_censored) = cell_equals(cc, r, censor, censor_number) else { continue };
        for _ in 0..count_of(&counts, r)? {
            x.push(row.clone());
            t.push(v);
            failed.push(!is_censored);
        }
        check_total(t.len())?;
    }
    // A covariate chosen for the graph must vary; the first one keeps its graph as before (T509).
    if spec.graph && !spec.graph_against.trim().is_empty() && k > 0 && !x.is_empty() {
        let j = graph_column;
        let (lo, hi) = x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), r| (l.min(r[j]), h.max(r[j])));
        if hi.partial_cmp(&lo) != Some(std::cmp::Ordering::Greater) {
            return Err(AnalysisError::BadOption(format!(
                "{} is the same in every row used, so there is nothing to graph the lives against",
                names[j]
            )));
        }
    }
    if spec.percentiles.iter().any(|p| !(*p > 0.0 && *p < 1.0)) {
        return Err(AnalysisError::BadOption("the percentiles must lie between 0 and 100 percent".into()));
    }
    if !(spec.confidence > 0.0 && spec.confidence < 1.0) {
        return Err(AnalysisError::BadOption("the confidence level must lie between 0 and 1".into()));
    }
    if let Some(at) = spec.at.iter().chain(&spec.also_at).find(|at| at.len() != k) {
        return Err(AnalysisError::BadOption(format!(
            "give one value per covariate for the percentiles ({k}, got {})",
            at.len()
        )));
    }
    let fit = if spec.windows {
        calc::lifereg::life_regression_arbitrary(&x, &obs, spec.dist)
    } else {
        calc::lifereg::life_regression(&x, &t, &failed, spec.dist)
    }
    .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let mut table = ResultTable::new(&["Coefficient", "Standard error", "z", "Prob>|z|"]);
    table.push_row(
        "Intercept".into(),
        vec![fit.coefficients[0], fit.se[0], fit.z[0], fit.p[0]],
        vec![String::new(); 4],
    );
    for (i, name) in names.iter().enumerate() {
        table.push_row(
            name.clone(),
            vec![fit.coefficients[i + 1], fit.se[i + 1], fit.z[i + 1], fit.p[i + 1]],
            vec![String::new(); 4],
        );
    }
    table.push_row("Scale (sigma)".into(), vec![fit.scale, fit.scale_se, f64::NAN, f64::NAN], vec![String::new(); 4]);
    let free = fit.coefficients.len() + usize::from(spec.dist != LifeDist::Exponential);
    let mut notes = vec![format!(
        "{} accelerated failure time model of ln {} on {} covariate(s): {} rows, {} failures; log-likelihood {}, AIC {}.",
        spec.dist.name(),
        column_label(tc),
        k,
        fit.n,
        fit.failures,
        num(fit.log_likelihood),
        num(2.0 * free as f64 - 2.0 * fit.log_likelihood)
    )];
    notes.extend(baseline_note(&baselines));
    notes.push(match spec.dist {
        LifeDist::Weibull => format!(
            "Coefficients act on log time (exp(b) multiplies the life); Weibull shape = 1 / scale = {}.",
            num(1.0 / fit.scale)
        ),
        LifeDist::Exponential => {
            "Coefficients act on log time (exp(b) multiplies the mean life); the scale is fixed at 1.".into()
        }
        _ => "Coefficients act on log time (exp(b) multiplies the median life).".into(),
    });
    if spec.windows {
        let [exact, right, left, interval] = censoring_counts(&obs);
        notes.push(format!(
            "Failure windows from {} to {}: {exact} exact, {right} right-, {left} left-, {interval} interval-censored rows.",
            column_label(tc),
            column_label(cc)
        ));
    }
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Term".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    // At the given covariates, else at their means over the rows used (T437), then at each further setting (T504).
    let first = spec
        .at
        .clone()
        .unwrap_or_else(|| (0..k).map(|j| x.iter().map(|r| r[j]).sum::<f64>() / x.len() as f64).collect());
    let settings: Vec<(Vec<f64>, bool)> =
        std::iter::once((first, spec.at.is_some())).chain(spec.also_at.iter().map(|a| (a.clone(), true))).collect();
    let several = settings.len() > 1;
    for (s, (at, given)) in settings.into_iter().enumerate() {
        if spec.percentiles.is_empty() {
            break;
        }
        let suffix = if several { format!(" ({})", s + 1) } else { String::new() };
        let pct = num(100.0 * spec.confidence);
        let q: Vec<calc::lifereg::Percentile> =
            spec.percentiles.iter().map(|p| fit.percentile(&at, *p, spec.confidence)).collect();
        let place: Vec<String> = names.iter().zip(&at).map(|(c, v)| format!("{c} = {}", num(*v))).collect();
        let place = if place.is_empty() { "no covariates".to_string() } else { place.join(", ") };
        let comment = format!("Percentile life at {place} ({})", if given { "given" } else { "the covariate means" });
        sheet_cols.push(column_of(
            &format!("Percent{suffix}"),
            &comment,
            Designation::X,
            q.iter().map(|v| 100.0 * v.p).collect(),
        ));
        sheet_cols.push(column_of(
            &format!("Percentile life{suffix}"),
            &comment,
            Designation::Y,
            q.iter().map(|v| v.estimate).collect(),
        ));
        sheet_cols.push(column_of(
            &format!("Lower {pct}%{suffix}"),
            &comment,
            Designation::Y,
            q.iter().map(|v| v.lower).collect(),
        ));
        sheet_cols.push(column_of(
            &format!("Upper {pct}%{suffix}"),
            &comment,
            Designation::Y,
            q.iter().map(|v| v.upper).collect(),
        ));
        let list: Vec<String> = q
            .iter()
            .map(|v| format!("{} %: {} ({} to {})", num(100.0 * v.p), num(v.estimate), num(v.lower), num(v.upper)))
            .collect();
        notes.push(format!(
            "Percentile life at {place} ({}), {pct} % intervals from the delta method on log time: {}.",
            if given { "given" } else { "the covariate means" },
            list.join("; ")
        ));
    }
    // T532: the residuals of each case used, and their probability plot.
    let mut residual_graph = None;
    if spec.residuals || spec.residual_plot {
        if spec.windows {
            notes.push("Residuals are written for time and censor data only, not for failure windows.".into());
        } else {
            let r = fit.residuals(&x, &t);
            if spec.residuals {
                let comment = "Residuals";
                sheet_cols.push(column_of("Case time", comment, Designation::X, t.clone()));
                sheet_cols.push(column_of(
                    "Standardized residual",
                    comment,
                    Designation::Y,
                    r.iter().map(|v| v.0).collect(),
                ));
                sheet_cols.push(column_of(
                    "Cox-Snell residual",
                    comment,
                    Designation::Y,
                    r.iter().map(|v| v.1).collect(),
                ));
                sheet_cols.push(column_of(
                    "Censored",
                    comment,
                    Designation::Y,
                    failed.iter().map(|f| f64::from(u8::from(!f))).collect(),
                ));
                notes.push(format!(
                    "Residuals per case: standardized (ln t - x'b) / scale, Cox-Snell -ln S0 of it ({}); censored cases give censored residuals.",
                    if spec.dist == LifeDist::Lognormal { "S0 = 1 - Phi" } else { "S0 = exp(-exp(e))" }
                ));
            }
            if spec.residual_plot {
                let cs: Vec<f64> = r.iter().map(|v| v.1).collect();
                residual_graph = cox_snell_plot(&cs, &failed, &mut sheet_cols, &mut notes);
            }
        }
    }
    // T509: the percentile lives against one covariate (the first unless chosen), the others at their means.
    let mut graph = None;
    if spec.graph && k > 0 && !spec.percentiles.is_empty() {
        let j = graph_column;
        let means: Vec<f64> = (0..k).map(|c| x.iter().map(|r| r[c]).sum::<f64>() / x.len() as f64).collect();
        let (lo, hi) = x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), r| (l.min(r[j]), h.max(r[j])));
        let steps = 40;
        let grid: Vec<f64> = (0..=steps).map(|i| lo + (hi - lo) * f64::from(i) / f64::from(steps)).collect();
        let name = names[j].clone();
        let comment = if j == 0 {
            "Percentile life against the first covariate (the others at their means)".to_string()
        } else {
            format!("Percentile life against {name} (the others at their means)")
        };
        let comment = comment.as_str();
        let gx = sheet_cols.len();
        sheet_cols.push(column_of(&name, comment, Designation::X, grid.clone()));
        let pct = num(100.0 * spec.confidence);
        let mut plots = Vec::new();
        let mut dotted = Vec::new();
        for p in &spec.percentiles {
            let q: Vec<calc::lifereg::Percentile> = grid
                .iter()
                .map(|v| {
                    let mut at = means.clone();
                    at[j] = *v;
                    fit.percentile(&at, *p, spec.confidence)
                })
                .collect();
            let label = format!("{} % life", num(100.0 * p));
            let y = sheet_cols.len();
            sheet_cols.push(column_of(&label, comment, Designation::Y, q.iter().map(|v| v.estimate).collect()));
            let main = plots.len();
            plots.push(GraphPlot { x: gx, y, kind: PlotKind::Line, label: label.clone(), line_of: None });
            for (side, values) in [
                ("lower", q.iter().map(|v| v.lower).collect::<Vec<_>>()),
                ("upper", q.iter().map(|v| v.upper).collect()),
            ] {
                let c = sheet_cols.len();
                sheet_cols.push(column_of(&format!("{label} {pct}% {side}"), comment, Designation::Y, values));
                dotted.push(plots.len());
                plots.push(GraphPlot {
                    x: gx,
                    y: c,
                    kind: PlotKind::Line,
                    label: format!("{label} {pct}% {side}"),
                    line_of: Some(main),
                });
            }
        }
        notes.push(format!(
            "The graph draws the percentile lives against {name} from {} to {} with the other covariates at their means, \
             their {pct} % intervals dotted.",
            num(lo),
            num(hi)
        ));
        graph = Some(XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Log10,
            x_title: name,
            y_title: format!("Percentile life of {}", column_label(tc)),
            look: super::dist::Look { dotted, ..Default::default() },
        });
    }
    // The residual plot goes to the graph slot when the percentile graph is not drawn, else after it.
    let (graph, more_graphs) = match (graph, residual_graph) {
        (None, residual) => (residual, Vec::new()),
        (graph, None) => (graph, Vec::new()),
        (graph, Some(residual)) => (graph, vec![residual]),
    };
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs })
}

/// T532: the probability plot of the Cox-Snell residuals `cs` (`-ln S0` of each case). If the model fits they are
/// an exponential sample with mean 1, so the points lie on that line. Censored cases count in the plotting
/// positions but get no point. Columns go on `sheet_cols`; `None` with a note when no residual can be plotted.
fn cox_snell_plot(
    cs: &[f64],
    failed: &[bool],
    sheet_cols: &mut Vec<SheetColumn>,
    notes: &mut Vec<String>,
) -> Option<XyGraph> {
    let censored: Vec<bool> = failed.iter().map(|f| !f).collect();
    let positions: Vec<(f64, f64)> =
        plotting_positions(cs, &censored).into_iter().filter(|(r, _)| r.is_finite() && *r > 0.0).collect();
    let positive: Vec<f64> = cs.iter().copied().filter(|v| v.is_finite() && *v > 0.0).collect();
    if positions.is_empty() {
        notes.push("No Cox-Snell residual is a failure that can be plotted, so there is no probability plot.".into());
        return None;
    }
    let comment = "Probability plot of the Cox-Snell residuals";
    // The exponential (mean 1) line from half the smallest residual to 1.1 times the largest, as a curve.
    let lo = 0.5 * positive.iter().copied().fold(f64::INFINITY, f64::min);
    let hi = 1.1 * positive.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let (line_x, line_pct): (Vec<f64>, Vec<f64>) = (0..=100)
        .map(|i| lo * (hi / lo).powf(f64::from(i) / 100.0))
        .map(|x| (x, 100.0 * (1.0 - (-x).exp())))
        .filter(|(_, p)| (0.001..=99.999).contains(p))
        .unzip();
    let px = sheet_cols.len();
    sheet_cols.push(column_of(
        "Cox-Snell residual",
        comment,
        Designation::X,
        positions.iter().map(|(r, _)| *r).collect(),
    ));
    sheet_cols.push(column_of("Percent", comment, Designation::Y, positions.iter().map(|(_, f)| 100.0 * f).collect()));
    let lx = sheet_cols.len();
    sheet_cols.push(column_of("Exponential (1)", comment, Designation::X, line_x));
    sheet_cols.push(column_of("Expected percent", comment, Designation::Y, line_pct));
    notes.push(
        "Probability plot of the Cox-Snell residuals: points on the line mean that the model fits; censored cases \
         count in the plotting positions but have no point."
            .into(),
    );
    Some(XyGraph {
        plots: vec![
            GraphPlot { x: px, y: px + 1, kind: PlotKind::Scatter, label: "Cox-Snell residuals".into(), line_of: None },
            GraphPlot { x: lx, y: lx + 1, kind: PlotKind::Line, label: "Exponential, mean 1".into(), line_of: None },
        ],
        x_scale: ScaleKind::Log10,
        y_scale: ScaleKind::Weibull,
        x_title: "Cox-Snell residual".into(),
        y_title: "Percent".into(),
        look: Default::default(),
    })
}

pub(super) fn run_cox(
    spec: &CoxSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    let censor = spec.censor.trim();
    if censor.is_empty() {
        return Err(AnalysisError::BadOption("give the value of the censor column that marks a censored case".into()));
    }
    let (columns, counts) = split_frequency(sheet, columns, spec.frequency)?;
    let extra = 2 + usize::from(spec.strata);
    if columns.len() < extra + 1 {
        return Err(AnalysisError::BadOption(
            "Cox regression takes the covariate column(s), then the time and the censor column (then the strata, and the frequency last)"
                .into(),
        ));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let k = columns.len() - extra;
    let sc = if spec.strata { Some(column(columns[k + 2])?) } else { None };
    // The number of design columns (text covariates count once per level after the first, T516).
    let width = {
        let n = columns.iter().filter_map(|id| sheet.column(*id)).map(|c| c.data.len()).max().unwrap_or(0);
        let xcs: Vec<&Column> = columns[..k].iter().filter_map(|id| sheet.column(*id)).collect();
        design(sheet, &xcs, n, &spec.reference, &spec.as_factor, &spec.interactions)
            .map(|(names, _, _)| names.len())
            .unwrap_or(k)
    };
    if let Some(at) = &spec.at
        && at.len() != width
    {
        return Err(AnalysisError::BadOption(format!(
            "give one value per covariate for the survival curve ({width}, got {})",
            at.len()
        )));
    }
    let xcs: Vec<&Column> = columns[..k].iter().map(|id| column(*id)).collect::<Result<_, _>>()?;
    let tc = column(columns[k])?;
    let cc = column(columns[k + 1])?;
    let t_all = read(tc)?;
    let n = xcs.iter().map(|c| c.data.len()).chain([t_all.len(), cc.data.len()]).max().unwrap_or(0);
    if n == 0 {
        return Err(AnalysisError::Empty(tc.short_name.clone()));
    }
    // Text covariates become indicator columns (T516).
    let (cov_names, x_all, baselines) = design(sheet, &xcs, n, &spec.reference, &spec.as_factor, &spec.interactions)?;
    let k = cov_names.len();
    let (first, last) = resolve_rows(rows, &tc.short_name, &[], n)?;
    let censor_number = censor.parse::<f64>().ok();
    let (mut x, mut t, mut failed, mut labels) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let mut source_rows = Vec::new();
    for r in first..=last {
        let row: Vec<f64> = x_all.iter().map(|c| c.get(r).copied().unwrap_or(f64::NAN)).collect();
        let v = t_all.get(r).copied().unwrap_or(f64::NAN);
        if !v.is_finite() || row.iter().any(|a| !a.is_finite()) || cell_left_out(sheet, cc, r) {
            continue;
        }
        let Some(is_censored) = cell_equals(cc, r, censor, censor_number) else { continue };
        // A row without a stratum (or a masked one) is left out.
        let label = match sc {
            Some(s) if cell_left_out(sheet, s, r) => continue,
            Some(s) => match super::survival::group_cell(s, r) {
                Some(l) => l,
                None => continue,
            },
            None => String::new(),
        };
        for _ in 0..count_of(&counts, r)? {
            x.push(row.clone());
            t.push(v);
            failed.push(!is_censored);
            labels.push(label.clone());
            source_rows.push((r + 1) as f64);
        }
        check_total(t.len())?;
    }
    // Strata in the order of their labels (numbers by value, otherwise as text).
    let mut names: Vec<String> = labels.clone();
    names.sort();
    names.dedup();
    if names.iter().all(|l| l.parse::<f64>().is_ok()) {
        names.sort_by(|a, b| a.parse::<f64>().unwrap_or(0.0).total_cmp(&b.parse::<f64>().unwrap_or(0.0)));
    }
    let stratum: std::collections::HashMap<&str, usize> =
        names.iter().enumerate().map(|(i, n)| (n.as_str(), i)).collect();
    let strata: Vec<usize> = labels.iter().map(|l| stratum[l.as_str()]).collect();
    let ties = if spec.efron { calc::cox::Ties::Efron } else { calc::cox::Ties::Breslow };
    // Stopped where Origin's `phm_Cox` stops, so that the numbers are Origin's.
    let tolerance = calc::cox::ORIGIN_TOLERANCE;
    let fit = calc::cox::cox_to_tolerance(&x, &t, &failed, &strata, spec.confidence, ties, tolerance)
        .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let pct = num(100.0 * spec.confidence);
    let low = format!("HR lower {pct}%");
    let high = format!("HR upper {pct}%");
    let mut table = ResultTable::new(&["Coefficient", "Standard error", "z", "Prob>|z|", "Hazard ratio", &low, &high]);
    for (i, name) in cov_names.iter().enumerate() {
        table.push_row(
            name.clone(),
            vec![
                fit.coefficients[i],
                fit.se[i],
                fit.z[i],
                fit.p[i],
                fit.hazard_ratio[i],
                fit.hr_low[i],
                fit.hr_high[i],
            ],
            vec![String::new(); 7],
        );
    }
    let mut notes = vec![
        format!(
            "Cox proportional hazards ({} ties) of {} on {k} covariate(s): {} cases, {} events; log-likelihood {} (null {}).",
            if spec.efron { "Efron" } else { "Breslow" },
            column_label(tc),
            fit.n,
            fit.events,
            num(fit.log_likelihood),
            num(fit.log_likelihood_null)
        ),
        format!(
            "Tests of all coefficients = 0 ({k} df): likelihood ratio {} (Prob {}), Wald {} (Prob {}), score {} (Prob {}).",
            num(fit.lr.0),
            num(fit.lr.1),
            num(fit.wald.0),
            num(fit.wald.1),
            num(fit.score.0),
            num(fit.score.1)
        ),
    ];
    notes.extend(baseline_note(&baselines));
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Covariate".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    if let Some(s) = sc {
        notes.push(format!(
            "Stratified by {} ({} strata: {}): risk sets and baselines within each stratum, shared coefficients.",
            column_label(s),
            names.len(),
            names.join(", ")
        ));
    }
    // The covariance and correlation matrices of the coefficients, one row and column per covariate, as Origin's report.
    for (j, name) in cov_names.iter().enumerate() {
        let column = fit.cov.iter().map(|row| row[j]).collect();
        sheet_cols.push(column_of(&format!("Covariance {name}"), "Covariance matrix", Designation::Y, column));
    }
    for (j, name) in cov_names.iter().enumerate() {
        let column = fit.cov.iter().enumerate().map(|(i, row)| row[j] / (fit.cov[i][i] * fit.cov[j][j]).sqrt());
        let column = column.collect();
        sheet_cols.push(column_of(&format!("Correlation {name}"), "Correlation matrix", Designation::Y, column));
    }
    let shift = sheet_cols.len();
    // The survival at the covariate means as steps: flat until each failure time, then down; a curve per stratum.
    let mut plots = Vec::new();
    for (i, (times, survival)) in fit.curves.iter().enumerate() {
        let (mut sx, mut sy) = (vec![0.0], vec![1.0]);
        let mut prev = 1.0;
        for (tk, s) in times.iter().zip(survival) {
            sx.extend([*tk, *tk]);
            sy.extend([prev, *s]);
            prev = *s;
        }
        let comment = if spec.efron {
            "Baseline survival at the covariate means (Efron)"
        } else {
            "Baseline survival at the covariate means (Breslow)"
        };
        let x0 = sheet_cols.len() - shift;
        let (time_name, surv_name, label) = match sc {
            Some(_) => {
                let n = names.get(i).cloned().unwrap_or_default();
                (format!("Time ({n})"), format!("Survival at the means ({n})"), format!("Stratum {n}"))
            }
            None => {
                ("Time".to_string(), "Survival at the means".to_string(), "Survival at the covariate means".to_string())
            }
        };
        sheet_cols.push(column_of(&time_name, comment, Designation::X, sx));
        sheet_cols.push(column_of(&surv_name, comment, Designation::Y, sy));
        plots.push(GraphPlot { x: x0, y: x0 + 1, kind: PlotKind::Line, label, line_of: None });
    }
    // The survival at the given covariates (T457), a curve per stratum beside the ones at the means.
    if let Some(at) = &spec.at {
        let place: Vec<String> = cov_names.iter().zip(at).map(|(c, v)| format!("{c} = {}", num(*v))).collect();
        let place = place.join(", ");
        for (i, (times, survival)) in fit.survival_at(at).iter().enumerate() {
            let (mut sx, mut sy) = (vec![0.0], vec![1.0]);
            let mut prev = 1.0;
            for (tk, s) in times.iter().zip(survival) {
                sx.extend([*tk, *tk]);
                sy.extend([prev, *s]);
                prev = *s;
            }
            let tail = match sc {
                Some(_) => format!(" ({})", names.get(i).cloned().unwrap_or_default()),
                None => String::new(),
            };
            let comment = format!("Survival at {place}");
            let x0 = sheet_cols.len() - shift;
            sheet_cols.push(column_of(&format!("Time at the values{tail}"), &comment, Designation::X, sx));
            sheet_cols.push(column_of(&format!("Survival at the values{tail}"), &comment, Designation::Y, sy));
            plots.push(GraphPlot {
                x: x0,
                y: x0 + 1,
                kind: PlotKind::Line,
                label: format!("{place}{tail}"),
                line_of: None,
            });
        }
        notes.push(format!(
            "The graph adds the survival at {place}: the curve at the means to the power exp((x - mean)'b)."
        ));
    }
    let mut ph_graphs: Vec<XyGraph> = Vec::new();
    if spec.ph_test {
        let test = fit.ph_test_with(spec.ph_transform);
        let scale = match spec.ph_transform {
            calc::cox::PhTransform::Rank => "the rank of the failure time",
            calc::cox::PhTransform::Km => "1 - the Kaplan-Meier estimate before the failure time",
            calc::cox::PhTransform::Identity => "the failure time",
            calc::cox::PhTransform::Log => "the log of the failure time",
        };
        let each: Vec<String> = cov_names
            .iter()
            .zip(&test.per_covariate)
            .map(|(c, (stat, p))| format!("{c} chi-square {} (Prob {})", num(*stat), num(*p)))
            .collect();
        notes.push(format!(
            "Proportional hazards (Grambsch-Therneau, scaled Schoenfeld residuals against {scale}): {}; global chi-square {} ({k} df, Prob {}).",
            each.join("; "),
            num(test.global.0),
            num(test.global.1)
        ));
        if spec.ph_graph {
            let scale_title = match spec.ph_transform {
                calc::cox::PhTransform::Rank => "Rank of failure time",
                calc::cox::PhTransform::Km => "1 - KM",
                calc::cox::PhTransform::Identity => "Failure time",
                calc::cox::PhTransform::Log => "ln failure time",
            };
            let g = fit.ph_times(spec.ph_transform);
            let scaled = fit.scaled_schoenfeld();
            let lines: Vec<Option<(f64, f64)>> = (0..k)
                .map(|j| {
                    let s: Vec<f64> = scaled.iter().map(|r| r[j]).collect();
                    calc::cox::least_squares_line(&g, &s)
                })
                .collect();
            if lines.iter().all(Option::is_some) {
                ph_graphs = ph_residual_graphs(
                    &mut sheet_cols,
                    shift,
                    &g,
                    &scaled,
                    &fit.coefficients,
                    &lines,
                    &cov_names,
                    scale_title,
                );
                notes.push(format!(
                    "The residual graphs draw b + d V r of each failure against {scale}, with its least-squares line and the coefficient dotted; a slope means that the hazard ratio changes with time."
                ));
            } else {
                let reason = if g.iter().any(|v| !v.is_finite()) {
                    "a failure has a value on that time scale that is not finite, such as the log of a time of 0 or less"
                } else {
                    "fewer than two failures, or no spread in that time scale"
                };
                notes.push(format!(
                    "No residual graphs: the residuals cannot be fitted by a line against {scale} ({reason})."
                ));
            }
        }
    }
    // Residuals (T457): per case and per failure, on the sheet.
    if spec.residuals {
        let comment = "Cox residuals";
        sheet_cols.push(column_of("Row", comment, Designation::X, source_rows.clone()));
        sheet_cols.push(column_of("Case time", comment, Designation::Y, t.clone()));
        sheet_cols.push(column_of("Martingale residual", comment, Designation::Y, fit.martingale.clone()));
        sheet_cols.push(column_of("Deviance residual", comment, Designation::Y, fit.deviance.clone()));
        sheet_cols.push(column_of(
            "Failure row",
            "Schoenfeld residuals",
            Designation::X,
            fit.schoenfeld.iter().map(|(c, _)| source_rows[*c]).collect(),
        ));
        sheet_cols.push(column_of(
            "Failure time",
            "Schoenfeld residuals",
            Designation::Y,
            fit.schoenfeld.iter().map(|(c, _)| t[*c]).collect(),
        ));
        for (j, c) in cov_names.iter().enumerate() {
            sheet_cols.push(column_of(
                &format!("Schoenfeld {c}"),
                "Schoenfeld residuals",
                Designation::Y,
                fit.schoenfeld.iter().map(|(_, r)| r[j]).collect(),
            ));
        }
        notes.push(
            "Residuals: martingale d - H0(t) exp(x'b), deviance sign(M) sqrt(-2 (M + d ln(d - M))) per case; Schoenfeld x - the risk-set mean of x per failure.".to_string(),
        );
    }
    // The survival graph first, then the residual graphs (T503): the first one is the graph, the rest more graphs.
    let mut graphs: Vec<XyGraph> = spec
        .graph
        .then(|| XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: column_label(tc),
            y_title: "Survival".into(),
            look: Default::default(),
        })
        .into_iter()
        .collect();
    graphs.extend(ph_graphs);
    let (graph, more_graphs) = if graphs.is_empty() {
        (None, Vec::new())
    } else {
        let first = graphs.remove(0);
        (Some(first), graphs)
    };
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs }.shift_graphs(shift))
}

/// The scaled Schoenfeld residuals of each covariate against the time scale `g` (T503), one graph per covariate: the
/// residuals as points, their least-squares line and the coefficient as a dotted line. The time scale and the residuals
/// go to the sheet as columns (the line and the coefficient at the least and the largest `g`); the positions are those
/// of `run_cox`, relative to `shift`.
#[allow(clippy::too_many_arguments)]
fn ph_residual_graphs(
    sheet_cols: &mut Vec<SheetColumn>,
    shift: usize,
    g: &[f64],
    scaled: &[Vec<f64>],
    coefficients: &[f64],
    lines: &[Option<(f64, f64)>],
    names: &[String],
    scale_title: &str,
) -> Vec<XyGraph> {
    let comment = "Scaled Schoenfeld residuals";
    let gx = sheet_cols.len() - shift;
    sheet_cols.push(column_of(scale_title, comment, Designation::X, g.to_vec()));
    let mut residual_columns = Vec::new();
    for (j, c) in names.iter().enumerate() {
        residual_columns.push(sheet_cols.len() - shift);
        sheet_cols.push(column_of(
            &format!("Scaled Schoenfeld {c}"),
            comment,
            Designation::Y,
            scaled.iter().map(|r| r[j]).collect(),
        ));
    }
    let (lo, hi) = g.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
    let ends = sheet_cols.len() - shift;
    sheet_cols.push(column_of(scale_title, "Ends of the lines and the coefficients", Designation::X, vec![lo, hi]));
    let mut graphs = Vec::new();
    for (j, c) in names.iter().enumerate() {
        let (slope, intercept) = lines[j].expect("every covariate has a line");
        let line = sheet_cols.len() - shift;
        sheet_cols.push(column_of(
            &format!("Line {c}"),
            "Least-squares line of the scaled residuals",
            Designation::Y,
            vec![slope * lo + intercept, slope * hi + intercept],
        ));
        let coefficient = sheet_cols.len() - shift;
        sheet_cols.push(column_of(
            &format!("Coefficient {c}"),
            "Coefficient of the covariate",
            Designation::Y,
            vec![coefficients[j], coefficients[j]],
        ));
        let plots = vec![
            GraphPlot {
                x: gx,
                y: residual_columns[j],
                kind: PlotKind::Scatter,
                label: format!("Scaled {c}"),
                line_of: None,
            },
            GraphPlot { x: ends, y: line, kind: PlotKind::Line, label: format!("Line {c}"), line_of: None },
            GraphPlot {
                x: ends,
                y: coefficient,
                kind: PlotKind::Line,
                label: format!("Coefficient {c}"),
                line_of: None,
            },
        ];
        graphs.push(XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: scale_title.to_string(),
            y_title: format!("Beta(t) for {c}"),
            look: super::dist::Look {
                dotted: vec![2],
                title: Some(format!("Scaled Schoenfeld residuals: {c}")),
                ..Default::default()
            },
        });
    }
    graphs
}

/// The failure windows of the start and end columns (T384), each row as often as its frequency, and the label
/// "start to end".
fn failure_windows(
    sheet: &Worksheet,
    columns: &[ColumnId],
    counts: &Option<Vec<f64>>,
    rows: RowRange,
    what: &str,
) -> Result<(Vec<Obs>, String), AnalysisError> {
    let [start_id, end_id] = columns else {
        return Err(AnalysisError::BadOption(format!(
            "{what} takes two columns: the start and the end of each failure window"
        )));
    };
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let sc = column(*start_id)?;
    let ec = column(*end_id)?;
    let read = |c: &Column| -> Result<Vec<f64>, AnalysisError> {
        sheet.values_of(c).map(|v| v.into_owned()).ok_or_else(|| AnalysisError::NotNumeric(c.short_name.clone()))
    };
    let starts = read(sc)?;
    let ends = read(ec)?;
    let n = starts.len().max(ends.len());
    if n == 0 {
        return Err(AnalysisError::Empty(sc.short_name.clone()));
    }
    let (first, last) = resolve_rows(rows, &sc.short_name, &[], n)?;
    let mut obs = Vec::new();
    for r in first..=last {
        let a = starts.get(r).copied().unwrap_or(f64::NAN);
        let b = ends.get(r).copied().unwrap_or(f64::NAN);
        if a.is_nan() && b.is_nan() {
            continue;
        }
        match Obs::from_columns(a, b) {
            Some(o) => {
                for _ in 0..count_of(counts, r)? {
                    obs.push(o);
                }
                check_total(obs.len())?;
            }
            None => {
                return Err(AnalysisError::BadOption(format!("row {}: the start {a} is after the end {b}", r + 1)));
            }
        }
    }
    Ok((obs, format!("{} to {}", column_label(sc), column_label(ec))))
}

/// The counts of exact, right-, left- and interval-censored rows.
fn censoring_counts(obs: &[Obs]) -> [f64; 4] {
    let count = |f: fn(&Obs) -> bool| obs.iter().filter(|o| f(o)).count() as f64;
    [
        count(|o| matches!(o, Obs::Exact(_))),
        count(|o| matches!(o, Obs::Right(_))),
        count(|o| matches!(o, Obs::Left(_))),
        count(|o| matches!(o, Obs::Interval(..))),
    ]
}

pub(super) fn run_turnbull(
    spec: &TurnbullSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    if !(spec.confidence > 0.0 && spec.confidence < 1.0) {
        return Err(AnalysisError::BadOption("the confidence level must lie between 0 and 1".into()));
    }
    let (columns, counts) = split_frequency(sheet, columns, spec.frequency)?;
    let (obs, label) =
        failure_windows(sheet, columns, &counts, rows, "the nonparametric analysis with arbitrary censoring")?;
    let fit = calc::turnbull::turnbull(&obs).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let [exact, right, left, interval] = censoring_counts(&obs);
    let finite = |v: f64| if v.is_finite() { v } else { f64::NAN };
    let pct = num(100.0 * spec.confidence);
    let (lcl, ucl) =
        if spec.loglog { fit.survival_limits_loglog(spec.confidence) } else { fit.survival_limits(spec.confidence) };
    let lcl_name = format!("Survival {pct}% LCL");
    let ucl_name = format!("Survival {pct}% UCL");
    let mut table = ResultTable::new(&[
        "Lower",
        "Upper",
        "Probability",
        "Probability SE",
        "Survival",
        "Survival SE",
        &lcl_name,
        &ucl_name,
        "Cumulative failure",
    ]);
    for j in 0..fit.probability.len() {
        let (lo, hi) = (fit.lower[j], fit.upper[j]);
        let name = if fit.lower_closed[j] && lo == hi {
            format!("[{}, {}]", num(lo), num(hi))
        } else {
            let lo_text = if lo.is_finite() { num(lo) } else { "-inf".into() };
            let hi_text = if hi.is_finite() { format!("{}]", num(hi)) } else { "inf)".into() };
            format!("{}{lo_text}, {hi_text}", if fit.lower_closed[j] { "[" } else { "(" })
        };
        table.push_row(
            name,
            vec![
                finite(lo),
                finite(hi),
                fit.probability[j],
                fit.probability_se[j],
                fit.survival[j],
                fit.survival_se[j],
                lcl[j],
                ucl[j],
                1.0 - fit.survival[j],
            ],
            vec![String::new(); 9],
        );
    }
    let mut notes = vec![
        format!(
            "Turnbull estimate of {label} from {} rows ({exact} exact, {right} right-, {left} left-, {interval} interval-censored): {} intervals, log-likelihood {}, {} self-consistency iterations.",
            fit.n,
            fit.probability.len(),
            num(fit.log_likelihood),
            fit.iterations
        ),
        "The estimate gives the probability of failing in each interval, not where inside it; the graph draws the survival straight across each interval.".into(),
    ];
    match &fit.se_unavailable {
        Some(why) => notes.push(format!("Standard errors: {why}.")),
        None => notes.push(format!(
            "Standard errors from the observed information of the likelihood in the probabilities{}; the survival's by the delta method, its {pct}% limits {}.",
            if fit.held_at_zero > 0 {
                format!(" ({} intervals with no probability held at zero)", fit.held_at_zero)
            } else {
                String::new()
            },
            if spec.loglog {
                "log-log: S^exp(-+z se / |S ln S|), inside (0, 1)"
            } else {
                "the survival plus and minus z standard errors, clipped to 0..1"
            }
        )),
    }
    if !fit.converged {
        notes.push(format!(
            "The iteration stopped after {} steps before the Kuhn-Tucker condition held to 1e-12; the probabilities are close, not exact.",
            fit.iterations
        ));
    }
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Interval".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(table.rows.iter().map(|(l, _)| l.clone()).collect()),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet_cols.len();
    let mut graph = None;
    if spec.graph {
        // Flat between the intervals, straight across each; the curve starts at 0 (or the first time below it).
        let lowest = fit.lower.iter().chain(&fit.upper).copied().filter(|v| v.is_finite()).fold(0.0, f64::min);
        let (mut gx, mut gy, mut gl, mut gu) = (vec![lowest], vec![1.0], vec![1.0], vec![1.0]);
        let mut prev = (1.0, 1.0, 1.0);
        for j in 0..fit.probability.len() {
            if fit.lower[j].is_finite() {
                gx.push(fit.lower[j]);
                gy.push(prev.0);
                gl.push(prev.1);
                gu.push(prev.2);
            }
            if !fit.upper[j].is_finite() {
                break;
            }
            prev = (fit.survival[j], lcl[j], ucl[j]);
            gx.push(fit.upper[j]);
            gy.push(prev.0);
            gl.push(prev.1);
            gu.push(prev.2);
        }
        let comment = format!("Turnbull survival of {label}");
        sheet_cols.push(column_of("Time", &comment, Designation::X, gx));
        sheet_cols.push(column_of("Survival", &comment, Designation::Y, gy));
        let mut plots =
            vec![GraphPlot { x: 0, y: 1, kind: PlotKind::Line, label: "Turnbull survival".into(), line_of: None }];
        let mut dotted = Vec::new();
        if spec.band && fit.se_unavailable.is_none() {
            sheet_cols.push(column_of(&format!("{pct}% UCL"), &comment, Designation::Y, gu));
            sheet_cols.push(column_of(&format!("{pct}% LCL"), &comment, Designation::Y, gl));
            for (k, what) in ["upper", "lower"].into_iter().enumerate() {
                plots.push(GraphPlot {
                    x: 0,
                    y: 2 + k,
                    kind: PlotKind::Line,
                    label: format!("{pct}% {what} limit"),
                    line_of: Some(0),
                });
                dotted.push(plots.len() - 1);
            }
        }
        graph = Some(XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: "Time".into(),
            y_title: "Survival probability".into(),
            look: super::dist::Look { dotted, ..Default::default() },
        });
    }
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs: Vec::new() }.shift_graphs(shift))
}

pub(super) fn run_arbitrary(
    spec: &LifeDistArbitrarySpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Output, AnalysisError> {
    let (columns, counts) = split_frequency(sheet, columns, spec.frequency)?;
    let (obs, label) =
        failure_windows(sheet, columns, &counts, rows, "distribution analysis with arbitrary censoring")?;
    let fit = fit_arbitrary(&obs, spec.dist).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let [exact, right, left, interval] = censoring_counts(&obs);
    let k = fit.params.len() as f64;
    let mut table = ResultTable::new(&[
        "N",
        "Exact",
        "Right-censored",
        "Left-censored",
        "Interval-censored",
        "Parameter 1",
        "Parameter 2",
        "Log-likelihood",
        "AIC",
        "Mean",
        "Median",
    ]);
    table.push_row(
        label.clone(),
        vec![
            obs.len() as f64,
            exact,
            right,
            left,
            interval,
            fit.params[0],
            fit.params.get(1).copied().unwrap_or(f64::NAN),
            fit.log_likelihood,
            2.0 * k - 2.0 * fit.log_likelihood,
            fit.mean,
            fit.median,
        ],
        vec![String::new(); 11],
    );
    let names = spec.dist.param_names();
    let params: Vec<String> = names.iter().zip(&fit.params).map(|(n, v)| format!("{n} {}", num(*v))).collect();
    let mut notes = vec![
        format!(
            "{} fit to {} rows ({exact} exact, {right} right-, {left} left-, {interval} interval-censored): {}; log-likelihood {}, mean {}, median {}.",
            spec.dist.name(),
            obs.len(),
            params.join(", "),
            num(fit.log_likelihood),
            num(fit.mean),
            num(fit.median)
        ),
        "Rows: equal start and end = exact, empty end = still working at the start, empty start = failed before the end, otherwise failed between them.".into(),
    ];
    let mut sheet_cols = vec![SheetColumn {
        designation: Designation::Label,
        long_name: "Data".into(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(vec![label.clone()]),
    }];
    for (i, h) in table.headers.iter().enumerate() {
        sheet_cols.push(column_of(h, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    let shift = sheet_cols.len();
    let mut on_sheet = Vec::new();
    let mut graph = None;
    let mut more_graphs = Vec::new();
    if spec.graph {
        let times: Vec<f64> = obs
            .iter()
            .flat_map(|o| match *o {
                Obs::Exact(t) | Obs::Right(t) | Obs::Left(t) => vec![t],
                Obs::Interval(a, b) => vec![a, b],
            })
            .collect();
        let hi = times.iter().copied().fold(f64::NEG_INFINITY, f64::max) * 1.2;
        let lo = if spec.dist == LifeDist::Normal { fit.quantile(0.001).min(0.0) } else { 0.0 };
        let curve: Vec<f64> = (0..=200).map(|i| lo + (hi - lo) * f64::from(i) / 200.0).collect();
        let comment = format!("Distribution analysis of {label}");
        on_sheet.push(column_of("Time", &comment, Designation::X, curve.clone()));
        on_sheet.push(column_of(
            "Percent failed",
            &comment,
            Designation::Y,
            curve.iter().map(|t| 100.0 * fit.cdf(*t)).collect(),
        ));
        on_sheet.push(column_of(
            "Percent surviving",
            &comment,
            Designation::Y,
            curve.iter().map(|t| 100.0 * fit.survival(*t)).collect(),
        ));
        graph = Some(XyGraph {
            plots: vec![
                GraphPlot {
                    x: 0,
                    y: 1,
                    kind: PlotKind::Line,
                    label: format!("Fitted {} CDF", spec.dist.name()),
                    line_of: None,
                },
                GraphPlot { x: 0, y: 2, kind: PlotKind::Line, label: "Fitted survival".into(), line_of: None },
            ],
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: "Time".into(),
            y_title: "Percent".into(),
            look: Default::default(),
        });
        // Probability plot (T438): the Turnbull estimate's percent failed at the upper end of each interval that holds
        // probability, on the fitted distribution's probability axis, with the fitted line.
        let tb = calc::turnbull::turnbull(&obs).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
        let (px, py): (Vec<f64>, Vec<f64>) = tb
            .upper
            .iter()
            .zip(&tb.survival)
            .zip(&tb.probability)
            .filter(|((u, s), p)| {
                u.is_finite() && **p > 1e-9 && **s > 1e-12 && (spec.dist == LifeDist::Normal || **u > 0.0)
            })
            .map(|((u, s), _)| (*u, 100.0 * (1.0 - s)))
            .unzip();
        let normal = spec.dist == LifeDist::Normal;
        let positive: Vec<f64> = times.iter().copied().filter(|t| *t > 0.0).collect();
        let (a, b) = if normal {
            (fit.quantile(0.001), fit.quantile(0.999))
        } else {
            let lo = positive.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = positive.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            (lo * 0.5, hi * 1.1)
        };
        let line: (Vec<f64>, Vec<f64>) = (0..=200)
            .map(|i| {
                let f = f64::from(i) / 200.0;
                if normal { a + (b - a) * f } else { a * (b / a).powf(f) }
            })
            .map(|t| (t, 100.0 * fit.cdf(t)))
            .filter(|(_, p)| (0.001..=99.999).contains(p))
            .unzip();
        let comment = format!("Probability plot of {label}");
        let x1 = on_sheet.len();
        on_sheet.push(column_of("Turnbull upper end", &comment, Designation::X, px));
        on_sheet.push(column_of("Percent failed (Turnbull)", &comment, Designation::Y, py));
        on_sheet.push(column_of("Line time", &comment, Designation::X, line.0));
        on_sheet.push(column_of("Fitted percent failed", &comment, Designation::Y, line.1));
        let (x_scale, y_scale) = match spec.dist {
            LifeDist::Weibull | LifeDist::Exponential => (ScaleKind::Log10, ScaleKind::Weibull),
            LifeDist::Lognormal => (ScaleKind::Log10, ScaleKind::Probability),
            LifeDist::Normal => (ScaleKind::Linear, ScaleKind::Probability),
        };
        more_graphs.push(XyGraph {
            plots: vec![
                GraphPlot {
                    x: x1,
                    y: x1 + 1,
                    kind: PlotKind::Scatter,
                    label: "Turnbull estimate".into(),
                    line_of: None,
                },
                GraphPlot {
                    x: x1 + 2,
                    y: x1 + 3,
                    kind: PlotKind::Line,
                    label: format!("Fitted {}", spec.dist.name()),
                    line_of: None,
                },
            ],
            x_scale,
            y_scale,
            x_title: "Time".into(),
            y_title: "Percent failed".into(),
            look: Default::default(),
        });
        notes.push(
            "Probability plot: the Turnbull estimate's percent failed at the upper end of each interval holding probability, with the fitted line.".into(),
        );
    }
    sheet_cols.extend(on_sheet);
    Ok(Output { table: Some(table), on_sheet: sheet_cols, notes, graph, more_graphs }.shift_graphs(shift))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(columns: Vec<ColumnId>, spec: LifeDistSpec) -> Request {
        Request { columns, rows: RowRange::All, tool: Tool::LifeDist(spec) }
    }

    #[test]
    fn the_probability_plot_can_draw_the_confidence_limits_of_the_percentiles() {
        // T366: band on adds two dotted limit plots (four columns) to the probability plot; off, none.
        let mut p = Project::new();
        let book = p.add_workbook("life");
        let t = p
            .add_column(book, 0, Designation::X, ColumnData::numeric(vec![2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 15.0]))
            .unwrap();
        let c = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0]))
            .unwrap();
        let band = LifeDistSpec { band: true, ..Default::default() };
        let out = p.analyze(&request(vec![t, c], band)).unwrap();
        let graph = out.new_graph.unwrap();
        let cols = super::super::dist::plot_columns(&p, graph);
        assert_eq!(cols.len(), 4, "{cols:?}");
        assert_eq!(cols[2], ("Lower limit (95%)".to_string(), "Percent failed (lower limit)".to_string()));
        assert_eq!(cols[3], ("Upper limit (95%)".to_string(), "Percent failed (upper limit)".to_string()));
        // The values: the lower limit below the upper one in every row, the percents inside the axis, and one row
        // equal to the percentile limits (calc's lifedata) at its probability. Case 3 and 6 are censored (c = 1).
        let values = |id: ColumnId| p.column(id).unwrap().numeric().unwrap().to_vec();
        let plots = &p.graph(graph).unwrap().layers[0].plots;
        let (lower, upper, pct) = (values(plots[2].x.unwrap()), values(plots[3].x.unwrap()), values(plots[2].y));
        assert_eq!(pct, values(plots[3].y), "both limits are drawn at the same percents");
        assert!(lower.len() > 10 && lower.len() == upper.len() && pct.len() == lower.len());
        for i in 0..lower.len() {
            assert!(lower[i] < upper[i], "row {i}: {} is not below {}", lower[i], upper[i]);
            assert!((0.001..=99.999).contains(&pct[i]), "row {i}: {}", pct[i]);
        }
        let times = [2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 15.0];
        let censored = [false, false, true, false, false, true, false];
        for row in [0, lower.len() / 2, lower.len() - 1] {
            let want = percentile_limits(&times, &censored, LifeDist::Weibull, &[pct[row] / 100.0], 0.95).unwrap()[0];
            assert!((lower[row] - want.0).abs() <= 1e-9 * want.0, "row {row}: {} vs {}", lower[row], want.0);
            assert!((upper[row] - want.1).abs() <= 1e-9 * want.1, "row {row}: {} vs {}", upper[row], want.1);
        }
        assert!(
            out.notes.iter().any(|n| n.starts_with("Confidence limits of the percentile times at 95%")),
            "{:?}",
            out.notes
        );
        assert!(out.notes.iter().any(|n| n.contains("normal approximation on the log time,")), "{:?}", out.notes);
        // The other graphs keep their columns.
        assert_eq!(super::super::dist::plot_columns(&p, out.more_graphs[2])[0].1, "Hazard rate");

        let off = p.analyze(&request(vec![t, c], LifeDistSpec::default())).unwrap();
        assert_eq!(super::super::dist::plot_columns(&p, off.new_graph.unwrap()).len(), 2);
        assert!(!off.notes.iter().any(|n| n.contains("Confidence limits")));

        let bad = LifeDistSpec { band: true, confidence: 1.5, ..Default::default() };
        assert!(p.analyze(&request(vec![t, c], bad)).is_err());
        let normal = LifeDistSpec { band: true, dist: LifeDist::Normal, ..Default::default() };
        let out = p.analyze(&request(vec![t, c], normal)).unwrap();
        assert_eq!(super::super::dist::plot_columns(&p, out.new_graph.unwrap()).len(), 4);
        // The normal distribution's limits are on time itself.
        assert!(out.notes.iter().any(|n| n.contains("normal approximation on the time,")), "{:?}", out.notes);
    }

    #[test]
    fn censored_cases_fit_and_four_graphs_are_made() {
        let mut p = Project::new();
        let book = p.add_workbook("life");
        let t = p
            .add_column(book, 0, Designation::X, ColumnData::numeric(vec![2.0, 4.0, 6.0, 8.0, f64::NAN, 9.0]))
            .unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 1.0, 0.0, 0.0, 1.0])).unwrap();
        let spec = LifeDistSpec { dist: LifeDist::Exponential, ..Default::default() };
        let out = p.analyze(&request(vec![t, c], spec)).unwrap();
        let row = &out.table.as_ref().unwrap().rows[0].1;
        assert_eq!((row[0], row[1], row[2]), (5.0, 3.0, 2.0), "the missing time is left out");
        assert!((row[3] - 29.0 / 3.0).abs() < 1e-12 && row[4].is_nan());
        assert!(out.new_graph.is_some());
        assert_eq!(out.more_graphs.len(), 3);
        let cols = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(cols[0], ("Failure time".to_string(), "Percent failed (Kaplan-Meier)".to_string()), "{cols:?}");
        assert_eq!(cols[1], ("Time".to_string(), "Percent failed".to_string()));
        let cols = super::super::dist::plot_columns(&p, out.more_graphs[2]);
        assert_eq!(cols[0].1, "Hazard rate");

        let out = p.analyze(&request(vec![t, c], LifeDistSpec { graph: false, ..Default::default() })).unwrap();
        assert!(out.new_graph.is_none() && out.notes[0].contains("Weibull fit to 5 cases"), "{:?}", out.notes);
        assert!(p.analyze(&request(vec![t], LifeDistSpec::default())).is_err());
        assert!(p.analyze(&request(vec![t, c], LifeDistSpec { censor: " ".into(), ..Default::default() })).is_err());
    }

    #[test]
    fn a_frequency_counts_a_row_as_often_as_copies_of_it() {
        let mut p = Project::new();
        let book = p.add_workbook("freq");
        // Rows with counts 2, 1, 3, 1, 2 and the same data written out row by row.
        let (t, c, f) = ([2.0, 4.0, 6.0, 8.0, 9.0], [0.0, 0.0, 1.0, 0.0, 1.0], [2.0, 1.0, 3.0, 1.0, 2.0]);
        let mut te = Vec::new();
        let mut ce = Vec::new();
        for i in 0..5 {
            for _ in 0..f[i] as usize {
                te.push(t[i]);
                ce.push(c[i]);
            }
        }
        let add = |p: &mut Project, v: Vec<f64>| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let (tc, cc, fc) = (add(&mut p, t.to_vec()), add(&mut p, c.to_vec()), add(&mut p, f.to_vec()));
        let (tec, cec) = (add(&mut p, te), add(&mut p, ce));
        let spec = LifeDistSpec { graph: false, frequency: true, ..Default::default() };
        let weighted = p.analyze(&request(vec![tc, cc, fc], spec)).unwrap();
        let spec = LifeDistSpec { graph: false, ..Default::default() };
        let expanded = p.analyze(&request(vec![tec, cec], spec)).unwrap();
        let (w, e) = (&weighted.table.as_ref().unwrap().rows[0].1, &expanded.table.as_ref().unwrap().rows[0].1);
        assert_eq!(w, e, "the same fit");
        assert_eq!(w[0], 9.0);
        // The same with the start/end form: equal start and end are exact failures.
        let any = |cols: Vec<ColumnId>, frequency: bool| Request {
            columns: cols,
            rows: RowRange::All,
            tool: Tool::LifeDistArbitrary(LifeDistArbitrarySpec { graph: false, frequency, ..Default::default() }),
        };
        let ends = add(&mut p, vec![2.0, 4.0, f64::NAN, 8.0, f64::NAN]);
        let w = p.analyze(&any(vec![tc, ends, fc], true)).unwrap();
        let ends_e = add(&mut p, vec![2.0, 2.0, 4.0, f64::NAN, f64::NAN, f64::NAN, 8.0, f64::NAN, f64::NAN]);
        let e = p.analyze(&any(vec![tec, ends_e], false)).unwrap();
        assert_eq!(w.table.as_ref().unwrap().rows[0].1, e.table.as_ref().unwrap().rows[0].1);
        let bad = add(&mut p, vec![1.0, 0.5, 1.0, 1.0, 1.0]);
        let spec = LifeDistSpec { frequency: true, ..Default::default() };
        assert!(p.analyze(&request(vec![tc, cc, bad], spec)).is_err(), "a fractional frequency");
    }

    #[test]
    fn a_turnbull_estimate_reports_the_intervals_and_a_survival_graph() {
        let mut p = Project::new();
        let book = p.add_workbook("tb");
        let nan = f64::NAN;
        // Rows: failed before 10, between 10 and 20 (twice, by frequency), 20 and 30, at 5, after 30.
        let start = vec![nan, 10.0, 20.0, 5.0, 30.0];
        let end = vec![10.0, 20.0, 30.0, 5.0, nan];
        let freq = vec![1.0, 2.0, 1.0, 1.0, 1.0];
        let cols: Vec<ColumnId> = [start, end, freq]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec = TurnbullSpec { frequency: true, ..Default::default() };
        let out =
            p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::Turnbull(spec) }).unwrap();
        let t = out.table.as_ref().unwrap();
        let names: Vec<&str> = t.rows.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(names, ["[5, 5]", "(10, 20]", "(20, 30]", "(30, inf)"], "{:?}", out.notes);
        // 6 rows: the left-censored row's mass goes to [5, 5], the only interval before 10.
        assert!((t.rows[1].1[2] - 2.0 / 6.0).abs() < 1e-9 && (t.rows[0].1[2] - 2.0 / 6.0).abs() < 1e-9, "{t:?}");
        assert!(
            t.rows[3].1[1].is_nan()
                && out.notes[0].contains("6 rows (1 exact, 1 right-, 1 left-, 3 interval-censored)")
        );
        let gc = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(gc[0].1, "Survival");
        let two =
            Request { columns: cols[..1].to_vec(), rows: RowRange::All, tool: Tool::Turnbull(Default::default()) };
        assert!(p.analyze(&two).is_err());
    }

    #[test]
    fn a_turnbull_estimate_has_standard_errors_and_limits() {
        let mut p = Project::new();
        let book = p.add_workbook("tbse");
        let nan = f64::NAN;
        let start = vec![nan, 10.0, 20.0, 5.0, 30.0, 12.0, 8.0];
        let end = vec![10.0, 20.0, 30.0, 5.0, nan, 18.0, 15.0];
        let cols: Vec<ColumnId> = [start, end]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec = TurnbullSpec { band: true, confidence: 0.9, ..Default::default() };
        let out =
            p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::Turnbull(spec) }).unwrap();
        let t = out.table.as_ref().unwrap();
        assert_eq!(t.headers[6], "Survival 90% LCL");
        for (_, v) in &t.rows {
            // The limits hold the survival and lie in 0..1.
            assert!(v[3].is_finite() && v[5].is_finite(), "{t:?}");
            assert!(v[6] <= v[4] && v[4] <= v[7] && v[6] >= 0.0 && v[7] <= 1.0, "{v:?}");
        }
        assert!(out.notes.iter().any(|n| n.contains("observed information")), "{:?}", out.notes);
        let gc = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(gc.len(), 3, "{gc:?}");
        // T530: log-log limits hold the survival strictly inside (0, 1) where it is.
        let ll = TurnbullSpec { loglog: true, graph: false, ..Default::default() };
        let out = p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::Turnbull(ll) }).unwrap();
        for (_, v) in &out.table.as_ref().unwrap().rows {
            if v[4] > 0.0 && v[4] < 1.0 && v[5] > 0.0 {
                assert!(0.0 < v[6] && v[6] < v[4] && v[4] < v[7] && v[7] < 1.0, "{v:?}");
            }
        }
        assert!(out.notes.iter().any(|n| n.contains("log-log")), "{:?}", out.notes);
        let bad = TurnbullSpec { confidence: 1.0, ..Default::default() };
        assert!(p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::Turnbull(bad) }).is_err());
    }

    #[test]
    fn life_regression_percentiles_at_the_means_and_at_given_values() {
        let mut p = Project::new();
        let book = p.add_workbook("lrp");
        let x: Vec<f64> = (0..20).map(|i| f64::from(i % 2)).collect();
        let t: Vec<f64> =
            (0..20).map(|i| (2.0 - 0.8 * f64::from(i % 2) + 0.3 * (f64::from(i) * 1.3).sin()).exp()).collect();
        let c: Vec<f64> = (0..20).map(|i| f64::from(u8::from(i % 7 == 3))).collect();
        let cols: Vec<ColumnId> = [x, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let run = |p: &mut Project, spec: LifeRegressionSpec| {
            p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::LifeRegression(spec) })
        };
        let out = run(&mut p, LifeRegressionSpec::default()).unwrap();
        assert!(out.notes[2].contains("the covariate means") && out.notes[2].contains("50 %"), "{:?}", out.notes);
        let spec = LifeRegressionSpec { at: Some(vec![1.0]), percentiles: vec![0.5], ..Default::default() };
        let one = run(&mut p, spec).unwrap();
        let spec = LifeRegressionSpec { at: Some(vec![0.0]), percentiles: vec![0.5], ..Default::default() };
        let zero = run(&mut p, spec).unwrap();
        let median = |o: &Report| {
            let s = &p.workbook(book).unwrap().sheets[o.new_sheet.unwrap()];
            s.columns.iter().find(|c| c.long_name == "Percentile life").unwrap().numeric().unwrap()[0]
        };
        // The dose coefficient is the log ratio of the medians.
        let coef = one.table.as_ref().unwrap().rows[1].1[0];
        assert!(((median(&one) / median(&zero)).ln() - coef).abs() < 1e-9);
        // T504: several settings at once, each with its columns and note; a setting of the wrong length is refused.
        let both = LifeRegressionSpec {
            at: Some(vec![1.0]),
            also_at: vec![vec![0.0]],
            percentiles: vec![0.5],
            ..Default::default()
        };
        let out2 = run(&mut p, both).unwrap();
        let notes: Vec<&String> = out2.notes.iter().filter(|n| n.starts_with("Percentile life at")).collect();
        assert_eq!(notes.len(), 2, "{:?}", out2.notes);
        let ws = &p.workbook(book).unwrap().sheets[out2.new_sheet.unwrap()];
        assert!(ws.columns.iter().any(|c| c.long_name == "Percentile life (2)"));
        // T509: the percentile lives against the covariate, with dotted bands.
        let drawn = LifeRegressionSpec { graph: true, percentiles: vec![0.1, 0.5], ..Default::default() };
        let out3 = run(&mut p, drawn).unwrap();
        let g = p.graph(out3.new_graph.expect("a graph")).unwrap();
        assert_eq!(g.layers[0].plots.len(), 6, "a line and two bands per percentile");
        assert_eq!(g.layers[0].y_axis.scale, ScaleKind::Log10);
        let cols = super::super::dist::plot_columns(&p, out3.new_graph.unwrap());
        assert_eq!(cols[0].1, "10 % life");
        assert!(out3.notes.iter().any(|n| n.contains("against") && n.contains("dotted")), "{:?}", out3.notes);
        let wrong = LifeRegressionSpec { also_at: vec![vec![1.0, 2.0]], ..Default::default() };
        assert!(run(&mut p, wrong).is_err());
        let bad = LifeRegressionSpec { at: Some(vec![1.0, 2.0]), ..Default::default() };
        assert!(run(&mut p, bad).is_err());
        let bad = LifeRegressionSpec { percentiles: vec![1.0], ..Default::default() };
        assert!(run(&mut p, bad).is_err());
    }

    #[test]
    fn life_regression_graph_against_a_chosen_covariate() {
        let mut p = Project::new();
        let book = p.add_workbook("lrg");
        let n = 40;
        let a: Vec<f64> = (0..n).map(|i| (i % 4) as f64 / 3.0).collect();
        let b: Vec<f64> = (0..n).map(|i| 10.0 + 10.0 * (i % 5) as f64).collect();
        let t: Vec<f64> =
            (0..n).map(|i| (2.0 - 0.3 * a[i] + 0.02 * b[i] + 0.3 * (i as f64 * 1.3).sin()).exp()).collect();
        let c: Vec<f64> = (0..n).map(|i| f64::from(u8::from(i % 7 == 3))).collect();
        let mut cols: Vec<ColumnId> = Vec::new();
        for v in [a.clone(), b, t.clone(), c.clone()] {
            cols.push(p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap());
        }
        let run = |p: &mut Project, cols: &[ColumnId], spec: LifeRegressionSpec| {
            p.analyze(&Request { columns: cols.to_vec(), rows: RowRange::All, tool: Tool::LifeRegression(spec) })
        };
        let drawn = |against: &str| LifeRegressionSpec {
            graph: true,
            graph_against: against.into(),
            percentiles: vec![0.5],
            ..Default::default()
        };
        // Against B: the grid runs over B's range, and at its middle the life is the one with A at its mean.
        let out = run(&mut p, &cols, drawn("B")).unwrap();
        let sheet = &p.workbook(book).unwrap().sheets[out.new_sheet.unwrap()];
        let grid = sheet.columns.iter().find(|c| c.long_name == "B").unwrap().numeric().unwrap().to_vec();
        assert_eq!((grid.len(), grid[0], grid[20]), (41, 10.0, 30.0));
        assert_eq!(grid[40], 50.0);
        let life = sheet.columns.iter().find(|c| c.long_name == "50 % life").unwrap().numeric().unwrap()[20];
        let mean_a = a.iter().sum::<f64>() / n as f64;
        let at = LifeRegressionSpec { at: Some(vec![mean_a, 30.0]), percentiles: vec![0.5], ..Default::default() };
        let check = run(&mut p, &cols, at).unwrap();
        let there = &p.workbook(book).unwrap().sheets[check.new_sheet.unwrap()];
        let median = there.columns.iter().find(|c| c.long_name == "Percentile life").unwrap().numeric().unwrap()[0];
        assert!((life - median).abs() <= 1e-9 * median, "{life} vs {median}");
        // Empty, or A by name, keeps the first covariate: the grid runs over A's range 0..1.
        for against in ["", "A", " A "] {
            let out = run(&mut p, &cols, drawn(against)).unwrap();
            let sheet = &p.workbook(book).unwrap().sheets[out.new_sheet.unwrap()];
            let grid = sheet.columns.iter().find(|c| c.long_name == "A").unwrap().numeric().unwrap();
            assert_eq!((grid[0], grid[40]), (0.0, 1.0), "{against:?}");
            assert!(out.notes.iter().any(|note| note.contains("against A ")), "{:?}", out.notes);
        }
        // Not a covariate: refused.
        assert!(run(&mut p, &cols, drawn("Z")).is_err());
        // A covariate with levels has no one column: refused, and its design column names the way out.
        let s: Vec<String> = (0..n).map(|i| if i % 2 == 0 { "m" } else { "f" }.to_string()).collect();
        let book2 = p.add_workbook("lrg2");
        let mut text_cols = Vec::new();
        for v in [ColumnData::numeric(a.clone()), ColumnData::text(s)] {
            text_cols.push(p.add_column(book2, 0, Designation::Y, v).unwrap());
        }
        for v in [t.clone(), c.clone()] {
            text_cols.push(p.add_column(book2, 0, Designation::Y, ColumnData::numeric(v)).unwrap());
        }
        let err = run(&mut p, &text_cols, drawn("C: x")).unwrap_err().to_string();
        assert!(err.contains("not one of the chosen covariates"), "{err}");
        let err = run(&mut p, &text_cols, drawn("B")).unwrap_err().to_string();
        assert!(err.contains("name one of its columns"), "{err}");
        assert!(run(&mut p, &text_cols, drawn("B: m")).unwrap().new_graph.is_some());
        // A constant covariate has nothing to draw against when one is named.
        let book3 = p.add_workbook("lrg3");
        let mut flat = Vec::new();
        for v in [a.clone(), vec![1.0; n], t.clone(), c.clone()] {
            flat.push(p.add_column(book3, 0, Designation::Y, ColumnData::numeric(v)).unwrap());
        }
        let err = run(&mut p, &flat, drawn("B")).unwrap_err().to_string();
        assert!(err.contains("nothing to graph"), "{err}");
    }

    #[test]
    fn cox_residuals_and_a_curve_at_given_values() {
        let mut p = Project::new();
        let book = p.add_workbook("coxres");
        let x: Vec<f64> = (0..30).map(|i| f64::from(i % 2)).collect();
        let t: Vec<f64> = (0..30).map(|i| (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(i % 2))).collect();
        let c: Vec<f64> = (0..30).map(|i| if i % 9 == 4 { 1.0 } else { 0.0 }).collect();
        let cols: Vec<ColumnId> = [x, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec = CoxSpec { at: Some(vec![1.0]), residuals: true, ..Default::default() };
        let out = p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::Cox(spec) }).unwrap();
        let s = &p.workbook(book).unwrap().sheets[out.new_sheet.unwrap()];
        let col = |name: &str| s.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
        let m = col("Martingale residual");
        assert_eq!(m.len(), 30);
        assert!(m.iter().sum::<f64>().abs() < 1e-9, "Breslow martingale residuals sum to 0");
        let sch: Vec<f64> =
            s.columns.iter().find(|c| c.long_name.starts_with("Schoenfeld ")).unwrap().numeric().unwrap().to_vec();
        // Their sum is the gradient of the likelihood, not quite 0 where Origin's stopping rule ends the fit.
        assert!(sch.iter().sum::<f64>().abs() < 1e-2 && sch.len() == 27, "{} {:?}", sch.len(), sch.iter().sum::<f64>());
        assert_eq!(col("Row")[0], 1.0);
        let gc = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(gc.len(), 2, "the curve at the means and at A = 1");
        // The proportional-hazards test (T458).
        let ph = CoxSpec { ph_test: true, graph: false, ..Default::default() };
        let out =
            p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::Cox(ph.clone()) }).unwrap();
        assert!(out.notes.iter().any(|n| n.starts_with("Proportional hazards (Grambsch-Therneau")), "{:?}", out.notes);
        // T503: the Kaplan-Meier time scale.
        let km = CoxSpec { ph_transform: calc::cox::PhTransform::Km, ..ph };
        let out = p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::Cox(km) }).unwrap();
        assert!(out.notes.iter().any(|n| n.contains("against 1 - the Kaplan-Meier estimate")), "{:?}", out.notes);
        let bad = CoxSpec { at: Some(vec![1.0, 2.0]), ..Default::default() };
        assert!(p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::Cox(bad) }).is_err());
    }

    #[test]
    fn life_regression_graph_against_with_no_rows_says_there_are_too_few() {
        let mut p = Project::new();
        let book = p.add_workbook("lrn");
        let n = 12;
        let a: Vec<f64> = (0..n).map(|i| (i % 3) as f64).collect();
        let b: Vec<f64> = (0..n).map(|i| 10.0 + i as f64).collect();
        // Every time is missing, so no row is used: the graph's covariate has no values to vary over.
        let t = vec![f64::NAN; n];
        let c: Vec<f64> = (0..n).map(|i| if i % 4 == 3 { 1.0 } else { 0.0 }).collect();
        let cols: Vec<ColumnId> = [a, b, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec = LifeRegressionSpec { graph: true, graph_against: "B".into(), ..Default::default() };
        let err = match p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::LifeRegression(spec) }) {
            Err(e) => e.to_string(),
            Ok(_) => panic!("no rows must be refused"),
        };
        assert!(!err.contains("nothing to graph"), "{err}");
    }

    #[test]
    fn cox_schoenfeld_graphs_one_per_covariate() {
        let mut p = Project::new();
        let book = p.add_workbook("coxph");
        let n = 30;
        let x1: Vec<f64> = (0..n).map(|i| f64::from(i % 2)).collect();
        let x2: Vec<f64> = (0..n).map(|i| f64::from(i * 3 % 5) / 4.0).collect();
        let t: Vec<f64> = (0..n).map(|i| (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(i % 2))).collect();
        let c: Vec<f64> = (0..n).map(|i| if i % 9 == 4 { 1.0 } else { 0.0 }).collect();
        let cols: Vec<ColumnId> = [x1, x2, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let run = |p: &mut Project, spec: CoxSpec| {
            p.analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::Cox(spec) }).unwrap()
        };
        // T503: the survival graph, then one residual graph per covariate.
        let both = run(&mut p, CoxSpec { ph_test: true, ph_graph: true, ..Default::default() });
        assert!(both.new_graph.is_some());
        assert_eq!(both.more_graphs.len(), 2, "{:?}", both.notes);
        let plots = &p.graph(both.more_graphs[0]).unwrap().layers[0].plots;
        assert_eq!(plots.len(), 3, "the residuals, the line and the coefficient");
        let s = &p.workbook(book).unwrap().sheets[both.new_sheet.unwrap()];
        let residuals = s.columns.iter().find(|c| c.long_name.starts_with("Scaled Schoenfeld ")).unwrap();
        assert_eq!(residuals.numeric().unwrap().len(), 27, "one residual per failure");
        assert!(both.notes.iter().any(|n| n.starts_with("The residual graphs draw b + d V r")), "{:?}", both.notes);
        // The values, and the plots that show them: each graph's residuals have the coefficient as their mean, and
        // its line is the least-squares line of the residuals on the time scale, between the least and largest time.
        let sheet = &p.workbook(book).unwrap().sheets[both.new_sheet.unwrap()];
        let column = |id: ColumnId| sheet.columns.iter().find(|c| c.id == id).unwrap();
        let time = sheet.columns.iter().find(|c| c.long_name == "Rank of failure time").unwrap();
        let time = time.numeric().unwrap();
        let n = time.len() as f64;
        let (mean_g, lo, hi) = (
            time.iter().sum::<f64>() / n,
            time.iter().fold(f64::INFINITY, |m, v| m.min(*v)),
            time.iter().fold(f64::NEG_INFINITY, |m, v| m.max(*v)),
        );
        for (j, graph) in both.more_graphs.iter().enumerate() {
            let plots = &p.graph(*graph).unwrap().layers[0].plots;
            assert_eq!(plots.len(), 3);
            let residual = column(plots[0].y);
            let line = column(plots[1].y);
            let coefficient = column(plots[2].y);
            let name = residual.long_name.strip_prefix("Scaled Schoenfeld ").expect("the residual column");
            assert_eq!(line.long_name, format!("Line {name}"));
            assert_eq!(coefficient.long_name, format!("Coefficient {name}"));
            assert_eq!(column(plots[0].x.unwrap()).long_name, "Rank of failure time", "{j}");
            let s = residual.numeric().unwrap();
            assert_eq!(s.len(), time.len());
            let mean_s = s.iter().sum::<f64>() / n;
            let b = coefficient.numeric().unwrap();
            assert!((mean_s - b[0]).abs() <= 1e-6 * b[0].abs().max(1.0), "{name}: {mean_s} vs {}", b[0]);
            assert_eq!(b[0], b[1]);
            let sxx: f64 = time.iter().map(|g| (g - mean_g).powi(2)).sum();
            let sxy: f64 = time.iter().zip(s).map(|(g, v)| (g - mean_g) * (v - mean_s)).sum();
            let slope = sxy / sxx;
            let intercept = mean_s - slope * mean_g;
            let ends = column(plots[1].x.unwrap()).numeric().unwrap();
            assert_eq!(ends, [lo, hi]);
            let drawn = line.numeric().unwrap();
            let want = [slope * lo + intercept, slope * hi + intercept];
            for (got, want) in drawn.iter().zip(want) {
                assert!((got - want).abs() <= 1e-9 * want.abs().max(1.0), "{name}: {got} vs {want}");
            }
        }
        // Off: the residual graph takes the graph's place; no test, no residual graph.
        let only = run(&mut p, CoxSpec { ph_test: true, ph_graph: true, graph: false, ..Default::default() });
        assert!(only.new_graph.is_some());
        assert_eq!(only.more_graphs.len(), 1);
        let none = run(&mut p, CoxSpec { ph_graph: true, graph: false, ..Default::default() });
        assert!(none.new_graph.is_none() && none.more_graphs.is_empty());
        // The Kaplan-Meier scale is drawn against its own name.
        let km = run(
            &mut p,
            CoxSpec { ph_test: true, ph_graph: true, ph_transform: calc::cox::PhTransform::Km, ..Default::default() },
        );
        assert_eq!(km.more_graphs.len(), 2);
        assert_eq!(p.graph(km.more_graphs[0]).unwrap().layers[0].x_axis.title.as_deref(), Some("1 - KM"));
    }

    #[test]
    fn cox_schoenfeld_graphs_need_finite_values_on_the_time_scale() {
        let mut p = Project::new();
        let book = p.add_workbook("coxlog");
        let n = 30;
        let x1: Vec<f64> = (0..n).map(|i| f64::from(i % 2)).collect();
        let x2: Vec<f64> = (0..n).map(|i| f64::from(i * 3 % 5) / 4.0).collect();
        // A failure at time 0: its log is -inf, so the time scale has no line to fit.
        let t: Vec<f64> = (0..n)
            .map(|i| if i == 3 { 0.0 } else { (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(i % 2)) })
            .collect();
        let c: Vec<f64> = (0..n).map(|i| if i % 9 == 4 { 1.0 } else { 0.0 }).collect();
        let cols: Vec<ColumnId> = [x1, x2, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec =
            CoxSpec { ph_test: true, ph_graph: true, ph_transform: calc::cox::PhTransform::Log, ..Default::default() };
        let out = p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::Cox(spec) }).unwrap();
        assert!(out.more_graphs.is_empty(), "{:?}", out.notes);
        // The note gives the real reason: there are many failures at different times.
        let none = out.notes.iter().find(|n| n.starts_with("No residual graphs")).expect("the graph note");
        assert!(none.contains("not finite") && !none.contains("fewer than two"), "{none}");
        // The test has no statistic on this scale: its probability is not given as 1.
        let ph = out.notes.iter().find(|n| n.starts_with("Proportional hazards")).expect("the test note");
        assert!(!ph.contains("(Prob 1)"), "{ph}");
        // The survival graph is still made; no residual, line or coefficient column is written.
        assert!(out.new_graph.is_some());
        let sheet = &p.workbook(book).unwrap().sheets[out.new_sheet.unwrap()];
        assert!(!sheet.columns.iter().any(|c| c.long_name.starts_with("Scaled Schoenfeld")));
    }

    #[test]
    fn a_stratified_cox_model_draws_a_curve_per_stratum() {
        let mut p = Project::new();
        let book = p.add_workbook("coxstrata");
        let x: Vec<f64> = (0..24).map(|i| f64::from(i % 2)).collect();
        let t: Vec<f64> = (0..24).map(|i| (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(i % 2))).collect();
        let c: Vec<f64> = (0..24).map(|i| if i % 9 == 4 { 1.0 } else { 0.0 }).collect();
        let s: Vec<f64> = (0..24).map(|i| f64::from(i / 8)).collect();
        let cols: Vec<ColumnId> = [x, t, c, s]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec = CoxSpec { strata: true, ..Default::default() };
        let out = p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::Cox(spec) }).unwrap();
        assert!(out.notes[2].contains("3 strata: 0, 1, 2"), "{:?}", out.notes);
        let gc = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        let names: Vec<&str> = gc.iter().map(|c| c.1.as_str()).collect();
        assert_eq!(names, ["Survival at the means (0)", "Survival at the means (1)", "Survival at the means (2)"]);
    }

    #[test]
    fn life_regression_writes_residuals() {
        let mut p = Project::new();
        let book = p.add_workbook("lrr");
        let x: Vec<f64> = (0..20).map(|i| f64::from(i % 2)).collect();
        let t: Vec<f64> =
            (0..20).map(|i| (2.0 - 0.5 * f64::from(i % 2) + 0.3 * (f64::from(i) * 1.7).sin()).exp()).collect();
        let c: Vec<f64> = (0..20).map(|i| f64::from(u8::from(i % 5 == 2))).collect();
        let cols: Vec<ColumnId> = [x, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec = LifeRegressionSpec { residuals: true, percentiles: Vec::new(), ..Default::default() };
        let out = p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::LifeRegression(spec) }).unwrap();
        let sheet = p.workbook(book).unwrap().sheets.last().unwrap().clone();
        let col = |n: &str| sheet.columns.iter().find(|c| c.long_name == n).unwrap().numeric().unwrap().to_vec();
        let cs = col("Cox-Snell residual");
        assert_eq!(cs.len(), 20);
        // Weibull: the Cox-Snell residuals add up to the 16 failures.
        assert!((cs.iter().sum::<f64>() - 16.0).abs() < 1e-6, "{}", cs.iter().sum::<f64>());
        assert_eq!(col("Censored").iter().sum::<f64>(), 4.0);
        assert!(out.notes.iter().any(|n| n.contains("Cox-Snell")), "{:?}", out.notes);
    }

    #[test]
    fn life_regression_plots_the_cox_snell_residuals() {
        let mut p = Project::new();
        let book = p.add_workbook("lrp");
        let x: Vec<f64> = (0..20).map(|i| f64::from(i % 2)).collect();
        let t: Vec<f64> =
            (0..20).map(|i| (2.0 - 0.5 * f64::from(i % 2) + 0.3 * (f64::from(i) * 1.7).sin()).exp()).collect();
        let c: Vec<f64> = (0..20).map(|i| f64::from(u8::from(i % 5 == 2))).collect();
        let cols: Vec<ColumnId> = [x, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec =
            LifeRegressionSpec { residuals: true, residual_plot: true, percentiles: Vec::new(), ..Default::default() };
        let out = p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::LifeRegression(spec) }).unwrap();
        let sheet = p.workbook(book).unwrap().sheets.last().unwrap().clone();
        // The 20 residuals (the residual columns come first) and the plotting positions of them with the censor flags.
        let cs =
            sheet.columns.iter().find(|c| c.long_name == "Cox-Snell residual").unwrap().numeric().unwrap().to_vec();
        let censored: Vec<bool> = sheet
            .columns
            .iter()
            .find(|c| c.long_name == "Censored")
            .unwrap()
            .numeric()
            .unwrap()
            .iter()
            .map(|v| *v == 1.0)
            .collect();
        let expected: Vec<(f64, f64)> = plotting_positions(&cs, &censored)
            .into_iter()
            .filter(|(r, _)| *r > 0.0)
            .map(|(r, f)| (r, 100.0 * f))
            .collect();
        assert_eq!(expected.len(), 16, "one point per failure");
        let w = out.new_graph.expect("the probability plot is the graph");
        assert!(out.more_graphs.is_empty());
        let g = p.graph(w).unwrap();
        let layer = &g.layers[0];
        assert_eq!(layer.plots.len(), 2);
        assert_eq!(layer.plots[0].kind, PlotKind::Scatter);
        assert_eq!(layer.plots[1].kind, PlotKind::Line);
        assert_eq!(layer.x_axis.scale, ScaleKind::Log10);
        assert_eq!(layer.y_axis.scale, ScaleKind::Weibull);
        let col = |id: ColumnId| p.column(id).unwrap().numeric().unwrap().to_vec();
        let (px, py) = (col(layer.plots[0].x.unwrap()), col(layer.plots[0].y));
        assert_eq!(px.len(), 16);
        for (i, (r, pct)) in expected.iter().enumerate() {
            assert!((px[i] - r).abs() < 1e-12 && (py[i] - pct).abs() < 1e-9, "point {i}: {px:?} {py:?}");
        }
        assert!(px.windows(2).all(|w| w[0] < w[1]) && py.windows(2).all(|w| w[0] < w[1]), "rising");
        let (lx, ly) = (col(layer.plots[1].x.unwrap()), col(layer.plots[1].y));
        assert!(!lx.is_empty() && lx.len() == ly.len());
        for (x, y) in lx.iter().zip(&ly) {
            assert!((y - 100.0 * (1.0 - (-x).exp())).abs() < 1e-9, "the exponential line at {x}");
        }
        assert!(out.notes.iter().any(|n| n.contains("censored cases count")), "{:?}", out.notes);
    }

    #[test]
    fn the_cox_snell_plot_positions_match_a_hand_calculation() {
        let mut sheet_cols = Vec::new();
        let mut notes = Vec::new();
        // No censoring: modified Kaplan-Meier gives (i - 0.5) / n.
        let g = cox_snell_plot(&[0.5, 1.0, 2.0], &[true, true, true], &mut sheet_cols, &mut notes).unwrap();
        let ColumnData::Numeric(pct) = &sheet_cols[1].data else { panic!("numbers expected") };
        assert!((pct[0] - 100.0 / 6.0).abs() < 1e-9);
        assert!((pct[1] - 50.0).abs() < 1e-9);
        assert!((pct[2] - 500.0 / 6.0).abs() < 1e-9);
        assert_eq!(g.plots.len(), 2);
        // With a censored case at 1: failures at 0.5, 2, 3 with at risk 4, 2, 1 and the censoring at 1 between.
        // Before and after each failure: 0.125, 0.4375 and 0.8125 (the means of the Kaplan-Meier steps).
        let mut sheet_cols = Vec::new();
        cox_snell_plot(&[0.5, 1.0, 2.0, 3.0], &[true, false, true, true], &mut sheet_cols, &mut notes).unwrap();
        let values = |c: &SheetColumn| match &c.data {
            ColumnData::Numeric(v) => v.to_vec(),
            _ => panic!("numbers expected"),
        };
        let (xs, ys) = (values(&sheet_cols[0]), values(&sheet_cols[1]));
        assert_eq!(xs, [0.5, 2.0, 3.0]);
        for (got, want) in ys.iter().zip([12.5, 43.75, 81.25]) {
            assert!((got - want).abs() < 1e-9, "{ys:?}");
        }
    }

    #[test]
    fn a_cox_snell_plot_without_a_failure_is_a_note_not_a_panic() {
        let mut sheet_cols = Vec::new();
        let mut notes = Vec::new();
        assert!(cox_snell_plot(&[1.0, 2.0], &[false, false], &mut sheet_cols, &mut notes).is_none());
        assert!(sheet_cols.is_empty());
        assert!(notes.iter().any(|n| n.contains("no probability plot")), "{notes:?}");
    }

    #[test]
    fn the_residual_plot_follows_the_percentile_graph_and_skips_windows() {
        let mut p = Project::new();
        let book = p.add_workbook("lrq");
        let x: Vec<f64> = (0..20).map(|i| f64::from(i % 2)).collect();
        let t: Vec<f64> =
            (0..20).map(|i| (2.0 - 0.5 * f64::from(i % 2) + 0.3 * (f64::from(i) * 1.7).sin()).exp()).collect();
        let c: Vec<f64> = (0..20).map(|i| f64::from(u8::from(i % 5 == 2))).collect();
        let cols: Vec<ColumnId> = [x, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let both =
            LifeRegressionSpec { graph: true, residual_plot: true, percentiles: vec![0.5], ..Default::default() };
        let out = p
            .analyze(&Request { columns: cols.clone(), rows: RowRange::All, tool: Tool::LifeRegression(both) })
            .unwrap();
        let percentile = out.new_graph.expect("the percentile graph");
        assert!(
            super::super::dist::plot_columns(&p, percentile).iter().all(|(_, y)| y.contains("life")),
            "percentile graph"
        );
        assert_eq!(out.more_graphs.len(), 1);
        assert!(p.graph(out.more_graphs[0]).unwrap().layers[0].plots.iter().any(|pl| pl.kind == PlotKind::Scatter));

        let windows =
            LifeRegressionSpec { windows: true, residual_plot: true, percentiles: Vec::new(), ..Default::default() };
        let (a, b): (Vec<f64>, Vec<f64>) =
            (0..20).map(|i| (1.0 + 0.1 * f64::from(i), 2.0 + 0.1 * f64::from(i))).unzip();
        let cols: Vec<ColumnId> = [(0..20).map(|i| f64::from(i % 2)).collect(), a, b]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let out =
            p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::LifeRegression(windows) }).unwrap();
        assert!(out.new_graph.is_none() && out.more_graphs.is_empty());
        assert!(out.notes.iter().any(|n| n.contains("not for failure windows")), "{:?}", out.notes);
    }

    #[test]
    fn life_regression_with_failure_windows() {
        let mut p = Project::new();
        let book = p.add_workbook("lrw");
        let nan = f64::NAN;
        // A covariate that shortens life; windows of 2 hours, a few exact, left- and right-censored rows.
        let x: Vec<f64> = (0..24).map(|i| f64::from(i % 2)).collect();
        let life: Vec<f64> =
            (0..24).map(|i| (2.0 - 0.6 * f64::from(i % 2) + 0.3 * (f64::from(i) * 1.7).sin()).exp()).collect();
        let (mut a, mut b) = (Vec::new(), Vec::new());
        for (i, t) in life.iter().enumerate() {
            if i < 4 {
                a.push(*t);
                b.push(*t);
            } else if *t > 9.0 {
                a.push(9.0);
                b.push(nan);
            } else if *t <= 2.0 {
                a.push(nan);
                b.push(2.0);
            } else {
                let hi = 2.0 * (t / 2.0).ceil();
                a.push(hi - 2.0);
                b.push(hi);
            }
        }
        let cols: Vec<ColumnId> = [x, a, b]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let spec = LifeRegressionSpec { windows: true, ..Default::default() };
        let out = p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::LifeRegression(spec) }).unwrap();
        let t = out.table.as_ref().unwrap();
        assert!(t.rows[1].1[0] < -0.3, "the covariate shortens life: {:?}", t.rows[1]);
        assert!(out.notes.iter().any(|n| n.contains("4 exact")), "{:?}", out.notes);
    }

    #[test]
    fn text_covariates_become_indicator_columns() {
        let mut p = Project::new();
        let book = p.add_workbook("factor");
        let groups = ["low", "mid", "high"];
        let g: Vec<String> = (0..36).map(|i| groups[i % 3].to_string()).collect();
        let t: Vec<f64> =
            (0..36).map(|i| (2.0 + [0.0, -0.4, -0.8][i % 3] + 0.3 * (f64::from(i as u8) * 1.9).sin()).exp()).collect();
        let c: Vec<f64> = (0..36).map(|i| if i % 7 == 3 { 1.0 } else { 0.0 }).collect();
        // The same groups as hand-made indicators against "high" (the first level in sorted order).
        let low: Vec<f64> = (0..36).map(|i| f64::from(u8::from(i % 3 == 0))).collect();
        let mid: Vec<f64> = (0..36).map(|i| f64::from(u8::from(i % 3 == 1))).collect();
        let gc = p.add_column(book, 0, Designation::Y, ColumnData::text(g)).unwrap();
        let add = |p: &mut Project, v: Vec<f64>| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let (tc, cc, lc, mc) = (add(&mut p, t), add(&mut p, c), add(&mut p, low), add(&mut p, mid));
        let values =
            |o: &Report| format!("{:?}", o.table.as_ref().unwrap().rows.iter().map(|r| &r.1).collect::<Vec<_>>());
        let names = |o: &Report| o.table.as_ref().unwrap().rows.iter().map(|r| r.0.clone()).collect::<Vec<_>>();
        let lr = |cols: Vec<ColumnId>| Request {
            columns: cols,
            rows: RowRange::All,
            tool: Tool::LifeRegression(LifeRegressionSpec { percentiles: Vec::new(), ..Default::default() }),
        };
        let a = p.analyze(&lr(vec![gc, tc, cc])).unwrap();
        let b = p.analyze(&lr(vec![lc, mc, tc, cc])).unwrap();
        assert_eq!(values(&a), values(&b));
        assert_eq!(names(&a)[1..3], ["A: low".to_string(), "A: mid".to_string()]);
        let cox = |cols: Vec<ColumnId>| Request {
            columns: cols,
            rows: RowRange::All,
            tool: Tool::Cox(CoxSpec { graph: false, ..Default::default() }),
        };
        let a = p.analyze(&cox(vec![gc, tc, cc])).unwrap();
        let b = p.analyze(&cox(vec![lc, mc, tc, cc])).unwrap();
        assert_eq!(values(&a), values(&b));
        assert_eq!(names(&a), ["A: low", "A: mid"]);
        assert!(a.notes.iter().any(|n| n.contains("A against high")), "{:?}", a.notes);

        // T524: "mid" as the reference level gives the indicators of high and low against it.
        let high: Vec<f64> = (0..36).map(|i| f64::from(u8::from(i % 3 == 2))).collect();
        let low: Vec<f64> = (0..36).map(|i| f64::from(u8::from(i % 3 == 0))).collect();
        let (hc, lc2) = (add(&mut p, high), add(&mut p, low));
        let reference = vec!["mid".to_string()];
        let lr_ref = |cols: Vec<ColumnId>, reference: Vec<String>| Request {
            columns: cols,
            rows: RowRange::All,
            tool: Tool::LifeRegression(LifeRegressionSpec { percentiles: Vec::new(), reference, ..Default::default() }),
        };
        let a = p.analyze(&lr_ref(vec![gc, tc, cc], reference.clone())).unwrap();
        let b = p.analyze(&lr_ref(vec![hc, lc2, tc, cc], Vec::new())).unwrap();
        assert_eq!(values(&a), values(&b));
        assert_eq!(names(&a)[1..3], ["A: high".to_string(), "A: low".to_string()]);
        assert!(a.notes.iter().any(|n| n.contains("A against mid")), "{:?}", a.notes);
        let cox_ref = Request {
            columns: vec![gc, tc, cc],
            rows: RowRange::All,
            tool: Tool::Cox(CoxSpec { graph: false, reference: reference.clone(), ..Default::default() }),
        };
        let a = p.analyze(&cox_ref).unwrap();
        assert_eq!(names(&a), ["A: high", "A: low"]);
        // A level no text covariate has is refused.
        let err = p.analyze(&lr_ref(vec![gc, tc, cc], vec!["medium".into()])).unwrap_err();
        assert!(err.to_string().contains("medium"), "{err}");

        // T526: a numeric column of 1, 2, 3 taken as a factor is the indicators of 2 and 3 against 1.
        let codes: Vec<f64> = (0..36).map(|i| f64::from(i % 3 + 1)).collect();
        let nc = add(&mut p, codes);
        p.column_mut(nc).unwrap().long_name = "Dose".into();
        let lr_f = |cols: Vec<ColumnId>, as_factor: Vec<String>, reference: Vec<String>| Request {
            columns: cols,
            rows: RowRange::All,
            tool: Tool::LifeRegression(LifeRegressionSpec {
                percentiles: Vec::new(),
                as_factor,
                reference,
                ..Default::default()
            }),
        };
        let a = p.analyze(&lr_f(vec![nc, tc, cc], vec!["Dose".into()], Vec::new())).unwrap();
        let b = p.analyze(&lr_f(vec![mc, hc, tc, cc], Vec::new(), Vec::new())).unwrap();
        assert_eq!(values(&a), values(&b));
        assert!(names(&a)[1].ends_with("Dose: 2") && names(&a)[2].ends_with("Dose: 3"), "{:?}", names(&a));
        // With 3 as the reference: the indicators of 1 and 2 against it.
        let a = p.analyze(&lr_f(vec![nc, tc, cc], vec!["Dose".into()], vec!["3".into()])).unwrap();
        let b = p.analyze(&lr_f(vec![lc2, mc, tc, cc], Vec::new(), Vec::new())).unwrap();
        assert_eq!(values(&a), values(&b));
        // Without the request it stays one numeric covariate; an unknown name is refused.
        let a = p.analyze(&lr_f(vec![nc, tc, cc], Vec::new(), Vec::new())).unwrap();
        assert!(names(&a)[1].ends_with("Dose"), "{:?}", names(&a));
        let err = p.analyze(&lr_f(vec![nc, tc, cc], vec!["Strain".into()], Vec::new())).unwrap_err();
        assert!(err.to_string().contains("Strain"), "{err}");
        let cox_f = Request {
            columns: vec![nc, tc, cc],
            rows: RowRange::All,
            tool: Tool::Cox(CoxSpec { graph: false, as_factor: vec!["Dose".into()], ..Default::default() }),
        };
        let n = names(&p.analyze(&cox_f).unwrap());
        assert!(n.len() == 2 && n[0].ends_with("Dose: 2") && n[1].ends_with("Dose: 3"), "{n:?}");

        // T527: the interaction of the text covariate with a numeric one is the products of its indicators with it.
        let x: Vec<f64> = (0..36).map(|i| (f64::from(i as u8) * 0.37).sin()).collect();
        let low: Vec<f64> = (0..36).map(|i| f64::from(u8::from(i % 3 == 0))).collect();
        let mid: Vec<f64> = (0..36).map(|i| f64::from(u8::from(i % 3 == 1))).collect();
        let lx: Vec<f64> = low.iter().zip(&x).map(|(a, b)| a * b).collect();
        let mx: Vec<f64> = mid.iter().zip(&x).map(|(a, b)| a * b).collect();
        let xc = add(&mut p, x);
        p.column_mut(xc).unwrap().long_name = "Load".into();
        let (lxc, mxc) = (add(&mut p, lx), add(&mut p, mx));
        let lr_i = |cols: Vec<ColumnId>, interactions: Vec<String>| Request {
            columns: cols,
            rows: RowRange::All,
            tool: Tool::LifeRegression(LifeRegressionSpec {
                percentiles: Vec::new(),
                interactions,
                ..Default::default()
            }),
        };
        let a = p.analyze(&lr_i(vec![gc, xc, tc, cc], vec!["A*Load".into()])).unwrap();
        let b = p.analyze(&lr_i(vec![lc, mc, xc, lxc, mxc, tc, cc], Vec::new())).unwrap();
        assert_eq!(values(&a), values(&b));
        let n = names(&a);
        assert!(n[4] == "A: low * H: Load" || n[4].starts_with("A: low * "), "{n:?}");
        assert_eq!(n.len(), 1 + 2 + 1 + 2 + 1, "intercept, 2 indicators, Load, 2 products, scale: {n:?}");
        // Cox takes it too; a term that is not two chosen covariates is refused.
        let cox_i = |interactions: Vec<String>| Request {
            columns: vec![gc, xc, tc, cc],
            rows: RowRange::All,
            tool: Tool::Cox(CoxSpec { graph: false, interactions, ..Default::default() }),
        };
        assert_eq!(names(&p.analyze(&cox_i(vec!["A*Load".into()])).unwrap()).len(), 5);
        for bad in ["A*Strain", "A*A", "A"] {
            assert!(p.analyze(&cox_i(vec![bad.into()])).is_err(), "{bad}");
        }
    }

    #[test]
    fn a_cox_frequency_counts_a_row_as_often_as_copies_of_it() {
        let mut p = Project::new();
        let book = p.add_workbook("coxfreq");
        let x = vec![0.0, 1.0, 0.0, 1.0, 1.0, 0.0];
        let t = vec![2.0, 5.0, 7.0, 3.0, 6.0, 4.0];
        let c = vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0];
        let f = vec![2.0, 1.0, 1.0, 3.0, 1.0, 1.0];
        let expand = |v: &[f64]| -> Vec<f64> { v.iter().zip(&f).flat_map(|(a, n)| vec![*a; *n as usize]).collect() };
        let mut add = |v: Vec<f64>| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let weighted = vec![add(x.clone()), add(t.clone()), add(c.clone()), add(f.clone())];
        let copies = vec![add(expand(&x)), add(expand(&t)), add(expand(&c))];
        let spec = CoxSpec { graph: false, frequency: true, ..Default::default() };
        let a = p.analyze(&Request { columns: weighted, rows: RowRange::All, tool: Tool::Cox(spec) }).unwrap();
        let plain = CoxSpec { graph: false, ..Default::default() };
        let b = p.analyze(&Request { columns: copies, rows: RowRange::All, tool: Tool::Cox(plain) }).unwrap();
        let values = |o: &Report| o.table.as_ref().unwrap().rows.iter().map(|r| r.1.clone()).collect::<Vec<_>>();
        assert_eq!(values(&a), values(&b));
        assert!(a.notes[0].contains("9 cases"), "{:?}", a.notes);
    }

    #[test]
    fn a_cox_sheet_holds_the_covariance_and_correlation_matrices() {
        let mut p = Project::new();
        let book = p.add_workbook("cox");
        let mut add = |v: Vec<f64>| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let a = add(vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0]);
        let b = add(vec![2.0, 1.0, 4.0, 3.0, 7.0, 5.0, 8.0, 6.0]);
        let t = add(vec![4.0, 7.0, 2.0, 5.0, 8.0, 1.0, 9.0, 3.0]);
        let c = add(vec![0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0]);
        let spec = CoxSpec { graph: false, ..Default::default() };
        let r = p.analyze(&Request { columns: vec![a, b, t, c], rows: RowRange::All, tool: Tool::Cox(spec) }).unwrap();
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let col =
            |n: &str| sheet.columns.iter().find(|c| c.long_name.starts_with(n)).unwrap().numeric().unwrap().to_vec();
        let name = |id| {
            let c = p.column(id).unwrap();
            if c.long_name.is_empty() { c.short_name.clone() } else { c.long_name.clone() }
        };
        let se = col("Standard error");
        let cov = [col(&format!("Covariance {}", name(a))), col(&format!("Covariance {}", name(b)))];
        let corr = [col(&format!("Correlation {}", name(a))), col(&format!("Correlation {}", name(b)))];
        for i in 0..2 {
            assert!((cov[i][i] - se[i] * se[i]).abs() < 1e-12 * cov[i][i]);
            assert!((corr[i][i] - 1.0).abs() < 1e-12);
        }
        assert!((cov[0][1] - cov[1][0]).abs() < 1e-12);
        assert!((corr[0][1] - cov[0][1] / (se[0] * se[1])).abs() < 1e-12);
    }

    #[test]
    fn a_cox_model_reports_hazard_ratios_and_a_survival_graph() {
        let mut p = Project::new();
        let book = p.add_workbook("cox");
        let x: Vec<f64> = (0..30).map(|i| f64::from(i % 2)).collect();
        // Group 1 fails about twice as fast.
        let t: Vec<f64> = (0..30).map(|i| (5.0 + f64::from(i * 7 % 11)) / (1.0 + f64::from(i % 2))).collect();
        let c: Vec<f64> = (0..30).map(|i| if i % 9 == 4 { 1.0 } else { 0.0 }).collect();
        let cols: Vec<ColumnId> = [x, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let out =
            p.analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::Cox(Default::default()) }).unwrap();
        let t = out.table.as_ref().unwrap();
        assert!(t.rows[0].1[4] > 1.5, "the hazard ratio of group 1: {:?}", t.rows[0]);
        assert!(out.notes[0].contains("30 cases") && out.notes[1].contains("likelihood ratio"), "{:?}", out.notes);
        let gc = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(gc[0].1, "Survival at the means");
    }

    #[test]
    fn a_covariate_shortens_life_in_the_regression() {
        let mut p = Project::new();
        let book = p.add_workbook("lr");
        let x: Vec<f64> = (0..20).map(|i| f64::from(i % 2)).collect();
        let t: Vec<f64> =
            (0..20).map(|i| (2.0 - 0.8 * f64::from(i % 2) + 0.3 * (f64::from(i) * 1.3).sin()).exp()).collect();
        let c: Vec<f64> = (0..20).map(|i| if i % 7 == 3 { 1.0 } else { 0.0 }).collect();
        let cols: Vec<ColumnId> = [x, t, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        let out = p
            .analyze(&Request { columns: cols, rows: RowRange::All, tool: Tool::LifeRegression(Default::default()) })
            .unwrap();
        let t = out.table.as_ref().unwrap();
        assert_eq!(t.rows.len(), 3, "intercept, covariate, scale");
        assert!((t.rows[1].1[0] + 0.8).abs() < 0.2, "{:?}", t.rows[1]);
        assert!(out.notes[0].contains("20 rows, 17 failures"), "{:?}", out.notes);
    }

    #[test]
    fn interval_and_left_censored_rows_are_counted_and_fitted() {
        let mut p = Project::new();
        let book = p.add_workbook("ic");
        let s = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN, 10.0, 20.0, 5.0, 30.0, 12.0]))
            .unwrap();
        let e = p
            .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0, 30.0, 5.0, f64::NAN, 18.0]))
            .unwrap();
        let out = p
            .analyze(&Request {
                columns: vec![s, e],
                rows: RowRange::All,
                tool: Tool::LifeDistArbitrary(Default::default()),
            })
            .unwrap();
        let row = &out.table.as_ref().unwrap().rows[0].1;
        assert_eq!(&row[..5], &[6.0, 1.0, 1.0, 1.0, 3.0]);
        assert!(row[5] > 0.0 && row[6] > 0.0, "{row:?}");
        let gc = super::super::dist::plot_columns(&p, out.new_graph.unwrap());
        assert_eq!(gc[1].1, "Percent surviving");
        let bad = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![40.0])).unwrap();
        assert!(
            p.analyze(&Request {
                columns: vec![bad, e],
                rows: RowRange::All,
                tool: Tool::LifeDistArbitrary(Default::default())
            })
            .is_err()
        );
    }
}

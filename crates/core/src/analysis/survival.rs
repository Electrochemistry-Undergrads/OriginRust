//! Statistics > Survival Analysis > Kaplan-Meier Estimator as a tool of `Project::analyze`. The numerics are in
//! `argos_calc` (`survival`); what the tool computes and reports is written down in `docs/spec/statistics.md`,
//! section 20.
//!
//! The chosen columns are the time column, the censor column and, optionally, a grouping column (numbers or text),
//! in that order, as Origin's dialog takes them. A case counts as censored when its censor cell equals one of the
//! censoring values.

use super::dist::{GraphPlot, Output, XyGraph};
use super::roc::is_positive as cell_equals;
use super::statistics::{cell_left_out, num};
use super::*;
use crate::graph::{PlotKind, ScaleKind};

/// The most groups one run takes; a near-unique grouping column (an ID) is refused.
const MAX_GROUPS: usize = 1000;

/// What [`Tool::KaplanMeier`] does.
#[derive(Debug, Clone, PartialEq)]
pub struct KaplanMeierSpec {
    /// The value of the censor column that marks a censored case (a number or a text), or several separated by
    /// commas (Origin's "Censoring Value(s)"). Cells are compared by value; Origin's default is 1.
    pub censor: String,
    /// Confidence level of the quartile and mean limits (and of the limits of the curve), in percent.
    pub confidence: f64,
    /// Write the quartile survival times with their limits.
    pub quartiles: bool,
    /// Write the mean survival time with its standard error and limits.
    pub mean: bool,
    /// Rank tests of the groups (need a grouping column with at least two groups).
    pub log_rank: bool,
    pub breslow: bool,
    pub tarone_ware: bool,
    /// Make a graph of the survival curves with a mark at every censored case.
    pub curve: bool,
    /// Add the confidence limits of the curve to the graph.
    pub band: bool,
    /// Log-log limits of the curve instead of the linear ones (T531; the quartile limits stay linear, as Origin's).
    pub loglog: bool,
    /// The last chosen column holds each row's frequency (count) (T429).
    pub frequency: bool,
    /// Columns and a graph of the cumulative distribution `1 - S`.
    pub one_minus: bool,
    /// Columns and a graph of the cumulative hazard `-ln S` (what Origin's "Hazard" plot shows).
    pub hazard: bool,
    /// Columns and a graph of `ln S`.
    pub log_survival: bool,
    /// The chosen tests for every pair of groups (three or more groups), without a correction for multiplicity.
    pub pairwise: bool,
}

impl Default for KaplanMeierSpec {
    fn default() -> Self {
        KaplanMeierSpec {
            censor: "1".into(),
            confidence: 95.0,
            quartiles: true,
            mean: true,
            log_rank: false,
            breslow: false,
            tarone_ware: false,
            curve: true,
            band: false,
            loglog: false,
            frequency: false,
            one_minus: false,
            hazard: false,
            log_survival: false,
            pairwise: false,
        }
    }
}

fn label_column(name: &str, values: Vec<String>) -> SheetColumn {
    SheetColumn {
        designation: Designation::Label,
        long_name: name.to_string(),
        units: String::new(),
        comments: String::new(),
        data: ColumnData::text(values),
    }
}

/// A numeric column: `table` is the title of the table of Origin's report that it belongs to (the comment row), `units`
/// the group it describes (the units row).
fn number_column(name: &str, table: &str, units: &str, designation: Designation, values: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.to_string(),
        units: units.to_string(),
        comments: table.to_string(),
        data: ColumnData::numeric(values),
    }
}

/// The censoring values of a list such as `0, 2`, each with its number where it is one. A text with a comma may also
/// be one value (`lost, moved`), so the whole text is taken along with its parts.
pub(super) fn censoring_values(list: &str) -> Result<Vec<(String, Option<f64>)>, AnalysisError> {
    let whole = list.contains(',').then_some(list);
    let values: Vec<(String, Option<f64>)> = list
        .split(',')
        .chain(whole)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(|v| (v.to_string(), v.parse::<f64>().ok()))
        .collect();
    if list.split(',').all(|v| v.trim().is_empty()) {
        return Err(AnalysisError::BadOption("give the value of the censor column that marks a censored case".into()));
    }
    Ok(values)
}

/// Whether a censor cell holds one of the censoring values; `None` for a missing cell.
pub(super) fn is_censoring_value(c: &Column, row: usize, values: &[(String, Option<f64>)]) -> Option<bool> {
    let mut any = false;
    for (text, number) in values {
        any |= cell_equals(c, row, text, *number)?;
    }
    Some(any)
}

/// The group a case belongs to, as text; `None` for a missing cell.
pub(super) fn group_cell(c: &Column, row: usize) -> Option<String> {
    if let Some(t) = c.data.text_cell(row) {
        let t = t.trim();
        return (!t.is_empty()).then(|| t.to_string());
    }
    let v = c.numeric()?.get(row).copied().filter(|v| !v.is_nan())?;
    Some(group_value(v))
}

/// The text of a numeric group value. Two values are two groups (dates, lot numbers, decimal levels), so it is not
/// rounded as a printed result is: a whole number is written in full, another value with the digits that tell it apart
/// up to 15 significant ones (0.1 + 0.2 is still 0.3).
fn group_value(v: f64) -> String {
    let whole = v.fract() == 0.0 && v.abs() < 9e15;
    let v = if whole { v } else { format!("{v:.14e}").parse().unwrap_or(v) };
    if v == 0.0 {
        "0".into()
    } else if v.is_finite() && !(1e-6..9e15).contains(&v.abs()) {
        format!("{v:e}")
    } else {
        format!("{v}")
    }
}

#[cfg(test)]
mod group_tests {
    use super::group_value;

    #[test]
    fn different_values_are_different_groups() {
        let text = |v: &[f64]| v.iter().map(|&v| group_value(v)).collect::<Vec<_>>();
        assert_eq!(text(&[20240112.0, 20240305.0]), ["20240112", "20240305"]);
        assert_eq!(text(&[298.15, 298.18, 1.23451, 1.23452]), ["298.15", "298.18", "1.23451", "1.23452"]);
        assert_eq!(text(&[1.0, -2.0, 0.0, -0.0, 0.1 + 0.2]), ["1", "-2", "0", "0", "0.3"]);
        assert_eq!(text(&[1234567890123456.0, 1234567890123457.0]), ["1234567890123456", "1234567890123457"]);
        assert_eq!(text(&[1.5e-9, 1e300]), ["1.5e-9", "1e300"]);
    }
}

pub(super) fn run(
    spec: &KaplanMeierSpec,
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
    if columns.len() < 2 || columns.len() > 3 {
        return Err(AnalysisError::BadOption(
            "the Kaplan-Meier estimator takes two or three columns: time, censor and, optionally, group (and the frequency last)".into(),
        ));
    }
    if matches!(rows, RowRange::XBetween(..)) {
        return Err(AnalysisError::BadOption(
            "the Kaplan-Meier estimator has no X range to limit; choose rows with a row range".into(),
        ));
    }
    let column = |id: ColumnId| sheet.column(id).ok_or(AnalysisError::NoSuchColumn(id));
    let time_col = column(columns[0])?;
    let censor_col = column(columns[1])?;
    let group_col = columns.get(2).map(|id| column(*id)).transpose()?;
    let times = sheet.values_of(time_col).ok_or_else(|| AnalysisError::NotNumeric(time_col.short_name.clone()))?;
    let n = [time_col.data.len(), censor_col.data.len()].into_iter().chain(group_col.map(|g| g.data.len())).max();
    let n = n.filter(|n| *n > 0).ok_or_else(|| AnalysisError::Empty(time_col.short_name.clone()))?;
    let (first, last) = resolve_rows(rows, &time_col.short_name, &[], n)?;

    // Cases per group, in the order of the group labels (numbers by value, otherwise as text).
    let mut cases: Vec<(String, Vec<f64>, Vec<bool>)> = Vec::new();
    let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    let mut total = 0usize;
    for row in first..=last {
        let t = times.get(row).copied().unwrap_or(f64::NAN);
        // A masked or filtered censor or group cell leaves the case out, as a masked time does (T255).
        if cell_left_out(sheet, censor_col, row) || group_col.is_some_and(|g| cell_left_out(sheet, g, row)) {
            continue;
        }
        let Some(is_censored) = is_censoring_value(censor_col, row, &censor_values) else { continue };
        if t.is_nan() {
            continue;
        }
        let label = match group_col {
            Some(g) => match group_cell(g, row) {
                Some(l) => l,
                None => continue,
            },
            None => column_label(time_col),
        };
        let copies = super::lifedist::count_of(&counts, row)?;
        if copies == 0 {
            continue;
        }
        let k = match index.get(&label) {
            Some(&k) => k,
            None => {
                if cases.len() >= MAX_GROUPS {
                    return Err(AnalysisError::BadOption(format!(
                        "the grouping column has more than {MAX_GROUPS} different values; choose a column with fewer groups"
                    )));
                }
                index.insert(label.clone(), cases.len());
                cases.push((label, Vec::new(), Vec::new()));
                cases.len() - 1
            }
        };
        for _ in 0..copies {
            cases[k].1.push(t);
            cases[k].2.push(is_censored);
        }
        total += copies;
        super::lifedist::check_total(total)?;
    }
    if cases.is_empty() {
        return Err(AnalysisError::Empty(time_col.short_name.clone()));
    }
    if group_col.is_some() {
        if cases.iter().all(|c| c.0.parse::<f64>().is_ok()) {
            cases.sort_by(|a, b| a.0.parse::<f64>().unwrap().total_cmp(&b.0.parse::<f64>().unwrap()));
        } else {
            cases.sort_by(|a, b| a.0.cmp(&b.0));
        }
    }

    let mut headers = vec!["N", "Events", "Censored", "Percent censored"];
    if spec.quartiles {
        headers.extend([
            "25%",
            "25% lower",
            "25% upper",
            "50%",
            "50% lower",
            "50% upper",
            "75%",
            "75% lower",
            "75% upper",
        ]);
    }
    if spec.mean {
        headers.extend(["Mean", "Mean SE", "Mean lower", "Mean upper"]);
    }
    let mut table = ResultTable::new(&headers);
    let mut notes = Vec::new();
    let mut fits = Vec::new();
    let opt = |v: Option<f64>| v.unwrap_or(f64::NAN);
    for (label, t, c) in &cases {
        let km =
            calc::kaplan_meier(t, c, spec.confidence).map_err(|e| AnalysisError::BadOption(format!("{label}: {e}")))?;
        let mut v = vec![km.n as f64, km.events as f64, km.censored as f64, km.censored as f64 / km.n as f64];
        if spec.quartiles {
            for q in &km.quartiles {
                v.extend([opt(q.estimate), opt(q.lower), opt(q.upper)]);
            }
        }
        if spec.mean {
            v.extend([km.mean, km.mean_se, km.mean_lower, km.mean_upper]);
        }
        table.push_row(label.clone(), v.clone(), vec![String::new(); v.len()]);
        let mut line = format!("{label}: {} cases, {} events, {} censored", km.n, km.events, km.censored);
        if spec.quartiles {
            let q = |x: Option<f64>| x.map_or("not reached".to_string(), num);
            let parts: Vec<String> = km
                .quartiles
                .iter()
                .map(|k| format!("{}% {} ({} to {})", num(k.percent), q(k.estimate), q(k.lower), q(k.upper)))
                .collect();
            line.push_str(&format!("; quartile survival times {}", parts.join(", ")));
        }
        if spec.mean {
            line.push_str(&format!(
                "; mean {} (standard error {}, {}% limits {} to {})",
                num(km.mean),
                num(km.mean_se),
                num(spec.confidence),
                num(km.mean_lower),
                num(km.mean_upper)
            ));
        }
        notes.push(format!("{line}."));
        if spec.mean && km.rows.last().is_some_and(|r| r.censored) {
            // Origin's remark under the mean estimate.
            notes.push(format!("{label}: the mean is underestimated because the largest observation is censored."));
        }
        fits.push((label.clone(), km));
    }

    // Rank tests of the groups.
    let wanted: Vec<calc::RankTest> = [
        (spec.log_rank, calc::RankTest::LogRank),
        (spec.breslow, calc::RankTest::Breslow),
        (spec.tarone_ware, calc::RankTest::TaroneWare),
    ]
    .into_iter()
    .filter_map(|(on, t)| on.then_some(t))
    .collect();
    let mut tests: Vec<(calc::RankTest, calc::RankResult)> = Vec::new();
    if !wanted.is_empty() {
        let groups: Vec<(Vec<f64>, Vec<bool>)> = cases.iter().map(|c| (c.1.clone(), c.2.clone())).collect();
        if groups.len() < 2 {
            notes.push("The tests of groups need a grouping column with at least two groups; none was run.".into());
        } else {
            for t in wanted {
                let r = calc::rank_test(&groups, t).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
                notes.push(format!(
                    "{} test: chi-square {}, {} degrees of freedom, Prob>chi-square {}.",
                    t.name(),
                    num(r.chi_square),
                    r.df,
                    num(r.p)
                ));
                tests.push((t, r));
            }
        }
    }
    // Every pair of groups on its own.
    let mut pairs: Vec<(String, String, Vec<(f64, f64)>)> = Vec::new();
    if spec.pairwise {
        if cases.len() < 3 {
            notes.push("Pairwise comparisons need three or more groups; none was made.".into());
        } else if tests.is_empty() {
            notes.push("Pairwise comparisons need at least one of the tests of groups; none was made.".into());
        } else if cases.len() > MAX_COMPARED_LEVELS {
            notes.push(format!(
                "Pairwise comparisons are made for at most {MAX_COMPARED_LEVELS} groups; with {} none was made.",
                cases.len()
            ));
        } else {
            for a in 0..cases.len() {
                for b in a + 1..cases.len() {
                    let (ga, gb) = (&cases[a], &cases[b]);
                    // There is nothing to compare without an event at which both groups are still at risk and not
                    // every case at risk fails (which can happen only at the largest time).
                    let last = |t: &[f64]| t.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    let both = last(&ga.1).min(last(&gb.1));
                    let end = last(&ga.1).max(last(&gb.1));
                    let survivor = [ga, gb].iter().any(|g| g.1.iter().zip(&g.2).any(|(&t, &c)| c && t == end));
                    let informative = [ga, gb].iter().any(|g| {
                        g.1.iter().zip(&g.2).any(|(&t, &c)| !c && t >= 0.0 && t <= both && (t < end || survivor))
                    });
                    let groups = [(ga.1.clone(), ga.2.clone()), (gb.1.clone(), gb.2.clone())];
                    let mut values = Vec::new();
                    for (t, _) in &tests {
                        let (chi, pv) = match calc::rank_test(&groups, *t) {
                            Ok(r) if informative => (r.chi_square, r.p),
                            _ => (f64::NAN, f64::NAN),
                        };
                        values.push((chi, pv));
                        notes.push(format!(
                            "{} and {}, {} test: chi-square {}, Prob>chi-square {}.",
                            ga.0,
                            gb.0,
                            t.name(),
                            num(chi),
                            num(pv)
                        ));
                    }
                    pairs.push((ga.0.clone(), gb.0.clone(), values));
                }
            }
            notes.push(
                "Pairwise comparisons use the two groups of each pair only; the probabilities are not corrected for \
                 the number of comparisons."
                    .into(),
            );
        }
    }
    notes.push(format!(
        "Product-limit estimate with Greenwood standard errors; {} cases censored where the {} column equals {censor}. \
         Quartile limits come from the linear limits of the curve, the mean is cut off at the largest time.",
        cases.iter().map(|c| c.2.iter().filter(|x| **x).count()).sum::<usize>(),
        censor_col.short_name
    ));

    // The result sheet follows the tables of Origin's report (spec section 20.1): the summary of events and censored
    // values, then per group the survival estimates, the quartile estimates and the mean estimate, then the tests of
    // equality over groups; the title of each table is in the comment row, the group in the units row. The curves
    // (the step function and the censored cases, Argos's own plot data) come last.
    const SUMMARY: &str = "Summary of Event and Censored Values";
    let level = if spec.confidence.fract() == 0.0 {
        format!("{}", spec.confidence as i64)
    } else {
        format!("{}", spec.confidence)
    };
    let mut on_sheet = vec![SheetColumn {
        comments: SUMMARY.into(),
        ..label_column("Group", table.rows.iter().map(|(l, _)| l.clone()).collect())
    }];
    for (i, h) in ["Total", "Events", "Censored", "Percent Censored"].into_iter().enumerate() {
        on_sheet.push(number_column(h, SUMMARY, "", Designation::Y, table.rows.iter().map(|(_, v)| v[i]).collect()));
    }
    for (label, km) in &fits {
        const SURVIVAL: &str = "Kaplan-Meier Survival Estimates";
        on_sheet.push(number_column("Time", SURVIVAL, label, Designation::Y, km.rows.iter().map(|r| r.time).collect()));
        on_sheet.push(SheetColumn {
            units: label.clone(),
            comments: SURVIVAL.into(),
            ..label_column("Status", km.rows.iter().map(|r| if r.censored { "+" } else { "" }.to_string()).collect())
        });
        let at = |f: &dyn Fn(f64, f64) -> f64| {
            km.rows.iter().map(|r| r.survival.map_or(f64::NAN, |(s, se)| f(s, se))).collect()
        };
        on_sheet.push(number_column("Cumulative Survival", SURVIVAL, label, Designation::Y, at(&|s, _| s)));
        on_sheet.push(number_column("Standard Error", SURVIVAL, label, Designation::Y, at(&|_, se| se)));
        on_sheet.push(number_column(
            "Cumulative Event",
            SURVIVAL,
            label,
            Designation::Y,
            km.rows.iter().map(|r| r.events as f64).collect(),
        ));
        on_sheet.push(number_column(
            "Number Remaining",
            SURVIVAL,
            label,
            Designation::Y,
            km.rows.iter().map(|r| r.at_risk as f64).collect(),
        ));
        if spec.quartiles {
            const QUARTILES: &str = "Quartile Estimates";
            let nan = |v: Option<f64>| v.unwrap_or(f64::NAN);
            let columns = [
                ("Percent Failures".to_string(), km.quartiles.iter().map(|q| q.percent).collect::<Vec<f64>>()),
                ("Estimate".to_string(), km.quartiles.iter().map(|q| nan(q.estimate)).collect()),
                (format!("{level}% LCL"), km.quartiles.iter().map(|q| nan(q.lower)).collect()),
                (format!("{level}% UCL"), km.quartiles.iter().map(|q| nan(q.upper)).collect()),
            ];
            for (name, values) in columns {
                on_sheet.push(number_column(&name, QUARTILES, label, Designation::Y, values));
            }
        }
        if spec.mean {
            const MEAN: &str = "Mean Estimate";
            let columns = [
                ("Estimate".to_string(), km.mean),
                ("Std.Error".to_string(), km.mean_se),
                (format!("{level}% LCL"), km.mean_lower),
                (format!("{level}% UCL"), km.mean_upper),
            ];
            for (name, v) in columns {
                on_sheet.push(number_column(&name, MEAN, label, Designation::Y, vec![v]));
            }
        }
    }
    if !tests.is_empty() {
        const TESTS: &str = "Test of Equality over Groups";
        let name = |t: calc::RankTest| match t {
            calc::RankTest::LogRank => "Log Rank",
            calc::RankTest::Breslow => "Breslow",
            calc::RankTest::TaroneWare => "Tarone-Ware",
        };
        on_sheet.push(SheetColumn {
            comments: TESTS.into(),
            ..label_column("Test", tests.iter().map(|t| name(t.0).to_string()).collect())
        });
        let chi = tests.iter().map(|t| t.1.chi_square).collect();
        on_sheet.push(number_column("Chi-Square", TESTS, "", Designation::Y, chi));
        let df = tests.iter().map(|t| t.1.df as f64).collect();
        on_sheet.push(number_column("df", TESTS, "", Designation::Y, df));
        let p = tests.iter().map(|t| t.1.p).collect();
        on_sheet.push(number_column("Prob>Chi-Square", TESTS, "", Designation::Y, p));
    }
    if !pairs.is_empty() {
        const PAIRS: &str = "Pairwise Comparisons";
        on_sheet.push(SheetColumn {
            comments: PAIRS.into(),
            ..label_column("Group 1", pairs.iter().map(|p| p.0.clone()).collect())
        });
        on_sheet.push(SheetColumn {
            comments: PAIRS.into(),
            ..label_column("Group 2", pairs.iter().map(|p| p.1.clone()).collect())
        });
        for (k, (t, _)) in tests.iter().enumerate() {
            let chi = pairs.iter().map(|p| p.2[k].0).collect();
            on_sheet.push(number_column(&format!("{} Chi-Square", t.name()), PAIRS, "", Designation::Y, chi));
            let pv = pairs.iter().map(|p| p.2[k].1).collect();
            on_sheet.push(number_column(&format!("{} Prob>Chi-Square", t.name()), PAIRS, "", Designation::Y, pv));
        }
    }
    let mut plots = Vec::new();
    let mut band_plots = Vec::new();
    let mut dotted = Vec::new();
    // Per group: its label and the curve (x, survival) and censored cases (time, survival) for the other graphs.
    let mut curve_data: Vec<CurveData> = Vec::new();
    for (label, km) in &fits {
        // The curve as step vertices, starting at (0, 1) and running on to the largest time.
        let mut x = vec![0.0];
        let mut y = vec![1.0];
        let (mut lo, mut hi) = (vec![1.0], vec![1.0]);
        for s in &km.steps {
            let (l, u) = if spec.loglog {
                calc::survival::loglog_limits(s.survival, s.se, spec.confidence)
                    .map_err(|e| AnalysisError::BadOption(e.to_string()))?
            } else {
                (s.lower, s.upper)
            };
            x.extend([s.time, s.time]);
            y.extend([*y.last().unwrap(), s.survival]);
            lo.extend([*lo.last().unwrap(), l]);
            hi.extend([*hi.last().unwrap(), u]);
        }
        if km.last_time > *x.last().unwrap() {
            x.push(km.last_time);
            y.push(*y.last().unwrap());
            lo.push(*lo.last().unwrap());
            hi.push(*hi.last().unwrap());
        }
        curve_data.push(CurveData { label: label.clone(), x: x.clone(), y: y.clone(), marks: km.censor_marks() });
        const CURVE: &str = "Survival curve";
        let xi = on_sheet.len();
        on_sheet.push(number_column("Curve time", CURVE, label, Designation::X, x));
        on_sheet.push(number_column("Curve survival", CURVE, label, Designation::Y, y));
        let (m_t, m_s): (Vec<f64>, Vec<f64>) = km.censor_marks().into_iter().unzip();
        let mi = on_sheet.len();
        on_sheet.push(number_column("Censored time", CURVE, label, Designation::X, m_t));
        on_sheet.push(number_column("Survival at censored", CURVE, label, Designation::Y, m_s));
        plots.push(GraphPlot { x: xi, y: xi + 1, kind: PlotKind::Line, label: label.clone(), line_of: None });
        let curve_index = plots.len() - 1;
        if !km.rows.iter().all(|r| !r.censored) {
            plots.push(GraphPlot {
                x: mi,
                y: mi + 1,
                kind: PlotKind::Scatter,
                label: format!("{label} censored"),
                line_of: Some(curve_index),
            });
        }
        if spec.band {
            let li = on_sheet.len();
            // Origin's survival-function sheet names them "95% UCI" and "95% LCI", upper limit first.
            on_sheet.push(number_column(&format!("{level}% UCI"), CURVE, label, Designation::Y, hi));
            on_sheet.push(number_column(&format!("{level}% LCI"), CURVE, label, Designation::Y, lo));
            band_plots.push((li, xi, curve_index, label.clone()));
        }
    }
    for (li, xi, curve_index, label) in band_plots {
        for (k, what) in ["upper", "lower"].into_iter().enumerate() {
            plots.push(GraphPlot {
                x: xi,
                y: li + k,
                kind: PlotKind::Line,
                label: format!("{label} {what} limit"),
                line_of: Some(curve_index),
            });
            dotted.push(plots.len() - 1);
        }
    }

    let time_title =
        if time_col.long_name.is_empty() { time_col.short_name.clone() } else { time_col.long_name.clone() };
    let survival_graph = spec.curve.then(|| XyGraph {
        plots,
        x_scale: ScaleKind::Linear,
        y_scale: ScaleKind::Linear,
        x_title: time_title.clone(),
        y_title: "Survival probability".into(),
        // Origin's survival graph runs from -0.02 to 1.02 on the vertical axis, so limits beyond 0 and 1 are cut by the
        // frame; its limits are drawn dotted.
        look: super::dist::Look { y_range: Some((-0.02, 1.02)), dotted, ..Default::default() },
    });
    let mut graphs: Vec<XyGraph> = survival_graph.into_iter().collect();
    let transforms: [(bool, Transform); 3] =
        [(spec.one_minus, Transform::OneMinus), (spec.hazard, Transform::Hazard), (spec.log_survival, Transform::Log)];
    for (wanted, transform) in transforms {
        if wanted {
            graphs.push(transform.graph(&curve_data, &time_title, &mut on_sheet));
        }
    }
    let mut graphs = graphs.into_iter();
    let graph = graphs.next();
    Ok(Output { table: Some(table), on_sheet, notes, graph, more_graphs: graphs.collect() })
}

/// The step curve and censored cases of one group.
struct CurveData {
    label: String,
    x: Vec<f64>,
    y: Vec<f64>,
    marks: Vec<(f64, f64)>,
}

/// A function of the survival estimate with its own columns and graph.
#[derive(Clone, Copy)]
enum Transform {
    OneMinus,
    Hazard,
    Log,
}

impl Transform {
    /// The value at survival `s`; where the curve has dropped to 0 the logarithm has none.
    fn value(self, s: f64) -> f64 {
        match self {
            Transform::OneMinus => 1.0 - s,
            // `+ 0.0` keeps -ln 1 from being -0.
            Transform::Hazard if s > 0.0 => -s.ln() + 0.0,
            Transform::Log if s > 0.0 => s.ln(),
            _ => f64::NAN,
        }
    }

    /// Adds the columns to the sheet and returns the graph of them.
    fn graph(self, data: &[CurveData], time_title: &str, on_sheet: &mut Vec<SheetColumn>) -> XyGraph {
        let (table, name, title) = match self {
            Transform::OneMinus => ("One minus survival", "One minus survival", "One Minus Survival Function"),
            Transform::Hazard => ("Hazard", "Hazard", "Hazard Function"),
            Transform::Log => ("Log survival", "Log survival", "Log Survival Function"),
        };
        let mut plots = Vec::new();
        for d in data {
            let xi = on_sheet.len();
            on_sheet.push(number_column(&format!("{name} time"), table, &d.label, Designation::X, d.x.clone()));
            let y = d.y.iter().map(|&s| self.value(s)).collect();
            on_sheet.push(number_column(name, table, &d.label, Designation::Y, y));
            plots.push(GraphPlot { x: xi, y: xi + 1, kind: PlotKind::Line, label: d.label.clone(), line_of: None });
            if !d.marks.is_empty() {
                let curve = plots.len() - 1;
                let mi = on_sheet.len();
                let t = d.marks.iter().map(|m| m.0).collect();
                on_sheet.push(number_column(&format!("{name} censored time"), table, &d.label, Designation::X, t));
                let v = d.marks.iter().map(|m| self.value(m.1)).collect();
                on_sheet.push(number_column(&format!("{name} at censored"), table, &d.label, Designation::Y, v));
                plots.push(GraphPlot {
                    x: mi,
                    y: mi + 1,
                    kind: PlotKind::Scatter,
                    label: format!("{} censored", d.label),
                    line_of: Some(curve),
                });
            }
        }
        let y_range = matches!(self, Transform::OneMinus).then_some((-0.02, 1.02));
        let legend_top_left = !matches!(self, Transform::Log);
        XyGraph {
            plots,
            x_scale: ScaleKind::Linear,
            y_scale: ScaleKind::Linear,
            x_title: time_title.to_string(),
            y_title: title.into(),
            look: super::dist::Look { y_range, legend_top_left, title: Some(title.into()), ..Default::default() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Time, censor (1 = censored) and a group column of text, ten cases.
    fn project() -> (Project, Vec<ColumnId>) {
        let time = vec![2.0, 3.0, 4.0, 4.0, 6.0, 1.0, 5.0, 7.0, 8.0, 9.0];
        let cens = vec![0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
        let group: Vec<String> =
            ["a", "a", "a", "a", "a", "b", "b", "b", "b", "b"].iter().map(|s| s.to_string()).collect();
        let mut p = Project::new();
        let book = p.add_workbook("km");
        let t = p.add_column(book, 0, Designation::Y, ColumnData::numeric(time)).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(cens)).unwrap();
        let g = p.add_column(book, 0, Designation::Y, ColumnData::text(group)).unwrap();
        (p, vec![t, c, g])
    }

    fn request(columns: Vec<ColumnId>, spec: KaplanMeierSpec) -> Request {
        Request { columns, rows: RowRange::All, tool: Tool::KaplanMeier(spec) }
    }

    #[test]
    fn one_group_gives_the_hand_worked_numbers_and_a_graph() {
        let (mut p, ids) = project();
        // First five cases: 2, 3+, 4, 4, 6+ : S(2) = 0.8, S(4) = 4/15 (see calc::survival).
        let r = p
            .analyze(&Request {
                columns: ids[..2].to_vec(),
                rows: RowRange::Rows(1, 5),
                tool: Tool::KaplanMeier(KaplanMeierSpec::default()),
            })
            .unwrap();
        assert!(r.message.contains("Kaplan-Meier") && r.message.contains("KaplanMeier1"), "{}", r.message);
        let t = r.table.unwrap();
        assert_eq!(t.rows.len(), 1);
        let v = &t.rows[0].1;
        assert_eq!((v[0], v[1], v[2]), (5.0, 3.0, 2.0));
        assert_eq!(v[4], 4.0, "25% quartile");
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let long: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert!(long.contains(&"Cumulative Survival") && long.contains(&"Curve time"), "{long:?}");
        let g = p.graph(r.new_graph.unwrap()).unwrap();
        assert_eq!(g.layers[0].plots.len(), 2, "the curve and its censor marks");
    }

    #[test]
    fn report_tables_and_unclamped_limits_follow_origin() {
        let (mut p, ids) = project();
        let spec = KaplanMeierSpec { band: true, log_rank: true, ..Default::default() };
        let r = p.analyze(&request(ids, spec)).unwrap();
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        // The title of each of Origin's tables is in the comment row, in Origin's order.
        let titles: Vec<&str> = sheet.columns.iter().map(|c| c.comments.as_str()).collect();
        let first = |t: &str| titles.iter().position(|x| *x == t).unwrap_or_else(|| panic!("no table {t}"));
        let order = [
            "Summary of Event and Censored Values",
            "Kaplan-Meier Survival Estimates",
            "Quartile Estimates",
            "Mean Estimate",
            "Test of Equality over Groups",
            "Survival curve",
        ];
        assert!(order.windows(2).all(|w| first(w[0]) < first(w[1])), "{titles:?}");
        let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
        for n in ["Cumulative Survival", "Number Remaining", "Percent Failures", "95% LCL", "Std.Error", "Log Rank"] {
            assert!(
                names.contains(&n) || sheet.columns.iter().any(|c| c.data.text_cell(0) == Some(n)),
                "{n}: {names:?}"
            );
        }
        // The limits of the curve are S -/+ z se, not cut off: the first upper limit exceeds 1 (Origin: 1.116...).
        let upper = sheet.columns.iter().find(|c| c.long_name == "95% UCI").unwrap().numeric().unwrap();
        assert!(upper.iter().any(|v| *v > 1.0), "{upper:?}");
        let lower = sheet.columns.iter().find(|c| c.long_name == "95% LCI").unwrap().numeric().unwrap();
        assert!(lower.iter().any(|v| *v < 0.0), "{lower:?}");
        // The graph is cut at -0.02 and 1.02 like Origin's; the limits are dotted.
        let layer = &p.graph(r.new_graph.unwrap()).unwrap().layers[0];
        assert_eq!((layer.y_axis.min, layer.y_axis.max), (Some(-0.02), Some(1.02)));
        assert!(layer.plots.iter().any(|pl| pl.line.dash == crate::graph::Dash::Dot));
    }

    #[test]
    fn log_log_limits_of_the_curve_stay_inside_zero_and_one() {
        // T531: the same data as above, whose linear limits leave [0, 1].
        let (mut p, ids) = project();
        let spec = KaplanMeierSpec { band: true, loglog: true, ..Default::default() };
        let r = p.analyze(&request(ids, spec)).unwrap();
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let col = |n: &str| sheet.columns.iter().find(|c| c.long_name == n).unwrap().numeric().unwrap().to_vec();
        let (upper, lower, y) = (col("95% UCI"), col("95% LCI"), col("Curve survival"));
        for ((u, l), s) in upper.iter().zip(&lower).zip(&y) {
            assert!(*l <= *s && *s <= *u && *l >= 0.0 && *u <= 1.0, "{l} {s} {u}");
            if *s > 0.0 && *s < 1.0 && u > l {
                // Back on the log-log scale the limits are symmetric about the estimate.
                let t = |v: f64| (-v.ln()).ln();
                assert!(((t(*l) - t(*s)) + (t(*u) - t(*s))).abs() < 1e-9, "{l} {s} {u}");
            }
        }
        // The calc function by itself: 0, 1 and no spread are their own limits.
        assert_eq!(calc::survival::loglog_limits(1.0, 0.1, 95.0).unwrap(), (1.0, 1.0));
        assert_eq!(calc::survival::loglog_limits(0.5, 0.0, 95.0).unwrap(), (0.5, 0.5));
    }

    #[test]
    fn several_censoring_values_and_the_other_curves() {
        let (mut p, ids) = project();
        // The group a of the fixture: censor values 0 and 1 are both given, so every case is censored.
        let both = KaplanMeierSpec { censor: "1, 0".into(), curve: false, ..Default::default() };
        let r = p.analyze(&request(ids[..2].to_vec(), both)).unwrap();
        assert_eq!(r.table.unwrap().rows[0].1[1], 0.0, "no events");
        let spec =
            KaplanMeierSpec { one_minus: true, hazard: true, log_survival: true, curve: false, ..Default::default() };
        let r = p.analyze(&request(ids[..2].to_vec(), spec.clone())).unwrap();
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let col = |n: &str| sheet.columns.iter().find(|c| c.long_name == n).unwrap().numeric().unwrap().to_vec();
        // The step curve of all ten cases (ties at 4); every value is the function of the survival vertex.
        let (one, hazard, log) = (col("One minus survival"), col("Hazard"), col("Log survival"));
        let s: Vec<f64> = one.iter().map(|v| 1.0 - v).collect();
        assert_eq!(one[0], 0.0);
        assert_eq!(hazard[0].to_bits(), 0.0f64.to_bits());
        for ((s, h), l) in s.iter().zip(&hazard).zip(&log) {
            if *s > 1e-12 {
                assert!((h + l).abs() < 1e-12 && (l - s.ln()).abs() < 1e-9, "{s} {h} {l}");
            }
        }
        // Three graphs without the survival one; the first is the result's graph.
        let g = p.graph(r.new_graph.unwrap()).unwrap();
        assert!(!g.layers[0].plots.is_empty());
        let with_all = p.analyze(&request(ids[..2].to_vec(), KaplanMeierSpec { curve: true, ..spec })).unwrap();
        assert!(with_all.new_graph.is_some());
    }

    #[test]
    fn pairwise_comparisons_of_three_groups() {
        let time = vec![1.0, 3.0, 5.0, 2.0, 4.0, 6.0, 7.0, 8.0, 9.0, 0.5, 0.6, 0.7];
        let group: Vec<f64> = vec![1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 3.0, 3.0, 3.0, 4.0, 4.0, 4.0];
        let censor = vec![0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0];
        let mut p = Project::new();
        let book = p.add_workbook("km");
        let t = p.add_column(book, 0, Designation::Y, ColumnData::numeric(time.clone())).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(censor)).unwrap();
        let g = p.add_column(book, 0, Designation::Y, ColumnData::numeric(group)).unwrap();
        let spec = KaplanMeierSpec { log_rank: true, pairwise: true, curve: false, ..Default::default() };
        let r = p.analyze(&request(vec![t, c, g], spec)).unwrap();
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let col = |n: &str| sheet.columns.iter().find(|c| c.long_name == n).unwrap().numeric().unwrap().to_vec();
        let chi = col("Log-rank Chi-Square");
        assert_eq!(chi.len(), 6);
        // The first pair on its own.
        let pair = [(time[0..3].to_vec(), vec![false; 3]), (time[3..6].to_vec(), vec![false; 3])];
        assert_eq!(chi[0], calc::rank_test(&pair, calc::RankTest::LogRank).unwrap().chi_square);
        // Group 4 is censored before any event of the others: nothing to compare.
        assert!(chi[2].is_nan() && chi[4].is_nan() && chi[5].is_nan(), "{chi:?}");
        assert!(r.notes.iter().any(|n| n.contains("not corrected")), "{:?}", r.notes);
        let two = KaplanMeierSpec { log_rank: true, pairwise: true, curve: false, ..Default::default() };
        let mut q = p.clone();
        let r = q
            .analyze(&Request { columns: vec![t, c, g], rows: RowRange::Rows(1, 6), tool: Tool::KaplanMeier(two) })
            .unwrap();
        assert!(r.notes.iter().any(|n| n.contains("three or more groups")), "{:?}", r.notes);
    }

    #[test]
    fn a_censoring_text_with_a_comma_is_still_one_value() {
        let mut p = Project::new();
        let book = p.add_workbook("km");
        let t = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 4.0])).unwrap();
        let text = ["lost, moved", "dead", "lost, moved", "dead"].map(str::to_string).to_vec();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::text(text)).unwrap();
        let spec = KaplanMeierSpec { censor: "lost, moved".into(), curve: false, ..Default::default() };
        let r = p.analyze(&request(vec![t, c], spec)).unwrap();
        let v = &r.table.unwrap().rows[0].1;
        assert_eq!((v[1], v[2]), (2.0, 2.0), "events and censored cases");
    }

    #[test]
    fn pairs_without_variance_are_missing_and_many_groups_are_not_paired() {
        // Groups 1 and 2 fail entirely at time 5: there is nothing to compare.
        let mut p = Project::new();
        let book = p.add_workbook("km");
        let time = vec![5.0, 5.0, 5.0, 5.0, 9.0, 8.0];
        let t = p.add_column(book, 0, Designation::Y, ColumnData::numeric(time)).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; 6])).unwrap();
        let group = vec![1.0, 1.0, 2.0, 2.0, 3.0, 3.0];
        let g = p.add_column(book, 0, Designation::Y, ColumnData::numeric(group)).unwrap();
        let spec =
            KaplanMeierSpec { censor: "0".into(), log_rank: true, pairwise: true, curve: false, ..Default::default() };
        let r = p.analyze(&request(vec![t, c, g], spec.clone())).unwrap();
        assert!(!r.notes.iter().any(|n| n.contains("chi-square -0")), "{:?}", r.notes);
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let chi = sheet.columns.iter().find(|c| c.long_name == "Log-rank Chi-Square").unwrap().numeric().unwrap();
        assert!(chi[0].is_nan() && chi[1] > 0.0, "{chi:?}");
        // One group more than are compared pair by pair.
        let n = MAX_COMPARED_LEVELS + 1;
        let time = (1..=n).map(|i| i as f64).collect();
        let t = p.add_column(book, 0, Designation::Y, ColumnData::numeric(time)).unwrap();
        let c = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0; n])).unwrap();
        let group = (1..=n).map(|i| i as f64).collect();
        let g = p.add_column(book, 0, Designation::Y, ColumnData::numeric(group)).unwrap();
        let r = p.analyze(&request(vec![t, c, g], spec)).unwrap();
        assert!(r.notes.iter().any(|n| n.contains("at most 64 groups")), "{:?}", r.notes);
        let sheet = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(!sheet.columns.iter().any(|c| c.comments == "Pairwise Comparisons"));
    }

    #[test]
    fn groups_and_tests_and_errors() {
        let (mut p, ids) = project();
        let spec =
            KaplanMeierSpec { log_rank: true, breslow: true, tarone_ware: true, curve: false, ..Default::default() };
        let r = p.analyze(&request(ids.clone(), spec.clone())).unwrap();
        assert!(r.new_graph.is_none());
        let t = r.table.unwrap();
        assert_eq!(t.rows.len(), 2);
        assert!(t.rows[0].0 == "a" && t.rows[1].0 == "b");
        assert!(r.notes.iter().any(|n| n.starts_with("Log-rank test")), "{:?}", r.notes);
        assert!(r.notes.iter().any(|n| n.starts_with("Tarone-Ware test")));
        // Tests without groups say so; bad input is refused.
        let one = p.analyze(&request(ids[..2].to_vec(), spec.clone())).unwrap();
        assert!(one.notes.iter().any(|n| n.contains("at least two groups")));
        assert!(p.analyze(&request(ids[..1].to_vec(), spec.clone())).is_err());
        assert!(p.analyze(&request(ids.clone(), KaplanMeierSpec { censor: " ".into(), ..spec.clone() })).is_err());
        assert!(p.analyze(&request(ids, KaplanMeierSpec { confidence: 100.0, ..spec })).is_err());
    }

    #[test]
    fn masked_group_and_censor_cells_leave_the_case_out() {
        // T255: as a masked time does.
        let (mut p, ids) = project();
        let spec = KaplanMeierSpec { log_rank: true, curve: false, ..Default::default() };
        let table = |p: &mut Project| format!("{:?}", p.analyze(&request(ids.clone(), spec.clone())).unwrap().table);
        let all = table(&mut p);
        let mut gone = p.clone();
        gone.column_mut(ids[0]).unwrap().mask.insert(1);
        let want = table(&mut gone);
        assert_ne!(all, want);
        for col in [ids[1], ids[2]] {
            let mut q = p.clone();
            q.column_mut(col).unwrap().mask.insert(1);
            assert_eq!(table(&mut q), want, "{col:?}");
        }
    }
}

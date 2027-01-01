//! The distribution tools of `Project::analyze`: distribution fit, probability plot and Q-Q plot. The numerics
//! are in `argos_calc` (`distfit`); what the tools compute and report is written down in
//! `docs/spec/statistics.md`, section 16.

use super::statistics::num;
use super::*;
use crate::format::format_origin_digits;
use crate::graph::{PlotKind, ScaleKind};
use calc::{DiscreteFamily, Family};

/// What a tool of this module produces.
pub(super) struct Output {
    pub table: Option<ResultTable>,
    pub on_sheet: Vec<SheetColumn>,
    pub notes: Vec<String>,
    pub graph: Option<XyGraph>,
    /// Graphs after the first (the loading plot and biplot of a principal component analysis).
    pub more_graphs: Vec<XyGraph>,
}

/// The graph of a probability plot: plots of columns of the result sheet (by position), axis scales and titles.
pub(super) struct XyGraph {
    pub plots: Vec<GraphPlot>,
    pub x_scale: ScaleKind,
    pub y_scale: ScaleKind,
    pub x_title: String,
    pub y_title: String,
    /// Looks beyond the plain scatter and line graph (the principal component graphs); all off by default.
    pub look: Look,
}

/// How a graph differs from the plain one: fixed limits, lines through zero, colours, labels from a column and a
/// second layer with axes of its own.
#[derive(Default)]
pub(super) struct Look {
    /// Lines through zero on both axes (the cross of a loading plot).
    pub cross_lines: bool,
    pub x_range: Option<(f64, f64)>,
    pub y_range: Option<(f64, f64)>,
    /// Only a lower limit of the vertical axis (the upper one stays automatic).
    pub y_min: Option<f64>,
    pub x_step: Option<f64>,
    pub y_step: Option<f64>,
    /// Labeled X tick positions to use in place of the numeric ticks.
    pub x_ticks: Vec<crate::graph::SpecialTick>,
    /// The angle of the X tick labels in degrees, for labels too long to stand side by side; 0 when unset.
    pub x_tick_angle: Option<f64>,
    /// Draw the axes on all four sides (a closed box).
    pub box_frame: bool,
    /// The line and symbol colour of a plot, by index in `plots`.
    pub colors: Vec<(usize, crate::color::Color)>,
    /// Data labels of a plot (index in `plots`) from a column of the result sheet (position), in a colour.
    pub labels: Vec<(usize, usize, crate::color::Color)>,
    /// The size of the data labels of `labels` in points (T29: the observation labels are smaller); 18 when unset.
    pub label_pt: Option<f64>,
    /// Symbol shape, size and colour (`None` keeps the plot's colour) of a plot, by index in `plots`.
    pub symbols: Vec<(usize, crate::graph::SymbolShape, f64, Option<crate::color::Color>)>,
    /// Plots drawn with a dotted line, by index in `plots`.
    pub dotted: Vec<usize>,
    /// Y error bars of a plot (index in `plots`) from a column of the result sheet (position) (T501).
    pub y_errors: Vec<(usize, usize)>,
    /// The column that the floating columns of a plot (index in `plots`) start from (position) (T776).
    pub bases: Vec<(usize, usize)>,
    /// The column whose values group a box chart of a plot (index in `plots`, column position) (T776).
    pub groups: Vec<(usize, usize)>,
    /// The graph is made of these instead, one panel each; only its title is used beside them (T776).
    pub panels: Vec<XyGraph>,
    /// The panels above one another instead of two in a row (the paired control charts).
    pub stacked: bool,
    /// What a control chart draws beside its plots (T792).
    pub control: Option<Box<super::controlchart::ControlLook>>,
    /// The long name of the graph window (Origin: "Scree Plot", "Loading Plot", "Biplot", "Scores Plot").
    pub title: Option<String>,
    /// Draw no legend (Origin's principal component graphs have none).
    pub no_legend: bool,
    /// The legend in this many columns at the top left (the canonical score plot).
    pub legend_columns: Option<u32>,
    /// The legend in the upper left corner: for curves that rise to the right, and clear of the forecasts at the right
    /// end of a series.
    pub legend_top_left: bool,
    pub overlay: Option<Overlay>,
}

/// A second layer over the first, with its own scales and its axes on the top and right edges.
pub(super) struct Overlay {
    pub plots: Vec<GraphPlot>,
    pub x_range: (f64, f64),
    pub y_range: (f64, f64),
    pub color: crate::color::Color,
    /// Data labels of a plot (index in `plots`) from a column of the result sheet.
    pub labels: Vec<(usize, usize)>,
}

impl Output {
    /// Moves the column positions of the graph plots by `by`, for a tool that writes `by` columns (the row labels
    /// and the result table) in front of the columns its plots were counted in.
    pub(super) fn shift_graphs(mut self, by: usize) -> Self {
        self.graph.iter_mut().chain(self.more_graphs.iter_mut()).for_each(|g| g.shift(by));
        self
    }
}

impl XyGraph {
    fn shift(&mut self, by: usize) {
        for p in &mut self.plots {
            p.x += by;
            p.y += by;
        }
        for (_, c) in self.look.y_errors.iter_mut().chain(&mut self.look.bases).chain(&mut self.look.groups) {
            *c += by;
        }
        for (_, c, _) in &mut self.look.labels {
            *c += by;
        }
        if let Some(c) = &mut self.look.control {
            c.shift(by);
        }
        self.look.panels.iter_mut().for_each(|g| g.shift(by));
    }
}

/// The long names of the X and Y columns of the plots of a graph's first layer (tests of the tools that build
/// their graphs from a result sheet).
#[cfg(test)]
pub(super) fn plot_columns(p: &Project, graph: WindowId) -> Vec<(String, String)> {
    let name = |id: ColumnId| p.column(id).map(|c| c.long_name.clone()).unwrap_or_default();
    p.graph(graph).expect("the graph exists").layers[0]
        .plots
        .iter()
        .map(|pl| (pl.x.map(name).unwrap_or_default(), name(pl.y)))
        .collect()
}

pub(super) struct GraphPlot {
    pub x: usize,
    pub y: usize,
    pub kind: PlotKind,
    pub label: String,
    /// A reference line: the index of the plot of points it belongs to (it gets that colour).
    pub line_of: Option<usize>,
}

pub(super) fn run(tool: &Tool, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    match tool {
        Tool::DistFit(spec) => dist_fit(spec, inputs),
        Tool::ProbPlot(spec) => prob_plot(spec, inputs),
        _ => unreachable!("only the distribution tools come here"),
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

fn number_column(name: &str, units: &str, designation: Designation, values: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.to_string(),
        units: units.to_string(),
        comments: String::new(),
        data: ColumnData::numeric(values),
    }
}

// ----- distribution fit ------------------------------------------------------------------------------------

/// What [`Tool::DistFit`] does: fit each family to each chosen column and test the fit, as Origin's Distribution Fit
/// does (estimates with 95 % limits, K-S, K-S modified and Anderson-Darling tests; spec section 16.1).
#[derive(Debug, Clone, PartialEq)]
pub struct DistFitSpec {
    /// The continuous families to fit, in the order of the result rows. Origin refuses the whole run when one of them
    /// cannot take the data (a lognormal for a number that is not above zero), and so does Argos.
    pub families: Vec<Family>,
    /// The discrete families (Binomial, Poisson). Not empty: a discrete run, and `families` is not used. Each value
    /// of a column is then a count (Origin's "Discrete" distribution type; spec section 16.1).
    pub discrete: Vec<DiscreteFamily>,
    /// The sample size `N` of a Binomial: the trials of each value (at least 1). Not used by the Poisson.
    pub sample_size: u32,
}

impl Default for DistFitSpec {
    fn default() -> Self {
        DistFitSpec { families: Family::ALL.to_vec(), discrete: Vec::new(), sample_size: 10 }
    }
}

/// The unit of each parameter of the family for data in `units`, in the order of `DistFit::params`: location and scale parameters carry the unit
/// of the data, shapes and the parameters of the logarithm none.
fn param_units(family: Family, units: &str) -> [String; 2] {
    let u = units.to_string();
    match family {
        Family::Normal => [u.clone(), u],
        Family::Lognormal => [String::new(), String::new()],
        Family::Exponential => [u, String::new()],
        Family::Gamma | Family::Weibull => [String::new(), u],
    }
}

/// The parameters of a fit as text, in the order of Origin's report.
fn param_text(family: Family, params: &[f64]) -> String {
    let names = family.param_names();
    family.report_order().iter().map(|&i| format!("{} = {}", names[i], num(params[i]))).collect::<Vec<_>>().join(", ")
}

/// Origin's display of a p-value: the number, or the table bound it lies beyond (`>0.15`, `<0.005`). Numbers have five
/// decimals, below 0.001 six digits and an exponent (`0.21528`, `8.23731E-4`), without trailing zeros.
fn p_text(p: calc::GofP) -> String {
    let (sign, v) = (p.sign(), p.value());
    if v < 1e-3 {
        return format!("{sign}{}", format_origin_digits(v, 6));
    }
    let text = format!("{v:.5}");
    format!("{sign}{}", text.trim_end_matches('0').trim_end_matches('.'))
}

/// The decision column of Origin's goodness-of-fit table: the 5 % level on the p-value or the bound shown.
fn decision(family: Family, p: Option<f64>) -> String {
    match p {
        Some(p) if p > 0.05 => format!("Can't reject {}", family.name()),
        Some(_) => format!("Reject {}", family.name()),
        // Without a p: an empty cell for the Weibull, `--` for the other families.
        None if family == Family::Weibull => String::new(),
        None => "--".to_string(),
    }
}

fn dist_fit(spec: &DistFitSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    let mut out =
        if spec.discrete.is_empty() { fit_continuous(spec, inputs)? } else { fit_discrete_run(spec, inputs)? };
    // Every run writes the descriptive statistics and the quantiles of each input column, after its own columns.
    let (columns, notes) = descriptive_tables(inputs);
    out.on_sheet.extend(columns);
    out.notes.extend(notes);
    Ok(out)
}

fn fit_continuous(spec: &DistFitSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    if spec.families.is_empty() {
        return Err(AnalysisError::BadOption("choose at least one distribution to fit".into()));
    }
    let mut families: Vec<Family> = Vec::new();
    for f in &spec.families {
        if !families.contains(f) {
            families.push(*f);
        }
    }
    let mut table = ResultTable::new(&["Estimate", "Lower 95%", "Upper 95%", "SD of Estimate"]);
    let mut notes = Vec::new();
    // Parameter table of the sheet (one row per parameter) ...
    let (mut p_data, mut p_dist, mut p_name) = (vec![], vec![], vec![]);
    let (mut p_est, mut p_lo, mut p_hi, mut p_se) = (vec![], vec![], vec![], vec![]);
    // ... goodness-of-fit table (one row per test) ...
    let (mut g_data, mut g_dist, mut g_test) = (vec![], vec![], vec![]);
    let (mut g_stat, mut g_p, mut g_dec) = (vec![], vec![], vec![]);
    // ... and Argos's own extras, one row per fit.
    let (mut x_data, mut x_dist) = (vec![], vec![]);
    let (mut x_n, mut x_ll, mut x_aic, mut x_bic) = (vec![], vec![], vec![], vec![]);
    for inp in inputs {
        // Origin refuses the whole run when a ticked family cannot take the data (a dialog opens in script mode);
        // it does not skip the family.
        let fits: Vec<(Family, Result<calc::DistFit, calc::FitError>)> =
            families.iter().map(|&f| (f, calc::dist_fit(f, inp.ys()))).collect();
        if fits.iter().all(|(_, r)| r.is_err()) {
            return Err(AnalysisError::BadOption(format!(
                "no distribution can be fitted to {}: the chosen rows hold no numbers that the distributions take",
                inp.name
            )));
        }
        if let Some((family, Err(e))) = fits.iter().find(|(_, r)| r.is_err()) {
            return Err(AnalysisError::BadOption(format!(
                "{}: the {} distribution cannot be fitted: {e}; leave it out of the distributions to fit",
                inp.label,
                family.name()
            )));
        }
        let mut best: Option<(f64, Family)> = None;
        for (family, r) in fits {
            let Ok(r) = r else { continue };
            let names = family.param_names();
            let units = param_units(family, &inp.units);
            // Origin's order of the parameters (the Weibull: scale, then shape).
            for (k, &i) in family.report_order().iter().enumerate() {
                let (lo, hi) = r.limits[i];
                table.push_row(
                    format!("{} - {} - {}", inp.label, family.name(), names[i]),
                    vec![r.params[i], lo, hi, r.se[i]],
                    vec![units[i].clone(); 4],
                );
                p_data.push(inp.label.clone());
                p_dist.push(if k == 0 { family.name().to_string() } else { String::new() });
                p_name.push(names[i].to_string());
                p_est.push(r.params[i]);
                p_lo.push(lo);
                p_hi.push(hi);
                p_se.push(r.se[i]);
            }
            let mut rows: Vec<(&str, f64, String, String)> = Vec::new();
            match r.ks_plain {
                Some((d, p)) => rows.push(("K-S test", d, p_text(calc::GofP::Value(p)), decision(family, Some(p)))),
                // Origin prints `--` for fewer than three numbers; the Weibull has no such row.
                None if family != Family::Weibull => rows.push(("K-S test", f64::NAN, "--".into(), "--".into())),
                None => {}
            }
            let shown = |p: Option<calc::GofP>| p.map_or_else(|| "--".to_string(), p_text);
            let decided = |p: Option<calc::GofP>| decision(family, p.map(calc::GofP::value));
            let (d, p) = r.ks_modified.map_or((f64::NAN, None), |(d, p)| (d, Some(p)));
            rows.push(("K-S modified test", d, shown(p), decided(p)));
            rows.push(("A-D test", r.ad, shown(r.ad_p), decided(r.ad_p)));
            for (k, (test, stat, p, dec)) in rows.iter().enumerate() {
                g_data.push(inp.label.clone());
                g_dist.push(if k == 0 { family.name().to_string() } else { String::new() });
                g_test.push(test.to_string());
                g_stat.push(*stat);
                g_p.push(p.clone());
                g_dec.push(dec.clone());
            }
            x_data.push(inp.label.clone());
            x_dist.push(family.name().to_string());
            x_n.push(r.n as f64);
            x_ll.push(r.log_likelihood);
            x_aic.push(r.aic);
            x_bic.push(r.bic);
            let limits = family
                .report_order()
                .iter()
                .map(|&i| format!("{} 95% limits {} to {}", names[i], num(r.limits[i].0), num(r.limits[i].1)))
                .collect::<Vec<_>>()
                .join("; ");
            let tests = rows
                .iter()
                .map(|(t, d, p, dec)| format!("{t} {} (p {p}, {dec})", num(*d)))
                .collect::<Vec<_>>()
                .join("; ");
            notes.push(format!(
                "{}, {}: {} ({limits}); {tests}. Argos extras: log-likelihood {}, AIC {}, BIC {} (at the maximum likelihood estimates).",
                inp.label,
                family.name(),
                param_text(family, &r.params),
                num(r.log_likelihood),
                num(r.aic),
                num(r.bic),
            ));
            let value = |p: Option<calc::GofP>| p.map(calc::GofP::value);
            if family == Family::Weibull
                && value(r.ks_modified.map(|k| k.1)).is_some_and(|p| p > 0.05)
                && value(r.ad_p).is_some_and(|p| p <= 0.05)
            {
                notes.push(format!(
                    "{}, Weibull: the critical values that Origin uses for the K-S modified test of the Weibull almost never reject it; go by the A-D test.",
                    inp.label
                ));
            }
            let zeros = inp.ys().iter().filter(|v| **v == 0.0).count();
            if family == Family::Exponential && zeros > 0 {
                notes.push(format!(
                    "{}, Exponential: the A-D statistic {} because the fitted distribution function is 0 there; it is smaller than it should be, so look at the K-S tests too.",
                    inp.label,
                    if zeros == 1 {
                        "leaves out the number equal to 0".to_string()
                    } else {
                        format!("leaves out the {zeros} numbers equal to 0")
                    }
                ));
            }
            // A fit of equal numbers has no likelihood.
            if !r.aic.is_nan() && best.is_none_or(|(a, _)| r.aic < a) {
                best = Some((r.aic, family));
            }
        }
        if let (Some((_, f)), true) = (best, families.len() > 1) {
            notes.push(format!("{}: the lowest AIC is that of the {} distribution.", inp.label, f.name()));
        }
    }
    let extra = |mut c: SheetColumn| {
        c.comments = "Argos extra, not an Origin output".to_string();
        c
    };
    let on_sheet = vec![
        label_column("Data", p_data),
        label_column("Distribution", p_dist),
        label_column("Parameter", p_name),
        number_column("Estimate", "", Designation::Y, p_est),
        number_column("Lower 95%", "", Designation::Y, p_lo),
        number_column("Upper 95%", "", Designation::Y, p_hi),
        number_column("SD of Estimate", "", Designation::Y, p_se),
        label_column("Data (goodness of fit)", g_data),
        label_column("Distribution (goodness of fit)", g_dist),
        label_column("Test", g_test),
        number_column("Statistic", "", Designation::Y, g_stat),
        label_column("P-value", g_p),
        label_column("Decision", g_dec),
        extra(label_column("Data (criteria)", x_data)),
        extra(label_column("Distribution (criteria)", x_dist)),
        extra(number_column("N", "", Designation::Y, x_n)),
        extra(number_column("Log-likelihood", "", Designation::Y, x_ll)),
        extra(number_column("AIC", "", Designation::Y, x_aic)),
        extra(number_column("BIC", "", Designation::Y, x_bic)),
    ];
    Ok(Output { table: Some(table), on_sheet, notes, graph: None, more_graphs: Vec::new() })
}

/// The discrete run of Distribution Fit: Binomial and Poisson fits of each column (values are counts). The sheet has
/// the parameter table and the criteria, and no goodness-of-fit columns: Origin's help does not say how it tests
/// discrete fits, so Argos makes none (a note says so).
fn fit_discrete_run(spec: &DistFitSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    let mut families: Vec<DiscreteFamily> = Vec::new();
    for f in &spec.discrete {
        if !families.contains(f) {
            families.push(*f);
        }
    }
    let mut table = ResultTable::new(&["Estimate", "Lower 95%", "Upper 95%", "SD of Estimate"]);
    let mut notes = Vec::new();
    let (mut p_data, mut p_dist, mut p_name) = (vec![], vec![], vec![]);
    let (mut p_est, mut p_lo, mut p_hi, mut p_se) = (vec![], vec![], vec![], vec![]);
    let (mut x_data, mut x_dist) = (vec![], vec![]);
    let (mut x_n, mut x_ll, mut x_aic, mut x_bic) = (vec![], vec![], vec![], vec![]);
    for inp in inputs {
        let mut best: Option<(f64, DiscreteFamily)> = None;
        for &family in &families {
            let r = calc::fit_discrete(family, inp.ys(), spec.sample_size).map_err(|e| {
                AnalysisError::BadOption(format!(
                    "{}: the {} distribution cannot be fitted: {e}",
                    inp.label,
                    family.name()
                ))
            })?;
            table.push_row(
                format!("{} - {} - {}", inp.label, family.name(), family.param_name()),
                vec![r.estimate, r.lower, r.upper, r.se],
                vec![String::new(); 4],
            );
            p_data.push(inp.label.clone());
            p_dist.push(family.name().to_string());
            p_name.push(family.param_name().to_string());
            p_est.push(r.estimate);
            p_lo.push(r.lower);
            p_hi.push(r.upper);
            p_se.push(r.se);
            x_data.push(inp.label.clone());
            x_dist.push(family.name().to_string());
            x_n.push(r.n as f64);
            x_ll.push(r.log_likelihood);
            x_aic.push(r.aic);
            x_bic.push(r.bic);
            let (basis, sizes) = match family {
                DiscreteFamily::Binomial => (
                    "Wilson score limits for m N trials",
                    format!("sample size {} trials for each of the {} values", r.trials, r.n),
                ),
                DiscreteFamily::Poisson => {
                    ("limits lambda -/+ z sqrt(lambda / m), Argos's choice", format!("{} values", r.n))
                }
            };
            notes.push(format!(
                "{}, {}: {} = {} (95% limits {} to {}; SD of estimate {}; {basis}; {sizes}). Argos extras: log-likelihood {}, AIC {}, BIC {} (at the estimate).",
                inp.label,
                family.name(),
                family.param_name(),
                num(r.estimate),
                num(r.lower),
                num(r.upper),
                num(r.se),
                num(r.log_likelihood),
                num(r.aic),
                num(r.bic),
            ));
            if !r.aic.is_nan() && best.is_none_or(|(a, _)| r.aic < a) {
                best = Some((r.aic, family));
            }
        }
        if let (Some((_, f)), true) = (best, families.len() > 1) {
            notes.push(format!("{}: the lowest AIC is that of the {} distribution.", inp.label, f.name()));
        }
    }
    notes.push("Goodness-of-fit tests are not made for discrete distributions.".to_string());
    let extra = |mut c: SheetColumn| {
        c.comments = "Argos extra, not an Origin output".to_string();
        c
    };
    let on_sheet = vec![
        label_column("Data", p_data),
        label_column("Distribution", p_dist),
        label_column("Parameter", p_name),
        number_column("Estimate", "", Designation::Y, p_est),
        number_column("Lower 95%", "", Designation::Y, p_lo),
        number_column("Upper 95%", "", Designation::Y, p_hi),
        number_column("SD of Estimate", "", Designation::Y, p_se),
        extra(label_column("Data (criteria)", x_data)),
        extra(label_column("Distribution (criteria)", x_dist)),
        extra(number_column("N", "", Designation::Y, x_n)),
        extra(number_column("Log-likelihood", "", Designation::Y, x_ll)),
        extra(number_column("AIC", "", Designation::Y, x_aic)),
        extra(number_column("BIC", "", Designation::Y, x_bic)),
    ];
    Ok(Output { table: Some(table), on_sheet, notes, graph: None, more_graphs: Vec::new() })
}

/// The Descriptive Statistics and Quantiles tables of Distribution Fit, one row per input column (spec section 16.1).
/// Origin's Basic Statistics: N, missing, mean, SD, SE of the mean and the 95 % limits of the mean; minimum, quartiles,
/// median, maximum, interquartile range and range. The quartiles follow Origin's rule (`calc::quantile_origin`).
fn descriptive_tables(inputs: &[Input<'_>]) -> (Vec<SheetColumn>, Vec<String>) {
    let mut notes = Vec::new();
    let (mut s_data, mut s_n, mut s_miss, mut s_mean, mut s_sd, mut s_sem) =
        (vec![], vec![], vec![], vec![], vec![], vec![]);
    let (mut s_lo, mut s_hi) = (vec![], vec![]);
    let (mut q_data, mut q_min, mut q_q1, mut q_med, mut q_q3, mut q_max, mut q_iqr, mut q_range) =
        (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
    for inp in inputs {
        let st = calc::stats(inp.ys());
        let (lo, hi) = calc::mean_confidence_limits(&st, 0.95);
        let range = st.max - st.min;
        s_data.push(inp.label.clone());
        s_n.push(st.n as f64);
        s_miss.push(st.missing as f64);
        s_mean.push(st.mean);
        s_sd.push(st.sd);
        s_sem.push(st.sem);
        s_lo.push(lo);
        s_hi.push(hi);
        q_data.push(inp.label.clone());
        q_min.push(st.min);
        q_q1.push(st.q1);
        q_med.push(st.median);
        q_q3.push(st.q3);
        q_max.push(st.max);
        q_iqr.push(st.iqr);
        q_range.push(range);
        notes.push(format!(
            "{}, descriptive statistics: N {}, missing {}, mean {}, SD {}, SE of mean {}, 95% limits of the mean {} to {}; minimum {}, 1st quartile {}, median {}, 3rd quartile {}, maximum {}, interquartile range {}, range {}.",
            inp.label,
            st.n,
            st.missing,
            num(st.mean),
            num(st.sd),
            num(st.sem),
            num(lo),
            num(hi),
            num(st.min),
            num(st.q1),
            num(st.median),
            num(st.q3),
            num(st.max),
            num(st.iqr),
            num(range),
        ));
    }
    let columns = vec![
        label_column("Data (statistics)", s_data),
        number_column("N total", "", Designation::Y, s_n),
        number_column("Missing", "", Designation::Y, s_miss),
        number_column("Mean", "", Designation::Y, s_mean),
        number_column("Standard Deviation", "", Designation::Y, s_sd),
        number_column("SE of Mean", "", Designation::Y, s_sem),
        number_column("Lower 95% CI of Mean", "", Designation::Y, s_lo),
        number_column("Upper 95% CI of Mean", "", Designation::Y, s_hi),
        label_column("Data (quantiles)", q_data),
        number_column("Minimum", "", Designation::Y, q_min),
        number_column("1st Quartile", "", Designation::Y, q_q1),
        number_column("Median", "", Designation::Y, q_med),
        number_column("3rd Quartile", "", Designation::Y, q_q3),
        number_column("Maximum", "", Designation::Y, q_max),
        number_column("Interquartile Range", "", Designation::Y, q_iqr),
        number_column("Range", "", Designation::Y, q_range),
    ];
    (columns, notes)
}

// ----- probability plot and Q-Q plot -----------------------------------------------------------------------

/// Which plot [`ProbPlotSpec`] makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbPlotKind {
    /// The data on X against the plotting position in percent on Y, on a probability axis; the reference is the
    /// distribution function of the maximum likelihood fit.
    Probability,
    /// The quantiles of the distribution on X against the ordered data on Y (`scipy.stats.probplot`); the
    /// reference is the least-squares line through the points.
    QQ,
}

/// What [`Tool::ProbPlot`] does: one plot of each chosen column against one family.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ProbPlotSpec {
    pub kind: ProbPlotKind,
    pub family: Family,
    /// Make the graph (default); without it only the result sheet is made.
    pub graph: bool,
    /// How the plotting positions are estimated (T151): Filliben's by default, as scipy; Origin's
    /// `plot_prob` documents Blom's as its default.
    pub scores: calc::PlotScores,
    /// Probability plot: a confidence band of this level (0.95 for 95 %) round the fitted line, Origin
    /// 2016's for every family (T151, measured by T308; `argos_calc::distfit::confidence_band`).
    pub band: Option<f64>,
    /// Q-Q plot: the ordered data on X and the quantiles on Y, as Origin's guide describes (T151);
    /// scipy's order (quantiles on X) without it.
    pub data_on_x: bool,
}

impl Default for ProbPlotSpec {
    fn default() -> Self {
        ProbPlotSpec {
            kind: ProbPlotKind::Probability,
            family: Family::Normal,
            graph: true,
            scores: calc::PlotScores::Filliben,
            band: None,
            data_on_x: false,
        }
    }
}

/// The scale of the percent axis that straightens the distribution function of the family.
fn percent_scale(family: Family) -> ScaleKind {
    match family {
        Family::Weibull | Family::Exponential => ScaleKind::Weibull,
        _ => ScaleKind::Probability,
    }
}

pub(super) fn prob_plot(spec: &ProbPlotSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    let family = spec.family;
    let kind = spec.kind;
    let mut table = match kind {
        ProbPlotKind::Probability => ResultTable::new(&["N", "Parameter 1", "Parameter 2", "Correlation r"]),
        ProbPlotKind::QQ => ResultTable::new(&["N", "Shape", "Slope", "Intercept", "Correlation r"]),
    };
    let mut on_sheet: Vec<SheetColumn> = Vec::new();
    let mut plots: Vec<GraphPlot> = Vec::new();
    let mut notes = Vec::new();
    let all_positive = inputs.iter().all(|i| i.ys().iter().all(|v| v.is_nan() || *v > 0.0));
    let log_x = kind == ProbPlotKind::Probability
        && (matches!(family, Family::Lognormal | Family::Weibull) || (family == Family::Exponential && all_positive));
    for inp in inputs {
        let bad = |e: calc::FitError| AnalysisError::BadOption(format!("{}: {e}", inp.name));
        let pp = calc::probplot_with(family, inp.ys(), None, spec.scores).map_err(bad)?;
        let n = pp.ordered.len();
        let first = on_sheet.len();
        let u = &inp.units;
        let with = |mut c: SheetColumn| {
            c.comments = inp.label.clone();
            c
        };
        match kind {
            ProbPlotKind::Probability => {
                // Origin's estimates (T308): maximum likelihood, the normal SDs dividing by n - 1.
                let params = calc::distfit::prob_plot_params(family, inp.ys()).map_err(bad)?;
                let percent: Vec<f64> = pp.positions.iter().map(|p| p * 100.0).collect();
                // The fitted quantiles between Origin's reference-line ends: half the first point's
                // percent and 100 minus that (measured). Origin joins the two ends with a straight line,
                // which is the fit on the family's own axes; Argos samples the quantile between them so
                // that a gamma fit, curved on a probability axis, is drawn as it is.
                let p_lo = pp.positions[0] / 2.0;
                let (z_lo, z_hi) = (
                    calc::standard_quantile(Family::Normal, 1.0, p_lo),
                    calc::standard_quantile(Family::Normal, 1.0, 1.0 - p_lo),
                );
                let (mut rx, mut ry) = (Vec::new(), Vec::new());
                for i in 0..=100 {
                    let z = z_lo + (z_hi - z_lo) * f64::from(i) / 100.0;
                    let p = calc::dist_cdf(Family::Normal, &[0.0, 1.0], z).clamp(p_lo, 1.0 - p_lo);
                    rx.push(calc::distfit::quantile(family, &params, p));
                    ry.push(p * 100.0);
                }
                let band = match spec.band {
                    Some(level) => {
                        Some(calc::distfit::confidence_band(family, &params, inp.ys(), level).ok_or_else(|| {
                            AnalysisError::BadOption(format!("{level} is not a confidence level between 0 and 1"))
                        })?)
                    }
                    None => None,
                };
                on_sheet.push(with(number_column("Data (ordered)", u, Designation::X, pp.ordered.clone())));
                on_sheet.push(with(number_column("Percent", "%", Designation::Y, percent)));
                on_sheet.push(with(number_column("Fit X", u, Designation::X, rx)));
                on_sheet.push(with(number_column("Fit percent", "%", Designation::Y, ry.clone())));
                let units = param_units(family, u);
                let p2 = params.get(1).copied().unwrap_or(f64::NAN);
                table.push_row(
                    inp.label.clone(),
                    vec![n as f64, params[0], p2, pp.r],
                    vec![String::new(), units[0].clone(), units[1].clone(), String::new()],
                );
                plots.push(GraphPlot {
                    x: first,
                    y: first + 1,
                    kind: PlotKind::Scatter,
                    label: inp.name.clone(),
                    line_of: None,
                });
                plots.push(GraphPlot {
                    x: first + 2,
                    y: first + 3,
                    kind: PlotKind::Line,
                    label: format!("{} fit of {}", family.name(), inp.name),
                    line_of: Some(plots.len() - 1),
                });
                if let Some((lower, upper)) = band {
                    let points = plots.len() - 2;
                    let level = spec.band.unwrap_or(0.95) * 100.0;
                    for (name, x) in [("Lower", lower), ("Upper", upper)] {
                        let at = on_sheet.len();
                        on_sheet.push(with(number_column(&format!("{name} {} % X", num(level)), u, Designation::X, x)));
                        on_sheet.push(with(number_column(
                            &format!("{name} percent"),
                            "%",
                            Designation::Y,
                            calc::distfit::BAND_PERCENTS.to_vec(),
                        )));
                        plots.push(GraphPlot {
                            x: at,
                            y: at + 1,
                            kind: PlotKind::Line,
                            label: format!("{name} {} % confidence of {}", num(level), inp.name),
                            line_of: Some(points),
                        });
                    }
                }
                notes.push(format!(
                    "{}: {} probability plot of {n} values, fitted {}.",
                    inp.label,
                    family.name(),
                    param_text(family, &params)
                ));
            }
            ProbPlotKind::QQ => {
                // Origin 2016's Q-Q plot (measured by T311): the expected values are the fitted
                // quantiles at the scores, the reference line is y = x between rounded ends, and the
                // band (when asked for) stands round that line on 51 even points.
                let params = calc::distfit::prob_plot_params(family, inp.ys()).map_err(bad)?;
                let expected: Vec<f64> = pp
                    .positions
                    .iter()
                    .map(|&q| calc::distfit::quantile(family, &params, q))
                    .map(|v| if v.is_finite() { v } else { f64::NAN })
                    .collect();
                let (lo, hi) = calc::distfit::qq_line_ends(&expected);
                let name = format!("Expected {} value", family.name());
                let line = vec![lo, hi];
                if spec.data_on_x {
                    on_sheet.push(with(number_column("Data (ordered)", u, Designation::X, pp.ordered.clone())));
                    on_sheet.push(with(number_column(&name, u, Designation::Y, expected)));
                } else {
                    on_sheet.push(with(number_column(&name, u, Designation::X, expected)));
                    on_sheet.push(with(number_column("Data (ordered)", u, Designation::Y, pp.ordered.clone())));
                }
                on_sheet.push(with(number_column("Line X", u, Designation::X, line.clone())));
                on_sheet.push(with(number_column("Line Y", u, Designation::Y, line)));
                let band = match spec.band {
                    Some(level) => {
                        let grid: Vec<f64> = (1..=51).map(|k| lo + (hi - lo) * f64::from(k) / 51.0).collect();
                        let (lower, upper) = calc::distfit::qq_band(family, &params, inp.ys(), level, &grid)
                            .ok_or_else(|| {
                                AnalysisError::BadOption(format!("{level} is not a confidence level between 0 and 1"))
                            })?;
                        Some((level, grid, lower, upper))
                    }
                    None => None,
                };
                table.push_row(
                    inp.label.clone(),
                    vec![n as f64, pp.shape.unwrap_or(f64::NAN), pp.slope, pp.intercept, pp.r],
                    vec![String::new(), String::new(), u.clone(), u.clone(), String::new()],
                );
                plots.push(GraphPlot {
                    x: first,
                    y: first + 1,
                    kind: PlotKind::Scatter,
                    label: inp.name.clone(),
                    line_of: None,
                });
                plots.push(GraphPlot {
                    x: first + 2,
                    y: first + 3,
                    kind: PlotKind::Line,
                    label: format!("Reference line of {}", inp.name),
                    line_of: Some(plots.len() - 1),
                });
                if let Some((level, grid, lower, upper)) = band {
                    let points = plots.len() - 2;
                    for (side, y) in [("Lower", lower), ("Upper", upper)] {
                        let at = on_sheet.len();
                        let (bx, by) = if spec.data_on_x { (grid.clone(), y) } else { (y, grid.clone()) };
                        on_sheet.push(with(number_column(
                            &format!("{side} {} % X", num(level * 100.0)),
                            u,
                            Designation::X,
                            bx,
                        )));
                        on_sheet.push(with(number_column(
                            &format!("{side} {} % Y", num(level * 100.0)),
                            u,
                            Designation::Y,
                            by,
                        )));
                        plots.push(GraphPlot {
                            x: at,
                            y: at + 1,
                            kind: PlotKind::Line,
                            label: format!("{side} {} % confidence of {}", num(level * 100.0), inp.name),
                            line_of: Some(points),
                        });
                    }
                }
                notes.push(format!(
                    "{}: {} Q-Q plot of {n} values against the fitted {} ({}); reference line y = x from {} to {}; r = {}.",
                    inp.label,
                    family.name(),
                    family.name(),
                    param_text(family, &params),
                    num(lo),
                    num(hi),
                    num(pp.r)
                ));
            }
        }
    }
    let name_of = |inp: &Input<'_>| {
        if inp.units.is_empty() { inp.name.clone() } else { format!("{} ({})", inp.name, inp.units) }
    };
    let data_title = if inputs.len() == 1 { name_of(&inputs[0]) } else { "Data".to_string() };
    let graph = spec.graph.then(|| match kind {
        ProbPlotKind::Probability => XyGraph {
            plots,
            x_scale: if log_x { ScaleKind::Log10 } else { ScaleKind::Linear },
            y_scale: percent_scale(family),
            x_title: data_title,
            y_title: "Cumulative probability (%)".to_string(),
            look: Look::default(),
        },
        ProbPlotKind::QQ => {
            let quantile = format!("Expected {} value", family.name());
            let (x_title, y_title) = if spec.data_on_x { (data_title, quantile) } else { (quantile, data_title) };
            XyGraph {
                plots,
                x_scale: ScaleKind::Linear,
                y_scale: ScaleKind::Linear,
                x_title,
                y_title,
                look: Look::default(),
            }
        }
    });
    Ok(Output { table: Some(table), on_sheet, notes, graph, more_graphs: Vec::new() })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A project with a gamma-like column (A), a symmetric one (B) and one with a negative number (C).
    fn project() -> (Project, Vec<ColumnId>) {
        let a: Vec<f64> = (1..=24).map(|i| 1.0 + 0.4 * f64::from(i) + (f64::from(i) * 1.7).sin().abs() * 3.0).collect();
        let b: Vec<f64> = (1..=20).map(|i| 10.0 + 2.0 * (f64::from(i) * 2.3).sin()).collect();
        let mut c = b.clone();
        c[3] = -4.0;
        let mut p = Project::new();
        let book = p.add_workbook("fits");
        let ids = [a, b, c]
            .into_iter()
            .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap())
            .collect();
        (p, ids)
    }

    fn run(p: &mut Project, columns: &[ColumnId], tool: Tool) -> Report {
        p.analyze(&Request { columns: columns.to_vec(), rows: RowRange::All, tool }).unwrap()
    }

    fn cell(p: &Project, r: &Report, name: &str) -> Vec<f64> {
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        ws.columns
            .iter()
            .find(|c| c.long_name == name)
            .unwrap_or_else(|| panic!("no column {name}"))
            .numeric()
            .unwrap()
            .to_vec()
    }

    fn texts(p: &Project, r: &Report, name: &str) -> Vec<String> {
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        ws.columns.iter().find(|c| c.long_name == name).unwrap().text().unwrap().to_vec()
    }

    #[test]
    fn distribution_fit_has_origins_parameter_table_goodness_of_fit_table_and_argos_extras() {
        let (mut p, ids) = project();
        let r = run(&mut p, &ids[..1], Tool::DistFit(DistFitSpec::default()));
        assert!(r.message.contains("Distribution fit") && r.message.contains("DistFit1"), "{}", r.message);
        // Parameter table: the distribution name on the first row of each family, Origin's parameter names.
        assert_eq!(
            texts(&p, &r, "Distribution"),
            ["Normal", "", "Lognormal", "", "Exponential", "Gamma", "", "Weibull", ""]
        );
        assert_eq!(
            texts(&p, &r, "Parameter"),
            [
                "Location mu",
                "Scale sigma",
                "Location mu",
                "Scale sigma",
                "Mean theta",
                "Shape alpha",
                "Scale theta",
                "Scale alpha",
                "Shape beta"
            ]
        );
        let (est, lo, hi) = (cell(&p, &r, "Estimate"), cell(&p, &r, "Lower 95%"), cell(&p, &r, "Upper 95%"));
        // The normal fit of A: the mean and the standard deviation with divisor n - 1, mean +- z s / sqrt(n).
        let a = p.workbook(r.book).unwrap().sheets[0].columns[0].numeric().unwrap().to_vec();
        let n = a.len() as f64;
        let mean = a.iter().sum::<f64>() / n;
        let sd = (a.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0)).sqrt();
        assert!((est[0] - mean).abs() < 1e-12 && (est[1] - sd).abs() < 1e-12);
        let half = 1.959_963_984_540_054 * sd / n.sqrt();
        assert!((lo[0] - (mean - half)).abs() < 1e-12 && (hi[0] - (mean + half)).abs() < 1e-12);
        let se = cell(&p, &r, "SD of Estimate");
        assert!((se[0] - sd / n.sqrt()).abs() < 1e-12 && (se[1] - sd / (2.0 * n - 3.0).sqrt()).abs() < 1e-12);
        assert!(se.len() == est.len() && se.iter().all(|v| *v > 0.0), "{se:?}");
        assert!(lo.iter().zip(&est).zip(&hi).all(|((l, e), h)| l < e && e < h));
        // Goodness of fit: K-S, K-S modified, A-D (the Weibull has no plain K-S row), the decision at 5 %.
        let tests = texts(&p, &r, "Test");
        assert_eq!(tests.iter().filter(|t| *t == "K-S test").count(), 4);
        assert_eq!(tests.iter().filter(|t| *t == "K-S modified test").count(), 5);
        assert_eq!(tests.iter().filter(|t| *t == "A-D test").count(), 5);
        let decisions = texts(&p, &r, "Decision");
        assert!(
            decisions
                .iter()
                .all(|d| d == "--" || d.is_empty() || d.starts_with("Reject ") || d.starts_with("Can't reject "))
        );
        assert_eq!(decisions[0], "Can't reject Normal", "{decisions:?}");
        // Argos's extras: one row per family, labelled as such.
        let (ll, aic, bic) = (cell(&p, &r, "Log-likelihood"), cell(&p, &r, "AIC"), cell(&p, &r, "BIC"));
        let (k, n) = ([2.0, 2.0, 1.0, 2.0, 2.0], 24.0_f64);
        for i in 0..5 {
            assert!((aic[i] - (2.0 * k[i] - 2.0 * ll[i])).abs() < 1e-9);
            assert!((bic[i] - (k[i] * n.ln() - 2.0 * ll[i])).abs() < 1e-9);
        }
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(ws.columns.iter().find(|c| c.long_name == "AIC").unwrap().comments.contains("Argos extra"));
        assert!(r.notes.iter().any(|n| n.contains("lowest AIC")), "{:?}", r.notes);
        let table = r.table.unwrap();
        assert_eq!(table.headers, ["Estimate", "Lower 95%", "Upper 95%", "SD of Estimate"]);
        assert_eq!(table.rows.len(), 9);
        assert_eq!(table.rows[5].0, "A - Gamma - Shape alpha");
        // The Weibull is listed scale alpha, then shape beta (Origin's order), with the unit of the data on the scale.
        assert_eq!(table.rows[7].0, "A - Weibull - Scale alpha");
        assert_eq!(table.rows[8].0, "A - Weibull - Shape beta");
        let wb = calc::dist_estimate(Family::Weibull, &a).unwrap();
        assert!((est[7] - wb[1]).abs() < 1e-12 && (est[8] - wb[0]).abs() < 1e-12);
        // The criteria are those of the maximum likelihood estimates, whose normal sigma has the divisor n.
        let ml = calc::dist_log_likelihood(Family::Normal, &calc::dist_estimate(Family::Normal, &a).unwrap(), &a);
        assert!((ll[0] - ml).abs() < 1e-9);
    }

    #[test]
    fn the_p_values_are_shown_as_origin_prints_them() {
        // Two data sets of the Origin measurements (`crates/calc/tests/fixtures/origin_distfit.rs`, D and A with a 0)
        // with the texts Origin printed.
        let d = [2.56, 5.419, 5.41, 7.127, 2.076, 2.376, 1.801, 2.341, 5.845, 1.674, 4.286, 2.266];
        let zero = [9.1, 10.4, 11.2, 9.8, 10.1, 12.3, 8.7, 10.9, 11.6, 9.4, 10.0, 10.6, 0.0];
        let mut p = Project::new();
        let book = p.add_workbook("data");
        let d = p.add_column(book, 0, Designation::Y, ColumnData::numeric(d.to_vec())).unwrap();
        let zero = p.add_column(book, 0, Designation::Y, ColumnData::numeric(zero.to_vec())).unwrap();
        let few = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 0.0, 1.0, 2.0])).unwrap();
        let r = run(&mut p, &[d], Tool::DistFit(DistFitSpec::default()));
        assert_eq!(
            texts(&p, &r, "P-value"),
            [
                "0.21528", "<=0.01", "0.01908", "0.4028", "0.04682", "0.05629", "0.05347", "0.07112", "0.01767",
                "0.38407", "0.0358", "0.04105", ">0.1", "0.03486"
            ]
        );
        assert_eq!(texts(&p, &r, "Decision")[12..], ["Can't reject Weibull", "Reject Weibull"]);
        assert!(!r.notes.iter().any(|n| n.contains("equal to 0")), "{:?}", r.notes);
        assert!(r.notes.iter().any(|n| n.contains("go by the A-D test")), "{:?}", r.notes);
        let exponential = || Tool::DistFit(DistFitSpec { families: vec![Family::Exponential], ..Default::default() });
        let r = run(&mut p, &[zero], exponential());
        assert_eq!(texts(&p, &r, "P-value"), ["8.23731E-4", "<=0.01", "3.87854E-4"]);
        assert!(r.notes.iter().any(|n| n.contains("leaves out the number equal to 0")), "{:?}", r.notes);
        // Mostly zeros: only the terms of the 1 and the 2 are left, with F = 1 - exp(-x / 0.6) and the upper tail 1.
        let r = run(&mut p, &[few], exponential());
        let f = |x: f64| (1.0 - (-x / 0.6_f64).exp()).ln();
        let a2 = -5.0 - (7.0 * f(1.0) + 9.0 * f(2.0)) / 5.0;
        assert!((cell(&p, &r, "Statistic")[2] - a2).abs() < 1e-12);
        assert_eq!(
            (texts(&p, &r, "P-value")[2].as_str(), texts(&p, &r, "Decision")[2].as_str()),
            ("1", "Can't reject Exponential")
        );
        assert!(r.notes.iter().any(|n| n.contains("the 3 numbers equal to 0")), "{:?}", r.notes);
        let shown = |p: f64| p_text(calc::GofP::Value(p));
        assert_eq!(
            [shown(1.0), shown(0.0), shown(0.001), shown(9.999999e-4), shown(1.02869e-13), shown(0.6086)],
            ["1", "0", "0.001", "0.001", "1.02869E-13", "0.6086"]
        );
    }

    #[test]
    fn a_second_distribution_fit_writes_a_new_sheet_and_leaves_the_old_one() {
        // The results are not linked to the data, so the sheet of an older file is never calculated again.
        let (mut p, ids) = project();
        let tool = || Tool::DistFit(DistFitSpec::default());
        assert!(crate::analysis_link::LinkTool::from_tool(&tool()).is_none());
        let first = run(&mut p, &ids[..1], tool());
        let sheet = first.new_sheet.unwrap();
        // The older layout: no column `SD of Estimate`.
        let old = &mut p.workbook_mut(first.book).unwrap().sheets[sheet];
        old.columns.retain(|c| c.long_name != "SD of Estimate");
        let before = old.columns.len();
        let second = run(&mut p, &ids[..1], tool());
        let sheets = &p.workbook(first.book).unwrap().sheets;
        let new = &sheets[second.new_sheet.unwrap()];
        assert_eq!((sheets[sheet].name.as_str(), sheets[sheet].columns.len()), ("DistFit1", before));
        assert_eq!((new.name.as_str(), new.columns.len()), ("DistFit2", before + 1));
    }

    #[test]
    fn the_run_is_refused_when_a_chosen_family_cannot_take_the_data() {
        // Origin opens a dialog in script mode and never returns: the whole run is refused, no family is skipped.
        let (mut p, ids) = project();
        let e = p.analyze(&Request {
            columns: vec![ids[2]],
            rows: RowRange::All,
            tool: Tool::DistFit(DistFitSpec::default()),
        });
        let Err(AnalysisError::BadOption(m)) = e else { panic!("{e:?}") };
        assert!(m.contains("Lognormal distribution cannot be fitted"), "{m}");
        // The normal alone takes negative numbers.
        let normal = DistFitSpec { families: vec![Family::Normal], ..Default::default() };
        let r = run(&mut p, &ids[2..3], Tool::DistFit(normal));
        assert_eq!(texts(&p, &r, "Distribution")[0], "Normal");
        let only_gamma = DistFitSpec { families: vec![Family::Gamma], ..Default::default() };
        let e = p.analyze(&Request { columns: vec![ids[2]], rows: RowRange::All, tool: Tool::DistFit(only_gamma) });
        assert!(matches!(e, Err(AnalysisError::BadOption(_))), "{e:?}");
        // A refusal does not tell a CLI or MCP caller to clear something in a list that only the app has.
        let Err(AnalysisError::BadOption(m)) = p.analyze(&Request {
            columns: vec![ids[2]],
            rows: RowRange::All,
            tool: Tool::DistFit(DistFitSpec { families: vec![Family::Normal, Family::Gamma], ..Default::default() }),
        }) else {
            panic!("the gamma cannot take a negative number")
        };
        assert!(m.contains("Gamma distribution cannot be fitted") && !m.contains("clear it"), "{m}");
        // When no family can take the column (negative numbers for the lognormal and gamma), the message
        // says what the data lack.
        let mut flat = Project::new();
        let book = flat.add_workbook("flat");
        let id = flat.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![-3.0; 5])).unwrap();
        let e = flat.analyze(&Request {
            columns: vec![id],
            rows: RowRange::All,
            tool: Tool::DistFit(DistFitSpec { families: vec![Family::Lognormal, Family::Gamma], ..Default::default() }),
        });
        let Err(AnalysisError::BadOption(m)) = e else { panic!("{e:?}") };
        assert!(m.contains("no distribution can be fitted") && m.contains("that the distributions take"), "{m}");
        let none = DistFitSpec { families: vec![], ..Default::default() };
        assert!(p.analyze(&Request { columns: vec![ids[0]], rows: RowRange::All, tool: Tool::DistFit(none) }).is_err());
    }

    #[test]
    fn a_probability_plot_makes_a_graph_with_points_a_fit_line_and_a_probability_axis() {
        let (mut p, ids) = project();
        let spec =
            ProbPlotSpec { kind: ProbPlotKind::Probability, family: Family::Normal, graph: true, ..Default::default() };
        let r = run(&mut p, &ids[1..2], Tool::ProbPlot(spec));
        assert!(r.message.contains("Probability plot") && r.message.contains("ProbPlot1"), "{}", r.message);
        let ordered = cell(&p, &r, "Data (ordered)");
        assert!(ordered.windows(2).all(|w| w[0] <= w[1]));
        let percent = cell(&p, &r, "Percent");
        assert_eq!(percent.len(), 20);
        assert!(percent.iter().all(|v| *v > 0.0 && *v < 100.0));
        let g = p.graph(r.new_graph.expect("a graph")).unwrap();
        let l = &g.layers[0];
        assert_eq!(l.plots.len(), 2);
        assert_eq!((l.plots[0].kind, l.plots[1].kind), (PlotKind::Scatter, PlotKind::Line));
        assert_eq!(l.y_axis.scale, ScaleKind::Probability);
        assert_eq!(l.x_axis.scale, ScaleKind::Linear);
        assert_eq!(l.plots[1].line.color, l.plots[0].symbol.color);
        // The reference line is the fitted normal distribution function: 50 % at the mean.
        let fit_x = cell(&p, &r, "Fit X");
        let fit_p = cell(&p, &r, "Fit percent");
        assert_eq!(fit_x.len(), fit_p.len());
        let table = r.table.unwrap();
        let mean = table.rows[0].1[1];
        let i = fit_x.iter().position(|x| *x >= mean).unwrap();
        assert!((fit_p[i] - 50.0).abs() < 5.0);
    }

    #[test]
    fn weibull_and_lognormal_plots_use_log_x_and_the_matching_percent_axis() {
        let (mut p, ids) = project();
        let w = ProbPlotSpec {
            kind: ProbPlotKind::Probability,
            family: Family::Weibull,
            graph: true,
            ..Default::default()
        };
        let r = run(&mut p, &ids[..1], Tool::ProbPlot(w));
        let l = &p.graph(r.new_graph.unwrap()).unwrap().layers[0];
        assert_eq!((l.x_axis.scale, l.y_axis.scale), (ScaleKind::Log10, ScaleKind::Weibull));
        let ln = ProbPlotSpec { family: Family::Lognormal, ..w };
        let r = run(&mut p, &ids[..1], Tool::ProbPlot(ln));
        let l = &p.graph(r.new_graph.unwrap()).unwrap().layers[0];
        assert_eq!((l.x_axis.scale, l.y_axis.scale), (ScaleKind::Log10, ScaleKind::Probability));
        let g = ProbPlotSpec { family: Family::Gamma, ..w };
        let r = run(&mut p, &ids[..1], Tool::ProbPlot(g));
        let l = &p.graph(r.new_graph.unwrap()).unwrap().layers[0];
        assert_eq!((l.x_axis.scale, l.y_axis.scale), (ScaleKind::Linear, ScaleKind::Probability));
    }

    #[test]
    fn an_exponential_plot_has_a_log_x_axis_only_when_every_number_is_positive() {
        let (mut p, ids) = project();
        let spec = ProbPlotSpec {
            kind: ProbPlotKind::Probability,
            family: Family::Exponential,
            graph: true,
            ..Default::default()
        };
        // all positive: log X and the Weibull percent scale
        let r = run(&mut p, &ids[..1], Tool::ProbPlot(spec));
        let l = &p.graph(r.new_graph.unwrap()).unwrap().layers[0];
        assert_eq!((l.x_axis.scale, l.y_axis.scale), (ScaleKind::Log10, ScaleKind::Weibull));
        // a zero (allowed for the exponential): linear X, a log axis cannot show it
        let mut q = Project::new();
        let book = q.add_workbook("with zero");
        let mut v: Vec<f64> = (1..=15).map(|i| f64::from(i) * 0.7).collect();
        let w = q.add_column(book, 0, Designation::Y, ColumnData::numeric(v.clone())).unwrap();
        v[0] = 0.0;
        let z = q.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
        let r = run(&mut q, &[w], Tool::ProbPlot(spec));
        let l = &q.graph(r.new_graph.unwrap()).unwrap().layers[0];
        assert_eq!(l.x_axis.scale, ScaleKind::Log10);
        // a zero (allowed for the exponential): linear X, a log axis cannot show it
        let r = run(&mut q, &[z], Tool::ProbPlot(spec));
        let l = &q.graph(r.new_graph.unwrap()).unwrap().layers[0];
        assert_eq!((l.x_axis.scale, l.y_axis.scale), (ScaleKind::Linear, ScaleKind::Weibull));
        // a zero in any of several columns makes the axis linear (one axis for the graph)
        let r = run(&mut q, &[w, z], Tool::ProbPlot(spec));
        let l = &q.graph(r.new_graph.unwrap()).unwrap().layers[0];
        assert_eq!(l.x_axis.scale, ScaleKind::Linear);
    }

    #[test]
    fn a_qq_plot_has_the_quantiles_the_ordered_data_and_the_least_squares_line() {
        let (mut p, ids) = project();
        let spec = ProbPlotSpec { kind: ProbPlotKind::QQ, family: Family::Normal, graph: true, ..Default::default() };
        let r = run(&mut p, &ids[..2], Tool::ProbPlot(spec));
        let g = p.graph(r.new_graph.unwrap()).unwrap();
        assert_eq!(g.layers[0].plots.len(), 4, "points and a line for each of the two columns");
        let table = r.table.clone().unwrap();
        assert_eq!(table.headers, ["N", "Shape", "Slope", "Intercept", "Correlation r"]);
        let (slope, intercept, rr) = (table.rows[1].1[2], table.rows[1].1[3], table.rows[1].1[4]);
        // Column B is a sine: close to normal in the middle, so r is high; the line runs through the mean.
        assert!(rr > 0.9 && rr <= 1.0 && slope > 0.0);
        assert!((intercept - 10.0).abs() < 1.0);
        assert!(table.rows[0].1[1].is_nan(), "the normal family has no shape");
        assert_eq!(cell(&p, &r, "Expected Normal value").len(), 24, "the first column has 24 numbers");
    }

    #[test]
    fn origins_documented_options_blom_scores_a_band_and_data_on_x() {
        let (mut p, ids) = project();
        let spec = ProbPlotSpec { scores: calc::PlotScores::Blom, band: Some(0.95), ..Default::default() };
        let r = run(&mut p, &ids[1..2], Tool::ProbPlot(spec));
        let percent = cell(&p, &r, "Percent");
        let blom = calc::PlotScores::Blom.positions(20);
        assert!(percent.iter().zip(&blom).all(|(a, b)| (a - b * 100.0).abs() < 1e-9), "Blom positions");
        let (lo, hi) = (cell(&p, &r, "Lower 95 % X"), cell(&p, &r, "Upper 95 % X"));
        assert_eq!((lo.len(), cell(&p, &r, "Lower percent")), (27, calc::distfit::BAND_PERCENTS.to_vec()));
        assert!(lo.iter().zip(&hi).all(|(l, h)| l < h), "a band at Origin's 27 percents");
        // The fit line runs between Origin's ends: half the first Blom percent and 100 minus that.
        let fit_pct = cell(&p, &r, "Fit percent");
        assert!((fit_pct[0] - blom[0] * 50.0).abs() < 1e-9 && (fit_pct[100] - (100.0 - blom[0] * 50.0)).abs() < 1e-9);
        let g = p.graph(r.new_graph.unwrap()).unwrap();
        assert_eq!(g.layers[0].plots.len(), 4, "points, fit and the two band lines");
        // Q-Q with the data on X: the columns swap, the line stays the same least-squares line.
        let qq = ProbPlotSpec { kind: ProbPlotKind::QQ, data_on_x: true, ..Default::default() };
        let r = run(&mut p, &ids[1..2], Tool::ProbPlot(qq));
        let g = p.graph(r.new_graph.unwrap()).unwrap();
        assert_eq!(g.layers[0].x_axis.title.as_deref().map(|t| t.contains("quantile")), Some(false));
        let data = cell(&p, &r, "Data (ordered)");
        assert!(data.windows(2).all(|w| w[0] <= w[1]));
        // Origin's Q-Q (T311): expected values at the fitted normal, a line y = x, and a band of 51 points.
        let qq = ProbPlotSpec {
            kind: ProbPlotKind::QQ,
            data_on_x: true,
            scores: calc::PlotScores::Blom,
            band: Some(0.95),
            ..Default::default()
        };
        let r = run(&mut p, &ids[1..2], Tool::ProbPlot(qq));
        let (lx, ly) = (cell(&p, &r, "Line X"), cell(&p, &r, "Line Y"));
        assert_eq!(lx, ly, "the reference line is y = x");
        let expected = cell(&p, &r, "Expected Normal value");
        assert!(lx[0] <= expected[0] && lx[1] >= expected[19]);
        assert_eq!(cell(&p, &r, "Lower 95 % X").len(), 51);
        // Every family has Origin's band (T308).
        for family in [Family::Weibull, Family::Gamma, Family::Exponential, Family::Lognormal] {
            let w = ProbPlotSpec { family, band: Some(0.95), ..Default::default() };
            let r = run(&mut p, &ids[..1], Tool::ProbPlot(w));
            assert_eq!(cell(&p, &r, "Upper 95 % X").len(), 27, "{family:?}");
        }
    }

    #[test]
    fn plots_without_a_graph_still_fill_the_sheet() {
        let (mut p, ids) = project();
        let spec = ProbPlotSpec { graph: false, ..Default::default() };
        let r = run(&mut p, &ids[1..2], Tool::ProbPlot(spec));
        assert!(r.new_graph.is_none());
        assert!(r.new_sheet.is_some());
        // A family the data cannot take.
        let bad = ProbPlotSpec { family: Family::Lognormal, ..Default::default() };
        assert!(p.analyze(&Request { columns: vec![ids[2]], rows: RowRange::All, tool: Tool::ProbPlot(bad) }).is_err());
    }

    /// The counts of data A of T838 (each out of N = 10 trials; the Binomial fit by hand: p = 0.4) and data B (Poisson,
    /// lambda = 3). Reference numbers from scipy, see `crates/calc/tests/it/distfit_discrete.rs`.
    fn counts() -> (Project, ColumnId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("counts");
        let a = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::numeric(vec![3.0, 5.0, 2.0, 4.0, 6.0, 3.0, 4.0, 5.0, 2.0, 6.0]),
            )
            .unwrap();
        let b = p
            .add_column(
                book,
                0,
                Designation::Y,
                ColumnData::numeric(vec![2.0, 4.0, 3.0, 5.0, 1.0, 0.0, 3.0, 2.0, 6.0, 4.0, 3.0, 3.0]),
            )
            .unwrap();
        (p, a, b)
    }

    fn discrete(families: Vec<DiscreteFamily>, sample_size: u32) -> Tool {
        Tool::DistFit(DistFitSpec { discrete: families, sample_size, ..Default::default() })
    }

    #[test]
    fn discrete_fit_writes_binomial_and_poisson_and_no_goodness_of_fit() {
        let (mut p, a, _) = counts();
        let r = run(&mut p, &[a], discrete(vec![DiscreteFamily::Binomial, DiscreteFamily::Poisson], 10));
        assert_eq!(texts(&p, &r, "Distribution"), ["Binomial", "Poisson"]);
        assert_eq!(texts(&p, &r, "Parameter"), ["Probability p", "Mean lambda"]);
        let (est, lo, hi, se) = (
            cell(&p, &r, "Estimate"),
            cell(&p, &r, "Lower 95%"),
            cell(&p, &r, "Upper 95%"),
            cell(&p, &r, "SD of Estimate"),
        );
        assert!((est[0] - 0.4).abs() < 1e-12 && (est[1] - 4.0).abs() < 1e-12);
        assert!((lo[0] - 0.3094012864).abs() < 1e-9 && (hi[0] - 0.4979974132).abs() < 1e-9);
        assert!((se[0] - 0.04898979486).abs() < 1e-9);
        // Argos's choice for the Poisson: lambda -/+ z sqrt(lambda / m) with m = 10 values.
        let z = 1.959_963_984_540_054_f64;
        assert!(
            (lo[1] - (4.0 - z * (0.4_f64).sqrt())).abs() < 1e-9 && (hi[1] - (4.0 + z * (0.4_f64).sqrt())).abs() < 1e-9
        );
        // No goodness-of-fit columns in a discrete run.
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(
            ws.columns.iter().all(|c| c.long_name != "Test" && c.long_name != "P-value" && c.long_name != "Decision")
        );
        let table = r.table.as_ref().unwrap();
        assert_eq!(table.rows[0].0, "A - Binomial - Probability p");
        assert_eq!(table.rows[1].0, "A - Poisson - Mean lambda");
        assert!(
            r.notes.iter().any(|n| n == "Goodness-of-fit tests are not made for discrete distributions."),
            "{:?}",
            r.notes
        );
        assert!(r.notes.iter().any(|n| n.contains("lowest AIC")), "{:?}", r.notes);
        // Argos's extras: the criteria with k = 1 and n = m.
        let (ll, aic, bic) = (cell(&p, &r, "Log-likelihood"), cell(&p, &r, "AIC"), cell(&p, &r, "BIC"));
        assert!(
            (ll[0] + 17.66556994).abs() < 1e-7
                && (aic[0] - 37.33113988).abs() < 1e-7
                && (bic[0] - 37.63372497).abs() < 1e-7
        );
        assert_eq!(cell(&p, &r, "N"), [10.0, 10.0]);
    }

    #[test]
    fn discrete_poisson_only_takes_the_counts_of_data_b() {
        let (mut p, _, b) = counts();
        let r = run(&mut p, &[b], discrete(vec![DiscreteFamily::Poisson], 10));
        let (est, lo, hi) = (cell(&p, &r, "Estimate"), cell(&p, &r, "Lower 95%"), cell(&p, &r, "Upper 95%"));
        assert!((est[0] - 3.0).abs() < 1e-12);
        assert!((lo[0] - 2.020018008).abs() < 1e-9 && (hi[0] - 3.979981992).abs() < 1e-9);
        assert!((cell(&p, &r, "Log-likelihood")[0] + 22.72614046).abs() < 1e-7);
    }

    #[test]
    fn discrete_run_refuses_values_that_are_not_counts() {
        let mut p = Project::new();
        let book = p.add_workbook("bad");
        let frac = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.5])).unwrap();
        let neg = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, -1.0])).unwrap();
        let big = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 11.0])).unwrap();
        let none = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN, f64::NAN])).unwrap();
        let msg = |p: &mut Project, c: ColumnId, tool: Tool| match p.analyze(&Request {
            columns: vec![c],
            rows: RowRange::All,
            tool,
        }) {
            Err(AnalysisError::BadOption(m)) => m,
            other => panic!("expected a refusal, got {:?}", other.map(|r| r.message)),
        };
        let m = msg(&mut p, frac, discrete(vec![DiscreteFamily::Poisson], 10));
        assert!(m.contains("2.5") && m.contains("not a whole number"), "{m}");
        let m = msg(&mut p, neg, discrete(vec![DiscreteFamily::Poisson], 10));
        assert!(m.contains("below zero"), "{m}");
        let m = msg(&mut p, big, discrete(vec![DiscreteFamily::Binomial], 10));
        assert!(m.contains("above the sample size 10"), "{m}");
        let m = msg(&mut p, none, discrete(vec![DiscreteFamily::Poisson], 10));
        assert!(m.contains("no numbers"), "{m}");
        // A Binomial with 0 trials is refused too: a column of valid counts, so that only the sample size is wrong.
        let counts = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        let m = msg(&mut p, counts, discrete(vec![DiscreteFamily::Binomial], 0));
        assert!(m.contains("at least 1"), "{m}");
    }

    #[test]
    fn every_run_writes_the_descriptive_statistics_and_quantiles_tables() {
        let (mut p, a, _) = counts();
        let r = run(&mut p, &[a], discrete(vec![DiscreteFamily::Poisson], 10));
        assert_eq!(texts(&p, &r, "Data (statistics)"), ["A"]);
        assert_eq!(cell(&p, &r, "N total"), [10.0]);
        assert_eq!(cell(&p, &r, "Missing"), [0.0]);
        assert!((cell(&p, &r, "Mean")[0] - 4.0).abs() < 1e-12);
        assert!((cell(&p, &r, "Standard Deviation")[0] - 1.490711985).abs() < 1e-9);
        assert!((cell(&p, &r, "SE of Mean")[0] - 0.4714045208).abs() < 1e-9);
        assert!((cell(&p, &r, "Lower 95% CI of Mean")[0] - 2.933608887).abs() < 1e-9);
        assert!((cell(&p, &r, "Upper 95% CI of Mean")[0] - 5.066391113).abs() < 1e-9);
        assert_eq!(texts(&p, &r, "Data (quantiles)"), ["A"]);
        assert_eq!(cell(&p, &r, "Minimum"), [2.0]);
        assert_eq!(cell(&p, &r, "1st Quartile"), [3.0]);
        assert_eq!(cell(&p, &r, "Median"), [4.0]);
        assert_eq!(cell(&p, &r, "3rd Quartile"), [5.0]);
        assert_eq!(cell(&p, &r, "Maximum"), [6.0]);
        assert_eq!(cell(&p, &r, "Interquartile Range"), [2.0]);
        assert_eq!(cell(&p, &r, "Range"), [4.0]);
        assert!(
            r.notes.iter().any(|n| n.starts_with("A, descriptive statistics: N 10, missing 0, mean 4")),
            "{:?}",
            r.notes
        );
    }

    #[test]
    fn a_continuous_run_has_the_new_tables_after_its_own_columns() {
        let (mut p, ids) = project();
        let r = run(&mut p, &ids[1..2], Tool::DistFit(DistFitSpec::default()));
        let ws = &p.workbook(r.book).unwrap().sheets[r.new_sheet.unwrap()];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(&names[..3], ["Data", "Distribution", "Parameter"]);
        let stats_at = names.iter().position(|n| *n == "Data (statistics)").expect("the descriptive table");
        let criteria_at = names.iter().position(|n| *n == "BIC").unwrap();
        assert!(stats_at > criteria_at, "{names:?}");
        assert_eq!(texts(&p, &r, "Data (quantiles)"), ["B"]);
        // Column B has 20 numbers and no missing one.
        assert_eq!(cell(&p, &r, "N total"), [20.0]);
    }

    #[test]
    fn a_missing_value_is_counted_in_missing_and_left_out_of_the_statistics() {
        let mut p = Project::new();
        let book = p.add_workbook("gaps");
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![3.0, f64::NAN, 5.0, 4.0])).unwrap();
        let r = run(&mut p, &[a], discrete(vec![DiscreteFamily::Poisson], 10));
        assert_eq!(cell(&p, &r, "N total"), [3.0]);
        assert_eq!(cell(&p, &r, "Missing"), [1.0]);
        assert!((cell(&p, &r, "Mean")[0] - 4.0).abs() < 1e-12);
        assert_eq!(cell(&p, &r, "N"), [3.0]);
    }
}

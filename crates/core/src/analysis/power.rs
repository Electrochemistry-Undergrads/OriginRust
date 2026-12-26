//! Power and sample size (Origin's Statistics > Power and Sample Size): the power of a t test, the one-way ANOVA or
//! (T415, T770, section 12.1) a proportion, variance or Poisson rate test for a list of sample sizes, or the smallest
//! sample sizes that reach a list of wanted powers. The numerics are in `argos_calc::power`; the t test and ANOVA
//! numbers were checked against Origin, the others against the numbers in its published tutorial, see
//! `docs/spec/statistics.md` section 12. The curves are in `power_curve.rs`. These tools need no worksheet data, so they
//! do not go through `Project::analyze`.

use super::power_curve::{self, PowerCurve};
use super::{AnalysisError, Report};
use crate::column::{ColumnData, Designation};
use crate::project::Project;
use argos_calc as calc;
use serde::{Deserialize, Serialize};

/// Which test the power belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerKind {
    OneSampleT,
    TwoSampleT,
    PairedT,
    /// One-way ANOVA.
    Anova,
    /// One proportion against a hypothesized one, normal approximation (T415).
    OneProportion,
    /// Two proportions, normal approximation (T415).
    TwoProportions,
    /// One variance against a hypothesized one, chi-square (T415).
    OneVariance,
    /// Two variances, F and Levene (T415, T770).
    TwoVariances,
    /// One Poisson rate against a hypothesized one, normal approximation (T770).
    OnePoissonRate,
    /// Two Poisson rates, normal approximation (T770).
    TwoPoissonRates,
}

/// The side of a one-sided test (Origin's Alternative Hypothesis: Greater Than, Less Than). The first value is the
/// alternative one of a one-sample test and the first group's of a two-sample test.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PowerSide {
    Greater,
    Less,
}

impl PowerKind {
    pub fn label(self) -> &'static str {
        match self {
            PowerKind::OneSampleT => "One-sample t-test",
            PowerKind::TwoSampleT => "Two-sample t-test",
            PowerKind::PairedT => "Paired t-test",
            PowerKind::Anova => "One-way ANOVA",
            PowerKind::OneProportion => "One-proportion test",
            PowerKind::TwoProportions => "Two-proportion test",
            PowerKind::OneVariance => "One-sample variance test",
            PowerKind::TwoVariances => "Two-sample variance test",
            PowerKind::OnePoissonRate => "One-sample Poisson rate test",
            PowerKind::TwoPoissonRates => "Two-sample Poisson rate test",
        }
    }

    /// The proportion, variance or rate test of this kind, if it is one.
    pub fn rate_test(self) -> Option<calc::RateTest> {
        match self {
            PowerKind::OneProportion => Some(calc::RateTest::OneProportion),
            PowerKind::TwoProportions => Some(calc::RateTest::TwoProportions),
            PowerKind::OneVariance => Some(calc::RateTest::OneVariance),
            PowerKind::TwoVariances => Some(calc::RateTest::TwoVariances),
            PowerKind::OnePoissonRate => Some(calc::RateTest::OnePoissonRate),
            PowerKind::TwoPoissonRates => Some(calc::RateTest::TwoPoissonRates),
            _ => None,
        }
    }

    /// Whether the sample sizes are per group.
    pub fn per_group(self) -> bool {
        self == PowerKind::Anova || self.two_groups()
    }

    /// Whether the test compares two groups of their own, whose second value is the alternative one.
    pub fn two_groups(self) -> bool {
        matches!(
            self,
            PowerKind::TwoSampleT | PowerKind::TwoProportions | PowerKind::TwoVariances | PowerKind::TwoPoissonRates
        )
    }

    /// The name of the value that several alternatives can be given for (Origin's Alternative Proportion(s), 2nd Group
    /// Rate(s), ...).
    pub fn alternative_name(self) -> &'static str {
        match self {
            PowerKind::OneSampleT => "Alternative Mean",
            PowerKind::TwoSampleT => "2nd Group Mean",
            PowerKind::PairedT => "Mean Difference",
            PowerKind::Anova => "Alternative",
            PowerKind::OneProportion => "Alternative Proportion",
            PowerKind::TwoProportions => "2nd Group Proportion",
            PowerKind::OneVariance => "Alternative Variance",
            PowerKind::TwoVariances => "2nd Group Variance",
            PowerKind::OnePoissonRate => "Alternative Rate",
            PowerKind::TwoPoissonRates => "2nd Group Rate",
        }
    }
}

/// What to compute.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PowerGoal {
    /// The power for these sample sizes (per group for the two-sample test and the ANOVA).
    Power(Vec<f64>),
    /// The smallest sample sizes that reach these powers.
    SampleSize(Vec<f64>),
}

/// The inputs of a power analysis, as in Origin's dialog.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowerSpec {
    pub kind: PowerKind,
    pub goal: PowerGoal,
    pub alpha: f64,
    /// t tests: two-sided (default) or one-sided (upper) test.
    pub two_sided: bool,
    /// One-sample: the mean; two-sample: the mean of the first group; paired: the mean difference; proportion and
    /// variance tests: the (first) proportion or variance.
    pub mean1: f64,
    /// One-sample: the hypothesized mean; two-sample: the mean of the second group; paired: 0; proportion and
    /// variance tests: the hypothesized or second proportion or variance.
    pub mean2: f64,
    /// Standard deviation (pooled for two samples, of the differences for paired samples, the root of the error
    /// mean square for the ANOVA).
    pub sd: f64,
    /// ANOVA: the number of groups.
    pub levels: f64,
    /// ANOVA: the corrected sum of squares of the group means.
    pub css: f64,
    /// Two-proportion and two-variance tests: the second group's size over the first's (T500; 1 for equal groups).
    #[serde(default = "one")]
    pub ratio: f64,
    /// Two-proportion test: the pooled z test (the default since T770, OriginLab's published formula) instead of the
    /// unpooled one. A stored request without this field is older than the pooled test and means the unpooled one. The
    /// other tests ignore it.
    #[serde(default)]
    pub pooled: bool,
    /// One-proportion test: the exact binomial test (T500) instead of the normal approximation.
    #[serde(default)]
    pub exact: bool,
    /// Several alternative values (T770) in place of `mean1` (one-sample tests, the paired test) or `mean2` (two-sample
    /// tests); empty: the one value there. Not for the ANOVA.
    #[serde(default)]
    pub alternatives: Vec<f64>,
    /// Proportion, variance and rate tests, one-sided: the side; `None` is the direction of the effect, as for the t
    /// tests.
    #[serde(default)]
    pub side: Option<PowerSide>,
    /// Two-variance test: the methods, Levene's test and the F test (T770). An older request had the F test only.
    #[serde(default)]
    pub levene: bool,
    #[serde(default = "yes")]
    pub f_test: bool,
    /// Poisson rate tests: the exposure of one observation of each group (T770).
    #[serde(default = "ones")]
    pub exposure: (f64, f64),
    /// Draw the power curve: the power against the alternative, one line per sample size (T770). Not for the ANOVA.
    #[serde(default)]
    pub curve: bool,
}

fn one() -> f64 {
    1.0
}

fn ones() -> (f64, f64) {
    (1.0, 1.0)
}

fn yes() -> bool {
    true
}

impl Default for PowerSpec {
    fn default() -> Self {
        PowerSpec {
            kind: PowerKind::TwoSampleT,
            goal: PowerGoal::Power(vec![50.0, 100.0, 200.0]),
            alpha: 0.05,
            two_sided: true,
            mean1: 0.0,
            mean2: 1.0,
            sd: 1.0,
            levels: 3.0,
            css: 1.0,
            ratio: 1.0,
            pooled: true,
            exact: false,
            alternatives: Vec::new(),
            side: None,
            levene: true,
            f_test: true,
            exposure: (1.0, 1.0),
            curve: false,
        }
    }
}

/// The result of a power analysis: the columns of its table (one row per alternative value and sample size or wanted
/// power), the curves and plain-English lines.
#[derive(Debug, Clone, PartialEq)]
pub struct PowerOutput {
    pub columns: Vec<(String, Vec<f64>)>,
    pub curves: Vec<PowerCurve>,
    pub notes: Vec<String>,
}

pub(super) fn num(v: f64) -> String {
    if v.is_nan() {
        "--".to_string()
    } else {
        let t = format!("{v:.6}");
        t.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

fn error(e: calc::PowerError) -> AnalysisError {
    AnalysisError::BadOption(e.to_string())
}

/// The way the powers of a request are computed.
#[derive(Clone, Copy)]
pub(super) enum Method {
    T(calc::PowerTest),
    Anova,
    Rate(calc::RateTest, calc::RateOptions),
}

impl Method {
    /// The power for `n` observations (per group) of the compared values `a` and `b`; NaN where there is none.
    pub(super) fn power(self, spec: &PowerSpec, n: f64, a: f64, b: f64) -> f64 {
        self.powers(spec, &[n], a, b).map_or(f64::NAN, |p| p[0])
    }

    fn powers(self, spec: &PowerSpec, sizes: &[f64], a: f64, b: f64) -> Result<Vec<f64>, calc::PowerError> {
        match self {
            Method::T(t) => calc::t_powers(t, sizes, b - a, spec.sd, spec.alpha, spec.two_sided),
            Method::Anova => calc::anova_powers(sizes, spec.levels, spec.css, spec.sd, spec.alpha),
            Method::Rate(t, o) => calc::rate_powers_with(t, sizes, a, b, spec.alpha, spec.two_sided, o),
        }
    }

    fn sizes(self, spec: &PowerSpec, powers: &[f64], a: f64, b: f64) -> Result<calc::SampleSizes, calc::PowerError> {
        match self {
            Method::T(t) => calc::t_sample_sizes(t, powers, b - a, spec.sd, spec.alpha, spec.two_sided),
            Method::Anova => calc::anova_sample_sizes(powers, spec.levels, spec.css, spec.sd, spec.alpha),
            Method::Rate(t, o) => calc::rate_sample_sizes_with(t, powers, a, b, spec.alpha, spec.two_sided, o),
        }
    }
}

fn refuse<T>(why: &str) -> Result<T, AnalysisError> {
    Err(AnalysisError::BadOption(why.into()))
}

impl PowerSpec {
    /// The compared pairs of values, one per alternative.
    fn pairs(&self) -> Vec<(f64, f64)> {
        if self.alternatives.is_empty() {
            return vec![(self.mean1, self.mean2)];
        }
        let second = self.kind.two_groups();
        self.alternatives.iter().map(|&v| if second { (self.mean1, v) } else { (v, self.mean2) }).collect()
    }

    /// The methods to compute, each with its name where there is a choice; refuses what does not belong to the test.
    fn methods(&self) -> Result<Vec<(Option<&'static str>, Method)>, AnalysisError> {
        let Some(test) = self.kind.rate_test() else {
            if self.kind == PowerKind::Anova && !self.alternatives.is_empty() {
                return refuse("the ANOVA has no alternative values; give the corrected sum of squares");
            }
            if self.side.is_some() {
                return refuse("the side of a one-sided test can be named for proportions, variances and rates only");
            }
            return Ok(vec![(
                None,
                match self.kind {
                    PowerKind::OneSampleT => Method::T(calc::PowerTest::OneSample),
                    PowerKind::TwoSampleT => Method::T(calc::PowerTest::TwoSample),
                    PowerKind::PairedT => Method::T(calc::PowerTest::Paired),
                    _ => Method::Anova,
                },
            )]);
        };
        let proportions = matches!(test, calc::RateTest::OneProportion | calc::RateTest::TwoProportions);
        let rates = matches!(test, calc::RateTest::OnePoissonRate | calc::RateTest::TwoPoissonRates);
        for (a, b) in self.pairs() {
            if proportions && !(a > 0.0 && a < 1.0 && b > 0.0 && b < 1.0) {
                return refuse("the proportions must lie between 0 and 1");
            }
            if !proportions && !(a > 0.0 && b > 0.0 && a.is_finite() && b.is_finite()) {
                return refuse(if rates { "the rates must be above 0" } else { "the variances must be above 0" });
            }
        }
        // T500, T770: the options belong to some tests only.
        let ratio = matches!(test, calc::RateTest::TwoProportions | calc::RateTest::TwoVariances);
        if self.exact && test != calc::RateTest::OneProportion {
            return refuse("the exact binomial test is for one proportion");
        }
        if !(self.ratio.is_finite() && self.ratio > 0.0) || (!ratio && self.ratio != 1.0) {
            return refuse("the group size ratio must be above 0, and it is for two proportions or two variances");
        }
        let (t1, t2) = self.exposure;
        if !(t1 > 0.0 && t1.is_finite() && t2 > 0.0 && t2.is_finite()) {
            return refuse("the exposures must be above 0");
        }
        if (!rates && t1 != 1.0) || (test != calc::RateTest::TwoPoissonRates && t2 != 1.0) {
            return refuse("an exposure is for a Poisson rate, and a second one for two rates");
        }
        let options = calc::RateOptions {
            ratio: self.ratio,
            pooled: self.pooled,
            exact: self.exact,
            levene: false,
            tail: self.side.map(|s| if s == PowerSide::Greater { calc::Tail::Upper } else { calc::Tail::Lower }),
            exposure: self.exposure,
        };
        if test != calc::RateTest::TwoVariances {
            return Ok(vec![(None, Method::Rate(test, options))]);
        }
        let mut methods = Vec::new();
        if self.levene {
            methods.push((Some("Levene's"), Method::Rate(test, calc::RateOptions { levene: true, ..options })));
        }
        if self.f_test {
            methods.push((Some("F Test"), Method::Rate(test, options)));
        }
        if methods.is_empty() {
            return refuse("choose Levene's test, the F test or both");
        }
        Ok(methods)
    }

    /// The first lines of the notes: the test and the compared values.
    fn describe(&self) -> Vec<String> {
        let two = self.kind.two_groups();
        let list = |values: Vec<f64>| values.iter().map(|v| num(*v)).collect::<Vec<_>>().join(", ");
        let pairs = self.pairs();
        // Where several alternatives are given they stand in one list.
        let a = if two || pairs.len() < 2 { num(pairs[0].0) } else { list(pairs.iter().map(|p| p.0).collect()) };
        let b = if !two || pairs.len() < 2 { num(pairs[0].1) } else { list(pairs.iter().map(|p| p.1).collect()) };
        let ratio = if pairs.len() < 2 { format!("ratio {}, ", num(pairs[0].0 / pairs[0].1)) } else { String::new() };
        let Some(test) = self.kind.rate_test() else {
            let sided = if self.two_sided { ", two-sided test" } else { ", one-sided test" };
            return vec![
                format!(
                    "{}: significance level {}{}, standard deviation {}.",
                    self.kind.label(),
                    num(self.alpha),
                    if self.kind == PowerKind::Anova { "" } else { sided },
                    num(self.sd)
                ),
                if self.kind == PowerKind::Anova {
                    let (k, css) = (num(self.levels), num(self.css));
                    format!("{k} groups, corrected sum of squares of the means {css}.")
                } else if pairs.len() > 1 {
                    format!("Means {a} and {b}.")
                } else {
                    format!("Means {a} and {b} (difference {}).", num(pairs[0].1 - pairs[0].0))
                },
            ];
        };
        let sided = match (self.two_sided, self.side) {
            (true, _) => "two-sided test",
            (false, None) => "one-sided test",
            (false, Some(PowerSide::Greater)) => "one-sided test (greater than)",
            (false, Some(PowerSide::Less)) => "one-sided test (less than)",
        };
        vec![
            format!("{}: significance level {}, {sided}.", self.kind.label(), num(self.alpha)),
            match test {
                calc::RateTest::OneProportion => {
                    let how = if self.exact { "exact binomial test" } else { "normal approximation" };
                    format!("Proportion {a} against {b} ({how}).")
                }
                calc::RateTest::TwoProportions => {
                    let how = if self.pooled { "pooled" } else { "unpooled" };
                    format!("Proportions {a} and {b} (normal approximation, {how}).")
                }
                calc::RateTest::OneVariance => format!("Variance {a} against {b} ({ratio}chi-square test)."),
                calc::RateTest::TwoVariances => {
                    let how = match (self.levene, self.f_test) {
                        (true, true) => "Levene's test and F test",
                        (true, false) => "Levene's test",
                        _ => "F test",
                    };
                    format!("Variances {a} and {b} ({ratio}{how}).")
                }
                calc::RateTest::OnePoissonRate => {
                    format!("Rate {a} against {b}, exposure {} (normal approximation).", num(self.exposure.0))
                }
                calc::RateTest::TwoPoissonRates => {
                    let (t1, t2) = self.exposure;
                    format!("Rates {a} and {b}, exposures {} and {} (normal approximation).", num(t1), num(t2))
                }
            },
        ]
    }

    /// The last line of the notes: what the sample sizes count.
    fn size_note(&self) -> Option<String> {
        let rate = self.kind.rate_test().is_some();
        Some(if rate && self.ratio != 1.0 {
            format!("Sample sizes are the first group's; the second group has {} times as many.", num(self.ratio))
        } else if !rate && matches!(self.goal, PowerGoal::SampleSize(_)) {
            return None;
        } else if self.kind.per_group() {
            "Sample sizes are per group.".to_string()
        } else if rate {
            "Sample sizes are the number of observations.".to_string()
        } else {
            "Sample sizes are the number of observations (pairs).".to_string()
        })
    }
}

/// Runs a power analysis without touching a project.
pub fn power_analysis(spec: &PowerSpec) -> Result<PowerOutput, AnalysisError> {
    let methods = spec.methods()?;
    let pairs = spec.pairs();
    let several = pairs.len() > 1;
    if several && pairs.iter().any(|(a, b)| !(a.is_finite() && b.is_finite())) {
        return refuse("the alternative values must be numbers");
    }
    let alternative = |(a, b): (f64, f64)| if spec.kind.two_groups() { b } else { a };
    // Of several alternatives the one that fails is named.
    let failed = |pair: (f64, f64), e: calc::PowerError| {
        if several {
            let name = spec.kind.alternative_name();
            AnalysisError::BadOption(format!("{name} {}: {e}", num(alternative(pair))))
        } else {
            error(e)
        }
    };
    let mut notes = spec.describe();
    let mut columns = Vec::new();
    let asked = match &spec.goal {
        PowerGoal::Power(v) | PowerGoal::SampleSize(v) => v,
    };
    if several {
        let values = pairs.iter().flat_map(|&p| asked.iter().map(move |_| alternative(p))).collect();
        columns.push((spec.kind.alternative_name().to_string(), values));
    }
    let asked_name = if matches!(spec.goal, PowerGoal::Power(_)) { "Sample Size" } else { "Target Power" };
    columns.push((asked_name.to_string(), pairs.iter().flat_map(|_| asked.iter().copied()).collect()));
    let mut curves = Vec::new();
    let mut already = false;
    for &(name, method) in &methods {
        // With one method its name stands in the notes; with two in the column names.
        let titled = |what: &str| match name {
            Some(m) if methods.len() > 1 => format!("{m} {what}"),
            _ => what.to_string(),
        };
        let mut sizes = Vec::new();
        let mut powers = Vec::new();
        for &pair in &pairs {
            let (a, b) = pair;
            match &spec.goal {
                PowerGoal::Power(n) => {
                    powers.extend(method.powers(spec, n, a, b).map_err(|e| failed(pair, e))?);
                    sizes.extend(n);
                }
                PowerGoal::SampleSize(p) => {
                    let found = method.sizes(spec, p, a, b).map_err(|e| failed(pair, e))?;
                    if let Some(l) = found.lowest {
                        notes.push(lowest_note(spec, titled(""), several.then(|| alternative(pair)), l));
                    }
                    already |= found.below_lowest.iter().any(|b| *b);
                    powers.extend(found.sizes.iter().map(|&n| method.power(spec, n, a, b)));
                    sizes.extend(found.sizes);
                }
            }
        }
        if spec.curve {
            match power_curve::curve(spec, name, method, &pairs, &sizes) {
                Ok(c) => curves.push(c),
                Err(why) => notes.push(why),
            }
        }
        if matches!(spec.goal, PowerGoal::SampleSize(_)) {
            columns.push((titled("Sample Size"), sizes));
            columns.push((titled("Actual Power"), powers));
        } else {
            columns.push((titled("Power"), powers));
        }
    }
    if already {
        notes.push(if spec.kind.rate_test().is_some() {
            "A wanted power that the smallest sample already reaches has no sample size.".to_string()
        } else {
            "A wanted power that the smallest sample already reaches has no sample size (Origin reports an error and \
             leaves the cell empty, or gives 2 for the two-sample test)."
                .to_string()
        });
    }
    notes.extend(spec.size_note());
    Ok(PowerOutput { columns, curves, notes })
}

/// The note with the power of the smallest sample; `method` is empty or ends with a space.
fn lowest_note(spec: &PowerSpec, method: String, alternative: Option<f64>, power: f64) -> String {
    let what = if matches!(spec.kind, PowerKind::OnePoissonRate | PowerKind::TwoPoissonRates) {
        "1 observation"
    } else if spec.ratio < 1.0 {
        "2 observations in the second group"
    } else {
        "2 observations"
    };
    let of = alternative.map_or(String::new(), |v| format!(" for {} {}", spec.kind.alternative_name(), num(v)));
    let method = method.trim_end();
    if method.is_empty() {
        format!("The power of the smallest sample ({what}) is {}{of}.", num(power))
    } else {
        format!("{method}: the power of the smallest sample ({what}) is {}{of}.", num(power))
    }
}

impl Project {
    /// Runs a power analysis and puts the result in a new workbook (`Power1`, ...): the table on its first sheet, and
    /// with [`PowerSpec::curve`] the points of each power curve on a further one, with a graph.
    pub fn power_analysis(&mut self, spec: &PowerSpec) -> Result<Report, AnalysisError> {
        let out = power_analysis(spec)?;
        let book = self.add_workbook(&format!("Power and sample size: {}", spec.kind.label()));
        let name = match spec.goal {
            PowerGoal::Power(_) => "Power",
            PowerGoal::SampleSize(_) => "SampleSize",
        };
        let rows = out.columns[0].1.len();
        for (title, values) in out.columns {
            let id = self
                .add_column(book, 0, Designation::Y, ColumnData::numeric(values))
                .expect("the workbook was just added");
            if let Some(c) = self.column_mut(id) {
                c.long_name = title;
            }
        }
        if let Some(b) = self.workbook_mut(book) {
            b.sheets[0].name = name.to_string();
        }
        let mut graphs = Vec::new();
        for (i, c) in out.curves.iter().enumerate() {
            graphs.push(self.power_curve_graph(book, i + 1, spec.kind, c));
        }
        Ok(Report {
            book,
            sheet: 0,
            new_columns: Vec::new(),
            new_sheet: Some(0),
            more_sheets: (1..=graphs.len()).collect(),
            new_graph: graphs.first().copied(),
            more_graphs: graphs.into_iter().skip(1).collect(),
            table: None,
            message: format!(
                "{}: {rows} rows in workbook {}",
                spec.kind.label(),
                self.workbook(book).map_or("", |b| &b.name)
            ),
            notes: out.notes,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::PlotKind;

    fn column<'a>(out: &'a PowerOutput, name: &str) -> &'a [f64] {
        &out.columns.iter().find(|c| c.0 == name).unwrap_or_else(|| panic!("{name}: {:?}", out.columns)).1
    }

    fn names(out: &PowerOutput) -> Vec<&str> {
        out.columns.iter().map(|c| c.0.as_str()).collect()
    }

    fn rate(kind: PowerKind, mean1: f64, mean2: f64, goal: PowerGoal) -> PowerSpec {
        PowerSpec { kind, mean1, mean2, goal, ..Default::default() }
    }

    #[test]
    fn a_sample_size_table_has_the_target_the_size_and_the_actual_power() {
        // The numbers printed in OriginLab's tutorial "Power and Sample Size".
        let spec = PowerSpec {
            two_sided: false,
            side: Some(PowerSide::Greater),
            ..rate(PowerKind::OnePoissonRate, 8.0, 5.0, PowerGoal::SampleSize(vec![0.8, 0.9, 0.95]))
        };
        let out = power_analysis(&spec).unwrap();
        assert_eq!(names(&out), ["Target Power", "Sample Size", "Actual Power"]);
        assert_eq!(column(&out, "Sample Size"), [5.0, 6.0, 8.0]);
        for (p, want) in column(&out, "Actual Power").iter().zip([0.85799, 0.90281, 0.9554]) {
            assert!((p - want).abs() < 5.1e-6, "{p} vs {want}");
        }
    }

    #[test]
    fn several_alternatives_make_a_block_of_rows_each() {
        let sizes = PowerGoal::Power(vec![40.0, 80.0]);
        let one = |v: f64| power_analysis(&rate(PowerKind::TwoProportions, 0.3, v, sizes.clone())).unwrap();
        let spec =
            PowerSpec { alternatives: vec![0.15, 0.5], ..rate(PowerKind::TwoProportions, 0.3, 0.9, sizes.clone()) };
        let out = power_analysis(&spec).unwrap();
        assert_eq!(names(&out), ["2nd Group Proportion", "Sample Size", "Power"]);
        assert_eq!(column(&out, "2nd Group Proportion"), [0.15, 0.15, 0.5, 0.5]);
        assert_eq!(column(&out, "Sample Size"), [40.0, 80.0, 40.0, 80.0]);
        assert_eq!(column(&out, "Power"), [column(&one(0.15), "Power"), column(&one(0.5), "Power")].concat());
        // For one sample the alternative is the first value; the t tests take a list too.
        let t = PowerSpec { alternatives: vec![1.0, 2.0], ..rate(PowerKind::OneSampleT, 9.0, 0.0, sizes.clone()) };
        let out = power_analysis(&t).unwrap();
        let single = power_analysis(&rate(PowerKind::OneSampleT, 2.0, 0.0, sizes)).unwrap();
        assert_eq!(column(&out, "Power")[2..], *column(&single, "Power"));
        // The alternative that fails is named.
        let bad = PowerSpec {
            alternatives: vec![0.5, 0.3],
            ..rate(PowerKind::TwoProportions, 0.3, 0.9, PowerGoal::SampleSize(vec![0.8]))
        };
        let e = power_analysis(&bad).unwrap_err().to_string();
        assert!(e.contains("2nd Group Proportion 0.3") && e.contains("effect is zero"), "{e}");
    }

    #[test]
    fn two_variances_have_a_block_for_each_method() {
        let spec = rate(PowerKind::TwoVariances, 0.75, 1.0, PowerGoal::Power(vec![40.0, 50.0]));
        let out = power_analysis(&spec).unwrap();
        assert_eq!(names(&out), ["Sample Size", "Levene's Power", "F Test Power"]);
        for (name, want) in [("Levene's Power", [0.12877, 0.15164]), ("F Test Power", [0.14226, 0.16783])] {
            for (p, want) in column(&out, name).iter().zip(want) {
                assert!((p - want).abs() < 5.1e-6, "{name}: {p} vs {want}");
            }
        }
        let f = power_analysis(&PowerSpec { levene: false, ..spec.clone() }).unwrap();
        assert_eq!(names(&f), ["Sample Size", "Power"]);
        assert_eq!(column(&f, "Power"), column(&out, "F Test Power"));
        assert!(power_analysis(&PowerSpec { levene: false, f_test: false, ..spec }).is_err());
    }

    #[test]
    fn a_stored_request_from_before_keeps_its_unpooled_and_f_tests() {
        let old = |kind: &str| {
            let text = format!(
                r#"{{"kind":"{kind}","goal":{{"Power":[40.0]}},"alpha":0.05,"two_sided":true,"mean1":0.6,"mean2":0.4,
                "sd":1.0,"levels":3.0,"css":1.0}}"#
            );
            power_analysis(&serde_json::from_str(&text).unwrap()).unwrap()
        };
        let goal = PowerGoal::Power(vec![40.0]);
        let unpooled = PowerSpec { pooled: false, ..rate(PowerKind::TwoProportions, 0.6, 0.4, goal.clone()) };
        assert_eq!(old("TwoProportions"), power_analysis(&unpooled).unwrap());
        let f = PowerSpec { levene: false, ..rate(PowerKind::TwoVariances, 0.6, 0.4, goal) };
        assert_eq!(old("TwoVariances"), power_analysis(&f).unwrap());
    }

    #[test]
    fn options_of_another_test_are_refused() {
        let goal = || PowerGoal::Power(vec![40.0]);
        for spec in [
            PowerSpec { alternatives: vec![1.0], ..rate(PowerKind::Anova, 0.0, 1.0, goal()) },
            PowerSpec { side: Some(PowerSide::Less), ..rate(PowerKind::TwoSampleT, 0.0, 1.0, goal()) },
            PowerSpec { exposure: (2.0, 1.0), ..rate(PowerKind::TwoVariances, 2.0, 1.0, goal()) },
            PowerSpec { exposure: (2.0, 3.0), ..rate(PowerKind::OnePoissonRate, 2.0, 1.0, goal()) },
            PowerSpec { exposure: (0.0, 1.0), ..rate(PowerKind::OnePoissonRate, 2.0, 1.0, goal()) },
            PowerSpec { ratio: 2.0, ..rate(PowerKind::TwoPoissonRates, 2.0, 1.0, goal()) },
            PowerSpec { alternatives: vec![0.0], ..rate(PowerKind::OnePoissonRate, 2.0, 1.0, goal()) },
        ] {
            assert!(power_analysis(&spec).is_err(), "{spec:?}");
        }
    }

    #[test]
    fn curves_start_at_alpha_and_pass_through_the_marks() {
        for kind in [
            PowerKind::OneSampleT,
            PowerKind::TwoSampleT,
            PowerKind::PairedT,
            PowerKind::OneProportion,
            PowerKind::TwoProportions,
            PowerKind::OneVariance,
            PowerKind::TwoVariances,
            PowerKind::OnePoissonRate,
            PowerKind::TwoPoissonRates,
        ] {
            for (two_sided, a, b) in [(true, 0.3, 0.5), (false, 0.3, 0.5), (false, 0.5, 0.3)] {
                let b = if kind == PowerKind::PairedT { 0.0 } else { b };
                let spec = PowerSpec { two_sided, curve: true, ..rate(kind, a, b, PowerGoal::Power(vec![60.0, 20.0])) };
                let out = power_analysis(&spec).unwrap();
                assert_eq!(out.curves.len(), if kind == PowerKind::TwoVariances { 2 } else { 1 }, "{:?}", out.notes);
                for c in &out.curves {
                    let what = format!("{kind:?} {two_sided} {a} {b} {:?}", c.method);
                    assert_eq!(c.sizes, [20.0, 60.0], "{what}");
                    assert!(c.x.windows(2).all(|w| w[0] < w[1]), "{what}: {:?}", c.x);
                    for line in &c.powers {
                        // Without an effect the power is alpha (Levene's formula: a little less for small samples);
                        // some of the tests dip a little below it next to that.
                        let levene = c.method == Some("Levene's");
                        assert!(levene || line.iter().any(|p| (p - 0.05).abs() < 1e-7), "{what}: {line:?}");
                        assert!(line.iter().all(|p| *p > 0.04), "{what}: {line:?}");
                        assert!(line.iter().all(|p| (0.0..=1.0).contains(p)), "{what}");
                    }
                    // The marks lie inside the drawn range and on their lines (the points are close together).
                    for (x, p) in c.marks.0.iter().zip(&c.marks.1) {
                        assert!(c.x[0] <= *x && *x <= c.x[c.x.len() - 1], "{what}: {x}");
                        let i = c.x.partition_point(|v| v < x).clamp(1, c.x.len() - 1);
                        let on = |l: &Vec<f64>| {
                            let t = (x - c.x[i - 1]) / (c.x[i] - c.x[i - 1]);
                            (l[i - 1] + t * (l[i] - l[i - 1]) - p).abs() < 2e-3
                        };
                        assert!(c.powers.iter().any(on), "{what}: {x} {p}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_project_gets_a_sheet_and_a_graph_for_each_curve() {
        let mut p = Project::new();
        let spec =
            PowerSpec { curve: true, ..rate(PowerKind::TwoVariances, 0.75, 1.0, PowerGoal::Power(vec![40.0, 50.0])) };
        let r = p.power_analysis(&spec).unwrap();
        let sheets: Vec<&str> = p.workbook(r.book).unwrap().sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(sheets, ["Power", "Levene's Power Curve", "F Test Power Curve"]);
        assert_eq!((r.more_sheets.clone(), r.more_graphs.len()), (vec![1, 2], 1));
        let g = p.graph(r.new_graph.unwrap()).unwrap();
        let kinds: Vec<PlotKind> = g.layers[0].plots.iter().map(|p| p.kind).collect();
        assert_eq!(kinds, [PlotKind::Line, PlotKind::Line, PlotKind::Scatter]);
        // The ANOVA has none, and says so.
        let anova = PowerSpec { kind: PowerKind::Anova, curve: true, ..Default::default() };
        let r = p.power_analysis(&anova).unwrap();
        assert!(r.new_graph.is_none() && r.notes.iter().any(|n| n.contains("no power curve")), "{:?}", r.notes);
        // A project with the curves saves and opens.
        let text = serde_json::to_string(&p).unwrap();
        assert_eq!(serde_json::from_str::<Project>(&text).unwrap().graphs().count(), 2);
    }
}

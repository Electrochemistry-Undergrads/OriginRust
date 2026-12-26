//! Control charts (T792): the points, centre lines, control limits and the eight tests for special causes of
//! OriginLab's published page "Algorithm for Control Charts" (Statistical Process Control app). The numbers printed
//! and drawn in OriginLab's "Tutorial for Control Charts" come out of these formulas with the usual range constants
//! of `capability` (d2 = 1.128 for two values). `docs/spec/statistics.md` section 59 says what each choice does.
//!
//! The older X bar R plot of the Plot menu (`qc.rs`, measured in Origin 2016) is a separate thing.

use crate::capability::{WithinSigma, c4, range, range_constants, subgroup_sd, successive_sd};

/// Which chart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ChartType {
    #[default]
    XbarR,
    XbarS,
    Xbar,
    R,
    S,
    /// Individuals and moving range.
    Imr,
    Individuals,
    MovingRange,
    P,
    LaneyP,
    Np,
    U,
    LaneyU,
    C,
    MovingAverage,
    Ewma,
    Cusum,
}

impl ChartType {
    pub const ALL: [ChartType; 17] = [
        ChartType::XbarR,
        ChartType::XbarS,
        ChartType::Xbar,
        ChartType::R,
        ChartType::S,
        ChartType::Imr,
        ChartType::Individuals,
        ChartType::MovingRange,
        ChartType::P,
        ChartType::LaneyP,
        ChartType::Np,
        ChartType::U,
        ChartType::LaneyU,
        ChartType::C,
        ChartType::MovingAverage,
        ChartType::Ewma,
        ChartType::Cusum,
    ];

    /// Origin's name of the chart.
    pub fn name(self) -> &'static str {
        match self {
            ChartType::XbarR => "Xbar-R",
            ChartType::XbarS => "Xbar-S",
            ChartType::Xbar => "Xbar",
            ChartType::R => "R",
            ChartType::S => "S",
            ChartType::Imr => "I-MR",
            ChartType::Individuals => "Individuals",
            ChartType::MovingRange => "Moving Range",
            ChartType::P => "P",
            ChartType::LaneyP => "Laney P'",
            ChartType::Np => "NP",
            ChartType::U => "U",
            ChartType::LaneyU => "Laney U'",
            ChartType::C => "C",
            ChartType::MovingAverage => "Moving Average",
            ChartType::Ewma => "EWMA",
            ChartType::Cusum => "CUSUM",
        }
    }

    /// The word `argos analyze controlchart --chart` takes.
    pub fn key(self) -> &'static str {
        match self {
            ChartType::XbarR => "xbar-r",
            ChartType::XbarS => "xbar-s",
            ChartType::Xbar => "xbar",
            ChartType::R => "r",
            ChartType::S => "s",
            ChartType::Imr => "i-mr",
            ChartType::Individuals => "i",
            ChartType::MovingRange => "mr",
            ChartType::P => "p",
            ChartType::LaneyP => "laney-p",
            ChartType::Np => "np",
            ChartType::U => "u",
            ChartType::LaneyU => "laney-u",
            ChartType::C => "c",
            ChartType::MovingAverage => "ma",
            ChartType::Ewma => "ewma",
            ChartType::Cusum => "cusum",
        }
    }

    pub fn parse(s: &str) -> Option<ChartType> {
        let s = s.to_ascii_lowercase();
        ChartType::ALL.into_iter().find(|c| c.key() == s)
    }

    /// Counts of defectives or defects, not measurements.
    pub fn is_attribute(self) -> bool {
        matches!(
            self,
            ChartType::P | ChartType::LaneyP | ChartType::Np | ChartType::U | ChartType::LaneyU | ChartType::C
        )
    }

    /// Single values only.
    pub fn is_individual(self) -> bool {
        matches!(self, ChartType::Imr | ChartType::Individuals | ChartType::MovingRange)
    }

    /// Plots sums or averages over earlier points, so that only the limits are tested.
    pub fn is_time_weighted(self) -> bool {
        matches!(self, ChartType::MovingAverage | ChartType::Ewma | ChartType::Cusum)
    }
}

/// How the standard deviation of the process is estimated from the data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SigmaMethod {
    /// Subgroups: R bar for Xbar-R and R, S bar for Xbar-S and S, the pooled deviation for the others. Single
    /// values: the mean moving range.
    #[default]
    Auto,
    Rbar,
    Sbar,
    Pooled,
    MovingRange,
    MedianRange,
    Mssd,
}

/// The number of tests for special causes.
pub const TESTS: usize = 8;

/// The K that the tests start with.
pub const DEFAULT_K: [f64; TESTS] = [3.0, 9.0, 6.0, 14.0, 2.0, 4.0, 15.0, 8.0];

/// The tests for special causes: which are made and their K.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tests {
    pub on: [bool; TESTS],
    /// Test 1: the number of standard deviations (also that of the control limits, whether or not the test is
    /// made). The other tests: a whole number of points.
    pub k: [f64; TESTS],
}

impl Default for Tests {
    fn default() -> Self {
        let mut on = [false; TESTS];
        on[0] = true;
        Tests { on, k: DEFAULT_K }
    }
}

/// Reads a choice of tests: `all`, `none` or numbers with an optional K, "1,2,6=4" or "1=2.5". Test 1 keeps its K when
/// it is not named (it sets the limits).
pub fn parse_tests(text: &str) -> Result<Tests, String> {
    let mut tests = Tests { on: [false; TESTS], k: DEFAULT_K };
    for part in text.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if part.eq_ignore_ascii_case("all") {
            tests.on = [true; TESTS];
            continue;
        }
        if part.eq_ignore_ascii_case("none") {
            continue;
        }
        let (number, k) = part.split_once('=').map_or((part, None), |(n, k)| (n.trim(), Some(k.trim())));
        let number: usize = number
            .parse()
            .ok()
            .filter(|n| (1..=TESTS).contains(n))
            .ok_or_else(|| format!("{number:?} is not one of the tests 1 to {TESTS}"))?;
        tests.on[number - 1] = true;
        if let Some(k) = k {
            tests.k[number - 1] = k.parse().map_err(|_| format!("the K {k:?} of test {number} is not a number"))?;
        }
    }
    Ok(tests)
}

/// The options of a control chart.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    pub chart: ChartType,
    /// The historical mean, proportion (P, Laney P', NP), rate (U, Laney U') or count (C).
    pub mean: Option<f64>,
    /// The historical standard deviation of the measurements.
    pub sigma: Option<f64>,
    pub method: SigmaMethod,
    /// Use the unbiasing constant c4 (pooled and S bar; also the centre of an S chart).
    pub unbias: bool,
    /// Values in a moving range.
    pub range_length: usize,
    /// Points in a moving average.
    pub average_length: usize,
    /// The weight of the newest point of an EWMA chart.
    pub weight: f64,
    /// The CUSUM target; the mean of the data when not given.
    pub target: Option<f64>,
    /// CUSUM decision interval, in standard deviations of a subgroup mean.
    pub h: f64,
    /// CUSUM slack, in the same unit.
    pub slack: f64,
    /// CUSUM fast initial response, in the same unit.
    pub fir: Option<f64>,
    /// Start a CUSUM again after a point beyond its limit.
    pub reset: bool,
    pub tests: Tests,
}

impl Default for Options {
    fn default() -> Self {
        Options {
            chart: ChartType::XbarR,
            mean: None,
            sigma: None,
            method: SigmaMethod::Auto,
            unbias: true,
            range_length: 2,
            average_length: 3,
            weight: 0.2,
            target: None,
            h: 4.0,
            slack: 0.5,
            fir: None,
            reset: false,
            tests: Tests::default(),
        }
    }
}

/// The data of one chart.
#[derive(Debug, Clone, Copy)]
pub enum Data<'a> {
    /// Measurements in time order and the sizes of the subgroups they are cut into.
    Values { values: &'a [f64], sizes: &'a [usize] },
    /// Defectives or defects per subgroup and the subgroup sizes (not used by the C chart).
    Counts { counts: &'a [f64], sizes: &'a [f64] },
}

/// One of the plots of a chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Panel {
    /// The chart's short name in the table of failed points ("X Bar", "R", "I", "MR", "P").
    pub code: &'static str,
    /// The title of the vertical axis.
    pub axis: &'static str,
    /// The name of the centre line.
    pub center_name: &'static str,
    /// The plotted points; missing where a chart has none (the first moving range). The upper sums of a CUSUM.
    pub points: Vec<f64>,
    /// The lower sums of a CUSUM, empty for other charts.
    pub lower: Vec<f64>,
    pub center: Vec<f64>,
    pub lcl: Vec<f64>,
    pub ucl: Vec<f64>,
    /// The failed points (counted from 0) of each test that found some, by test number (1 to 8).
    pub failed: Vec<(usize, Vec<usize>)>,
}

/// A computed chart.
#[derive(Debug, Clone, PartialEq)]
pub struct Chart {
    pub panels: Vec<Panel>,
    /// The number of subgroups or observations.
    pub points: usize,
    /// The standard deviation the limits are made with (measurements).
    pub sigma_within: Option<f64>,
    /// The sample standard deviation of all measurements.
    pub sigma_overall: Option<f64>,
    /// Laney P' and U'.
    pub sigma_z: Option<f64>,
    /// The process mean, proportion, rate, count or target.
    pub mean: f64,
    /// The limits are not the same for every point because the subgroups are not.
    pub unequal: bool,
}

/// Why a chart was not made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlError {
    NoData,
    /// The chart needs single values.
    NeedsSingles,
    /// The chart needs subgroups of 2 or more.
    NeedsSubgroups,
    /// A range of more values than the constants are known for.
    TooLarge(usize),
    /// A moving range of fewer than 2 values or more than the constants are known for.
    RangeLength,
    /// Too few values for the moving range or the estimate.
    TooFew,
    Bad(&'static str),
}

impl std::fmt::Display for ControlError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ControlError::NoData => f.write_str("there are no values"),
            ControlError::NeedsSingles => {
                f.write_str("this chart plots single values: set the subgroup size to 1, or choose an Xbar chart")
            }
            ControlError::NeedsSubgroups => {
                f.write_str("this chart needs subgroups of 2 or more values: set the subgroup size, or choose I-MR")
            }
            ControlError::TooLarge(n) => write!(
                f,
                "there are no range constants for {n} values (at most {}): use an Xbar-S or S chart, or for a chart \
                 without ranges the pooled or S bar deviation",
                crate::capability::MAX_RANGE
            ),
            ControlError::RangeLength => {
                write!(f, "the length of a moving range must be 2 to {}", crate::capability::MAX_RANGE)
            }
            ControlError::TooFew => f.write_str("there are too few values to estimate the standard deviation"),
            ControlError::Bad(s) => f.write_str(s),
        }
    }
}

impl std::error::Error for ControlError {}

fn positive(v: f64, what: &'static str) -> Result<(), ControlError> {
    if v.is_finite() && v > 0.0 { Ok(()) } else { Err(ControlError::Bad(what)) }
}

fn check(o: &Options) -> Result<(), ControlError> {
    positive(o.tests.k[0], "K of test 1 (the number of standard deviations of the limits) must be above 0")?;
    for i in 1..TESTS {
        let least = if i == 4 || i == 5 || i >= 6 { 1.0 } else { 2.0 };
        let k = o.tests.k[i];
        if o.tests.on[i] && !(k >= least && k <= 1e9 && k.fract() == 0.0) {
            return Err(ControlError::Bad(
                "the K of tests 2 to 4 must be a whole number of 2 or more, that of tests 5 to 8 of 1 or more",
            ));
        }
    }
    if o.mean.is_some_and(|m| !m.is_finite()) || o.target.is_some_and(|m| !m.is_finite()) {
        return Err(ControlError::Bad("the historical mean and the target must be numbers"));
    }
    if let Some(s) = o.sigma {
        positive(s, "the historical standard deviation must be above 0")?;
    }
    if o.chart == ChartType::Ewma && !(o.weight > 0.0 && o.weight <= 1.0) {
        return Err(ControlError::Bad("the EWMA weight must be above 0 and at most 1"));
    }
    if o.chart == ChartType::MovingAverage && o.average_length < 1 {
        return Err(ControlError::Bad("a moving average takes 1 point or more"));
    }
    if o.chart == ChartType::Cusum {
        positive(o.h, "the CUSUM decision interval h must be above 0")?;
        if !(o.slack.is_finite() && o.slack >= 0.0) {
            return Err(ControlError::Bad("the CUSUM slack k must be 0 or more"));
        }
        if o.fir.is_some_and(|f| !(f.is_finite() && f >= 0.0)) {
            return Err(ControlError::Bad("the fast initial response must be 0 or more"));
        }
    }
    Ok(())
}

/// The chart of `data`.
pub fn chart(data: Data<'_>, o: &Options) -> Result<Chart, ControlError> {
    check(o)?;
    match (data, o.chart.is_attribute()) {
        (Data::Values { values, sizes }, false) => measured(values, sizes, o),
        (Data::Counts { counts, sizes }, true) => counted(counts, sizes, o),
        _ => Err(ControlError::Bad("the data do not fit the chart")),
    }
}

/// The largest difference that is rounding in numbers computed from values as large as `level`. It goes by the level
/// of the measurements, not of the two numbers compared: a range of 0.01 between values near 1000 has the noise of
/// 1000.
fn noise(level: f64) -> f64 {
    16.0 * f64::EPSILON * level
}

/// The largest absolute value; missing values are passed over.
fn largest(v: &[f64]) -> f64 {
    v.iter().fold(0.0, |a, x| a.max(x.abs()))
}

/// -1, 0 or 1 as `a` is below, level with (within `noise`) or above `b`.
fn side(a: f64, b: f64, noise: f64) -> i8 {
    let d = a - b;
    if d.abs() <= noise || d.is_nan() { 0 } else { d.signum() as i8 }
}

/// The failed points of the tests that are made. `sd[i]` is the standard deviation of point `i` about the centre;
/// `up_to` is the last test that applies to the chart (4 for ranges, deviations and counts). A point fails when it
/// completes the pattern, so of a run the points from the K-th on fail. `level` is the largest absolute value the
/// points were computed from, which says what differences are rounding.
pub fn run_tests(
    points: &[f64],
    center: &[f64],
    sd: &[f64],
    level: f64,
    tests: &Tests,
    up_to: usize,
) -> Vec<(usize, Vec<usize>)> {
    let n = points.len();
    let noise = noise(level);
    let mut out = Vec::new();
    for t in 0..up_to.min(TESTS) {
        if !tests.on[t] {
            continue;
        }
        let k = tests.k[t];
        let count = k as usize;
        // Which side of the centre a point lies beyond `z` standard deviations, 0 for neither.
        let beyond = |i: usize, z: f64| -> i8 {
            let d = points[i] - center[i];
            let limit = z * sd[i];
            if d.abs() - limit > noise { side(points[i], center[i], noise) } else { 0 }
        };
        let mut failed = Vec::new();
        let mut run = 0usize;
        let mut last = 0i8;
        for i in 0..n {
            if points[i].is_nan() {
                (run, last) = (0, 0);
                continue;
            }
            let fails = match t {
                0 => beyond(i, k) != 0,
                1 => {
                    let s = side(points[i], center[i], noise);
                    run = if s == 0 {
                        0
                    } else if s == last {
                        run + 1
                    } else {
                        1
                    };
                    last = s;
                    run >= count
                }
                2 => {
                    let s = if i == 0 { 0 } else { side(points[i], points[i - 1], noise) };
                    // `run` counts the steps of one direction: K points are K - 1 steps.
                    run = if s == 0 {
                        0
                    } else if s == last {
                        run + 1
                    } else {
                        1
                    };
                    last = s;
                    run + 1 >= count
                }
                3 => {
                    let s = if i == 0 { 0 } else { side(points[i], points[i - 1], noise) };
                    run = if s == 0 {
                        0
                    } else if s == -last {
                        run + 1
                    } else {
                        1
                    };
                    last = s;
                    run + 1 >= count
                }
                4 | 5 => {
                    let z = if t == 4 { 2.0 } else { 1.0 };
                    let s = beyond(i, z);
                    s != 0 && (i.saturating_sub(count)..=i).filter(|&j| beyond(j, z) == s).count() >= count
                }
                6 => {
                    let within = sd[i] > 0.0 && sd[i] - (points[i] - center[i]).abs() > noise;
                    run = if within { run + 1 } else { 0 };
                    run >= count
                }
                _ => {
                    run = if beyond(i, 1.0) != 0 { run + 1 } else { 0 };
                    run >= count
                }
            };
            if fails {
                failed.push(i);
            }
        }
        if !failed.is_empty() {
            out.push((t + 1, failed));
        }
    }
    out
}

/// A panel from its points, centre and standard deviations: limits at K of test 1, clipped to `floor` and `ceiling`,
/// and the tests up to `up_to`.
#[allow(clippy::too_many_arguments)]
fn panel(
    (code, axis, center_name): (&'static str, &'static str, &'static str),
    points: Vec<f64>,
    center: Vec<f64>,
    sd: &[f64],
    level: f64,
    floor: Option<f64>,
    ceiling: &[f64],
    tests: &Tests,
    up_to: usize,
) -> Panel {
    let k = tests.k[0];
    // A point without a centre line has no limits either (`max` and `min` would pass the floor or ceiling on).
    let lcl = center
        .iter()
        .zip(sd)
        .map(|(c, s)| if c.is_nan() { f64::NAN } else { floor.map_or(c - k * s, |f| (c - k * s).max(f)) })
        .collect();
    let ucl = center
        .iter()
        .zip(sd)
        .enumerate()
        .map(
            |(i, (c, s))| if c.is_nan() { f64::NAN } else { ceiling.get(i).map_or(c + k * s, |m| (c + k * s).min(*m)) },
        )
        .collect();
    let failed = run_tests(&points, &center, sd, level, tests, up_to);
    Panel { code, axis, center_name, points, lower: Vec::new(), center, lcl, ucl, failed }
}

struct Groups<'a> {
    values: &'a [f64],
    sizes: &'a [usize],
    means: Vec<f64>,
}

impl<'a> Groups<'a> {
    fn each(&self) -> impl Iterator<Item = &'a [f64]> {
        let (values, sizes) = (self.values, self.sizes);
        let mut at = 0;
        sizes.iter().map(move |m| {
            at += m;
            &values[at - m..at]
        })
    }
}

/// The mean, taken about the first value so that values far from 0 keep their digits.
fn mean_of(v: &[f64]) -> f64 {
    let base = v[0];
    base + v.iter().map(|x| x - base).sum::<f64>() / v.len() as f64
}

/// The standard deviation of the measurements by the chosen method.
fn estimate(g: &Groups<'_>, o: &Options) -> Result<f64, ControlError> {
    use crate::capability::CapabilityError as E;
    let singles = g.sizes.iter().all(|&m| m == 1);
    let method = match o.method {
        SigmaMethod::Auto if singles => SigmaMethod::MovingRange,
        SigmaMethod::Auto => match o.chart {
            ChartType::XbarR | ChartType::R => SigmaMethod::Rbar,
            ChartType::XbarS | ChartType::S => SigmaMethod::Sbar,
            _ => SigmaMethod::Pooled,
        },
        m => m,
    };
    let found = match method {
        SigmaMethod::MovingRange | SigmaMethod::MedianRange | SigmaMethod::Mssd => {
            if !singles {
                return Err(ControlError::Bad(
                    "moving ranges and successive differences are for single values; choose R bar, S bar or pooled",
                ));
            }
            let how = match method {
                SigmaMethod::MedianRange => WithinSigma::MedianRange,
                SigmaMethod::Mssd => WithinSigma::Mssd,
                _ => WithinSigma::Ranges,
            };
            successive_sd(g.values, how, o.range_length, o.unbias)
        }
        _ => {
            if singles {
                return Err(ControlError::NeedsSubgroups);
            }
            let how = match method {
                SigmaMethod::Rbar => WithinSigma::Ranges,
                SigmaMethod::Sbar => WithinSigma::Sbar,
                _ => WithinSigma::Pooled,
            };
            subgroup_sd(g.values, g.sizes, how, o.unbias)
        }
    };
    found.map(|(s, _)| s).map_err(|e| match e {
        E::GroupTooLarge(n) => ControlError::TooLarge(n),
        E::BadMovingRange(_) => ControlError::RangeLength,
        _ => ControlError::TooFew,
    })
}

fn measured(values: &[f64], sizes: &[usize], o: &Options) -> Result<Chart, ControlError> {
    if values.is_empty() || values.iter().any(|v| !v.is_finite()) {
        return Err(ControlError::NoData);
    }
    if sizes.iter().sum::<usize>() != values.len() || sizes.contains(&0) {
        return Err(ControlError::Bad("the subgroup sizes do not add up to the values"));
    }
    let chart = o.chart;
    let singles = sizes.iter().all(|&m| m == 1);
    if chart.is_individual() && !singles {
        return Err(ControlError::NeedsSingles);
    }
    if matches!(chart, ChartType::XbarR | ChartType::XbarS | ChartType::R | ChartType::S)
        && sizes.iter().all(|&m| m < 2)
    {
        return Err(ControlError::NeedsSubgroups);
    }
    let mut g = Groups { values, sizes, means: Vec::new() };
    g.means = g.each().map(mean_of).collect();
    let m = sizes.len();
    let mu = o.mean.unwrap_or_else(|| mean_of(values));
    let sigma = match o.sigma {
        Some(s) => s,
        None => estimate(&g, o)?,
    };
    let overall = (values.len() > 1).then(|| (crate::util::spread(values) / (values.len() - 1) as f64).sqrt());
    // Standard deviation of each subgroup mean.
    let mean_sd: Vec<f64> = sizes.iter().map(|&n| sigma / (n as f64).sqrt()).collect();
    let flat = vec![mu; m];
    let tests = &o.tests;
    let level = largest(values).max(mu.abs());
    let mut panels = Vec::new();
    if matches!(chart, ChartType::XbarR | ChartType::XbarS | ChartType::Xbar) {
        panels.push(panel(
            ("X Bar", "Sample Mean", "Xbar"),
            g.means.clone(),
            flat.clone(),
            &mean_sd,
            level,
            None,
            &[],
            tests,
            8,
        ));
    }
    if matches!(chart, ChartType::XbarR | ChartType::R) {
        let (mut points, mut center, mut sd) = (Vec::new(), Vec::new(), Vec::new());
        for group in g.each() {
            let n = group.len();
            if n < 2 {
                // One value has no range, and no limits of its own.
                points.push(f64::NAN);
                center.push(f64::NAN);
                sd.push(f64::NAN);
                continue;
            }
            let (d2, d3, _) = range_constants(n).ok_or(ControlError::TooLarge(n))?;
            points.push(range(group));
            center.push(d2 * sigma);
            sd.push(d3 * sigma);
        }
        panels.push(panel(("R", "Sample Range", "R"), points, center, &sd, level, Some(0.0), &[], tests, 4));
    }
    if matches!(chart, ChartType::XbarS | ChartType::S) {
        let (mut points, mut center, mut sd) = (Vec::new(), Vec::new(), Vec::new());
        for group in g.each() {
            let n = group.len();
            if n < 2 {
                points.push(f64::NAN);
                center.push(f64::NAN);
                sd.push(f64::NAN);
                continue;
            }
            let c = c4(n as f64);
            let c5 = ((1.0 - c) * (1.0 + c)).max(0.0).sqrt();
            points.push((crate::util::spread(group) / (n - 1) as f64).sqrt());
            center.push(if o.unbias { c * sigma } else { sigma });
            sd.push(if o.unbias { c5 * sigma } else { c5 / c * sigma });
        }
        panels.push(panel(("S", "Sample StDev", "S"), points, center, &sd, level, Some(0.0), &[], tests, 4));
    }
    if matches!(chart, ChartType::Imr | ChartType::Individuals) {
        panels.push(panel(
            ("I", "Individual Value", "X"),
            g.means.clone(),
            flat.clone(),
            &mean_sd,
            level,
            None,
            &[],
            tests,
            8,
        ));
    }
    if matches!(chart, ChartType::Imr | ChartType::MovingRange) {
        let w = o.range_length;
        let (d2, d3, _) = range_constants(w).ok_or(ControlError::RangeLength)?;
        if m < w {
            return Err(ControlError::TooFew);
        }
        let points = (0..m)
            .map(|i| {
                if i + 1 < w {
                    return f64::NAN;
                }
                range(&values[i + 1 - w..=i])
            })
            .collect();
        let (center, sd) = (vec![d2 * sigma; m], vec![d3 * sigma; m]);
        panels.push(panel(("MR", "Moving Range", "MR"), points, center, &sd, level, Some(0.0), &[], tests, 4));
    }
    if chart == ChartType::MovingAverage {
        let v = o.average_length;
        let (mut points, mut sd) = (Vec::new(), Vec::new());
        for i in 0..m {
            let from = (i + 1).saturating_sub(v);
            let count = (i + 1 - from) as f64;
            points.push(mean_of(&g.means[from..=i]));
            sd.push(sigma * sizes[from..=i].iter().map(|&n| 1.0 / n as f64).sum::<f64>().sqrt() / count);
        }
        panels.push(panel(("MA", "Moving Average", "X"), points, flat.clone(), &sd, level, None, &[], tests, 1));
    }
    if chart == ChartType::Ewma {
        let w = o.weight;
        let (mut points, mut sd) = (Vec::new(), Vec::new());
        // Sums about the centre, so that values far from 0 keep their digits.
        let (mut z, mut s) = (0.0, 0.0);
        for (x, &n) in g.means.iter().zip(sizes) {
            z = w * (x - mu) + (1.0 - w) * z;
            s = (1.0 - w) * (1.0 - w) * s + 1.0 / n as f64;
            points.push(mu + z);
            sd.push(w * sigma * s.sqrt());
        }
        panels.push(panel(("EWMA", "EWMA", "X"), points, flat.clone(), &sd, level, None, &[], tests, 1));
    }
    if chart == ChartType::Cusum {
        let target = o.target.or(o.mean).unwrap_or_else(|| mean_of(values));
        panels.push(cusum(&g.means, &mean_sd, target, level.max(target.abs()), o));
    }
    let shown = if chart == ChartType::Cusum { o.target.or(o.mean).unwrap_or_else(|| mean_of(values)) } else { mu };
    Ok(Chart {
        panels,
        points: m,
        sigma_within: Some(sigma),
        sigma_overall: overall,
        sigma_z: None,
        mean: shown,
        unequal: sizes.iter().any(|&n| n != sizes[0]),
    })
}

/// The tabular CUSUM of subgroup means about `target`.
fn cusum(means: &[f64], mean_sd: &[f64], target: f64, level: f64, o: &Options) -> Panel {
    let m = means.len();
    let noise = noise(level);
    let start = o.fir.map_or(0.0, |f| f * mean_sd[0]);
    let (mut upper, mut lower) = (Vec::with_capacity(m), Vec::with_capacity(m));
    let (mut cu, mut cl) = (start, -start);
    let mut failed = Vec::new();
    for (i, (&x, &s)) in means.iter().zip(mean_sd).enumerate() {
        let limit = o.h * s;
        // A mean on the target but for rounding adds nothing, however many there are.
        let d = if (x - target).abs() <= noise { 0.0 } else { x - target };
        cu = (cu + d - o.slack * s).max(0.0);
        cl = (cl + d + o.slack * s).min(0.0);
        upper.push(cu);
        lower.push(cl);
        let (above, below) = (cu - limit > noise, -cl - limit > noise);
        if above || below {
            failed.push(i);
        }
        if o.reset {
            if above {
                cu = start;
            }
            if below {
                cl = -start;
            }
        }
    }
    Panel {
        code: "CUSUM Chart",
        axis: "Cumulative Sum",
        center_name: "Xbar",
        points: upper,
        lower,
        center: vec![0.0; m],
        // Not `-o.h * s`: no spread would give a limit of -0.
        lcl: mean_sd.iter().map(|s| 0.0 - o.h * s).collect(),
        ucl: mean_sd.iter().map(|s| o.h * s).collect(),
        failed: if failed.is_empty() || !o.tests.on[0] { Vec::new() } else { vec![(1, failed)] },
    }
}

fn counted(counts: &[f64], sizes: &[f64], o: &Options) -> Result<Chart, ControlError> {
    let chart = o.chart;
    let m = counts.len();
    if m == 0 {
        return Err(ControlError::NoData);
    }
    if counts.iter().any(|x| !(x.is_finite() && *x >= 0.0)) {
        return Err(ControlError::Bad("counts must be numbers of 0 or more"));
    }
    let plain = chart == ChartType::C;
    if !plain && (sizes.len() != m || sizes.iter().any(|n| !(n.is_finite() && *n > 0.0))) {
        return Err(ControlError::Bad("every count needs a subgroup size above 0"));
    }
    let proportion = matches!(chart, ChartType::P | ChartType::LaneyP | ChartType::Np);
    if proportion && counts.iter().zip(sizes).any(|(x, n)| x > n) {
        return Err(ControlError::Bad("there cannot be more defectives than items in a subgroup"));
    }
    let data_mean = if plain {
        counts.iter().sum::<f64>() / m as f64
    } else {
        counts.iter().sum::<f64>() / sizes.iter().sum::<f64>()
    };
    let p = o.mean.unwrap_or(data_mean);
    if p < 0.0 || (proportion && p > 1.0) {
        return Err(ControlError::Bad("the historical mean must be 0 or more, and a proportion at most 1"));
    }
    let variance = if proportion { p * (1.0 - p) } else { p };
    let n: Vec<f64> = if plain { vec![1.0; m] } else { sizes.to_vec() };
    let per_item = !matches!(chart, ChartType::Np | ChartType::C);
    let points: Vec<f64> = counts.iter().zip(&n).map(|(x, n)| if per_item { x / n } else { *x }).collect();
    let center: Vec<f64> = n.iter().map(|n| if chart == ChartType::Np { n * p } else { p }).collect();
    let mut sd: Vec<f64> = n
        .iter()
        .map(|&n| match chart {
            ChartType::Np => (n * variance).sqrt(),
            ChartType::C => variance.sqrt(),
            _ => (variance / n).sqrt(),
        })
        .collect();
    let mut sigma_z = None;
    if matches!(chart, ChartType::LaneyP | ChartType::LaneyU) {
        if m < 2 {
            return Err(ControlError::Bad("a Laney chart needs 2 subgroups or more"));
        }
        if variance <= 0.0 {
            return Err(ControlError::Bad("a Laney chart needs a mean that is not 0 or 1 (there is no variation)"));
        }
        let z: Vec<f64> = points.iter().zip(&sd).map(|(x, s)| (x - p) / s).collect();
        let s = z.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() / (m - 1) as f64 / 1.128;
        sigma_z = Some(s);
        sd.iter_mut().for_each(|v| *v *= s);
    }
    let ceiling: Vec<f64> = match chart {
        ChartType::P | ChartType::LaneyP => vec![1.0; m],
        ChartType::Np => n.clone(),
        _ => Vec::new(),
    };
    let names = match chart {
        ChartType::P => ("P", "Proportion", "P"),
        ChartType::LaneyP => ("Laney P'", "Proportion", "P"),
        ChartType::Np => ("NP", "Sample Count", "NP"),
        ChartType::U => ("U", "Sample Count Per Unit", "U"),
        ChartType::LaneyU => ("Laney U'", "Sample Count Per Unit", "U"),
        _ => ("C", "Sample Count", "C"),
    };
    let level = largest(&points).max(largest(&center));
    let panel = panel(names, points, center, &sd, level, Some(0.0), &ceiling, &o.tests, 4);
    Ok(Chart {
        panels: vec![panel],
        points: m,
        sigma_within: None,
        sigma_overall: None,
        sigma_z,
        mean: p,
        unequal: !plain && n.iter().any(|v| *v != n[0]),
    })
}

/// The test's line in the table of failed points, in Origin's words.
pub fn test_text(test: usize, k: f64, chart: ChartType) -> String {
    if chart == ChartType::Cusum {
        return "Point(s) beyond control limits".into();
    }
    let n = k as u64;
    let s = |v: f64| if v == 1.0 { "Standard Deviation" } else { "Standard Deviations" };
    match test {
        1 => {
            let points = "1 Point More Than";
            format!("TEST 1: {points} {k} {} From Center Line", s(k))
        }
        2 => format!("TEST 2: {n} Points in a Row on Same Side of Center Line"),
        3 => format!("TEST 3: {n} Points in a Row, All Increasing or All Decreasing"),
        4 => format!("TEST 4: {n} Points in a Row, Alternating Up and Down"),
        5 => {
            format!("TEST 5: {n} Out of {} Points More Than 2 Standard Deviations From Center Line (Same Side)", n + 1)
        }
        6 => format!("TEST 6: {n} Out of {} Points More Than 1 Standard Deviation From Center Line (Same Side)", n + 1),
        7 => format!("TEST 7: {n} Points In a Row Within 1 Standard Deviation of Center Line (Either Side)"),
        _ => format!("TEST 8: {n} Points In a Row More Than 1 Standard Deviation From Center Line (Either Side)"),
    }
}

/// Points counted from 0 as Origin lists them: from 1, with runs of 3 or more as "16-20".
pub fn point_list(points: &[usize]) -> String {
    let mut parts = Vec::new();
    let mut i = 0;
    while i < points.len() {
        let mut j = i;
        while j + 1 < points.len() && points[j + 1] == points[j] + 1 {
            j += 1;
        }
        if j >= i + 2 {
            parts.push(format!("{}-{}", points[i] + 1, points[j] + 1));
        } else {
            parts.extend(points[i..=j].iter().map(|p| (p + 1).to_string()));
        }
        i = j + 1;
    }
    parts.join(", ")
}

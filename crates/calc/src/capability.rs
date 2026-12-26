//! Process capability with normal and nonnormal models, by the definitions OriginLab publishes for its Statistical
//! Process Control app ("Algorithm for Capability Analysis", "Algorithm for Data Transformation"; T775). They are
//! documented, not measured in Origin 2016, which has no such window; `docs/spec/statistics.md` section 36 says what the
//! numbers printed in OriginLab's tutorials confirm.
//!
//! - **Normal**: the within deviation is the pooled one of the subgroups or the mean moving range of single values (other
//!   methods: [`WithinSigma`]), the overall one the sample standard deviation. With the tolerance `K` (6): `Cp = (USL -
//!   LSL) / K s`, `CPL = (mean - LSL) / (K/2) s`, `CPU = (USL - mean) / (K/2) s`, `Cpk = min(CPL, CPU)`, and `Pp`, `PPL`,
//!   `PPU`, `Ppk` the same with the overall deviation. `CCpk` is `Cpk` about the target. `Z.LSL = (mean - LSL) / s`,
//!   `Z.USL = (USL - mean) / s`, and `Z.Bench` is the normal point of the whole share outside.
//! - **Lognormal or Weibull** (maximum likelihood): `PPL` and `PPU` are a third of the normal points of the shares below
//!   the limits, or come from the percentiles (ISO 22514; [`NonnormalMethod`]). The within indices are not defined (NaN).
//! - **Box-Cox** (T419): the values (all above 0) and the limits are transformed by `x^lambda` (`ln x` for `lambda = 0`),
//!   `lambda` given or estimated ([`boxcox_lambda`]); then the normal indices on that scale. A limit at or below 0 that
//!   has no transform is left out. CPL, PPL and Z.LSL belong to the lower limit of the original scale, also for a
//!   `lambda` below 0, which turns the scale round.
//! - **Johnson** (T461): for each `z` of 0.25, 0.26, ..., 1.25 the sample quantiles at the normal probabilities of
//!   `-3z, -z, z, 3z` (Hyndman-Fan type 5) give `m = x(3z) - x(z)`, `n = x(-z) - x(-3z)`, `p = x(z) - x(-z)`, and
//!   Slifker and Shapiro's percentile fit picks the family by `mn/p^2`: above 1 the unbounded SU, `gamma + eta
//!   asinh((x - epsilon)/lambda)`, below 1 the bounded SB, `gamma + eta ln((x - epsilon)/(epsilon + lambda - x))`, within
//!   1e-3 of 1 the lognormal SL, `gamma + eta ln(x - epsilon)`. Of the fits that transform every value, the one whose
//!   transformed values have the largest Anderson-Darling normality p-value is kept; values and limits are transformed
//!   (a limit outside the family's range is left out) and the normal indices are those of the transformed values.
//! - **Cpm** (T419) with a target `T`: `min(T - LSL, USL - T) / (K/2) sqrt(sum (x - T)^2 / n)`, with one limit that
//!   limit's side alone; for a target in the middle this is `(USL - LSL) / K sqrt(...)`. Not defined for the lognormal
//!   and Weibull models.
//! - **Intervals** (T425, T522, T775): `Cp`, `Pp` and `Cpm` by the chi-square distribution of the deviation, `Cpk` and `Ppk`
//!   by a normal approximation, `Z.Bench` and the parts per million by the delta method or the noncentral t distribution
//!   (see `bench`).
//!
//! Either specification limit may be missing; the indices that need it are then NaN. Checked against numpy and scipy in
//! `crates/calc/tests/it/capability_definitions_reference.rs` (made by `tools/capability-definitions-ref.py`) and others
//! there.

use crate::distfit::{Family, estimate, quantile};
use crate::util::spread;
use statrs::distribution::{ContinuousCDF, Normal};

mod bench;
mod sigma;

pub use bench::Bench;
use bench::Level;
pub(crate) use sigma::range;
pub use sigma::{MAX_RANGE, between_sd, c4, c4_successive, range_constants, subgroup_sd, successive_sd};

/// The distribution the data are taken to follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CapModel {
    #[default]
    Normal,
    Lognormal,
    Weibull,
    /// Normal after a Box-Cox transformation (T419).
    BoxCox,
    /// Normal after a Johnson transformation (T461).
    Johnson,
}

/// A family of Johnson's system (T461).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JohnsonFamily {
    /// SB, bounded on `(epsilon, epsilon + lambda)`.
    Bounded,
    /// SL, bounded below by `epsilon`.
    Lognormal,
    /// SU, unbounded.
    Unbounded,
}

impl JohnsonFamily {
    pub fn name(self) -> &'static str {
        match self {
            JohnsonFamily::Bounded => "SB",
            JohnsonFamily::Lognormal => "SL",
            JohnsonFamily::Unbounded => "SU",
        }
    }
}

/// A Johnson transformation chosen by [`johnson_fit`] (T461).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct JohnsonFit {
    pub family: JohnsonFamily,
    pub gamma: f64,
    pub eta: f64,
    pub epsilon: f64,
    /// 1 for SL, which has none.
    pub lambda: f64,
    /// The `z` of the percentile fit.
    pub z: f64,
    /// The Anderson-Darling p-value of the transformed values.
    pub ad_p: f64,
}

impl JohnsonFit {
    /// The transformed value, NaN outside the family's range.
    pub fn transform(&self, x: f64) -> f64 {
        let (g, e, eps, l) = (self.gamma, self.eta, self.epsilon, self.lambda);
        match self.family {
            JohnsonFamily::Unbounded => g + e * ((x - eps) / l).asinh(),
            JohnsonFamily::Bounded if x > eps && x < eps + l => g + e * ((x - eps) / (eps + l - x)).ln(),
            JohnsonFamily::Lognormal if x > eps => g + e * (x - eps).ln(),
            _ => f64::NAN,
        }
    }
}

/// The Hyndman-Fan type 5 quantile of sorted values: position `n p + 0.5`, clamped to the ends.
fn quantile5(sorted: &[f64], p: f64) -> f64 {
    let n = sorted.len();
    let h = n as f64 * p + 0.5;
    if h <= 1.0 {
        return sorted[0];
    }
    if h >= n as f64 {
        return sorted[n - 1];
    }
    let lo = h.floor();
    let i = lo as usize - 1;
    sorted[i] + (h - lo) * (sorted[i + 1] - sorted[i])
}

/// Slifker and Shapiro's percentile fit at `z` (without the p-value), `None` when the quantiles do not allow one.
fn johnson_at(sorted: &[f64], z: f64) -> Option<JohnsonFit> {
    let q = |k: f64| quantile5(sorted, normal().cdf(k * z));
    let (x3m, x1m, x1, x3) = (q(-3.0), q(-1.0), q(1.0), q(3.0));
    let (m, n, p) = (x3 - x1, x1m - x3m, x1 - x1m);
    if !(m > 0.0 && n > 0.0 && p > 0.0) {
        return None;
    }
    let qr = m * n / (p * p);
    let mid = (x1 + x1m) / 2.0;
    let fit = if (qr - 1.0).abs() <= 1e-3 {
        let mp = m / p;
        let eta = 2.0 * z / mp.ln();
        let gamma = eta * ((mp - 1.0) / (p * mp.sqrt())).ln();
        let epsilon = mid - p / 2.0 * (mp + 1.0) / (mp - 1.0);
        JohnsonFit { family: JohnsonFamily::Lognormal, gamma, eta, epsilon, lambda: 1.0, z, ad_p: f64::NAN }
    } else if qr > 1.0 {
        let (mp, np) = (m / p, n / p);
        let eta = 2.0 * z / ((mp + np) / 2.0).acosh();
        let gamma = eta * ((np - mp) / (2.0 * (mp * np - 1.0).sqrt())).asinh();
        let lambda = 2.0 * p * (mp * np - 1.0).sqrt() / ((mp + np - 2.0) * (mp + np + 2.0).sqrt());
        let epsilon = mid + p * (np - mp) / (2.0 * (mp + np - 2.0));
        JohnsonFit { family: JohnsonFamily::Unbounded, gamma, eta, epsilon, lambda, z, ad_p: f64::NAN }
    } else {
        let (pm, pn) = (p / m, p / n);
        let both = (1.0 + pm) * (1.0 + pn);
        let eta = z / (0.5 * both.sqrt()).acosh();
        let gamma = eta * ((pn - pm) * (both - 4.0).sqrt() / (2.0 * (pm * pn - 1.0))).asinh();
        let lambda = p * ((both - 2.0).powi(2) - 4.0).sqrt() / (pm * pn - 1.0);
        let epsilon = mid - lambda / 2.0 + p * (pn - pm) / (2.0 * (pm * pn - 1.0));
        JohnsonFit { family: JohnsonFamily::Bounded, gamma, eta, epsilon, lambda, z, ad_p: f64::NAN }
    };
    [fit.gamma, fit.eta, fit.epsilon, fit.lambda].iter().all(|v| v.is_finite()).then_some(fit)
}

/// The Johnson transformation of `values` (T461): of the percentile fits at `z = 0.25, 0.26, ..., 1.25` that transform
/// every value, the one whose transformed values are most normal by the Anderson-Darling p-value. `None` with fewer
/// than 8 values or no usable fit.
pub fn johnson_fit(values: &[f64]) -> Option<JohnsonFit> {
    let mut sorted: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    sorted.sort_by(f64::total_cmp);
    if sorted.len() < 8 {
        return None;
    }
    let mut best: Option<JohnsonFit> = None;
    for i in 0..=100 {
        let z = 0.25 + f64::from(i) * 0.01;
        let Some(mut fit) = johnson_at(&sorted, z) else { continue };
        let y: Vec<f64> = sorted.iter().map(|v| fit.transform(*v)).collect();
        if y.iter().any(|v| !v.is_finite()) {
            continue;
        }
        let Some(ad) = crate::normality::anderson_darling(&y) else { continue };
        fit.ad_p = ad.p;
        if best.is_none_or(|b| fit.ad_p > b.ad_p) {
            best = Some(fit);
        }
    }
    best
}

/// How the within standard deviation is estimated (T523, T775).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WithinSigma {
    /// The pooled deviation for subgroups, the mean moving range for single values: what the numbers printed in
    /// OriginLab's tutorials were made with.
    #[default]
    Auto,
    /// Subgroups: the mean range over d2, weighted for unequal sizes. Single values: the mean moving range over d2.
    Ranges,
    /// The pooled standard deviation of the subgroups, over c4 unless that is off.
    Pooled,
    /// The mean standard deviation of the subgroups over c4, weighted for unequal sizes (T596); without c4 their plain
    /// mean.
    Sbar,
    /// Single values: the median moving range over d4.
    MedianRange,
    /// Single values: the root of half the mean squared successive difference, over c4' unless that is off.
    Mssd,
}

impl WithinSigma {
    /// The method that [`WithinSigma::Auto`] stands for.
    pub fn resolve(self, single_values: bool) -> WithinSigma {
        match self {
            WithinSigma::Auto if single_values => WithinSigma::Ranges,
            WithinSigma::Auto => WithinSigma::Pooled,
            other => other,
        }
    }
}

/// How the deviation of the subgroup means is estimated for a between/within analysis (T775).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BetweenSigma {
    /// The mean moving range of the means over d2.
    #[default]
    Ranges,
    /// Their median moving range over d4.
    MedianRange,
    /// The root of half their mean squared successive difference.
    Mssd,
}

/// How the indices of a fitted lognormal or Weibull distribution are computed (T775).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NonnormalMethod {
    /// From the normal points of the shares below the limits.
    #[default]
    ZScore,
    /// From the 0.135, 50 and 99.865 percentiles (ISO 22514).
    Iso,
}

/// Choices beyond the model (T419).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapOptions {
    /// Box-Cox: this lambda instead of the estimated one.
    pub lambda: Option<f64>,
    /// Box-Cox: the estimated lambda is rounded to the nearest multiple of 0.5 (T775).
    pub round_lambda: bool,
    /// The target for Cpm, CCpk and the test of the mean.
    pub target: Option<f64>,
    /// The confidence level of the intervals (T425), 0.95 by default.
    pub confidence: f64,
    /// The within standard deviation (T523).
    pub within: WithinSigma,
    /// The number of neighbours in a moving range, 2 to 25 (T775).
    pub moving_range: usize,
    /// The between/within analysis: Cp, Cpk and what belongs to them use the deviation between and within the subgroups
    /// instead of the within one (T775).
    pub between: Option<BetweenSigma>,
    /// The pooled, S bar and MSSD within deviations are divided by their unbiasing constants (T775).
    pub unbias_within: bool,
    /// The overall deviation is divided by c4 (T775).
    pub unbias_overall: bool,
    /// The multiplier of the sigma tolerance: `Cp = (USL - LSL) / (tolerance * s)` (T775).
    pub tolerance: f64,
    /// A known mean and within deviation in place of the estimates (T775; the normal model only).
    pub mean: Option<f64>,
    pub sigma: Option<f64>,
    /// The method of the lognormal and Weibull models (T775).
    pub nonnormal: NonnormalMethod,
    /// One-sided bounds only (T525): the lower ends of the indices and Z values, and the upper ends of the parts per
    /// million, each at the confidence level; the other ends are NaN. Needs a level above 0.5.
    pub one_sided: bool,
}

impl Default for CapOptions {
    fn default() -> Self {
        CapOptions {
            lambda: None,
            round_lambda: true,
            target: None,
            confidence: 0.95,
            within: WithinSigma::Auto,
            moving_range: 2,
            between: None,
            unbias_within: true,
            unbias_overall: false,
            tolerance: 6.0,
            mean: None,
            sigma: None,
            nonnormal: NonnormalMethod::ZScore,
            one_sided: false,
        }
    }
}

impl CapModel {
    pub fn name(self) -> &'static str {
        match self {
            CapModel::Normal => "normal",
            CapModel::Lognormal => "lognormal",
            CapModel::Weibull => "Weibull",
            CapModel::BoxCox => "Box-Cox",
            CapModel::Johnson => "Johnson",
        }
    }
}

/// Parts per million below the lower and above the upper limit, and their sum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ppm {
    pub below: f64,
    pub above: f64,
    pub total: f64,
}

impl Ppm {
    fn of(below: f64, above: f64) -> Ppm {
        let (b, a) = (below * 1e6, above * 1e6);
        Ppm { below: b, above: a, total: b + a }
    }
}

/// The capability of a column.
#[derive(Debug, Clone, PartialEq)]
pub struct Capability {
    pub n: usize,
    pub mean: f64,
    pub sd_overall: f64,
    /// NaN for a nonnormal model.
    pub sd_within: f64,
    /// The deviation between the subgroups (T775; NaN without a between/within analysis).
    pub sd_between: f64,
    /// The deviation behind Cp and Cpk: the within one, or the between/within one.
    pub sd_potential: f64,
    /// The fitted parameters: `[mean, sd]`, `[log mean, log sd]` or `[shape, scale]`. Box-Cox adds lambda, the geometric
    /// mean of the values and the mean and sd of the transformed values over it; Johnson its transformation.
    pub params: Vec<f64>,
    pub cp: f64,
    pub cpl: f64,
    pub cpu: f64,
    pub cpk: f64,
    /// Cpk about the target, or the middle of the limits without one, or the mean with one limit (T775).
    pub ccpk: f64,
    pub pp: f64,
    pub ppl: f64,
    pub ppu: f64,
    pub ppk: f64,
    pub observed: Ppm,
    pub expected_overall: Ppm,
    /// NaN for a nonnormal model.
    pub expected_within: Ppm,
    /// Cpm with the target (NaN without a target, or for the lognormal and Weibull models).
    pub cpm: f64,
    /// The p-value of the t test of the mean against the target (T775; NaN where Cpm is).
    pub p_target: f64,
    /// The Box-Cox lambda (NaN for the other models).
    pub lambda: f64,
    /// The Johnson transformation (T461; `None` for the other models).
    pub johnson: Option<JohnsonFit>,
    /// The confidence interval of Pp (T425; NaN where Pp is, and for the lognormal and Weibull models).
    pub pp_ci: (f64, f64),
    /// The confidence interval of Ppk (T425).
    pub ppk_ci: (f64, f64),
    /// The degrees of freedom of [`Capability::sd_potential`] (T522, T775; NaN for the lognormal and Weibull models and
    /// for a given deviation).
    pub within_df: f64,
    /// The confidence interval of Cp (T522; chi-square with [`Capability::within_df`] degrees of freedom).
    pub cp_ci: (f64, f64),
    /// The confidence interval of Cpk (T522; Bissell's with the within degrees of freedom).
    pub cpk_ci: (f64, f64),
    /// The confidence interval of Cpm (T522; Boyles's chi-square, NaN without Cpm).
    pub cpm_ci: (f64, f64),
    /// The benchmark Z values and the limits of the parts per million, with the deviation of Cp and with the overall one
    /// (T775).
    pub bench_within: Bench,
    pub bench_overall: Bench,
    /// The method of the within deviation; `None` when it was given or for the lognormal and Weibull models.
    pub within: Option<WithinSigma>,
    /// Single values: there was no subgroup of 2 or more.
    pub single: bool,
}

/// Why the capability could not be computed.
#[derive(Debug, Clone, PartialEq)]
pub enum CapabilityError {
    NoLimits,
    LimitsReversed,
    TooFewValues,
    BadSubgroup,
    /// A subgroup too large for the constants of its range (T775).
    GroupTooLarge(usize),
    BadMovingRange(usize),
    NoSpread,
    /// The within deviation is 0 although the values vary (T775).
    NoWithinSpread,
    NoFit(String),
    /// Box-Cox needs every value above 0.
    NotPositive,
    /// A given Box-Cox lambda that is not a finite number.
    BadLambda,
    /// A confidence level outside (0, 1), or not above 0.5 for one-sided bounds.
    BadConfidence,
    /// No Johnson transformation fits the values (T461).
    NoJohnson,
    /// The pooled within deviation needs subgroups of 2 or more (T523).
    PooledNeedsSubgroups,
    /// The median moving range and the MSSD are for single values (T775).
    NeedsSingleValues,
    BetweenNeedsSubgroups,
    BadTolerance,
    BadHistorical,
    HistoricalModel,
    /// The subgroup sizes do not add up to the values (T587).
    GroupsMismatch,
}

impl std::fmt::Display for CapabilityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CapabilityError::NoLimits => f.write_str("give a lower or an upper specification limit"),
            CapabilityError::LimitsReversed => f.write_str("the lower specification limit must be below the upper"),
            CapabilityError::TooFewValues => {
                f.write_str("there are too few values (at least 2, and as many as a moving range spans)")
            }
            CapabilityError::BadSubgroup => f.write_str("the subgroup size must be 1 or more"),
            CapabilityError::GroupTooLarge(n) => {
                write!(f, "the mean range takes subgroups of up to {MAX_RANGE} values (one has {n})")
            }
            CapabilityError::BadMovingRange(n) => {
                write!(f, "a moving range spans 2 to {MAX_RANGE} values (got {n})")
            }
            CapabilityError::NoWithinSpread => f.write_str("the within deviation is 0: choose another method for it"),
            CapabilityError::NeedsSingleValues => {
                f.write_str("the median moving range and the MSSD are for single values, without subgroups")
            }
            CapabilityError::BetweenNeedsSubgroups => {
                f.write_str("the between/within analysis needs 2 or more subgroups of 2 or more values")
            }
            CapabilityError::BadTolerance => f.write_str("the tolerance must be a number of sigmas above 0"),
            CapabilityError::BadHistorical => {
                f.write_str("the historical mean must be a number and the historical deviation one above 0")
            }
            CapabilityError::HistoricalModel => {
                f.write_str("a historical mean or deviation goes with the normal model")
            }
            CapabilityError::NoSpread => f.write_str("the values do not vary"),
            CapabilityError::NoFit(e) => write!(f, "the distribution could not be fitted: {e}"),
            CapabilityError::NotPositive => f.write_str("the Box-Cox transformation needs every value above 0"),
            CapabilityError::BadLambda => f.write_str("the Box-Cox lambda must be a number"),
            CapabilityError::BadConfidence => {
                f.write_str("the confidence level must lie between 0 and 1 (above 0.5 for one-sided bounds)")
            }
            CapabilityError::NoJohnson => {
                f.write_str("no Johnson transformation fits these values (at least 8 distinct values are needed)")
            }
            CapabilityError::PooledNeedsSubgroups => {
                f.write_str("the pooled and S bar within deviations need subgroups of 2 or more values")
            }
            CapabilityError::GroupsMismatch => f.write_str("the subgroup sizes do not match the values"),
        }
    }
}

impl std::error::Error for CapabilityError {}

/// The fitted density at `x`, analytic for every model (T760; for drawing the fitted curve). `params` are those of
/// [`Capability::params`]. Infinite at `x = 0` where the density has a pole there (a Weibull shape or a Box-Cox lambda
/// between 0 and 1).
pub fn fitted_density(model: CapModel, params: &[f64], x: f64) -> f64 {
    // The normal density of a value `z` deviations `s` from the mean, times the derivative of the transformation. The
    // logarithms are added: far out one factor can be 0 and the other infinite.
    let carried = |z: f64, s: f64, ln_slope: f64| {
        (ln_slope - 0.5 * z * z - s.ln() - 0.5 * (2.0 * std::f64::consts::PI).ln()).exp()
    };
    match model {
        CapModel::Normal => carried((x - params[0]) / params[1], params[1], 0.0),
        CapModel::Lognormal | CapModel::Weibull | CapModel::BoxCox if x < 0.0 => 0.0,
        CapModel::Lognormal if x == 0.0 => 0.0,
        CapModel::Lognormal => carried((x.ln() - params[0]) / params[1], params[1], -x.ln()),
        CapModel::Weibull if x == 0.0 => at_zero(params[0], 1.0 / params[1]),
        CapModel::Weibull => {
            let l = params[0] * ln_ratio(x, params[1]);
            (params[0].ln() - x.ln() + l - l.exp()).exp()
        }
        // On the scale of the values over their geometric mean: (x^lambda - 1) / lambda has no digits left for a large
        // or small x.
        CapModel::BoxCox => {
            let (lambda, centre, mean, sd) = (params[2], params[3], params[4], params[5]);
            let l = ln_ratio(x, centre);
            let z = (boxcox_of_log(l, lambda) - mean) / sd;
            if x == 0.0 {
                return at_zero(lambda, carried(z, sd, -centre.ln()));
            }
            carried(z, sd, (lambda - 1.0) * l - centre.ln())
        }
        // params: transformed mean and sd, then family (0 SB, 1 SL, 2 SU), gamma, eta, epsilon, lambda.
        CapModel::Johnson => {
            let (eta, l) = (params[4], params[6]);
            let family = match params[2] as u8 {
                0 => JohnsonFamily::Bounded,
                1 => JohnsonFamily::Lognormal,
                _ => JohnsonFamily::Unbounded,
            };
            let fit = JohnsonFit {
                family,
                gamma: params[3],
                eta,
                epsilon: params[5],
                lambda: l,
                z: f64::NAN,
                ad_p: f64::NAN,
            };
            let y = fit.transform(x);
            if !y.is_finite() {
                return 0.0;
            }
            let d = x - params[5];
            let ln_slope = match family {
                JohnsonFamily::Bounded => l.ln() - d.ln() - (params[5] + l - x).ln(),
                JohnsonFamily::Lognormal => -d.ln(),
                JohnsonFamily::Unbounded => -d.hypot(l).ln(),
            };
            carried((y - params[0]) / params[1], params[1], eta.ln() + ln_slope)
        }
    }
}

/// The density at 0 that goes as `x^(power - 1)` there: 0, `at_one` for a power of 1, or infinite.
fn at_zero(power: f64, at_one: f64) -> f64 {
    if power == 1.0 {
        at_one
    } else if power > 0.0 && power < 1.0 {
        f64::INFINITY
    } else {
        0.0
    }
}

/// `ln(x / centre)`, to full precision for an `x` near `centre` too.
fn ln_ratio(x: f64, centre: f64) -> f64 {
    if x >= 0.5 * centre && x <= 2.0 * centre { ((x - centre) / centre).ln_1p() } else { x.ln() - centre.ln() }
}

/// The Box-Cox transform of `x` (above 0): `(x^lambda - 1) / lambda`, or `ln x` for `lambda = 0`.
pub fn boxcox(x: f64, lambda: f64) -> f64 {
    boxcox_of_log(x.ln(), lambda)
}

/// [`boxcox`] of the value whose logarithm is `l`.
fn boxcox_of_log(l: f64, lambda: f64) -> f64 {
    if lambda == 0.0 { l } else { (lambda * l).exp_m1() / lambda }
}

/// The mean logarithm of values above 0. The transform of the values over their geometric mean differs from that of the
/// values by a factor and a shift only, and keeps the digits that `(x^lambda - 1) / lambda` loses for values far from 1.
fn mean_log(x: &[f64]) -> f64 {
    crate::util::mean(&x.iter().map(|v| v.ln()).collect::<Vec<_>>())
}

/// The Box-Cox lambda of values above 0 by OriginLab's published "Algorithm for Data Transformation": the one in [-5, 5]
/// that leaves the least deviation of the values `(x^lambda - 1) / (lambda G^(lambda - 1))` with the geometric mean `G`,
/// found by golden section search over that whole range. The deviation is the pooled one of the subgroups, or for single
/// values the mean moving range of two.
pub fn boxcox_lambda(x: &[f64], sizes: Option<&[usize]>) -> f64 {
    let centre = mean_log(x).exp();
    let logs: Vec<f64> = x.iter().map(|v| ln_ratio(*v, centre)).collect();
    let deviation = |lambda: f64| {
        let y: Vec<f64> = logs.iter().map(|l| boxcox_of_log(*l, lambda)).collect();
        match sizes {
            Some(sizes) => sigma::groups(&y, sizes).map(spread).sum::<f64>(),
            None => y.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>(),
        }
    };
    let (mut a, mut b) = (-5.0, 5.0);
    let g = (5f64.sqrt() - 1.0) / 2.0;
    let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
    let (mut fc, mut fd) = (deviation(c), deviation(d));
    while b - a > 1e-9 {
        if fc > fd {
            a = c;
            (c, fc) = (d, fd);
            d = a + g * (b - a);
            fd = deviation(d);
        } else {
            b = d;
            (d, fd) = (c, fc);
            c = b - g * (b - a);
            fc = deviation(c);
        }
    }
    (a + b) / 2.0
}

/// The tail beyond three sigma, 0.00135.
fn alpha() -> f64 {
    normal().sf(3.0)
}

fn normal() -> Normal {
    Normal::new(0.0, 1.0).expect("the standard normal")
}

/// The interval `index * sqrt(chi2(p, nu) / nu)`, or its lower end alone.
fn chi_interval(index: f64, nu: f64, level: Level) -> (f64, f64) {
    if !index.is_finite() || !nu.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let at = |p: f64| index * (crate::tails::chi2_point(nu, p).0 / nu).sqrt();
    let (a, b) = (at(level.tail()), at(1.0 - level.tail()));
    // An index below 0 (a target outside the limits) turns the ends round.
    (a.min(b), if level.one_sided { f64::NAN } else { a.max(b) })
}

/// Bissell's interval `index -+ z sqrt(1 / (n h^2) + index^2 / 2 nu)` with `h` half the tolerance, or its lower end alone.
fn normal_interval(index: f64, n: f64, half_tolerance: f64, nu: f64, level: Level) -> (f64, f64) {
    if !index.is_finite() || !nu.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let half = level.z() * (1.0 / (n * half_tolerance.powi(2)) + index * index / (2.0 * nu)).sqrt();
    (index - half, if level.one_sided { f64::NAN } else { index + half })
}

/// The capability of the finite `values` (in row order) against the limits.
pub fn capability(
    values: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    subgroup: usize,
    model: CapModel,
) -> Result<Capability, CapabilityError> {
    capability_with(values, lsl, usl, subgroup, model, CapOptions::default())
}

/// Values and limits on one scale: the original one, or that of a transformation to normal values.
struct Scaled<'a> {
    x: &'a [f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    target: Option<f64>,
    /// The sizes of the subgroups; `None` for single values.
    sizes: Option<&'a [usize]>,
}

/// The normal indices of the values against the limits.
fn normal_capability(s: &Scaled<'_>, observed: Ppm, o: &CapOptions) -> Result<Capability, CapabilityError> {
    let x = s.x;
    let n = x.len() as f64;
    let sample_mean = crate::util::mean(x);
    let sample_sd = (spread(x) / (n - 1.0)).sqrt();
    if sample_sd <= 0.0 {
        return Err(CapabilityError::NoSpread);
    }
    let mean = o.mean.unwrap_or(sample_mean);
    let sd_overall = if o.unbias_overall { sample_sd / sigma::c4(n) } else { sample_sd };
    let how = o.within.resolve(s.sizes.is_none());
    let (sd_within, mut within_df) = match (o.sigma, s.sizes) {
        // A given deviation has no degrees of freedom, and so no intervals.
        (Some(given), _) => (given, f64::NAN),
        (None, Some(sizes)) => sigma::subgroup_sd(x, sizes, how, o.unbias_within)?,
        (None, None) => sigma::successive_sd(x, how, o.moving_range, o.unbias_within)?,
    };
    let (mut sd_between, mut potential) = (f64::NAN, sd_within);
    if let Some(between) = o.between {
        let sizes = s.sizes.ok_or(CapabilityError::BetweenNeedsSubgroups)?;
        let (sb, df) = sigma::between_sd(x, sizes, sd_within, between, o.moving_range, o.unbias_within)?;
        sd_between = sb;
        potential = sd_within.hypot(sb);
        within_df = if o.sigma.is_some() { f64::NAN } else { df };
    }
    if potential <= 0.0 {
        return Err(CapabilityError::NoWithinSpread);
    }
    let (lo, hi) = (s.lsl.unwrap_or(f64::NAN), s.usl.unwrap_or(f64::NAN));
    let (whole, half) = (o.tolerance, o.tolerance / 2.0);
    let level = Level { confidence: o.confidence, one_sided: o.one_sided };
    let side = |d: f64| ((mean - lo) / d, (hi - mean) / d);
    let indices = |d: f64| {
        let (zl, zu) = side(d);
        ((hi - lo) / (whole * d), zl / half, zu / half, min_of(zl, zu) / half)
    };
    let (cp, cpl, cpu, cpk) = indices(potential);
    let (pp, ppl, ppu, ppk) = indices(sd_overall);
    // The nearer limit from `m`, over half the tolerance and the deviation `d`.
    let nearest = |m: f64, d: f64| min_of(m - lo, hi - m) / (half * d);
    let centre = match (s.target, s.lsl.is_some() && s.usl.is_some()) {
        (Some(t), _) => t,
        (None, true) => lo + (hi - lo) / 2.0,
        (None, false) => sample_mean,
    };
    let (mut cpm, mut cpm_ci, mut p_target) = (f64::NAN, (f64::NAN, f64::NAN), f64::NAN);
    if let Some(t) = s.target {
        let off = sample_mean - t;
        // sum (x - T)^2 / n about the mean: the sum of squares there, and the distance of the mean.
        cpm = nearest(t, (spread(x) / n).sqrt().hypot(off));
        let a2 = (off / sd_overall).powi(2);
        cpm_ci = chi_interval(cpm, n * (1.0 + a2).powi(2) / (1.0 + 2.0 * a2), level);
        p_target = crate::hypothesis::ttest_one(x, t, crate::hypothesis::Tail::Two, 0.05).map_or(f64::NAN, |r| r.p);
    }
    let bench_of = |d: f64, nu: f64| {
        let (zl, zu) = side(d);
        bench::bench(zl, zu, n, nu, level)
    };
    let expected_of = |d: f64| {
        let (zl, zu) = side(d);
        bench::expected(zl, zu)
    };
    Ok(Capability {
        n: x.len(),
        mean,
        sd_overall,
        sd_within,
        sd_between,
        sd_potential: potential,
        params: vec![mean, sd_overall],
        cp,
        cpl,
        cpu,
        cpk,
        ccpk: nearest(centre, potential),
        pp,
        ppl,
        ppu,
        ppk,
        observed,
        expected_overall: expected_of(sd_overall),
        expected_within: expected_of(potential),
        cpm,
        p_target,
        lambda: f64::NAN,
        johnson: None,
        pp_ci: chi_interval(pp, n - 1.0, level),
        ppk_ci: normal_interval(ppk, n, half, n - 1.0, level),
        within_df,
        cp_ci: chi_interval(cp, within_df, level),
        cpk_ci: normal_interval(cpk, n, half, within_df, level),
        cpm_ci,
        bench_within: bench_of(potential, within_df),
        bench_overall: bench_of(sd_overall, n - 1.0),
        within: if o.sigma.is_some() { None } else { Some(how) },
        single: s.sizes.is_none(),
    })
}

/// The smaller of two indices, the other one when either is missing.
fn min_of(a: f64, b: f64) -> f64 {
    match (a.is_nan(), b.is_nan()) {
        (true, _) => b,
        (_, true) => a,
        _ => a.min(b),
    }
}

/// [`capability`] with options. The values are cut into subgroups of `subgroup` in row order (a short last one is kept);
/// 1 means single values.
pub fn capability_with(
    values: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    subgroup: usize,
    model: CapModel,
    options: CapOptions,
) -> Result<Capability, CapabilityError> {
    if subgroup == 0 {
        return Err(CapabilityError::BadSubgroup);
    }
    let n = values.iter().filter(|v| v.is_finite()).count();
    let mut sizes = vec![subgroup; n / subgroup];
    if !n.is_multiple_of(subgroup) {
        sizes.push(n % subgroup);
    }
    capability_grouped(values, lsl, usl, &sizes, model, options)
}

/// [`capability_with`] with subgroups of the given sizes (T587): `sizes` partitions the finite `values` in order (a
/// subgroup ID column's consecutive runs). Sizes of 1 only are single values.
pub fn capability_grouped(
    values: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    sizes: &[usize],
    model: CapModel,
    options: CapOptions,
) -> Result<Capability, CapabilityError> {
    check(model, &options)?;
    let lsl = lsl.filter(|v| v.is_finite());
    let usl = usl.filter(|v| v.is_finite());
    let target = options.target.filter(|t| t.is_finite());
    if lsl.is_none() && usl.is_none() {
        return Err(CapabilityError::NoLimits);
    }
    if let (Some(l), Some(u)) = (lsl, usl)
        && l >= u
    {
        return Err(CapabilityError::LimitsReversed);
    }
    let x: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let n = x.len();
    if sizes.iter().sum::<usize>() != n {
        return Err(CapabilityError::GroupsMismatch);
    }
    if n < 2 {
        return Err(CapabilityError::TooFewValues);
    }
    if spread(&x) <= 0.0 {
        return Err(CapabilityError::NoSpread);
    }
    let sizes = sizes.iter().any(|m| *m > 1).then_some(sizes);
    let observed = Ppm::of(
        lsl.map_or(0.0, |l| x.iter().filter(|v| **v < l).count() as f64 / n as f64),
        usl.map_or(0.0, |u| x.iter().filter(|v| **v > u).count() as f64 / n as f64),
    );
    match model {
        CapModel::Normal => normal_capability(&Scaled { x: &x, lsl, usl, target, sizes }, observed, &options),
        CapModel::BoxCox => {
            if x.iter().any(|v| *v <= 0.0) {
                return Err(CapabilityError::NotPositive);
            }
            let lambda = match options.lambda {
                Some(l) if l.is_finite() => l,
                Some(_) => return Err(CapabilityError::BadLambda),
                None => {
                    let l = boxcox_lambda(&x, sizes);
                    if options.round_lambda { (2.0 * l).round() / 2.0 + 0.0 } else { l }
                }
            };
            let centre = mean_log(&x).exp();
            let near = |v: f64| boxcox_of_log(ln_ratio(v, centre), lambda);
            let t = |v: f64| (v >= 0.0).then(|| near(v)).filter(|y| y.is_finite());
            let y: Vec<f64> = x.iter().map(|v| near(*v)).collect();
            let (l, u) = (lsl.and_then(t), usl.and_then(t));
            let scaled = Scaled { x: &y, lsl: l, usl: u, target: target.and_then(t), sizes };
            let mut c = normal_capability(&scaled, observed, &options)?;
            // The indices do not depend on a factor and a shift; the mean and the deviations do. They are those of
            // x^lambda = g^lambda (1 + lambda y), or of ln x = ln g + y. The curve is drawn with those of y.
            let near_params = [centre, c.mean, c.sd_overall];
            let power = (lambda * centre.ln()).exp();
            let factor = if lambda == 0.0 { 1.0 } else { power * lambda.abs() };
            c.mean = if lambda == 0.0 { centre.ln() + c.mean } else { power * (1.0 + lambda * c.mean) };
            for d in [&mut c.sd_overall, &mut c.sd_within, &mut c.sd_between, &mut c.sd_potential] {
                *d *= factor;
            }
            c.params = vec![c.mean, c.sd_overall, lambda];
            c.params.extend(near_params);
            c.lambda = lambda;
            Ok(c)
        }
        CapModel::Johnson => {
            let fit = johnson_fit(&x).ok_or(CapabilityError::NoJohnson)?;
            let t = |v: f64| Some(fit.transform(v)).filter(|y| y.is_finite());
            let y: Vec<f64> = x.iter().map(|v| fit.transform(*v)).collect();
            let (l, u) = (lsl.and_then(t), usl.and_then(t));
            let scaled = Scaled { x: &y, lsl: l, usl: u, target: target.and_then(t), sizes };
            let mut c = normal_capability(&scaled, observed, &options)?;
            let code = match fit.family {
                JohnsonFamily::Bounded => 0.0,
                JohnsonFamily::Lognormal => 1.0,
                JohnsonFamily::Unbounded => 2.0,
            };
            c.params.extend([code, fit.gamma, fit.eta, fit.epsilon, fit.lambda]);
            c.johnson = Some(fit);
            Ok(c)
        }
        CapModel::Lognormal | CapModel::Weibull => {
            nonnormal_capability(&x, lsl, usl, observed, model, options.nonnormal)
        }
    }
}

/// Refuses options that have no meaning.
fn check(model: CapModel, o: &CapOptions) -> Result<(), CapabilityError> {
    if !(o.confidence > if o.one_sided { 0.5 } else { 0.0 } && o.confidence < 1.0) {
        return Err(CapabilityError::BadConfidence);
    }
    if !(o.tolerance.is_finite() && o.tolerance > 0.0) {
        return Err(CapabilityError::BadTolerance);
    }
    if !(2..=sigma::MAX_RANGE).contains(&o.moving_range) {
        return Err(CapabilityError::BadMovingRange(o.moving_range));
    }
    if o.mean.is_some() || o.sigma.is_some() {
        if model != CapModel::Normal {
            return Err(CapabilityError::HistoricalModel);
        }
        if o.mean.is_some_and(|m| !m.is_finite()) || o.sigma.is_some_and(|s| !(s.is_finite() && s > 0.0)) {
            return Err(CapabilityError::BadHistorical);
        }
    }
    Ok(())
}

/// The logarithms of the shares of the fitted distribution below and above `v`.
fn ln_shares(model: CapModel, params: &[f64], v: f64) -> (f64, f64) {
    if v <= 0.0 {
        return (f64::NEG_INFINITY, 0.0);
    }
    if model == CapModel::Lognormal {
        let z = (v.ln() - params[0]) / params[1];
        return (bench::ln_sf(-z), bench::ln_sf(z));
    }
    let ln_h = params[0] * ln_ratio(v, params[1]);
    let h = ln_h.exp();
    // ln(1 - e^-h), which is ln h for a small h.
    let below = if h < 1e-8 { ln_h - h / 2.0 } else { (-(-h).exp_m1()).ln() };
    (below, -h)
}

/// The overall indices of a fitted lognormal or Weibull distribution.
fn nonnormal_capability(
    x: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    observed: Ppm,
    model: CapModel,
    method: NonnormalMethod,
) -> Result<Capability, CapabilityError> {
    let family = if model == CapModel::Lognormal { Family::Lognormal } else { Family::Weibull };
    let params = estimate(family, x).map_err(|e| CapabilityError::NoFit(e.to_string()))?;
    let lower = lsl.map_or((f64::NEG_INFINITY, 0.0), |v| ln_shares(model, &params, v));
    let upper = usl.map_or((0.0, f64::NEG_INFINITY), |v| ln_shares(model, &params, v));
    let (pp, ppl, ppu) = match method {
        NonnormalMethod::ZScore => {
            // The normal points of the shares. A limit that no value of the distribution can pass has none.
            let zl = Some(-bench::z_of(lower.1, lower.0)).filter(|z| lsl.is_some() && z.is_finite());
            let zu = Some(bench::z_of(upper.1, upper.0)).filter(|z| usl.is_some() && z.is_finite());
            let (zl, zu) = (zl.unwrap_or(f64::NAN), zu.unwrap_or(f64::NAN));
            ((zu + zl) / 6.0, zl / 3.0, zu / 3.0)
        }
        NonnormalMethod::Iso => {
            let (lo, hi) = (lsl.unwrap_or(f64::NAN), usl.unwrap_or(f64::NAN));
            let q = |p: f64| quantile(family, &params, p);
            let (x_lo, x_med, x_hi) = (q(alpha()), q(0.5), q(1.0 - alpha()));
            ((hi - lo) / (x_hi - x_lo), (x_med - lo) / (x_med - x_lo), (hi - x_med) / (x_hi - x_med))
        }
    };
    let (out, inside) = bench::outside(lower, upper);
    let z_bench = Some(bench::z_of(out, inside)).filter(|z| z.is_finite()).unwrap_or(f64::NAN);
    let none = (f64::NAN, f64::NAN);
    Ok(Capability {
        n: x.len(),
        mean: crate::util::mean(x),
        sd_overall: (spread(x) / (x.len() - 1) as f64).sqrt(),
        sd_within: f64::NAN,
        sd_between: f64::NAN,
        sd_potential: f64::NAN,
        params,
        cp: f64::NAN,
        cpl: f64::NAN,
        cpu: f64::NAN,
        cpk: f64::NAN,
        ccpk: f64::NAN,
        pp,
        ppl,
        ppu,
        ppk: min_of(ppl, ppu),
        observed,
        expected_overall: Ppm::of(lower.0.exp(), upper.1.exp()),
        expected_within: Ppm { below: f64::NAN, above: f64::NAN, total: f64::NAN },
        cpm: f64::NAN,
        p_target: f64::NAN,
        lambda: f64::NAN,
        johnson: None,
        pp_ci: none,
        ppk_ci: none,
        within_df: f64::NAN,
        cp_ci: none,
        cpk_ci: none,
        cpm_ci: none,
        bench_within: Bench::EMPTY,
        bench_overall: Bench { z_lsl: 3.0 * ppl, z_usl: 3.0 * ppu, z_bench, ..Bench::EMPTY },
        within: None,
        single: true,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn waves(n: usize) -> Vec<f64> {
        (0..n).map(|i| 10.0 + (i as f64 * 1.37).sin() + 0.1 * (i % 5) as f64).collect()
    }

    fn pooled_range(within: WithinSigma) -> CapOptions {
        CapOptions { within, ..Default::default() }
    }

    #[test]
    fn s_bar_is_the_mean_subgroup_deviation_over_c4() {
        let x = waves(24);
        let o = pooled_range(WithinSigma::Sbar);
        let c = capability_with(&x, Some(7.0), Some(13.0), 4, CapModel::Normal, o).unwrap();
        let sbar: f64 = x.chunks(4).map(|g| (spread(g) / 3.0).sqrt()).sum::<f64>() / 6.0;
        assert!((c.sd_within - sbar / c4(4.0)).abs() < 1e-12);
        assert!((c.within_df - 0.94 * 18.0).abs() < 1e-12);
        let plain = CapOptions { unbias_within: false, ..o };
        let c = capability_with(&x, Some(7.0), Some(13.0), 4, CapModel::Normal, plain).unwrap();
        assert!((c.sd_within - sbar).abs() < 1e-12);
        let one = capability_with(&x, Some(7.0), Some(13.0), 1, CapModel::Normal, o);
        assert_eq!(one.unwrap_err(), CapabilityError::PooledNeedsSubgroups);
    }

    #[test]
    fn a_short_last_subgroup_counts_and_large_ones_have_no_range() {
        let x = waves(26);
        let sizes = [4, 4, 4, 4, 4, 4, 2];
        for within in [WithinSigma::Ranges, WithinSigma::Pooled, WithinSigma::Sbar] {
            let o = pooled_range(within);
            let a = capability_with(&x, Some(7.0), Some(13.0), 4, CapModel::Normal, o).unwrap();
            let b = capability_grouped(&x, Some(7.0), Some(13.0), &sizes, CapModel::Normal, o).unwrap();
            assert_eq!(format!("{a:?}"), format!("{b:?}"));
        }
        let (wrong, o) = (&[4, 4], CapOptions::default());
        let wrong = capability_grouped(&x, Some(7.0), Some(13.0), wrong, CapModel::Normal, o);
        assert_eq!(wrong.unwrap_err(), CapabilityError::GroupsMismatch);
        let ranges = pooled_range(WithinSigma::Ranges);
        let large = capability_with(&x, Some(7.0), None, 26, CapModel::Normal, ranges);
        assert_eq!(large.unwrap_err(), CapabilityError::GroupTooLarge(26));
        assert!(capability_with(&x, Some(7.0), None, 26, CapModel::Normal, o).is_ok(), "pooled");
        // Subgroups of one value each are single values.
        let single = capability_grouped(&x, Some(7.0), None, &[1; 26], CapModel::Normal, o).unwrap();
        let same = capability(&x, Some(7.0), None, 1, CapModel::Normal).unwrap();
        assert_eq!(format!("{single:?}"), format!("{same:?}"));
        assert_eq!(single.within, Some(WithinSigma::Ranges));
    }

    #[test]
    fn normal_indices_from_moving_ranges_and_subgroups() {
        let x = [10.0, 12.0, 11.0, 13.0, 12.0, 14.0];
        let c = capability(&x, Some(5.0), Some(20.0), 1, CapModel::Normal).unwrap();
        // Moving ranges 2, 1, 2, 1, 2: mean 1.6, median 2, squares 14.
        assert!((c.sd_within - 1.6 / 1.128).abs() < 1e-12, "{}", c.sd_within);
        assert!((c.cp - 15.0 / (6.0 * c.sd_within)).abs() < 1e-12);
        assert!((c.cpk - (12.0 - 5.0) / (3.0 * c.sd_within)).abs() < 1e-12, "the lower side is nearer");
        assert_eq!((c.observed.total, c.within_df), (0.0, 5.0));
        assert!((c.bench_within.z_lsl - 3.0 * c.cpl).abs() < 1e-12);
        let at = |o| capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::Normal, o).unwrap();
        assert!((at(pooled_range(WithinSigma::MedianRange)).sd_within - 2.0 / 0.954).abs() < 1e-12);
        let raw = CapOptions { unbias_within: false, ..pooled_range(WithinSigma::Mssd) };
        assert!((at(raw).sd_within - 1.4f64.sqrt()).abs() < 1e-12);
        // Moving ranges of three: 2, 2, 2, 2.
        let three = CapOptions { moving_range: 3, ..Default::default() };
        assert!((at(three).sd_within - 2.0 / 1.693).abs() < 1e-12 && at(three).within_df == 4.0);
        // A tolerance of 3 sigmas doubles every index and leaves the Z values.
        let narrow = at(CapOptions { tolerance: 3.0, ..Default::default() });
        assert!((narrow.cpk - 2.0 * c.cpk).abs() < 1e-12 && (narrow.pp - 2.0 * c.pp).abs() < 1e-12);
        assert_eq!(narrow.bench_within.z_bench, c.bench_within.z_bench);
        // One limit.
        let c = capability(&x, None, Some(13.5), 3, CapModel::Normal).unwrap();
        assert!(c.cp.is_nan() && c.cpl.is_nan() && c.cpk == c.cpu && (c.ccpk - c.cpu).abs() < 1e-12);
        assert!((c.observed.above - 1e6 / 6.0).abs() < 1e-6);
        assert!((c.bench_within.z_bench - 3.0 * c.cpu).abs() < 1e-12);
    }

    #[test]
    fn a_given_mean_and_deviation_take_the_place_of_the_estimates() {
        let x = waves(20);
        let o = CapOptions { mean: Some(10.5), sigma: Some(0.5), ..Default::default() };
        let c = capability_with(&x, Some(8.0), Some(12.0), 1, CapModel::Normal, o).unwrap();
        assert_eq!((c.mean, c.sd_within, c.within), (10.5, 0.5, None));
        assert!((c.cpu - 1.0).abs() < 1e-12 && (c.cp - 4.0 / 3.0).abs() < 1e-12);
        assert!(c.cp_ci.0.is_nan() && c.bench_within.z_bench_ci.0.is_nan() && c.pp_ci.0.is_finite());
        for (o, e) in [
            (CapOptions { sigma: Some(0.0), ..Default::default() }, CapabilityError::BadHistorical),
            (CapOptions { tolerance: 0.0, ..Default::default() }, CapabilityError::BadTolerance),
            (CapOptions { moving_range: 26, ..Default::default() }, CapabilityError::BadMovingRange(26)),
        ] {
            assert_eq!(capability_with(&x, Some(8.0), None, 1, CapModel::Normal, o), Err(e));
        }
        let r = capability_with(&x, Some(8.0), None, 1, CapModel::Weibull, o);
        assert_eq!(r, Err(CapabilityError::HistoricalModel));
    }

    #[test]
    fn between_and_within_add_up() {
        let x = waves(24);
        let o = CapOptions { between: Some(BetweenSigma::Ranges), ..Default::default() };
        let c = capability_with(&x, Some(7.0), Some(13.0), 4, CapModel::Normal, o).unwrap();
        assert!((c.sd_potential - c.sd_within.hypot(c.sd_between)).abs() < 1e-12);
        assert!((c.cp - 1.0 / c.sd_potential).abs() < 1e-12);
        let one = capability_with(&x, Some(7.0), Some(13.0), 1, CapModel::Normal, o);
        assert_eq!(one.unwrap_err(), CapabilityError::BetweenNeedsSubgroups);
        // Equal subgroup means: nothing between them.
        let x = [1.0, 3.0, 0.0, 4.0, 1.5, 2.5];
        let c = capability_with(&x, Some(-5.0), Some(9.0), 2, CapModel::Normal, o).unwrap();
        assert_eq!((c.sd_between, c.sd_potential), (0.0, c.sd_within));
    }

    #[test]
    fn a_within_deviation_of_zero_is_refused() {
        // More than half the neighbours are equal.
        let x = [1.0, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0, 2.0];
        let o = pooled_range(WithinSigma::MedianRange);
        let r = capability_with(&x, Some(0.0), None, 1, CapModel::Normal, o);
        assert_eq!(r, Err(CapabilityError::NoWithinSpread));
    }

    #[test]
    fn box_cox_with_lambda_one_is_the_normal_capability_and_cpm_follows_the_target() {
        let x = [10.0, 12.0, 11.0, 13.0, 12.0, 14.0];
        let n = capability(&x, Some(5.0), Some(20.0), 1, CapModel::Normal).unwrap();
        let opts = CapOptions { lambda: Some(1.0), target: Some(12.0), ..Default::default() };
        let b = capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::BoxCox, opts).unwrap();
        for (u, v) in [
            (n.cp, b.cp),
            (n.cpk, b.cpk),
            (n.ppk, b.ppk),
            (n.expected_overall.total, b.expected_overall.total),
            (n.mean, b.mean),
            (n.sd_overall, b.sd_overall),
        ] {
            assert!((u - v).abs() < 1e-9, "{u} {v}");
        }
        assert!(b.lambda == 1.0 && b.params[2] == 1.0);
        // sum (x - 12)^2 = 10; the target is nearer to the lower limit.
        let root = (10f64 / 6.0).sqrt();
        let n2 = capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::Normal, opts).unwrap();
        assert!((n2.cpm - 7.0 / (3.0 * root)).abs() < 1e-12 && n.cpm.is_nan());
        assert!((b.cpm - n2.cpm).abs() < 1e-12, "{} {}", b.cpm, n2.cpm);
        assert!((n2.ccpk - 7.0 / (3.0 * n2.sd_within)).abs() < 1e-12);
        let upper = capability_with(&x, None, Some(20.0), 1, CapModel::Normal, opts).unwrap();
        assert!((upper.cpm - 8.0 / (3.0 * root)).abs() < 1e-12);
        // A target outside the limits: below 0, and the interval the right way round.
        let out = CapOptions { target: Some(3.0), ..opts };
        let c = capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::Normal, out).unwrap();
        assert!(c.cpm < 0.0 && c.cpm_ci.0 < c.cpm && c.cpm < c.cpm_ci.1);
        // lambda 0 is the log; a lower limit of 0 has no log and is left out.
        let opts = CapOptions { lambda: Some(0.0), target: None, ..Default::default() };
        let b = capability_with(&x, Some(0.0), Some(20.0), 1, CapModel::BoxCox, opts).unwrap();
        assert!(b.cpl.is_nan() && b.cpk == b.cpu && b.expected_overall.below == 0.0);
        assert!((b.mean - x.iter().map(|v| f64::ln(*v)).sum::<f64>() / 6.0).abs() < 1e-12);
        // Below 0 the scale runs the other way: the deviations stay above 0.
        let opts = CapOptions { lambda: Some(-1.0), ..opts };
        let b = capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::BoxCox, opts).unwrap();
        assert!(
            b.sd_overall > 0.0 && b.ppl > 0.0 && (b.mean - x.iter().map(|v| 1.0 / v).sum::<f64>() / 6.0).abs() < 1e-12
        );
        assert!((boxcox(2.0, 1e-300) - 2f64.ln()).abs() < 1e-15);
    }

    #[test]
    fn the_box_cox_lambda_leaves_the_least_deviation_and_is_rounded() {
        let x: Vec<f64> = uniforms(60, 9).iter().map(|u| (0.5 * normal().inverse_cdf(*u)).exp()).collect();
        let g = mean_log(&x).exp();
        let ranges = |l: f64| {
            let z: Vec<f64> = x.iter().map(|v| boxcox(v / g, l)).collect();
            z.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>()
        };
        let l = boxcox_lambda(&x, None);
        let best = ranges(l);
        assert!((-500..=500).all(|i| ranges(f64::from(i) * 0.01) >= best - 1e-12), "{l}");
        let at = |round_lambda| {
            let o = CapOptions { round_lambda, ..Default::default() };
            capability_with(&x, None, Some(5.0), 1, CapModel::BoxCox, o).unwrap().lambda
        };
        assert_eq!((at(false), at(true)), (l, (2.0 * l).round() / 2.0 + 0.0));
        // In subgroups the pooled deviation is what is made small.
        let sizes = [5; 12];
        let pooled =
            |l: f64| x.chunks(5).map(|c| spread(&c.iter().map(|v| boxcox(v / g, l)).collect::<Vec<_>>())).sum::<f64>();
        let l = boxcox_lambda(&x, Some(&sizes));
        assert!((-500..=500).all(|i| pooled(f64::from(i) * 0.01) >= pooled(l) - 1e-12), "{l}");
    }

    #[test]
    fn nonnormal_indices_by_both_methods() {
        let x: Vec<f64> = uniforms(80, 4).iter().map(|u| (0.3 * normal().inverse_cdf(*u)).exp()).collect();
        let at = |lsl, usl, model, nonnormal| {
            let o = CapOptions { nonnormal, ..Default::default() };
            capability_with(&x, lsl, usl, 1, model, o).unwrap()
        };
        // The normal points of a lognormal distribution are the logarithms in units of its deviation.
        let c = at(Some(0.4), Some(2.5), CapModel::Lognormal, NonnormalMethod::ZScore);
        let (m, s) = (c.params[0], c.params[1]);
        assert!(
            (c.ppu - (2.5f64.ln() - m) / (3.0 * s)).abs() < 1e-12
                && (c.ppl - (m - 0.4f64.ln()) / (3.0 * s)).abs() < 1e-12
        );
        assert!((c.pp - (c.ppl + c.ppu) / 2.0).abs() < 1e-12);
        let share = c.expected_overall.total / 1e6;
        assert!((c.bench_overall.z_bench - normal().inverse_cdf(1.0 - share)).abs() < 1e-6);
        for model in [CapModel::Lognormal, CapModel::Weibull] {
            // At the 99.865 percentile both methods give 1.
            let o = at(None, Some(3.0), model, NonnormalMethod::Iso);
            let family = if model == CapModel::Weibull { Family::Weibull } else { Family::Lognormal };
            let q = quantile(family, &o.params, 1.0 - alpha());
            for method in [NonnormalMethod::ZScore, NonnormalMethod::Iso] {
                assert!((at(None, Some(q), model, method).ppk - 1.0).abs() < 1e-9, "{model:?} {method:?}");
            }
            // No value lies below 0: such a limit has no normal point.
            let c = at(Some(0.0), Some(q), model, NonnormalMethod::ZScore);
            assert!(c.ppl.is_nan() && c.pp.is_nan() && c.ppk == c.ppu && c.expected_overall.below == 0.0);
        }
        // Far out the share is 0 but its normal point is not lost.
        let c = at(None, Some(1e30), CapModel::Lognormal, NonnormalMethod::ZScore);
        assert!((c.ppu - (1e30f64.ln() - m) / (3.0 * s)).abs() < 1e-9 && c.expected_overall.above == 0.0);
    }

    #[test]
    fn one_sided_bounds_give_one_end_of_each_interval() {
        let x = waves(40);
        let o = CapOptions { one_sided: true, target: Some(10.0), ..Default::default() };
        let two = CapOptions { confidence: 0.9, one_sided: false, ..o };
        for (lsl, usl) in [(Some(7.0), Some(13.0)), (None, Some(13.0)), (Some(7.0), None)] {
            let c = capability_with(&x, lsl, usl, 1, CapModel::Normal, o).unwrap();
            let t = capability_with(&x, lsl, usl, 1, CapModel::Normal, two).unwrap();
            // At 1 - a the lower end is that of the two-sided interval at 1 - 2 a.
            assert!((c.ppk_ci.0 - t.ppk_ci.0).abs() < 1e-12 && c.ppk_ci.1.is_nan());
            assert!((c.cpm_ci.0 - t.cpm_ci.0).abs() < 1e-12 && c.cpm_ci.1.is_nan());
            for (b, t) in [(c.bench_within, t.bench_within), (c.bench_overall, t.bench_overall)] {
                assert!(b.z_bench_ci.0 < b.z_bench && b.z_bench_ci.1.is_nan() && b.total_ci.0.is_nan());
                // The exact bound of a single limit lies near the approximate one, and goes with its parts per million.
                assert!((b.z_bench_ci.0 - t.z_bench_ci.0).abs() < 0.1, "{b:?} {t:?}");
                let above = 1e6 * normal().sf(b.z_bench_ci.0);
                assert!((b.total_ci.1 / above - 1.0).abs() < 1e-9);
            }
        }
    }

    #[test]
    fn the_intervals_widen_with_the_level_and_hold_the_estimates() {
        let x = [10.0, 12.0, 11.0, 13.0, 12.0, 14.0, 11.5, 12.5];
        let at = |confidence| {
            let o = CapOptions { confidence, ..Default::default() };
            capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::Normal, o).unwrap()
        };
        let (c90, c99) = (at(0.90), at(0.99));
        assert!(c90.pp_ci.0 < c90.pp && c90.pp < c90.pp_ci.1 && c90.ppk_ci.0 < c90.ppk && c90.ppk < c90.ppk_ci.1);
        assert!(c99.pp_ci.0 < c90.pp_ci.0 && c99.ppk_ci.1 > c90.ppk_ci.1);
        // Bissell's interval is symmetric about Ppk.
        assert!((c90.ppk_ci.0 + c90.ppk_ci.1 - 2.0 * c90.ppk).abs() < 1e-12);
        // One limit: Pp has no interval, Ppk (= PPU) has one.
        let c = capability_with(&x, None, Some(20.0), 1, CapModel::Normal, CapOptions::default()).unwrap();
        assert!(c.pp_ci.0.is_nan() && c.ppk_ci.0.is_finite());
        let w = capability_with(&x, None, Some(20.0), 1, CapModel::Weibull, CapOptions::default()).unwrap();
        assert!(w.ppk_ci.0.is_nan());
        let bad = CapOptions { confidence: 1.0, ..Default::default() };
        assert_eq!(
            capability_with(&x, None, Some(20.0), 1, CapModel::Normal, bad),
            Err(CapabilityError::BadConfidence)
        );
    }

    /// Uniforms from the generator the reference scripts use.
    fn uniforms(n: usize, seed: u64) -> Vec<f64> {
        let mut s = seed;
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                ((s >> 11) as f64 + 0.5) / (1u64 << 53) as f64
            })
            .collect()
    }

    #[test]
    fn the_johnson_transformation_makes_skewed_and_bounded_data_normal() {
        let nrm = normal();
        // Lognormal, a bounded (squared uniform) and a heavy-tailed sample.
        let logn: Vec<f64> = uniforms(150, 3).iter().map(|u| (0.6 * nrm.inverse_cdf(*u)).exp()).collect();
        let bounded: Vec<f64> = uniforms(150, 5).iter().map(|u| u * u).collect();
        let heavy: Vec<f64> = uniforms(150, 7).iter().map(|u| (2.0 * nrm.inverse_cdf(*u)).sinh()).collect();
        for (name, x) in [("lognormal", &logn), ("bounded", &bounded), ("heavy", &heavy)] {
            let before = crate::normality::anderson_darling(x).unwrap().p;
            let fit = johnson_fit(x).unwrap();
            assert!(fit.ad_p > 0.2 && fit.ad_p > before, "{name}: {fit:?} (before {before})");
            // The transformation keeps the order of the values.
            let mut s = x.clone();
            s.sort_by(f64::total_cmp);
            let y: Vec<f64> = s.iter().map(|v| fit.transform(*v)).collect();
            assert!(y.windows(2).all(|w| w[1] >= w[0]), "{name}: increasing");
        }
        assert_eq!(johnson_fit(&heavy).unwrap().family, JohnsonFamily::Unbounded, "a sinh-normal sample is SU");
        assert_eq!(johnson_fit(&bounded).unwrap().family, JohnsonFamily::Bounded, "a bounded sample is SB");
        // Capability on the Johnson scale: a limit beyond the SB range is left out.
        let c = capability(&bounded, Some(-1.0), Some(0.9), 1, CapModel::Johnson).unwrap();
        assert!(c.ppl.is_nan() && c.ppk == c.ppu && c.johnson.is_some(), "{c:?}");
        assert_eq!(
            capability(&[1.0, 2.0, 3.0], Some(0.0), None, 1, CapModel::Johnson),
            Err(CapabilityError::NoJohnson)
        );
    }

    #[test]
    fn bad_input_is_refused() {
        let x = [1.0, 2.0, 3.0];
        assert_eq!(capability(&x, None, None, 1, CapModel::Normal), Err(CapabilityError::NoLimits));
        assert_eq!(capability(&x, Some(3.0), Some(1.0), 1, CapModel::Normal), Err(CapabilityError::LimitsReversed));
        assert_eq!(capability(&x, Some(0.0), None, 0, CapModel::Normal), Err(CapabilityError::BadSubgroup));
        assert_eq!(capability(&x[..1], Some(0.0), None, 1, CapModel::Normal), Err(CapabilityError::TooFewValues));
        let wide = CapOptions { moving_range: 4, ..Default::default() };
        assert_eq!(capability_with(&x, Some(0.0), None, 1, CapModel::Normal, wide), Err(CapabilityError::TooFewValues));
        assert_eq!(capability(&[2.0; 4], Some(0.0), None, 1, CapModel::Normal), Err(CapabilityError::NoSpread));
        assert!(capability(&[-1.0, 2.0, 3.0], Some(0.0), None, 1, CapModel::Weibull).is_err());
        assert_eq!(
            capability(&[0.0, 2.0, 3.0], Some(1.0), None, 1, CapModel::BoxCox),
            Err(CapabilityError::NotPositive)
        );
        let nan = CapOptions { lambda: Some(f64::NAN), target: None, ..Default::default() };
        assert_eq!(capability_with(&x, Some(0.5), None, 1, CapModel::BoxCox, nan), Err(CapabilityError::BadLambda));
    }
}

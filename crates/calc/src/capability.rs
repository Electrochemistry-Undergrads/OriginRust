//! Process capability with normal and nonnormal models (Origin 2027's Quality improvement apps add nonnormal
//! capability; Argos has no Origin 2016 capability window to copy, so nothing here is measured in Origin;
//! `docs/spec/statistics.md` section 36).
//!
//! - **Normal**: the within standard deviation is `R bar / d2` from the ranges of complete subgroups of `n` (a
//!   short last subgroup is left out of it), or, for `n = 1`, the mean moving range of two over `d2(2) =
//!   1.128379`; the overall one is the sample standard deviation. `Cp = (USL - LSL) / 6 s_w`, `CPL = (mean - LSL)
//!   / 3 s_w`, `CPU = (USL - mean) / 3 s_w`, `Cpk = min(CPL, CPU)`, and `Pp`, `PPL`, `PPU`, `Ppk` the same with the
//!   overall deviation. The expected parts per million outside are the normal tails with either deviation.
//! - **Lognormal or Weibull** (maximum likelihood): the percentile (ISO 22514) method, with `x_lo`, `x_med` and
//!   `x_hi` the fitted quantiles at 0.00135, 0.5 and 0.99865: `Pp = (USL - LSL) / (x_hi - x_lo)`, `PPL = (x_med -
//!   LSL) / (x_med - x_lo)`, `PPU = (USL - x_med) / (x_hi - x_med)`, `Ppk = min(PPL, PPU)`; the expected parts
//!   per million are the fitted tails. The within indices are not defined (NaN).
//!
//! - **Box-Cox** (T419): the values (all above 0) and the limits are transformed by `y = (x^lambda - 1) / lambda`
//!   (`ln x` for `lambda = 0`), `lambda` given or the maximum-likelihood one, which maximizes the profile
//!   log-likelihood `(lambda - 1) sum ln x - n/2 ln(variance of y with divisor n)` over [-5, 5]; then the normal
//!   indices of the transformed values against the transformed limits. A limit at or below 0 that has no transform is
//!   left out.
//! - **Johnson** (T461): for each `z` of 0.25, 0.26, ..., 1.25 the sample quantiles at the normal probabilities of
//!   `-3z, -z, z, 3z` (Hyndman-Fan type 5) give `m = x(3z) - x(z)`, `n = x(-z) - x(-3z)`, `p = x(z) - x(-z)`, and
//!   Slifker and Shapiro's percentile fit picks the family by `mn/p^2`: above 1 the unbounded SU, `gamma + eta
//!   asinh((x - epsilon)/lambda)`, below 1 the bounded SB, `gamma + eta ln((x - epsilon)/(epsilon + lambda - x))`, within
//!   1e-3 of 1 the lognormal SL, `gamma + eta ln(x - epsilon)`. Of the fits that transform every value, the one whose
//!   transformed values have the largest Anderson-Darling normality p-value is kept; values and limits are transformed
//!   (a limit outside the family's range is left out) and the normal indices are those of the transformed values.
//! - **Cpm** (T419) with a target `T` and both limits: `(USL - LSL) / 6 sqrt(s^2 + (mean - T)^2)` with the overall
//!   deviation, on the Box-Cox scale for that model; not defined for the lognormal and Weibull models.
//!
//! - **Intervals** (T425) of the overall indices at a confidence level `1 - a` (normal and Box-Cox models, on that
//!   scale): `Pp` exactly, `Pp sqrt(chi2(a/2, n - 1) / (n - 1))` to `Pp sqrt(chi2(1 - a/2, n - 1) / (n - 1))`;
//!   `Ppk` by Bissell's normal approximation, `Ppk -+ z(1 - a/2) sqrt(1 / 9n + Ppk^2 / 2(n - 1))`.
//!
//! Either specification limit may be missing; the indices that need it are then NaN. Checked against scipy in
//! `crates/calc/tests/capability_reference.rs` (made by `tools/capability-ref.py`).

use crate::distfit::{Family, cdf, estimate, quantile, sf};
use crate::qc;
use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};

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

/// How the within standard deviation is estimated (T523).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum WithinSigma {
    /// R bar / d2 of complete subgroups, or the mean moving range of two over d2(2) for individual values.
    #[default]
    Ranges,
    /// The pooled standard deviation of the subgroups over c4 (subgroups of 2 or more).
    Pooled,
    /// S bar: the mean subgroup standard deviation over c4 (T596; subgroups of 2 or more; weighted for unequal sizes,
    /// see [`sbar_of_groups`]).
    Sbar,
}

/// Choices beyond the model (T419).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CapOptions {
    /// Box-Cox: this lambda instead of the maximum-likelihood one.
    pub lambda: Option<f64>,
    /// The target for Cpm.
    pub target: Option<f64>,
    /// The confidence level of the Pp and Ppk intervals (T425), 0.95 by default.
    pub confidence: f64,
    /// The within standard deviation (T523).
    pub within: WithinSigma,
    /// Lower confidence bounds only (T525): each interval's lower end is the one-sided bound at the level (the lower
    /// end of the two-sided interval at `2 confidence - 1`), the upper end NaN. Needs a level above 0.5.
    pub one_sided: bool,
}

impl Default for CapOptions {
    fn default() -> Self {
        CapOptions { lambda: None, target: None, confidence: 0.95, within: WithinSigma::Ranges, one_sided: false }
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
    /// The fitted parameters: `[mean, sd]`, `[log mean, log sd]` or `[shape, scale]`. Box-Cox adds lambda, the geometric
    /// mean of the values and the mean and sd of the transformed values over it; Johnson its transformation.
    pub params: Vec<f64>,
    pub cp: f64,
    pub cpl: f64,
    pub cpu: f64,
    pub cpk: f64,
    pub pp: f64,
    pub ppl: f64,
    pub ppu: f64,
    pub ppk: f64,
    pub observed: Ppm,
    pub expected_overall: Ppm,
    /// NaN for a nonnormal model.
    pub expected_within: Ppm,
    /// Cpm with the target (NaN without a target or a limit, or for the lognormal and Weibull models).
    pub cpm: f64,
    /// The Box-Cox lambda (NaN for the other models).
    pub lambda: f64,
    /// The Johnson transformation (T461; `None` for the other models).
    pub johnson: Option<JohnsonFit>,
    /// The confidence interval of Pp (T425; NaN where Pp is, and for the lognormal and Weibull models).
    pub pp_ci: (f64, f64),
    /// The confidence interval of Ppk (T425).
    pub ppk_ci: (f64, f64),
    /// The degrees of freedom of the within sigma (T522; NaN for the lognormal and Weibull models): those of a
    /// chi-square with the same relative variance (see [`within_df`]), or `sum (n_i - 1)` for the pooled deviation
    /// (T523).
    pub within_df: f64,
    /// The confidence interval of Cp (T522; chi-square with [`Capability::within_df`] degrees of freedom).
    pub cp_ci: (f64, f64),
    /// The confidence interval of Cpk (T522; Bissell's with the within degrees of freedom).
    pub cpk_ci: (f64, f64),
    /// The confidence interval of Cpm (T522; Boyles's chi-square, NaN without Cpm).
    pub cpm_ci: (f64, f64),
}

/// Why the capability could not be computed.
#[derive(Debug, Clone, PartialEq)]
pub enum CapabilityError {
    NoLimits,
    LimitsReversed,
    TooFewValues,
    BadSubgroup(usize),
    NoSpread,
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
    /// The subgroup sizes do not add up to the values (T587).
    GroupsMismatch,
}

impl std::fmt::Display for CapabilityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CapabilityError::NoLimits => f.write_str("give a lower or an upper specification limit"),
            CapabilityError::LimitsReversed => f.write_str("the lower specification limit must be below the upper"),
            CapabilityError::TooFewValues => f.write_str("at least 2 values (and one complete subgroup) are needed"),
            CapabilityError::BadSubgroup(n) => {
                write!(f, "the subgroup size must be 1 to {} (got {n})", qc::MAX_GROUP)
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

/// The profile log-likelihood of `lambda` for values above 0 whose geometric mean is 1 (up to a constant).
fn boxcox_llf(x: &[f64], lambda: f64) -> f64 {
    let n = x.len() as f64;
    let y: Vec<f64> = x.iter().map(|v| boxcox(*v, lambda)).collect();
    let mean = crate::util::mean(&y);
    let var = y.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / n;
    if var > 0.0 { -n / 2.0 * var.ln() } else { f64::NEG_INFINITY }
}

/// The maximum-likelihood Box-Cox lambda of values above 0, searched in [-5, 5]: the best of a grid of 0.05, then a
/// golden-section search around it.
pub fn boxcox_lambda(x: &[f64]) -> f64 {
    let centre = mean_log(x);
    let x = &x.iter().map(|v| (v.ln() - centre).exp()).collect::<Vec<_>>()[..];
    let grid = (-100..=100).map(|i| f64::from(i) * 0.05);
    let best = grid.fold((0.0, f64::NEG_INFINITY), |(bl, bv), l| {
        let v = boxcox_llf(x, l);
        if v > bv { (l, v) } else { (bl, bv) }
    });
    let (mut a, mut b) = ((best.0 - 0.05).max(-5.0), (best.0 + 0.05).min(5.0));
    let g = (5f64.sqrt() - 1.0) / 2.0;
    let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
    let (mut fc, mut fd) = (boxcox_llf(x, c), boxcox_llf(x, d));
    while b - a > 1e-12 {
        if fc > fd {
            b = d;
            (d, fd) = (c, fc);
            c = b - g * (b - a);
            fc = boxcox_llf(x, c);
        } else {
            a = c;
            (c, fc) = (d, fd);
            d = a + g * (b - a);
            fd = boxcox_llf(x, d);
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

/// The within standard deviation: `R bar / d2` of complete subgroups of `n`, or the mean moving range of two
/// over `d2(2)` for `n = 1`. `None` without a complete subgroup.
pub fn within_sd(x: &[f64], n: usize) -> Option<f64> {
    let ranges: Vec<f64> = if n == 1 {
        x.windows(2).map(|w| (w[1] - w[0]).abs()).collect()
    } else {
        x.chunks_exact(n)
            .map(|g| {
                let (lo, hi) = g.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
                hi - lo
            })
            .collect()
    };
    if ranges.is_empty() {
        return None;
    }
    let rbar = ranges.iter().sum::<f64>() / ranges.len() as f64;
    Some(rbar / qc::d2(n.max(2))?)
}

/// The pooled within standard deviation (T523): the values cut into subgroups of `m` in row order (a short last one
/// kept), `s_p = sqrt(sum over subgroups of sum (x - subgroup mean)^2 / d)` with `d = sum (n_i - 1)`, divided by
/// `c4(d + 1)` so that it is unbiased for normal data. Returns the estimate and `d`; `None` when `d` is 0 or `m` is 1.
pub fn pooled_sd(x: &[f64], m: usize) -> Option<(f64, f64)> {
    if m < 2 {
        return None;
    }
    let (mut ss, mut d) = (0.0, 0usize);
    for g in x.chunks(m) {
        let mean = g.iter().sum::<f64>() / g.len() as f64;
        ss += g.iter().map(|v| (v - mean).powi(2)).sum::<f64>();
        d += g.len() - 1;
    }
    if d == 0 {
        return None;
    }
    let df = d as f64;
    Some(((ss / df).sqrt() / c4(df + 1.0), df))
}

/// The within sigma of subgroups of the given sizes from their ranges (T587): `sum f_i R_i / d2(n_i) / sum f_i` with
/// `f_i = d2(n_i)^2 / d3(n_i)^2` (the inverse relative variance of `R_i / d2`, so equal sizes give `R bar / d2`), and
/// `sum f_i / 2` degrees of freedom (Patnaik, as [`within_df`]). Subgroups of one value are left out.
pub fn ranges_of_groups(x: &[f64], sizes: &[usize]) -> Result<(f64, f64), CapabilityError> {
    let (mut num, mut den, mut at) = (0.0, 0.0, 0);
    for &m in sizes {
        let g = &x[at..at + m];
        at += m;
        if m < 2 {
            continue;
        }
        let (Some(d2), Some(d3)) = (qc::d2(m), qc::d3(m)) else { return Err(CapabilityError::BadSubgroup(m)) };
        let (lo, hi) = g.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
        let f = d2 * d2 / (d3 * d3);
        num += f * (hi - lo) / d2;
        den += f;
    }
    if den == 0.0 {
        return Err(CapabilityError::TooFewValues);
    }
    Ok((num / den, den / 2.0))
}

/// The S bar within sigma of subgroups of the given sizes (T596): `sum h_i s_i / c4(n_i) / sum h_i` with
/// `h_i = c4(n_i)^2 / (1 - c4(n_i)^2)`, the inverse relative variance of the unbiased `s_i / c4(n_i)` (equal sizes give
/// S bar / c4), and `sum h_i / 2` degrees of freedom (the chi-square with that relative variance). Subgroups of one value
/// are left out.
pub fn sbar_of_groups(x: &[f64], sizes: &[usize]) -> Result<(f64, f64), CapabilityError> {
    let (mut num, mut den, mut at) = (0.0, 0.0, 0);
    for &m in sizes {
        let g = &x[at..at + m];
        at += m;
        if m < 2 {
            continue;
        }
        let mean = g.iter().sum::<f64>() / m as f64;
        let s = (g.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (m - 1) as f64).sqrt();
        let c = c4(m as f64);
        let h = c * c / (1.0 - c * c);
        num += h * s / c;
        den += h;
    }
    if den == 0.0 {
        return Err(CapabilityError::PooledNeedsSubgroups);
    }
    Ok((num / den, den / 2.0))
}

/// The pooled within sigma of subgroups of the given sizes over c4 and its `sum (n_i - 1)` degrees of freedom (T587);
/// `None` without a subgroup of two values or more.
pub fn pooled_of_groups(x: &[f64], sizes: &[usize]) -> Option<(f64, f64)> {
    let (mut ss, mut d, mut at) = (0.0, 0usize, 0);
    for &m in sizes {
        let g = &x[at..at + m];
        at += m;
        if m == 0 {
            continue;
        }
        let mean = g.iter().sum::<f64>() / m as f64;
        ss += g.iter().map(|v| (v - mean).powi(2)).sum::<f64>();
        d += m - 1;
    }
    (d > 0).then(|| {
        let df = d as f64;
        ((ss / df).sqrt() / c4(df + 1.0), df)
    })
}

/// The unbiasing constant c4 of a standard deviation from `n` values: `sqrt(2 / (n - 1)) G(n / 2) / G((n - 1) / 2)`.
pub fn c4(n: f64) -> f64 {
    use statrs::function::gamma::ln_gamma;
    (2.0 / (n - 1.0)).sqrt() * (ln_gamma(n / 2.0) - ln_gamma((n - 1.0) / 2.0)).exp()
}

/// The degrees of freedom of the within sigma of `n` values (T522): `nu` such that the estimate's relative variance is
/// that of a sample standard deviation with `nu` degrees of freedom, `Var(s_hat) / sigma^2 = 1 / (2 nu)`. For `k`
/// complete subgroups of `m` the ranges are independent: `nu = k d2^2 / (2 d3^2)` (Patnaik; about Duncan's
/// `0.9 k (m - 1)`). For the moving ranges of two of `n` values (`r = n - 1` of them) neighbours share a value: the
/// correlation of `|Z1|` and `|Z2|` for normals of correlation -1/2 is `rho = (sqrt(3)/2 + pi/12 - 1) / (pi/2 - 1)`, so
/// `Var(MR bar) = d3^2 sigma^2 (r + 2 (r - 1) rho) / r^2` and `nu = r^2 d2^2 / (2 d3^2 (r + 2 (r - 1) rho))` (about
/// `0.60 (n - 1)`). NaN when there is no range.
pub fn within_df(n: usize, subgroup: usize) -> f64 {
    let m = subgroup.max(2);
    let (Some(d2), Some(d3)) = (qc::d2(m), qc::d3(m)) else { return f64::NAN };
    let ratio = d2 * d2 / (2.0 * d3 * d3);
    if subgroup == 1 {
        let r = n.saturating_sub(1) as f64;
        if r < 1.0 {
            return f64::NAN;
        }
        let pi = std::f64::consts::PI;
        let rho = (3f64.sqrt() / 2.0 + pi / 12.0 - 1.0) / (pi / 2.0 - 1.0);
        r * r * ratio / (r + 2.0 * (r - 1.0) * rho)
    } else {
        let k = (n / subgroup) as f64;
        if k < 1.0 { f64::NAN } else { k * ratio }
    }
}

/// The chi-square interval `index * sqrt(chi2(p, nu) / nu)` at both ends.
fn chi_interval(index: f64, nu: f64, confidence: f64) -> (f64, f64) {
    let a = 1.0 - confidence;
    match ChiSquared::new(nu) {
        Ok(chi) if index.is_finite() => {
            (index * (chi.inverse_cdf(a / 2.0) / nu).sqrt(), index * (chi.inverse_cdf(1.0 - a / 2.0) / nu).sqrt())
        }
        _ => (f64::NAN, f64::NAN),
    }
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

/// The normal indices of `x` (transformed values for Box-Cox) against the limits on the same scale.
fn normal_capability(
    x: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    subgroup: usize,
    observed: Ppm,
    target: Option<f64>,
    confidence: f64,
    within: WithinSigma,
    sizes: Option<&[usize]>,
) -> Result<Capability, CapabilityError> {
    let n = x.len();
    let mean = crate::util::mean(x);
    let sd_overall = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt();
    if sd_overall <= 0.0 {
        return Err(CapabilityError::NoSpread);
    }
    let (lo, hi) = (lsl.unwrap_or(f64::NAN), usl.unwrap_or(f64::NAN));
    let (sd_within, given_df) = match (sizes, within) {
        (Some(s), WithinSigma::Ranges) => ranges_of_groups(x, s)?,
        (Some(s), WithinSigma::Pooled) => pooled_of_groups(x, s).ok_or(CapabilityError::TooFewValues)?,
        (None, WithinSigma::Ranges) => (within_sd(x, subgroup).ok_or(CapabilityError::TooFewValues)?, f64::NAN),
        (None, WithinSigma::Pooled) => pooled_sd(x, subgroup).ok_or(CapabilityError::PooledNeedsSubgroups)?,
        (Some(s), WithinSigma::Sbar) => sbar_of_groups(x, s)?,
        (None, WithinSigma::Sbar) => {
            if subgroup < 2 {
                return Err(CapabilityError::PooledNeedsSubgroups);
            }
            // Complete subgroups only, as for R bar.
            let sizes = vec![subgroup; x.len() / subgroup];
            sbar_of_groups(&x[..sizes.len() * subgroup], &sizes)?
        }
    };
    if sd_within <= 0.0 {
        return Err(CapabilityError::NoSpread);
    }
    let indices = |s: f64| {
        let lower = (mean - lo) / (3.0 * s);
        let upper = (hi - mean) / (3.0 * s);
        ((hi - lo) / (6.0 * s), lower, upper, min_of(lower, upper))
    };
    let (cp, cpl, cpu, cpk) = indices(sd_within);
    let (pp, ppl, ppu, ppk) = indices(sd_overall);
    let tails = |s: f64| {
        Ppm::of(lsl.map_or(0.0, |l| normal().cdf((l - mean) / s)), usl.map_or(0.0, |u| normal().sf((u - mean) / s)))
    };
    let cpm = target.map_or(f64::NAN, |t| (hi - lo) / (6.0 * (sd_overall.powi(2) + (mean - t).powi(2)).sqrt()));
    let (pp_ci, ppk_ci) = intervals(pp, ppk, n, confidence);
    // The within indices (T522): chi-square and Bissell with the within sigma's degrees of freedom; Cpm by Boyles.
    let within_df = if within != WithinSigma::Ranges || sizes.is_some() { given_df } else { within_df(n, subgroup) };
    let cp_ci = chi_interval(cp, within_df, confidence);
    let cpk_ci = if within_df.is_finite() && cpk.is_finite() {
        let half = normal().inverse_cdf(1.0 - (1.0 - confidence) / 2.0)
            * (1.0 / (9.0 * n as f64) + cpk * cpk / (2.0 * within_df)).sqrt();
        (cpk - half, cpk + half)
    } else {
        (f64::NAN, f64::NAN)
    };
    let cpm_ci = match target {
        Some(t) if cpm.is_finite() => {
            let d2 = ((mean - t) / sd_overall).powi(2);
            let nu = n as f64 * (1.0 + d2).powi(2) / (1.0 + 2.0 * d2);
            chi_interval(cpm, nu, confidence)
        }
        _ => (f64::NAN, f64::NAN),
    };
    Ok(Capability {
        n,
        mean,
        sd_overall,
        sd_within,
        params: vec![mean, sd_overall],
        cp,
        cpl,
        cpu,
        cpk,
        pp,
        ppl,
        ppu,
        ppk,
        observed,
        expected_overall: tails(sd_overall),
        expected_within: tails(sd_within),
        cpm,
        lambda: f64::NAN,
        johnson: None,
        pp_ci,
        ppk_ci,
        within_df,
        cp_ci,
        cpk_ci,
        cpm_ci,
    })
}

/// The intervals of Pp (chi-square, exact for normal data) and Ppk (Bissell) at `confidence` from `n` values.
fn intervals(pp: f64, ppk: f64, n: usize, confidence: f64) -> ((f64, f64), (f64, f64)) {
    let df = (n - 1) as f64;
    let a = 1.0 - confidence;
    let Ok(chi) = ChiSquared::new(df) else { return ((f64::NAN, f64::NAN), (f64::NAN, f64::NAN)) };
    let pp_ci = (pp * (chi.inverse_cdf(a / 2.0) / df).sqrt(), pp * (chi.inverse_cdf(1.0 - a / 2.0) / df).sqrt());
    let half = normal().inverse_cdf(1.0 - a / 2.0) * (1.0 / (9.0 * n as f64) + ppk * ppk / (2.0 * df)).sqrt();
    (pp_ci, (ppk - half, ppk + half))
}

/// The smaller of two indices, the other one when either is missing.
fn min_of(a: f64, b: f64) -> f64 {
    match (a.is_nan(), b.is_nan()) {
        (true, _) => b,
        (_, true) => a,
        _ => a.min(b),
    }
}

/// [`capability`] with a Box-Cox lambda and a Cpm target (T419).
pub fn capability_with(
    values: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    subgroup: usize,
    model: CapModel,
    options: CapOptions,
) -> Result<Capability, CapabilityError> {
    capability_impl(values, lsl, usl, subgroup, model, options, None)
}

/// [`capability_with`] with subgroups of the given sizes (T587): `sizes` partitions the finite `values` in order (a
/// subgroup ID column's consecutive runs). The within sigma is then, for ranges, the weighted mean of `R_i / d2(n_i)`
/// with weights `f_i = d2(n_i)^2 / d3(n_i)^2` (subgroups of 1 left out, more than 10 refused) with `sum f_i / 2`
/// degrees of freedom, or the pooled deviation over c4 with `sum (n_i - 1)` (see [`ranges_of_groups`],
/// [`pooled_of_groups`]).
pub fn capability_grouped(
    values: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    sizes: &[usize],
    model: CapModel,
    options: CapOptions,
) -> Result<Capability, CapabilityError> {
    capability_impl(values, lsl, usl, 0, model, options, Some(sizes))
}

fn capability_impl(
    values: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    subgroup: usize,
    model: CapModel,
    options: CapOptions,
    sizes: Option<&[usize]>,
) -> Result<Capability, CapabilityError> {
    if !options.one_sided {
        return capability_two_sided(values, lsl, usl, subgroup, model, options, sizes);
    }
    // One-sided lower bounds at 1 - a are the lower ends of the two-sided intervals at 1 - 2a (T525).
    if !(options.confidence > 0.5 && options.confidence < 1.0) {
        return Err(CapabilityError::BadConfidence);
    }
    let two = CapOptions { confidence: 2.0 * options.confidence - 1.0, ..options };
    let mut c = capability_two_sided(values, lsl, usl, subgroup, model, two, sizes)?;
    for ci in [&mut c.pp_ci, &mut c.ppk_ci, &mut c.cp_ci, &mut c.cpk_ci, &mut c.cpm_ci] {
        ci.1 = f64::NAN;
    }
    Ok(c)
}

/// [`capability_with`] with two-sided intervals, and the subgroup sizes of [`capability_grouped`] if given.
fn capability_two_sided(
    values: &[f64],
    lsl: Option<f64>,
    usl: Option<f64>,
    subgroup: usize,
    model: CapModel,
    options: CapOptions,
    sizes: Option<&[usize]>,
) -> Result<Capability, CapabilityError> {
    let target = options.target.filter(|t| t.is_finite());
    let confidence = options.confidence;
    let within = options.within;
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(CapabilityError::BadConfidence);
    }
    let lsl = lsl.filter(|v| v.is_finite());
    let usl = usl.filter(|v| v.is_finite());
    if lsl.is_none() && usl.is_none() {
        return Err(CapabilityError::NoLimits);
    }
    if let (Some(l), Some(u)) = (lsl, usl)
        && l >= u
    {
        return Err(CapabilityError::LimitsReversed);
    }
    if sizes.is_none() && !(1..=qc::MAX_GROUP).contains(&subgroup) {
        return Err(CapabilityError::BadSubgroup(subgroup));
    }
    let x: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    if let Some(s) = sizes
        && s.iter().sum::<usize>() != x.len()
    {
        return Err(CapabilityError::GroupsMismatch);
    }
    let n = x.len();
    if n < 2 {
        return Err(CapabilityError::TooFewValues);
    }
    let mean = crate::util::mean(&x);
    let sd_overall = (x.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt();
    if sd_overall <= 0.0 {
        return Err(CapabilityError::NoSpread);
    }
    let lo = lsl.unwrap_or(f64::NAN);
    let hi = usl.unwrap_or(f64::NAN);
    let observed = Ppm::of(
        lsl.map_or(0.0, |l| x.iter().filter(|v| **v < l).count() as f64 / n as f64),
        usl.map_or(0.0, |u| x.iter().filter(|v| **v > u).count() as f64 / n as f64),
    );
    let nan_ppm = Ppm { below: f64::NAN, above: f64::NAN, total: f64::NAN };
    match model {
        CapModel::Normal => {
            let both = lsl.and(usl).and(target);
            normal_capability(&x, lsl, usl, subgroup, observed, both, confidence, within, sizes)
        }
        CapModel::BoxCox => {
            if x.iter().any(|v| *v <= 0.0) {
                return Err(CapabilityError::NotPositive);
            }
            let lambda = match options.lambda {
                Some(l) if l.is_finite() => l,
                Some(_) => return Err(CapabilityError::BadLambda),
                None => boxcox_lambda(&x),
            };
            let centre = mean_log(&x).exp();
            let near = |v: f64| boxcox_of_log(ln_ratio(v, centre), lambda);
            let t = |v: f64| Some(near(v)).filter(|y| y.is_finite());
            let y: Vec<f64> = x.iter().map(|v| near(*v)).collect();
            let (tl, tu) = (lsl.and_then(t), usl.and_then(t));
            let tt = target.and_then(t).filter(|_| tl.is_some() && tu.is_some());
            let mut c = normal_capability(&y, tl, tu, subgroup, observed, tt, confidence, within, sizes)?;
            // The indices do not depend on the factor and the shift; the mean and the deviations do. The curve is drawn
            // with the mean and deviation before them.
            let near_params = [centre, c.mean, c.sd_overall];
            let factor = (lambda * centre.ln()).exp();
            c.mean = factor * c.mean + boxcox(centre, lambda);
            c.sd_overall *= factor;
            c.sd_within *= factor;
            c.params = vec![c.mean, c.sd_overall, lambda];
            c.params.extend(near_params);
            c.lambda = lambda;
            Ok(c)
        }
        CapModel::Johnson => {
            let fit = johnson_fit(&x).ok_or(CapabilityError::NoJohnson)?;
            let t = |v: f64| Some(fit.transform(v)).filter(|y| y.is_finite());
            let y: Vec<f64> = x.iter().map(|v| fit.transform(*v)).collect();
            let (tl, tu) = (lsl.and_then(t), usl.and_then(t));
            let tt = target.and_then(t).filter(|_| tl.is_some() && tu.is_some());
            let mut c = normal_capability(&y, tl, tu, subgroup, observed, tt, confidence, within, sizes)?;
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
            let family = if model == CapModel::Lognormal { Family::Lognormal } else { Family::Weibull };
            let params = estimate(family, &x).map_err(|e| CapabilityError::NoFit(e.to_string()))?;
            let q = |p: f64| quantile(family, &params, p);
            let (x_lo, x_med, x_hi) = (q(alpha()), q(0.5), q(1.0 - alpha()));
            let ppl = (x_med - lo) / (x_med - x_lo);
            let ppu = (hi - x_med) / (x_hi - x_med);
            let expected_overall =
                Ppm::of(lsl.map_or(0.0, |l| cdf(family, &params, l)), usl.map_or(0.0, |u| sf(family, &params, u)));
            Ok(Capability {
                n,
                mean,
                sd_overall,
                sd_within: f64::NAN,
                params,
                cp: f64::NAN,
                cpl: f64::NAN,
                cpu: f64::NAN,
                cpk: f64::NAN,
                pp: (hi - lo) / (x_hi - x_lo),
                ppl,
                ppu,
                ppk: min_of(ppl, ppu),
                observed,
                expected_overall,
                expected_within: nan_ppm,
                cpm: f64::NAN,
                lambda: f64::NAN,
                johnson: None,
                pp_ci: (f64::NAN, f64::NAN),
                ppk_ci: (f64::NAN, f64::NAN),
                within_df: f64::NAN,
                cp_ci: (f64::NAN, f64::NAN),
                cpk_ci: (f64::NAN, f64::NAN),
                cpm_ci: (f64::NAN, f64::NAN),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s_bar_is_the_mean_subgroup_deviation_over_c4() {
        let x: Vec<f64> = (0..24).map(|i| 10.0 + (f64::from(i) * 1.37).sin() + 0.1 * f64::from(i % 5)).collect();
        let o = CapOptions { within: WithinSigma::Sbar, ..Default::default() };
        let c = capability_with(&x, Some(7.0), Some(13.0), 4, CapModel::Normal, o).unwrap();
        let sbar: f64 = x
            .chunks(4)
            .map(|g| {
                let m = g.iter().sum::<f64>() / 4.0;
                (g.iter().map(|v| (v - m).powi(2)).sum::<f64>() / 3.0).sqrt()
            })
            .sum::<f64>()
            / 6.0;
        assert!((c.sd_within - sbar / c4(4.0)).abs() < 1e-12);
        let h = c4(4.0).powi(2) / (1.0 - c4(4.0).powi(2));
        assert!((c.within_df - 6.0 * h / 2.0).abs() < 1e-9);
        let g = capability_grouped(&x, Some(7.0), Some(13.0), &[4; 6], CapModel::Normal, o).unwrap();
        assert!((g.sd_within - c.sd_within).abs() < 1e-12);
        assert!(capability_with(&x, Some(7.0), Some(13.0), 1, CapModel::Normal, o).is_err());
    }

    #[test]
    fn equal_groups_are_the_subgroup_size_and_unequal_ones_are_weighted() {
        let x: Vec<f64> = (0..24).map(|i| 10.0 + (f64::from(i) * 1.37).sin() + 0.1 * f64::from(i % 5)).collect();
        for within in [WithinSigma::Ranges, WithinSigma::Pooled] {
            let o = CapOptions { within, ..Default::default() };
            let a = capability_with(&x, Some(7.0), Some(13.0), 4, CapModel::Normal, o).unwrap();
            let b = capability_grouped(&x, Some(7.0), Some(13.0), &[4; 6], CapModel::Normal, o).unwrap();
            assert!((a.sd_within - b.sd_within).abs() < 1e-12 && (a.within_df - b.within_df).abs() < 1e-9);
            assert!((a.cp_ci.0 - b.cp_ci.0).abs() < 1e-12);
        }
        // Unequal sizes 3, 5, 4, 2, 6, 4: the weighted range estimate by hand.
        let sizes = [3, 5, 4, 2, 6, 4];
        let (sd, df) = ranges_of_groups(&x, &sizes).unwrap();
        let (mut num, mut den, mut at) = (0.0, 0.0, 0);
        for &m in &sizes {
            let g = &x[at..at + m];
            at += m;
            let r =
                g.iter().cloned().fold(f64::NEG_INFINITY, f64::max) - g.iter().cloned().fold(f64::INFINITY, f64::min);
            let (d2, d3) = (qc::d2(m).unwrap(), qc::d3(m).unwrap());
            num += d2 * r / (d3 * d3);
            den += (d2 / d3).powi(2);
        }
        assert!((sd - num / den).abs() < 1e-12 && (df - den / 2.0).abs() < 1e-12);
        let wrong = capability_grouped(&x, Some(7.0), Some(13.0), &[4, 4], CapModel::Normal, CapOptions::default());
        assert_eq!(wrong.unwrap_err(), CapabilityError::GroupsMismatch);
        assert!(ranges_of_groups(&x, &[12, 12]).is_err(), "a subgroup of more than 10");
    }

    #[test]
    fn normal_indices_from_moving_ranges_and_subgroups() {
        let x = [10.0, 12.0, 11.0, 13.0, 12.0, 14.0];
        let c = capability(&x, Some(5.0), Some(20.0), 1, CapModel::Normal).unwrap();
        // Moving ranges 2, 1, 2, 1, 2: mean 1.6.
        let sw = 1.6 / std::f64::consts::FRAC_2_SQRT_PI;
        assert!((c.sd_within - sw).abs() < 1e-6, "{}", c.sd_within);
        assert!((c.cp - 15.0 / (6.0 * c.sd_within)).abs() < 1e-12);
        assert!((c.cpk - (12.0 - 5.0) / (3.0 * c.sd_within)).abs() < 1e-12, "the lower side is nearer");
        assert_eq!(c.observed.total, 0.0);
        // Subgroups of 4: one complete group (range 3), the last two values left out of the within estimate.
        let c = capability(&x, None, Some(13.5), 4, CapModel::Normal).unwrap();
        assert!((c.sd_within - 3.0 / 2.058751).abs() < 1e-12);
        assert!(c.cp.is_nan() && c.cpl.is_nan() && c.cpk == c.cpu);
        assert!((c.observed.above - 1e6 / 6.0).abs() < 1e-6);
    }

    #[test]
    fn box_cox_with_lambda_one_is_the_normal_capability_shifted_and_cpm_follows_the_target() {
        let x = [10.0, 12.0, 11.0, 13.0, 12.0, 14.0];
        let n = capability(&x, Some(5.0), Some(20.0), 1, CapModel::Normal).unwrap();
        let opts = CapOptions { lambda: Some(1.0), target: Some(12.0), ..Default::default() };
        let b = capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::BoxCox, opts).unwrap();
        // lambda = 1 shifts values and limits by 1: the same indices.
        for (u, v) in
            [(n.cp, b.cp), (n.cpk, b.cpk), (n.ppk, b.ppk), (n.expected_overall.total, b.expected_overall.total)]
        {
            assert!((u - v).abs() < 1e-9, "{u} {v}");
        }
        assert!((b.mean - (n.mean - 1.0)).abs() < 1e-12 && b.lambda == 1.0 && b.params[2] == 1.0);
        let m = 12.0;
        let cpm = 15.0 / (6.0 * (n.sd_overall.powi(2) + (n.mean - m).powi(2)).sqrt());
        assert!((b.cpm - cpm).abs() < 1e-12, "{} {cpm}", b.cpm);
        let n2 = capability_with(&x, Some(5.0), Some(20.0), 1, CapModel::Normal, opts).unwrap();
        assert!((n2.cpm - cpm).abs() < 1e-12 && n.cpm.is_nan());
        // One limit: no Cpm.
        assert!(capability_with(&x, Some(5.0), None, 1, CapModel::Normal, opts).unwrap().cpm.is_nan());
        // lambda 0 is the log; a lower limit of 0 has no log and is left out.
        let opts = CapOptions { lambda: Some(0.0), target: None, ..Default::default() };
        let b = capability_with(&x, Some(0.0), Some(20.0), 1, CapModel::BoxCox, opts).unwrap();
        assert!(b.cpl.is_nan() && b.cpk == b.cpu && b.expected_overall.below == 0.0);
        assert!((boxcox(2.0, 1e-300) - 2f64.ln()).abs() < 1e-15);
    }

    #[test]
    fn the_box_cox_lambda_of_lognormal_values_is_near_zero() {
        let x: Vec<f64> = (1..=40).map(|i| (f64::from(i) / 41.0 - 0.5).exp().powi(3)).collect();
        // exp of a uniform grid cubed: the logs are evenly spread, so lambda is near 0 (not exactly: not normal).
        let l = boxcox_lambda(&x);
        assert!(l.abs() < 0.5, "{l}");
        let best = boxcox_llf(&x, l);
        assert!(boxcox_llf(&x, l + 1e-4) < best && boxcox_llf(&x, l - 1e-4) < best);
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
        assert_eq!(capability(&x, Some(0.0), None, 0, CapModel::Normal), Err(CapabilityError::BadSubgroup(0)));
        assert_eq!(capability(&x, Some(0.0), None, 4, CapModel::Normal), Err(CapabilityError::TooFewValues));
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

//! Distribution fit by maximum likelihood, goodness of fit, and the quantile pairs of probability plots.
//!
//! Five families are fitted to one sample: normal, lognormal, exponential, gamma and Weibull. The
//! lognormal, exponential, gamma and Weibull distributions have their threshold (location) fixed at 0, as
//! `scipy.stats.<dist>.fit(data, floc=0)` does, so the parameters are
//!
//! | family      | parameters                                                      |
//! |-------------|-----------------------------------------------------------------|
//! | normal      | mean `mu`, standard deviation `sigma` (divisor `n`: the maximum likelihood value) |
//! | lognormal   | `mu` and `sigma` of the logarithm of the data                    |
//! | exponential | scale `theta` (the mean; the rate is `1 / theta`)                |
//! | gamma       | shape `k`, scale `theta`                                          |
//! | Weibull     | shape `c`, scale `lambda`                                         |
//!
//! That is what [`estimate`] returns, and what [`prob_plot_params`] and [`quantile`] work with. The
//! Distribution Fit of Origin ([`fit`]) differs in two ways, both measured: the sigma of the normal and
//! the lognormal divides by `n - 1` ([`DistFit::params`] has that value, [`DistFit::ml_params`] the
//! other), and its report lists the Weibull as scale `alpha`, then shape `beta`
//! ([`Family::report_order`]; the parameters themselves stay in the order of [`estimate`]).
//!
//! Normal, lognormal and exponential have closed-form estimates; the gamma shape and the Weibull shape
//! solve one equation in one unknown (Newton's method and bisection, to machine precision). The
//! quantile pairs of [`probplot`] are those of `scipy.stats.probplot` (Filliben's estimate of the
//! uniform order statistic medians). The rules are written down in `docs/spec/statistics.md`, section 16.

use crate::distfit_p::{GofP, ad_p, ks_modified_p};
use crate::normality::{kolmogorov_cdf, origin_kolmogorov_smirnov_p};
use crate::util::flat;
use statrs::distribution::{ContinuousCDF, Gamma, Normal};
use statrs::function::gamma::{checked_gamma_lr, digamma, ln_gamma};

/// A family of distributions that [`fit`] can estimate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    Normal,
    Lognormal,
    Exponential,
    Gamma,
    Weibull,
}

impl Family {
    pub const ALL: [Family; 5] =
        [Family::Normal, Family::Lognormal, Family::Exponential, Family::Gamma, Family::Weibull];

    pub fn name(self) -> &'static str {
        match self {
            Family::Normal => "Normal",
            Family::Lognormal => "Lognormal",
            Family::Exponential => "Exponential",
            Family::Gamma => "Gamma",
            Family::Weibull => "Weibull",
        }
    }

    /// Names of the fitted parameters as Origin writes them, in the order of [`DistFit::params`] (that of
    /// [`estimate`]; the Weibull has its shape first).
    pub fn param_names(self) -> &'static [&'static str] {
        match self {
            Family::Normal | Family::Lognormal => &["Location mu", "Scale sigma"],
            Family::Exponential => &["Mean theta"],
            Family::Gamma => &["Shape alpha", "Scale theta"],
            Family::Weibull => &["Shape beta", "Scale alpha"],
        }
    }

    /// The order in which Origin's report lists the parameters: indices into [`DistFit::params`] and
    /// [`Family::param_names`]. The Weibull is listed scale `alpha`, then shape `beta`; the others as they are.
    pub fn report_order(self) -> &'static [usize] {
        match self {
            Family::Normal | Family::Lognormal | Family::Gamma => &[0, 1],
            Family::Exponential => &[0],
            Family::Weibull => &[1, 0],
        }
    }

    /// True if the family needs every number to be positive (zero is allowed for the exponential).
    fn positive_only(self) -> bool {
        !matches!(self, Family::Normal)
    }
}

/// Why a fit or a probability plot is not possible.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FitError {
    TooFew {
        needed: usize,
        have: usize,
    },
    /// The family needs positive numbers and the data contain a number that is not.
    NotPositive(Family),
    /// All numbers are equal, or so close together that the estimate would not be a finite number (no spread
    /// to fit). [`fit`] reports exactly equal numbers instead, as Origin does.
    NoSpread,
    /// An estimate is not a finite number, or not above zero where it must be (numbers too large or too
    /// small for double precision).
    Degenerate(Family),
}

impl std::fmt::Display for FitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FitError::TooFew { needed, have } => {
                write!(f, "the fit needs at least {needed} numbers, there are {have}")
            }
            FitError::NotPositive(fam) => write!(
                f,
                "the {} distribution needs numbers above zero{}",
                fam.name().to_lowercase(),
                if *fam == Family::Exponential { " or equal to zero, with a positive mean" } else { "" }
            ),
            FitError::NoSpread => write!(f, "all numbers are equal, there is no distribution to fit"),
            FitError::Degenerate(fam) => write!(
                f,
                "the {} distribution cannot be fitted: an estimate is not a finite number (the numbers are too large, too small or too close together)",
                fam.name().to_lowercase()
            ),
        }
    }
}

/// The result of [`fit`].
#[derive(Debug, Clone, PartialEq)]
pub struct DistFit {
    pub family: Family,
    pub n: usize,
    /// The estimates of Origin's report, in the order of [`estimate`] and named by [`Family::param_names`]
    /// (list them in [`Family::report_order`]). They are the maximum likelihood estimates, except that the
    /// sigma of the normal and the log sigma of the lognormal divide by `n - 1` (measured). Every statistic
    /// below is that of these parameters, except where [`DistFit::ml_params`] is named.
    pub params: Vec<f64>,
    /// The maximum likelihood estimates of [`estimate`] (divisor `n` for the sigma), the point at which the
    /// likelihood is largest; the log-likelihood, AIC and BIC are taken there.
    pub ml_params: Vec<f64>,
    /// The 95 % limits of each parameter, `(lower, upper)`, in the order of `params` (Origin's formulas, measured):
    /// the normal and lognormal location `mu +- z s / sqrt(n)` (z the normal quantile, not t); the scale
    /// `sigma exp(+-z / sqrt(2n - 3))` (both from the observed information, which differs only for a residue sigma); the exponential mean `theta exp(+-z / sqrt(n))`; gamma and Weibull:
    /// `p exp(+-z se(p) / p)` with `se` from the inverse information matrix of the log-likelihood (for the gamma the
    /// pseudo-inverse, see `gamma_log_errors`).
    /// NaN where the formula has no value (`2n - 3 <= 0`, a singular information matrix).
    pub limits: Vec<(f64, f64)>,
    /// The standard error of each parameter (Origin's `SD of Estimate`), in the order of `params`: the ones in the
    /// formulas of `limits`. NaN where the limits are.
    pub se: Vec<f64>,
    /// Origin's plain `K-S test` row: the distance and its p-value (the known-parameter p, as Origin prints it:
    /// `normality::origin_kolmogorov_smirnov_p`, not the exact `ks_p`). Normal,
    /// lognormal and exponential against the fitted distribution; the gamma against the method-of-moments gamma
    /// (shape `mean^2 / var`, scale `var / mean`, divisor `n - 1`), as measured. None for the Weibull (no such row
    /// in Origin) and for fewer than three numbers (Origin prints `--`).
    pub ks_plain: Option<(f64, f64)>,
    /// Origin's `K-S modified test` row: the statistic `max |i / n - F(x_i)|` against the fitted distribution and its
    /// p from the table of the family ([`GofP`]). None for the Weibull of equal numbers, where Origin shows none or
    /// one that hangs on the last bit of its scale.
    pub ks_modified: Option<(f64, GofP)>,
    /// Log-likelihood at [`DistFit::ml_params`].
    pub log_likelihood: f64,
    /// Akaike information criterion `2k - 2 ln L`, `k` the number of fitted parameters.
    pub aic: f64,
    /// Bayesian information criterion `k ln n - 2 ln L`.
    pub bic: f64,
    /// Kolmogorov-Smirnov distance between the sample and the fitted distribution function.
    pub ks_d: f64,
    /// P-value of that distance for a distribution known in advance (as `scipy.stats.kstest` gives it);
    /// parameters estimated from the same data make the true p-value smaller. Not in Origin's report, which has the
    /// p of `ks_plain`. Exact up to 1000 numbers
    /// (the matrix method); above that, and for a p-value below 1e-7 from 141 numbers on, the asymptotic
    /// series is used (see `normality::kolmogorov_cdf`).
    pub ks_p: f64,
    /// Anderson-Darling statistic `A2` against the fitted distribution; a number whose `F (1 - F)` is 0 adds
    /// nothing to it (measured: the 0 of an exponential fit). NaN where Origin shows `--`.
    pub ad: f64,
    /// P-value of `A2` by the family's approximation or table; None without `A2`.
    pub ad_p: Option<GofP>,
}

/// The numbers without the missing ones.
fn clean(data: &[f64]) -> Vec<f64> {
    data.iter().copied().filter(|x| !x.is_nan()).collect()
}

fn mean(v: &[f64]) -> f64 {
    v.iter().sum::<f64>() / v.len() as f64
}

/// Trigamma function (derivative of digamma) by the recurrence up to 8 and the asymptotic series.
fn trigamma(mut x: f64) -> f64 {
    if x.is_nan() || x <= 0.0 {
        return f64::NAN;
    }
    let mut acc = 0.0;
    while x < 8.0 {
        acc += 1.0 / (x * x);
        x += 1.0;
    }
    let i = 1.0 / x;
    let i2 = i * i;
    acc + i
        + 0.5 * i2
        + i * i2 * (1.0 / 6.0 - i2 * (1.0 / 30.0 - i2 * (1.0 / 42.0 - i2 * (1.0 / 30.0 - i2 * 5.0 / 66.0))))
}

/// `ln k - digamma(k)`; by its asymptotic series for a large `k`, where the difference of the two loses all digits.
fn ln_minus_digamma(k: f64) -> f64 {
    if k < 100.0 {
        return k.ln() - digamma(k);
    }
    let i = 1.0 / k;
    let i2 = i * i;
    i * 0.5 + i2 * (1.0 / 12.0 - i2 * (1.0 / 120.0 - i2 / 252.0))
}

/// `k trigamma(k) - 1`, by its asymptotic series for a large `k` for the same reason.
fn k_trigamma_minus_1(k: f64) -> f64 {
    if k < 100.0 {
        return k * trigamma(k) - 1.0;
    }
    let i = 1.0 / k;
    let i2 = i * i;
    i * (0.5 + i * (1.0 / 6.0 - i2 * (1.0 / 30.0 - i2 / 42.0)))
}

/// Maximum likelihood shape of the gamma distribution: solves `ln k - digamma(k) = ln(mean) - mean(ln x)`.
fn gamma_shape(s: f64) -> f64 {
    // Minka's starting value, then Newton on a function that is convex and decreasing in k.
    let mut k = (3.0 - s + ((s - 3.0).powi(2) + 24.0 * s).sqrt()) / (12.0 * s);
    for _ in 0..100 {
        if !(k.is_finite() && k > 0.0) {
            return f64::NAN;
        }
        let f = ln_minus_digamma(k) - s;
        let df = -k_trigamma_minus_1(k) / k;
        let next = (k - f / df).max(k / 4.0);
        let done = (next - k).abs() <= 1e-15 * k;
        k = next;
        if done {
            break;
        }
    }
    k
}

/// Maximum likelihood shape of the Weibull distribution (the root of an increasing function, by
/// bisection on the logarithm of the shape) and the scale, for data scaled by their maximum.
fn weibull_estimates(x: &[f64]) -> (f64, f64) {
    let xmax = x.iter().copied().fold(f64::MIN, f64::max);
    let l: Vec<f64> = x.iter().map(|v| (v / xmax).ln()).collect();
    let mean_l = mean(&l);
    let g = |c: f64| {
        let w: Vec<f64> = l.iter().map(|li| (c * li).exp()).collect();
        let sw: f64 = w.iter().sum();
        let swl: f64 = w.iter().zip(&l).map(|(w, li)| w * li).sum();
        swl / sw - 1.0 / c - mean_l
    };
    let (mut lo, mut hi) = (1.0_f64, 1.0_f64);
    while g(lo) > 0.0 && lo > 1e-12 {
        lo /= 2.0;
    }
    while g(hi) < 0.0 && hi < 1e12 {
        hi *= 2.0;
    }
    let (mut a, mut b) = (lo.ln(), hi.ln());
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if g(m.exp()) < 0.0 {
            a = m;
        } else {
            b = m;
        }
        if b - a < 1e-16 {
            break;
        }
    }
    let c = (0.5 * (a + b)).exp();
    let scale = xmax * (l.iter().map(|li| (c * li).exp()).sum::<f64>() / x.len() as f64).powf(1.0 / c);
    (c, scale)
}

/// Validates the data for `family` and returns the numbers.
fn prepared(family: Family, data: &[f64]) -> Result<Vec<f64>, FitError> {
    let x = clean(data);
    if x.len() < 2 {
        return Err(FitError::TooFew { needed: 2, have: x.len() });
    }
    if family.positive_only() {
        let bad = if family == Family::Exponential { x.iter().any(|v| *v < 0.0) } else { x.iter().any(|v| *v <= 0.0) };
        if bad || x.iter().any(|v| !v.is_finite()) {
            return Err(FitError::NotPositive(family));
        }
    }
    if x.iter().any(|v| !v.is_finite()) {
        return Err(FitError::NoSpread);
    }
    Ok(x)
}

/// From this shape on the gamma distribution is taken as normal by Wilson and Hilferty's cube root, which is then
/// good to about 1 / shape and, unlike the series of the incomplete gamma function, ends at once.
const GAMMA_NORMAL_SHAPE: f64 = 1e9;

/// `ln(mean) - mean(ln x)`, the statistic of the gamma likelihood. Zero or below for numbers that differ by rounding
/// only, which leaves no shape to fit.
fn gamma_statistic(x: &[f64]) -> f64 {
    mean(x).ln() - x.iter().map(|v| v.ln()).sum::<f64>() / x.len() as f64
}

/// Standard deviation about `m` with divisor `n`, scaled by the largest deviation so that squares neither
/// underflow nor overflow.
fn spread(v: &[f64], m: f64) -> f64 {
    let big = v.iter().map(|a| (a - m).abs()).fold(0.0_f64, f64::max);
    if big == 0.0 || !big.is_finite() {
        return big;
    }
    big * (v.iter().map(|a| ((a - m) / big).powi(2)).sum::<f64>() / v.len() as f64).sqrt()
}

/// The estimates if every one is finite and (except the mean of the normal and the log mean of the
/// lognormal) above zero, as the distribution needs them to be.
fn valid(family: Family, params: Vec<f64>) -> Result<Vec<f64>, FitError> {
    let free = match family {
        Family::Normal | Family::Lognormal => 1,
        _ => 0,
    };
    let ok = params.iter().enumerate().all(|(i, p)| p.is_finite() && (i < free || *p > 0.0));
    if ok { Ok(params) } else { Err(FitError::Degenerate(family)) }
}

/// The maximum likelihood estimates of `family` for the numbers of `data` (missing values are ignored).
pub fn estimate(family: Family, data: &[f64]) -> Result<Vec<f64>, FitError> {
    let x = prepared(family, data)?;
    match family {
        Family::Normal => {
            if flat(&x) {
                return Err(FitError::NoSpread);
            }
            let m = mean(&x);
            valid(family, vec![m, spread(&x, m)])
        }
        Family::Lognormal => {
            let l: Vec<f64> = x.iter().map(|v| v.ln()).collect();
            if flat(&x) || flat(&l) {
                return Err(FitError::NoSpread);
            }
            let m = mean(&l);
            valid(family, vec![m, spread(&l, m)])
        }
        Family::Exponential => {
            let m = mean(&x);
            if m > 0.0 { valid(family, vec![m]) } else { Err(FitError::NotPositive(family)) }
        }
        Family::Gamma => {
            if flat(&x) {
                return Err(FitError::NoSpread);
            }
            let m = mean(&x);
            let s = gamma_statistic(&x);
            if s.is_nan() {
                return Err(FitError::Degenerate(family));
            }
            // As Origin: any positive statistic is fitted, however small (numbers 1e6 +- 8 give a shape of 4e10).
            if s <= 0.0 {
                return Err(FitError::NoSpread);
            }
            let k = gamma_shape(s);
            if k.is_nan() {
                return Err(FitError::Degenerate(family));
            }
            valid(family, vec![k, m / k])
        }
        Family::Weibull => {
            if flat(&x) {
                return Err(FitError::NoSpread);
            }
            let (c, scale) = weibull_estimates(&x);
            valid(family, vec![c, scale])
        }
    }
}

/// `(F(x), 1 - F(x))` of the gamma distribution; NaN for parameters outside the domain (never a panic).
fn gamma_cdf_sf(shape: f64, scale: f64, x: f64) -> (f64, f64) {
    let z = x / scale;
    if z.is_nan() || shape.is_nan() || shape <= 0.0 || !shape.is_finite() || scale.is_nan() || scale <= 0.0 {
        return (f64::NAN, f64::NAN);
    }
    if z <= 0.0 {
        return (0.0, 1.0);
    }
    if z == f64::INFINITY {
        return (1.0, 0.0);
    }
    if shape >= GAMMA_NORMAL_SHAPE {
        let root = ((z - shape) / shape).ln_1p() / 3.0;
        let t = 3.0 * shape.sqrt() * (root.exp_m1() + 1.0 / (9.0 * shape));
        let n = Normal::new(0.0, 1.0).expect("standard normal");
        return (n.cdf(t), n.cdf(-t));
    }
    match checked_gamma_lr(shape, z) {
        Ok(p) => (p, 1.0 - p),
        Err(_) => (f64::NAN, f64::NAN),
    }
}

fn std_normal() -> Normal {
    Normal::new(0.0, 1.0).expect("standard normal")
}

/// Distribution function of the fitted distribution.
pub fn cdf(family: Family, params: &[f64], x: f64) -> f64 {
    // The standard normal at the standardized value; NaN (not a panic) for a SD that is not above zero.
    let normal = |mu: f64, sigma: f64, v: f64| if sigma > 0.0 { std_normal().cdf((v - mu) / sigma) } else { f64::NAN };
    match family {
        Family::Normal => normal(params[0], params[1], x),
        Family::Lognormal => {
            if x <= 0.0 {
                0.0
            } else {
                normal(params[0], params[1], x.ln())
            }
        }
        Family::Exponential => {
            if x <= 0.0 {
                0.0
            } else {
                -(-x / params[0]).exp_m1()
            }
        }
        Family::Weibull => {
            if x <= 0.0 {
                0.0
            } else {
                -(-(x / params[1]).powf(params[0])).exp_m1()
            }
        }
        Family::Gamma => {
            if x <= 0.0 {
                0.0
            } else {
                gamma_cdf_sf(params[0], params[1], x).0
            }
        }
    }
}

/// `1 - cdf`, to full precision in the upper tail too (the gamma only where the tail is not small).
pub fn sf(family: Family, params: &[f64], x: f64) -> f64 {
    match family {
        Family::Normal if params[1] > 0.0 => std_normal().sf((x - params[0]) / params[1]),
        Family::Lognormal if params[1] > 0.0 && x > 0.0 => std_normal().sf((x.ln() - params[0]) / params[1]),
        Family::Exponential if x > 0.0 => (-x / params[0]).exp(),
        Family::Weibull if x > 0.0 => (-(x / params[1]).powf(params[0])).exp(),
        _ => 1.0 - cdf(family, params, x),
    }
}

/// Log-likelihood of the numbers of `data` under the distribution.
pub fn log_likelihood(family: Family, params: &[f64], data: &[f64]) -> f64 {
    let half_ln_2pi = 0.5 * (2.0 * std::f64::consts::PI).ln();
    data.iter()
        .filter(|x| !x.is_nan())
        .map(|&x| match family {
            Family::Normal => -params[1].ln() - half_ln_2pi - 0.5 * ((x - params[0]) / params[1]).powi(2),
            Family::Lognormal => {
                -x.ln() - params[1].ln() - half_ln_2pi - 0.5 * ((x.ln() - params[0]) / params[1]).powi(2)
            }
            Family::Exponential => -params[0].ln() - x / params[0],
            Family::Gamma => {
                (params[0] - 1.0) * x.ln() - x / params[1] - ln_gamma(params[0]) - params[0] * params[1].ln()
            }
            Family::Weibull => {
                let (c, s) = (params[0], params[1]);
                c.ln() - s.ln() + (c - 1.0) * (x.ln() - s.ln()) - (x / s).powf(c)
            }
        })
        .sum()
}

/// Fits `family` to `data` as Origin's Distribution Fit does: the maximum likelihood estimates, with the sigma of the
/// normal and the lognormal divided by `n - 1`, and tests the fit (see [`DistFit`]).
pub fn fit(family: Family, data: &[f64]) -> Result<DistFit, FitError> {
    let mut x = clean(data);
    x.sort_by(|a, b| a.total_cmp(b));
    if let Some(flat) = fit_without_spread(family, &x) {
        return Ok(flat);
    }
    let ml_params = match family {
        // The mean and the spread are summed in the order of the data, as Origin sums them (measured), and equal
        // numbers whose mean does not round back to them keep that residue as their spread.
        Family::Normal | Family::Lognormal => {
            let v = location_values(family, &prepared(family, data)?);
            let m = mean(&v);
            valid(family, vec![m, spread(&v, m)])?
        }
        _ => estimate(family, data)?,
    };
    // Numbers that are all equal (their logarithms, for the lognormal) although their sigma is not 0.
    let all_equal = match family {
        Family::Normal => x.iter().all(|v| *v == x[0]),
        Family::Lognormal => x.iter().all(|v| v.ln() == x[0].ln()),
        _ => false,
    };
    let n = x.len();
    let nf = n as f64;
    let mut params = ml_params.clone();
    if matches!(family, Family::Normal | Family::Lognormal) {
        // The same sigma as `prob_plot_params`.
        params[1] *= (nf / (nf - 1.0)).sqrt();
    }
    if !params.iter().all(|p| p.is_finite()) {
        return Err(FitError::Degenerate(family));
    }
    // The likelihood is largest at the ML estimates, so the criteria are taken there (a sigma with n - 1 would
    // understate the likelihood of the normal families against the gamma and Weibull).
    let ll = log_likelihood(family, &ml_params, &x);
    let k = params.len() as f64;
    let ks_d = ks_distance_to(family, &params, &x);
    let ad = a_squared(family, &params, &x);
    if !(ll.is_finite() && ad.is_finite() && ks_d.is_finite()) {
        return Err(FitError::Degenerate(family));
    }
    let ks_p = (1.0 - kolmogorov_cdf(n, ks_d)).clamp(0.0, 1.0);
    // Origin's plain K-S row: needs three numbers; the gamma is tested against the method-of-moments gamma; no
    // row for the Weibull.
    let ks_plain = if n < 3 {
        None
    } else {
        match family {
            Family::Weibull => None,
            Family::Gamma => {
                let m = mean(&x);
                let var = x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (nf - 1.0);
                let mom = [m * m / var, var / m];
                let d = ks_distance_to(family, &mom, &x);
                d.is_finite().then(|| (d, origin_kolmogorov_smirnov_p(n, d)))
            }
            // Origin's row is a distance 0 with p 0 for equal numbers, whatever the sigma (measured).
            _ if all_equal => Some((0.0, 0.0)),
            _ => Some((ks_d, origin_kolmogorov_smirnov_p(n, ks_d))),
        }
    };
    let d_mod = ks_modified_distance(family, &params, &x);
    let ks_modified = Some((d_mod, ks_modified_p(family, n, d_mod)));
    let ad_p = Some(ad_p(family, n, ad, params[0]));
    let (se, limits) = confidence_limits(family, &params, &x).into_iter().unzip();
    Ok(DistFit {
        family,
        n,
        se,
        params,
        ml_params,
        limits,
        ks_plain,
        ks_modified,
        log_likelihood: ll,
        aic: 2.0 * k - 2.0 * ll,
        bic: k * nf.ln() - 2.0 * ll,
        ks_d,
        ks_p,
        ad,
        ad_p,
    })
}

/// Anderson-Darling's `A2` of the sorted numbers `x` against the distribution with `params`. The upper tail is
/// `1 - F` as rounded, and a term whose `F(x_i) (1 - F(x_(n+1-i)))` is 0 (or is no number) is left out, as
/// Origin does both (measured: a far value, where `F` rounds to 1, drops its whole term).
fn a_squared(family: Family, params: &[f64], x: &[f64]) -> f64 {
    let n = x.len();
    let mut sum = 0.0;
    for i in 0..n {
        let (low, high) = (x[i], x[n - 1 - i]);
        let (f, s) = (cdf(family, params, low), 1.0 - cdf(family, params, high));
        if f * s > 0.0 {
            sum += (2.0 * i as f64 + 1.0) * (f * s).ln();
        }
    }
    -(n as f64) - sum / n as f64
}

/// The statistic of the modified K-S test, `max |i / n - F(x_i)|`: the distance read at the top of each step
/// only (measured: it equals the plain D when that is the larger side). A `F` that is no number counts as 0.
fn ks_modified_distance(family: Family, params: &[f64], x: &[f64]) -> f64 {
    let nf = x.len() as f64;
    x.iter()
        .enumerate()
        .map(|(i, v)| {
            let f = cdf(family, params, *v);
            ((i as f64 + 1.0) / nf - if f.is_nan() { 0.0 } else { f }).abs()
        })
        .fold(0.0_f64, f64::max)
}

/// The values whose mean and sigma the normal and the lognormal fit: the numbers, or their logarithms.
fn location_values(family: Family, x: &[f64]) -> Vec<f64> {
    if family == Family::Lognormal { x.iter().map(|v| v.ln()).collect() } else { x.to_vec() }
}

/// What Origin reports where its sums leave no spread to fit (one number too). None for data the family does not
/// take and for numbers that have a spread: those that differ, and, for the normal and the lognormal, equal
/// numbers whose mean `sum / n` rounds away from them (0.1 seven times), which Origin fits with that residue as
/// sigma and tests like any other data.
fn fit_without_spread(family: Family, x: &[f64]) -> Option<DistFit> {
    let &first = x.first()?;
    let n = x.len();
    let taken = first.is_finite()
        && match family {
            Family::Normal => true,
            Family::Exponential => first >= 0.0,
            _ => first > 0.0,
        };
    if !taken || !x.iter().all(|v| v.is_finite() && (!family.positive_only() || *v >= 0.0)) {
        return None;
    }
    let equal = x.iter().all(|v| *v == first);
    match family {
        Family::Normal | Family::Lognormal => {
            if family == Family::Lognormal && x.iter().any(|v| *v <= 0.0) {
                return None;
            }
            let v = location_values(family, x);
            if v.iter().any(|a| *a != v[0]) {
                return None;
            }
            // A sum that overflows leaves no usable mean, and no residue either.
            let m = mean(&v);
            if m.is_finite() && m != v[0] {
                return None;
            }
        }
        Family::Gamma if !equal => {
            if x.iter().any(|v| *v <= 0.0) || gamma_statistic(x) > 0.0 {
                return None;
            }
        }
        _ if !equal => return None,
        _ => {}
    }
    // The Weibull of equal numbers: where the logarithms have a residue spread `s` (divisor n), Origin reports the
    // start of its iteration, shape `1.2 / s` and the number itself as scale (measured). Its test numbers there
    // depend on the last bit of that scale, which is not reproduced, so there are none.
    let weibull = || {
        let l: Vec<f64> = x.iter().map(|v| v.ln()).collect();
        let m = mean(&l);
        let s = (l.iter().map(|a| (a - m).powi(2)).sum::<f64>() / n as f64).sqrt();
        if s > 0.0 { vec![1.2 / s, first] } else { vec![f64::NAN; 2] }
    };
    let nan = f64::NAN;
    // The plain K-S row needs three numbers, and is a distance 0 with p 0 where no distribution is left.
    let zero_row = (n >= 3).then_some((0.0, 0.0));
    let (params, limits, ks_plain, stat, ad) = match family {
        Family::Normal | Family::Lognormal => {
            let mu = if family == Family::Normal { first } else { first.ln() };
            (vec![mu, 0.0], vec![(mu, mu), (nan, nan)], zero_row, 0.0, nan)
        }
        Family::Exponential if first == 0.0 => (vec![0.0], vec![(nan, nan)], zero_row, 1.0, nan),
        Family::Exponential => {
            let p = vec![first];
            let d = ks_distance_to(family, &p, x);
            let (_, limits) = confidence_limits(family, &p, x).into_iter().unzip::<_, _, Vec<_>, _>();
            let plain = (n >= 3).then(|| (d, origin_kolmogorov_smirnov_p(n, d)));
            let stat = ks_modified_distance(family, &p, x);
            let ad = a_squared(family, &p, x);
            (p, limits, plain, stat, ad)
        }
        // Every term of A2 is left out.
        Family::Gamma => (vec![nan; 2], vec![(nan, nan); 2], zero_row, 1.0, -(n as f64)),
        Family::Weibull => (weibull(), vec![(nan, nan); 2], None, nan, nan),
    };
    // The standard errors belong to the limits: 0 for limits that are the estimate itself.
    let se = match family {
        Family::Exponential => confidence_limits(family, &params, x).into_iter().map(|(se, _)| se).collect(),
        _ => limits.iter().map(|(lo, hi)| if lo == hi { 0.0 } else { nan }).collect(),
    };
    Some(DistFit {
        family,
        n,
        se,
        ml_params: params.clone(),
        limits,
        ks_plain,
        ks_modified: (!stat.is_nan()).then(|| (stat, ks_modified_p(family, n, stat))),
        log_likelihood: nan,
        aic: nan,
        bic: nan,
        ks_d: stat,
        ks_p: nan,
        ad,
        ad_p: (!ad.is_nan()).then(|| ad_p(family, n, ad, params[0])),
        params,
    })
}

/// The Kolmogorov-Smirnov distance of the sorted numbers `x` to the distribution with `params`.
fn ks_distance_to(family: Family, params: &[f64], x: &[f64]) -> f64 {
    let nf = x.len() as f64;
    let mut d: f64 = 0.0;
    for (i, v) in x.iter().enumerate() {
        let f = cdf(family, params, *v);
        d = d.max((i as f64 + 1.0) / nf - f).max(f - i as f64 / nf);
    }
    d
}

/// The standard errors of `ln k` and `ln theta` of a gamma fit: the pseudo-inverse of the information matrix
/// `n [[trigamma(k), 1/theta], [1/theta, k/theta^2]]` (observed = expected here). As Origin does (measured), the
/// smaller eigenvalue is dropped when it is at most `2 eps` times the larger one. That happens for a large shape
/// (from about 1000 to 300000, by the size of the numbers) and for very small or very large numbers: the errors of
/// the parameter the larger eigenvalue belongs to then are those of a one-parameter fit, the other's nearly 0.
fn gamma_log_errors(k: f64, th: f64, n: f64) -> (f64, f64) {
    let t1 = trigamma(k);
    let det = k_trigamma_minus_1(k);
    // The eigenvalues of the matrix times theta^2, which has the same ratio and does not overflow for a small theta.
    let (a, b, c) = (t1 * th * th, th, k);
    let big = 0.5 * (a + c + (a - c).hypot(2.0 * b));
    if !big.is_finite() {
        return (1.0 / (k * (n * t1).sqrt()), 0.0);
    }
    if (th / big).powi(2) * det > 2.0 * f64::EPSILON {
        return ((1.0 / (n * k * det)).sqrt(), (t1 / (n * det)).sqrt());
    }
    // The eigenvector of the larger eigenvalue.
    let (u, v) = if a >= c { (big - c, b) } else { (b, big - a) };
    let len = u.hypot(v);
    ((u / len).abs() * th / (k * (n * big).sqrt()), (v / len).abs() / (n * big).sqrt())
}

/// The standard error and the 95 % limits of every parameter, in the order of `p` (the limits measured against Origin,
/// see [`DistFit::limits`]).
fn confidence_limits(family: Family, p: &[f64], x: &[f64]) -> Vec<(f64, (f64, f64))> {
    let n = x.len() as f64;
    // z of a two-sided 95 % interval: the normal quantile, 1.959963984540054 (Origin's limits fit this, not 1.96).
    let z = 1.959_963_984_540_054;
    let nan = (f64::NAN, (f64::NAN, f64::NAN));
    let on_log = |est: f64, se_log: f64| (est * se_log, (est * (-z * se_log).exp(), est * (z * se_log).exp()));
    match family {
        Family::Normal | Family::Lognormal => {
            // Wald limits from the observed information of (mu, sigma) at the reported estimates. For numbers with
            // a spread, `sum (v - mu)` is 0 and these are `mu +- z s / sqrt(n)` and `s exp(+-z / sqrt(2n - 3))`; for a
            // residue sigma it is not, the matrix is no longer positive and Origin's sigma limits are sigma itself.
            let (m, s) = (p[0], p[1]);
            let (mut first, mut second) = (0.0, 0.0);
            for v in location_values(family, x) {
                first += (v - m) / s;
                second += ((v - m) / s).powi(2);
            }
            let (imm, ims, iss) = (n, 2.0 * first, 3.0 * second - n);
            let det = imm * iss - ims * ims;
            let (se_m, se_log_s) =
                if det > 0.0 { (s * (iss / det).sqrt(), (imm / det).sqrt()) } else { (s / n.sqrt(), 0.0) };
            let sigma = if 2.0 * n - 3.0 > 0.0 { on_log(s, se_log_s) } else { nan };
            vec![(se_m, (m - z * se_m, m + z * se_m)), sigma]
        }
        Family::Exponential => vec![on_log(p[0], 1.0 / n.sqrt())],
        Family::Gamma => {
            let (k, th) = (p[0], p[1]);
            let (se_log_k, se_log_th) = gamma_log_errors(k, th, n);
            vec![on_log(k, se_log_k), on_log(th, se_log_th)]
        }
        Family::Weibull => {
            // Observed information of (scale a, shape b); Wald limits on the logarithm of each parameter. `p` is
            // in the order of `estimate`: shape first.
            let (b, a) = (p[0], p[1]);
            let (mut su, mut sul, mut sul2) = (0.0, 0.0, 0.0);
            for v in x {
                let l = (v / a).ln();
                let u = (b * l).exp();
                su += u;
                sul += u * l;
                sul2 += u * l * l;
            }
            let haa = b / (a * a) * (n - (b + 1.0) * su);
            let hab = (su - n + b * sul) / a;
            let hbb = -n / (b * b) - sul2;
            // Covariance = inverse of -H.
            let (iaa, iab, ibb) = (-haa, -hab, -hbb);
            let det = iaa * ibb - iab * iab;
            if det > 0.0 && iaa > 0.0 && ibb > 0.0 {
                let (var_a, var_b) = (ibb / det, iaa / det);
                vec![on_log(b, var_b.sqrt() / b), on_log(a, var_a.sqrt() / a)]
            } else {
                vec![nan; 2]
            }
        }
    }
}

// ----- probability plots -----------------------------------------------------------------------------------

/// Quantile of the standard form of the family (location 0, scale 1) at probability `p`; `shape` is the
/// sigma of the lognormal, the shape of the gamma and of the Weibull family, and is not used by the others.
pub fn standard_quantile(family: Family, shape: f64, p: f64) -> f64 {
    match family {
        Family::Normal => Normal::new(0.0, 1.0).expect("standard normal").inverse_cdf(p),
        Family::Lognormal => (shape * Normal::new(0.0, 1.0).expect("standard normal").inverse_cdf(p)).exp(),
        Family::Exponential => -(-p).ln_1p(),
        Family::Gamma => gamma_quantile(shape, p),
        Family::Weibull => (-(-p).ln_1p()).powf(1.0 / shape),
    }
}

/// Quantile of the standard gamma distribution (scale 1). statrs' `inverse_cdf` cannot go below about 9e-10, so
/// for a small shape and a small `p` the answer is found here by bisection on `ln x`, with the lower-tail
/// series `p ~ x^a / Gamma(a + 1)` as the starting bracket.
pub(crate) fn gamma_quantile(shape: f64, p: f64) -> f64 {
    if shape >= GAMMA_NORMAL_SHAPE && p > 0.0 && p < 1.0 {
        // The inverse of what `gamma_cdf_sf` does there; the search below would take seconds.
        let root = std_normal().inverse_cdf(p) / (3.0 * shape.sqrt()) - 1.0 / (9.0 * shape);
        return shape + shape * (3.0 * root.ln_1p()).exp_m1();
    }
    let dist = Gamma::new(shape, 1.0).expect("positive shape");
    let x0 = dist.inverse_cdf(p);
    let accurate = |x: f64| {
        let f = gamma_cdf_sf(shape, 1.0, x).0;
        (f - p).abs() <= 1e-9 * p
    };
    if !(p > 0.0 && p < 1.0) || (x0.is_finite() && x0 > 1e-6 && accurate(x0)) {
        return x0;
    }
    // Bisection on t = ln x: F is increasing in t. The lower bound is the smallest normal number.
    let (mut lo, mut hi) = (-745.0_f64, 5.0 + (1.0 / shape).max(1.0) * 50.0);
    if gamma_cdf_sf(shape, 1.0, lo.exp()).0 >= p {
        // below the range of f64 numbers: the tail series, which underflows to 0
        return ((p.ln() + ln_gamma(shape + 1.0)) / shape).exp();
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if gamma_cdf_sf(shape, 1.0, mid.exp()).0 < p {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-14 {
            break;
        }
    }
    (0.5 * (lo + hi)).exp()
}

/// How the plotting positions (the cumulative probability of the i-th of n ordered values) are
/// estimated. Origin 2016's `plot_prob` offers Blom (its default), Benard, Hazen, Van der Waerden and
/// Kaplan-Meier, with these formulas (measured by T308); `scipy.stats.probplot` uses Filliben's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scores {
    /// Filliben's medians of the uniform order statistics ([`plotting_positions`]).
    #[default]
    Filliben,
    /// `(i - 3/8) / (n + 1/4)`.
    Blom,
    /// Benard's median ranks, `(i - 0.3) / (n + 0.4)`.
    Benard,
    /// `(i - 1/2) / n`.
    Hazen,
    /// `i / (n + 1)`.
    VanDerWaerden,
    /// `i / n` (the last value is at 100 %, off a probability axis).
    KaplanMeier,
}

impl Scores {
    pub const ALL: [Scores; 6] =
        [Scores::Filliben, Scores::Blom, Scores::Benard, Scores::Hazen, Scores::VanDerWaerden, Scores::KaplanMeier];

    pub fn name(self) -> &'static str {
        match self {
            Scores::Filliben => "Filliben",
            Scores::Blom => "Blom",
            Scores::Benard => "Benard",
            Scores::Hazen => "Hazen",
            Scores::VanDerWaerden => "Van der Waerden",
            Scores::KaplanMeier => "Kaplan-Meier",
        }
    }

    /// The plotting positions of `n` ordered values, between 0 and 1.
    pub fn positions(self, n: usize) -> Vec<f64> {
        let nf = n as f64;
        let at = |a: f64, b: f64| (1..=n).map(|i| (i as f64 - a) / (nf + b)).collect();
        match self {
            Scores::Filliben => plotting_positions(n),
            Scores::Blom => at(0.375, 0.25),
            Scores::Benard => at(0.3, 0.4),
            Scores::Hazen => at(0.5, 0.0),
            Scores::VanDerWaerden => at(0.0, 1.0),
            Scores::KaplanMeier => at(0.0, 0.0),
        }
    }
}

/// Filliben's estimate of the medians of the uniform order statistics, as `scipy.stats.probplot` uses
/// them as plotting positions.
pub fn plotting_positions(n: usize) -> Vec<f64> {
    let nf = n as f64;
    let mut v: Vec<f64> = (1..=n).map(|i| (i as f64 - 0.3175) / (nf + 0.365)).collect();
    if n >= 2 {
        let last = 0.5_f64.powf(1.0 / nf);
        v[0] = 1.0 - last;
        v[n - 1] = last;
    }
    v
}

/// The quantile pairs of a probability plot and the least-squares line through them.
#[derive(Debug, Clone, PartialEq)]
pub struct ProbPlot {
    pub family: Family,
    /// The shape that fixed the theoretical quantiles (the fitted sigma, gamma or Weibull shape), if the
    /// family has one.
    pub shape: Option<f64>,
    /// Theoretical quantiles of the standard form at the plotting positions.
    pub theoretical: Vec<f64>,
    /// The numbers of the data in ascending order.
    pub ordered: Vec<f64>,
    /// The plotting positions (between 0 and 1).
    pub positions: Vec<f64>,
    /// Least-squares line `ordered = slope * theoretical + intercept` and its correlation coefficient:
    /// slope and intercept estimate the scale and the location.
    pub slope: f64,
    pub intercept: f64,
    pub r: f64,
}

/// The quantile-quantile pairs of `data` against `family`. A family with a shape takes the shape fitted by
/// maximum likelihood unless `shape` is given. Missing values are ignored; two numbers are the least.
pub fn probplot(family: Family, data: &[f64], shape: Option<f64>) -> Result<ProbPlot, FitError> {
    probplot_with(family, data, shape, Scores::Filliben)
}

/// [`probplot`] with the plotting positions of `scores`.
pub fn probplot_with(family: Family, data: &[f64], shape: Option<f64>, scores: Scores) -> Result<ProbPlot, FitError> {
    let shape = match family {
        Family::Normal | Family::Exponential => None,
        _ => Some(match shape {
            Some(s) => s,
            None => {
                let p = estimate(family, data)?;
                if family == Family::Lognormal { p[1] } else { p[0] }
            }
        }),
    };
    let mut ordered = prepared(family, data)?;
    ordered.sort_by(|a, b| a.total_cmp(b));
    let n = ordered.len();
    let positions = scores.positions(n);
    let theoretical: Vec<f64> = positions.iter().map(|&p| standard_quantile(family, shape.unwrap_or(1.0), p)).collect();
    // The line goes through the points with a finite quantile (Kaplan-Meier puts the last at 100 %).
    let (tx, ty): (Vec<f64>, Vec<f64>) =
        theoretical.iter().zip(&ordered).filter(|(a, _)| a.is_finite()).map(|(a, b)| (*a, *b)).unzip();
    let (mx, my) = (mean(&tx), mean(&ty));
    let sxx: f64 = tx.iter().map(|a| (a - mx).powi(2)).sum();
    let syy: f64 = ty.iter().map(|b| (b - my).powi(2)).sum();
    let sxy: f64 = tx.iter().zip(&ty).map(|(a, b)| (a - mx) * (b - my)).sum();
    let slope = sxy / sxx;
    Ok(ProbPlot {
        family,
        shape,
        theoretical,
        ordered,
        positions,
        slope,
        intercept: my - slope * mx,
        r: if syy > 0.0 { sxy / (sxx * syy).sqrt() } else { f64::NAN },
    })
}

// ----- Origin's probability plot (T308) -----------------------------------------------------------------

/// The percents at which Origin 2016's `plot_prob` gives its confidence band (measured).
pub const BAND_PERCENTS: [f64; 27] = [
    1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0, 10.0, 20.0, 30.0, 40.0, 50.0, 60.0, 70.0, 80.0, 90.0, 91.0, 92.0,
    93.0, 94.0, 95.0, 96.0, 97.0, 98.0, 99.0,
];

/// The estimates Origin 2016's probability plot uses (measured by T308): the maximum likelihood ones
/// of [`estimate`], except that the SD of the normal and the log SD of the lognormal divide by `n - 1`.
pub fn prob_plot_params(family: Family, data: &[f64]) -> Result<Vec<f64>, FitError> {
    let mut p = estimate(family, data)?;
    if matches!(family, Family::Normal | Family::Lognormal) {
        let n = prepared(family, data)?.len() as f64;
        p[1] *= (n / (n - 1.0)).sqrt();
    }
    Ok(p)
}

/// The quantile of `family` with `params` (in the order of [`DistFit::params`]) at probability `p`.
pub fn quantile(family: Family, params: &[f64], p: f64) -> f64 {
    match family {
        Family::Normal => params[0] + params[1] * standard_quantile(Family::Normal, 1.0, p),
        Family::Lognormal => (params[0] + params[1] * standard_quantile(Family::Normal, 1.0, p)).exp(),
        Family::Exponential => params[0] * standard_quantile(family, 1.0, p),
        Family::Gamma | Family::Weibull => params[1] * standard_quantile(family, params[0], p),
    }
}

/// Origin 2016's confidence band of a probability plot (measured exactly by T308): the lower and upper
/// quantile at each of [`BAND_PERCENTS`], for `params` from [`prob_plot_params`] of `data`, with `k` the
/// normal quantile of `(1 + level) / 2` and `z` that of the percent:
///
/// - normal: `mu + z sigma -+ k sigma sqrt(1 / n + z^2 / (2 n - 3))`; lognormal the same on the log scale;
/// - exponential: the quantile times `exp(-+ k / sqrt(n))`;
/// - Weibull: on the log scale, `ln q -+ k sqrt(Var(ln q))`, the variance of `ln(scale) + w / shape`
///   (`w = ln(-ln(1 - p))`) from the inverse of the observed information of the log-likelihood in
///   `ln(scale)` and `1 / shape`;
/// - gamma: on the log scale, the variance of `ln q` by the delta method from the inverse of the expected
///   (Fisher) information `n [[trigamma(shape), 1 / scale], [1 / scale, shape / scale^2]]`.
///
/// `None` for a level outside (0, 1) or data the family cannot take.
pub fn confidence_band(family: Family, params: &[f64], data: &[f64], level: f64) -> Option<(Vec<f64>, Vec<f64>)> {
    let half = band_half_width(family, params, data, level)?;
    let (mut lower, mut upper) = (Vec::new(), Vec::new());
    for pct in BAND_PERCENTS {
        let p = pct / 100.0;
        let (lo, hi) = around(family, quantile(family, params, p), half(p));
        lower.push(lo);
        upper.push(hi);
    }
    lower.iter().chain(&upper).all(|v| v.is_finite()).then_some((lower, upper))
}

/// `q -+ h`, on the log scale for all families but the normal.
fn around(family: Family, q: f64, h: f64) -> (f64, f64) {
    if family == Family::Normal { (q - h, q + h) } else { ((q.ln() - h).exp(), (q.ln() + h).exp()) }
}

/// The band of Origin 2016's Q-Q plot (measured by T311): round the line `y = x` at each of `xs`, the
/// band of [`confidence_band`] at the probability `p = F(x)` of the fitted distribution, so that a point
/// on the line is the quantile it is compared with. Values the family cannot reach (`F(x)` 0 or 1) give
/// NaN.
pub fn qq_band(family: Family, params: &[f64], data: &[f64], level: f64, xs: &[f64]) -> Option<(Vec<f64>, Vec<f64>)> {
    let half = band_half_width(family, params, data, level)?;
    Some(
        xs.iter()
            .map(|&x| {
                let p = cdf(family, params, x);
                if p > 0.0 && p < 1.0 { around(family, x, half(p)) } else { (f64::NAN, f64::NAN) }
            })
            .unzip(),
    )
}

/// The half-width of Origin's band at probability `p` (see [`confidence_band`]), on the log scale for
/// all families but the normal.
#[allow(clippy::type_complexity)]
fn band_half_width(family: Family, params: &[f64], data: &[f64], level: f64) -> Option<Box<dyn Fn(f64) -> f64>> {
    if !(level > 0.0 && level < 1.0) {
        return None;
    }
    let x = prepared(family, data).ok()?;
    let n = x.len() as f64;
    let z_of = |p: f64| standard_quantile(Family::Normal, 1.0, p);
    let k = z_of((1.0 + level) / 2.0);
    // The half-width of the band on the scale of the quantile (the log scale for all but the normal).
    let half: Box<dyn Fn(f64) -> f64> = match family {
        Family::Normal | Family::Lognormal => {
            let sigma = params[1];
            Box::new(move |p| {
                let z = z_of(p);
                k * sigma * (1.0 / n + z * z / (2.0 * n - 3.0)).sqrt()
            })
        }
        Family::Exponential => Box::new(move |_| k / n.sqrt()),
        Family::Weibull => {
            let (u, b) = (params[1].ln(), 1.0 / params[0]);
            let (mut juu, mut jub, mut jbb) = (0.0, 0.0, 0.0);
            for v in &x {
                let e = (v.ln() - u) / b;
                let t = e.exp();
                juu += t;
                jub += t - 1.0 + t * e;
                jbb -= 1.0 + 2.0 * e - 2.0 * e * t - e * e * t;
            }
            let (juu, jub, jbb) = (juu / (b * b), jub / (b * b), jbb / (b * b));
            let det = juu * jbb - jub * jub;
            let (vuu, vub, vbb) = (jbb / det, -jub / det, juu / det);
            Box::new(move |p| {
                let w = (-(-p).ln_1p()).ln();
                k * (vuu + 2.0 * w * vub + w * w * vbb).sqrt()
            })
        }
        Family::Gamma => {
            let (a, theta) = (params[0], params[1]);
            // The inverse of n [[trigamma(a), 1/theta], [1/theta, a/theta^2]].
            let (i11, i12, i22) = (n * trigamma(a), n / theta, n * a / (theta * theta));
            let det = i11 * i22 - i12 * i12;
            let (v11, v12, v22) = (i22 / det, -i12 / det, i11 / det);
            Box::new(move |p| {
                // d ln q / d a at a fixed p: -(dF/da) / (f(q) q), on the standard form (scale 1).
                let q = gamma_quantile(a, p);
                if a >= GAMMA_NORMAL_SHAPE {
                    // q = a + z sqrt(a), so d ln q / d a = (1 + z / (2 sqrt(a))) / q: the density below would
                    // be a difference of huge numbers.
                    let ga = (1.0 + (q - a) / (2.0 * a)) / q;
                    let gt = 1.0 / theta;
                    return k * (ga * ga * v11 + 2.0 * ga * gt * v12 + gt * gt * v22).max(0.0).sqrt();
                }
                let h = 1e-5 * a.max(1e-3);
                let dfda = (gamma_cdf_sf(a + h, 1.0, q).0 - gamma_cdf_sf(a - h, 1.0, q).0) / (2.0 * h);
                let density_times_q = (a * q.ln() - q - ln_gamma(a)).exp();
                let ga = -dfda / density_times_q;
                let gt = 1.0 / theta;
                k * (ga * ga * v11 + 2.0 * ga * gt * v12 + gt * gt * v22).sqrt()
            })
        }
    };
    Some(half)
}

/// The ends of Origin 2016's Q-Q reference line `y = x` (measured by T311): the lowest and highest
/// expected value rounded out to the step of 1, 2 or 5 times a power of ten nearest a seventh of their
/// range (3.85 gives 0.5, 5.6 gives 1, 11.7 gives 2, 384.6 gives 50).
pub fn qq_line_ends(expected: &[f64]) -> (f64, f64) {
    let (lo, hi) = expected
        .iter()
        .filter(|v| v.is_finite())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
    let raw = (hi - lo) / 7.0;
    if !(raw.is_finite() && raw > 0.0) {
        return (lo, hi);
    }
    let pow = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 5.0, 10.0]
        .iter()
        .map(|m| m * pow)
        .min_by(|a, b| (a / raw).ln().abs().total_cmp(&(b / raw).ln().abs()))
        .unwrap_or(pow);
    // A small tolerance keeps an end that is already a multiple from moving a step.
    let snap = |v: f64, up: bool| {
        let r = v / step;
        let k = if up { (r - 1e-9).ceil() } else { (r + 1e-9).floor() };
        k * step
    };
    (snap(lo, false), snap(hi, true))
}

#[cfg(test)]
mod score_tests {
    use super::*;

    #[test]
    fn plotting_position_scores() {
        let close = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-12);
        assert!(close(&Scores::Blom.positions(4), &[0.625 / 4.25, 1.625 / 4.25, 2.625 / 4.25, 3.625 / 4.25]));
        assert!(close(&Scores::Benard.positions(3), &[0.7 / 3.4, 1.7 / 3.4, 2.7 / 3.4]));
        assert!(close(&Scores::Hazen.positions(2), &[0.25, 0.75]));
        assert!(close(&Scores::VanDerWaerden.positions(3), &[0.25, 0.5, 0.75]));
        assert_eq!(Scores::Filliben.positions(5), plotting_positions(5));
        let data = [3.0, 1.0, 2.0, 5.0, 4.0];
        let blom = probplot_with(Family::Normal, &data, None, Scores::Blom).unwrap();
        assert_eq!(blom.positions, Scores::Blom.positions(5));
        assert_eq!(probplot(Family::Normal, &data, None).unwrap().positions, plotting_positions(5));
    }

    /// Nearly equal numbers give a huge gamma shape. The quantiles there used to take seconds each.
    #[test]
    fn gamma_quantiles_of_a_huge_shape_are_exact_and_quick() {
        let start = std::time::Instant::now();
        for shape in [1e4, 1e6, 1e8, 9e8, 1e9, 1e12, 1e15] {
            for p in [1e-6, 0.01, 0.3, 0.5, 0.9, 0.999999] {
                let q = gamma_quantile(shape, p);
                let (back, _) = gamma_cdf_sf(shape, 1.0, q);
                // A step of one unit in the last place of q moves p by about eps * sqrt(shape). Below the switch
                // to the cube root the function itself loses digits: it subtracts terms of size shape * ln(shape).
                let lost = if shape < GAMMA_NORMAL_SHAPE { f64::EPSILON * shape * shape.ln() } else { 0.0 };
                let tolerance = (1e-8 + lost) * p + 4.0 * f64::EPSILON * shape.sqrt();
                assert!((back - p).abs() < tolerance, "shape {shape}, p {p}: {back}");
            }
        }
        assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
    }
}

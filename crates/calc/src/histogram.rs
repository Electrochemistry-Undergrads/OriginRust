//! The numbers behind the Data and Distribution tabs of a histogram plot (graphing spec 14.37): bins on a
//! linear or logarithmic scale, and the distribution curves laid over the bars.
//!
//! OriginLab's help says a curve is not fitted: Origin "estimates the data mean" and overlays the curve so
//! that the means coincide, taking the standard deviation into account for two parameters. It gives no
//! formulas, so the estimators of the curves other than normal and lognormal are Argos's choice:
//!
//! | curve | parameters | estimate |
//! |---|---|---|
//! | Normal, Lognormal | mean, SD (of ln x) | maximum likelihood ([`crate::distfit::estimate`]) |
//! | Weibull | shape k, scale lambda | the mean and sample SD (n - 1) of the data |
//! | Exponential | mean | the mean |
//! | Gamma | shape a, scale b | the mean and sample SD: `a = m^2/s^2`, `b = s^2/m` |
//! | Laplace | location mu, scale b | `mu = m`, `b = s / sqrt 2` |
//! | Lorentz | location x0, scale gamma | the median and half the interquartile range (it has no mean) |
//! | Poisson | lambda | the mean |
//! | Binomial | number of trials N, p | `N` = the largest value rounded, `p = m / N` |

use crate::distfit::{self, Family};
use crate::freq::{BinSize, FreqOptions, auto_bin_range, auto_bin_size, freq_counts};
use crate::stats::quantile_origin;
use statrs::function::gamma::ln_gamma;

/// The largest number of bins of a histogram plot.
pub const MAX_BINS: usize = 10_000;

/// The bins of a histogram: `counts[i]` values are in `edges[i] <= x < edges[i + 1]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Bins {
    pub edges: Vec<f64>,
    pub counts: Vec<usize>,
    /// The width of every bin: in data units on a linear scale, in units of the logarithm otherwise.
    pub step: f64,
    /// The number of values the bins were made for (on a logarithmic scale those above zero). The base of
    /// relative frequency and density; larger than the sum of `counts` when the range leaves values out.
    pub total: usize,
}

impl Bins {
    pub fn width(&self, i: usize) -> f64 {
        self.edges[i + 1] - self.edges[i]
    }
}

/// The bins of `values`. With `log_base` the bins are equal in the logarithm to that base: values not above zero
/// are left out, `min` and `max` are data values and a [`BinSize::Width`] is a step of the logarithm. A number of
/// bins with a limit left out divides the automatic range. `None` without a usable value, range or size, and for
/// more than [`MAX_BINS`] bins.
pub fn bins(values: &[f64], log_base: Option<f64>, size: BinSize, min: Option<f64>, max: Option<f64>) -> Option<Bins> {
    let to = |v: f64| match log_base {
        None => v,
        Some(b) if b == 10.0 => v.log10(),
        Some(b) if b == 2.0 => v.log2(),
        Some(b) => v.ln() / b.ln(),
    };
    let t: Vec<f64> =
        values.iter().copied().filter(|v| v.is_finite() && (log_base.is_none() || *v > 0.0)).map(to).collect();
    if t.is_empty() {
        return None;
    }
    let limit = |v: Option<f64>| v.filter(|v| v.is_finite() && (log_base.is_none() || *v > 0.0)).map(to);
    let (mut lo, mut hi) = (limit(min), limit(max));
    let (dmin, dmax) = t.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
    let size = match size {
        BinSize::Count(c) => {
            if c == 0 || c > MAX_BINS {
                return None;
            }
            if lo.is_none() || hi.is_none() {
                let inc = auto_bin_size(t.len(), lo.unwrap_or(dmin), hi.unwrap_or(dmax));
                let (first, last) = auto_bin_range(dmin, dmax, inc);
                (lo, hi) = (lo.or(Some(first)), hi.or(Some(last)));
            }
            BinSize::Count(c)
        }
        BinSize::Width(w) => {
            let span = hi.unwrap_or(dmax) - lo.unwrap_or(dmin);
            if !(w > 0.0 && w.is_finite()) || span / w > MAX_BINS as f64 {
                return None;
            }
            BinSize::Width(w)
        }
        BinSize::Auto => BinSize::Auto,
    };
    let f = freq_counts(&t, &FreqOptions { min: lo, max: hi, size, below: false, above: false })?;
    let back = |v: f64| match log_base {
        None => v,
        Some(b) => b.powf(v),
    };
    let edges: Vec<f64> = std::iter::once(f.bin_start).chain(f.rows.iter().map(|r| r.end)).map(back).collect();
    let usable = edges.windows(2).all(|w| w[0].is_finite() && w[1].is_finite() && w[1] > w[0]);
    usable.then(|| Bins { counts: f.rows.iter().map(|r| r.count).collect(), edges, step: f.bin_size, total: t.len() })
}

/// A distribution with parameters that can be laid over a histogram.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve {
    Normal,
    Lognormal,
    Weibull,
    Exponential,
    Gamma,
    Laplace,
    Lorentz,
    Poisson,
    Binomial,
}

impl Curve {
    /// The parameters' names, as Origin's Distribution tab has them.
    pub fn param_names(self) -> &'static [&'static str] {
        match self {
            Curve::Normal => &["Mean", "SD"],
            Curve::Lognormal => &["Location mu", "Scale sigma"],
            Curve::Weibull => &["Shape k", "Scale lambda"],
            Curve::Exponential => &["Mean"],
            Curve::Gamma => &["Shape a", "Scale b"],
            Curve::Laplace => &["Location mu", "Scale b"],
            Curve::Lorentz => &["Location x0", "Scale gamma"],
            Curve::Poisson => &["lambda"],
            Curve::Binomial => &["Number of Trials", "p"],
        }
    }

    /// True for a distribution over the whole numbers, drawn at those.
    pub fn is_discrete(self) -> bool {
        matches!(self, Curve::Poisson | Curve::Binomial)
    }

    fn family(self) -> Option<Family> {
        match self {
            Curve::Normal => Some(Family::Normal),
            Curve::Lognormal => Some(Family::Lognormal),
            Curve::Weibull => Some(Family::Weibull),
            Curve::Exponential => Some(Family::Exponential),
            Curve::Gamma => Some(Family::Gamma),
            _ => None,
        }
    }

    /// True if `v` can be the parameter `index`.
    pub fn accepts(self, index: usize, v: f64) -> bool {
        if !v.is_finite() {
            return false;
        }
        match (self, index) {
            (Curve::Normal | Curve::Lognormal | Curve::Laplace | Curve::Lorentz, 0) => true,
            (Curve::Binomial, 0) => v >= 1.0 && v.fract() == 0.0 && v <= 1e9,
            (Curve::Binomial, 1) => (0.0..=1.0).contains(&v),
            _ => v > 0.0,
        }
    }

    /// The parameters of the curve over `values`: those `given`, the others estimated from the values.
    /// `None` when an estimate that is needed does not exist (the distribution does not suit the values).
    pub fn params(self, values: &[f64], given: [Option<f64>; 2]) -> Option<Vec<f64>> {
        let count = self.param_names().len();
        if (0..count).any(|i| given[i].is_some_and(|v| !self.accepts(i, v))) {
            return None;
        }
        if (0..count).all(|i| given[i].is_some()) {
            return Some(given.iter().flatten().copied().take(count).collect());
        }
        let x: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
        if x.is_empty() {
            return None;
        }
        // Binomial: p matches the mean for the number of trials in use.
        if self == Curve::Binomial {
            if x.iter().any(|v| *v < 0.0) {
                return None;
            }
            let n = given[0].unwrap_or_else(|| x.iter().fold(0.0f64, |a, &b| a.max(b)).round());
            if !self.accepts(0, n) {
                return None;
            }
            let p = given[1].unwrap_or(mean(&x) / n);
            return self.accepts(1, p).then(|| vec![n, p]);
        }
        let auto = self.estimate(&x)?;
        let out: Vec<f64> = (0..count).map(|i| given[i].unwrap_or(auto[i])).collect();
        out.iter().enumerate().all(|(i, &v)| self.accepts(i, v)).then_some(out)
    }

    fn estimate(self, x: &[f64]) -> Option<Vec<f64>> {
        let m = mean(x);
        let sd = || {
            let s = (x.iter().map(|v| (v - m).powi(2)).sum::<f64>() / (x.len() as f64 - 1.0)).sqrt();
            (s.is_finite() && s > 0.0 && !crate::util::flat(x)).then_some(s)
        };
        match self {
            Curve::Normal => distfit::estimate(Family::Normal, x).ok(),
            Curve::Lognormal => distfit::estimate(Family::Lognormal, x).ok(),
            Curve::Exponential => distfit::estimate(Family::Exponential, x).ok(),
            Curve::Poisson => (x.iter().all(|v| *v >= 0.0) && m > 0.0).then(|| vec![m]),
            Curve::Gamma => {
                let r = sd()? / m;
                (x.iter().all(|v| *v > 0.0)).then(|| vec![1.0 / (r * r), m * r * r])
            }
            Curve::Weibull => {
                let r = sd()? / m;
                if x.iter().any(|v| *v <= 0.0) {
                    return None;
                }
                let k = weibull_shape(r)?;
                Some(vec![k, m / ln_gamma(1.0 + 1.0 / k).exp()])
            }
            Curve::Laplace => Some(vec![m, sd()? / std::f64::consts::SQRT_2]),
            Curve::Lorentz => {
                let mut v = x.to_vec();
                v.sort_by(f64::total_cmp);
                let gamma = (quantile_origin(&v, 0.75) - quantile_origin(&v, 0.25)) / 2.0;
                (gamma > 0.0).then(|| vec![quantile_origin(&v, 0.5), gamma])
            }
            Curve::Binomial => None,
        }
    }

    /// The density at `x` (the probability of `x` for a discrete distribution); 0 outside the support.
    pub fn density(self, p: &[f64], x: f64) -> f64 {
        let d = match self {
            Curve::Laplace => (-(x - p[0]).abs() / p[1]).exp() / (2.0 * p[1]),
            Curve::Lorentz => 1.0 / (std::f64::consts::PI * p[1] * (1.0 + ((x - p[0]) / p[1]).powi(2))),
            Curve::Poisson => {
                if x < 0.0 || x.fract() != 0.0 {
                    0.0
                } else {
                    (x * p[0].ln() - p[0] - ln_gamma(x + 1.0)).exp()
                }
            }
            Curve::Binomial => {
                let (n, q) = (p[0], p[1]);
                if x < 0.0 || x > n || x.fract() != 0.0 {
                    0.0
                } else if q <= 0.0 {
                    f64::from(u8::from(x == 0.0))
                } else if q >= 1.0 {
                    f64::from(u8::from(x == n))
                } else {
                    let choose = ln_gamma(n + 1.0) - ln_gamma(x + 1.0) - ln_gamma(n - x + 1.0);
                    (choose + x * q.ln() + (n - x) * (-q).ln_1p()).exp()
                }
            }
            Curve::Normal => distfit::log_likelihood(Family::Normal, p, &[x]).exp(),
            _ => {
                let below = if self == Curve::Exponential { x < 0.0 } else { x <= 0.0 };
                match self.family() {
                    Some(family) if !below => distfit::log_likelihood(family, p, &[x]).exp(),
                    _ => 0.0,
                }
            }
        };
        if d.is_finite() { d } else { 0.0 }
    }
}

fn mean(x: &[f64]) -> f64 {
    x.iter().sum::<f64>() / x.len() as f64
}

/// The Weibull shape whose SD divided by its mean is `r`, by bisection of `ln k`; `None` outside 0.02 to 10^4
/// (beyond that the difference of the two log-gammas is rounding noise).
fn weibull_shape(r: f64) -> Option<f64> {
    let want = (r * r).ln_1p();
    let have = |k: f64| ln_gamma(1.0 + 2.0 / k) - 2.0 * ln_gamma(1.0 + 1.0 / k);
    let (mut lo, mut hi) = (0.02f64.ln(), 1e4f64.ln());
    if !(want <= have(lo.exp()) && want >= have(hi.exp())) {
        return None;
    }
    for _ in 0..100 {
        let mid = (lo + hi) / 2.0;
        if have(mid.exp()) > want {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some(((lo + hi) / 2.0).exp())
}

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

#[cfg(test)]
mod tests {
    use super::*;

    const DATA: [f64; 20] = [2., 3., 3., 4., 5., 5., 6., 7., 8., 9., 11., 12., 14., 17., 19., 23., 31., 40., 58., 95.];

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-10 * b.abs().max(1e-300)
    }

    fn density(b: &Bins) -> Vec<f64> {
        (0..b.counts.len()).map(|i| b.counts[i] as f64 / b.total as f64 / b.width(i)).collect()
    }

    /// `numpy.histogram` with `linspace(0, 100, 6)` and `logspace(0, 2, 5)`.
    #[test]
    fn bins_and_densities_are_numpys() {
        let b = bins(&DATA, None, BinSize::Count(5), Some(0.0), Some(100.0)).unwrap();
        assert_eq!(b.counts, [15, 2, 2, 0, 1]);
        for (got, want) in density(&b).iter().zip([0.0375, 0.005, 0.005, 0.0, 0.0025]) {
            assert!((got - want).abs() < 1e-14, "{got} {want}");
        }
        let b = bins(&DATA, Some(10.0), BinSize::Count(4), Some(1.0), Some(100.0)).unwrap();
        let edges = [1.0, 3.1622776601683795, 10.0, 31.622776601683793, 100.0];
        assert!(b.edges.iter().zip(edges).all(|(&a, e)| close(a, e)), "{:?}", b.edges);
        assert_eq!(b.counts, [3, 7, 7, 3]);
        let want = [0.06937129433613964, 0.05118663534509926, 0.016186635345099253, 0.002193712943361397];
        assert!(density(&b).iter().zip(want).all(|(&a, e)| close(a, e)));
    }

    #[test]
    fn logarithmic_bins_leave_out_what_has_no_logarithm() {
        let b = bins(&[-1.0, 0.0, 1.0, 10.0, 100.0], Some(10.0), BinSize::Auto, None, None).unwrap();
        assert_eq!(b.total, 3);
        assert_eq!(b.counts.iter().sum::<usize>(), 3);
        assert!(b.edges[0] > 0.0 && b.edges[0] < 1.0);
        let area: f64 = density(&b).iter().enumerate().map(|(i, d)| d * b.width(i)).sum();
        assert!((area - 1.0).abs() < 1e-12);
        assert!(bins(&[-1.0, 0.0], Some(2.0), BinSize::Auto, None, None).is_none());
        assert!(bins(&DATA, None, BinSize::Width(1e-9), None, None).is_none(), "too many bins");
        assert!(bins(&DATA, None, BinSize::Count(MAX_BINS + 1), None, None).is_none());
        // Equal values have the automatic range of a constant.
        assert_eq!(bins(&[5.0, 5.0], None, BinSize::Count(3), None, None).unwrap().counts.iter().sum::<usize>(), 2);
    }

    /// The estimates and densities of scipy.stats (Weibull: `brentq` on its CV; the quartiles are Hazen's).
    #[test]
    fn parameters_and_densities_are_scipys() {
        use Curve::*;
        let cases: [(Curve, &[f64], [f64; 3]); 9] = [
            (Normal, &[18.6, 22.348154286204487], [0.013991362033512419, 0.017089498781068312, 0.011286411952664848]),
            (
                Lognormal,
                &[2.384103501664158, 1.0126479144148144],
                [0.058668479903492214, 0.032667705227629865, 0.004294259554023804],
            ),
            (
                Weibull,
                &[0.8167423223266242, 16.656104136870184],
                [0.05246211484936287, 0.024229227510456027, 0.005401532716092387],
            ),
            (Exponential, &[18.6], [0.045755105251033636, 0.028203114297849375, 0.006259223049146306]),
            (
                Gamma,
                &[0.658061028351754, 28.264855687606115],
                [0.050016848779116344, 0.022644459976945256, 0.005571144461769508],
            ),
            (Laplace, &[18.6, 16.213055168435616], [0.01178236292158203, 0.020526401870356245, 0.008238904161745539]),
            (Lorentz, &[10.0, 8.0], [0.022535213181153323, 0.03744822190397538, 0.00264157581895262]),
            (Poisson, &[18.6], [8.964172782361837e-06, 0.029918581791020336, 6.180097647883196e-06]),
            (
                Binomial,
                &[95.0, 0.19578947368421054],
                [2.04441225789484e-06, 0.024256009656951235, 2.922022971231831e-07],
            ),
        ];
        for (curve, params, at) in cases {
            let p = curve.params(&DATA, [None, None]).unwrap();
            assert!(p.len() == params.len() && p.iter().zip(params).all(|(&a, &b)| close(a, b)), "{curve:?} {p:?}");
            for (x, want) in [3.0, 12.0, 40.0].into_iter().zip(at) {
                let got = curve.density(&p, x);
                assert!(close(got, want), "{curve:?} at {x}: {got} {want}");
            }
        }
    }

    #[test]
    fn typed_parameters_replace_the_estimates_and_bad_ones_are_refused() {
        assert_eq!(Curve::Normal.params(&DATA, [Some(1.0), Some(2.0)]).unwrap(), [1.0, 2.0]);
        let p = Curve::Binomial.params(&DATA, [Some(200.0), None]).unwrap();
        assert!(close(p[1], 18.6 / 200.0));
        assert!(Curve::Binomial.params(&DATA, [Some(10.0), None]).is_none(), "the mean is above the trials");
        assert!(Curve::Normal.params(&DATA, [None, Some(-1.0)]).is_none());
        assert!(Curve::Gamma.params(&[-1.0, 2.0], [None, None]).is_none());
        assert!(Curve::Weibull.params(&[3.0, 3.0], [None, None]).is_none(), "no spread");
        assert!(Curve::Laplace.params(&[3.0], [None, None]).is_none());
        assert!(Curve::Poisson.params(&[0.0, 0.0], [None, None]).is_none());
        // Outside the support the density is 0, not the formula's number.
        assert_eq!(Curve::Exponential.density(&[2.0], -1.0), 0.0);
        assert_eq!(Curve::Poisson.density(&[2.0], 1.5), 0.0);
        assert_eq!(Curve::Binomial.density(&[4.0, 1.0], 4.0), 1.0);
    }
}

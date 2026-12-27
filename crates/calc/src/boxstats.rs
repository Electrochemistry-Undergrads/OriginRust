//! The limits of the boxes, whiskers and notches of box charts, and the values of box charts drawn as bars (graphing
//! spec 14.36).
//!
//! The ranges and the notch formula follow OriginLab's published description of the Box tab of Plot Details; the
//! percentiles are Origin's rule ([`quantile_origin`]) and the confidence interval of the mean is Student's
//! ([`mean_confidence_limits`]).

use crate::stats::{Stats, mean_confidence_limits, quantile_origin, stats};

/// How a box or a whisker finds its lower and upper end. The factors multiply the half length.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Spread {
    /// The mean -/+ `k` standard deviations (n - 1).
    Sd(f64),
    /// The mean -/+ `k` standard errors.
    Se(f64),
    /// The mean -/+ a fixed distance.
    Constant(f64),
    /// The `p` and `100 - p` percentiles; `p` in percent.
    Percentiles(f64),
    /// The outermost values that are not further than `k` interquartile ranges from the quartiles.
    Outlier(f64),
    MinMax,
    /// Student's confidence interval of the mean, the level in percent.
    Confidence(f64),
    /// The geometric mean divided and multiplied by the `k`-th power of the geometric standard deviation.
    GeometricSd(f64),
    /// As [`Spread::GeometricSd`] with the standard error of the logarithms.
    GeometricSe(f64),
    /// The confidence interval of the geometric mean: that of the mean of the logarithms, turned back.
    GeometricConfidence(f64),
}

/// The part of the distance between the quartiles over the square root of n that a notch reaches from the median
/// (McGill, Tukey and Larsen 1978).
const NOTCH: f64 = 1.58;

/// How far beyond the quartiles, in interquartile ranges, a value is an extreme value.
const EXTREME: f64 = 3.0;

fn quartiles(sorted: &[f64]) -> (f64, f64) {
    (quantile_origin(sorted, 0.25), quantile_origin(sorted, 0.75))
}

fn logarithms(values: &[f64]) -> Option<Vec<f64>> {
    values.iter().all(|v| *v > 0.0).then(|| values.iter().map(|v| v.ln()).collect())
}

/// Half the length of a range that is a distance on both sides of the mean, `None` for the others.
fn half_length(s: &Stats, spread: Spread) -> Option<f64> {
    Some(match spread {
        Spread::Sd(k) => k * s.sd,
        Spread::Se(k) => k * s.sem,
        Spread::Constant(c) => c,
        Spread::Confidence(level) => mean_confidence_limits(&Stats { mean: 0.0, ..s.clone() }, level / 100.0).1,
        _ => return None,
    })
}

fn ordered(a: f64, b: f64) -> Option<(f64, f64)> {
    (a.is_finite() && b.is_finite()).then(|| (a.min(b), a.max(b)))
}

/// The lower and upper end of `spread` for the values `sorted`, which are finite and in increasing order. `None` when
/// the data do not have it: a standard deviation needs two values, a geometric mean positive ones.
pub fn limits(sorted: &[f64], spread: Spread) -> Option<(f64, f64)> {
    let (&first, &last) = (sorted.first()?, sorted.last()?);
    let about = |s: &Stats, half: f64| (s.mean - half, s.mean + half);
    let (a, b) = match spread {
        Spread::Sd(_) | Spread::Se(_) | Spread::Constant(_) | Spread::Confidence(_) => {
            let s = stats(sorted);
            about(&s, half_length(&s, spread)?)
        }
        Spread::Percentiles(p) => (quantile_origin(sorted, p / 100.0), quantile_origin(sorted, (100.0 - p) / 100.0)),
        Spread::Outlier(k) => {
            let (q1, q3) = quartiles(sorted);
            let fence = k * (q3 - q1);
            let inside = sorted.iter().filter(|x| **x >= q1 - fence && **x <= q3 + fence);
            inside.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| (a.min(*x), b.max(*x)))
        }
        Spread::MinMax => (first, last),
        Spread::GeometricSd(k) => {
            let s = stats(&logarithms(sorted)?);
            let (a, b) = about(&s, k * s.sd);
            (a.exp(), b.exp())
        }
        Spread::GeometricSe(k) => {
            let s = stats(&logarithms(sorted)?);
            let (a, b) = about(&s, k * s.sem);
            (a.exp(), b.exp())
        }
        Spread::GeometricConfidence(level) => {
            let (a, b) = mean_confidence_limits(&stats(&logarithms(sorted)?), level / 100.0);
            (a.exp(), b.exp())
        }
    };
    ordered(a, b)
}

/// The 95 % confidence interval of the median that the notch of a box shows: `median -/+ 1.58 IQR / sqrt(n)`. It can
/// reach beyond the quartiles in small samples.
pub fn median_notch(sorted: &[f64]) -> Option<(f64, f64)> {
    if sorted.is_empty() {
        return None;
    }
    let (q1, q3) = quartiles(sorted);
    let median = quantile_origin(sorted, 0.5);
    let half = NOTCH * (q3 - q1) / (sorted.len() as f64).sqrt();
    Some((median - half, median + half))
}

/// Whether `value` is an extreme value: more than 3 interquartile ranges below the first or above the third quartile.
pub fn is_extreme(value: f64, (q1, q3): (f64, f64)) -> bool {
    let fence = EXTREME * (q3 - q1);
    value < q1 - fence || value > q3 + fence
}

/// What the height of a bar stands for.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Summary {
    Mean,
    Count,
    Median,
    Min,
    Max,
    Sum,
    Sd,
    Se,
    GeometricMean,
}

impl Summary {
    /// Whether the value is on the scale of the data, where the percentiles of the data are too. A count, a sum or a
    /// standard deviation is not.
    pub fn is_location(self) -> bool {
        use Summary::*;
        matches!(self, Mean | Median | Min | Max | GeometricMean)
    }
}

/// The lower and upper end of the error bar `spread` on a bar as high as `bar`. A range that is a distance (SD, SE, a
/// constant, the confidence interval) is that distance below and above the top of the bar, as OriginLab describes it.
/// The others are places among the data, and a bar that is not on the scale of the data has none of them.
pub fn error_bar(sorted: &[f64], spread: Spread, bar: Summary) -> Option<(f64, f64)> {
    let top = summary(sorted, bar)?;
    match half_length(&stats(sorted), spread) {
        Some(half) => ordered(top - half, top + half),
        None => limits(sorted, spread).filter(|_| bar.is_location()),
    }
}

/// The value of `summary` for the finite values `sorted`, in increasing order; `None` when the data do not have it.
pub fn summary(sorted: &[f64], summary: Summary) -> Option<f64> {
    let (&first, &last) = (sorted.first()?, sorted.last()?);
    let v = match summary {
        Summary::Mean => stats(sorted).mean,
        Summary::Count => sorted.len() as f64,
        Summary::Median => quantile_origin(sorted, 0.5),
        Summary::Min => first,
        Summary::Max => last,
        Summary::Sum => stats(sorted).sum,
        Summary::Sd => stats(sorted).sd,
        Summary::Se => stats(sorted).sem,
        // only of positive values, as its spreads
        Summary::GeometricMean => stats(&logarithms(sorted)?).mean.exp(),
    };
    v.is_finite().then_some(v)
}

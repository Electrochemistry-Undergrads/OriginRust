//! Descriptive statistics (Origin `stats` / `colstats`).

use crate::util::{flat, spread};

/// Result of [`stats`]. Quantities that need more points than available are NaN
/// (standard deviation, variance, standard error, coefficient of variation: 2 points; skewness:
/// 3; kurtosis: 4).
#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    /// Number of valid points.
    pub n: usize,
    /// Number of missing (NaN) points.
    pub missing: usize,
    pub mean: f64,
    /// Sample standard deviation (divisor n - 1).
    pub sd: f64,
    /// Standard error of the mean, `sd / sqrt(sum of weights)`; NaN with the divisors N, WDF and WS, as in Origin.
    pub sem: f64,
    pub variance: f64,
    pub sum: f64,
    pub min: f64,
    pub max: f64,
    pub median: f64,
    pub q1: f64,
    pub q3: f64,
    pub iqr: f64,
    /// Bias-corrected sample skewness.
    pub skewness: f64,
    /// Bias-corrected sample excess kurtosis.
    pub kurtosis: f64,
    /// Standard deviation divided by the mean.
    pub cv: f64,
}

/// Origin's quantile rule on an ascending sorted slice (empirical distribution function with averaging): with
/// `h = n p`, the mean of the points `h` and `h + 1` (1-based) where `h` is a whole number, else the point
/// `ceil(h)`. `p` is a fraction (0.25, 0.5, 0.75 for the quartiles); for a percent use [`percentile_origin`].
pub fn quantile_origin(sorted: &[f64], p: f64) -> f64 {
    let h = sorted.len() as f64 * p;
    // 100 * 0.07 is 7.000000000000001: a product that is a whole number but for the rounding of `p` is one.
    let whole = (h - h.round()).abs() <= 4.0 * f64::EPSILON * sorted.len() as f64;
    at_position(sorted, if whole { h.round() } else { h })
}

/// [`quantile_origin`] for a percent from 0 to 100. The position is `n * percent / 100`, in that order, as
/// Origin's `ocmath_percentiles` computes it: 7 percent of 100 points is exactly 7 (100 * 0.07 is not), and
/// 7.000000000000001 percent is already past it.
pub fn percentile_origin(sorted: &[f64], percent: f64) -> f64 {
    at_position(sorted, sorted.len() as f64 * percent / 100.0)
}

fn at_position(sorted: &[f64], h: f64) -> f64 {
    let n = sorted.len();
    if n == 0 || h.is_nan() {
        return f64::NAN;
    }
    let point = |k: f64| sorted[(k.max(1.0) as usize).min(n) - 1];
    if h.fract() == 0.0 { (point(h) + point(h + 1.0)) / 2.0 } else { point(h.ceil()) }
}

/// The interpolation rule of the quantiles (Origin's "Interpolation of Quantiles"), for Statistics on Columns and on
/// Rows. The names are Origin's option names. [`QuantileMethod::Averaging`] is Origin's default and Argos's; see
/// [`quantile_by`] for the formulas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum QuantileMethod {
    /// Empirical distribution with averaging: the mean of two neighbours where the position is whole.
    #[default]
    Averaging,
    /// Nearest neighbor.
    NearestNeighbor,
    /// Empirical distribution: the point at or above the position.
    Empirical,
    /// Weighted average, the position `(n + 1) p`.
    WeightedRight,
    /// Weighted average, the position `n p`.
    WeightedLeft,
    /// Tukey hinges: the quartiles only; other percents use [`QuantileMethod::Averaging`].
    Tukey,
}

impl QuantileMethod {
    /// Origin's name of the rule, as in its dialog.
    pub fn name(self) -> &'static str {
        match self {
            Self::Averaging => "Empirical Distribution with Averaging",
            Self::NearestNeighbor => "Nearest Neighbor",
            Self::Empirical => "Empirical Distribution",
            Self::WeightedRight => "Weighted Average Right",
            Self::WeightedLeft => "Weighted Average Left",
            Self::Tukey => "Tukey Hinges",
        }
    }

    /// The short word of the command line and the MCP server: `averaging`, `nearest`, `empirical`, `right`, `left`
    /// or `tukey`.
    pub fn parse(word: &str) -> Option<Self> {
        Some(match word.trim().to_ascii_lowercase().as_str() {
            "averaging" => Self::Averaging,
            "nearest" => Self::NearestNeighbor,
            "empirical" => Self::Empirical,
            "right" => Self::WeightedRight,
            "left" => Self::WeightedLeft,
            "tukey" => Self::Tukey,
            _ => return None,
        })
    }

    /// The word [`QuantileMethod::parse`] reads.
    pub fn word(self) -> &'static str {
        match self {
            Self::Averaging => "averaging",
            Self::NearestNeighbor => "nearest",
            Self::Empirical => "empirical",
            Self::WeightedRight => "right",
            Self::WeightedLeft => "left",
            Self::Tukey => "tukey",
        }
    }
}

/// Splits a position `h` (`n p`) into its whole part and fraction. A position within rounding of a whole number is
/// whole, so that 100 * 0.07 counts as 7.
fn split_position(h: f64, n: usize) -> (f64, f64) {
    let r = h.round();
    if (h - r).abs() <= 4.0 * f64::EPSILON * (n as f64 + 1.0) {
        (r, 0.0)
    } else {
        let j = h.floor();
        (j, h - j)
    }
}

/// `(1 - g) a + g b`, and `a` itself when the two points are equal (so that ties give no rounding).
fn mix(a: f64, b: f64, g: f64) -> f64 {
    if g == 0.0 || a == b { a } else { (1.0 - g) * a + g * b }
}

/// The point `k` (1-based) of the sorted slice, with `k` clamped to 1..n: x(0) is x(1) and x(n + 1) is x(n).
fn point_clamped(sorted: &[f64], k: f64) -> f64 {
    let n = sorted.len();
    sorted[(k.max(1.0) as usize).min(n) - 1]
}

/// Tukey's hinges of an ascending sorted slice: `[Q1, Q2, Q3]` by the rule of Origin's help, with `m` the half of the
/// count (`n / 2` for even `n`, `(n + 1) / 2` for odd `n`) and `k` the half of `m` (rounded up when `m` is odd). The
/// help prints `x(n - k - 1)` for Q3 when `m` is odd; that is a typing error (with n = 5 it gives Q3 = Q1), so
/// `x(n - k + 1)` is used, as for the other odd case. Checked on the sets of the T839 brief. NaN for no value.
pub fn tukey_hinges(sorted: &[f64]) -> [f64; 3] {
    let n = sorted.len();
    if n == 0 {
        return [f64::NAN; 3];
    }
    let nn = n as i64;
    let m = if nn % 2 == 0 { nn / 2 } else { (nn + 1) / 2 };
    let k = if m % 2 == 0 { m / 2 } else { (m + 1) / 2 };
    let x = |i: i64| point_clamped(sorted, i as f64);
    let pair = |i: i64| (x(i) + x(i + 1)) / 2.0;
    let q1 = if m % 2 == 1 { x(k) } else { pair(k) };
    let q2 = if nn % 2 == 1 { x(m) } else { pair(m) };
    let q3 = if m % 2 == 1 { x(nn - k + 1) } else { (x(nn - k) + x(nn - k + 1)) / 2.0 };
    [q1, q2, q3]
}

/// The percentile `percent` (0 to 100) of an ascending sorted slice by `method`. The position is `n * percent / 100`
/// (`h`) for the rules that use `n p`, and `(n + 1) * percent / 100` for [`QuantileMethod::WeightedRight`]:
///
/// - Averaging: [`percentile_origin`].
/// - Nearest neighbor: with `h = j + g`, `x(k)` with `k` the whole part of `h + 1/2`; when `g` is 1/2, `x(j)` for even
///   `j` and `x(j + 1)` for odd `j`.
/// - Empirical: `x(j)` when `g = 0`, else `x(j + 1)`.
/// - Weighted right, with `h = (n + 1) p = j + g`: `(1 - g) x(j) + g x(j + 1)`.
/// - Weighted left, with `h = n p = j + g`: the same mix.
/// - Tukey: the hinge for 25, 50 and 75; [`QuantileMethod::Averaging`] for other percents, as Origin defines none.
///
/// Indices outside 1..n are taken as the end points. NaN for an empty slice or a NaN percent.
pub fn quantile_by(sorted: &[f64], percent: f64, method: QuantileMethod) -> f64 {
    let n = sorted.len();
    if n == 0 || percent.is_nan() {
        return f64::NAN;
    }
    let x = |k: f64| point_clamped(sorted, k);
    let h = n as f64 * percent / 100.0;
    match method {
        QuantileMethod::Averaging => percentile_origin(sorted, percent),
        QuantileMethod::Tukey => {
            let hinges = tukey_hinges(sorted);
            match percent {
                25.0 => hinges[0],
                50.0 => hinges[1],
                75.0 => hinges[2],
                _ => percentile_origin(sorted, percent),
            }
        }
        QuantileMethod::NearestNeighbor => {
            let (j, g) = split_position(h, n);
            if g == 0.0 {
                x(j)
            } else if (g - 0.5).abs() <= 4.0 * f64::EPSILON * (n as f64 + 1.0) {
                let whole = j as i64;
                if whole % 2 == 0 { x(j) } else { x(j + 1.0) }
            } else {
                x((h + 0.5).floor())
            }
        }
        QuantileMethod::Empirical => {
            let (j, g) = split_position(h, n);
            if g == 0.0 { x(j) } else { x(j + 1.0) }
        }
        QuantileMethod::WeightedRight => {
            let (j, g) = split_position((n as f64 + 1.0) * percent / 100.0, n);
            mix(x(j), x(j + 1.0), g)
        }
        QuantileMethod::WeightedLeft => {
            let (j, g) = split_position(h, n);
            mix(x(j), x(j + 1.0), g)
        }
    }
}

/// The confidence limits of the mean at `level` (for example 0.95): `mean -/+ t * sem` with the quantile
/// of Student's t distribution with n - 1 degrees of freedom, the interval of the one-sample t-test. `sem` is that
/// of [`stats_with`], `sd / sqrt(sum of weights)` for weighted data (measured in Origin, whose documentation says
/// `sqrt(n)`). NaN for fewer than two numbers, a level outside (0, 1) or a divisor without a standard error.
pub fn mean_confidence_limits(s: &Stats, level: f64) -> (f64, f64) {
    t_limits(s.n, s.mean, s.sem, level)
}

/// The Student t interval of a mean from the published numbers alone: `n` numbers with this mean and standard
/// deviation, without weights (see [`mean_confidence_limits`]). NaN for fewer than two numbers or a level outside
/// (0, 1).
pub fn mean_limits(n: usize, mean: f64, sd: f64, level: f64) -> (f64, f64) {
    t_limits(n, mean, sd / (n as f64).sqrt(), level)
}

fn t_limits(n: usize, mean: f64, sem: f64, level: f64) -> (f64, f64) {
    use statrs::distribution::{ContinuousCDF, StudentsT};
    if n < 2 || !(level > 0.0 && level < 1.0) || !sem.is_finite() {
        return (f64::NAN, f64::NAN);
    }
    let Ok(t) = StudentsT::new(0.0, 1.0, (n - 1) as f64) else {
        return (f64::NAN, f64::NAN);
    };
    let half = t.inverse_cdf(1.0 - (1.0 - level) / 2.0) * sem;
    (mean - half, mean + half)
}

/// Statistics of one row across several columns (Origin `rowstats`). A row without a number gives NaN in
/// every field, the count and the sum included; one number has no standard deviation or standard error.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RowStats {
    pub n: f64,
    pub mean: f64,
    pub sd: f64,
    pub sem: f64,
    pub min: f64,
    pub max: f64,
    pub sum: f64,
}

/// [`RowStats`] of `values`; NaN entries are ignored.
pub fn row_stats(values: &[f64]) -> RowStats {
    let v: Vec<f64> = values.iter().copied().filter(|a| !a.is_nan()).collect();
    let n = v.len();
    if n == 0 {
        return RowStats {
            n: f64::NAN,
            mean: f64::NAN,
            sd: f64::NAN,
            sem: f64::NAN,
            min: f64::NAN,
            max: f64::NAN,
            sum: f64::NAN,
        };
    }
    let nf = n as f64;
    let sum: f64 = v.iter().sum();
    let mean = crate::util::mean(&v);
    let sd = if n > 1 { (spread(&v) / (nf - 1.0)).sqrt() } else { f64::NAN };
    RowStats {
        n: nf,
        mean,
        sd,
        sem: sd / nf.sqrt(),
        min: v.iter().copied().fold(f64::INFINITY, f64::min),
        max: v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
        sum,
    }
}

/// The divisor `d` of the variance `sum w (x - mean)^2 / d` (Origin's Variance Divisor of Moment). `w` is the sum of
/// the weights, which is n without weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum VarianceDivisor {
    /// `n - 1`.
    #[default]
    Df,
    /// `n`.
    N,
    /// `w - 1`.
    Wdf,
    /// `w`.
    Ws,
    /// `w - (sum w_i^2) / w`.
    Wvr,
}

impl VarianceDivisor {
    pub const ALL: [VarianceDivisor; 5] = [Self::Df, Self::N, Self::Wdf, Self::Ws, Self::Wvr];

    /// Origin's short name of the divisor.
    pub fn name(self) -> &'static str {
        match self {
            Self::Df => "DF",
            Self::N => "N",
            Self::Wdf => "WDF",
            Self::Ws => "WS",
            Self::Wvr => "WVR",
        }
    }

    /// What the divisor is, in words.
    pub fn text(self) -> &'static str {
        match self {
            Self::Df => "degrees of freedom, N - 1",
            Self::N => "number of values, N",
            Self::Wdf => "sum of weights - 1",
            Self::Ws => "sum of weights",
            Self::Wvr => "sum of weights - sum of squared weights / sum of weights",
        }
    }
}

/// Statistics of a column; NaN entries are counted as missing and ignored.
pub fn stats(data: &[f64]) -> Stats {
    stats_with(data, None, VarianceDivisor::Df)
}

/// The values with a number and their weights (1 without weights). A row whose weight is missing is left out.
fn weighted_values(data: &[f64], weights: Option<&[f64]>) -> (Vec<f64>, Option<Vec<f64>>) {
    match weights {
        None => (data.iter().copied().filter(|a| !a.is_nan()).collect(), None),
        Some(w) => {
            let (v, w) = data.iter().zip(w).filter(|(a, w)| !a.is_nan() && !w.is_nan()).unzip();
            (v, Some(w))
        }
    }
}

/// The values minus their mean, 0 for values that are equal up to rounding.
fn centred(v: &[f64]) -> Vec<f64> {
    if flat(v) { vec![0.0; v.len()] } else { crate::util::centred(v) }
}

/// The weighted mean and the values minus it, as [`centred`]. The mean of the differences is taken off as well, see
/// [`crate::util::centred`].
fn weighted_centred(v: &[f64], w: &[f64], total: f64) -> (f64, Vec<f64>) {
    if total <= 0.0 {
        return (f64::NAN, vec![f64::NAN; v.len()]);
    }
    let first = crate::util::mean(v);
    if flat(v) {
        return (first, vec![0.0; v.len()]);
    }
    let mean = |v: &[f64]| v.iter().zip(w).map(|(a, w)| w * a).sum::<f64>() / total;
    // About the plain mean first, so that the rounding is that of the spread and not of the level.
    let about: Vec<f64> = v.iter().map(|a| a - first).collect();
    let rest = mean(&about);
    let c: Vec<f64> = about.iter().map(|a| a - rest).collect();
    let last = mean(&c);
    (first + rest, c.iter().map(|a| a - last).collect())
}

/// Weighted percentile on ascending `(value, weight)` pairs: Origin's empirical distribution function with averaging.
/// A bisection over the running sums of the weights looks for one that equals `p` times their total (compared exactly,
/// as `percent * total / 100`); where it finds one, the result is the mean of that value and the next, else the value at
/// which the running sum passes. Values of weight 0 give several equal sums, and the bisection, not their order, decides
/// which of them is taken (measured in Origin: 19846 percentiles of 1045 layouts of weights). `p` of 1 or more gives the
/// last value. Weights that are all equal do not come here: [`quantiles_with`] takes [`quantile_origin`] for them.
fn quantile_weighted(v: &[(f64, f64)], p: f64) -> f64 {
    let mut running = 0.0;
    let sums: Vec<f64> = v
        .iter()
        .map(|a| {
            running += a.1;
            running
        })
        .collect();
    let total: f64 = running;
    let Some(&(last, _)) = v.last().filter(|_| total > 0.0) else {
        return f64::NAN;
    };
    if p >= 1.0 {
        return last;
    }
    // The fraction back to the percentile typed: 0.07 * 100 is 7.000000000000001.
    let percent = p * 100.0;
    let percent = if (percent - percent.round()).abs() < 1e-9 { percent.round() } else { percent };
    let target = percent * total / 100.0;
    let (mut low, mut high) = (0, v.len());
    while low < high {
        let mid = low.midpoint(high);
        if sums[mid] == target {
            return v.get(mid + 1).map_or(v[mid].0, |next| (v[mid].0 + next.0) / 2.0);
        }
        if sums[mid] > target {
            high = mid;
        } else if mid == low {
            break;
        } else {
            low = mid;
        }
    }
    v.iter().zip(&sums).find(|(_, sum)| **sum > target).map_or(last, |(a, _)| a.0)
}

/// The percentiles `ps` (as fractions) of `data`, with weights as in [`stats_with`].
pub fn quantiles_with(data: &[f64], weights: Option<&[f64]>, ps: &[f64]) -> Vec<f64> {
    let (mut v, w) = weighted_values(data, weights);
    // Equal weights change nothing, all 0 included (in Origin not even by rounding: ten weights of 0.1 give the
    // unweighted result).
    if let Some(w) = w.filter(|w| w.iter().any(|x| *x != w[0])) {
        let mut pairs: Vec<(f64, f64)> = v.into_iter().zip(w).collect();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        return ps.iter().map(|&p| quantile_weighted(&pairs, p)).collect();
    }
    v.sort_by(f64::total_cmp);
    ps.iter().map(|&p| quantile_origin(&v, p)).collect()
}

/// The percentiles `percents` (0 to 100) of `data`, with weights as in [`stats_with`], by `method`. Without weights
/// the rule is [`quantile_by`]; with weights Origin's weighted rule applies whatever the method.
pub fn percentiles_with_method(
    data: &[f64],
    weights: Option<&[f64]>,
    percents: &[f64],
    method: QuantileMethod,
) -> Vec<f64> {
    let (mut v, w) = weighted_values(data, weights);
    if w.is_some() {
        let ps: Vec<f64> = percents.iter().map(|p| p / 100.0).collect();
        return quantiles_with(data, weights, &ps);
    }
    v.sort_by(f64::total_cmp);
    percents.iter().map(|&p| quantile_by(&v, p, method)).collect()
}

/// [`stats`] with optional weights (one per value, 0 or larger) and the divisor of the variance, by the formulas of
/// Origin's Statistics on Columns. A row whose weight is NaN counts as missing. The minimum and the maximum do not depend
/// on the weights. Skewness and kurtosis are NaN for the divisors `Wdf` and `Ws`, as Origin documents.
pub fn stats_with(data: &[f64], weights: Option<&[f64]>, divisor: VarianceDivisor) -> Stats {
    stats_with_method(data, weights, divisor, QuantileMethod::Averaging)
}

/// [`stats_with`] with the quartiles, the median and the IQR by `method` (see [`quantile_by`]). Without weights the
/// quartiles follow the rule; with weights Origin's weighted rule (empirical distribution with averaging) is used
/// whatever the method, and the caller says so in a note.
pub fn stats_with_method(
    data: &[f64],
    weights: Option<&[f64]>,
    divisor: VarianceDivisor,
    method: QuantileMethod,
) -> Stats {
    let (v, w) = weighted_values(data, weights);
    let missing = data.len() - v.len();
    let n = v.len();
    let nf = n as f64;
    let at = |i: usize| w.as_ref().map_or(1.0, |w| w[i]);
    let total = w.as_ref().map_or(nf, |w| w.iter().sum());
    // Adding +0.0 turns the -0.0 that an empty f64 sum gives into 0.
    let sum = v.iter().enumerate().map(|(i, a)| at(i) * a).sum::<f64>() + 0.0;
    let (mean, about) = match &w {
        None => (crate::util::mean(&v), centred(&v)),
        Some(w) => weighted_centred(&v, w, total),
    };
    let m2: f64 = about.iter().enumerate().map(|(i, a)| at(i) * a * a).sum();
    let d = match divisor {
        VarianceDivisor::Df => nf - 1.0,
        VarianceDivisor::N => nf,
        VarianceDivisor::Wdf => total - 1.0,
        VarianceDivisor::Ws => total,
        VarianceDivisor::Wvr => match &w {
            None => nf - 1.0,
            // With one weight above 0 the exact difference is 0.
            Some(w) if w.iter().filter(|w| **w > 0.0).count() < 2 => 0.0,
            Some(w) => total - w.iter().map(|w| w * w).sum::<f64>() / total,
        },
    };
    let variance = if n > 0 && d > 0.0 { m2 / d } else { f64::NAN };
    let sd = variance.sqrt();
    let sem = match divisor {
        VarianceDivisor::Df | VarianceDivisor::Wvr => sd / total.sqrt(),
        VarianceDivisor::N | VarianceDivisor::Wdf | VarianceDivisor::Ws => f64::NAN,
    };
    // The sum of (sqrt(w) (x - mean) / sd)^k.
    let power = |k: i32| about.iter().enumerate().map(|(i, a)| (at(i).sqrt() * (a / sd)).powi(k)).sum::<f64>();
    let skewness = match divisor {
        _ if n == 0 || sd.is_nan() || sd <= 0.0 => f64::NAN,
        VarianceDivisor::Df if n > 2 => nf / ((nf - 1.0) * (nf - 2.0)) * power(3),
        VarianceDivisor::N | VarianceDivisor::Wvr => power(3) / d,
        _ => f64::NAN,
    };
    let kurtosis = match divisor {
        _ if n == 0 || sd.is_nan() || sd <= 0.0 => f64::NAN,
        VarianceDivisor::Df if n > 3 => {
            nf * (nf + 1.0) / ((nf - 1.0) * (nf - 2.0) * (nf - 3.0)) * power(4)
                - 3.0 * (nf - 1.0) * (nf - 1.0) / ((nf - 2.0) * (nf - 3.0))
        }
        VarianceDivisor::N | VarianceDivisor::Wvr => power(4) / d - 3.0,
        _ => f64::NAN,
    };
    let (min, max) = v.iter().fold((f64::NAN, f64::NAN), |(lo, hi), a| (a.min(lo), a.max(hi)));
    let q = if weights.is_none() && method != QuantileMethod::Averaging {
        let mut sorted = v.clone();
        sorted.sort_by(f64::total_cmp);
        let hinges = |p: f64| quantile_by(&sorted, p, method);
        vec![hinges(25.0), hinges(50.0), hinges(75.0)]
    } else {
        quantiles_with(data, weights, &[0.25, 0.5, 0.75])
    };
    Stats {
        n,
        missing,
        mean,
        sd,
        sem,
        variance,
        sum,
        min,
        max,
        median: q[1],
        q1: q[0],
        q3: q[2],
        iqr: q[2] - q[0],
        skewness,
        kurtosis,
        cv: sd / mean,
    }
}

/// The other quantities of Origin's Statistics on Columns, see [`more_stats`].
#[derive(Debug, Clone, PartialEq)]
pub struct MoreStats {
    /// `sum w x^2`.
    pub uncorrected_ss: f64,
    /// `sum w (x - mean)^2`.
    pub corrected_ss: f64,
    /// `sum w |x - mean| / sum w`.
    pub mean_abs_dev: f64,
    /// Without weights, as in Origin: a single value is itself; 0 when a value is 0; else `exp(mean(ln |x|))`,
    /// NaN when the number of negative values is odd (the product is then negative).
    pub geometric_mean: f64,
    /// `exp(sd(ln x))` over the values that are not 0, without weights; the divisor of the variance is n for the
    /// divisors N and WS, else n - 1. NaN when a value is negative.
    pub geometric_sd: f64,
    /// The most frequent value, the smallest of them on a tie; NaN when no value occurs twice.
    pub mode: f64,
    /// n without weights.
    pub sum_weights: f64,
    /// `sum w / sum (w / x)`: NaN when a value is negative, 0 when a value or a weight is 0.
    pub harmonic_mean: f64,
    /// The 1-based position of the first minimum in the data, missing values counted; NaN without values.
    pub index_min: f64,
    pub index_max: f64,
    /// `median(|x - median|)`, without the factor 1.4826; with weights both medians are weighted.
    pub median_abs_dev: f64,
    /// `median_abs_dev / 0.6745 / median`, 0.6745 the 0.75 quantile of the normal distribution.
    pub robust_cv: f64,
}

/// [`MoreStats`] of `data`, with weights as in [`stats_with`].
pub fn more_stats(data: &[f64], weights: Option<&[f64]>, divisor: VarianceDivisor) -> MoreStats {
    let (mut v, w) = weighted_values(data, weights);
    let n = v.len();
    let nf = n as f64;
    let at = |i: usize| w.as_ref().map_or(1.0, |w| w[i]);
    let total = w.as_ref().map_or(nf, |w| w.iter().sum());
    let about = match &w {
        None => centred(&v),
        Some(w) => weighted_centred(&v, w, total).1,
    };
    let weighted = |f: &dyn Fn(usize) -> f64| (0..n).map(|i| at(i) * f(i)).sum::<f64>() + 0.0;
    let uncorrected_ss = weighted(&|i| v[i] * v[i]);
    // With no weight at all there is no mean, and Origin still gives 0.
    let corrected_ss = if total == 0.0 { 0.0 } else { weighted(&|i| about[i] * about[i]) };
    let mean_abs_dev = weighted(&|i| about[i].abs()) / total;

    let negatives = v.iter().filter(|a| **a < 0.0).count();
    let (negative, zero) = (negatives > 0, v.contains(&0.0));
    let smallest = v.iter().copied().fold(f64::NAN, f64::min);
    let logs: Vec<f64> = v.iter().filter(|a| **a != 0.0).map(|a| a.abs().ln()).collect();
    let geometric_mean = if n == 0 {
        f64::NAN
    } else if n == 1 {
        v[0] + 0.0
    } else if zero {
        0.0
    } else if negatives % 2 == 1 {
        f64::NAN
    } else if v.iter().all(|a| *a == smallest) {
        smallest.abs()
    } else {
        crate::util::mean(&logs).exp()
    };
    let log_divisor = match divisor {
        VarianceDivisor::N | VarianceDivisor::Ws => VarianceDivisor::N,
        _ => VarianceDivisor::Df,
    };
    let geometric_sd = if negative { f64::NAN } else { stats_with(&logs, None, log_divisor).sd.exp() };
    let harmonic_mean = if n == 0 || negative {
        f64::NAN
    } else if zero || (0..n).any(|i| at(i) == 0.0) {
        0.0
    } else {
        // Over the smallest value, so that no reciprocal overflows.
        smallest * (total / weighted(&|i| smallest / v[i]))
    };

    // The rows with a number and a weight, as in `v`.
    let row = |wanted: f64| {
        let used = |i: usize| weights.is_none_or(|w| w.get(i).is_some_and(|w| !w.is_nan()));
        data.iter().enumerate().position(|(i, a)| *a == wanted && used(i)).map_or(f64::NAN, |i| (i + 1) as f64)
    };
    let index_min = row(smallest);
    let index_max = row(v.iter().copied().fold(f64::NAN, f64::max));

    let median = quantiles_with(data, weights, &[0.5])[0];
    let distance: Vec<f64> = data.iter().map(|a| (a - median).abs()).collect();
    let median_abs_dev = quantiles_with(&distance, weights, &[0.5])[0];

    v.sort_by(f64::total_cmp);
    let (mut mode, mut most) = (f64::NAN, 0);
    for same in v.chunk_by(|a, b| a == b) {
        if same.len() > most.max(1) {
            // +0.0, so that -0 is shown as 0.
            (mode, most) = (same[0] + 0.0, same.len());
        }
    }
    MoreStats {
        uncorrected_ss,
        corrected_ss,
        mean_abs_dev,
        geometric_mean,
        geometric_sd,
        mode,
        sum_weights: total,
        harmonic_mean,
        index_min,
        index_max,
        median_abs_dev,
        robust_cv: median_abs_dev / NORMAL_UPPER_QUARTILE / median,
    }
}

/// The 0.75 quantile of the standard normal distribution.
const NORMAL_UPPER_QUARTILE: f64 = 0.674_489_750_196_081_7;

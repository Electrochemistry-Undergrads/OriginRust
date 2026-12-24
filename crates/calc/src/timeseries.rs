//! Tools of Origin's Time Series Analysis app (T776, `docs/spec/statistics.md` sections 40, 42, 56 and 57): the
//! accuracy measures, trend analysis, decomposition by a trend line, moving average smoothing and the smoothing
//! constants of the "optimal ARIMA" model.
//!
//! The formulas follow OriginLab's published algorithm pages of the app. `crates/calc/tests/origin_published_tsa.rs`
//! reproduces the numbers printed in its tutorials; `crates/calc/tests/timeseries_reference.rs` compares with numpy
//! and scipy (`tools/timeseries-ref.py`). Time is the position `1..=n` of the value in the series, never its X.

use crate::arima::{ArimaOrder, Method, fit_with};
use crate::decompose::{DecomposeError, DecomposeModel, detrended_by_moving_average};
use crate::tails::beta_cdf;
use crate::util::{centred, flat, largest, mean, rounding_at};

/// How far fitted values are from the data.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Accuracy {
    /// Values with a fit.
    pub n: usize,
    /// Mean absolute percent error, in percent; NaN when a value with a fit is 0.
    pub mape: f64,
    /// Mean absolute deviation.
    pub mad: f64,
    /// Mean squared deviation.
    pub msd: f64,
}

impl Accuracy {
    /// The square root of the mean squared deviation.
    pub fn rmsd(&self) -> f64 {
        self.msd.sqrt()
    }
}

/// The accuracy of `fit` over the rows where it is a number. Errors that are only the rounding of the data count as 0.
pub fn accuracy(y: &[f64], fit: &[f64]) -> Accuracy {
    let pairs: Vec<(f64, f64)> = y.iter().zip(fit).filter(|(_, f)| f.is_finite()).map(|(v, f)| (*v, v - f)).collect();
    let n = pairs.len();
    if n == 0 {
        return Accuracy { n, mape: f64::NAN, mad: f64::NAN, msd: f64::NAN };
    }
    // Over the size of the data, so that neither 1e200 nor 1e-200 leaves the range of the squares.
    let size = largest(y);
    let of = |g: &dyn Fn(f64, f64) -> f64| pairs.iter().map(|(v, e)| g(*v, *e)).sum::<f64>() / n as f64;
    let share = if size > 0.0 { of(&|_, e| (e / size).powi(2)) } else { 0.0 };
    if share * n as f64 <= rounding_at(n, 4.0, 0.0) {
        return Accuracy { n, mape: 0.0, mad: 0.0, msd: 0.0 };
    }
    Accuracy {
        n,
        mape: if pairs.iter().any(|(v, _)| *v == 0.0) { f64::NAN } else { 100.0 * of(&|v, e| (e / v).abs()) },
        mad: size * of(&|_, e| (e / size).abs()),
        msd: share * size * size,
    }
}

/// An estimated coefficient. An exact fit has a standard error of 0; as in the linear fits its `t` is then infinite and
/// its `p` 0, and a coefficient of 0 has neither.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Coefficient {
    pub value: f64,
    pub se: f64,
    pub t: f64,
    /// The two-sided probability of `t`.
    pub p: f64,
}

impl Coefficient {
    fn new(value: f64, se: f64, df: usize) -> Self {
        let (t, d) = (value / se, df as f64);
        let p = if df == 0 { f64::NAN } else { beta_cdf(0.5 * d, 0.5, 1.0 / (1.0 + t * (t / d))) };
        Coefficient { value, se, t, p }
    }
}

/// Least squares of `y` on time 1..=n by polynomials of degree 1 or 2 that are orthogonal on the evenly spaced times.
struct TimeFit {
    /// The largest absolute value of `y`; the numbers below are those of `y` over it.
    size: f64,
    /// The middle time.
    mid: f64,
    /// The mean of `(t - mid)^2`.
    var: f64,
    /// The coefficients of 1, `u = t - mid` and `u^2 - var`.
    c: [f64; 3],
    /// Their variances over `s^2`.
    v: [f64; 3],
    /// The residual variance (NaN without degrees of freedom).
    s2: f64,
    df: usize,
}

impl TimeFit {
    fn new(y: &[f64], degree: usize) -> TimeFit {
        let n = y.len();
        let size = if largest(y) > 0.0 { largest(y) } else { 1.0 };
        let y: Vec<f64> = y.iter().map(|v| v / size).collect();
        let mid = (n as f64 + 1.0) / 2.0;
        let u: Vec<f64> = (1..=n).map(|t| t as f64 - mid).collect();
        let var = u.iter().map(|v| v * v).sum::<f64>() / n as f64;
        let q: Vec<f64> = u.iter().map(|v| v * v - var).collect();
        // The differences from the mean are fitted, once more on what that leaves: the coefficients then carry the
        // rounding of the scatter and not of the level.
        let (m, mut rest) = (mean(&y), centred(&y));
        let mut c = [m, 0.0, 0.0];
        let mut v = [1.0 / n as f64, 0.0, 0.0];
        for _ in 0..2 {
            for (k, z) in [&u, &q].into_iter().enumerate().take(degree) {
                let zz: f64 = z.iter().map(|a| a * a).sum();
                let b = z.iter().zip(&rest).map(|(a, r)| a * r).sum::<f64>() / zz;
                c[k + 1] += b;
                v[k + 1] = 1.0 / zz;
                rest.iter_mut().zip(z).for_each(|(r, a)| *r -= b * a);
            }
        }
        let df = n - degree - 1;
        let spread: f64 = centred(&y).iter().map(|a| a * a).sum();
        let ss: f64 = rest.iter().map(|r| r * r).sum();
        let ss = if ss <= rounding_at(n, 1.0, spread) { 0.0 } else { ss };
        let s2 = if df == 0 { f64::NAN } else { ss / df as f64 };
        if flat(&y) {
            (c[1], c[2]) = (0.0, 0.0);
        }
        TimeFit { size, mid, var, c, v, s2, df }
    }

    fn at(&self, t: f64) -> f64 {
        let u = t - self.mid;
        self.size * (self.c[0] + self.c[1] * u + self.c[2] * (u * u - self.var))
    }

    /// The coefficients of 1, `t` and `t^2` with their standard errors.
    fn powers(&self) -> [(f64, f64); 3] {
        let (m, d) = (self.mid, self.mid * self.mid - self.var);
        let [a, b, c] = self.c;
        let se = |w: [f64; 3]| (self.s2 * w.iter().zip(&self.v).map(|(w, v)| w * w * v).sum::<f64>()).sqrt();
        // Beside an exact fit a coefficient that is only rounding is 0.
        let clean = |v: f64| if self.s2 == 0.0 && v.abs() <= 16.0 * f64::EPSILON { 0.0 } else { v };
        [
            (clean(a - b * m + c * d), se([1.0, m, d])),
            (clean(b - 2.0 * c * m), se([0.0, 1.0, 2.0 * m])),
            (clean(c), se([0.0, 0.0, 1.0])),
        ]
        .map(|(v, e)| (self.size * v, self.size * e))
    }
}

/// The curves of the trend analysis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrendModel {
    /// `y = intercept + slope t`.
    #[default]
    Linear,
    /// `y = intercept + B1 t + B2 t^2`.
    Quadratic,
    /// `y = B0 B1^t`, a straight line through `ln y`.
    Exponential,
    /// `y = 1 / (B0 + B1 B2^t)`, by nonlinear least squares of `y`.
    Logistic,
}

impl TrendModel {
    pub fn name(self) -> &'static str {
        match self {
            TrendModel::Linear => "linear",
            TrendModel::Quadratic => "quadratic",
            TrendModel::Exponential => "exponential growth",
            TrendModel::Logistic => "logistic",
        }
    }

    /// The names of the coefficients, in the order of [`TrendAnalysis::coefficients`].
    pub fn coefficients(self) -> &'static [&'static str] {
        match self {
            TrendModel::Linear => &["Intercept", "Slope"],
            TrendModel::Quadratic => &["Intercept", "B1", "B2"],
            TrendModel::Exponential => &["B0", "B1"],
            TrendModel::Logistic => &["B0", "B1", "B2"],
        }
    }
}

/// A trend curve through a series.
#[derive(Debug, Clone, PartialEq)]
pub struct TrendAnalysis {
    pub coefficients: Vec<Coefficient>,
    pub fitted: Vec<f64>,
    pub residual: Vec<f64>,
    pub accuracy: Accuracy,
    /// The curve `1..=h` steps after the last value.
    pub forecast: Vec<f64>,
}

/// Why a series could not be analysed.
#[derive(Debug, Clone, PartialEq)]
pub enum SeriesError {
    Missing(usize),
    TooShort {
        n: usize,
        need: usize,
    },
    /// A value that is not above 0, for a curve that needs that.
    NotPositive(usize),
    /// A moving average length of 0.
    BadLength(usize),
    /// No logistic curve describes the data.
    NoLogistic,
    /// The ARIMA model behind the smoothing constants could not be fitted.
    NoWeights(String),
}

impl std::fmt::Display for SeriesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SeriesError::Missing(i) => write!(f, "value {} is missing: the series must be complete", i + 1),
            SeriesError::TooShort { n, need } => write!(f, "{n} values are too few: at least {need} are needed"),
            SeriesError::NotPositive(i) => write!(f, "value {} is not above 0, which this curve needs", i + 1),
            SeriesError::BadLength(m) => write!(f, "the moving average needs a length of at least 1 (got {m})"),
            SeriesError::NoLogistic => f.write_str(
                "no logistic curve 1 / (B0 + B1 B2^t) fits: the values do not level off, or have no trend at all",
            ),
            SeriesError::NoWeights(e) => write!(f, "the ARIMA model for the smoothing constants: {e}"),
        }
    }
}

impl std::error::Error for SeriesError {}

fn complete(y: &[f64], need: usize) -> Result<(), SeriesError> {
    if let Some(i) = y.iter().position(|v| !v.is_finite()) {
        return Err(SeriesError::Missing(i));
    }
    if y.len() < need {
        return Err(SeriesError::TooShort { n: y.len(), need });
    }
    Ok(())
}

/// Fits `model` to `y` over time 1..=n and continues it `h` steps.
pub fn trend_analysis(y: &[f64], model: TrendModel, h: usize) -> Result<TrendAnalysis, SeriesError> {
    let k = model.coefficients().len();
    complete(y, k + 1)?;
    if matches!(model, TrendModel::Exponential | TrendModel::Logistic)
        && let Some(i) = y.iter().position(|v| *v <= 0.0)
    {
        return Err(SeriesError::NotPositive(i));
    }
    let n = y.len();
    let times = |a: usize, b: usize| (a..=b).map(|t| t as f64);
    let (coefficients, fitted, forecast): (Vec<Coefficient>, Vec<f64>, Vec<f64>) = match model {
        TrendModel::Linear | TrendModel::Quadratic => {
            let f = TimeFit::new(y, k - 1);
            let c = f.powers()[..k].iter().map(|(v, se)| Coefficient::new(*v, *se, f.df)).collect();
            (c, times(1, n).map(|t| f.at(t)).collect(), times(n + 1, n + h).map(|t| f.at(t)).collect())
        }
        TrendModel::Exponential => {
            // About the logarithm of a value in the middle: ln(y / g) keeps the digits of data near one level.
            let g = y[n / 2];
            let logs: Vec<f64> = y.iter().map(|v| ((v - g) / g).ln_1p()).collect();
            let f = TimeFit::new(&logs, 1);
            let c = f.powers()[..2]
                .iter()
                .zip([g, 1.0])
                .map(|((v, se), unit)| Coefficient::new(unit * v.exp(), unit * v.exp() * se, f.df))
                .collect();
            let at = |t: f64| g * f.at(t).exp();
            (c, times(1, n).map(at).collect(), times(n + 1, n + h).map(at).collect())
        }
        TrendModel::Logistic => {
            let f = logistic(y)?;
            let (values, se) = f.coefficients();
            let c = values.iter().zip(&se).map(|(v, se)| Coefficient::new(*v, *se, n - 3)).collect();
            (c, times(1, n).map(|t| f.at(t)).collect(), times(n + 1, n + h).map(|t| f.at(t)).collect())
        }
    };
    let accuracy = accuracy(y, &fitted);
    let residual = if accuracy.msd == 0.0 { vec![0.0; n] } else { y.iter().zip(&fitted).map(|(v, f)| v - f).collect() };
    Ok(TrendAnalysis { coefficients, fitted, residual, accuracy, forecast })
}

/// `y = size / (a + b e^(r u))` with `u = t - mid`; `b` and `r` are the coefficients that the search moves.
struct Logistic {
    size: f64,
    mid: f64,
    p: [f64; 3],
    /// The covariance of `p` (NaN without degrees of freedom).
    cov: [[f64; 3]; 3],
}

impl Logistic {
    fn at(&self, t: f64) -> f64 {
        let d = self.p[0] + self.p[1] * (self.p[2] * (t - self.mid)).exp();
        if d > 0.0 { self.size / d } else { f64::NAN }
    }

    /// `B0`, `B1` and `B2` with their standard errors (by the derivatives of the three in `p`).
    fn coefficients(&self) -> ([f64; 3], [f64; 3]) {
        let [a, b, r] = self.p;
        let back = (-r * self.mid).exp();
        let j = [
            [1.0 / self.size, 0.0, 0.0],
            [0.0, back / self.size, -self.mid * b * back / self.size],
            [0.0, 0.0, r.exp()],
        ];
        let se = j.map(|g| {
            let v: f64 = (0..3).map(|i| (0..3).map(|k| g[i] * self.cov[i][k] * g[k]).sum::<f64>()).sum();
            v.max(0.0).sqrt()
        });
        ([a / self.size, b * back / self.size, r.exp()], se)
    }
}

/// The residuals of `z = 1 / (a + b e^(r u))`, their sum of squares and the derivatives of the curve; `None` where the
/// curve has a pole among the data.
type LogisticPoint = (Vec<f64>, f64, Vec<[f64; 3]>);

fn logistic_at(z: &[f64], u: &[f64], p: [f64; 3]) -> Option<LogisticPoint> {
    let mut rest = Vec::with_capacity(z.len());
    let mut jac = Vec::with_capacity(z.len());
    for (v, u) in z.iter().zip(u) {
        let e = (p[2] * u).exp();
        let d = p[0] + p[1] * e;
        if !(d.is_finite() && d > 0.0) {
            return None;
        }
        let f = 1.0 / d;
        rest.push(v - f);
        jac.push([-f * f, -f * f * e, -f * f * p[1] * u * e]);
    }
    let ss = rest.iter().map(|e| e * e).sum::<f64>();
    ss.is_finite().then_some((rest, ss, jac))
}

/// Nonlinear least squares of the logistic curve: for a grid of rates the other two coefficients come from a weighted
/// straight line through `1 / y`; Levenberg-Marquardt goes on from the best of them.
fn logistic(y: &[f64]) -> Result<Logistic, SeriesError> {
    let n = y.len();
    let mid = (n as f64 + 1.0) / 2.0;
    let u: Vec<f64> = (1..=n).map(|t| t as f64 - mid).collect();
    let size = largest(y);
    let z: Vec<f64> = y.iter().map(|v| v / size).collect();
    if flat(y) {
        return Err(SeriesError::NoLogistic);
    }
    let half = u[n - 1];
    let mut starts: Vec<(f64, [f64; 3])> = Vec::new();
    for i in 0..25 {
        // From a curve that hardly bends over the series to one that is a step.
        let rate = 0.1 * 1.3f64.powi(i) / half;
        for r in [rate, -rate] {
            // 1/z = a + b e, weighted by z^4: an error of z is one of z^-2 as large in 1/z.
            let e: Vec<f64> = u.iter().map(|u| (r * u).exp()).collect();
            let w: Vec<f64> = z.iter().map(|z| z.powi(4)).collect();
            let sw: f64 = w.iter().sum();
            let of = |g: &dyn Fn(usize) -> f64| (0..n).map(|i| w[i] * g(i)).sum::<f64>() / sw;
            let (me, mq) = (of(&|i| e[i]), of(&|i| 1.0 / z[i]));
            let see = of(&|i| (e[i] - me).powi(2));
            let b = of(&|i| (e[i] - me) * (1.0 / z[i] - mq)) / see;
            let p = [mq - b * me, b, r];
            if let Some((_, ss, _)) = logistic_at(&z, &u, p) {
                starts.push((ss, p));
            }
        }
    }
    starts.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut best: Option<(f64, [f64; 3], Vec<[f64; 3]>)> = None;
    for (_, start) in starts.into_iter().take(4) {
        if let Some(r) = logistic_search(&z, &u, start)
            && best.as_ref().is_none_or(|b| r.0 < b.0)
        {
            best = Some(r);
        }
    }
    let (ss, p, jac) = best.ok_or(SeriesError::NoLogistic)?;
    // A rate that goes to 0, or a second term that is lost beside the first, is another curve than this one.
    let turn = p[1].abs() * ((p[2] * half).exp() - (-p[2] * half).exp()).abs();
    if p[2].abs() * half < 1e-3 || turn < 1e-9 * p[0].abs() {
        return Err(SeriesError::NoLogistic);
    }
    let normal = normal_equations(&jac, None).0;
    let cov = invert3(&normal).ok_or(SeriesError::NoLogistic)?;
    let ss = if ss <= rounding_at(n, 16.0, 0.0) { 0.0 } else { ss };
    let s2 = if n > 3 { ss / (n - 3) as f64 } else { f64::NAN };
    Ok(Logistic { size, mid, p, cov: cov.map(|r| r.map(|v| v * s2)) })
}

fn normal_equations(jac: &[[f64; 3]], rest: Option<&[f64]>) -> ([[f64; 3]; 3], [f64; 3]) {
    let (mut a, mut g) = ([[0.0; 3]; 3], [0.0; 3]);
    for (t, j) in jac.iter().enumerate() {
        for i in 0..3 {
            for k in 0..3 {
                a[i][k] += j[i] * j[k];
            }
            g[i] += j[i] * rest.map_or(0.0, |r| r[t]);
        }
    }
    (a, g)
}

/// The inverse of a symmetric 3 x 3 matrix, scaled to a unit diagonal; `None` when it is singular.
fn invert3(a: &[[f64; 3]; 3]) -> Option<[[f64; 3]; 3]> {
    let s: [f64; 3] = std::array::from_fn(|i| a[i][i].sqrt());
    if s.iter().any(|v| !(v.is_finite() && *v > 0.0)) {
        return None;
    }
    let m = nalgebra::Matrix3::from_fn(|i, k| a[i][k] / (s[i] * s[k]));
    let inv = m.cholesky()?.inverse();
    let out: [[f64; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|k| inv[(i, k)] / (s[i] * s[k])));
    out.iter().flatten().all(|v| v.is_finite()).then_some(out)
}

/// Levenberg-Marquardt from `p`; `None` when it does not settle.
fn logistic_search(z: &[f64], u: &[f64], mut p: [f64; 3]) -> Option<(f64, [f64; 3], Vec<[f64; 3]>)> {
    let (mut rest, mut ss, mut jac) = logistic_at(z, u, p)?;
    let mut lambda = 1e-3;
    for _ in 0..500 {
        let (a, g) = normal_equations(&jac, Some(&rest));
        let mut moved = None;
        while lambda < 1e12 {
            let mut m = a;
            for (i, row) in m.iter_mut().enumerate() {
                row[i] *= 1.0 + lambda;
            }
            if let Some(inv) = invert3(&m) {
                let step: [f64; 3] = std::array::from_fn(|i| (0..3).map(|k| inv[i][k] * g[k]).sum());
                let q: [f64; 3] = std::array::from_fn(|i| p[i] + step[i]);
                if let Some((r, s, j)) = logistic_at(z, u, q)
                    && s <= ss
                {
                    let small = step.iter().zip(&q).all(|(d, v)| d.abs() <= 1e-11 * v.abs().max(1e-6));
                    (moved, p, rest, ss, jac) = (Some(small), q, r, s, j);
                    lambda = (lambda / 10.0).max(1e-14);
                    break;
                }
            }
            lambda *= 10.0;
        }
        match moved {
            // No shorter step helps either: the last digits are reached.
            None | Some(true) => return Some((ss, p, jac)),
            Some(false) => {}
        }
    }
    None
}

/// A series split into a trend line, a seasonal pattern and what is left.
#[derive(Debug, Clone, PartialEq)]
pub struct LineDecomposition {
    /// Intercept and slope of the trend, or its mean alone.
    pub coefficients: Vec<Coefficient>,
    pub accuracy: Accuracy,
    /// The seasonal index of each position in the period.
    pub indices: Vec<f64>,
    pub trend: Vec<f64>,
    pub seasonal: Vec<f64>,
    /// The data without the trend.
    pub detrended: Vec<f64>,
    /// The data without the season.
    pub adjusted: Vec<f64>,
    pub fitted: Vec<f64>,
    /// Data minus fit, for both models.
    pub residual: Vec<f64>,
    /// The standard deviation of the detrended data of each position, as a percentage of the sum over the positions.
    pub variation: Vec<f64>,
    pub forecast: Vec<f64>,
}

/// Decomposes `y` with period `m` as Origin's app does: the seasonal index of a position is the median of `y` against
/// the centred moving average, adjusted to average 0 (additive) or 1 (multiplicative); the trend is the straight line
/// (`with_trend`) or the mean of the data without the season. `h` forecasts go on along the trend.
pub fn decompose_line(
    y: &[f64],
    m: usize,
    model: DecomposeModel,
    with_trend: bool,
    h: usize,
) -> Result<LineDecomposition, DecomposeError> {
    let (_, against) = detrended_by_moving_average(y, m, model)?;
    let n = y.len();
    let additive = model == DecomposeModel::Additive;
    let mut indices: Vec<f64> = (0..m)
        .map(|k| {
            let mut v: Vec<f64> = against.iter().skip(k).step_by(m).copied().filter(|v| v.is_finite()).collect();
            v.sort_by(f64::total_cmp);
            let mid = v.len() / 2;
            if v.len() % 2 == 1 { v[mid] } else { 0.5 * (v[mid - 1] + v[mid]) }
        })
        .collect();
    // Medians that are only the rounding of the data are no season.
    if additive && indices.iter().map(|v| v * v).sum::<f64>() <= rounding_at(m, largest(y), 0.0) {
        indices.fill(0.0);
    }
    let level = mean(&indices);
    indices.iter_mut().for_each(|v| if additive { *v -= level } else { *v /= level });
    let join = |t: f64, i: usize| if additive { t + indices[i % m] } else { t * indices[i % m] };
    let adjusted: Vec<f64> =
        y.iter().enumerate().map(|(i, v)| if additive { v - indices[i % m] } else { v / indices[i % m] }).collect();
    let (coefficients, trend): (Vec<Coefficient>, Vec<f64>) = if with_trend {
        let f = TimeFit::new(&adjusted, 1);
        let c = f.powers()[..2].iter().map(|(v, se)| Coefficient::new(*v, *se, f.df)).collect();
        (c, (1..=n + h).map(|t| f.at(t as f64)).collect())
    } else {
        let v = mean(&adjusted);
        (vec![Coefficient { value: v, se: f64::NAN, t: f64::NAN, p: f64::NAN }], vec![v; n + h])
    };
    let fitted: Vec<f64> = (0..n).map(|i| join(trend[i], i)).collect();
    let accuracy = accuracy(y, &fitted);
    let exact = accuracy.msd == 0.0;
    let residual = y.iter().zip(&fitted).map(|(v, f)| if exact { 0.0 } else { v - f }).collect();
    let detrended: Vec<f64> = y
        .iter()
        .zip(&trend)
        .map(|(v, t)| if additive { v - t } else { v / t })
        .map(|v| if v.is_finite() { v } else { f64::NAN })
        .collect();
    let spreads: Vec<f64> = (0..m)
        .map(|k| {
            let v: Vec<f64> = detrended.iter().skip(k).step_by(m).copied().collect();
            // The detrended value of an exact series is its index but for rounding.
            if exact || flat(&v) {
                0.0
            } else {
                (centred(&v).iter().map(|x| x * x).sum::<f64>() / (v.len() - 1) as f64).sqrt()
            }
        })
        .collect();
    let total: f64 = spreads.iter().sum();
    Ok(LineDecomposition {
        coefficients,
        accuracy,
        seasonal: (0..n).map(|i| indices[i % m]).collect(),
        forecast: (n..n + h).map(|i| join(trend[i], i)).collect(),
        variation: spreads.iter().map(|s| if total > 0.0 { 100.0 * s / total } else { f64::NAN }).collect(),
        trend: trend[..n].to_vec(),
        indices,
        detrended,
        adjusted,
        fitted,
        residual,
    })
}

/// A moving average.
#[derive(Debug, Clone, PartialEq)]
pub struct MovingAverage {
    /// The averages, at the last value of each window or at its centre; NaN where the window leaves the series.
    pub smoothed: Vec<f64>,
    /// The one-step forecasts: the mean of the `m` values before each value.
    pub fitted: Vec<f64>,
    pub residual: Vec<f64>,
    pub accuracy: Accuracy,
    /// The mean of the last `m` values, for every step ahead.
    pub forecast: Vec<f64>,
    /// The limits `forecast -+ z sqrt(MSD)`, the same for every step.
    pub lower: Vec<f64>,
    pub upper: Vec<f64>,
}

/// Smooths `y` by moving averages of `m` values, forecasts `h` steps and puts limits at `confidence` around them.
pub fn moving_average(
    y: &[f64],
    m: usize,
    centre: bool,
    h: usize,
    confidence: f64,
) -> Result<MovingAverage, SeriesError> {
    if m == 0 {
        return Err(SeriesError::BadLength(m));
    }
    complete(y, m + 1)?;
    let n = y.len();
    // Each window's own mean about its first value: a running sum would carry its rounding through the series.
    let at = |end: usize| {
        let w = &y[end + 1 - m..=end];
        let first = w[0];
        first + w.iter().map(|v| v - first).sum::<f64>() / m as f64
    };
    let trailing: Vec<f64> = (0..n).map(|i| if i + 1 >= m { at(i) } else { f64::NAN }).collect();
    let smoothed = if centre {
        let half = m / 2;
        (0..n)
            .map(|i| match (m % 2, i >= half && i + half < n) {
                (1, true) => trailing[i + half],
                (0, true) => 0.5 * (trailing[i + half - 1] + trailing[i + half]),
                _ => f64::NAN,
            })
            .collect()
    } else {
        trailing.clone()
    };
    let fitted: Vec<f64> = (0..n).map(|i| if i == 0 { f64::NAN } else { trailing[i - 1] }).collect();
    let accuracy = accuracy(y, &fitted);
    let last = trailing[n - 1];
    let z = statrs::distribution::Normal::new(0.0, 1.0)
        .map(|d| statrs::distribution::ContinuousCDF::inverse_cdf(&d, 0.5 + confidence / 2.0))
        .unwrap_or(f64::NAN);
    let half = z * accuracy.rmsd();
    Ok(MovingAverage {
        smoothed,
        residual: y.iter().zip(&fitted).map(|(v, f)| v - f).collect(),
        fitted,
        accuracy,
        forecast: vec![last; h],
        lower: vec![last - half; h],
        upper: vec![last + half; h],
    })
}

/// The smoothing constants of the exponential smoothing that forecasts like the ARIMA model of largest likelihood:
/// `[alpha]` from ARIMA(0,1,1), or `[alpha, gamma]` of the smoothing with a trend from ARIMA(0,2,2). With `w_t = e_t -
/// ma_1 e_(t-1) - ma_2 e_(t-2)` they are `alpha = 1 - ma_1`, or `alpha = 1 + ma_2` and `gamma = (2 - alpha - ma_1) /
/// alpha`. Values outside `[0, 1]` are put on its edge.
pub fn arima_weights(y: &[f64], trend: bool) -> Result<Vec<f64>, SeriesError> {
    complete(y, if trend { 7 } else { 5 })?;
    let (d, q) = if trend { (2, 2) } else { (1, 1) };
    let order = ArimaOrder { d, q, ..Default::default() };
    // Over the size of the data: the coefficients do not depend on the unit.
    let size = largest(y);
    if flat(y) {
        return Err(SeriesError::NoWeights("the values do not change".into()));
    }
    let scaled: Vec<f64> = y.iter().map(|v| v / size).collect();
    let fit = fit_with(&scaled, order, 0, Method::Ml).map_err(|e| SeriesError::NoWeights(e.to_string()))?;
    // The ARIMA tool writes the moving average with plus signs.
    let ma: Vec<f64> = fit.params.iter().map(|v| -v).collect();
    if fit.ss == 0.0 {
        return Err(SeriesError::NoWeights("the series has no scatter".into()));
    }
    let edge = |v: f64| v.clamp(0.0, 1.0);
    Ok(if trend {
        let alpha = edge(1.0 + ma[1]);
        vec![alpha, if alpha > 0.0 { edge((2.0 - alpha - ma[0]) / alpha) } else { 0.0 }]
    } else {
        vec![edge(1.0 - ma[0])]
    })
}

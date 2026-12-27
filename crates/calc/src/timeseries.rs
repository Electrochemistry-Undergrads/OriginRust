//! Tools of Origin's Time Series Analysis app (T776, `docs/spec/statistics.md` sections 40, 42, 57 and 58): the
//! accuracy measures, trend analysis, decomposition by a trend line, moving average smoothing and the smoothing
//! constants of the "optimal ARIMA" model.
//!
//! The formulas follow OriginLab's published algorithm pages of the app. `crates/calc/tests/it/origin_published_tsa.rs`
//! reproduces the numbers printed in its tutorials; `crates/calc/tests/it/timeseries_reference.rs` compares with numpy
//! and scipy (`tools/timeseries-ref.py`). Time is the position `1..=n` of the value in the series, never its X.

use crate::arima::{ArimaOrder, Method, fit_with};
use crate::decompose::{DecomposeError, DecomposeModel, detrended_by_moving_average, snap};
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
                "no logistic curve 1 / (B0 + B1 B2^t) fits: the values do not level off, change in one step, or have no \
                 trend at all",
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

/// `y = size / (a + b e^(r u))` with `u = t - mid`; `b` and `r` are the coefficients that the search moves. `mid` is the
/// middle of the series, or for a curve that turns in a short stretch of a long one the time of its turn.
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

    /// `B0`, `B1` and `B2` with their standard errors (by the derivatives of the three in `p`). `B1` is `b e^(-r mid)`:
    /// NaN where that leaves the range of numbers, as for a fast curve that turns far from `t = 0`.
    fn coefficients(&self) -> ([f64; 3], [f64; 3]) {
        let [a, b, r] = self.p;
        let scale = (-r * self.mid).exp() / self.size;
        let form = |g: [f64; 3]| {
            let v: f64 = (0..3).map(|i| (0..3).map(|k| g[i] * self.cov[i][k] * g[k]).sum::<f64>()).sum();
            v.max(0.0).sqrt()
        };
        let mut b1 = (b * scale, 0.0);
        // The scale stays outside the quadratic form: its square leaves the range long before it does.
        b1.1 = scale.abs() * form([0.0, 1.0, -self.mid * b]);
        if !(b1.0.is_normal() && b1.1.is_finite()) {
            b1 = (f64::NAN, f64::NAN);
        }
        let se = [form([1.0 / self.size, 0.0, 0.0]), b1.1, form([0.0, 0.0, r.exp()])];
        ([a / self.size, b1.0, r.exp()], se)
    }
}

/// How the search writes the curve `z = 1 / d(u)`.
#[derive(Clone, Copy, PartialEq)]
enum LogisticForm {
    /// `d = a + b e^(r u)`, for curves that bend much over the series.
    Steep,
    /// `d = c + s (e^(r u) - 1) / r`, the same curve with `c = a + b` and `s = b r`. Where the curve hardly bends `a` and
    /// `b` grow without limit against each other; these stay as they are, and `r` can pass through 0.
    Slight,
}

/// The residuals of the curve at `p`, their sum of squares, its derivatives in `p`, and the sum of each residual times
/// the second derivatives: what the exact second derivatives of the sum of squares have beside `J' J`.
struct LogisticPoint {
    rest: Vec<f64>,
    ss: f64,
    jac: Vec<[f64; 3]>,
    bend: [[f64; 3]; 3],
}

/// Past `b e^x = e^300` the curve is 0 beside the data.
const STEEPEST: f64 = 300.0;
/// The largest `x` whose `e^x` is still squared in the normal equations.
const LARGEST_EXPONENT: f64 = 345.0;

/// The curve of [`Logistic::at`] and its derivatives at every value. The exponent is never cut: that would be another
/// curve, with a second level. `None` where the curve has a pole among the data, or where `p` would have to count from
/// another time to be worked with ([`from_its_turn`]).
fn logistic_at(z: &[f64], u: &[f64], p: [f64; 3], form: LogisticForm) -> Option<LogisticPoint> {
    let mut rest = Vec::with_capacity(z.len());
    let mut jac = Vec::with_capacity(z.len());
    let mut bend = [[0.0; 3]; 3];
    for (v, u) in z.iter().zip(u) {
        let x = p[2] * u;
        if x > STEEPEST && x + p[1].abs().ln() > STEEPEST {
            // The second term (with its sign in the slight form) is beyond the data.
            let sign = if form == LogisticForm::Steep { p[1] } else { p[1] * p[2] };
            if sign <= 0.0 {
                return None;
            }
            rest.push(*v);
            jac.push([0.0; 3]);
            continue;
        }
        if x > LARGEST_EXPONENT {
            return None;
        }
        let e = x.exp();
        // `d = p0 + p1 g`, with `g` and its two derivatives in the rate.
        let (g, dg, ddg) = match form {
            LogisticForm::Steep => (e, u * e, u * u * e),
            LogisticForm::Slight if x.abs() < 1e-3 => (
                u * (1.0 + x * (0.5 + x * (1.0 / 6.0 + x / 24.0))),
                u * u * (0.5 + x * (1.0 / 3.0 + x * (0.125 + x / 30.0))),
                u * u * u * (1.0 / 3.0 + x * (0.25 + x * (0.1 + x / 36.0))),
            ),
            LogisticForm::Slight => {
                let g = x.exp_m1() / p[2];
                let dg = (u * e - g) / p[2];
                (g, dg, (u * u * e - 2.0 * dg) / p[2])
            }
        };
        let d = p[0] + p[1] * g;
        if !(d.is_finite() && d > 0.0) {
            return None;
        }
        let f = 1.0 / d;
        let r = v - f;
        rest.push(r);
        jac.push([-f * f, -f * f * g, -f * f * p[1] * dg]);
        let slope = [1.0, g, p[1] * dg];
        for i in 0..3 {
            for k in 0..3 {
                bend[i][k] += r * 2.0 * (f * slope[i]) * (f * slope[k]) * f;
            }
        }
        bend[1][2] -= r * f * f * dg;
        bend[2][1] -= r * f * f * dg;
        bend[2][2] -= r * f * f * p[1] * ddg;
    }
    let ss = rest.iter().map(|e| e * e).sum::<f64>();
    ss.is_finite().then_some(LogisticPoint { rest, ss, jac, bend })
}

/// The time, from the middle, where a step between two levels fits `z` best.
fn step_time(z: &[f64], u: &[f64]) -> f64 {
    let n = z.len();
    let level = mean(z);
    let mut before = 0.0;
    let mut best = (0.0, 0.0);
    for k in 1..n {
        before += z[k - 1] - level;
        let gain = before * before * (1.0 / k as f64 + 1.0 / (n - k) as f64);
        if gain > best.0 {
            best = (gain, u[k - 1] + 0.5);
        }
    }
    best.1
}

/// A curve that the search starts from or ends at: its sum of squares, `p`, and the time `p` counts from.
#[derive(Clone, Copy)]
struct Candidate {
    ss: f64,
    p: [f64; 3],
    origin: f64,
}

/// `p` of the steep form, counted from a time near its turn where `b` there is far from 1: `b` then never has to
/// balance a huge power. The curve is the same.
fn from_its_turn(c: Candidate) -> Candidate {
    let [a, b, r] = c.p;
    let shift = b.abs().ln() / r;
    if b == 0.0 || !shift.is_finite() || (r * shift).abs() <= 200.0 {
        return c;
    }
    Candidate { p: [a, b.signum(), r], origin: c.origin - shift, ..c }
}

/// Nonlinear least squares of the logistic curve: for a grid of rates the other two coefficients come from a weighted
/// straight line through `1 / y`; Levenberg-Marquardt goes on from the best of them of each kind. The exponential counts
/// from the middle of the series, and also from the time of its sharpest step, for the turn of a long series.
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
    let step = step_time(&z, &u);
    let from = |origin: f64| -> Vec<f64> { u.iter().map(|u| u - origin).collect() };
    // The level on each side of the step.
    let sides = {
        let before = u.iter().take_while(|u| **u < step).count().clamp(1, n - 1);
        [mean(&z[..before]), mean(&z[before..])]
    };
    // The best start of each direction and kind among slight, moderate, steep and very steep bends: they can lead to
    // different optima. The kinds are the straight line from the middle and from the step, and a turn at the step.
    let mut starts: [Option<Candidate>; 24] = [None; 24];
    for (which, origin) in [0.0, step].into_iter().enumerate() {
        let v = from(origin);
        // From a curve that hardly bends over the series to one that is a step between two of its values.
        for i in 0.. {
            let rate = 0.1 * 1.3f64.powi(i) / half;
            if i >= 25 && rate > 3.0 {
                break;
            }
            for r in [rate, -rate] {
                // 1/z = a + b e, weighted by z^4: an error of z is one of z^-2 as large in 1/z. Values where the power
                // is out of range have no say.
                let e: Vec<f64> = v.iter().map(|v| (r * v).min(STEEPEST).exp()).collect();
                let w: Vec<f64> =
                    z.iter().zip(&v).map(|(z, v)| if r * v > STEEPEST { 0.0 } else { z.powi(4) }).collect();
                let sw: f64 = w.iter().sum();
                let of = |g: &dyn Fn(usize) -> f64| (0..n).map(|i| w[i] * g(i)).sum::<f64>() / sw;
                let (me, mq) = (of(&|i| e[i]), of(&|i| 1.0 / z[i]));
                let see = of(&|i| (e[i] - me).powi(2));
                let b = of(&|i| (e[i] - me) * (1.0 / z[i] - mq)) / see;
                let group = [1.0, 5.0, 55.0].iter().filter(|v| rate * half > **v).count();
                let mut keep = |kind: usize, p: [f64; 3]| {
                    if let Some(at) = logistic_at(&z, &v, p, LogisticForm::Steep) {
                        let slot = &mut starts[8 * kind + 2 * group + usize::from(r < 0.0)];
                        if slot.is_none_or(|s| at.ss < s.ss) {
                            *slot = Some(Candidate { ss: at.ss, p, origin });
                        }
                    }
                };
                keep(which, [mq - b * me, b, r]);
                // A rising curve (r < 0) has its upper level after the step, a falling one before it.
                let upper = sides[usize::from(r < 0.0)];
                if which == 1 && upper > 0.0 {
                    keep(2, [0.5 / upper, 0.5 / upper, r]);
                    keep(2, [1.0 / upper, 1.0 / upper, r]);
                }
            }
        }
    }
    // A search from every start; those that have not settled and are still near the best go on, with second derivatives.
    // The others creep along a curve that hardly bends, far above the best.
    let search = |c: Candidate, newton: bool| {
        let steps = if newton { 400 } else { 100 };
        let c = if c.p[2].abs() * half < 2.0 { c } else { from_its_turn(c) };
        let v = from(c.origin);
        let [a, b, r] = c.p;
        let (ss, p, settled) = if r.abs() * half < 2.0 {
            let (ss, [c, s, r], settled) =
                logistic_search(&z, &v, [a + b, b * r, r], LogisticForm::Slight, steps, newton)?;
            (ss, [c - s / r, s / r, r], settled)
        } else {
            logistic_search(&z, &v, [a, b, r], LogisticForm::Steep, steps, newton)?
        };
        Some((Candidate { ss, p, ..c }, settled))
    };
    // A rate that jumps by e^9 from one value to the next leaves at most one value on the way between the two levels:
    // the data do not fix such a rate, unless the curve goes through all of them.
    let is_step = |c: &Candidate| c.p[2].abs() > 9.0 && c.ss > rounding_at(n, 16.0, 0.0);
    let first: Vec<(Candidate, bool)> = starts.into_iter().flatten().filter_map(|c| search(c, false)).collect();
    let near = 2.0 * first.iter().filter(|(c, _)| !is_step(c)).map(|(c, _)| c.ss).fold(f64::INFINITY, f64::min);
    // One that still has not settled runs on towards the edge of what the model can be, and does not count.
    let best = first
        .into_iter()
        .filter_map(|(c, settled)| match settled {
            true => Some(c),
            false if c.ss <= near => search(c, true).filter(|f| f.1).map(|f| f.0),
            false => None,
        })
        .filter(|c| !is_step(c))
        .min_by(|a, b| a.ss.total_cmp(&b.ss));
    let Candidate { ss, p, origin } = from_its_turn(best.ok_or(SeriesError::NoLogistic)?);
    let v = from(origin);
    // A rate that goes to 0, or a second term that is lost beside the first, is another curve than this one.
    let end = |v: f64| (p[2] * v).exp();
    let turn = p[1].abs() * (end(v[n - 1]) - end(v[0])).abs();
    if p[2].abs() * half < 1e-3 || turn < 1e-9 * p[0].abs() {
        return Err(SeriesError::NoLogistic);
    }
    let at = logistic_at(&z, &v, p, LogisticForm::Steep).ok_or(SeriesError::NoLogistic)?;
    let normal = normal_equations(&at.jac, None).0;
    let cov = invert3(&normal).ok_or(SeriesError::NoLogistic)?;
    let ss = if ss <= rounding_at(n, 16.0, 0.0) { 0.0 } else { ss };
    let s2 = if n > 3 { ss / (n - 3) as f64 } else { f64::NAN };
    Ok(Logistic { size, mid: mid + origin, p, cov: cov.map(|r| r.map(|v| v * s2)) })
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

/// Levenberg-Marquardt from `p`. With `newton` it takes the exact second derivatives where they are positive definite:
/// the step without them crawls when the scatter is large. The flag says whether the search settled within `steps`.
fn logistic_search(
    z: &[f64],
    u: &[f64],
    mut p: [f64; 3],
    form: LogisticForm,
    steps: usize,
    newton: bool,
) -> Option<(f64, [f64; 3], bool)> {
    let mut at = logistic_at(z, u, p, form)?;
    let mut lambda = 1e-3;
    let mut settled = false;
    for _ in 0..steps {
        let (a, g) = normal_equations(&at.jac, Some(&at.rest));
        // What a full step could still take off the sum of squares is far below what the scatter lets one see.
        if let Some(inv) = invert3(&a) {
            let gain: f64 = (0..3).map(|i| (0..3).map(|k| g[i] * inv[i][k] * g[k]).sum::<f64>()).sum();
            if gain <= 1e-18 * at.ss {
                settled = true;
                break;
            }
        }
        let exact: [[f64; 3]; 3] = std::array::from_fn(|i| std::array::from_fn(|k| a[i][k] - at.bend[i][k]));
        let h = if newton && invert3(&exact).is_some() { exact } else { a };
        let mut moved = None;
        while lambda < 1e12 {
            let mut m = h;
            for (i, row) in m.iter_mut().enumerate() {
                row[i] *= 1.0 + lambda;
            }
            if let Some(inv) = invert3(&m) {
                let step: [f64; 3] = std::array::from_fn(|i| (0..3).map(|k| inv[i][k] * g[k]).sum());
                let q: [f64; 3] = std::array::from_fn(|i| p[i] + step[i]);
                if let Some(next) = logistic_at(z, u, q, form)
                    && next.ss <= at.ss
                {
                    let small = step.iter().zip(&q).all(|(d, v)| d.abs() <= 1e-11 * v.abs().max(1e-6));
                    (moved, p, at) = (Some(small), q, next);
                    lambda = (lambda / 10.0).max(1e-14);
                    break;
                }
            }
            lambda *= 10.0;
        }
        // No shorter step helps either: the last digits are reached.
        if moved != Some(false) {
            settled = true;
            break;
        }
    }
    Some((at.ss, p, settled))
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
    let size = largest(y);
    if additive {
        snap(&mut indices, 0.0, size);
    }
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
    let mut residual: Vec<f64> = y.iter().zip(&fitted).map(|(v, f)| if exact { 0.0 } else { v - f }).collect();
    snap(&mut residual, 0.0, size);
    let mut detrended: Vec<f64> = y
        .iter()
        .zip(&trend)
        .map(|(v, t)| if additive { v - t } else { v / t })
        .map(|v| if v.is_finite() { v } else { f64::NAN })
        .collect();
    if additive {
        snap(&mut detrended, 0.0, size);
    }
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

/// The smoothing constants of the exponential smoothing that forecasts like an ARIMA model: `[alpha]` from ARIMA(0,1,1),
/// or `[alpha, gamma]` of the smoothing with a trend from ARIMA(0,2,2). With `w_t = e_t - ma_1 e_(t-1) - ma_2 e_(t-2)`
/// they are `alpha = 1 - ma_1`, or `alpha = 1 + ma_2` and `gamma = (2 - alpha - ma_1) / alpha`, kept in `[0, 1]`.
///
/// The first model is fitted by unconditional least squares and the second by its exact likelihood, because these are
/// the criteria that give the constants printed in OriginLab's tutorials (0.24591 for the Nile, where the likelihood
/// gives 0.26706; 0.68127 and 3.3e-4 for the electricity sales, where least squares gives 0.54671 and 0).
pub fn arima_weights(y: &[f64], trend: bool) -> Result<Vec<f64>, SeriesError> {
    complete(y, if trend { 7 } else { 5 })?;
    // Over the size of the data: the coefficients do not depend on the unit.
    let size = largest(y);
    if flat(y) {
        return Err(SeriesError::NoWeights("the values do not change".into()));
    }
    let scaled: Vec<f64> = y.iter().map(|v| v / size).collect();
    if !trend {
        let steps: Vec<f64> = scaled.windows(2).map(|w| w[1] - w[0]).collect();
        return Ok(vec![least_squares_weight(&steps)]);
    }
    let order = ArimaOrder { d: 2, q: 2, ..Default::default() };
    let fit = fit_with(&scaled, order, 0, Method::Ml).map_err(|e| SeriesError::NoWeights(e.to_string()))?;
    // The ARIMA tool writes the moving average with plus signs.
    let ma: Vec<f64> = fit.params.iter().map(|v| -v).collect();
    if fit.ss == 0.0 {
        return Err(SeriesError::NoWeights("the series has no scatter".into()));
    }
    let edge = |v: f64| v.clamp(0.0, 1.0);
    let alpha = edge(1.0 + ma[1]);
    Ok(vec![alpha, if alpha > 0.0 { edge((2.0 - alpha - ma[0]) / alpha) } else { 0.0 }])
}

/// The `alpha` in `[0, 1]` with the smallest unconditional sum of squares `w' V^-1 w` of `w_t = e_t - (1 - alpha)
/// e_(t-1)`, `V` the covariance of `w` over the variance of `e`.
fn least_squares_weight(w: &[f64]) -> f64 {
    let sum = |alpha: f64| {
        let ma = 1.0 - alpha;
        let full = 1.0 + ma * ma;
        // The innovations of `w` and their variances, one value after the other.
        let (mut e, mut v, mut ss) = (0.0, f64::INFINITY, 0.0);
        for w in w {
            e = w + ma / v * e;
            v = full - ma * ma / v;
            ss += e * e / v;
        }
        ss
    };
    let steps = 200;
    let at = |i: usize| i as f64 / steps as f64;
    let best = (0..=steps).min_by(|a, b| sum(at(*a)).total_cmp(&sum(at(*b)))).unwrap_or(0);
    let (mut a, mut b) = (at(best.saturating_sub(1)), at((best + 1).min(steps)));
    // Golden section between the neighbours of the best step.
    let g = 0.5 * (5f64.sqrt() - 1.0);
    let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
    let (mut fc, mut fd) = (sum(c), sum(d));
    for _ in 0..60 {
        if fc < fd {
            (b, d, fd) = (d, c, fc);
            c = b - g * (b - a);
            fc = sum(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + g * (b - a);
            fd = sum(d);
        }
    }
    let inside = 0.5 * (a + b);
    [at(best), inside].into_iter().min_by(|a, b| sum(*a).total_cmp(&sum(*b))).unwrap_or(inside)
}

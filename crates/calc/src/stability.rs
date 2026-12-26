//! Stability study (shelf life) after ICH Q1E, for Origin 2027's Quality improvement app "model between-batch
//! variation in stability studies" (not in Origin 2016, so nothing here is measured in Origin;
//! `docs/spec/statistics.md` section 38).
//!
//! The response of every batch is a straight line in time. Three analysis-of-covariance models are fitted by least
//! squares: separate intercepts and slopes, separate intercepts with a common slope, and one line. Poolability is
//! tested at `alpha` (0.25 in ICH Q1E): equal slopes by `F = ((SSE_2 - SSE_1) / (g - 1)) / (SSE_1 / (n - 2g))`; if
//! they are not rejected, equal intercepts by `F = ((SSE_3 - SSE_2) / (g - 1)) / (SSE_2 / (n - g - 1))`. The chosen
//! model gives each batch's mean line and its confidence bound `yhat -+ t sqrt(MSE x0' (X'X)^-1 x0)` on the
//! model's residual degrees of freedom: one-sided at the confidence level for one specification limit, two-sided
//! for two. A batch's shelf life is the first time from 0 where a bound reaches a limit; the study's is the smallest.
//! Time 0 is the start of storage: dates must be turned into ages first (`argos_core` does it).
//! Checked against numpy/scipy in `crates/calc/tests/it/stability_reference.rs` (made by `tools/stability-ref.py`).

use statrs::distribution::{ContinuousCDF, StudentsT};

/// Which analysis-of-covariance model the poolability tests chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StabilityModel {
    /// Every batch its own intercept and slope.
    Separate,
    /// Separate intercepts, a common slope.
    CommonSlope,
    /// One line for all batches.
    Pooled,
}

impl StabilityModel {
    pub fn name(self) -> &'static str {
        match self {
            StabilityModel::Separate => "separate intercepts and slopes",
            StabilityModel::CommonSlope => "separate intercepts, common slope",
            StabilityModel::Pooled => "one line for all batches",
        }
    }
}

/// The options of the study.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StabilityOptions {
    pub lower: Option<f64>,
    pub upper: Option<f64>,
    /// Confidence level of the bounds (0.95).
    pub confidence: f64,
    /// Significance level of the poolability tests (0.25).
    pub alpha: f64,
}

impl Default for StabilityOptions {
    fn default() -> Self {
        StabilityOptions { lower: None, upper: None, confidence: 0.95, alpha: 0.25 }
    }
}

/// The fitted study.
#[derive(Debug, Clone, PartialEq)]
pub struct Stability {
    pub model: StabilityModel,
    /// p-values of equal slopes and of equal intercepts (NaN when not tested).
    pub p_slopes: f64,
    pub p_intercepts: f64,
    /// Per batch: number of points, intercept and slope of its line under the chosen model, shelf life.
    pub batches: Vec<BatchLine>,
    /// The smallest shelf life (infinite when no bound reaches a limit before `HORIZON` times the longest time).
    pub shelf_life: f64,
    /// Residual mean square and degrees of freedom of the chosen model, and the t quantile of the bounds.
    pub mse: f64,
    pub df: usize,
    pub t: f64,
    /// `(X'X)^-1` of the chosen model and its parameter vector (`theta`), in the model's own layout.
    inverse: Vec<Vec<f64>>,
    theta: Vec<f64>,
    groups: usize,
    clock: Clock,
    /// The mean response, which the lines were fitted about.
    level: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BatchLine {
    pub n: usize,
    pub intercept: f64,
    pub slope: f64,
    pub shelf_life: f64,
}

/// The search for a shelf life stops at this many times the longest time (the time farthest from 0).
pub const HORIZON: f64 = 10.0;

/// Why the study could not be fitted.
#[derive(Debug, Clone, PartialEq)]
pub enum StabilityError {
    NoLimits,
    LimitsReversed,
    BadLevel,
    /// A batch with fewer than two different times.
    BatchTooSmall(usize),
    NoResidualDf,
    Singular,
    /// The bound already lies beyond a limit at time 0.
    OutAtStart,
}

impl std::fmt::Display for StabilityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StabilityError::NoLimits => f.write_str("give a lower or an upper specification limit"),
            StabilityError::LimitsReversed => f.write_str("the lower specification limit must be below the upper"),
            StabilityError::BadLevel => f.write_str("the confidence and significance levels must lie between 0 and 1"),
            StabilityError::BatchTooSmall(b) => write!(f, "batch {} needs at least two different times", b + 1),
            StabilityError::NoResidualDf => f.write_str("too few points for the separate lines model"),
            StabilityError::Singular => f.write_str("the times give no straight line"),
            StabilityError::OutAtStart => f.write_str("the confidence bound is already beyond a limit at time 0"),
        }
    }
}

impl std::error::Error for StabilityError {}

/// Inverts a symmetric positive definite matrix by Gauss-Jordan elimination with partial pivoting.
pub(crate) fn invert(a: &[Vec<f64>]) -> Option<Vec<Vec<f64>>> {
    let n = a.len();
    let mut m: Vec<Vec<f64>> = a
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let mut row = r.clone();
            row.extend((0..n).map(|j| if i == j { 1.0 } else { 0.0 }));
            row
        })
        .collect();
    let scale = a.iter().flatten().fold(0.0f64, |s, v| s.max(v.abs())).max(1e-300);
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))?;
        if m[p][c].abs() <= 1e-12 * scale {
            return None;
        }
        m.swap(c, p);
        let d = m[c][c];
        for v in &mut m[c] {
            *v /= d;
        }
        let pivot = m[c].clone();
        for (r, rowr) in m.iter_mut().enumerate() {
            let f = rowr[c];
            if r != c && f != 0.0 {
                for (v, p) in rowr.iter_mut().zip(&pivot) {
                    *v -= f * p;
                }
            }
        }
    }
    Some(m.into_iter().map(|r| r[n..].to_vec()).collect())
}

/// The design row of a point of batch `b` at time `t` in a model with `g` batches.
fn row(model: StabilityModel, g: usize, b: usize, t: f64) -> Vec<f64> {
    match model {
        StabilityModel::Separate => {
            let mut r = vec![0.0; 2 * g];
            r[b] = 1.0;
            r[g + b] = t;
            r
        }
        StabilityModel::CommonSlope => {
            let mut r = vec![0.0; g + 1];
            r[b] = 1.0;
            r[g] = t;
            r
        }
        StabilityModel::Pooled => vec![1.0, t],
    }
}

/// The times of the design: about their mean and over their largest distance from it, so that a date (45000 days) or a
/// small unit does not make the matrix look singular.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Clock {
    origin: f64,
    unit: f64,
}

impl Clock {
    fn of(data: &[(usize, f64, f64)]) -> Clock {
        let times: Vec<f64> = data.iter().map(|d| d.1).collect();
        let origin = crate::util::mean(&times);
        let unit = times.iter().map(|t| (t - origin).abs()).fold(0.0, f64::max);
        Clock { origin, unit: if unit > 0.0 { unit } else { 1.0 } }
    }

    fn at(self, t: f64) -> f64 {
        (t - self.origin) / self.unit
    }
}

struct Fitted {
    theta: Vec<f64>,
    inverse: Vec<Vec<f64>>,
    sse: f64,
    p: usize,
}

/// `y_level` and `t_level` are the largest response and time before their means were taken off.
fn fit(
    model: StabilityModel,
    g: usize,
    data: &[(usize, f64, f64)],
    y_level: f64,
    t_level: f64,
) -> Result<Fitted, StabilityError> {
    let p = row(model, g, 0, 0.0).len();
    let mut xtx = vec![vec![0.0; p]; p];
    for &(b, t, _) in data {
        let r = row(model, g, b, t);
        for i in 0..p {
            for j in 0..p {
                xtx[i][j] += r[i] * r[j];
            }
        }
    }
    let inverse = invert(&xtx).ok_or(StabilityError::Singular)?;
    let residual = |theta: &[f64], b: usize, t: f64, y: f64| -> f64 {
        y - row(model, g, b, t).iter().zip(theta).map(|(a, c)| a * c).sum::<f64>()
    };
    let mut theta = vec![0.0; p];
    // Once more on what the first solution leaves, or its rounding would look like scatter.
    for _ in 0..2 {
        let mut xty = vec![0.0; p];
        for &(b, t, y) in data {
            let e = residual(&theta, b, t, y);
            for (sum, x) in xty.iter_mut().zip(row(model, g, b, t)) {
                *sum += x * e;
            }
        }
        for (i, c) in theta.iter_mut().enumerate() {
            *c += (0..p).map(|j| inverse[i][j] * xty[j]).sum::<f64>();
        }
    }
    let sse: f64 = data.iter().map(|&(b, t, y)| residual(&theta, b, t, y).powi(2)).sum();
    // Points on the lines but for rounding, that of the times included, have no error.
    let slopes = if model == StabilityModel::Pooled { &theta[1..] } else { &theta[g..] };
    let level = y_level + crate::util::largest(slopes) * t_level;
    let noise = crate::util::rounding_at(data.len(), level, data.iter().map(|d| d.2 * d.2).sum());
    Ok(Fitted { theta, inverse, sse: if sse <= noise { 0.0 } else { sse }, p })
}

/// The upper tail of F; 1 where neither model has an error (0/0), so that nothing speaks against the simpler one.
fn f_sf(f: f64, d1: f64, d2: f64) -> f64 {
    crate::anova::f_probability(f.max(0.0), d1, d2)
}

impl Stability {
    /// The fitted mean of batch `b` at time `t`.
    pub fn mean(&self, b: usize, t: f64) -> f64 {
        let above: f64 =
            row(self.model, self.groups, b, self.clock.at(t)).iter().zip(&self.theta).map(|(a, c)| a * c).sum();
        self.level + above
    }

    /// The slope of batch `b`'s line.
    fn slope(&self, b: usize) -> f64 {
        let slope = match self.model {
            StabilityModel::Separate => self.theta[self.groups + b],
            StabilityModel::CommonSlope => self.theta[self.groups],
            StabilityModel::Pooled => self.theta[1],
        };
        slope / self.clock.unit
    }

    /// The half width of the confidence bound of batch `b`'s mean at time `t`.
    pub fn half_width(&self, b: usize, t: f64) -> f64 {
        let r = row(self.model, self.groups, b, self.clock.at(t));
        let q: f64 = (0..r.len()).map(|i| (0..r.len()).map(|j| r[i] * self.inverse[i][j] * r[j]).sum::<f64>()).sum();
        self.t * (self.mse * q).sqrt()
    }
}

/// Fits the study to `(batch, time, response)` points, batches numbered from 0.
pub fn stability(data: &[(usize, f64, f64)], opts: StabilityOptions) -> Result<Stability, StabilityError> {
    if opts.lower.is_none() && opts.upper.is_none() {
        return Err(StabilityError::NoLimits);
    }
    if let (Some(l), Some(u)) = (opts.lower, opts.upper)
        && l >= u
    {
        return Err(StabilityError::LimitsReversed);
    }
    let level_ok = |v: f64| v > 0.0 && v < 1.0;
    if !level_ok(opts.confidence) || !level_ok(opts.alpha) {
        return Err(StabilityError::BadLevel);
    }
    let data: Vec<(usize, f64, f64)> =
        data.iter().copied().filter(|(_, t, y)| t.is_finite() && y.is_finite()).collect();
    let g = data.iter().map(|d| d.0 + 1).max().unwrap_or(0);
    for b in 0..g {
        let ts: Vec<f64> = data.iter().filter(|d| d.0 == b).map(|d| d.1).collect();
        if ts.iter().all(|t| Some(t) == ts.first()) {
            return Err(StabilityError::BatchTooSmall(b));
        }
    }
    let n = data.len();
    if n <= 2 * g {
        return Err(StabilityError::NoResidualDf);
    }
    let gf = g as f64;
    let clock = Clock::of(&data);
    let level = crate::util::mean(&data.iter().map(|d| d.2).collect::<Vec<_>>());
    let scaled: Vec<(usize, f64, f64)> = data.iter().map(|&(b, t, y)| (b, clock.at(t), y - level)).collect();
    let y_level = data.iter().map(|d| d.2.abs()).fold(0.0, f64::max);
    let t_level = data.iter().map(|d| d.1.abs()).fold(0.0, f64::max) / clock.unit;
    let fit = |model: StabilityModel| fit(model, g, &scaled, y_level, t_level);
    let (model, p_slopes, p_intercepts, chosen) = if g == 1 {
        (StabilityModel::Pooled, f64::NAN, f64::NAN, fit(StabilityModel::Pooled)?)
    } else {
        let m1 = fit(StabilityModel::Separate)?;
        let m2 = fit(StabilityModel::CommonSlope)?;
        let df1 = (n - 2 * g) as f64;
        let p_slopes = f_sf(((m2.sse - m1.sse) / (gf - 1.0)) / (m1.sse / df1), gf - 1.0, df1);
        if p_slopes < opts.alpha {
            (StabilityModel::Separate, p_slopes, f64::NAN, m1)
        } else {
            let m3 = fit(StabilityModel::Pooled)?;
            let df2 = (n - g - 1) as f64;
            let p_int = f_sf(((m3.sse - m2.sse) / (gf - 1.0)) / (m2.sse / df2), gf - 1.0, df2);
            if p_int < opts.alpha {
                (StabilityModel::CommonSlope, p_slopes, p_int, m2)
            } else {
                (StabilityModel::Pooled, p_slopes, p_int, m3)
            }
        }
    };
    let df = n - chosen.p;
    let two_sided = opts.lower.is_some() && opts.upper.is_some();
    let q = if two_sided { 0.5 + opts.confidence / 2.0 } else { opts.confidence };
    let t = StudentsT::new(0.0, 1.0, df as f64).map_or(f64::NAN, |d| d.inverse_cdf(q));
    let mut s = Stability {
        model,
        p_slopes,
        p_intercepts,
        batches: Vec::new(),
        shelf_life: f64::INFINITY,
        mse: chosen.sse / df as f64,
        df,
        t,
        inverse: chosen.inverse,
        theta: chosen.theta,
        groups: g,
        clock,
        level,
    };
    let end = HORIZON * data.iter().map(|d| d.1.abs()).fold(0.0, f64::max);
    for b in 0..g {
        // The margin to the nearer limit: positive while both bounds are inside.
        let margin = |t: f64| {
            let (m, h) = (s.mean(b, t), s.half_width(b, t));
            let lo = opts.lower.map_or(f64::INFINITY, |l| m - h - l);
            let hi = opts.upper.map_or(f64::INFINITY, |u| u - (m + h));
            lo.min(hi)
        };
        if margin(0.0) <= 0.0 {
            return Err(StabilityError::OutAtStart);
        }
        // The mean is linear and the half width convex in time (the norm of a linear function), so the margin is
        // concave: once it has reached 0 it never comes back, and its sign at the end tells whether there is a root.
        let mut life = f64::INFINITY;
        if margin(end) <= 0.0 {
            let (mut inside, mut outside) = (0.0, end);
            loop {
                let mid = 0.5 * (inside + outside);
                if mid <= inside || mid >= outside {
                    break;
                }
                if margin(mid) > 0.0 {
                    inside = mid;
                } else {
                    outside = mid;
                }
            }
            life = outside;
        }
        s.batches.push(BatchLine {
            n: data.iter().filter(|d| d.0 == b).count(),
            intercept: s.mean(b, 0.0),
            slope: s.slope(b),
            shelf_life: life,
        });
    }
    s.shelf_life = s.batches.iter().map(|b| b.shelf_life).fold(f64::INFINITY, f64::min);
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_batch_line_and_its_shelf_life() {
        // y = 100 - t exactly plus a small zigzag.
        let data: Vec<(usize, f64, f64)> = (0..7)
            .map(|i| (0, f64::from(i * 3), 100.0 - f64::from(i * 3) + if i % 2 == 0 { 0.2 } else { -0.2 }))
            .collect();
        let s = stability(&data, StabilityOptions { lower: Some(90.0), ..Default::default() }).unwrap();
        assert_eq!(s.model, StabilityModel::Pooled);
        assert!((s.batches[0].slope + 1.0).abs() < 0.05, "{:?}", s.batches[0]);
        // The lower bound meets 90 a little before the line does (t = 10).
        assert!(s.shelf_life < 10.0 && s.shelf_life > 9.0, "{}", s.shelf_life);
        let t = s.shelf_life;
        assert!((s.mean(0, t) - s.half_width(0, t) - 90.0).abs() < 1e-9);
    }

    #[test]
    fn a_study_that_ends_at_time_0_does_not_depend_on_the_unit() {
        // y = 100 - 0.5 t with a zigzag, sampled from -24 to 0: the bound meets 95 near 9.5 in every unit.
        let life = |unit: f64| {
            let data: Vec<(usize, f64, f64)> = (0..9)
                .map(|i| {
                    (0, unit * f64::from(3 * i - 24), 100.0 - 0.5 * f64::from(3 * i - 24) + f64::from(i % 2) * 0.2)
                })
                .collect();
            stability(&data, StabilityOptions { lower: Some(95.0), ..Default::default() }).unwrap().shelf_life / unit
        };
        let months = life(1.0);
        assert!(months > 9.0 && months < 10.5, "{months}");
        for unit in [1e-12, 30.4, 1e6, 1e12] {
            assert!((life(unit) - months).abs() < 1e-9 * months, "unit {unit}: {} vs {months}", life(unit));
        }
    }

    #[test]
    fn batches_with_one_and_the_same_value_are_pooled() {
        let data: Vec<(usize, f64, f64)> = (0..8).map(|i| (i / 4, (i % 4) as f64, 0.1)).collect();
        let s = stability(&data, StabilityOptions { lower: Some(0.05), ..Default::default() }).unwrap();
        assert_eq!((s.model, s.p_slopes, s.p_intercepts), (StabilityModel::Pooled, 1.0, 1.0));
        assert_eq!((s.mse, s.shelf_life), (0.0, f64::INFINITY));
        assert!(s.batches.iter().all(|b| b.intercept == 0.1 && b.slope == 0.0), "{:?}", s.batches);
    }

    #[test]
    fn bad_input_is_refused() {
        let d = [(0, 0.0, 1.0), (0, 1.0, 2.0), (0, 2.0, 2.5)];
        let o = StabilityOptions::default();
        assert_eq!(stability(&d, o), Err(StabilityError::NoLimits));
        let o = StabilityOptions { lower: Some(0.0), confidence: 1.0, ..Default::default() };
        assert_eq!(stability(&d, o), Err(StabilityError::BadLevel));
        let o = StabilityOptions { lower: Some(0.0), ..Default::default() };
        assert_eq!(stability(&[(0, 1.0, 1.0), (0, 1.0, 2.0), (0, 1.0, 3.0)], o), Err(StabilityError::BatchTooSmall(0)));
        assert_eq!(stability(&d[..2], o), Err(StabilityError::NoResidualDf));
        let o = StabilityOptions { lower: Some(5.0), ..Default::default() };
        assert_eq!(stability(&d, o), Err(StabilityError::OutAtStart));
    }
}

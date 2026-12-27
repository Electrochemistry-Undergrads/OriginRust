//! The peak analysis chain: baseline, find peaks, integrate every peak.
//!
//! This follows the goals of Origin's Peak Analyzer (create a baseline, subtract it, find peaks,
//! integrate peaks) as separate steps that [`analyze_peaks`] runs in order. The pieces that
//! Origin documents numerically are checked against it (`tests/it/origin_peakchain.rs`); the rules
//! are in `docs/spec/analysis-tools.md`.
//!
//! Steps:
//!
//! 1. The baseline is built from the chosen mode and subtracted from the data.
//! 2. Peaks are found on the corrected curve with one of the four methods of `pkFind`
//!    (local maximum, window search, first derivative, second derivative), optionally after
//!    smoothing, then filtered by height or number.
//! 3. Each peak is integrated between its limits: Origin's base markers ([`base_markers`]), or
//!    the half height (Argos's own). Neighbouring peaks that overlap share the valley point.
//!
//! Rows are 0-based indices here. The data must be ordered along X (rising or falling); rows
//! with a missing X or Y are skipped.

use crate::baseline::{BaselineMethod, subtract_baseline};
use crate::differentiate::{DiffOptions, differentiate};
use crate::interp::{InterpMethod, SplineBoundary};
use crate::peaks::{PeakDirection, PeakFilter, PeakOptions, find_peaks};
use crate::smooth::{SmoothOptions, smooth};

/// How peaks are located (the `method` of `pkFind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum FindMethod {
    /// A point larger than its `npts` neighbours on each side.
    #[default]
    LocalMax,
    /// The largest point of a window of `npts` points on each side.
    Window,
    /// A sign change of the first derivative from plus to minus.
    FirstDerivative,
    /// A minimum of the second derivative (also finds shoulders hidden in a bigger peak).
    SecondDerivative,
}

/// Settings of the peak search.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct FindOptions {
    pub method: FindMethod,
    /// Neighbours compared (local maximum, window search) or half the window of the derivative.
    pub npts: usize,
    /// Savitzky-Golay window (order 2) applied before the search; 0 or 1 means no smoothing.
    pub smooth_points: usize,
    pub direction: PeakDirection,
    /// Height or number filter. `Height(0.0)` keeps peaks of at least 20 % of the largest
    /// magnitude, as `pkFind` does.
    pub filter: PeakFilter,
    /// Drop peaks narrower than this FWHM (in X units); 0 keeps all.
    pub min_fwhm: f64,
    /// Search on the Fourier self-deconvolved curve (T344, Origin 2018b's FSD peak detection): bands
    /// narrowed K times so that hidden peaks become maxima; heights, widths and areas are still
    /// measured on the corrected data. `None` searches the curve itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fsd: Option<crate::fsd::FsdOptions>,
}

impl Default for FindOptions {
    fn default() -> Self {
        FindOptions {
            method: FindMethod::LocalMax,
            npts: 2,
            smooth_points: 0,
            direction: PeakDirection::Positive,
            filter: PeakFilter::Height(0.0),
            min_fwhm: 0.0,
            fsd: None,
        }
    }
}

/// Where a peak starts and ends.
#[derive(Debug, Clone, Copy, PartialEq, Default, serde::Serialize, serde::Deserialize)]
pub enum LimitMode {
    /// Origin's base markers on the corrected curve ([`base_markers`]).
    #[default]
    Baseline,
    /// Where the curve falls to half the peak height (area of the upper half only).
    HalfHeight,
    /// Origin's Fix Width For All Peaks (T800): from the centre less `left` to the centre plus `right`
    /// (X units, whichever way X runs), cut at the ends of the data. Windows may overlap.
    Fixed { left: f64, right: f64 },
    /// Origin's Width by Anchor Points (T800): from the nearest anchor point of a User Defined baseline on
    /// the left of the centre to the nearest one on its right, or to the end of the data where there is none.
    AnchorPoints,
}

/// How the baseline is made.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum ChainBaseline {
    /// Data are used as they are.
    None,
    Constant(f64),
    /// Straight line through the first and last point.
    EndPoints,
    /// Curve through given anchor points.
    Anchors(Vec<(f64, f64)>, InterpMethod),
    /// `n` anchors, each the lowest point of one of `n` equal stretches of the data (found on a
    /// lightly smoothed copy), joined by straight lines. This is Argos's own automatic mode.
    AutoMinima(usize),
    /// Origin's Baseline Mode "Constant": Y is the minimum (Origin's default), maximum, mean or
    /// median of the data.
    ConstantStat(BaselineStat),
    /// Origin's Baseline Mode "User Defined" with anchor points found by the 2nd derivative
    /// ([`second_derivative_anchors`], at most `points` of them), joined by `method`.
    SecondDerivative {
        points: usize,
        method: InterpMethod,
    },
    /// Origin's Baseline Mode "Asymmetric Least Squares Smoothing" (T318, [`crate::als_baseline`]).
    Als(crate::baseline::AlsOptions),
    /// Origin's Baseline Mode "End Points Weighted" (T328): straight lines through the data points
    /// of the two end stretches that [`end_points_weighted_anchors`] keeps; `end_percent` is the
    /// End Points(%) box (12 in Origin).
    EndPointsWeighted {
        end_percent: f64,
    },
    /// Origin's Baseline Mode "Straight Line" with typed A (Intercept) or B (Slope): `A + B x`; a
    /// `None` is the ticked Auto box, the value of the line through the first and last point
    /// ([`straight_line`], T781).
    Line {
        intercept: Option<f64>,
        slope: Option<f64>,
    },
    /// Origin's Baseline Mode "Min&Max" of the goals Find Peaks and Integrate Peaks: the minimum of the data
    /// for positive peaks and the maximum for negative ones (T781).
    MinMax,
    /// Origin's Baseline Mode "XPS": Shirley or Tougaard ([`crate::xps`], T781).
    Xps(crate::xps::XpsOptions),
}

/// Which value of the data a constant baseline takes (Origin's Constant choices).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum BaselineStat {
    #[default]
    Minimum,
    Maximum,
    Mean,
    Median,
}

impl BaselineStat {
    /// The value of the finite numbers of `y`; `None` when there is none.
    pub fn of(self, y: &[f64]) -> Option<f64> {
        let mut v: Vec<f64> = y.iter().copied().filter(|a| a.is_finite()).collect();
        if v.is_empty() {
            return None;
        }
        Some(match self {
            BaselineStat::Minimum => v.iter().copied().fold(f64::INFINITY, f64::min),
            BaselineStat::Maximum => v.iter().copied().fold(f64::NEG_INFINITY, f64::max),
            BaselineStat::Mean => v.iter().sum::<f64>() / v.len() as f64,
            BaselineStat::Median => {
                v.sort_by(f64::total_cmp);
                let n = v.len();
                if n % 2 == 1 { v[n / 2] } else { (v[n / 2 - 1] + v[n / 2]) / 2.0 }
            }
        })
    }
}

/// Everything [`analyze_peaks`] needs.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ChainOptions {
    pub baseline: ChainBaseline,
    pub find: FindOptions,
    pub limits: LimitMode,
}

impl Default for ChainOptions {
    fn default() -> Self {
        ChainOptions { baseline: ChainBaseline::None, find: FindOptions::default(), limits: LimitMode::Baseline }
    }
}

/// One peak with its integration figures (the columns of the Peak Analyzer's result table).
#[derive(Debug, Clone, PartialEq)]
pub struct PeakInfo {
    /// 0-based index of the peak point.
    pub index: usize,
    /// X of the peak point (the centre).
    pub center: f64,
    /// Height above the baseline (negative for a negative peak).
    pub height: f64,
    /// Integral between the limits of the baseline-corrected curve.
    pub area: f64,
    /// Share of the area of the whole curve, in percent.
    pub area_percent: f64,
    /// Full width at half height, interpolated. With Origin's markers it is the number Origin
    /// reports, which on flat or tied data can be no width at all (analysis-tools 11.8).
    pub fwhm: f64,
    /// Argos's own width at half height, walked out from the peak point and never beyond the
    /// limits. For what needs a real width: the minimum width filter and the start of a fit.
    pub width: f64,
    /// The part of [`PeakInfo::width`] below the centre and the part above it (in X, whichever way it runs).
    pub left_half: f64,
    pub right_half: f64,
    /// The centre of gravity of the integrated stretch, `int x F / int F`; missing when the area is
    /// nothing but the rounding of parts that cancel.
    pub centroid: f64,
    pub left_x: f64,
    pub right_x: f64,
    /// 0-based index of the first and last data point inside the limits.
    pub left_index: usize,
    pub right_index: usize,
}

/// Result of [`analyze_peaks`].
#[derive(Debug, Clone, PartialEq)]
pub struct ChainResult {
    pub baseline: Vec<f64>,
    /// Min&Max in both directions: the level the negative peaks are measured from (`baseline` and
    /// `corrected` are then those of the positive peaks).
    pub negative_baseline: Option<Vec<f64>>,
    /// The data less `negative_baseline`: the curve the negative peaks are integrated on.
    pub negative_corrected: Option<Vec<f64>>,
    /// How an XPS baseline was made (its curve is `baseline`).
    pub xps: Option<crate::xps::XpsBaseline>,
    pub corrected: Vec<f64>,
    pub peaks: Vec<PeakInfo>,
    /// The area under the whole curve, from the baseline or from Y = 0 as the peaks' areas (Origin's
    /// Curve Area); positive for a positive curve whichever way X runs.
    pub curve_area: f64,
    /// Min&Max in both directions: the same under `negative_corrected`.
    pub negative_curve_area: Option<f64>,
}

impl ChainResult {
    /// The area of the whole curve that the share of `peak` refers to.
    pub fn curve_area_for(&self, peak: &PeakInfo) -> f64 {
        self.negative_curve_area.filter(|_| peak.height < 0.0).unwrap_or(self.curve_area)
    }

    /// The baseline-corrected curve that `peak` was measured on.
    pub fn corrected_for(&self, peak: &PeakInfo) -> &[f64] {
        match &self.negative_corrected {
            Some(c) if peak.height < 0.0 => c,
            _ => &self.corrected,
        }
    }
}

/// The rows Origin's Peak Analyzer takes as baseline anchor points with its User Defined mode and
/// the 2nd Derivative method at its Auto settings ("Number of Points to Find" = `points`, 8 by
/// default; analysis-tools 11.5; Origin's `ocmath_find_baseline_part_by_small_curvature` and the pick
/// in its `auto_find_baseline_anchor_points`), by rising X:
///
/// - the data, sorted by X, is smoothed by the average of each value and up to 3 neighbours on each
///   side (as many on one side as on the other, so fewer near the ends);
/// - it is differentiated twice (the mean of the two neighbouring slopes; the one slope at an end);
/// - a row is flat when that second derivative is at most 0.05 of its largest size; a candidate is a
///   flat row whose neighbours are flat too (at an end the row itself is enough);
/// - a parabola is fitted to the candidates, and those whose distance from it is above
///   min + 0.8 (max - min) of the distances are dropped;
/// - of the N candidates left, with p = min(`points`, N) and the step (N - 1) / p (rounded down, at
///   least 1), the anchors are the candidates number 0, step, 2 step, ... (starting again at 1, 2, ...
///   when these run out), p - 1 of them, and the last candidate;
/// - with fewer than 3 candidates, or fewer than 2 left, the anchors are the two ends of the data.
///
/// Where the candidates lie exactly on a parabola (noiseless straight or parabolic stretches) the
/// distances are rounding noise and Origin drops rows that no other program can predict; Argos then
/// drops none. With exactly 3 candidates this holds on any data, noisy too, since a parabola goes
/// through 3 points: Origin may keep only 2 of them where Argos keeps all 3 (analysis-tools 11.5).
pub fn second_derivative_anchors(x: &[f64], y: &[f64], points: usize) -> Vec<usize> {
    second_derivative_anchors_smoothed(x, y, points, 3)
}

/// [`second_derivative_anchors`] with `half` neighbours on each side in the smoothing. The Peak
/// Analyzer uses 3; the Quick Peaks gadget's baseline is Origin's `bl_auto_find_baseline_points`,
/// which uses 1.
pub fn second_derivative_anchors_smoothed(x: &[f64], y: &[f64], points: usize, half: usize) -> Vec<usize> {
    let mut rows: Vec<usize> = (0..x.len().min(y.len())).filter(|&i| x[i].is_finite() && y[i].is_finite()).collect();
    rows.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
    let n = rows.len();
    if n < 3 {
        return rows;
    }
    let xs: Vec<f64> = rows.iter().map(|&i| x[i]).collect();
    let ys: Vec<f64> = rows.iter().map(|&i| y[i]).collect();
    let smoothed: Vec<f64> = (0..n)
        .map(|i| {
            let h = half.min(i).min(n - 1 - i);
            ys[i - h..=i + h].iter().sum::<f64>() / (2 * h + 1) as f64
        })
        .collect();
    let derivative = |v: &[f64]| -> Vec<f64> {
        let slope: Vec<f64> = (1..n).map(|i| (v[i] - v[i - 1]) / (xs[i] - xs[i - 1])).collect();
        (0..n).map(|i| (slope[i.saturating_sub(1)] + slope[i.min(n - 2)]) / 2.0).collect()
    };
    let d2 = derivative(&derivative(&smoothed));
    let largest = d2.iter().filter(|v| v.is_finite()).fold(0.0_f64, |m, v| m.max(v.abs()));
    let flat: Vec<bool> = d2.iter().map(|v| v.is_finite() && v.abs() <= 0.05 * largest).collect();
    let candidates: Vec<usize> =
        (0..n).filter(|&i| flat[i] && (i == 0 || i == n - 1 || (flat[i - 1] && flat[i + 1]))).collect();
    let kept = near_parabola(&xs, &ys, &candidates);
    if kept.len() < 2 {
        return vec![rows[0], rows[n - 1]];
    }
    let count = kept.len();
    let p = points.max(2).min(count);
    let step = ((count - 1) / p).max(1);
    let per_pass = (count - 1) / step;
    let mut out: Vec<usize> = (0..p - 1).map(|k| rows[kept[(k % per_pass) * step + k / per_pass]]).collect();
    out.push(rows[kept[count - 1]]);
    out.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
    out
}

/// The `candidates` (indices into `x` and `y`) that are not among the farthest from the parabola
/// fitted to all of them: distance at most min + 0.8 (max - min). Empty when no parabola can be
/// fitted (fewer than 3 candidates).
fn near_parabola(x: &[f64], y: &[f64], candidates: &[usize]) -> Vec<usize> {
    let count = candidates.len();
    if count < 3 {
        return Vec::new();
    }
    let mean = candidates.iter().map(|&i| x[i]).sum::<f64>() / count as f64;
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(u, v)| u * v).sum::<f64>();
    // Orthogonal polynomials of degree 0, 1 and 2 over the candidates' X.
    let t: Vec<f64> = candidates.iter().map(|&i| x[i] - mean).collect();
    let mut basis = [vec![1.0; count], t.clone(), t.iter().map(|v| v * v).collect::<Vec<f64>>()];
    let mut rest: Vec<f64> = candidates.iter().map(|&i| y[i]).collect();
    for k in 0..3 {
        for j in 0..k {
            let size = dot(&basis[j], &basis[j]);
            let f = if size > 0.0 { dot(&basis[k], &basis[j]) / size } else { 0.0 };
            let lower = basis[j].clone();
            basis[k].iter_mut().zip(lower).for_each(|(v, l)| *v -= f * l);
        }
        let size = dot(&basis[k], &basis[k]);
        if size > 0.0 {
            let f = dot(&rest, &basis[k]) / size;
            rest.iter_mut().zip(&basis[k]).for_each(|(v, b)| *v -= f * b);
        }
    }
    let distance: Vec<f64> = rest.iter().map(|v| v.abs()).collect();
    let low = distance.iter().copied().fold(f64::INFINITY, f64::min);
    let high = distance.iter().copied().fold(0.0_f64, f64::max);
    let scale = candidates.iter().map(|&i| y[i].abs()).fold(0.0_f64, f64::max);
    let limit = if high - low <= 1e-12 * scale { high } else { 0.2 * low + 0.8 * high };
    candidates.iter().zip(distance).filter(|(_, d)| *d <= limit).map(|(&i, _)| i).collect()
}

/// Anchors of [`ChainBaseline::AutoMinima`].
pub fn auto_minima_anchors(x: &[f64], y: &[f64], n: usize) -> Vec<(f64, f64)> {
    let len = x.len().min(y.len());
    let n = n.max(2).min(len.max(2));
    let ys = if len >= 7 { smooth(&y[..len], &SmoothOptions::default()) } else { y[..len].to_vec() };
    let mut out = Vec::new();
    for k in 0..n {
        let a = k * len / n;
        let b = ((k + 1) * len / n).max(a + 1).min(len);
        let mut best = a;
        for i in a..b {
            if ys[i].is_finite() && (!ys[best].is_finite() || ys[i] < ys[best]) {
                best = i;
            }
        }
        out.push((x[best], y[best]));
    }
    out
}

/// Origin's smoothing window of End Points Weighted, as a fraction of the points of both end
/// stretches (the default of `ocmath_create_baseline_end_weighted_linear`, analysis-tools 11.7).
const EPW_SMOOTH: f64 = 0.06;

/// The anchor rows of Origin's End Points Weighted baseline (T328, analysis-tools 11.7; Origin
/// computes it in `ocmath_create_baseline_end_weighted_linear`). With `n` rows and m =
/// floor(`end_fraction` n):
///
/// - the two end stretches, rows 0..=m and the last m rows, are joined into one series of N rows
///   (all rows when 2m + 1 >= n);
/// - the series is smoothed by the adjacent average over w = floor(0.06 N) rows (made odd, rounding
///   down);
/// - among the rows w .. N - w - 1 whose value differs from the smoothed one by less than a tolerance
///   T, the first row of every three consecutive ones is an anchor;
/// - T starts at 0.1 / N times the total variation of the series (the sum of the steps between
///   neighbours) and grows by a factor 1.1 until there are five anchors; after 500 tries the anchors
///   are the first and the last row of the series (flat data).
///
/// Fewer than five rows, or a fraction that holds no row, give none. A fraction above one half is
/// taken as one half. Rows come back in row order.
pub fn end_points_weighted_anchors(y: &[f64], end_fraction: f64) -> Vec<usize> {
    let n = y.len();
    if n < 5 || end_fraction.is_nan() || end_fraction <= 0.0 {
        return Vec::new();
    }
    let m = (end_fraction.min(0.5) * n as f64) as usize;
    if m < 1 {
        return Vec::new();
    }
    let rows: Vec<usize> = if 2 * m + 1 < n { (0..=m).chain(n - m..n).collect() } else { (0..n).collect() };
    let v: Vec<f64> = rows.iter().map(|&i| y[i]).collect();
    let len = v.len();
    let window = ((len as f64 * EPW_SMOOTH) as usize).max(1);
    let half = (window - 1) / 2;
    let distance: Vec<f64> = (0..len)
        .map(|i| {
            if i < half || i + half >= len {
                return f64::INFINITY;
            }
            let part = &v[i - half..=i + half];
            (v[i] - part.iter().sum::<f64>() / part.len() as f64).abs()
        })
        .collect();
    let mut tolerance = v.windows(2).map(|w| (w[1] - w[0]).abs()).sum::<f64>() * 0.1 / len as f64;
    for _ in 0..500 {
        let near: Vec<usize> = (window..len.saturating_sub(window)).filter(|&i| distance[i] < tolerance).collect();
        let kept: Vec<usize> =
            near.windows(3).filter(|t| t[1] == t[0] + 1 && t[2] == t[0] + 2).map(|t| rows[t[0]]).collect();
        if kept.len() >= 5 {
            return kept;
        }
        tolerance *= 1.1;
    }
    vec![rows[0], rows[len - 1]]
}

/// The points of the End Points Weighted baseline, by rising X: the data at
/// [`end_points_weighted_anchors`] and, at an end of the data beyond the anchors, one more point
/// when the line through the two outermost anchors leaves the trend: with s the slope of a straight
/// line fitted to the k outermost anchors (k = 5, or 5 % of their number above 100) and t the slope
/// of the two outermost ones, the end point lies on the slope s from the outermost anchor when
/// 2 |t - s| / (|s| + |t|) > 0.5.
pub fn end_points_weighted_points(x: &[f64], y: &[f64], end_fraction: f64) -> Vec<(f64, f64)> {
    let n = x.len().min(y.len());
    let mut p: Vec<(f64, f64)> =
        end_points_weighted_anchors(&y[..n], end_fraction).into_iter().map(|i| (x[i], y[i])).collect();
    p.sort_by(|a, b| a.0.total_cmp(&b.0));
    p.dedup_by(|a, b| a.0 == b.0);
    let count = p.len();
    if count < 2 {
        return p;
    }
    let k = if count as f64 * 0.05 <= 5.0 { count.min(5) } else { (count as f64 * 0.05) as usize };
    let slope = |part: &[(f64, f64)]| {
        let size = part.len() as f64;
        let mx = part.iter().map(|q| q.0).sum::<f64>() / size;
        let my = part.iter().map(|q| q.1).sum::<f64>() / size;
        let sxy: f64 = part.iter().map(|q| (q.0 - mx) * (q.1 - my)).sum();
        sxy / part.iter().map(|q| (q.0 - mx).powi(2)).sum::<f64>()
    };
    let leaves = |trend: f64, outer: f64| {
        let size = trend.abs() + outer.abs();
        size != 0.0 && 2.0 * (outer - trend).abs() / size > 0.5
    };
    let lo = x[..n].iter().copied().fold(f64::INFINITY, f64::min);
    let hi = x[..n].iter().copied().fold(f64::NEG_INFINITY, f64::max);
    if lo < p[0].0 {
        let trend = slope(&p[..k]);
        if leaves(trend, (p[1].1 - p[0].1) / (p[1].0 - p[0].0)) {
            p.insert(0, (lo, p[0].1 - (p[0].0 - lo) * trend));
        }
    }
    let l = p.len();
    if p[l - 1].0 < hi {
        let trend = slope(&p[l - k..]);
        if leaves(trend, (p[l - 1].1 - p[l - 2].1) / (p[l - 1].0 - p[l - 2].0)) {
            p.push((hi, (hi - p[l - 1].0) * trend + p[l - 1].1));
        }
    }
    p
}

/// Origin's Straight Line baseline as `(A, B)` of `A + B x`: the line through the first and last point,
/// with the typed values in place of its own (T781).
pub fn straight_line(x: &[f64], y: &[f64], intercept: Option<f64>, slope: Option<f64>) -> Option<(f64, f64)> {
    let n = x.len().min(y.len());
    let ok = |i: &usize| x[*i].is_finite() && y[*i].is_finite();
    let (first, last) = ((0..n).find(ok)?, (0..n).rfind(ok)?);
    let auto = if x[last] == x[first] { 0.0 } else { (y[last] - y[first]) / (x[last] - x[first]) };
    Some((intercept.unwrap_or(y[first] - auto * x[first]), slope.unwrap_or(auto)))
}

fn baseline_method(x: &[f64], y: &[f64], b: &ChainBaseline) -> Option<BaselineMethod> {
    let n = x.len().min(y.len());
    Some(match b {
        ChainBaseline::None => BaselineMethod::Constant(0.0),
        ChainBaseline::Constant(c) => BaselineMethod::Constant(*c),
        ChainBaseline::ConstantStat(s) => BaselineMethod::Constant(s.of(&y[..n])?),
        ChainBaseline::EndPoints | ChainBaseline::Line { intercept: None, slope: None } => {
            BaselineMethod::Line((x[0], y[0]), (x[n - 1], y[n - 1]))
        }
        ChainBaseline::Line { intercept, slope } => {
            let (intercept, slope) = straight_line(&x[..n], &y[..n], *intercept, *slope)?;
            if !(intercept.is_finite() && slope.is_finite()) {
                return None;
            }
            BaselineMethod::Equation { intercept, slope }
        }
        // One direction only gets here (`chain` splits both); XPS has its own calculation there.
        ChainBaseline::MinMax => BaselineMethod::Constant(BaselineStat::Minimum.of(&y[..n])?),
        ChainBaseline::Xps(_) => return None,
        ChainBaseline::Anchors(points, method) => {
            if points.len() < 2 {
                return None;
            }
            let mut p = points.clone();
            p.sort_by(|a, b| a.0.total_cmp(&b.0));
            BaselineMethod::Anchors { points: p, method: *method, boundary: SplineBoundary::NotAKnot }
        }
        ChainBaseline::SecondDerivative { points, method } => {
            let p: Vec<(f64, f64)> = second_derivative_anchors(&x[..n], &y[..n], *points)
                .into_iter()
                .map(|i| (x[i], y[i]))
                .filter(|(a, b)| a.is_finite() && b.is_finite())
                .collect();
            if p.len() < 2 {
                return None;
            }
            BaselineMethod::Anchors { points: p, method: *method, boundary: SplineBoundary::NotAKnot }
        }
        ChainBaseline::Als(o) => BaselineMethod::Als(*o),
        ChainBaseline::EndPointsWeighted { end_percent } => {
            let p = end_points_weighted_points(&x[..n], &y[..n], end_percent / 100.0);
            if p.len() < 2 {
                return None;
            }
            BaselineMethod::Anchors { points: p, method: InterpMethod::Linear, boundary: SplineBoundary::NotAKnot }
        }
        ChainBaseline::AutoMinima(k) => {
            let mut p = auto_minima_anchors(x, y, *k);
            p.dedup_by(|a, b| a.0 == b.0);
            if p.len() < 2 {
                return None;
            }
            BaselineMethod::Anchors { points: p, method: InterpMethod::Linear, boundary: SplineBoundary::NotAKnot }
        }
    })
}

/// Finds the peak points of an already baseline-corrected curve; returns 0-based indices in
/// ascending order. A negative direction mirrors the curve; `Both` returns both kinds.
pub fn find_peak_indices(x: &[f64], c: &[f64], opts: &FindOptions) -> Vec<usize> {
    let mut all = Vec::new();
    if opts.direction != PeakDirection::Negative {
        all.extend(positive_peaks(x, c, opts));
    }
    if opts.direction != PeakDirection::Positive {
        let m: Vec<f64> = c.iter().map(|v| -v).collect();
        all.extend(positive_peaks(x, &m, opts));
    }
    all.sort_unstable();
    all.dedup();
    all
}

fn positive_peaks(x: &[f64], c: &[f64], opts: &FindOptions) -> Vec<usize> {
    let n = x.len().min(c.len());
    let c = &c[..n];
    let ys = if opts.smooth_points >= 3 {
        smooth(c, &SmoothOptions { npts: opts.smooth_points, ..SmoothOptions::default() })
    } else {
        c.to_vec()
    };
    // The search on the narrowed bands (checked in `analyze_peaks`, so an error here keeps the curve).
    let ys = match &opts.fsd {
        Some(f) => crate::fsd::fourier_self_deconvolution(&x[..n], &ys, f).unwrap_or(ys),
        None => ys,
    };
    let k = opts.npts.max(1);
    let mut found: Vec<usize> = Vec::new();
    match opts.method {
        FindMethod::LocalMax => {
            let o = PeakOptions {
                npts: k,
                direction: PeakDirection::Positive,
                filter: PeakFilter::None,
                ..PeakOptions::default()
            };
            found = find_peaks(&x[..n], &ys, &o).rows.iter().map(|r| r - 1).collect();
        }
        FindMethod::Window => {
            if n > 2 * k {
                for i in k..n - k {
                    let v = ys[i];
                    if v > 0.0 && ys[i - k..i].iter().all(|&a| v > a) && ys[i + 1..=i + k].iter().all(|&a| v >= a) {
                        found.push(i);
                    }
                }
            }
        }
        FindMethod::FirstDerivative => {
            let d = differentiate(&x[..n], &ys, &DiffOptions { order: 1, smooth: true, poly: 2, npts: 2 * k + 1 });
            for i in 1..n {
                if d[i - 1] > 0.0 && d[i] <= 0.0 {
                    let j = if ys[i - 1] >= ys[i] { i - 1 } else { i };
                    if ys[j] > 0.0 {
                        found.push(j);
                    }
                }
            }
        }
        FindMethod::SecondDerivative => {
            let d = differentiate(&x[..n], &ys, &DiffOptions { order: 2, smooth: true, poly: 3, npts: 2 * k + 1 });
            for i in 1..n.saturating_sub(1) {
                if d[i].is_finite() && d[i] < 0.0 && d[i] < d[i - 1] && d[i] <= d[i + 1] && ys[i] > 0.0 {
                    found.push(i);
                }
            }
        }
    }
    found.dedup();
    match opts.filter {
        PeakFilter::None => {}
        PeakFilter::Height(h) => {
            let thr = if h == 0.0 {
                0.2 * ys.iter().filter(|a| a.is_finite()).fold(0.0_f64, |m, a| m.max(a.abs()))
            } else {
                h
            };
            found.retain(|&i| ys[i] >= thr);
        }
        PeakFilter::Number(m) => {
            found.sort_by(|&a, &b| ys[b].total_cmp(&ys[a]).then(a.cmp(&b)));
            found.truncate(m);
            found.sort_unstable();
        }
    }
    // The point reported is the largest raw point next to the smoothed maximum.
    if opts.smooth_points >= 3 {
        let r = opts.smooth_points / 2;
        for i in found.iter_mut() {
            let (a, b) = (i.saturating_sub(r), (*i + r).min(n - 1));
            let mut best = *i;
            for j in a..=b {
                if c[j] > c[best] {
                    best = j;
                }
            }
            *i = best;
        }
        found.dedup();
    }
    found
}

/// The noise level Origin estimates for a curve (`ocmath_get_noise_level`, the Gamma test on the
/// row order; X is not used; analysis-tools 11.8). With p = min(n - 1, 5) and m = n - p, the
/// differences of each lag k = 1..p give gamma(k) = sum of (y[i+k] - y[i])^2 over the first m rows,
/// divided by 2 m; a straight line of gamma against k^2 is fitted, and the level is the square root
/// of the size of its intercept. Fewer than three values give 0.
pub fn noise_level(y: &[f64]) -> f64 {
    let n = y.len();
    let p = n.saturating_sub(1).min(5);
    if p < 2 {
        return 0.0;
    }
    let m = n - p;
    let (mut sx, mut sy, mut sxx, mut sxy) = (0.0, 0.0, 0.0, 0.0);
    for k in 1..=p {
        let gamma = (0..m).map(|i| (y[i + k] - y[i]).powi(2)).sum::<f64>() / (2 * m) as f64;
        let delta = (k * k) as f64;
        sx += delta;
        sy += gamma;
        sxx += delta * delta;
        sxy += delta * gamma;
    }
    ((sxx * sy - sxy * sx) / (p as f64 * sxx - sx * sx)).abs().sqrt()
}

/// Origin's base markers of the peaks at rows `peaks` (ascending) of the corrected curve `c`, as the
/// Peak Analyzer and Quick Peaks place them (`ocmath_find_markers_of_peak_centers_by_height_and_width`
/// with a marker height of 0.8 x [`noise_level`]; analysis-tools 11.8). Returns the first and last row
/// of each peak.
///
/// Walking from a peak towards smaller X (and likewise towards larger X), the marker is the first row
/// whose value is smaller in size than `height`. The walk stops at the neighbouring peak's row, or at
/// the end of the data; when no row was below `height` by then, the marker is the row nearest zero
/// between that stop and the peak (the first of equal ones in rising X).
pub fn base_markers(x: &[f64], c: &[f64], peaks: &[usize], height: f64) -> Vec<(usize, usize)> {
    let n = x.len().min(c.len());
    if n == 0 {
        return Vec::new();
    }
    // Origin sorts by X first: a falling curve is walked from its other end.
    let falling = x[n - 1] < x[0];
    let row = |i: usize| if falling { n - 1 - i } else { i };
    let size = |i: usize| c[row(i)].abs();
    let nearest_zero = |a: usize, b: usize| (a..=b).fold(a, |best, i| if size(i) < size(best) { i } else { best });
    let mut sorted: Vec<usize> = peaks.iter().filter(|&&p| p < n).map(|&p| row(p)).collect();
    sorted.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(sorted.len());
    for (k, &p) in sorted.iter().enumerate() {
        let lo = if k > 0 { sorted[k - 1] } else { 0 };
        let hi = if k + 1 < sorted.len() { sorted[k + 1] } else { n - 1 };
        let mut i = p.saturating_sub(1);
        while i > lo && size(i) >= height {
            i -= 1;
        }
        if size(i) >= height {
            i = nearest_zero(i.max(lo), p);
        }
        let mut j = (p + 1).min(n - 1);
        while j < hi && size(j) >= height {
            j += 1;
        }
        if size(j) >= height {
            j = nearest_zero(p, j.min(hi));
        }
        let (a, b) = (row(i), row(j));
        out.push((a.min(b), a.max(b)));
    }
    if falling {
        out.reverse();
    }
    out
}

/// The FWHM Origin reports for a peak between its base markers, rows `a..=b` of the corrected curve
/// (`ocmath_integrate`; analysis-tools 11.8), in rising X order.
///
/// The width is that of one point between the markers, which need not be the point the peak finder
/// chose: the one of largest size, and of a positive and a negative one of equal size the one that is
/// not on a marker row (else the positive one). The half-height crossings are walked for from that
/// point itself, the curve counting as past the half height once it is at or below it as seen from the
/// sign of the area between the markers. A side of smaller X without a crossing ends at its marker;
/// the side of larger X stops one row short of its marker. When the point is the larger-X marker's own
/// row there is no crossing to look for and the "width" Origin reports is the smaller-X crossing's X,
/// sign and all.
fn marker_width(x: &[f64], c: &[f64], a: usize, b: usize, falling: bool) -> f64 {
    let at = |k: usize| if falling { b - k } else { a + k };
    let last = b - a;
    let (mut hi, mut lo) = (0, 0);
    let mut area = 0.0;
    for k in 1..=last {
        if c[at(k)] > c[at(hi)] {
            hi = k;
        }
        if c[at(k)] < c[at(lo)] {
            lo = k;
        }
        let step = (x[at(k)] - x[at(k - 1)]) * (c[at(k)] + c[at(k - 1)]) / 2.0;
        if step.is_finite() {
            area += step;
        }
    }
    let (top, bottom) = (c[at(hi)].abs(), c[at(lo)].abs());
    let inner = |k: usize| k > 0 && k < last;
    let p = if inner(hi) && top >= bottom {
        hi
    } else if (inner(lo) && bottom >= top) || top < bottom {
        lo
    } else {
        hi
    };
    let sign = if area > 0.0 { 1.0 } else { -1.0 };
    let peak = c[at(p)];
    let past = |k: usize| sign * (2.0 * c[at(k)] - peak) <= 0.0;
    // Where the half height lies on the line through the positions `i` and `j`.
    let cross = |i: usize, j: usize| {
        let (ya, yb) = (c[at(i)], c[at(j)]);
        let (xa, xb) = (x[at(i)], x[at(j)]);
        if yb == ya { (xa + xb) / 2.0 } else { xa + (peak / 2.0 - ya) * (xb - xa) / (yb - ya) }
    };
    // Each walk keeps the last position before the crossing; before the first step of it that is the
    // first marker's row (towards smaller X) or the point itself (towards larger X).
    let (mut kept, mut k) = (0, p);
    while !past(k) && k > 0 {
        kept = k;
        k -= 1;
    }
    // Without a crossing the side ends at the marker itself.
    let left = if past(k) { cross(kept, k) } else { x[at(0)] };
    if p == last {
        return left;
    }
    let (mut kept, mut k) = (p, p);
    while !past(k) && k + 1 < last {
        kept = k;
        k += 1;
    }
    let right = if past(k) { cross(kept, k) } else { x[at(k)] };
    right - left
}

/// Integrates each peak of the corrected curve `c` between its limits. `peaks` are 0-based
/// indices in ascending order; the sign of each peak follows `c`. [`LimitMode::AnchorPoints`] has no
/// anchors here and takes the whole curve; [`analyze_peaks`] passes them.
pub fn integrate_peaks(x: &[f64], c: &[f64], peaks: &[usize], mode: LimitMode) -> Vec<PeakInfo> {
    integrate(x, c, None, peaks, mode, &[]).0
}

/// One end of an integration window in row order: the last row inside it, its X, and the value of the
/// corrected curve there.
struct Limit {
    row: usize,
    x: f64,
    y: f64,
}

/// `v` at the window end `l`, which lies between row `l.row` and the row `outside` it.
fn at_limit(x: &[f64], v: &[f64], l: &Limit, outside: Option<usize>) -> f64 {
    match outside {
        Some(o) if x[o] != x[l.row] && l.x != x[l.row] => {
            v[l.row] + (l.x - x[l.row]) * (v[o] - v[l.row]) / (x[o] - x[l.row])
        }
        _ => v[l.row],
    }
}

/// [`integrate_peaks`] with the area and centroid of the curve `from` (the data, for Integrate From Y=0)
/// instead of the corrected curve, and the X of the anchor points for [`LimitMode::AnchorPoints`]; also
/// the area of the whole curve.
fn integrate(
    x: &[f64],
    c: &[f64],
    from: Option<&[f64]>,
    peaks: &[usize],
    mode: LimitMode,
    anchors: &[f64],
) -> (Vec<PeakInfo>, f64) {
    let n = x.len().min(c.len());
    let mut out: Vec<PeakInfo> = Vec::with_capacity(peaks.len());
    let falling = n > 0 && x[n - 1] < x[0];
    let g = from.unwrap_or(c);
    // Valley between neighbours of the same sign: the point closest to the baseline.
    let valley = |a: usize, b: usize| -> usize {
        let sign = if c[a] >= 0.0 { 1.0 } else { -1.0 };
        let mut best = a;
        for i in a..=b {
            if sign * c[i] < sign * c[best] {
                best = i;
            }
        }
        best
    };
    let peaks: Vec<usize> = peaks.iter().copied().filter(|&p| p < n).collect();
    let markers = match mode {
        LimitMode::Baseline => {
            // The noise level depends on the row order, and Origin takes it with X rising.
            let mut rising = c[..n].to_vec();
            if n > 0 && x[n - 1] < x[0] {
                rising.reverse();
            }
            base_markers(x, &c[..n], &peaks, 0.8 * noise_level(&rising))
        }
        _ => Vec::new(),
    };
    for (k, &p) in peaks.iter().enumerate() {
        let sign = if c[p] >= 0.0 { 1.0 } else { -1.0 };
        let lo_bound = if k > 0 { valley(peaks[k - 1], p) } else { 0 };
        let hi_bound = if k + 1 < peaks.len() { valley(p, peaks[k + 1]) } else { n - 1 };
        // Walk out from the peak until the curve is at or below the level, at most to the valley.
        let walk = |level: f64| -> (Limit, Limit) {
            let mut l = Limit { row: p, x: x[p], y: c[p] };
            let mut j = p;
            while j > lo_bound {
                if sign * (c[j - 1] - level) <= 0.0 {
                    let (ya, yb) = (c[j - 1], c[j]);
                    let lx = if yb == ya { x[j] } else { x[j - 1] + (level - ya) * (x[j] - x[j - 1]) / (yb - ya) };
                    l = Limit { row: j, x: lx, y: level };
                    break;
                }
                j -= 1;
                l = Limit { row: j, x: x[j], y: c[j] };
            }
            let mut r = Limit { row: p, x: x[p], y: c[p] };
            let mut j = p;
            while j < hi_bound {
                if sign * (c[j + 1] - level) <= 0.0 {
                    let (ya, yb) = (c[j], c[j + 1]);
                    let rx = if yb == ya { x[j] } else { x[j] + (level - ya) * (x[j + 1] - x[j]) / (yb - ya) };
                    r = Limit { row: j, x: rx, y: level };
                    break;
                }
                j += 1;
                r = Limit { row: j, x: x[j], y: c[j] };
            }
            (l, r)
        };
        // The window from X `below` to X `above`, cut at the ends of the data.
        let window = |below: f64, above: f64| -> (Limit, Limit) {
            let (first, last) = if falling { (above, below) } else { (below, above) };
            let inside = |v: f64, end: f64| if falling { v <= end } else { v >= end };
            let mut row = p;
            while row > 0 && inside(x[row - 1], first) {
                row -= 1;
            }
            let mut l = Limit { row, x: if row == 0 { x[0] } else { first }, y: 0.0 };
            l.y = at_limit(x, c, &l, row.checked_sub(1));
            let inside = |v: f64, end: f64| if falling { v >= end } else { v <= end };
            let mut row = p;
            while row + 1 < n && inside(x[row + 1], last) {
                row += 1;
            }
            let mut r = Limit { row, x: if row + 1 == n { x[n - 1] } else { last }, y: 0.0 };
            r.y = at_limit(x, c, &r, (row + 1 < n).then_some(row + 1));
            (l, r)
        };
        let (left, right) = match mode {
            LimitMode::Baseline => {
                let (li, ri) = markers[k];
                (Limit { row: li, x: x[li], y: c[li] }, Limit { row: ri, x: x[ri], y: c[ri] })
            }
            LimitMode::HalfHeight => walk(c[p] / 2.0),
            LimitMode::Fixed { left, right } => window(x[p] - left, x[p] + right),
            LimitMode::AnchorPoints => window(
                anchors.iter().copied().filter(|&a| a < x[p]).fold(f64::NEG_INFINITY, f64::max),
                anchors.iter().copied().filter(|&a| a > x[p]).fold(f64::INFINITY, f64::min),
            ),
        };
        let (li, lx, ri, rx) = (left.row, left.x, right.row, right.x);
        // The integrated stretch: the two limits and the rows between them.
        let (ly, ry) = match from {
            None => (left.y, right.y),
            Some(g) => {
                (at_limit(x, g, &left, li.checked_sub(1)), at_limit(x, g, &right, (ri + 1 < n).then_some(ri + 1)))
            }
        };
        // Area: trapezoids. The moment about the centre is exact for the same straight pieces.
        let (mut area, mut moment, mut size) = (0.0, 0.0, 0.0);
        let mut piece = |x0: f64, y0: f64, x1: f64, y1: f64| {
            area += (x1 - x0) * (y0 + y1) / 2.0;
            let (u0, u1) = (x0 - x[p], x1 - x[p]);
            moment += (x1 - x0) * ((2.0 * u0 + u1) * y0 + (u0 + 2.0 * u1) * y1) / 6.0;
            size += (x1 - x0).abs() * (y0.abs() + y1.abs()) / 2.0;
        };
        let (mut px, mut py) = (lx, ly);
        for i in li..=ri {
            if x[i] == px && i == li && ly == g[i] {
                continue;
            }
            piece(px, py, x[i], g[i]);
            px = x[i];
            py = g[i];
        }
        piece(px, py, rx, ry);
        let centroid = if area.abs() > 1e-12 * size { x[p] + moment / area } else { f64::NAN };
        if falling {
            area = -area;
        }
        // Argos's own width at half height, walked out from the peak point inside the limits (a window given by its
        // width can end above half height: there the search goes on to the valley).
        let (wl, wr) = match mode {
            LimitMode::Baseline | LimitMode::HalfHeight => half_height(x, c, p, (li, lx), (ri, rx)),
            LimitMode::Fixed { .. } | LimitMode::AnchorPoints => {
                half_height(x, c, p, (lo_bound, x[lo_bound]), (hi_bound, x[hi_bound]))
            }
        };
        let (below, above) = if falling { (wr, wl) } else { (wl, wr) };
        let width = (wr - wl).abs();
        let fwhm = match mode {
            // Origin's width is that of the stretch between the markers (analysis-tools 11.8).
            LimitMode::Baseline => marker_width(x, c, li, ri, falling),
            _ => width,
        };
        out.push(PeakInfo {
            index: p,
            center: x[p],
            height: c[p],
            area,
            area_percent: 0.0,
            fwhm,
            width,
            left_half: (x[p] - below).abs(),
            right_half: (above - x[p]).abs(),
            centroid,
            // Beginning X and Ending X: the smaller and the larger one, whichever way the rows run.
            left_x: if falling { rx } else { lx },
            right_x: if falling { lx } else { rx },
            left_index: li,
            right_index: ri,
        });
    }
    // Origin's "AreaIntgP(%)": the share of the area of the whole corrected curve (measured: two
    // peaks on a slope gave 35.29 % and 40.93 %, a lone Gaussian 99.98 %), not of the sum of the
    // peaks.
    let mut total = 0.0;
    for i in 1..n {
        if x[i].is_finite() && x[i - 1].is_finite() && g[i].is_finite() && g[i - 1].is_finite() {
            total += (x[i] - x[i - 1]) * (g[i] + g[i - 1]) / 2.0;
        }
    }
    if falling {
        total = -total;
        // Origin lists the peaks by rising X.
        out.reverse();
    }
    for p in out.iter_mut() {
        p.area_percent = if total != 0.0 { 100.0 * p.area / total } else { f64::NAN };
    }
    (out, total)
}

/// Where the curve `c` crosses half the height of the peak at row `p`, towards the first and the last
/// row, at most to the limits `(row, X)` given.
fn half_height(x: &[f64], c: &[f64], p: usize, first: (usize, f64), last: (usize, f64)) -> (f64, f64) {
    let sign = if c[p] >= 0.0 { 1.0 } else { -1.0 };
    let half = c[p] / 2.0;
    let mut wl = first.1;
    let mut i = p;
    while i > first.0 {
        if sign * (c[i - 1] - half) <= 0.0 {
            wl = x[i - 1] + (half - c[i - 1]) * (x[i] - x[i - 1]) / (c[i] - c[i - 1]);
            break;
        }
        i -= 1;
    }
    let mut wr = last.1;
    let mut i = p;
    while i < last.0 {
        if sign * (c[i + 1] - half) <= 0.0 {
            wr = x[i] + (half - c[i]) * (x[i + 1] - x[i]) / (c[i + 1] - c[i]);
            break;
        }
        i += 1;
    }
    (wl, wr)
}

/// The fixed text of an FSD refusal (the error type is `Copy`).
fn fsd_reason(e: &str) -> &'static str {
    if e.contains("evenly spaced") {
        "the FSD search needs evenly spaced X (Reduce to Evenly Spaced X or Interpolate first)"
    } else if e.contains("missing") {
        "the FSD search needs numbers in every row"
    } else if e.contains("8 points") {
        "the FSD search needs at least 8 points"
    } else if e.contains("enhancement") {
        "the FSD enhancement factor K must be above 1 (at most 20)"
    } else {
        "the FSD band width (FWHM) must be above 0"
    }
}

/// Why [`analyze_peaks`] could not run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainError {
    /// Fewer than two usable points, or fewer than two anchors with different X.
    NoBaseline,
    /// X is neither rising nor falling (the rows are not sorted along X).
    UnsortedX,
    /// The Fourier self-deconvolution of the search cannot run (uneven X, missing values, settings).
    Fsd(&'static str),
    /// The integration window cannot be made (a width that is not a positive number, no anchor points).
    Limits(&'static str),
    /// The XPS baseline cannot be made (range, ends, data); the text says why.
    Xps(&'static str),
}

/// Runs the chain on `y(x)`. Rows where X or Y is missing are left out of the calculation
/// (the baseline and corrected curve are NaN there, and an area is the integral over the valid
/// rows, as the multi-peak fit also skips them); the indices in the result are row indices of
/// the input. The areas are positive for a positive peak whichever way X runs.
pub fn analyze_peaks(x: &[f64], y: &[f64], opts: &ChainOptions) -> Result<ChainResult, ChainError> {
    chain(x, y, opts, None, false)
}

/// [`analyze_peaks`] with the peaks given by their X instead of searched (Origin's Multiple Peak
/// Fit, where the user picks the centres): each centre becomes the data point nearest to it (two
/// centres on one point give one peak), the search, its filter and the width filter are skipped,
/// and heights, widths and limits are measured above the lowest point of the corrected curve. When the
/// centres are those of downward peaks, they are measured below its highest point, and are negative.
pub fn analyze_peaks_at(x: &[f64], y: &[f64], opts: &ChainOptions, centers: &[f64]) -> Result<ChainResult, ChainError> {
    chain(x, y, opts, Some(centers), false)
}

/// [`analyze_peaks`] (or, with `centers`, [`analyze_peaks_at`]) with the areas and centroids taken from
/// Y = 0 instead of the baseline (Origin's Integrate From Y=0). Heights, widths and limits still come
/// from the corrected curve.
pub fn analyze_peaks_from_zero(
    x: &[f64],
    y: &[f64],
    opts: &ChainOptions,
    centers: Option<&[f64]>,
) -> Result<ChainResult, ChainError> {
    chain(x, y, opts, centers, true)
}

/// Whether the peaks at the rows `picks` (rising) of the curve `c` are downward ones taken together: whether the
/// curve rises more than it falls on the way from a pick to the middle between it and its neighbours, on the
/// side where it does so less. A curve that only rises or only falls past a pick says nothing.
fn point_down(c: &[f64], picks: &[usize]) -> bool {
    let (mut falls, mut rises) = (0.0, 0.0);
    for (k, &p) in picks.iter().enumerate() {
        let from = if k > 0 { picks[k - 1].midpoint(p) } else { 0 };
        let to = picks.get(k + 1).map_or(c.len() - 1, |&q| p.midpoint(q));
        let (mut fall, mut rise) = (f64::INFINITY, f64::INFINITY);
        for side in [&c[from..=p], &c[p..=to]] {
            fall = fall.min(c[p] - side.iter().copied().fold(f64::INFINITY, f64::min));
            rise = rise.min(side.iter().copied().fold(f64::NEG_INFINITY, f64::max) - c[p]);
        }
        falls += fall;
        rises += rise;
    }
    rises > falls
}

/// The anchor points Width by Anchor Points uses: those of Origin's User Defined baseline modes.
fn user_anchors(baseline: &ChainBaseline, method: &BaselineMethod) -> Option<Vec<f64>> {
    match (baseline, method) {
        (
            ChainBaseline::Anchors(..) | ChainBaseline::SecondDerivative { .. } | ChainBaseline::AutoMinima(_),
            BaselineMethod::Anchors { points, .. },
        ) => Some(points.iter().map(|p| p.0).collect()),
        _ => None,
    }
}

fn chain(
    x: &[f64],
    y: &[f64],
    opts: &ChainOptions,
    centers: Option<&[f64]>,
    from_zero: bool,
) -> Result<ChainResult, ChainError> {
    if opts.baseline == ChainBaseline::MinMax && centers.is_none() {
        return min_max_chain(x, y, opts, from_zero);
    }
    let len = x.len().min(y.len());
    let rows: Vec<usize> = (0..len).filter(|&i| x[i].is_finite() && y[i].is_finite()).collect();
    if rows.len() < 2 {
        return Err(ChainError::NoBaseline);
    }
    let xv: Vec<f64> = rows.iter().map(|&i| x[i]).collect();
    let yv: Vec<f64> = rows.iter().map(|&i| y[i]).collect();
    let rising = xv.windows(2).all(|w| w[1] >= w[0]);
    let falling = xv.windows(2).all(|w| w[1] <= w[0]);
    if !rising && !falling {
        return Err(ChainError::UnsortedX);
    }
    if let LimitMode::Fixed { left, right } = opts.limits
        && !(left.is_finite() && right.is_finite() && left >= 0.0 && right >= 0.0 && left + right > 0.0)
    {
        return Err(ChainError::Limits("the half widths of the integration window must be 0 or more, and not both 0"));
    }
    let no_anchors =
        ChainError::Limits("Width by Anchor Points needs a User Defined baseline (one made from anchor points)");
    let by_anchors = opts.limits == LimitMode::AnchorPoints;
    let mut anchors = Vec::new();
    let mut xps = None;
    let (corrected, baseline) = if let ChainBaseline::Xps(o) = &opts.baseline {
        if by_anchors {
            return Err(no_anchors);
        }
        // On all rows, so that Row 1 and Row 2 count the missing ones too.
        let r = crate::xps::xps_baseline(x, y, o).map_err(ChainError::Xps)?;
        let b: Vec<f64> = rows.iter().map(|&i| r.baseline[i]).collect();
        xps = Some(r);
        (yv.iter().zip(&b).map(|(y, b)| y - b).collect(), b)
    } else {
        let method = baseline_method(&xv, &yv, &opts.baseline).ok_or(ChainError::NoBaseline)?;
        if by_anchors {
            anchors = user_anchors(&opts.baseline, &method).ok_or(no_anchors)?;
        }
        subtract_baseline(&xv, &yv, &method)
    };
    let integrand = from_zero.then_some(&yv[..]);
    if let Some(f) = &opts.find.fsd
        && centers.is_none()
        && let Err(e) = crate::fsd::fourier_self_deconvolution(&xv, &corrected, f)
    {
        return Err(ChainError::Fsd(fsd_reason(&e)));
    }
    let (mut peaks, curve_area) = match centers {
        Some(centers) => {
            let nearest = |c: f64| {
                (0..xv.len())
                    .min_by(|&a, &b| (xv[a] - c).abs().total_cmp(&(xv[b] - c).abs()))
                    .expect("two rows or more")
            };
            let mut idx: Vec<usize> = centers.iter().filter(|c| c.is_finite()).map(|&c| nearest(c)).collect();
            idx.sort_unstable();
            idx.dedup();
            let level = if point_down(&corrected, &idx) {
                corrected.iter().copied().fold(f64::NEG_INFINITY, f64::max)
            } else {
                corrected.iter().copied().fold(f64::INFINITY, f64::min)
            };
            let lifted: Vec<f64> = corrected.iter().map(|v| v - level).collect();
            integrate(&xv, &lifted, integrand, &idx, opts.limits, &anchors)
        }
        None => {
            let idx = find_peak_indices(&xv, &corrected, &opts.find);
            let found = integrate(&xv, &corrected, integrand, &idx, opts.limits, &anchors);
            if opts.find.min_fwhm > 0.0 && found.0.iter().any(|p| p.width < opts.find.min_fwhm) {
                let idx: Vec<usize> =
                    found.0.iter().filter(|p| p.width >= opts.find.min_fwhm).map(|p| p.index).collect();
                integrate(&xv, &corrected, integrand, &idx, opts.limits, &anchors)
            } else {
                found
            }
        }
    };
    for p in peaks.iter_mut() {
        p.index = rows[p.index];
        p.left_index = rows[p.left_index];
        p.right_index = rows[p.right_index];
    }
    let mut full_b = vec![f64::NAN; len];
    let mut full_c = vec![f64::NAN; len];
    for (k, &i) in rows.iter().enumerate() {
        full_b[i] = baseline[k];
        full_c[i] = corrected[k];
    }
    Ok(ChainResult {
        baseline: full_b,
        negative_baseline: None,
        negative_corrected: None,
        xps,
        corrected: full_c,
        peaks,
        curve_area,
        negative_curve_area: None,
    })
}

/// The chain with Min&Max: each direction is searched and measured from its own level.
fn min_max_chain(x: &[f64], y: &[f64], opts: &ChainOptions, from_zero: bool) -> Result<ChainResult, ChainError> {
    let one = |direction, stat| {
        let find = FindOptions { direction, ..opts.find };
        let one = ChainOptions { baseline: ChainBaseline::ConstantStat(stat), find, limits: opts.limits };
        chain(x, y, &one, None, from_zero)
    };
    match opts.find.direction {
        PeakDirection::Positive => one(PeakDirection::Positive, BaselineStat::Minimum),
        PeakDirection::Negative => one(PeakDirection::Negative, BaselineStat::Maximum),
        PeakDirection::Both => {
            let mut up = one(PeakDirection::Positive, BaselineStat::Minimum)?;
            let down = one(PeakDirection::Negative, BaselineStat::Maximum)?;
            up.peaks.extend(down.peaks);
            up.peaks.sort_by(|a, b| a.center.total_cmp(&b.center));
            up.negative_baseline = Some(down.baseline);
            up.negative_corrected = Some(down.corrected);
            up.negative_curve_area = Some(down.curve_area);
            Ok(up)
        }
    }
}

#[cfg(test)]
mod tests {
    /// T344: the FSD search finds two bands that the curve shows as one; their heights come from
    /// the data, and uneven X is refused.
    #[test]
    fn the_fsd_search_finds_hidden_peaks() {
        let x: Vec<f64> = (0..512).map(|i| i as f64 * 0.05).collect();
        let l = |v: f64, c: f64| 1.0 / ((v - c) * (v - c) + 1.0);
        let y: Vec<f64> = x.iter().map(|&v| 0.1 + l(v, 12.3) + l(v, 13.3)).collect();
        let plain = ChainOptions { baseline: ChainBaseline::ConstantStat(BaselineStat::Minimum), ..Default::default() };
        assert_eq!(analyze_peaks(&x, &y, &plain).unwrap().peaks.len(), 1);
        let mut o = plain.clone();
        o.find.fsd = Some(crate::fsd::FsdOptions { fwhm: 2.0, enhancement: 3.0, ..Default::default() });
        let r = analyze_peaks(&x, &y, &o).unwrap();
        assert_eq!(r.peaks.len(), 2, "{:?}", r.peaks.iter().map(|p| p.center).collect::<Vec<_>>());
        for p in &r.peaks {
            assert!((p.center - 12.3).abs() < 0.15 || (p.center - 13.3).abs() < 0.15, "{}", p.center);
            assert!((p.height - (y[p.index] - r.baseline[p.index])).abs() < 1e-12, "height from the data");
        }
        let mut uneven = x.clone();
        uneven[100] += 0.01;
        assert!(matches!(analyze_peaks(&uneven, &y, &o), Err(ChainError::Fsd(_))));
    }

    use super::*;

    /// Origin's anchors (re-workspace/scratch/t04base: r-q1, c1, r-q2, n-create).
    #[test]
    fn second_derivative_anchors_match_origin() {
        let g = |t: f64, c: f64, w: f64| (-(t - c) * (t - c) / w).exp();
        let x: Vec<f64> = (0..401).map(|i| i as f64 * 0.05).collect();
        let one: Vec<f64> = x.iter().map(|&t| 0.5 + 0.003 * (t - 7.0).powi(2) + g(t, 10.0, 0.5)).collect();
        assert_eq!(second_derivative_anchors(&x, &one, 8), [0, 41, 82, 123, 164, 276, 317, 400]);
        let two: Vec<f64> = x.iter().map(|&t| 0.2 + 0.01 * t + g(t, 5.0, 0.5) + 0.6 * g(t, 12.0, 0.8)).collect();
        assert_eq!(second_derivative_anchors(&x, &two, 8), [0, 32, 64, 165, 197, 304, 336, 400]);
        let curved: Vec<f64> =
            x.iter().map(|&t| 0.5 + 0.003 * (t - 7.0).powi(2) + g(t, 5.0, 0.5) + 0.6 * g(t, 12.0, 0.8)).collect();
        assert_eq!(second_derivative_anchors(&x, &curved, 8), [0, 32, 64, 165, 197, 304, 336, 400]);
        // A curve with the same curvature everywhere has no candidates: only the ends.
        let bowl: Vec<f64> = x.iter().map(|&t| 0.5 + 0.003 * (t - 7.0).powi(2)).collect();
        assert_eq!(second_derivative_anchors(&x, &bowl, 8), [0, 400]);
        // The baseline through them, as Origin's Create Baseline writes it (Line).
        let opts = ChainOptions {
            baseline: ChainBaseline::SecondDerivative { points: 8, method: InterpMethod::Linear },
            ..ChainOptions::default()
        };
        let r = analyze_peaks(&x, &two, &opts).unwrap();
        assert!((r.baseline[1] - 0.200_500_000_002_844_2).abs() < 1e-12, "{}", r.baseline[1]);
    }

    fn gauss(x: f64, c: f64, s: f64, h: f64) -> f64 {
        h * (-(x - c).powi(2) / (2.0 * s * s)).exp()
    }

    fn grid() -> Vec<f64> {
        (0..401).map(|i| i as f64 * 0.05).collect()
    }

    #[test]
    fn separate_peaks_have_their_gaussian_area() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&x| gauss(x, 5.0, 0.4, 1.0) + gauss(x, 14.0, 0.6, 0.5)).collect();
        let r = analyze_peaks(&x, &y, &ChainOptions::default()).unwrap();
        assert_eq!(r.peaks.len(), 2);
        let a1 = 1.0 * 0.4 * (2.0 * std::f64::consts::PI).sqrt();
        let a2 = 0.5 * 0.6 * (2.0 * std::f64::consts::PI).sqrt();
        assert!((r.peaks[0].area - a1).abs() < 2e-3 * a1, "{}", r.peaks[0].area);
        assert!((r.peaks[1].area - a2).abs() < 2e-3 * a2);
        assert!((r.peaks[0].fwhm - 0.4 * 2.354_820).abs() < 2e-3);
        // Area % is of the whole corrected curve (Origin's AreaIntgP); here the peaks hold almost all of it.
        assert!((r.peaks[0].area_percent + r.peaks[1].area_percent - 100.0).abs() < 0.5);
    }

    #[test]
    fn origins_width_of_a_peak_topping_on_its_larger_limit_is_the_other_x() {
        let x = [10.0, 11.0, 12.0, 13.0];
        let c = [0.0, 1.0, 2.0, 3.0];
        // No crossing of larger X is looked for, so the number is the other crossing's X.
        assert_eq!(marker_width(&x, &c, 0, 3, false), 11.5);
        assert_eq!(half_height(&x, &c, 3, (0, 10.0), (3, 13.0)), (11.5, 13.0));
    }

    #[test]
    fn origins_width_of_such_a_peak_keeps_the_sign_of_x() {
        // Origin's own number for limits below zero is the crossing's X, not its size.
        let x = [-13.0, -12.0, -11.0, -10.0];
        assert_eq!(marker_width(&x, &[0.0, 1.0, 2.0, 3.0], 0, 3, false), -11.5);
    }

    #[test]
    fn origins_width_takes_the_side_of_the_half_height_from_the_area() {
        // `ocmath_integrate` of Origin on these rows: a negative area around a positive largest point
        // stops the walks at once, on the line from the first row, and at the point itself.
        let x = [10.0, 20.0, 30.0, 40.0, 50.0];
        assert_eq!(marker_width(&x, &[1.0, -6.0, 0.0, 6.0, -5.0], 0, 4, false), 18.0);
        // Of a positive and a negative point of one size, the one not on a marker row.
        assert_eq!(marker_width(&x, &[0.0, -6.0, 0.0, 6.0, 0.0], 0, 4, false), 15.0);
    }

    #[test]
    fn overlapping_peaks_split_at_the_valley() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&x| gauss(x, 9.0, 0.5, 1.0) + gauss(x, 10.2, 0.5, 0.8)).collect();
        let r = analyze_peaks(&x, &y, &ChainOptions::default()).unwrap();
        assert_eq!(r.peaks.len(), 2);
        assert_eq!(r.peaks[0].right_index, r.peaks[1].left_index);
        assert!(r.peaks[0].right_x > 9.0 && r.peaks[0].right_x < 10.2);
        let total = r.peaks[0].area + r.peaks[1].area;
        let exact = (1.0 + 0.8) * 0.5 * (2.0 * std::f64::consts::PI).sqrt();
        assert!((total - exact).abs() < 5e-3 * exact);
    }

    #[test]
    fn sloped_baseline_by_end_points_and_by_minima() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&x| 0.2 + 0.03 * x + gauss(x, 10.0, 0.5, 1.0)).collect();
        let exact = 0.5 * (2.0 * std::f64::consts::PI).sqrt();
        for b in [ChainBaseline::EndPoints, ChainBaseline::AutoMinima(4)] {
            let o = ChainOptions {
                baseline: b,
                find: FindOptions { filter: PeakFilter::Height(0.3), ..Default::default() },
                ..Default::default()
            };
            let r = analyze_peaks(&x, &y, &o).unwrap();
            assert_eq!(r.peaks.len(), 1);
            assert!((r.peaks[0].area - exact).abs() < 0.01 * exact, "{}", r.peaks[0].area);
        }
    }

    #[test]
    fn negative_peaks_and_methods() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&x| gauss(x, 6.0, 0.5, 1.0) - gauss(x, 14.0, 0.5, 0.9)).collect();
        let o = ChainOptions {
            find: FindOptions { direction: PeakDirection::Both, ..Default::default() },
            ..Default::default()
        };
        let r = analyze_peaks(&x, &y, &o).unwrap();
        assert_eq!(r.peaks.len(), 2);
        assert!(r.peaks[1].area < 0.0 && r.peaks[1].height < 0.0);
        for m in [FindMethod::Window, FindMethod::FirstDerivative, FindMethod::SecondDerivative] {
            let o =
                ChainOptions { find: FindOptions { method: m, npts: 5, ..Default::default() }, ..Default::default() };
            let r = analyze_peaks(&x, &y, &o).unwrap();
            assert_eq!(r.peaks.len(), 1, "{m:?}");
            assert!((r.peaks[0].center - 6.0).abs() < 0.06, "{m:?}");
        }
    }

    #[test]
    fn second_derivative_finds_a_shoulder() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&x| gauss(x, 10.0, 0.5, 1.0) + gauss(x, 11.3, 0.5, 0.45)).collect();
        let lm = analyze_peaks(&x, &y, &ChainOptions::default()).unwrap();
        assert_eq!(lm.peaks.len(), 1);
        let o = ChainOptions {
            find: FindOptions {
                method: FindMethod::SecondDerivative,
                npts: 5,
                filter: PeakFilter::None,
                ..Default::default()
            },
            ..Default::default()
        };
        let r = analyze_peaks(&x, &y, &o).unwrap();
        assert_eq!(r.peaks.len(), 2, "{:?}", r.peaks.iter().map(|p| p.center).collect::<Vec<_>>());
    }

    #[test]
    fn width_filter_drops_narrow_spikes() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&x| gauss(x, 6.0, 0.5, 1.0) + gauss(x, 14.0, 0.03, 0.9)).collect();
        let mut o = ChainOptions::default();
        assert_eq!(analyze_peaks(&x, &y, &o).unwrap().peaks.len(), 2);
        o.find.min_fwhm = 0.5;
        assert_eq!(analyze_peaks(&x, &y, &o).unwrap().peaks.len(), 1);
    }

    #[test]
    fn half_height_limits_and_edges() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&x| gauss(x, 10.0, 0.5, 1.0)).collect();
        let o = ChainOptions { limits: LimitMode::HalfHeight, ..Default::default() };
        let r = analyze_peaks(&x, &y, &o).unwrap();
        let p = &r.peaks[0];
        assert!((p.right_x - p.left_x - 0.5 * 2.354_820).abs() < 2e-3);
        assert_eq!(analyze_peaks(&x[..1], &y[..1], &o), Err(ChainError::NoBaseline));
        let bad = ChainOptions {
            baseline: ChainBaseline::Anchors(vec![(1.0, 0.0)], InterpMethod::Linear),
            ..Default::default()
        };
        assert_eq!(analyze_peaks(&x, &y, &bad), Err(ChainError::NoBaseline));
    }

    fn two_peaks() -> (Vec<f64>, Vec<f64>) {
        let x = grid();
        let y = x.iter().map(|&x| 0.1 + gauss(x, 5.0, 0.4, 1.0) + gauss(x, 14.0, 0.6, 0.5)).collect();
        (x, y)
    }

    #[test]
    fn missing_end_point_and_inner_point_are_skipped() {
        let (x, mut y) = two_peaks();
        let clean =
            analyze_peaks(&x, &y, &ChainOptions { baseline: ChainBaseline::EndPoints, ..Default::default() }).unwrap();
        y[0] = f64::NAN;
        y[90] = f64::NAN; // inside the first peak
        let o = ChainOptions { baseline: ChainBaseline::EndPoints, ..Default::default() };
        let r = analyze_peaks(&x, &y, &o).unwrap();
        assert_eq!(r.peaks.len(), 2);
        assert!(r.baseline[0].is_nan() && r.baseline[1].is_finite());
        for (a, b) in r.peaks.iter().zip(&clean.peaks) {
            assert!(a.area.is_finite() && a.area_percent.is_finite());
            assert!((a.area - b.area).abs() < 2e-3 * b.area.abs(), "{} {}", a.area, b.area);
            assert_eq!(a.index, b.index);
        }
    }

    #[test]
    fn reversed_x_gives_the_same_positive_areas() {
        // No offset: on a flat plateau the valley point between the peaks is a tie.
        let (x, y0) = two_peaks();
        let y: Vec<f64> = y0.iter().map(|v| v - 0.1).collect();
        let fwd = analyze_peaks(&x, &y, &ChainOptions::default()).unwrap();
        let xr: Vec<f64> = x.iter().rev().copied().collect();
        let yr: Vec<f64> = y.iter().rev().copied().collect();
        let rev = analyze_peaks(&xr, &yr, &ChainOptions::default()).unwrap();
        assert_eq!(rev.peaks.len(), 2);
        // Listed by rising X, as Origin lists them, so both runs have the same order and limits.
        for (r, f) in rev.peaks.iter().zip(&fwd.peaks) {
            assert!(r.area > 0.0 && (r.area - f.area).abs() < 1e-9 * f.area, "{} {}", r.area, f.area);
            assert_eq!((r.center, r.left_x, r.right_x), (f.center, f.left_x, f.right_x));
        }
    }

    /// Origin's limits on a rising ramp (suite peakrules_int): the first row below 0.8 x the noise
    /// level, which depends on the X step.
    #[test]
    fn base_markers_stop_where_origin_does() {
        let x: Vec<f64> = (0..201).map(|i| i as f64 * 0.1).collect();
        let y: Vec<f64> = x.iter().map(|&t| 0.02 * t + gauss(t, 10.0, 0.7, 1.0)).collect();
        assert!((noise_level(&y) - 0.008_423_349_167_121).abs() < 1e-12);
        assert_eq!(base_markers(&x, &y, &[100], 0.8 * noise_level(&y)), [(3, 123)]);
        assert_eq!(noise_level(&[1.0, 2.0]), 0.0);
        assert!(base_markers(&[], &[], &[0], 1.0).is_empty());
    }

    #[test]
    fn unsorted_x_is_refused() {
        let (mut x, y) = two_peaks();
        x.swap(10, 300);
        assert_eq!(analyze_peaks(&x, &y, &ChainOptions::default()), Err(ChainError::UnsortedX));
    }

    /// Origin's Peak Analyzer, Integrate Peaks with its defaults (Constant baseline at the minimum),
    /// on two Gaussians over a slope (`re-workspace/scratch/t04`, `[Book1]Integration_Result1`).
    #[test]
    #[allow(clippy::excessive_precision)] // the digits as Origin printed them
    fn the_peak_analyzer_defaults_match_origin_where_the_rules_are_known() {
        let x: Vec<f64> = (0..401).map(|k| k as f64 * 0.05).collect();
        let y: Vec<f64> = x
            .iter()
            .map(|&x| {
                0.2 + 0.01 * x + (-(x - 5.0) * (x - 5.0) / 0.5).exp() + 0.6 * (-(x - 12.0) * (x - 12.0) / 0.8).exp()
            })
            .collect();
        let opts = ChainOptions { baseline: ChainBaseline::ConstantStat(BaselineStat::Minimum), ..Default::default() };
        let r = analyze_peaks(&x, &y, &opts).unwrap();
        assert_eq!(r.peaks.len(), 2);
        let (a, b) = (&r.peaks[0], &r.peaks[1]);
        assert_eq!((a.index + 1, b.index + 1), (101, 241), "Origin's Row Index");
        assert!((a.center - 5.0).abs() < 1e-12 && (b.center - 12.0).abs() < 1e-12);
        assert!((a.height - 1.05).abs() < 1e-12 && (b.height - 0.72).abs() < 1e-9);
        assert!((a.fwhm - 1.2206410202285873).abs() < 1e-9, "{}", a.fwhm);
        assert!((b.fwhm - 1.7137688378654659).abs() < 1e-9, "{}", b.fwhm);
        // Area % is of the whole corrected curve (total 4.2045): Origin 35.292 % for its area
        // 1.48386 over X 0.3 to 6.8; Argos's window starts at 0, so its area is a little larger.
        let total = 1.4838624273683825 / 0.35292138167211256;
        assert!((a.area_percent / 100.0 * total - a.area).abs() < 1e-3, "{} {}", a.area_percent, a.area);
        assert!((a.right_x - 6.8).abs() < 1e-9 && (b.left_x - 6.8).abs() < 1e-9, "the valley between them");
    }

    #[test]
    fn given_centres_replace_the_search() {
        let x = grid();
        // Two peaks on an offset of 3: the search would find both; give only the second, and a
        // centre between points, which snaps to the nearest one.
        let y: Vec<f64> = x.iter().map(|&x| 3.0 + gauss(x, 5.0, 0.4, 1.0) + gauss(x, 14.0, 0.6, 0.5)).collect();
        let r = analyze_peaks_at(&x, &y, &ChainOptions::default(), &[14.01, 13.99, f64::NAN]).unwrap();
        assert_eq!(r.peaks.len(), 1, "two centres on one point are one peak");
        assert_eq!(r.peaks[0].center, 14.0);
        // Measured above the lowest point (about 3), not above zero.
        assert!((r.peaks[0].height - 0.5).abs() < 1e-3, "{}", r.peaks[0].height);
        assert!((r.peaks[0].fwhm - 0.6 * 2.354_820).abs() < 0.02, "{}", r.peaks[0].fwhm);
        // A small bump that the height filter would drop is kept when given.
        let r = analyze_peaks_at(&x, &y, &ChainOptions::default(), &[5.0, 14.0]).unwrap();
        assert_eq!(r.peaks.iter().map(|p| p.center).collect::<Vec<_>>(), vec![5.0, 14.0]);
        assert!(analyze_peaks_at(&x, &y, &ChainOptions::default(), &[]).unwrap().peaks.is_empty());
    }

    /// Given centres of downward peaks: the mirrored curve gives the mirrored numbers.
    #[test]
    fn given_centres_can_be_downward_peaks() {
        let x = grid();
        let up: Vec<f64> = x.iter().map(|&x| 3.0 + gauss(x, 5.0, 0.4, 1.0) + gauss(x, 14.0, 0.6, 0.5)).collect();
        let down: Vec<f64> = up.iter().map(|y| -y).collect();
        // One centre on the slope of its peak, and one peak alone beside the larger one.
        for centers in [&[5.2, 14.0][..], &[14.0]] {
            let a = analyze_peaks_at(&x, &up, &ChainOptions::default(), centers).unwrap().peaks;
            let b = analyze_peaks_at(&x, &down, &ChainOptions::default(), centers).unwrap().peaks;
            assert_eq!(a.len(), centers.len());
            for (a, b) in a.iter().zip(&b) {
                assert!(a.height > 0.0, "{}", a.height);
                assert_eq!((a.height, a.area, a.fwhm), (-b.height, -b.area, b.fwhm));
                assert_eq!((a.left_x, a.right_x), (b.left_x, b.right_x));
            }
        }
        // Small upward peaks on a falling background stay upward ones, below the middle of the data or not.
        let y: Vec<f64> = x.iter().map(|&x| 10.0 * (-x / 3.0).exp() + gauss(x, 15.0, 0.4, 0.2)).collect();
        assert!(analyze_peaks_at(&x, &y, &ChainOptions::default(), &[15.0]).unwrap().peaks[0].height > 0.0);
        // A curve that only falls has no direction.
        let y: Vec<f64> = x.iter().map(|&x| -x).collect();
        assert!(analyze_peaks_at(&x, &y, &ChainOptions::default(), &[3.0]).unwrap().peaks[0].height > 0.0);
    }

    /// Min&Max with the further quantities: Y = 0 as the lower edge, and each direction's own whole curve.
    #[test]
    fn min_and_max_levels_with_areas_from_zero() {
        let x = grid();
        let y: Vec<f64> = x.iter().map(|&x| 3.0 + gauss(x, 5.0, 0.4, 1.0) - gauss(x, 14.0, 0.6, 0.5)).collect();
        let limits = LimitMode::Fixed { left: 1.0, right: 1.0 };
        let find = FindOptions { direction: PeakDirection::Both, filter: PeakFilter::Number(1), ..Default::default() };
        let o = ChainOptions { baseline: ChainBaseline::MinMax, find, limits };
        let r = analyze_peaks(&x, &y, &o).unwrap();
        let (up, down) = (&r.peaks[0], &r.peaks[1]);
        assert!(up.height > 1.4 && down.height < -1.4, "{} {}", up.height, down.height);
        for p in [up, down] {
            assert!((100.0 * p.area / r.curve_area_for(p) - p.area_percent).abs() < 1e-9);
        }
        assert!(r.curve_area > 0.0 && r.curve_area_for(down) < 0.0);
        let z = analyze_peaks_from_zero(&x, &y, &o, None).unwrap();
        assert_eq!((z.peaks[1].height, z.peaks[1].left_x), (down.height, 13.0));
        // The level of 3 over 2 units of X, less the part of the peak inside.
        let inside = 0.5 * 0.6 * std::f64::consts::TAU.sqrt();
        assert!((z.peaks[1].area - (6.0 - 0.9044 * inside)).abs() < 1e-3, "{}", z.peaks[1].area);
        assert_eq!(z.curve_area_for(&z.peaks[0]), z.curve_area_for(&z.peaks[1]));
    }
}

//! Find X from Y and Find Y from X on a fitted curve (standard curves; `docs/spec/fitting-find-xy.md`).
//!
//! Follows OriginLab's published page "Finding Y/X from X/Y Standard Curves": Y from X is the fitted function itself;
//! X from Y walks along the curve over the X range of the data, brackets every crossing and bisects it. A straight
//! line fit has closed forms for X and its limits; the limits of the other fits are where the confidence band reaches
//! the given Y.
//!
//! The page stops the bisection when Y is met within 1e-8. Here it goes on until X has all its digits, so that data of
//! any size (currents of 1e-9 A) are met.

use serde::{Deserialize, Serialize};

/// X and Y range of the points that took part in the fit.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DataRange {
    pub x: (f64, f64),
    pub y: (f64, f64),
}

impl DataRange {
    /// The range of the points; `None` when there is none.
    pub fn of(points: impl Iterator<Item = (f64, f64)>) -> Option<DataRange> {
        let mut r = DataRange { x: (f64::INFINITY, f64::NEG_INFINITY), y: (f64::INFINITY, f64::NEG_INFINITY) };
        for (x, y) in points.filter(|(x, y)| x.is_finite() && y.is_finite()) {
            r.x = (r.x.0.min(x), r.x.1.max(x));
            r.y = (r.y.0.min(y), r.y.1.max(y));
        }
        (r.x.0 <= r.x.1).then_some(r)
    }

    pub fn holds_y(&self, y: f64) -> bool {
        y >= self.y.0 && y <= self.y.1
    }
}

/// One solution of Find X from Y, or one value of Find Y from X, with its confidence limits (NaN where they do not
/// exist).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found {
    pub value: f64,
    pub lower: f64,
    pub upper: f64,
}

impl Found {
    pub const MISSING: Found = Found { value: f64::NAN, lower: f64::NAN, upper: f64::NAN };
}

/// Intervals of the uniform curve along which the crossings are looked for.
const STEPS: usize = 1000;

/// Lower and upper confidence limit of the curve at the given X values.
pub type Limits<'a> = &'a dyn Fn(&[f64]) -> (Vec<f64>, Vec<f64>);

/// The curve sampled over the X range of the data, for any number of Y values.
pub struct CurveSearch<'a> {
    curve: &'a dyn Fn(f64) -> f64,
    limits: Option<Limits<'a>>,
    range: DataRange,
    x: Vec<f64>,
    y: Vec<f64>,
    /// How far from Y the curve may be at a sample beside a turning point and still touch it: the rounding of the curve.
    touch: Vec<f64>,
    lower: Vec<f64>,
    upper: Vec<f64>,
}

impl<'a> CurveSearch<'a> {
    pub fn new(curve: &'a dyn Fn(f64) -> f64, limits: Option<Limits<'a>>, range: DataRange) -> Self {
        let (lo, hi) = range.x;
        let mut x: Vec<f64> =
            (0..=STEPS).map(|i| if i == STEPS { hi } else { lo + (hi - lo) * (i as f64 / STEPS as f64) }).collect();
        // X values over several decades (concentrations): the first step of the uniform curve would hold most of the
        // data, so points with equal ratios are looked at too.
        if lo > 0.0 && hi / lo > 100.0 {
            let (a, b) = (lo.ln(), hi.ln());
            x.extend(
                (1..STEPS).map(|i| (a + (b - a) * (i as f64 / STEPS as f64)).exp()).filter(|v| *v > lo && *v < hi),
            );
            x.sort_by(f64::total_cmp);
        }
        x.dedup();
        // The top of a peak between two samples: without it a Y just below the top would be missed.
        let y: Vec<f64> = x.iter().map(|x| curve(*x)).collect();
        let size = range.y.0.abs().max(range.y.1.abs());
        let mut touch = vec![0.0; x.len()];
        let mut turns = Vec::new();
        let last = x.len() - 1;
        for i in 0..=last {
            // At an end the turning point can only lie in the one step beside it.
            let (before, after) = (i.saturating_sub(1), (i + 1).min(last));
            let (a, b, c) = (y[before], y[i], y[after]);
            let sign = if b >= a && b >= c && (b > a || b > c) {
                1.0
            } else if b <= a && b <= c && (b < a || b < c) {
                -1.0
            } else {
                continue;
            };
            if (b - a).abs().max((b - c).abs()) > 1e-12 * b.abs().max(a.abs()).max(c.abs()) {
                let top = turning_point(curve, sign, x[before], x[after]);
                if (i == 0 || i == last) && sign * curve(top) <= sign * b {
                    continue;
                }
                // The rounding is that of the largest values, but never so much that the two crossings beside a tiny
                // peak are taken for one.
                let height = (b - a).abs().max((b - c).abs());
                touch[i] = (8.0 * f64::EPSILON * size).min(1e-3 * height);
                turns.push((top, touch[i]));
            }
        }
        let (mut x, mut y) = (x, y);
        if !turns.is_empty() {
            turns.extend(x.into_iter().zip(touch));
            turns.sort_by(|a, b| a.0.total_cmp(&b.0).then(b.1.total_cmp(&a.1)));
            turns.dedup_by_key(|t| t.0);
            (x, touch) = turns.into_iter().unzip();
            y = x.iter().map(|x| curve(*x)).collect();
        }
        let (lower, upper) = limits.map(|f| f(&x)).unwrap_or_default();
        CurveSearch { curve, limits, range, x, y, touch, lower, upper }
    }

    /// The first `max` X values, from small to large, at which the curve has the value `y`. None for a `y` outside
    /// the Y range of the data.
    pub fn find(&self, y: f64, max: usize) -> Vec<Found> {
        if !self.range.holds_y(y) {
            return Vec::new();
        }
        let mut roots = Vec::new();
        let side: Vec<f64> = self
            .y
            .iter()
            .zip(&self.touch)
            .map(|(f, touch)| {
                let d = f - y;
                if d.is_nan() || d.abs() > touch.max(8.0 * f64::EPSILON * y.abs()) { d } else { 0.0 }
            })
            .collect();
        let mut i = 0;
        while i < side.len() && roots.len() < max {
            let d = side[i];
            if d == 0.0 {
                // A stretch on which the curve equals Y has no one X; a single point is a solution. So is a turning
                // point together with the samples right beside it, which differ from it by rounding only: they are
                // much closer to each other than to the samples around them.
                let end = (i..side.len()).find(|k| side[*k] != 0.0).unwrap_or(side.len());
                let around = self.x[end.min(side.len() - 1)] - self.x[i.saturating_sub(1)];
                if self.x[end - 1] - self.x[i] <= 0.1 * around {
                    let miss = |k: &usize| (self.y[*k] - y).abs();
                    let nearest = (i..end).min_by(|a, b| miss(a).total_cmp(&miss(b))).unwrap_or(i);
                    let (before, after) = (i.checked_sub(1).map(|k| side[k]), side.get(end).copied());
                    roots.push(match (before, after) {
                        (Some(a), Some(b)) if a * b < 0.0 => {
                            self.bisect(y, self.x[i - 1], self.x[end], a > 0.0).unwrap_or(self.x[nearest])
                        }
                        _ => self.x[nearest],
                    });
                }
                i = end;
                continue;
            }
            if let Some(&next) = side.get(i + 1)
                && d * next < 0.0
                && let Some(x) = self.bisect(y, self.x[i], self.x[i + 1], d > 0.0)
            {
                roots.push(x);
            }
            i += 1;
        }
        roots.into_iter().map(|x| self.with_limits(x, y)).collect()
    }

    /// The crossing between `a` (above Y if `above`) and `b`, or none when the curve jumps over Y (a pole, a step).
    fn bisect(&self, y: f64, mut a: f64, mut b: f64, above: bool) -> Option<f64> {
        let miss = |x: f64| (self.curve)(x) - y;
        loop {
            let m = a + (b - a) / 2.0;
            if m <= a.min(b) || m >= a.max(b) {
                break;
            }
            let d = miss(m);
            if d.is_nan() {
                return None;
            }
            if d == 0.0 {
                return Some(m);
            }
            if (d > 0.0) == above { a = m } else { b = m }
        }
        let (da, db) = (miss(a).abs(), miss(b).abs());
        let (x, d) = if da <= db { (a, da) } else { (b, db) };
        let span = (self.range.y.1 - self.range.y.0).max(y.abs());
        (d <= 1e-6 * span).then_some(x)
    }

    /// The limits of X: how far from `x` the confidence band still holds `y`. A side on which the band holds it up to
    /// the end of the data has no limit.
    fn with_limits(&self, x: f64, y: f64) -> Found {
        let Some(limits) = self.limits else { return Found { value: x, ..Found::MISSING } };
        let holds = |l: f64, u: f64| {
            if l.is_nan() || u.is_nan() { None } else { Some(l <= y && y <= u) }
        };
        let holds_at = |x: f64| {
            let (l, u) = limits(&[x]);
            holds(l[0], u[0])
        };
        if holds_at(x).is_none() {
            return Found { value: x, ..Found::MISSING };
        }
        let at = self.x.partition_point(|v| *v < x);
        let after = self.x.partition_point(|v| *v <= x);
        let left: Vec<usize> = (0..at).rev().collect();
        let right: Vec<usize> = (after..self.x.len()).collect();
        let edge = |order: &[usize]| -> f64 {
            let mut inside = x;
            for &k in order {
                match holds(self.lower[k], self.upper[k]) {
                    None => return f64::NAN,
                    Some(true) => inside = self.x[k],
                    Some(false) => {
                        let mut outside = self.x[k];
                        loop {
                            let m = inside + (outside - inside) / 2.0;
                            if m <= inside.min(outside) || m >= inside.max(outside) {
                                return inside;
                            }
                            match holds_at(m) {
                                None => return f64::NAN,
                                Some(true) => inside = m,
                                Some(false) => outside = m,
                            }
                        }
                    }
                }
            }
            f64::NAN
        };
        Found { value: x, lower: edge(&left), upper: edge(&right) }
    }
}

/// The largest (`sign` 1) or smallest (-1) value of the curve between `a` and `b`, by golden section.
fn turning_point(curve: &dyn Fn(f64) -> f64, sign: f64, mut a: f64, mut b: f64) -> f64 {
    let g = 0.5 * (5f64.sqrt() - 1.0);
    let f = |x: f64| sign * curve(x);
    let (mut c, mut d) = (b - g * (b - a), a + g * (b - a));
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..50 {
        if fc >= fd {
            (b, d, fd) = (d, c, fc);
            c = b - g * (b - a);
            fc = f(c);
        } else {
            (a, c, fc) = (c, d, fd);
            d = a + g * (b - a);
            fd = f(d);
        }
    }
    if fc >= fd { c } else { d }
}

/// A fitted straight line `y = y_ref + slope (x - x_ref)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Line {
    pub x_ref: f64,
    pub y_ref: f64,
    pub slope: f64,
    /// What the limits need: only for a line fitted without weights and with both parameters free. `x_ref` and
    /// `y_ref` are then the means of X and Y.
    pub simple: Option<SimpleLine>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SimpleLine {
    pub n: usize,
    /// Residual standard deviation.
    pub s: f64,
    /// `sum (x - mean x)^2`.
    pub sxx: f64,
    /// The Student t value of the confidence level.
    pub t: f64,
}

impl Line {
    /// The X at which the line has the value `y`, also beyond the data. With `s_x = s/b sqrt(A)` the limits are
    /// `x -+ t s_x`, where `A` is `1 + 1/n + (y - mean y)^2 / (b^2 Sxx)` for a `y` within the Y range of the data and
    /// `1/n + (mean y)^2 / (b^2 Sxx)` for one beyond it: both as printed on OriginLab's page. (The second is the
    /// textbook form for `y = 0`, the X intercept of standard addition; the page gives it for every `y`.)
    pub fn x_at(&self, y: f64, range: &DataRange) -> Found {
        let size = range.y.0.abs().max(range.y.1.abs());
        let change = self.slope.abs() * (range.x.1 - range.x.0);
        // A horizontal line: its slope is the rounding of the sums.
        let rises = change > 32.0 * f64::EPSILON * size;
        if !y.is_finite() || !rises {
            return Found::MISSING;
        }
        let x = self.x_ref + (y - self.y_ref) / self.slope;
        let Some(l) = self.simple else { return Found { value: x, ..Found::MISSING } };
        let b2sxx = self.slope * self.slope * l.sxx;
        let n = l.n as f64;
        let inner = if range.holds_y(y) {
            1.0 + 1.0 / n + (y - self.y_ref).powi(2) / b2sxx
        } else {
            1.0 / n + self.y_ref.powi(2) / b2sxx
        };
        let half = l.t * l.s / self.slope.abs() * inner.sqrt();
        Found { value: x, lower: x - half, upper: x + half }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn search<'a>(f: &'a dyn Fn(f64) -> f64, x: (f64, f64), y: (f64, f64)) -> CurveSearch<'a> {
        CurveSearch::new(f, None, DataRange { x, y })
    }

    fn values(found: &[Found]) -> Vec<f64> {
        found.iter().map(|f| f.value).collect()
    }

    #[test]
    fn a_peak_has_two_solutions_from_left_to_right_up_to_its_top() {
        let f = |x: f64| 3.0 * (-(x - 4.0) * (x - 4.0) / 2.0).exp();
        let s = search(&f, (0.0, 10.0), (-0.1, 3.2));
        let half = (2.0 * 2f64.ln()).sqrt();
        let got = values(&s.find(1.5, 5));
        assert_eq!(got.len(), 2);
        assert!((got[0] - (4.0 - half)).abs() < 1e-13 && (got[1] - (4.0 + half)).abs() < 1e-13, "{got:?}");
        assert_eq!(s.find(1.5, 1).len(), 1);
        // Just below the top both solutions lie within one step of the uniform curve.
        assert_eq!(s.find(3.0 - 1e-9, 5).len(), 2);
        assert!(s.find(3.1, 5).is_empty(), "within the data but above the curve");
        assert!(s.find(3.3, 5).is_empty() && s.find(f64::NAN, 5).is_empty());
    }

    #[test]
    fn a_narrow_peak_between_two_samples_is_not_lost() {
        let f = |x: f64| (-((x - 500.4) / 0.6).powi(2)).exp();
        let got = values(&search(&f, (0.0, 1000.0), (0.0, 1.0)).find(0.99, 4));
        let w = 0.6 * (-(0.99f64).ln()).sqrt();
        assert_eq!(got.len(), 2, "{got:?}");
        assert!((got[0] - (500.4 - w)).abs() < 1e-9 && (got[1] - (500.4 + w)).abs() < 1e-9, "{got:?}");
    }

    #[test]
    fn small_and_shifted_values_keep_their_digits() {
        let f = |x: f64| 2e-9 * (-x / 3.0).exp();
        let got = search(&f, (0.0, 20.0), (0.0, 2e-9)).find(1e-9, 2);
        assert!((got[0].value - 3.0 * 2f64.ln()).abs() < 1e-13);
        let f = |x: f64| 1e6 + 1e-3 * (x - 5e4);
        let got = search(&f, (5e4, 5e4 + 10.0), (1e6, 1e6 + 0.01)).find(1e6 + 0.0025, 2);
        assert!((got[0].value - 50002.5).abs() < 1e-6, "{got:?}");
        // Concentrations over six decades: the crossing lies in the first uniform step.
        let f = |x: f64| x / (x + 1e-8);
        let got = search(&f, (1e-9, 1e-3), (0.0, 1.0)).find(0.5, 2);
        assert!((got[0].value / 1e-8 - 1.0).abs() < 1e-12, "{got:?}");
    }

    #[test]
    fn a_flat_stretch_a_pole_and_a_step_are_not_solutions() {
        let flat = |x: f64| if x < 3.0 { 1.0 } else { x - 2.0 };
        assert!(search(&flat, (0.0, 10.0), (0.0, 8.0)).find(1.0, 3).is_empty());
        let pole = |x: f64| 1.0 / (x - std::f64::consts::PI);
        let got = search(&pole, (0.0, 10.0), (-100.0, 100.0)).find(0.5, 3);
        assert_eq!(got.len(), 1);
        assert!((got[0].value - (std::f64::consts::PI + 2.0)).abs() < 1e-12);
        let step = |x: f64| if x < 3.3 { 0.0 } else { 1.0 };
        assert!(search(&step, (0.0, 10.0), (0.0, 1.0)).find(0.5, 3).is_empty());
        let touch = |x: f64| (x - 5.0) * (x - 5.0);
        assert_eq!(values(&search(&touch, (0.0, 10.0), (0.0, 25.0)).find(0.0, 3)), [5.0]);
    }

    /// The Y value of a turning point itself has one solution, wherever the turning point lies between the samples
    /// and whatever is added to the curve.
    #[test]
    fn the_top_and_the_bottom_of_a_curve_are_one_solution() {
        for (top, tolerance) in [(1.0, 1e-7), (-7.0, 1e-7), (0.0, 1e-7), (100.0, 1e-6), (1e6, 1e-4)] {
            // On a sample, halfway between two samples, and anywhere.
            for at in [5.0, 5.005, 4.99731, 0.004] {
                for sign in [1.0, -1.0] {
                    // Written as a fitted parabola is, so that the lowest value has the rounding of its terms.
                    let (a, b) = (top + sign * at * at, -2.0 * sign * at);
                    let f = |x: f64| a + b * x + sign * x * x;
                    let y = (top - 30.0, top + 30.0);
                    let got = values(&search(&f, (0.0, 10.0), y).find(top, 3));
                    assert!(got.len() == 1 && (got[0] - at).abs() < tolerance, "{top} {at} {sign}: {got:?}");
                    // Close to it there are two again, or none.
                    let near = 1e-7f64.max(1e-12 * top.abs());
                    let got = values(&search(&f, (0.0, 10.0), y).find(top + sign * near, 3));
                    let w = near.sqrt();
                    assert!(
                        got.len() == 2 && (got[1] - got[0] - 2.0 * w).abs() < 0.1 * w,
                        "{top} {at} {sign}: {got:?}"
                    );
                    assert!(search(&f, (0.0, 10.0), y).find(top - sign * near, 3).is_empty());
                }
            }
        }
        let peak = |x: f64| 1.0 + 5.0 * (-0.5 * ((x - 5.0) / 1.5f64).powi(2)).exp();
        let got = values(&search(&peak, (0.0, 10.0), (1.0, 6.0)).find(6.0, 3));
        assert!(got.len() == 1 && (got[0] - 5.0).abs() < 1e-7, "{got:?}");
        // A tiny second peak: its two crossings are far apart although their Y is tiny beside the first peak.
        let two = |x: f64| (-(x - 2.0).powi(2) * 20.0).exp() + 1e-17 * (-(x - 8.0).powi(2)).exp();
        let got = values(&search(&two, (0.0, 10.0), (0.0, 1.0)).find(0.99e-17, 9));
        let w = (-(0.99f64).ln()).sqrt();
        assert!(got.len() == 4 && (got[2] - 8.0 + w).abs() < 1e-6 && (got[3] - 8.0 - w).abs() < 1e-6, "{got:?}");
    }

    #[test]
    fn the_limits_are_where_the_band_reaches_the_value() {
        let f = |x: f64| 2.0 * x;
        let band = |xs: &[f64]| {
            (xs.iter().map(|x| 2.0 * x - 1.0).collect::<Vec<f64>>(), xs.iter().map(|x| 2.0 * x + 0.5).collect())
        };
        let s = CurveSearch::new(&f, Some(&band), DataRange { x: (0.0, 10.0), y: (0.0, 20.0) });
        let r = s.find(10.0, 1)[0];
        assert!((r.lower - 4.75).abs() < 1e-12 && (r.upper - 5.5).abs() < 1e-12, "{r:?}");
        let r = s.find(0.25, 1)[0];
        assert!(r.lower.is_nan() && (r.upper - 0.625).abs() < 1e-12, "no limit beyond the data: {r:?}");
        let nan = |xs: &[f64]| (vec![f64::NAN; xs.len()], vec![f64::NAN; xs.len()]);
        let r = CurveSearch::new(&f, Some(&nan), DataRange { x: (0.0, 10.0), y: (0.0, 20.0) }).find(10.0, 1)[0];
        assert!(r.value == 5.0 && r.lower.is_nan() && r.upper.is_nan());
        // A perfect fit has a band without width.
        let thin = |xs: &[f64]| {
            let v: Vec<f64> = xs.iter().map(|x| f(*x)).collect();
            (v.clone(), v)
        };
        let r = CurveSearch::new(&f, Some(&thin), DataRange { x: (0.0, 10.0), y: (0.0, 20.0) }).find(7.3, 1)[0];
        assert!((r.lower - 3.65).abs() < 1e-14 && (r.upper - 3.65).abs() < 1e-14, "{r:?}");
    }
}

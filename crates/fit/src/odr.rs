//! Nonlinear fit with errors in x and y: orthogonal distance regression (`docs/spec/fitting.md`, section 19).
//!
//! The fit minimises `sum ((f(x_i + d_i; b) - y_i) / sy_i)^2 + (d_i / sx_i)^2` over the parameters `b` and one shift
//! `d_i` of x per point. For given parameters every shift is the solution of a problem of its own, the point of the
//! curve nearest to the data point in units of the errors, so the shifts are found point by point and only the
//! parameters are left for the Levenberg-Marquardt iteration (the work grows linearly with the points).
//!
//! With the slope `s = f'(x + d)`, eliminating the shift from the Jacobian leaves each point with the weight
//! `W = 1 / (sy^2 + s^2 sx^2)` and the residual `sqrt(W) (y - f + s d)`, whose square is the point's share of the sum of
//! squares. The covariance is `(J'WJ)^-1`, the same as from the full Jacobian over parameters and shifts.

use std::cell::Cell;

use nalgebra::{DMatrix, DVector};

use crate::nlsf::{Algorithm, FitFunction, FitOptions, Fitter};
use crate::report::{FitError, FitReport};
use crate::rounding::{mean_and_spread, rounding_ss};

/// Points of the curve looked at (besides those of the data) when the nearest one is searched.
const SAMPLES: usize = 2000;
/// Factor between the steps of a numeric slope that turns out too long (no simple ratio: a periodic model must not repeat
/// over both).
const SHORTER: f64 = 7.389;

/// Fits `func` to the points `(x, y)` with the standard errors `sx` of x (`None`: 1 for every point) and the y weights
/// of `opts.weighting` (1 without weights). An x error of 0 holds x as it is, a negative one counts as its absolute
/// value, and a point with a missing one is left out.
pub fn fit_odr(
    func: &FitFunction,
    x: &[f64],
    y: &[f64],
    sx: Option<&[f64]>,
    opts: &FitOptions,
) -> Result<FitReport, FitError> {
    if let Some(sx) = sx
        && sx.len() != x.len()
    {
        return Err(FitError::LengthMismatch { x: x.len(), y: sx.len() });
    }
    let error = |i: usize| sx.map_or(1.0, |s| s[i].abs());
    let y_used: Vec<f64> =
        y.iter().enumerate().map(|(i, v)| if i < x.len() && error(i).is_finite() { *v } else { f64::NAN }).collect();
    let mut plain = FitOptions { algorithm: Algorithm::LevenbergMarquardt, ..opts.clone() };
    let base = Fitter::new(func, x, &y_used, &plain)?;
    let sx: Vec<f64> = base.used.iter().map(|&i| error(i)).collect();
    let problem = Problem::new(&base, sx);

    let mut best = problem.solve(base.p.clone(), opts, true);
    if opts.max_iterations > 1 && !base.free.is_empty() {
        // There may be several minima, and the lowest one found wins. Other starts: the fit without x errors, and both
        // with every point held to the part of the curve next to it, so that no point changes sides early on.
        plain.max_iterations = opts.max_iterations;
        // From the same starting values, so that they are not searched twice.
        let mut same = func.clone();
        same.params.iter_mut().zip(&base.p).for_each(|(s, v)| s.initial = *v);
        let mut ordinary = Fitter::new(&same, x, &y_used, &plain)?;
        for _ in 0..opts.max_iterations {
            if ordinary.step().converged {
                break;
            }
        }
        for (p, whole) in [(&ordinary.p, true), (&base.p, false), (&ordinary.p, false)] {
            let other = problem.solve(p.clone(), opts, whole);
            if other.better_than(&best) {
                best = other;
            }
        }
    }

    let jac = problem.jacobian(&best.p, &best.feet);
    let inverse = inverse_of_normal(&jac);
    let noise = problem.noise(&best.feet);
    let mut out = base;
    out.p = best.p;
    out.cost = best.cost;
    out.iterations = best.iterations;
    out.converged = best.converged;
    let mut report = out.report(&jac, inverse, noise, None);
    report.model = format!("{} (ODR)", report.model);
    report.damping = None; // ODR's iteration starts afresh every time
    Ok(report)
}

/// The nearest point of the curve to one data point.
#[derive(Debug, Clone, Copy)]
struct Foot {
    /// The shift of x.
    d: f64,
    /// `sqrt(W)`.
    weight: f64,
    /// The signed distance `sqrt(W) (y - f + s d)`.
    e: f64,
    /// `x + d`, where the model was evaluated.
    at: f64,
    slope: f64,
    /// The step over which the slope of the curve was found there.
    step: f64,
}

struct Solution {
    p: Vec<f64>,
    feet: Vec<Foot>,
    cost: f64,
    iterations: usize,
    converged: bool,
}

impl Solution {
    /// Lower by more than rounding, or as low and converged when the other is not.
    fn better_than(&self, other: &Solution) -> bool {
        self.cost < other.cost * (1.0 - 1e-9)
            || (self.converged && !other.converged && self.cost <= other.cost * (1.0 + 1e-9))
    }
}

struct Problem<'a> {
    func: &'a FitFunction,
    xs: &'a [f64],
    ys: &'a [f64],
    sx: Vec<f64>,
    sy: Vec<f64>,
    free: &'a [usize],
    /// Places where the curve is looked at to find the nearest point, in increasing order.
    samples: Vec<f64>,
    /// The step tried first for the slope of the curve, per point.
    step: Vec<f64>,
}

impl<'a> Problem<'a> {
    fn new(base: &'a Fitter<'_>, sx: Vec<f64>) -> Self {
        let xs = &base.xs;
        let samples = if sx.iter().any(|s| *s > 0.0) { samples(xs, &sx) } else { Vec::new() };
        let step = steps(xs, &sx);
        let sy: Vec<f64> = base.sw.iter().map(|w| 1.0 / w).collect();
        Problem { func: base.func, xs, ys: &base.ys, sx, sy, free: &base.free, samples, step }
    }

    /// The largest sum of squares that the rounding of y, and of x where it has an error, leaves at these places.
    fn noise(&self, feet: &[Foot]) -> f64 {
        let w: Vec<f64> = feet.iter().map(|f| f.weight * f.weight).collect();
        let (_, spread) = mean_and_spread(self.ys, &w);
        let level = |i: usize| {
            let of_x = if self.sx[i] > 0.0 { (feet[i].slope * self.xs[i]).abs() } else { 0.0 };
            self.ys[i].abs() + of_x
        };
        rounding_ss(&w, level, spread)
    }

    /// Levenberg-Marquardt over the parameters from `p`; bounds are kept by holding the parameters that press against
    /// them, so a fit that ends on a bound is at the lowest point the bounds allow. The `whole` curve is searched for the
    /// nearest points from the start, or only at the end.
    fn solve(&self, mut p: Vec<f64>, opts: &FitOptions, whole: bool) -> Solution {
        let mut feet = self.feet(&p, None, whole);
        let mut cost = sum(&feet);
        // The lowest place where the whole curve was searched. A curve that runs away (an amplitude of 1e19) no longer
        // has numbers of x for its nearest points, and the sum followed on the way is not the real one.
        let mut sure = (p.clone(), feet.clone(), cost);
        let mut lambda = 1e-3;
        let mut iterations = 0;
        let mut converged = self.free.is_empty() || cost <= self.noise(&feet);
        loop {
            let (mut last_gain, mut least_gain) = (f64::INFINITY, f64::INFINITY);
            // Iterations in a row at the end that brought the gain no nearer to 0: its own rounding.
            let mut stuck = 0;
            // Steps in a row that lowered the sum by no more than the tolerance (a valley without an end, for parameters
            // that replace each other).
            let mut still = 0;
            while !converged && iterations < opts.max_iterations {
                iterations += 1;
                let jac = self.jacobian(&p, &feet);
                let e = DVector::from_iterator(feet.len(), feet.iter().map(|f| f.e));
                let g = jac.tr_mul(&e);
                let moving: Vec<usize> = (0..self.free.len()).filter(|&k| !self.pressed(&p, k, g[k])).collect();
                let Some(mut system) = System::new(&jac, &moving, &e) else {
                    converged = true;
                    break;
                };
                // What a full step would gain if the model were linear: 0 at the minimum, in any unit.
                let gain = system.gain;
                if gain <= opts.tolerance.powi(2) * cost {
                    converged = true;
                    break;
                }
                // Near the end the sums of two steps differ by less than their rounding; the gain still tells them apart.
                let end = gain <= 1e-9 * cost;
                stuck = if end && gain > 0.9 * least_gain { stuck + 1 } else { 0 };
                if stuck > 3 {
                    converged = true;
                    break;
                }
                if gain > 0.05 * last_gain && gain <= 1e-2 * cost {
                    // The bend of the curve, which the Jacobian leaves out, makes the steps converge slowly.
                    system = self.with_bend(&p, &feet, &moving, &g, &jac, cost).unwrap_or(system);
                }
                last_gain = gain;
                least_gain = gain.min(least_gain);
                let before = cost;
                let mut accepted = false;
                while lambda < 1e14 {
                    let mut next = p.clone();
                    for (step, &k) in system.step(lambda).iter().zip(&moving) {
                        let j = self.free[k];
                        next[j] = self.clip(j, p[j] + step);
                    }
                    let trial = self.feet(&next, Some(&feet), false);
                    let c = sum(&trial);
                    let slack = if end { 1e-10 } else { 0.0 };
                    if c.is_finite() && next != p && c <= cost * (1.0 + slack) {
                        // Far from the end another part of the curve may often lie nearer to a point.
                        let search = whole && gain > 1e-3 * cost;
                        feet = if search { self.feet(&next, Some(&trial), true) } else { trial };
                        (p, cost) = (next, sum(&feet));
                        if search && cost < sure.2 {
                            sure = (p.clone(), feet.clone(), cost);
                        }
                        lambda = (lambda / 10.0).max(1e-15);
                        accepted = true;
                        break;
                    }
                    lambda *= 10.0;
                }
                still = if before - cost <= opts.tolerance * before { still + 1 } else { 0 };
                converged = !accepted || cost <= self.noise(&feet) || still >= 10;
            }
            // On the way every nearest point was followed from the last parameters. Now look whether another part of the
            // curve lies nearer to a point, and go on if so.
            let last = cost;
            feet = self.feet(&p, Some(&feet), true);
            cost = sum(&feet);
            if cost >= last * (1.0 - 1e-10) {
                break;
            }
            converged = false;
            if iterations >= opts.max_iterations {
                break;
            }
        }
        if cost > sure.2 * (1.0 + 1e-6) {
            (p, feet, cost) = sure;
            converged = false;
        }
        Solution { p, feet, cost, iterations, converged }
    }

    /// The linear problem with the true second derivatives of the sum of squares, from differences of its gradient.
    /// `None` where they do not describe a minimum.
    fn with_bend(
        &self,
        p: &[f64],
        feet: &[Foot],
        moving: &[usize],
        g: &DVector<f64>,
        jac: &DMatrix<f64>,
        cost: f64,
    ) -> Option<System> {
        let m = moving.len();
        let gradient = |p: &[f64]| -> Vec<f64> {
            let feet = self.feet(p, Some(feet), false);
            let g = self.jacobian(p, &feet).tr_mul(&DVector::from_iterator(feet.len(), feet.iter().map(|f| f.e)));
            moving.iter().map(|&k| g[k]).collect()
        };
        let mut h = DMatrix::<f64>::zeros(m, m);
        for (col, &k) in moving.iter().enumerate() {
            let j = self.free[k];
            let step = 1e-4 * cost.sqrt() / jac.column(k).norm();
            let mut q = p.to_vec();
            q[j] = p[j] + step;
            let (up, above) = (gradient(&q), q[j]);
            q[j] = p[j] - step;
            let down = gradient(&q);
            for row in 0..m {
                h[(row, col)] = (down[row] - up[row]) / (above - q[j]);
            }
        }
        if h.iter().any(|v| !v.is_finite()) {
            return None;
        }
        System::from_normal(&(0.5 * (&h + h.transpose())), &DVector::from_iterator(m, moving.iter().map(|&k| g[k])))
    }

    fn clip(&self, j: usize, v: f64) -> f64 {
        let s = &self.func.params[j];
        let v = s.lower.map_or(v, |lo| v.max(lo));
        s.upper.map_or(v, |hi| v.min(hi))
    }

    /// Whether free parameter `k` lies on a bound and the descent direction `g` points out of it.
    fn pressed(&self, p: &[f64], k: usize, g: f64) -> bool {
        let s = &self.func.params[self.free[k]];
        let v = p[self.free[k]];
        s.lower.is_some_and(|lo| v <= lo && g <= 0.0) || s.upper.is_some_and(|hi| v >= hi && g >= 0.0)
    }

    /// The derivatives of the model by the free parameters at the nearest points, times `sqrt(W)`.
    fn jacobian(&self, p: &[f64], feet: &[Foot]) -> DMatrix<f64> {
        let values =
            |p: &[f64]| -> Vec<f64> { self.func.with_curve(p, |curve| feet.iter().map(|f| curve(f.at)).collect()) };
        let f0 = values(p);
        let mut jac = DMatrix::<f64>::zeros(feet.len(), self.free.len());
        for (k, &j) in self.free.iter().enumerate() {
            let mut q = p.to_vec();
            let d = crate::derivative::central(p[j], 6e-6 * p[j].abs().max(1e-3), &f0, |v| {
                q[j] = v;
                values(&q)
            });
            for (i, f) in feet.iter().enumerate() {
                jac[(i, k)] = if f.weight > 0.0 { f.weight * d[i] } else { 0.0 };
            }
        }
        jac
    }

    /// The nearest points for the parameters `p`, starting from those of nearby parameters. The `whole` curve is
    /// searched, or only the surroundings of `from` (of the points' own x without it).
    fn feet(&self, p: &[f64], from: Option<&[Foot]>, whole: bool) -> Vec<Foot> {
        // The curve at the samples, computed when first needed.
        let curve = vec![Cell::new(None); if whole { self.samples.len() } else { 0 }];
        self.func.with_curve(p, |model| {
            (0..self.xs.len()).map(|i| self.foot(model, i, &curve, from.map(|f| f[i]), whole)).collect()
        })
    }

    fn foot(
        &self,
        model: &dyn Fn(f64) -> f64,
        i: usize,
        curve: &[Cell<Option<f64>>],
        from: Option<Foot>,
        whole: bool,
    ) -> Foot {
        let (x, y, sx, sy) = (self.xs[i], self.ys[i], self.sx[i], self.sy[i]);
        let step = self.step[i];
        let point = Point { f: model, x, y, sx, sy };
        if sx == 0.0 {
            return Foot { d: 0.0, weight: 1.0 / sy, e: -point.offset(model(x)), at: x, slope: 0.0, step };
        }
        let near = from.filter(|f| point.square(f.d).is_finite());
        if !whole && from.is_some() {
            // Without a value there the step was too long.
            return near.map_or(Foot { d: 0.0, weight: 0.0, e: f64::INFINITY, at: x, slope: 0.0, step }, |f| {
                point.finish(point.settle(point.look(f.d, f.step, false), false))
            });
        }
        let f0 = model(x);
        let v0 = point.offset(f0);
        if !v0.is_finite() {
            return Foot { d: 0.0, weight: 1.0 / sy, e: -v0, at: x, slope: 0.0, step };
        }
        if !whole {
            return point.finish(point.settle(point.look(0.0, step, true), true));
        }
        let mut best = match near {
            // The place known already, unless the way there leads over a hump.
            Some(f) => {
                let near = point.settle(point.look(f.d, step, true), true);
                let mut last = v0 * v0;
                let falls = [0.25, 0.5, 0.75, 1.0].iter().all(|t| {
                    let h = point.square(t * near.d);
                    std::mem::replace(&mut last, h) >= h
                });
                if falls { near } else { near.lower(point.settle(point.look(0.0, step, true), true)) }
            }
            None => point.settle(point.look(0.0, step, true), true),
        };
        let consider = |best: &mut Place, d: f64| {
            if point.square(d).is_finite() {
                *best = best.lower(point.settle(point.look(d, step, true), true));
            }
        };
        // Outwards from the point on both sides, as far as a nearer point of the curve can lie.
        let at = |k: usize| match curve[k].get() {
            Some(v) => v,
            None => {
                let v = model(self.samples[k]);
                curve[k].set(Some(v));
                v
            }
        };
        let above = self.samples.partition_point(|s| *s <= x);
        let below = self.samples.partition_point(|s| *s < x);
        let sides: [&mut dyn Iterator<Item = usize>; 2] = [&mut (above..self.samples.len()), &mut (0..below).rev()];
        for side in sides {
            // The shifts, squares and offsets of the last two samples.
            let (mut a, mut b) = ((0.0, f64::INFINITY), (0.0, v0 * v0));
            let mut vb = v0;
            for k in side {
                if b.0 != 0.0 && (b.0 / sx).powi(2) >= best.h {
                    break;
                }
                let d = self.samples[k] - x;
                let v = point.offset(at(k));
                let h = if v.is_finite() { v * v + (d / sx).powi(2) } else { f64::INFINITY };
                // The place found already counts for the gap it lies in.
                let new = |from: f64, to: f64| (best.d - from) * (best.d - to) > 0.0;
                if v * vb < 0.0 {
                    // The curve crosses the height of the point between the two samples.
                    if new(b.0, d) {
                        consider(&mut best, point.crossing(b.0, d, vb));
                    }
                } else if b.1 < a.1 && b.1 <= h && b.0 != 0.0 && new(a.0, d) {
                    consider(&mut best, point.lowest(a.0, b.0, d));
                }
                (a, b, vb) = (b, (d, h), v);
            }
        }
        point.finish(best)
    }
}

/// One data point, the curve and the search for the nearest place on it. Shifts `d` are in units of x; the square of the
/// distance is `((f(x + d) - y) / sy)^2 + (d / sx)^2`.
struct Point<'a> {
    f: &'a dyn Fn(f64) -> f64,
    x: f64,
    y: f64,
    sx: f64,
    sy: f64,
}

/// A place on the curve: the shift, the square of the distance, the height, the first and second derivative and the step
/// they were found with.
#[derive(Debug, Clone, Copy)]
struct Place {
    d: f64,
    h: f64,
    f: f64,
    slope: f64,
    bend: f64,
    step: f64,
}

impl Place {
    fn lower(self, other: Place) -> Place {
        if other.h < self.h { other } else { self }
    }
}

impl Point<'_> {
    fn offset(&self, f: f64) -> f64 {
        (f - self.y) / self.sy
    }

    fn square(&self, d: f64) -> f64 {
        self.offset((self.f)(self.x + d)).powi(2) + (d / self.sx).powi(2)
    }

    /// The curve and its derivatives at `x + d`, by central differences over `step`. With `check` the step is made
    /// shorter until the slope no longer depends on it (as far as the slope matters: `sy / sx` is the size that does).
    fn look(&self, d: f64, step: f64, check: bool) -> Place {
        let at = self.x + d;
        let f0 = (self.f)(at);
        let difference = |h: f64| -> (f64, f64) {
            let (hi, lo) = (at + h, at - h);
            let (up, down) = ((self.f)(hi), (self.f)(lo));
            let (a, b) = (hi - at, at - lo);
            match (up.is_finite(), down.is_finite()) {
                (true, false) => ((up - f0) / a, 0.0),
                (false, true) => ((f0 - down) / b, 0.0),
                _ => {
                    let bend = ((up - f0) / a - (f0 - down) / b) / (0.5 * (a + b));
                    // A bend within the rounding of the values is none.
                    let rounding = 8.0 * f64::EPSILON * f0.abs().max(up.abs()) / (a * b);
                    ((up - down) / (a + b), if bend.abs() > rounding { bend } else { 0.0 })
                }
            }
        };
        let shortest = 4.0 * f64::EPSILON * at.abs();
        let mut h = step.max(shortest);
        let mut best = ((f64::NAN, 0.0), h);
        if check {
            let (mut least, mut worse) = (f64::INFINITY, 0);
            for _ in 0..24 {
                let (long, short) = (difference(h), difference(0.5 * h));
                // Richardson's combination; what it changes measures the error of the longer step.
                let s = short.0 + (short.0 - long.0) / 3.0;
                let error = (short.0 - long.0).abs() + 4.0 * f64::EPSILON * f0.abs() / h;
                if s.is_finite() && error < least {
                    best = ((s, short.1), 0.5 * h);
                    least = error;
                    worse = 0;
                } else {
                    worse += 1;
                }
                if error <= 1e-6 * (s.abs() + self.sy / self.sx) || worse > 2 || h <= shortest {
                    break;
                }
                h = (h / SHORTER).max(shortest);
            }
        } else {
            best.0 = difference(h);
        }
        let ((slope, bend), step) = best;
        let (slope, bend) = if slope.is_finite() { (slope, bend) } else { (0.0, 0.0) };
        Place { d, h: self.offset(f0).powi(2) + (d / self.sx).powi(2), f: f0, slope, bend, step }
    }

    /// Newton steps from a place to the nearest one nearby. The square never rises.
    fn settle(&self, mut at: Place, check: bool) -> Place {
        for _ in 0..100 {
            // In units of the errors: height v, slope t and bend of the curve, shift u.
            let (v, u, t) = (self.offset(at.f), at.d / self.sx, at.slope * self.sx / self.sy);
            let g = v * t + u;
            let flat = t * t + 1.0;
            let bend = flat + v * (at.bend * self.sx / self.sy * self.sx);
            let curvature = if bend > 1e-6 * flat { bend } else { flat };
            let rounding = 8.0 * f64::EPSILON * ((at.f / self.sy * t).abs() + (self.x / self.sx).abs());
            if !g.is_finite() || !curvature.is_finite() || g * g <= 1e-20 * curvature * at.h || g.abs() <= rounding {
                break;
            }
            let sure = g * g <= 1e-9 * curvature * at.h;
            let mut step = -g / curvature * self.sx;
            let mut next = None;
            for _ in 0..40 {
                let d = at.d + step;
                if self.x + d == self.x + at.d {
                    break;
                }
                let h = self.square(d);
                if h < at.h || (sure && h <= at.h * (1.0 + 1e-8)) {
                    next = Some(d);
                    break;
                }
                step *= 0.25;
            }
            let Some(d) = next else { break };
            // The check starts with twice the step it returns.
            at = self.look(d, if check { 2.0 * at.step } else { at.step }, check);
        }
        at
    }

    /// Where the curve crosses the height of the point between the shifts `a` (offset `va`) and `b`, closely enough to
    /// go on from.
    fn crossing(&self, mut a: f64, mut b: f64, va: f64) -> f64 {
        for _ in 0..200 {
            let m = 0.5 * (a + b);
            if self.x + m == self.x + a || self.x + m == self.x + b {
                break;
            }
            let v = self.offset((self.f)(self.x + m));
            if v.abs() <= 0.1 * (m / self.sx).abs() {
                return m;
            }
            if v * va > 0.0 { a = m } else { b = m }
        }
        if self.square(a) < self.square(b) { a } else { b }
    }

    /// Roughly the lowest square between the shifts `a` and `c` around the lower one `b` (golden section).
    fn lowest(&self, a: f64, b: f64, c: f64) -> f64 {
        const G: f64 = 0.381_966;
        let (mut a, mut b, mut c, mut hb) = (a, b, c, self.square(b));
        for _ in 0..14 {
            let right = (c - b).abs() > (b - a).abs();
            let m = if right { b + G * (c - b) } else { b - G * (b - a) };
            let hm = self.square(m);
            match (hm < hb, right) {
                (true, true) => (a, b, hb) = (b, m, hm),
                (true, false) => (c, b, hb) = (b, m, hm),
                (false, true) => c = m,
                (false, false) => a = m,
            }
        }
        b
    }

    fn finish(&self, place: Place) -> Foot {
        let Place { h, slope: s, step, .. } = place;
        let at = self.x + place.d;
        let d = at - self.x;
        let r = self.y - place.f;
        let weight = 1.0 / self.sy.hypot(s * self.sx);
        let tangent = (r + s * d) * weight;
        // The distance to the tangent is exact to the second order, also where the numbers of a large x are too coarse for
        // the shift. It does not hold at a jump of the curve.
        let away = (s * self.sx * weight * tangent * self.sx - d).abs();
        let holds = h - tangent * tangent <= 1e-6 * h || away <= 4.0 * f64::EPSILON * at.abs();
        let e = if holds { tangent } else { h.sqrt().copysign(r) };
        Foot { d, weight, e, at, slope: s, step }
    }
}

fn sum(feet: &[Foot]) -> f64 {
    feet.iter().map(|f| f.e * f.e).sum()
}

/// A step in x for the slope of the curve near every point: a small part of the distance to the points around it (more of
/// them for many points, whose neighbours may lie together by chance), and not far below the x error.
fn steps(x: &[f64], sx: &[f64]) -> Vec<f64> {
    let mut sorted = x.to_vec();
    sorted.sort_by(f64::total_cmp);
    let reach = 1 + x.len() / 50;
    x.iter()
        .zip(sx)
        .map(|(x, sx)| {
            let low = sorted.partition_point(|s| s < x);
            let high = sorted.partition_point(|s| s <= x);
            let left = low.checked_sub(reach).map_or(f64::INFINITY, |k| x - sorted[k]);
            let right = sorted.get(high + reach - 1).map_or(f64::INFINITY, |s| s - x);
            let near = left.min(right);
            let near = if near.is_finite() { near } else { x.abs() };
            let step = (0.01 * near).max(0.01 * sx);
            if step > 0.0 { step } else { 1e-3 }
        })
        .collect()
}

/// The places of `x` themselves, points between them (more for few points) and points beyond both ends that lie wider
/// and wider apart.
fn samples(x: &[f64], sx: &[f64]) -> Vec<f64> {
    let mut x = x.to_vec();
    x.sort_by(f64::total_cmp);
    x.dedup();
    let largest = sx.iter().fold(0.0_f64, |a, b| a.max(*b));
    let (first, last) = (x[0], x[x.len() - 1]);
    let parts = (SAMPLES / x.len()).max(2);
    let mut out = Vec::with_capacity(x.len() * parts + 200);
    let reach = 1000.0 * (last - first).max(largest);
    for (from, gap, sign) in [
        (first, x.get(1).map_or(largest, |b| b - first), -1.0),
        (last, if x.len() > 1 { last - x[x.len() - 2] } else { largest }, 1.0),
    ] {
        let mut d = gap / parts as f64;
        let least = d;
        while d < reach {
            out.push(from + sign * d);
            d += (0.1 * d).max(least);
        }
    }
    for w in x.windows(2) {
        out.extend((0..parts).map(|k| w[0] + (w[1] - w[0]) * k as f64 / parts as f64));
    }
    out.push(last);
    out.sort_by(f64::total_cmp);
    out.dedup();
    out
}

/// The lengths of the columns of `jac` (1 for an empty one) and the singular values and vectors of the matrix with
/// columns of length 1, so that no unit and no size of a parameter matters. `None` when a value is missing.
fn decompose(jac: &DMatrix<f64>) -> Option<(Vec<f64>, nalgebra::SVD<f64, nalgebra::Dyn, nalgebra::Dyn>, DMatrix<f64>)> {
    if jac.ncols() == 0 || jac.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let mut unit = jac.clone();
    let lengths: Vec<f64> = unit
        .column_iter_mut()
        .map(|mut c| {
            // Scaled first: the squares of tiny or huge derivatives may leave the range of the numbers.
            let top = c.amax();
            if top == 0.0 {
                return 1.0;
            }
            c /= top;
            let n = c.norm();
            c /= n;
            top * n
        })
        .collect();
    let qr = unit.qr();
    let svd = qr.r().svd(true, true);
    Some((lengths, svd, qr.q()))
}

/// The linear problem `M z = g` of one iteration, solved for any damping. `M` is `J'J` with rows and columns of length 1,
/// taken apart into its eigenvalues and vectors.
struct System {
    lengths: Vec<f64>,
    values: Vec<f64>,
    v: DMatrix<f64>,
    /// `V'g`; 0 in a direction in which nothing changes.
    part: Vec<f64>,
    /// `g' M^-1 g`.
    gain: f64,
}

impl System {
    fn new(jac: &DMatrix<f64>, moving: &[usize], e: &DVector<f64>) -> Option<System> {
        let (lengths, svd, q) = decompose(&jac.select_columns(moving))?;
        let part = svd.u.as_ref()?.tr_mul(&q.tr_mul(e));
        let top = svd.singular_values.max();
        let part: Vec<f64> =
            part.iter().zip(svd.singular_values.iter()).map(|(c, s)| if *s > 1e-13 * top { *c } else { 0.0 }).collect();
        let gain = part.iter().map(|c| c * c).sum();
        Some(System {
            lengths,
            v: svd.v_t?.transpose(),
            values: svd.singular_values.iter().map(|s| s * s).collect(),
            part: part.iter().zip(svd.singular_values.iter()).map(|(c, s)| c * s).collect(),
            gain,
        })
    }

    /// The same for any symmetric matrix; `None` unless it is positive definite.
    fn from_normal(h: &DMatrix<f64>, g: &DVector<f64>) -> Option<System> {
        let m = g.len();
        let lengths: Vec<f64> = (0..m).map(|k| h[(k, k)].sqrt()).collect();
        if lengths.iter().any(|l| !(l.is_finite() && *l > 0.0)) {
            return None;
        }
        let eigen = DMatrix::from_fn(m, m, |a, b| h[(a, b)] / lengths[a] / lengths[b]).symmetric_eigen();
        if eigen.eigenvalues.min() <= 1e-9 * eigen.eigenvalues.max() {
            return None;
        }
        let part = eigen.eigenvectors.tr_mul(&DVector::from_fn(m, |k, _| g[k] / lengths[k]));
        let gain = part.iter().zip(eigen.eigenvalues.iter()).map(|(c, l)| c * c / l).sum();
        Some(System {
            lengths,
            values: eigen.eigenvalues.iter().copied().collect(),
            v: eigen.eigenvectors,
            part: part.iter().copied().collect(),
            gain,
        })
    }

    fn step(&self, lambda: f64) -> Vec<f64> {
        let z = DVector::from_iterator(
            self.part.len(),
            self.part.iter().zip(&self.values).map(|(c, l)| if *c == 0.0 { 0.0 } else { c / (l + lambda) }),
        );
        (&self.v * z).iter().zip(&self.lengths).map(|(z, l)| z / l).collect()
    }
}

/// `(J'J)^-1`, or `None` when the columns depend on each other to rounding.
fn inverse_of_normal(jac: &DMatrix<f64>) -> Option<DMatrix<f64>> {
    let (lengths, svd, _) = decompose(jac)?;
    let top = svd.singular_values.max();
    if svd.singular_values.iter().any(|s| *s <= 1e-14 * top) {
        return None;
    }
    let mut v = svd.v_t?.transpose();
    for (mut c, s) in v.column_iter_mut().zip(svd.singular_values.iter()) {
        c /= *s;
    }
    for (mut r, l) in v.row_iter_mut().zip(&lengths) {
        r /= *l;
    }
    Some(&v * v.transpose())
}

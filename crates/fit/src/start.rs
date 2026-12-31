//! Starting values that do not depend on the unit or the offset of the data.
//!
//! For a library function without a hand-written guess (and for a few guesses that only work for data near zero) shapes
//! of the size of the data are tried: places and widths are parts of the X range or of the peak found in the data,
//! rates one over a width, exponents plain numbers. Every parameter in which the function is linear is solved by least
//! squares for each trial, so no unit of Y enters. Moving the data or changing their unit changes every trial in the same
//! way. A parameter that is held, or whose starting value was typed, is known: it has that value in every trial, and the
//! others are solved with it. The best few different trials are fitted, and `choose.rs` takes the one that ends best. See
//! `docs/spec/fitting.md`, section 5.

use crate::choose::Starts;
use crate::library::{PeakGuess, min_max, peak_guess_way, sine_guess, square_wave};
use crate::nlsf::{FitFunction, FitOptions, Fitter};

/// Points used to compare fits; more are thinned out.
pub(crate) const POINTS: usize = 200;

/// Points on which the chosen start is compared once more with the usual one, where more than noise is left.
pub(crate) const WIDE: usize = 1000;

/// Points used to sort the trials.
const FEW: usize = 80;

/// Trials that are fitted for a while.
const KEPT: usize = 8;

/// How the trial values of one parameter are found.
#[derive(Clone, Copy)]
enum Try {
    /// The function is linear in it (with the other `Linear` ones): solved for every trial.
    Linear,
    /// Places on the axis, as parts of the X range from its start (negative: before the data).
    At(&'static [f64]),
    /// The same places with the sign changed, for a function of `x + c`.
    MinusAt(&'static [f64]),
    /// Parts of the length of the X range, and one over them.
    Width(&'static [f64]),
    Rate(&'static [f64]),
    /// Parts of the largest |X|, and one over them, for functions that begin at X = 0.
    Size(&'static [f64]),
    PerSize(&'static [f64]),
    /// Places between the smallest positive and the largest X on a logarithmic axis, one over them, and their logarithm.
    Between(&'static [f64]),
    PerBetween(&'static [f64]),
    LnBetween(&'static [f64]),
    /// `r` of `r^x` from the exponent over the X range.
    Base(&'static [f64]),
    /// Places around the peak and widths, in units of its full width at half height.
    Peak(&'static [f64]),
    PeakWidth(&'static [f64]),
    /// Plain numbers.
    Number(&'static [f64]),
    /// The value of an earlier parameter.
    Same(usize),
}

/// The data as the trials see them.
#[derive(Clone)]
pub(crate) struct Data {
    /// Sorted by x; all points.
    x: Vec<f64>,
    y: Vec<f64>,
    /// The square roots of the weights.
    sw: Vec<f64>,
    /// Where each point stands in the data that were given.
    order: Vec<usize>,
    /// The values of the parameters that are held or were typed.
    known: Vec<Option<f64>>,
    lo: f64,
    span: f64,
    /// Zero and unit of the powers of x in a closed solution: those of the data, or 0 and 1 where one of its
    /// coefficients is known.
    zero: f64,
    unit: f64,
    /// Largest |x|.
    big: f64,
    /// Smallest positive x (1 without one).
    small: f64,
    peak: PeakGuess,
}

impl Data {
    pub(crate) fn new(func: &FitFunction, x: &[f64], y: &[f64], sw: &[f64]) -> Option<Data> {
        if x.is_empty() {
            return None;
        }
        let mut order: Vec<usize> = (0..x.len()).collect();
        order.sort_by(|&a, &b| x[a].total_cmp(&x[b]));
        let sorted = |v: &[f64]| order.iter().map(|&i| v[i]).collect::<Vec<f64>>();
        let (x, y, sw) = (sorted(x), sorted(y), sorted(sw));
        let (lo, hi) = (x[0], x[x.len() - 1]);
        let span = hi - lo;
        if !(span > 0.0 && span.is_finite()) {
            return None;
        }
        let known: Vec<Option<f64>> = func.params.iter().map(|p| Some(p.initial).filter(|v| v.is_finite())).collect();
        let (zero, unit) = if known.iter().any(Option::is_some) { (0.0, 1.0) } else { (lo, span) };
        let small = x.iter().copied().find(|v| *v > 0.0).unwrap_or(1.0);
        let peak = peak_guess_way(&x, &y, None);
        Some(Data { big: lo.abs().max(hi.abs()), x, y, sw, order, known, lo, span, zero, unit, small, peak })
    }

    /// The data without the points that hardly count (a hundredth of the middle weight), or `None` if there are none. One
    /// far outlier with an honest large error would else decide the peak and the closed solutions, which know no weights.
    pub(crate) fn without_light_points(&self) -> Option<Data> {
        let mut middle = self.sw.clone();
        middle.sort_by(f64::total_cmp);
        let least = 0.1 * middle[middle.len() / 2];
        let keep: Vec<usize> = (0..self.sw.len()).filter(|&i| self.sw[i] >= least).collect();
        if keep.len() == self.sw.len() || keep.len() < 3 {
            return None;
        }
        let take = |v: &[f64]| keep.iter().map(|&i| v[i]).collect::<Vec<f64>>();
        let (x, y, sw) = (take(&self.x), take(&self.y), take(&self.sw));
        let order = keep.iter().map(|&i| self.order[i]).collect();
        let peak = peak_guess_way(&x, &y, None);
        Some(Data { x, y, sw, order, peak, ..self.clone() })
    }

    /// The trial values `t` of parameter `j`, or the one that is known.
    fn or_known(&self, j: usize, t: &[f64]) -> Vec<f64> {
        self.known[j].map_or_else(|| t.to_vec(), |v| vec![v])
    }

    /// All points in the order of X.
    pub(crate) fn all(&self) -> (&[f64], &[f64]) {
        (&self.x, &self.y)
    }

    fn at(&self, t: f64) -> f64 {
        self.lo + t * self.span
    }

    fn between(&self, t: f64) -> f64 {
        self.small * (self.big / self.small).powf(t)
    }

    /// The value of the trial number `t` for this kind of parameter.
    fn value(&self, kind: Try, t: f64) -> f64 {
        match kind {
            Try::Linear | Try::Same(_) => f64::NAN,
            Try::At(_) => self.at(t),
            Try::MinusAt(_) => -self.at(t),
            Try::Width(_) => t * self.span,
            Try::Rate(_) => t / self.span,
            Try::Size(_) => t * self.big,
            Try::PerSize(_) => t / self.big,
            Try::Between(_) => self.between(t),
            Try::PerBetween(_) => 1.0 / self.between(t),
            Try::LnBetween(_) => self.between(t).ln(),
            Try::Base(_) => (t / self.span).exp(),
            Try::Peak(_) => self.peak.xc + t * self.peak.fwhm,
            Try::PeakWidth(_) => t * self.peak.fwhm,
            Try::Number(_) => t,
        }
    }

    /// The points on which trials are compared: all, or evenly thinned with extra points around the peak.
    pub(crate) fn points(&self) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        self.at_most(POINTS)
    }

    fn at_most(&self, most: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        if self.x.len() <= most {
            return (self.x.clone(), self.y.clone(), self.sw.clone());
        }
        let idx = self.thinned(most);
        let take = |v: &[f64]| idx.iter().map(|&i| v[i]).collect::<Vec<f64>>();
        (take(&self.x), take(&self.y), take(&self.sw))
    }

    /// At most `most` points, evenly thinned.
    pub(crate) fn even_points(&self, most: usize) -> (Vec<f64>, Vec<f64>, Vec<f64>) {
        let idx = evenly(self.x.len(), most);
        let take = |v: &[f64]| idx.iter().map(|&i| v[i]).collect::<Vec<f64>>();
        (take(&self.x), take(&self.y), take(&self.sw))
    }

    /// Where the points of [`Data::points`] stand in the data that were given.
    pub(crate) fn places(&self) -> Vec<usize> {
        if self.x.len() <= POINTS {
            return self.order.clone();
        }
        self.thinned(POINTS).iter().map(|&i| self.order[i]).collect()
    }

    fn thinned(&self, most: usize) -> Vec<usize> {
        let n = self.x.len();
        let near = |t: f64| self.x.partition_point(|v| *v < self.peak.xc + t * self.peak.fwhm).min(n - 1);
        let (a, b) = (near(-2.0), near(2.0));
        let half = most / 2;
        let mut idx: Vec<usize> = (0..half)
            .map(|i| i * (n - 1) / (half - 1))
            .chain((0..half).map(|i| a + i * (b - a) / (half - 1)))
            .collect();
        idx.sort_unstable();
        idx.dedup();
        idx
    }
}

/// At most `most` of `0..n`, evenly spread, with the first and the last.
pub(crate) fn evenly(n: usize, most: usize) -> Vec<usize> {
    if n <= most { (0..n).collect() } else { (0..most).map(|i| i * (n - 1) / (most - 1)).collect() }
}

/// Parts of the length of a column that is left beside the earlier ones for it to count as independent.
const RANK: f64 = 1e-11;

/// Least squares `sum_k c_k columns[k] = b` by Gram-Schmidt, twice over for accuracy. A column that depends on the
/// earlier ones (less than the part `rank` of it is left) gets 0.
pub(crate) fn solve(columns: &[Vec<f64>], b: &[f64], rank: f64) -> Vec<f64> {
    let dot = |u: &[f64], v: &[f64]| u.iter().zip(v).map(|(a, b)| a * b).sum::<f64>();
    let k = columns.len();
    let mut scale = vec![0.0; k];
    let mut q: Vec<Vec<f64>> = Vec::with_capacity(k);
    let mut r = vec![vec![0.0; k]; k];
    let mut z = vec![0.0; k];
    for (j, c) in columns.iter().enumerate() {
        // By the largest value first: squares of very large or small values leave the range of the numbers.
        let big = c.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        if !(big > 0.0 && big.is_finite()) {
            q.push(vec![0.0; b.len()]);
            continue;
        }
        let mut v: Vec<f64> = c.iter().map(|v| v / big).collect();
        let norm0 = dot(&v, &v).sqrt();
        for _ in 0..2 {
            for i in 0..j {
                let s = dot(&q[i], &v);
                r[i][j] += s;
                v.iter_mut().zip(&q[i]).for_each(|(v, q)| *v -= s * q);
            }
        }
        let norm = dot(&v, &v).sqrt();
        if norm <= rank * norm0 {
            q.push(vec![0.0; b.len()]);
            continue;
        }
        v.iter_mut().for_each(|v| *v /= norm);
        r[j][j] = norm;
        scale[j] = big;
        z[j] = dot(&v, b);
        q.push(v);
    }
    let mut c = vec![0.0; k];
    for j in (0..k).rev() {
        if scale[j] > 0.0 {
            let s: f64 = (j + 1..k).map(|i| r[j][i] * c[i]).sum();
            c[j] = (z[j] - s) / r[j][j];
        }
    }
    for (c, s) in c.iter_mut().zip(&scale) {
        *c = if *s > 0.0 { *c / s } else { 0.0 };
    }
    c
}

/// [`solve`] in which some coefficients are known.
fn solve_known(columns: &[Vec<f64>], b: &[f64], known: &[Option<f64>]) -> Vec<f64> {
    let mut rest = b.to_vec();
    for (c, v) in columns.iter().zip(known) {
        if let Some(v) = v {
            rest.iter_mut().zip(c).for_each(|(r, c)| *r -= v * c);
        }
    }
    let open: Vec<Vec<f64>> = columns.iter().zip(known).filter(|k| k.1.is_none()).map(|k| k.0.clone()).collect();
    let mut found = solve(&open, &rest, RANK).into_iter();
    known.iter().map(|k| k.or_else(|| found.next()).unwrap_or(0.0)).collect()
}

/// The values of a function at fixed points for given parameters ([`FitFunction::sampled`]).
type Model<'a> = &'a dyn Fn(&[f64]) -> Vec<f64>;

/// Fills in the parameters of `p` that are NaN by linear least squares, within their bounds, and gives the sum of
/// squares of the whole; `model` gives the values at the points for given parameters. `None` where the function is not
/// defined at every point.
fn complete(func: &FitFunction, model: Model, p: &mut [f64], y: &[f64], sw: &[f64]) -> Option<f64> {
    // Already times the square roots of the weights.
    let values = |p: &[f64]| -> Option<Vec<f64>> {
        model(p).iter().zip(sw).map(|(f, w)| Some(w * f).filter(|v| v.is_finite())).collect()
    };
    let y: Vec<f64> = y.iter().zip(sw).map(|(y, w)| y * w).collect();
    let mut open: Vec<usize> = (0..p.len()).filter(|&j| p[j].is_nan()).collect();
    for &j in &open {
        p[j] = 0.0;
    }
    for (v, s) in p.iter_mut().zip(&func.params).filter(|(_, s)| !s.fixed) {
        *v = v.max(s.lower.unwrap_or(f64::NEG_INFINITY)).min(s.upper.unwrap_or(f64::INFINITY));
    }
    if p.iter().any(|v| !v.is_finite()) {
        return None;
    }
    while !open.is_empty() {
        let mut zero = p.to_vec();
        open.iter().for_each(|&j| zero[j] = 0.0);
        let f0 = values(&zero)?;
        let mut columns = Vec::with_capacity(open.len());
        for &j in &open {
            let mut one = zero.clone();
            one[j] = 1.0;
            columns.push(values(&one)?.iter().zip(&f0).map(|(a, b)| a - b).collect::<Vec<f64>>());
        }
        let rest: Vec<f64> = y.iter().zip(&f0).map(|(y, f)| y - f).collect();
        let c = solve(&columns, &rest, RANK);
        // A value beyond a bound is put on it, and the others are solved again.
        let mut out = Vec::new();
        for (&j, &c) in open.iter().zip(&c) {
            let (lo, hi) = (func.params[j].lower.unwrap_or(f64::NEG_INFINITY), func.params[j].upper);
            p[j] = c.max(lo).min(hi.unwrap_or(f64::INFINITY));
            if p[j] != c {
                out.push(j);
            }
        }
        if out.is_empty() {
            // The curve is `f0 + sum c_k columns[k]`: no need to compute it again.
            let left = |i: usize| rest[i] - columns.iter().zip(&c).map(|(k, c)| c * k[i]).sum::<f64>();
            let cost = (0..rest.len()).map(|i| left(i).powi(2)).sum::<f64>();
            return cost.is_finite().then_some(cost);
        }
        open.retain(|j| !out.contains(j));
    }
    let cost = values(p)?.iter().zip(&y).map(|(f, y)| (y - f) * (y - f)).sum::<f64>();
    cost.is_finite().then_some(cost)
}

/// The best trials that differ from each other, by their sums of squares. NaN in a trial stands for a linear parameter.
fn kept(func: &FitFunction, d: &Data, trials: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let (x, y, sw) = d.at_most(FEW);
    let model = func.sampled(&x);
    // The shapes: the parameters that a trial sets.
    let mut all: Vec<(f64, Vec<f64>, Vec<f64>)> = Vec::new();
    for shape in trials {
        let mut p = shape.clone();
        if let Some(cost) = complete(func, &model, &mut p, &y, &sw) {
            all.push((cost, shape, p));
        }
    }
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let spread: Vec<f64> = (0..func.params.len())
        .map(|j| {
            let (lo, hi) = all.iter().map(|t| t.1[j]).fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
            hi - lo
        })
        .collect();
    let mut out: Vec<(Vec<f64>, Vec<f64>)> = Vec::new();
    for (_, shape, p) in all {
        let differs = |other: &[f64]| shape.iter().zip(other).zip(&spread).any(|((a, b), s)| (a - b).abs() > 0.2 * s);
        if out.iter().all(|(o, _)| differs(o)) {
            out.push((shape, p));
            if out.len() == KEPT {
                break;
            }
        }
    }
    out.into_iter().map(|o| o.1).collect()
}

/// Varies the lengths `which` one by one by factors that shrink, with all other parameters solved each time. Three
/// exponentials lie in a long flat valley, along which the fit itself, changing all parameters at once, only crawls.
fn refined(func: &FitFunction, d: &Data, start: Vec<f64>, which: &[usize]) -> Vec<f64> {
    let (x, y, sw) = d.points();
    let model = func.sampled(&x);
    let cost_of = |p: &[f64]| {
        let keep = |j: usize| which.contains(&j) || d.known[j].is_some();
        let mut q: Vec<f64> = p.iter().enumerate().map(|(j, v)| if keep(j) { *v } else { NAN }).collect();
        complete(func, &model, &mut q, &y, &sw).map(|c| (c, q))
    };
    let Some(mut now) = cost_of(&start) else { return start };
    let mut factor = 1.4f64;
    for _ in 0..300 {
        let before = now.clone();
        for &j in which.iter().filter(|&&j| d.known[j].is_none()) {
            for f in [factor, 1.0 / factor] {
                let mut p = now.1.clone();
                p[j] *= f;
                now = cost_of(&p).filter(|t| t.0 < now.0).unwrap_or(now);
            }
        }
        // Along the valley: the same change of all of them again, as long as it helps.
        let change: Vec<f64> = which.iter().map(|&j| now.1[j] / before.1[j]).collect();
        while change.iter().any(|c| *c != 1.0) {
            let last = now.0;
            let mut p = now.1.clone();
            which.iter().zip(&change).for_each(|(&j, c)| p[j] *= c);
            now = cost_of(&p).filter(|t| t.0 < now.0 * (1.0 - 1e-6)).unwrap_or(now);
            if now.0 == last {
                break;
            }
        }
        if now.0 > before.0 * (1.0 - 1e-4) {
            factor = factor.sqrt();
            if factor < 1.0005 {
                break;
            }
        }
    }
    now.1
}

/// Every combination of the trial values of the parameters; those in `known` have one value only.
fn combinations(kinds: &[Try], d: &Data, known: &[Option<f64>]) -> Vec<Vec<f64>> {
    let mut all: Vec<Vec<f64>> = vec![Vec::new()];
    for (j, &kind) in kinds.iter().enumerate() {
        let known = known.get(j).copied().flatten();
        let values: Vec<f64> = match kind {
            _ if known.is_some() => known.into_iter().collect(),
            Try::Linear => vec![f64::NAN],
            Try::Same(_) => Vec::new(),
            Try::At(t) | Try::MinusAt(t) | Try::Width(t) | Try::Rate(t) | Try::Size(t) | Try::PerSize(t) => {
                t.iter().map(|&t| d.value(kind, t)).collect()
            }
            Try::Between(t) | Try::PerBetween(t) | Try::LnBetween(t) | Try::Base(t) => {
                t.iter().map(|&t| d.value(kind, t)).collect()
            }
            Try::Peak(t) | Try::PeakWidth(t) | Try::Number(t) => t.iter().map(|&t| d.value(kind, t)).collect(),
        };
        all = all
            .iter()
            .flat_map(|p| {
                let same = match kind {
                    Try::Same(k) if known.is_none() => vec![p[k]],
                    _ => values.clone(),
                };
                same.into_iter().map(move |v| p.iter().copied().chain([v]).collect())
            })
            .collect();
    }
    all
}

const NAN: f64 = f64::NAN;
/// Parts of the X range for the length over which an exponential changes, and their reciprocals.
const LENGTHS: &[f64] = &[0.03, 0.06, 0.12, 0.25, 0.5, 1.0, 2.0, 4.0];
const RATES: &[f64] = &[0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0];
const BOTH_RATES: &[f64] =
    &[0.25, 0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 32.0, -0.25, -0.5, -1.0, -2.0, -4.0, -8.0, -16.0, -32.0];
const FALLING: &[f64] = &[-0.25, -0.5, -1.0, -2.0, -4.0, -8.0, -16.0, -32.0];
/// Places before the first point, as for a pole or a zero there.
const BEFORE: &[f64] = &[-0.003, -0.01, -0.03, -0.1, -0.2, -0.4, -0.8, -1.6, -4.0, -12.0];
const INSIDE: &[f64] = &[0.05, 0.15, 0.25, 0.35, 0.45, 0.55, 0.65, 0.75, 0.85, 0.95];
const INSIDE5: &[f64] = &[0.15, 0.32, 0.5, 0.68, 0.85];
/// Places of a delay, the first at the start of the data.
const DELAYS: &[f64] = &[0.0, 0.03, 0.08, 0.15, 0.25, 0.4, 0.6, 0.8];
const PARTS: &[f64] = &[0.01, 0.03, 0.1, 0.25, 0.5, 1.0, 3.0];
const EXPONENTS: &[f64] = &[-3.0, -2.0, -1.0, -0.5, -0.2, 0.2, 0.4, 0.7, 1.3, 2.0, 3.0, 5.0];
const STEEP: &[f64] = &[5.0, 10.0, 20.0, 40.0];
const BOTH_STEEP: &[f64] = &[5.0, 10.0, 20.0, 40.0, -5.0, -10.0, -20.0, -40.0];
const BOTH_STEPS: &[f64] = &[0.02, 0.04, 0.08, 0.16, -0.02, -0.04, -0.08, -0.16];
const SIGMAS: &[f64] = &[0.25, 0.42, 0.7];

/// How the trials of a function are made.
enum Plan {
    Grid(Vec<Try>),
    Own(fn(&FitFunction, &Data) -> Vec<Vec<f64>>),
}

/// The trials of the functions that start this way. Parameters in the order of the library.
fn plan(name: &str) -> Option<Plan> {
    use Try::*;
    let grid = |k: &[Try]| Some(Plan::Grid(k.to_vec()));
    let one: Try = Number(&[1.0]);
    match name {
        // Powers.
        "Allometric2" | "Freundlich3P" => grid(&[Linear, Linear, Number(EXPONENTS)]),
        "Herschel" => grid(&[Linear, Linear, Number(&[0.2, 0.4, 0.7, 1.0, 1.5, 2.5])]),
        "Freundlich" | "TimePow" => Some(Plan::Own(|_, d| powers(d).into_iter().map(|b| vec![NAN, b]).collect())),
        "FreundlichMod1" => Some(Plan::Own(|_, d| powers(d).into_iter().map(|b| vec![NAN, 1.0 / b]).collect())),
        "FreundlichEXT" => grid(&[
            Linear,
            Number(&[-2.0, -1.0, -0.5, -0.2, 0.2, 0.5, 1.0, 2.0]),
            Number(&[-0.5, -0.2, 0.05, 0.2, 0.5, 1.0]),
        ]),
        "Belehradek" => grid(&[Linear, At(BEFORE), Number(EXPONENTS)]),
        "Power0" => grid(&[
            Linear,
            At(&[-1.6, -0.4, -0.1, -0.02, 0.25, 0.5, 0.75, 1.02, 1.1, 1.4, 2.6]),
            Linear,
            Number(EXPONENTS),
        ]),
        "Power1" => {
            grid(&[At(&[-1.6, -0.4, -0.1, -0.02, 0.25, 0.5, 0.75, 1.02, 1.1, 1.4, 2.6]), Linear, Number(EXPONENTS)])
        }
        "Power2" => grid(&[At(INSIDE), Linear, Number(&[0.3, 0.7, 1.2, 1.8, 2.7]), Number(&[0.3, 0.7, 1.2, 1.8, 2.7])]),
        "Pareto" => grid(&[Number(&[0.05, 0.1, 0.2, 0.4, 0.8, 1.6, 3.0, 6.0])]),
        "Pareto2" => {
            grid(&[Number(&[0.1, 0.2, 0.4, 0.8, 1.6, 3.0, 6.0]), Between(&[-0.3, -0.2, -0.1, 0.0, 0.1, 0.2, 0.4])])
        }
        "Pow2P1" | "Pow2P2" => grid(&[Linear, Number(EXPONENTS)]),
        "Pow2P3" => grid(&[PerBetween(&[0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.3]), Number(&[0.2, 0.5, 1.0, 2.0, 4.0])]),
        "BlNeld" => Some(Plan::Own(|_, d| {
            let mut out = Vec::new();
            for c in d.or_known(2, &[0.3, 0.7, 1.5, 3.0]) {
                for &f in &d.or_known(3, &[0.5, 1.0, 1.7, 2.5]) {
                    out.extend(power_of_y(d, c, |x| x.powf(f)).map(|(a, b)| vec![a, b, c, f]));
                }
            }
            out
        })),
        "BlNeldSmp" => Some(Plan::Own(|_, d| {
            d.or_known(2, &[0.2, 0.4, 0.7, 1.0, 1.5, 2.5, 4.0, -0.5, -1.0, -2.0])
                .into_iter()
                .filter_map(|c| {
                    let (a, b) = power_of_y(d, c, |x| (x - d.zero) / d.unit)?;
                    Some(vec![a - b * (d.zero / d.unit), b / d.unit, c])
                })
                .collect()
        })),
        "FarazdaghiHarris" => Some(Plan::Own(|_, d| {
            let c = d.or_known(2, EXPONENTS).into_iter();
            c.filter_map(|c| power_of_y(d, 1.0, |x| x.powf(c)).map(|(a, b)| vec![a, b, c])).collect()
        })),
        "LangmuirEXT2" => Some(Plan::Own(|_, d| {
            let c = d.known[2].map_or_else(|| EXPONENTS.to_vec(), |v| vec![v - 1.0]).into_iter();
            c.filter_map(|c| power_of_y(d, 1.0, |x| x.powf(c)).map(|(a, b)| vec![a, b, c + 1.0])).collect()
        })),
        "LangmuirEXT1" => Some(Plan::Own(|_, d| {
            let mut out = Vec::new();
            for e in [0.4, 0.7, 1.0, 1.5, 2.5, -0.5, -1.0] {
                for t in [0.0, 0.25, 0.5, 0.75, 1.0, 1.3] {
                    out.push(vec![NAN, d.between(t).powf(-e), 1.0 - e]);
                }
            }
            out
        })),
        "Gunary" => Some(Plan::Own(|_, d| over_y(d, &[|_| 1.0, |x| x, |x| x.sqrt()]))),
        "HyperbolaMod" => Some(Plan::Own(|_, d| over_y(d, &[|x| x, |_| 1.0]))),
        "BETMod" => Some(Plan::Own(|_, d| over_y(d, &[|x| 1.0 - x * x, |x| x - x * x]))),
        "BET" => grid(&[Linear, Number(&[0.5, 1.5, 3.0, 6.0, 12.0, 25.0, 50.0, 100.0, 300.0, 1000.0])]),

        // Exponentials.
        "Asymptotic3" | "MnMolecular" => Some(Plan::Own(|_, d| {
            exponentials(d).into_iter().map(|(c, b, k)| vec![c, d.lo + (-b / c).ln() / k, k]).collect()
        })),
        "Asymptotic6" => Some(Plan::Own(|_, d| {
            exponentials(d).into_iter().map(|(c, b, k)| vec![c, -(-b).ln() - k * d.lo, k]).collect()
        })),
        "Asymptotic4" => grid(&[Linear, Base(BOTH_RATES), Linear]),
        "Asymptotic5" => grid(&[Linear, Linear, Rate(BOTH_RATES)]),
        "Asymptotic7" | "MnMolecular1" | "YldFert1" | "Stirling" => grid(&[Linear, Linear, Rate(BOTH_RATES)]),
        "YldFert" => grid(&[Linear, Linear, Base(FALLING)]),
        "Shah" => grid(&[Linear, Linear, Linear, Base(FALLING)]),
        "BoxLucas1Mod" => grid(&[Linear, Base(BOTH_RATES)]),
        "BoxLucas2" => grid(&[PerSize(RATES), PerSize(&[0.3, 0.6, 1.2, 2.4, 4.8, 9.6, 19.0])]),
        "Chapman" => grid(&[Linear, PerSize(RATES), Number(&[0.3, 0.6, 1.0, 1.7, 3.0, 6.0, 15.0])]),
        "Exp1P1" => Some(Plan::Own(|_, d| middle(d, |x, y| x - y.ln()).into_iter().map(|a| vec![a]).collect())),
        "Exp1p2" | "Exp1p3" | "Exp1P4" => grid(&[PerSize(BOTH_RATES)]),
        "Exp1p2Md" | "Exp1P3Md" | "Exp1P4Md" => {
            Some(Plan::Own(|_, d| BOTH_RATES.iter().map(|t| vec![(-t / d.big).exp()]).collect()))
        }
        "Exp2PMod1" => grid(&[Linear, Rate(BOTH_RATES)]),
        "Exp2PMod2" => Some(Plan::Own(|_, d| {
            let c = log_line(d, &[|_| 1.0, |u| u], &d.known);
            vec![vec![c[0] - c[1] * (d.zero / d.unit), c[1] / d.unit]]
        })),
        "ExpGrowth" => Some(Plan::Own(|_, d| {
            let c = log_line(d, &[|_| 1.0, |u| u], &[None, d.known[1]]);
            let k = c[1] / d.unit;
            vec![vec![d.zero - c[0] / k, k]]
        })),
        "Exp3P2" => Some(Plan::Own(|_, d| {
            let c = log_line(d, &[|_| 1.0, |u| u, |u| u * u], &d.known);
            vec![shifted_square(d, c[0], c[1], c[2]).to_vec()]
        })),
        "Exp3P1" => Some(Plan::Own(|_, d| {
            log_poles(d, None, d.known[1], d.known[2].map(|v| -v))
                .into_iter()
                .map(|(_, b, p)| vec![NAN, b, -p])
                .collect()
        })),
        "Exp3P1Md" => Some(Plan::Own(|_, d| {
            log_poles(d, d.known[0], d.known[1], d.known[2].map(|v| -v))
                .into_iter()
                .map(|(a, b, p)| vec![a, b, -p])
                .collect()
        })),
        "VFT" => Some(Plan::Own(|_, d| {
            let ten = std::f64::consts::LN_10;
            let known = |j: usize| d.known[j].map(|v| v * ten);
            let all = log_poles(d, known(0), known(1), d.known[2]);
            all.into_iter().map(|(a, b, p)| vec![a / ten, b / ten, p]).collect()
        })),
        "ExpGro3" => Some(Plan::Own(|_, d| {
            let mut out = Vec::new();
            for (i, a) in LENGTHS.iter().enumerate() {
                for (j, b) in LENGTHS.iter().enumerate().skip(i + 1) {
                    out.extend(
                        LENGTHS[j + 1..].iter().map(|c| vec![NAN, NAN, a * d.span, NAN, b * d.span, NAN, c * d.span]),
                    );
                }
            }
            out
        })),
        "ExpGrow" => Some(Plan::Own(|_, d| {
            let pairs = LENGTHS.iter().enumerate().flat_map(|(i, a)| LENGTHS[i + 1..].iter().map(move |b| (a, b)));
            pairs.map(|(a, b)| vec![NAN, 0.0, NAN, a * d.span, NAN, b * d.span]).collect()
        })),
        "ExpLinear" => grid(&[
            Linear,
            Width(&[0.03, 0.06, 0.12, 0.25, 0.5, 1.0, -0.03, -0.06, -0.12, -0.25, -0.5, -1.0]),
            Linear,
            Linear,
        ]),
        "Reich" => Some(Plan::Own(|_, d| {
            let k = BOTH_RATES.iter().map(|t| t / d.span);
            k.flat_map(|k| [2.5, 6.0].map(|r| vec![NAN, k, NAN, r * k])).collect()
        })),
        "Lanczos3" => Some(Plan::Own(|_, d| {
            let k = BOTH_RATES.iter().map(|t| t / d.span);
            k.flat_map(|k| [2.0, 4.0].map(|r| vec![NAN, k, NAN, r * k, NAN, r * r * k])).collect()
        })),
        "ExpGrowDec" => grid(&[Linear, Peak(&[0.0]), Linear, Width(LENGTHS), Linear, Width(LENGTHS)]),
        "Langevin" => grid(&[Linear, At(INSIDE), Linear]),
        "LangevinMod" => grid(&[Linear, At(INSIDE), Linear, Width(&[0.01, 0.03, 0.08, 0.2])]),

        // Growth and binding curves.
        "BiDoseResp" => grid(&[
            Linear,
            Linear,
            At(INSIDE5),
            At(INSIDE5),
            Rate(&[3.0, 8.0, 20.0]),
            Same(4),
            Number(&[0.3, 0.5, 0.7]),
        ]),
        "Biphasic" => grid(&[Linear, Linear, Linear, At(INSIDE5), At(INSIDE5), Rate(&[3.0, 8.0, 20.0]), Same(5)]),
        "BiHill" => {
            grid(&[Linear, Between(INSIDE5), Between(INSIDE5), Number(&[1.0, 2.0, 4.0]), Number(&[1.0, 2.0, 4.0])])
        }
        "BoltzIV" => grid(&[
            At(INSIDE5),
            Width(BOTH_STEPS),
            Linear,
            At(&[-1.0, -0.4, -0.1, 0.1, 0.3, 0.5, 0.7, 0.9, 1.1, 1.4, 2.0]),
        ]),
        "DoubleBoltzmann" => grid(&[
            Linear,
            Linear,
            Number(&[0.25, 0.5, 0.75]),
            At(INSIDE5),
            At(INSIDE5),
            Width(&[0.02, 0.05, 0.12]),
            Same(5),
        ]),
        "Logistic5" => {
            grid(&[Linear, Linear, Between(INSIDE), Number(&[1.0, 2.0, 4.0, 8.0]), Number(&[0.5, 1.0, 2.0])])
        }
        "OneSiteComp" => grid(&[Linear, Linear, At(INSIDE)]),
        "TwoSiteComp" => grid(&[Linear, Linear, At(INSIDE5), At(INSIDE5), Number(&[0.25, 0.5, 0.75])]),
        "SLogistic2" => Some(Plan::Own(|_, d| {
            logistics(d).into_iter().map(|(a, xc, k)| vec![a / (1.0 + (k * xc).exp()), a, k * a / 4.0]).collect()
        })),
        "SLogistic3" => {
            Some(Plan::Own(|_, d| logistics(d).into_iter().map(|(_, xc, k)| vec![NAN, (k * xc).exp(), k]).collect()))
        }
        "SRichards2" => grid(&[Linear, At(INSIDE), Number(&[0.4, 1.3, 2.0, 3.0]), Rate(STEEP)]),
        "SRichards1" => Some(Plan::Own(|_, d| {
            // The same curves as SRichards2, with the centre moved.
            let Some(f) = crate::library::get("SRichards2") else { return Vec::new() };
            let (x, y, sw) = d.points();
            let model = f.sampled(&x);
            combinations(&[Linear, At(INSIDE), Number(&[0.4, 1.3, 2.0, 3.0]), Rate(STEEP)], d, &[])
                .into_iter()
                .filter_map(|mut p| {
                    complete(&f, &model, &mut p, &y, &sw)?;
                    let (a, xc, m, k) = (p[0], p[1], p[2], p[3]);
                    Some(vec![a, xc + ((m - 1.0).abs().ln() + (1.0 - m) * a.ln()) / k, m, k])
                })
                .collect()
        })),
        "Richards" => Some(Plan::Own(|_, d| {
            combinations(&[Linear, At(INSIDE), Rate(BOTH_STEEP), Number(&[-0.4, -1.0, -2.5])], d, &[])
                .into_iter()
                .map(|p| vec![NAN, -p[2] * p[1], p[2], p[3]])
                .collect()
        })),
        "SWeibull1" => grid(&[
            Linear,
            At(&[-1.0, -0.4, -0.15, -0.05, -0.001]),
            Number(&[0.7, 1.3, 2.0, 3.0, 5.0]),
            Rate(&[0.4, 0.8, 1.5, 3.0, 6.0, 12.0]),
        ]),
        "SWeibull2" => {
            grid(&[Linear, Linear, Number(&[0.7, 1.3, 2.0, 3.0, 5.0]), PerSize(&[0.4, 0.8, 1.5, 3.0, 6.0, 12.0, 25.0])])
        }
        "TwoSiteBind" => grid(&[Linear, Linear, Size(PARTS), Size(PARTS)]),
        "Dhyperbl" => grid(&[Linear, Size(PARTS), Linear, Size(PARTS), Linear]),
        "SubstrateInhib" => grid(&[Linear, Size(PARTS), Size(PARTS)]),
        "CompInhib" | "NoncompInhib" | "UncompInhib" => grid(&[Linear, Size(PARTS), one, one]),
        "MixedModelInhib" => grid(&[Linear, Size(PARTS), one, one, one]),
        "HyperbolaGen" => {
            grid(&[Linear, Linear, PerSize(&[0.3, 1.0, 3.0, 10.0, 30.0, 100.0]), Number(&[0.3, 0.7, 1.5, 3.0])])
        }
        "BentHyperblSmp" => grid(&[
            Linear,
            Rate(&[0.5, 1.0, 2.0, 5.0, 12.0, 30.0]),
            MinusAt(&[-0.5, -0.2, -0.05, -0.01]),
            Number(&[1.3, 2.0, 3.5]),
        ]),

        // Logarithms.
        "Log2P1" => grid(&[At(BEFORE), Linear]),
        "Log3P1" => grid(&[Linear, Linear, MinusAt(BEFORE)]),
        "Log2P2" => Some(Plan::Own(|_, d| {
            let w: Vec<f64> = d.y.iter().map(|y| (-y).exp()).collect();
            let u = d.x.iter().map(|x| (x - d.lo) / d.span);
            let c = solve(&[w.clone(), u.zip(&w).map(|(u, w)| u * w).collect()], &vec![1.0; w.len()], RANK);
            vec![vec![c[0] - c[1] * (d.lo / d.span), c[1] / d.span]]
        })),
        "Logarithm" => Some(Plan::Own(|_, d| {
            let mut a = middle(d, |x, y| x - y.exp());
            a.extend(BEFORE.iter().map(|&t| d.at(t)));
            a.into_iter().map(|a| vec![a]).collect()
        })),
        "Bradley" => Some(Plan::Own(|_, d| {
            let c = solve(&[vec![1.0; d.x.len()], d.x.iter().map(|x| (-x.ln()).ln()).collect()], &d.y, RANK);
            vec![vec![c[1], (c[0] / c[1]).exp()]]
        })),

        // Peaks.
        "Beta" => Some(Plan::Own(|_, d| {
            // Not defined outside the feet of the peak: those must lie outside the data. The feet and w2 give w1 and w3.
            const OUT: [f64; 5] = [0.003, 0.03, 0.1, 0.3, 1.0];
            let by_y = |a: &usize, b: &usize| d.y[*a].total_cmp(&d.y[*b]);
            let ends = [(0..d.y.len()).max_by(by_y), (0..d.y.len()).min_by(by_y)];
            let mut out = Vec::new();
            for xc in ends.into_iter().flatten().map(|i| d.known[1].unwrap_or(d.x[i])) {
                for left in OUT.map(|t| xc - d.at(-t)) {
                    for right in OUT.map(|t| d.known[3].map_or(d.at(1.0 + t) - xc, |w| w - left)) {
                        for b in [1.2, 1.5, 2.0, 3.0, 5.0, 9.0] {
                            out.push(vec![NAN, xc, NAN, left + right, b, 1.0 + (b - 1.0) * right / left]);
                        }
                    }
                }
            }
            out
        })),
        "BWF" => grid(&[
            Linear,
            Peak(&[-0.5, -0.2, 0.0, 0.2, 0.5]),
            Linear,
            PeakWidth(&[0.3, 0.5, 0.8]),
            Number(&[-10.0, -3.0, -1.2, 1.2, 3.0, 10.0]),
        ]),
        "CCE" => Some(Plan::Own(|_, d| {
            let (xc, f) = (d.peak.xc, d.peak.fwhm);
            let mut out = Vec::new();
            for w in [0.25f64, 0.4, 0.6] {
                for foot in [0.0, 0.5, 1.0, 2.0] {
                    for end in [1.0, 2.0, 3.5] {
                        for b in [0.2, 0.5, 1.0] {
                            let v = (w * f).powi(2);
                            out.push(vec![NAN, xc, NAN, v, 2.0 / f, xc + foot * f, b, 2.0 / f, xc + (foot + end) * f]);
                        }
                    }
                }
            }
            out
        })),
        "ConsGaussian" => Some(Plan::Own(|_, d| {
            let s = SIGMAS.iter().map(|t| t * d.peak.fwhm);
            s.map(|s| vec![NAN, d.peak.xc, NAN, 0.7 * s, 0.3 * s / d.peak.xc.abs()]).collect()
        })),
        "DoniachSunjic" => {
            grid(&[Linear, Peak(&[-0.2, 0.0, 0.2]), Linear, PeakWidth(SIGMAS), Number(&[0.02, 0.1, 0.25, 0.4])])
        }
        "ECS" | "GCAS" => grid(&[
            Linear,
            Peak(&[-0.2, 0.0, 0.2]),
            Linear,
            PeakWidth(SIGMAS),
            Number(&[-0.6, 0.1, 0.6]),
            Number(&[0.1]),
        ]),
        "Extreme" => grid(&[Linear, Peak(&[0.0]), PeakWidth(SIGMAS), Linear]),
        "GaussMod" => grid(&[
            Linear,
            Linear,
            Peak(&[-0.8, -0.5, -0.25, 0.0]),
            PeakWidth(&[0.12, 0.25, 0.4]),
            PeakWidth(&[0.07, 0.2, 0.5, 1.0]),
        ]),
        "Gaussian_LorenCross" => grid(&[Linear, Peak(&[0.0]), Linear, PeakWidth(SIGMAS), Number(&[0.2, 0.5, 0.9])]),
        "HVL" => Some(Plan::Own(|_, d| {
            let mut out = Vec::new();
            for t in [-0.9, -0.6, -0.3, 0.0, 0.3, 0.6, 0.9] {
                for s in SIGMAS {
                    for e in [-7.0, -4.0, -2.0, -1.0, -0.3, 0.3, 1.0, 2.0, 4.0, 7.0] {
                        let (xc, w) = (d.peak.xc + t * d.peak.fwhm, s * d.peak.fwhm);
                        out.push(vec![NAN, xc, NAN, w, e * w * w / xc]);
                    }
                }
            }
            out
        })),
        "InvsPoly" => grid(&[
            Linear,
            Peak(&[0.0]),
            PeakWidth(&[0.7, 1.0, 1.4]),
            Linear,
            Number(&[0.2, 0.6]),
            Number(&[0.1, 0.3]),
            Number(&[0.05, 0.2]),
        ]),
        "Laplace" => grid(&[Linear, Peak(&[0.0]), PeakWidth(&[0.3, 0.7, 1.5])]),
        "Normal" => grid(&[Peak(&[0.0]), PeakWidth(SIGMAS), Linear]),
        "SchulzFlory" => Some(Plan::Own(|_, d| {
            let s = [0.2, 0.42, 0.7, 1.0].iter().map(|t| t * d.peak.fwhm);
            s.map(|s| vec![NAN, d.peak.xc, s * s / d.peak.xc, NAN]).collect()
        })),
        "Weibull" => grid(&[
            Linear,
            Width(&[0.05, 0.1, 0.2, 0.35, 0.6, 1.0]),
            Number(&[1.2, 1.7, 2.5, 4.0]),
            At(&[-0.6, -0.2, -0.05, -0.001]),
        ]),
        "Weibull3" => Some(Plan::Own(|_, d| {
            // Not defined before the foot of the peak: that must lie before the data.
            let mut out = Vec::new();
            for b in [1.2f64, 1.6, 2.2, 3.0, 4.5, 8.0] {
                for t in [0.05, 0.2] {
                    for (reach, wide) in [(1.0, 1.001), (1.0, 1.05), (1.0, 1.2), (1.0, 1.6), (1.0, 2.5), (0.0, 1.0)] {
                        let q = ((b - 1.0) / b).powf(1.0 / b);
                        let xc = d.peak.xc + (t - 0.05) * d.peak.fwhm;
                        let w = if reach > 0.0 { wide * (xc - d.lo) / q } else { 1.5 * d.peak.fwhm };
                        out.push(vec![NAN, xc, NAN, w, b]);
                    }
                }
            }
            out
        })),
        "Pulse" => Some(Plan::Own(|_, d| {
            // Exactly 0 before the pulse: its start is where the data leave 0.
            let far = d.y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            let i = d.y.iter().position(|v| v.abs() > 0.03 * far).unwrap_or(0);
            let x0 = if i > 0 { 0.5 * (d.x[i - 1] + d.x[i]) } else { d.at(-0.01) };
            let mut out = Vec::new();
            for rise in [0.05, 0.12, 0.3, 0.7] {
                for p in [0.6, 1.0, 2.0, 4.0] {
                    for fall in [0.2, 0.5, 1.0, 2.0, 5.0] {
                        out.push(vec![NAN, x0, NAN, rise * d.peak.fwhm, p, fall * d.peak.fwhm]);
                    }
                }
            }
            out
        })),

        // Flow curves.
        "Bingham" => grid(&[Linear, Linear]),
        "Carreau" => {
            grid(&[Linear, Linear, PerBetween(INSIDE), Number(&[0.7, 1.3, 2.5]), Number(&[0.1, 0.35, 0.6, 0.85])])
        }
        "Cross" => grid(&[Linear, Linear, PerBetween(INSIDE), Number(&[0.4, 0.8, 1.3, 2.2])]),
        "MYEGA" => grid(&[Linear, Size(&[0.03, 0.1, 0.3, 1.0, 3.0]), Size(&[0.03, 0.1, 0.3, 1.0, 3.0])]),
        "Goldman" => grid(&[one, Size(&[0.1, 0.5, 2.0]), Size(&[0.1, 0.5]), Size(&[0.3, 1.0, 3.0]), Linear]),

        // Distributions.
        "ExponentialCDF" => grid(&[Linear, Linear, Size(LENGTHS)]),
        "GammaCDF" => {
            grid(&[Linear, Linear, Number(&[0.6, 1.2, 2.5, 5.0, 10.0]), Size(&[0.01, 0.03, 0.07, 0.15, 0.4])])
        }
        "Gumbel" => grid(&[At(INSIDE), Width(BOTH_STEPS)]),
        "LognormalCDF" => grid(&[Linear, Linear, LnBetween(INSIDE), Number(&[0.1, 0.25, 0.6, 1.2])]),
        "Poisson" => grid(&[Linear, Between(&[0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0])]),
        "Rayleigh" => grid(&[Size(&[0.05, 0.1, 0.2, 0.35, 0.6, 1.0, 2.0])]),
        "WeibullCDF" => grid(&[Linear, Linear, Size(INSIDE), Number(&[0.7, 1.3, 2.5, 5.0])]),

        // Waves and broken lines.
        "SineDamp" => Some(Plan::Own(|_, d| {
            let w = sine_guess(&d.x, &d.y)[2];
            let mut out = Vec::new();
            for phase in 0..8 {
                for t in [0.15, 0.4, 1.0, 3.0] {
                    let xc = origin(d.lo, d.span) + 0.25 * f64::from(phase) * w;
                    out.push(vec![NAN, xc, w, t * d.span, NAN]);
                }
            }
            out
        })),
        "SineSqr" => Some(Plan::Own(|_, d| {
            // The square repeats after w, a sine after 2 w.
            let w = 2.0 * sine_guess(&d.x, &d.y)[2];
            let x0 = origin(d.lo, d.span);
            (0..8).map(|k| vec![NAN, x0 + 0.125 * f64::from(k) * w, w, NAN]).collect()
        })),
        "SawtoothWave" => Some(Plan::Own(saw_teeth)),
        "Step" => Some(Plan::Own(|_, d| vec![vec![NAN, NAN, step_place(d)]])),
        "PWL2" => grid(&[Linear, Linear, At(INSIDE), Linear]),
        "PWL3" => grid(&[Linear, Linear, At(INSIDE), Linear, At(INSIDE), Linear]),

        // Ratios of polynomials.
        "Rational0" => Some(Plan::Own(|_, d| {
            poles(d, true).into_iter().map(|(c, b, a)| vec![1.0 / a, (b + c * a) / a, c / a]).collect()
        })),
        "Rational1" => Some(Plan::Own(|_, d| {
            poles(d, true)
                .into_iter()
                .map(|(c, b, a)| (c, b + c * a, a))
                .map(|(c, n, a)| vec![a / n, 1.0 / n, c / n])
                .collect()
        })),
        "Rational2" => {
            Some(Plan::Own(|_, d| poles(d, true).into_iter().map(|(c, b, a)| vec![a, b + c * a, c]).collect()))
        }
        "Rational3" => Some(Plan::Own(|_, d| {
            poles(d, true).into_iter().map(|(c, b, a)| vec![a / c, (b + c * a) / c, 1.0 / c]).collect()
        })),
        "Rational4" => Some(Plan::Own(|_, d| poles(d, true).into_iter().map(|(c, b, a)| vec![a, b, c]).collect())),
        "Reciprocal" => {
            Some(Plan::Own(|_, d| poles(d, false).into_iter().map(|(_, b, a)| vec![a / b, 1.0 / b]).collect()))
        }
        "ReciprocalMod" => {
            Some(Plan::Own(|_, d| poles(d, false).into_iter().map(|(_, b, a)| vec![b / a, 1.0 / a]).collect()))
        }
        // Functions whose own guess already searches the data, but does not know which values are held.
        "ExpAssoc2" => Some(Plan::Own(two_phases)),
        "ExpAssocDelay1" => grid(&[At(INSIDE), Linear, Linear, Width(LENGTHS)]),
        "ExpAssocDelay2" => Some(Plan::Own(|_, d| {
            const WIDTHS: Try = Width(&[0.03, 0.06, 0.12, 0.25, 0.5, 1.0]);
            let kinds = [At(DELAYS), At(DELAYS), Linear, Linear, Linear, WIDTHS, WIDTHS];
            // The second step begins after the first one: the function is another one else.
            combinations(&kinds, d, &d.known).into_iter().filter(|p| p[0] <= p[1]).collect()
        })),
        "Isoenzyme" => grid(&[Linear, Linear, Size(PARTS), Size(PARTS)]),
        "BiphasicConcentration" => grid(&[
            Linear,
            Linear,
            Between(INSIDE5),
            Between(INSIDE5),
            Number(&[0.6, 1.5, 4.0]),
            Number(&[0.6, 1.5, 4.0]),
            Number(&[0.3, 0.5, 0.7]),
        ]),
        "LinearQuadSurv" => Some(Plan::Own(|_, d| {
            let known = [d.known[0].map(f64::ln), d.known[1].map(|v| -v), d.known[2].map(|v| -v)];
            let c = log_line(d, &[|_| 1.0, |u| u, |u| u * u], &known);
            let [c, a, b] = shifted_square(d, c[0], c[1], c[2]);
            vec![vec![c.exp(), -a, -b]]
        })),
        "LinearQuadDeath" => Some(Plan::Own(|_, d| {
            // Without the points near the level, whose logarithm is mostly noise.
            let top = d.y.iter().fold(0.0f64, |m, v| if v.abs() > m.abs() { *v } else { m });
            let level = d.or_known(0, &[1.0 * top, 1.02 * top, 1.1 * top, 1.4 * top, 2.5 * top]);
            let one = |y0: f64| {
                let alive = d.y.iter().map(|y| 1.0 - y / y0).map(|v| if v > 0.05 { v } else { 0.0 }).collect();
                let known = [Some(0.0), d.known[1].map(|v| -v), d.known[2].map(|v| -v)];
                // The logarithm is 0 at X = 0, so the powers of x are those of the data as they are.
                let d = Data { y: alive, zero: 0.0, unit: 1.0, ..d.clone() };
                let c = log_line(&d, &[|_| 1.0, |u| u, |u| u * u], &known);
                vec![y0, -c[1], -c[2]]
            };
            level.into_iter().map(one).collect()
        })),
        "Sinc" => Some(Plan::Own(|_, d| {
            // An eighth of a wave more at the largest X each time: a coarser grid passes the narrow minimum.
            (1..=100).map(|k| vec![NAN, d.big / (0.125 * f64::from(k))]).collect()
        })),
        "Reciprocal0" => grid(&[PerBetween(&[-0.5, 0.0, 0.2, 0.4, 0.6, 0.8, 1.0, 1.4, 2.0])]),
        "Reciprocal1" => Some(Plan::Own(|_, d| {
            let mut a = middle(d, |x, y| 1.0 / y - x);
            a.extend(BEFORE.iter().map(|&t| -d.at(t)));
            a.into_iter().map(|a| vec![a]).collect()
        })),
        "Holliday" => Some(Plan::Own(|_, d| holliday(d, &d.known).into_iter().map(|c| c.to_vec()).collect())),
        "Holliday1" => Some(Plan::Own(|_, d| {
            holliday(d, &[None; 3]).into_iter().map(|[a, b, c]| vec![1.0 / a, b / a, c / a]).collect()
        })),
        "Nelder" => Some(Plan::Own(|_, d| {
            let mut out = Vec::new();
            for &t in BEFORE {
                let z = |x: f64| (x - d.at(t)) / d.span;
                let row = |j: i32| d.x.iter().zip(&d.y).map(|(&x, y)| y * y * z(x).powi(j - 1)).collect::<Vec<f64>>();
                let c = solve(&[row(0), row(1), row(2)], &d.y, RANK);
                // z / (c0 + c1 z + c2 z^2) with z in units of the range.
                out.push(vec![-d.at(t), c[0] * d.span, c[1], c[2] / d.span]);
            }
            out
        })),
        "Rational5" => Some(Plan::Own(|_, d| {
            let u: Vec<f64> = d.x.iter().map(|x| (x - d.zero) / d.unit).collect();
            let mut den = vec![1.0; u.len()];
            let mut out = Vec::new();
            for _ in 0..6 {
                let col = |f: &dyn Fn(f64, f64) -> f64| -> Vec<f64> {
                    u.iter().zip(&d.y).zip(&den).map(|((&u, &y), w)| f(u, y) / w).collect()
                };
                let columns = [col(&|_, _| 1.0), col(&|u, _| u), col(&|u, y| -u * y), col(&|u, y| -u * u * y)];
                let c = solve(&columns, &col(&|_, y| y), RANK);
                den = u.iter().map(|u| 1.0 + c[2] * u + c[3] * u * u).collect();
                let [p, q, r] = shifted_square(d, 1.0, c[2], c[3]);
                let [a, b, _] = shifted_square(d, c[0], c[1], 0.0);
                out.push(vec![a / p, b / p, q / p, r / p]);
                if den.iter().any(|v| *v <= 0.0) {
                    break;
                }
            }
            out
        })),
        _ => None,
    }
}

/// 0 for data that begin within one length of their range of X = 0, else the first X: a phase or an offset that only
/// serves as the origin stays the round number near zero, and near the data when they are far away.
pub(crate) fn origin(lo: f64, span: f64) -> f64 {
    if lo.abs() <= span { 0.0 } else { lo }
}

/// Exponents to try for `a x^b`: the slope of the logarithms, then fixed ones.
fn powers(d: &Data) -> Vec<f64> {
    let (mut one, mut slope, mut b) = (Vec::new(), Vec::new(), Vec::new());
    for (&x, &y) in d.x.iter().zip(&d.y).filter(|(x, y)| **x > 0.0 && **y > 0.0) {
        one.push(y);
        slope.push(y * (x / d.big).ln());
        b.push(y * (y / d.peak.height.abs()).ln());
    }
    let mut out = if one.len() > 1 { vec![solve(&[one, slope], &b, RANK)[1]] } else { Vec::new() };
    out.extend(EXPONENTS);
    out
}

/// `(a, b)` of `y^-c = a + b g(x)` by least squares, weighted so that the errors are those of y.
fn power_of_y(d: &Data, c: f64, g: impl Fn(f64) -> f64) -> Option<(f64, f64)> {
    let top = d.y.iter().fold(0.0f64, |m, v| m.max(v.abs()));
    let (mut u, mut v, mut b) = (Vec::new(), Vec::new(), Vec::new());
    for (&x, &y) in d.x.iter().zip(&d.y) {
        let (y, g) = (y / top, g(x));
        if y != 0.0 && g.is_finite() && (y > 0.0 || c == 1.0) {
            let w = if c == 1.0 { y * y } else { y.powf(c + 1.0) };
            u.push(w);
            v.push(w * g);
            b.push(y);
        }
    }
    let unit = if c == 1.0 { 1.0 / top } else { top.powf(-c) };
    let s = solve_known(&[u, v], &b, &[0, 1].map(|j| d.known[j].map(|v| v / unit)));
    (s[0] * unit + s[1] * unit).is_finite().then_some((s[0] * unit, s[1] * unit))
}

/// The coefficients of `x / y = sum_k c_k terms[k](x)` by least squares, weighted so that the errors are those of y.
fn over_y(d: &Data, terms: &[fn(f64) -> f64]) -> Vec<Vec<f64>> {
    let points: Vec<(f64, f64)> = d.x.iter().copied().zip(d.y.iter().copied()).filter(|p| p.0 != 0.0).collect();
    let columns: Vec<Vec<f64>> =
        terms.iter().map(|t| points.iter().map(|&(x, y)| y * y * t(x) / x).collect()).collect();
    vec![solve_known(&columns, &points.iter().map(|p| p.1).collect::<Vec<f64>>(), &d.known)]
}

/// `(C, B, k)` of `y = C + B exp(-k (x - first x))` for each rate.
fn exponentials(d: &Data) -> Vec<(f64, f64, f64)> {
    BOTH_RATES
        .iter()
        .map(|t| {
            let e = d.x.iter().map(|x| (-t * (x - d.lo) / d.span).exp()).collect();
            let c = solve(&[vec![1.0; d.x.len()], e], &d.y, RANK);
            (c[0], c[1], t / d.span)
        })
        .collect()
}

/// `(a, xc, k)` of `a / (1 + exp(-k (x - xc)))` for places and rates.
fn logistics(d: &Data) -> Vec<(f64, f64, f64)> {
    let mut out = Vec::new();
    for &t in INSIDE {
        for &k in STEEP {
            let (xc, k) = (d.at(t), k / d.span);
            let e: Vec<f64> = d.x.iter().map(|x| 1.0 / (1.0 + (-k * (x - xc)).exp())).collect();
            out.push((solve(&[e], &d.y, RANK)[0], xc, k));
        }
    }
    out
}

/// The coefficients of `ln y = sum_k c_k terms[k](u)`, u = (x - zero) / unit, weighted so that the errors are
/// those of y.
fn log_line(d: &Data, terms: &[fn(f64) -> f64], known: &[Option<f64>]) -> Vec<f64> {
    let points: Vec<(f64, f64)> =
        d.x.iter().map(|x| (x - d.zero) / d.unit).zip(d.y.iter().copied()).filter(|p| p.1 > 0.0).collect();
    let top = points.iter().fold(0.0f64, |m, p| m.max(p.1));
    let columns: Vec<Vec<f64>> = terms.iter().map(|t| points.iter().map(|&(u, y)| y / top * t(u)).collect()).collect();
    solve_known(&columns, &points.iter().map(|&(_, y)| y / top * y.ln()).collect::<Vec<f64>>(), known)
}

/// `(a, b, pole)` of `ln y = a + b / (x - pole)` for poles before and behind the data.
fn log_poles(d: &Data, a: Option<f64>, b: Option<f64>, pole: Option<f64>) -> Vec<(f64, f64, f64)> {
    let known = [a, b.map(|v| v / d.span)];
    let points: Vec<(f64, f64)> = d.x.iter().copied().zip(d.y.iter().copied()).filter(|p| p.1 > 0.0).collect();
    let top = points.iter().fold(0.0f64, |m, p| m.max(p.1));
    let b: Vec<f64> = points.iter().map(|p| p.1 / top * p.1.ln()).collect();
    let places = pole.map_or_else(|| pole_places(d).collect(), |v| vec![v]);
    places
        .into_iter()
        .map(|pole| {
            let near = points.iter().map(|p| p.1 / top * d.span / (p.0 - pole)).collect();
            let c = solve_known(&[points.iter().map(|p| p.1 / top).collect(), near], &b, &known);
            (c[0], c[1] * d.span, pole)
        })
        .collect()
}

fn pole_places(d: &Data) -> impl Iterator<Item = f64> + '_ {
    BEFORE.iter().map(|&t| d.at(t)).chain(BEFORE.iter().map(|&t| d.at(1.0 - t)))
}

/// `(C, B, A)` of the hyperbola `y = C + B / (x + A)` for poles before and behind the data; `C` is 0 without `level`.
fn poles(d: &Data, level: bool) -> Vec<(f64, f64, f64)> {
    pole_places(d)
        .map(|pole| {
            let near: Vec<f64> = d.x.iter().map(|x| d.span / (x - pole)).collect();
            if level {
                let c = solve(&[vec![1.0; near.len()], near], &d.y, RANK);
                (c[0], c[1] * d.span, -pole)
            } else {
                (0.0, solve(&[near], &d.y, RANK)[0] * d.span, -pole)
            }
        })
        .collect()
}

/// `1 / y` as a parabola in x, weighted so that the errors are those of y.
fn holliday(d: &Data, known: &[Option<f64>]) -> Vec<[f64; 3]> {
    let row = |j: i32| d.x.iter().zip(&d.y).map(|(x, y)| y * y * ((x - d.zero) / d.unit).powi(j)).collect::<Vec<f64>>();
    let c = solve_known(&[row(0), row(1), row(2)], &d.y, known);
    vec![shifted_square(d, c[0], c[1], c[2])]
}

/// The coefficients in x of `a + b u + c u^2`, u = (x - zero) / unit.
fn shifted_square(d: &Data, a: f64, b: f64, c: f64) -> [f64; 3] {
    let u0 = d.zero / d.unit;
    [a - b * u0 + c * u0 * u0, (b - 2.0 * c * u0) / d.unit, c / d.unit / d.unit]
}

/// The middle value of `f` over the points, for a function with one parameter that each point gives by itself.
fn middle(d: &Data, f: impl Fn(f64, f64) -> f64) -> Vec<f64> {
    let mut v: Vec<f64> = d.x.iter().zip(&d.y).map(|(&x, &y)| f(x, y)).filter(|v| v.is_finite()).collect();
    v.sort_by(f64::total_cmp);
    if v.is_empty() { v } else { [0.1, 0.3, 0.5, 0.7, 0.9].map(|q| v[(q * (v.len() - 1) as f64) as usize]).to_vec() }
}

/// The X that best parts the points into two levels.
fn step_place(d: &Data) -> f64 {
    let n = d.y.len();
    let mean = d.y.iter().sum::<f64>() / n as f64;
    let mut left = 0.0;
    let mut best = (0.0, d.at(0.5));
    for i in 1..n {
        left += d.y[i - 1] - mean;
        // Between-group sum of squares; the right part sums to -left.
        let gain = left * left * (1.0 / i as f64 + 1.0 / (n - i) as f64);
        if d.x[i] > d.x[i - 1] && gain > best.0 {
            best = (gain, 0.5 * (d.x[i - 1] + d.x[i]));
        }
    }
    best.1
}

/// Sawtooth waves whose jumps lie where the data jump.
fn saw_teeth(_: &FitFunction, d: &Data) -> Vec<Vec<f64>> {
    let (lo, hi) = min_max(&d.y);
    let jumps: Vec<f64> = (1..d.x.len())
        .filter(|&i| (d.y[i] - d.y[i - 1]).abs() > 0.5 * (hi - lo))
        .map(|i| 0.5 * (d.x[i] + d.x[i - 1]))
        .collect();
    let (first, period) = match jumps.as_slice() {
        [] => return Vec::new(),
        [only] => (*only, d.span),
        [first, .., last] => (*first, (last - first) / (jumps.len() - 1) as f64),
    };
    // The jumps are known to one distance of points only.
    let gap = d.span / (d.x.len() - 1) as f64;
    let mut out = Vec::new();
    for a in -4..=4 {
        for b in -8..=8 {
            let t = period + 0.125 * f64::from(b) * gap / jumps.len().max(2) as f64 * 2.0;
            let x0 = first + 0.12 * f64::from(a) * gap;
            // The phase nearest to zero if the data begin near zero.
            let x0 = if origin(d.lo, d.span) == 0.0 { x0 - t * (x0 / t).floor() } else { x0 };
            out.push(vec![x0, NAN, NAN, t]);
        }
    }
    out
}

/// `Yb + A1 (1 - exp(-(x - TD1) / Tau1))` with a second step at TD2. The time TD1 only divides the work with Yb and A1: with
/// all three free it is the first X, and one of them that is held gives it from the level and the amplitude of the first
/// exponential. Without held values and bounds the guess of the function has already searched the same shapes, and because
/// TD1 can be exchanged for the others each more fit would use up its iterations.
fn two_phases(func: &FitFunction, d: &Data) -> Vec<Vec<f64>> {
    let k = &d.known;
    if k.iter().all(Option::is_none) && func.params.iter().all(|p| p.lower.is_none() && p.upper.is_none()) {
        return Vec::new();
    }
    let (x, y, _) = d.points();
    let mut out = Vec::new();
    for t2 in k[1].map_or_else(|| DELAYS.iter().map(|&t| d.at(t)).collect(), |v| vec![v]) {
        for tau1 in k[5].map_or_else(|| LENGTHS.iter().map(|t| t * d.span).collect(), |v| vec![v]) {
            for tau2 in k[6].map_or_else(|| LENGTHS.iter().map(|t| t * d.span).collect(), |v| vec![v]) {
                let first = x.iter().map(|x| (-(x - d.lo) / tau1).exp()).collect();
                let second = x.iter().map(|x| if *x < t2 { 0.0 } else { 1.0 - (-(x - t2) / tau2).exp() }).collect();
                let level = k[2].zip(k[3]).map(|(yb, a1)| yb + a1);
                let c = solve_known(&[vec![1.0; x.len()], first, second], &y, &[level, None, k[4]]);
                // The level Yb + A1 and the part -A1 exp((TD1 - lo) / Tau1).
                let a1 = k[3].or(k[2].map(|yb| c[0] - yb));
                let t1 = k[0].or(a1.map(|a1| d.lo + tau1 * (-c[1] / a1).ln())).unwrap_or(d.lo);
                let a1 = a1.unwrap_or(-c[1] * ((d.lo - t1) / tau1).exp());
                if t1.is_finite() && a1.is_finite() {
                    out.push(vec![t1, t2, c[0] - a1, a1, c[2], tau1, tau2]);
                }
            }
        }
    }
    out
}

/// The guess of a square wave with the values that are held or typed, and within the bounds; `None` for another function,
/// and without any of them. A level that is typed but not held is left to the fit, which finds it: the phase, the period
/// and the duty, which the fit cannot move, must not suffer from a poor one. It is the usual start, not a trial: the waves are compared on all rows there, and the thinned
/// points of a search do not tell two of them apart whose edges are off by a few rows.
pub(crate) fn square_wave_within(name: &str, func: &FitFunction, x: &[f64], y: &[f64]) -> Option<Vec<f64>> {
    let half = match name {
        "SquareWave" => true,
        "SquareWaveMod" => false,
        _ => return None,
    };
    // Where the parameters are in `[a, b, x0, duty, T]`.
    let places: &[usize] = if half { &[0, 1, 2, 4] } else { &[0, 1, 2, 3, 4] };
    let mut limits = square_wave::FREE;
    for (p, &j) in func.params.iter().zip(places) {
        let (lo, hi) = limits[j];
        limits[j] = if p.initial.is_finite() && (p.fixed || j >= 2) {
            (p.initial, p.initial)
        } else {
            (p.lower.map_or(lo, |v| v.max(lo)), p.upper.map_or(hi, |v| v.min(hi)))
        };
    }
    if limits == square_wave::FREE {
        return None;
    }
    let p = square_wave::guess_within(x, y, half, limits);
    Some(places.iter().map(|&j| p[j]).collect())
}

/// Whether the function has trials.
pub(crate) fn has_trials(name: &str) -> bool {
    plan(name).is_some()
}

/// The parameter of the function `name` that is an offset of X beside amplitudes that can take over its part.
pub(crate) fn free_offset(name: &str) -> Option<usize> {
    match carry(name)? {
        Carry::Shift(parts) => parts.iter().position(|p| *p == Part::Free),
        _ => None,
    }
}

/// The best few different trials of the function `name`, whose parameters are those of `func`.
pub(crate) fn trials(name: &str, func: &FitFunction, d: &Data) -> Vec<Vec<f64>> {
    let Some(plan) = plan(name) else { return Vec::new() };
    let make = |d: &Data| match &plan {
        Plan::Grid(kinds) => combinations(kinds, d, &d.known),
        Plan::Own(f) => f(func, d),
    };
    let mut all = make(d);
    if let Some(d) = d.without_light_points() {
        all.extend(make(&d));
    }
    let by_peak = match &plan {
        Plan::Grid(kinds) => kinds.iter().any(|k| matches!(k, Try::Peak(_) | Try::PeakWidth(_))),
        Plan::Own(_) => matches!(name, "CCE" | "ConsGaussian" | "HVL" | "SchulzFlory" | "Weibull3"),
    };
    if by_peak {
        // A peak with only one side in the data looks like one that points the other way.
        let way = d.peak.height < 0.0;
        all.extend(make(&Data { peak: peak_guess_way(&d.x, &d.y, Some(way)), ..d.clone() }));
    }
    for p in &mut all {
        p.iter_mut().zip(&d.known).for_each(|(p, k)| *p = k.unwrap_or(*p));
    }
    let mut best = kept(func, d, all);
    if name == "ExpGro3"
        && let Some(first) = best.first_mut()
    {
        *first = refined(func, d, first.clone(), &[2, 4, 6]);
    }
    best
}

/// How the parameters of a function change when its data are moved or rescaled.
#[derive(Clone, Copy)]
pub(crate) enum Carry {
    /// A shift of X, for each parameter in order.
    Shift(&'static [Part]),
    /// A shift of X by the second argument, for parameters that take it up together.
    Turn(fn(&mut [f64], f64)),
    /// `(n0 + n1 x) / (d0 + d1 x)` with one of the four held at 1: a shift of X or Y. The two functions read the four
    /// from the parameters and write them.
    Ratio(fn(&[f64]) -> [f64; 4], fn([f64; 4]) -> Vec<f64>),
    /// `y0 + A |x - xc|^P`: the index of `xc`; `A` and `P` follow.
    Power(usize),
    /// `(a + b x^f)^(-1/c)`, in units of X and Y.
    Nelder,
}

/// What a shift of X does to one parameter.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum Part {
    /// Linear, solved anew.
    Solve,
    Keep,
    /// A place on the axis.
    Place,
    /// An offset of X that only divides the work with the amplitudes: 0, or the first X where the amplitudes would leave
    /// the range of the numbers.
    Free,
}

pub(crate) fn carry(name: &str) -> Option<Carry> {
    use Part::*;
    Some(match name {
        "ExpDec1" | "ExpGro1" | "Exponential" | "Asymptotic1" | "Asymptotic2" | "Asymptotic5" | "Asymptotic7"
        | "MnMolecular1" | "YldFert" | "YldFert1" | "Stirling" => Carry::Shift(&[Solve, Solve, Keep]),
        "Asymptotic4" => Carry::Shift(&[Solve, Keep, Solve]),
        "ExpDec2" | "ExpGro2" | "ExpAssoc" => Carry::Shift(&[Solve, Solve, Keep, Solve, Keep]),
        "ExpDec3" | "ExpGro3" => Carry::Shift(&[Solve, Solve, Keep, Solve, Keep, Solve, Keep]),
        "ExpDecay1" | "ExpGrow1" => Carry::Shift(&[Solve, Free, Solve, Keep]),
        "ExpDecay2" | "ExpGrow2" | "ExpGrow" => Carry::Shift(&[Solve, Free, Solve, Keep, Solve, Keep]),
        "ExpDecay3" => Carry::Shift(&[Solve, Free, Solve, Keep, Solve, Keep, Solve, Keep]),
        "Exp2P" | "Exp2PMod1" => Carry::Shift(&[Solve, Keep]),
        "ExpLinear" => Carry::Shift(&[Solve, Keep, Solve, Solve]),
        "Shah" => Carry::Shift(&[Solve, Solve, Solve, Keep]),
        "Reich" => Carry::Shift(&[Solve, Keep, Solve, Keep]),
        "Lanczos3" => Carry::Shift(&[Solve, Keep, Solve, Keep, Solve, Keep]),
        "SineDamp" => Carry::Shift(&[Solve, Place, Keep, Keep, Solve]),
        "PWL2" => Carry::Shift(&[Solve, Solve, Place, Solve]),
        "PWL3" => Carry::Shift(&[Solve, Solve, Place, Solve, Place, Solve]),
        "Asymptotic6" | "Richards" => Carry::Turn(|p, x0| p[1] -= p[2] * x0),
        "Reciprocal" | "BlNeldSmp" => Carry::Turn(|p, x0| p[0] -= p[1] * x0),
        "SLogistic3" => Carry::Turn(|p, x0| p[1] *= (p[2] * x0).exp()),
        "SLogistic2" => Carry::Turn(|p, x0| {
            let b = (p[1] - p[0]) / p[0] * (4.0 * p[2] / p[1] * x0).exp();
            p[0] = p[1] / (1.0 + b);
        }),
        "Holliday" => Carry::Turn(|p, x0| {
            p[0] += x0 * (p[2] * x0 - p[1]);
            p[1] -= 2.0 * p[2] * x0;
        }),
        "Holliday1" => Carry::Turn(|p, x0| {
            let one = 1.0 + x0 * (p[2] * x0 - p[1]);
            p[1] -= 2.0 * p[2] * x0;
            p.iter_mut().for_each(|v| *v /= one);
        }),
        "Rational5" => Carry::Turn(|p, x0| {
            let one = 1.0 + x0 * (p[3] * x0 - p[2]);
            p[0] -= p[1] * x0;
            p[2] -= 2.0 * p[3] * x0;
            p.iter_mut().for_each(|v| *v /= one);
        }),
        "Rational0" => Carry::Ratio(|p| [p[1], p[2], 1.0, p[0]], |[a, b, c, d]| vec![d / c, a / c, b / c]),
        "Rational1" => Carry::Ratio(|p| [1.0, p[2], p[0], p[1]], |[a, b, c, d]| vec![c / a, d / a, b / a]),
        "Rational2" => Carry::Ratio(|p| [p[1], p[2], p[0], 1.0], |[a, b, c, d]| vec![c / d, a / d, b / d]),
        "Rational3" => Carry::Ratio(|p| [p[1], 1.0, p[0], p[2]], |[a, b, c, d]| vec![c / b, a / b, d / b]),
        "Power0" => Carry::Power(1),
        "Power1" => Carry::Power(0),
        "BlNeld" => Carry::Nelder,
        _ => return None,
    })
}

/// Data moved by `x0` and `y0` and divided by `xu` and `yu`. In functions in which other parameters must take up a shift
/// or a unit (the amplitude of an exponential takes up `exp(x0 / t)`, that of a power `unit^-P`) the parameters can only
/// be varied one by one there.
pub(crate) struct Frame {
    carry: Carry,
    x0: f64,
    y0: f64,
    xu: f64,
    yu: f64,
}

impl Frame {
    /// `None` for data near zero in a usual unit, whose fit starts directly; with `any_shift` only for data that begin
    /// at 0.
    pub(crate) fn new(carry: Carry, x: &[f64], y: &[f64], any_shift: bool) -> Option<Frame> {
        let unusual = |v: f64| !(1e-3..=1e3).contains(&v);
        let ((lo, hi), (bottom, top)) = (min_max(x), min_max(y));
        let span = hi - lo;
        if !(span > 0.0 && span.is_finite()) {
            return None;
        }
        let x0 = if any_shift { lo } else { origin(lo, span) };
        let y0 = if bottom.abs() > 10.0 * (top - bottom) { bottom } else { 0.0 };
        let (far, big) = (lo.abs().max(hi.abs()), bottom.abs().max(top.abs()));
        let (x0, y0, xu, yu) = match carry {
            Carry::Shift(_) | Carry::Turn(_) => (x0 != 0.0).then_some((x0, 0.0, 1.0, 1.0)),
            Carry::Ratio(..) => (x0 != 0.0 || y0 != 0.0).then_some((x0, y0, 1.0, 1.0)),
            Carry::Power(_) => (x0 != 0.0 || unusual(span)).then_some((lo, 0.0, span, 1.0)),
            Carry::Nelder => (unusual(far) || unusual(big)).then_some((0.0, 0.0, far, big)),
        }?;
        Some(Frame { carry, x0, y0, xu, yu })
    }

    /// The values of the moved data for the parameters that are known, or `None` where one of them would have to change
    /// with others that are not.
    fn known(&self, func: &FitFunction, d: &Data) -> Option<Vec<Option<f64>>> {
        let any = d.known.iter().any(Option::is_some);
        match self.carry {
            Carry::Shift(parts) => {
                let offset = parts.contains(&Part::Free);
                d.known
                    .iter()
                    .zip(parts)
                    .enumerate()
                    .map(|(j, (&known, part))| match (known, part) {
                        (None, Part::Free) => Some(Some(0.0)),
                        (None, _) => Some(None),
                        (Some(v), Part::Place | Part::Free) => Some(Some(v - self.x0)),
                        (Some(v), Part::Keep) => Some(Some(v)),
                        // An amplitude stays the same if an offset of X moves with the data.
                        (Some(v), Part::Solve) => (offset || is_offset(func, j)).then_some(Some(v)),
                    })
                    .collect()
            }
            Carry::Power(i) => d
                .known
                .iter()
                .enumerate()
                .map(|(j, &known)| match known {
                    Some(_) if j == i + 1 => None,
                    Some(v) if j == i => Some(Some((v - self.x0) / self.xu)),
                    v => Some(v),
                })
                .collect(),
            _ => (!any).then(|| vec![None; d.known.len()]),
        }
    }

    /// The fit to the moved data of at most `limit` iterations, turned back.
    pub(crate) fn start(&self, starts: &Starts, func: &FitFunction, d: &Data, limit: usize) -> Option<Vec<f64>> {
        let known = self.known(func, d)?;
        let x: Vec<f64> = d.x.iter().map(|x| (x - self.x0) / self.xu).collect();
        let y: Vec<f64> = d.y.iter().map(|y| (y - self.y0) / self.yu).collect();
        let mut inner = func.clone();
        for (j, (s, known)) in inner.params.iter_mut().zip(known).enumerate() {
            (s.initial, s.fixed) = known.map_or((f64::NAN, false), |v| (v, true));
            if let Carry::Shift(parts) = self.carry {
                match parts[j] {
                    Part::Keep => {}
                    Part::Place | Part::Free => {
                        s.lower = s.lower.map(|v| v - self.x0);
                        s.upper = s.upper.map(|v| v - self.x0);
                    }
                    // An amplitude changes its size but not its sign.
                    Part::Solve => {
                        s.lower = s.lower.filter(|v| *v == 0.0);
                        s.upper = s.upper.filter(|v| *v == 0.0);
                    }
                }
            }
        }
        let opts = FitOptions { max_iterations: limit, ..FitOptions::default() };
        let mut p = inner.start_vector(&starts.pick(&inner, (&x, &y, &d.sw), &opts, false));
        // On the thinned points: the start needs no more, and a fit of all of them would take as long as the real one.
        let (tx, ty, tw) = d.points();
        let tx: Vec<f64> = tx.iter().map(|x| (x - self.x0) / self.xu).collect();
        let ty: Vec<f64> = ty.iter().map(|y| (y - self.y0) / self.yu).collect();
        let mut fit = Fitter::from_start(&inner, (&tx, &ty, &tw), &opts, p)?;
        for _ in 0..limit {
            if fit.step().converged {
                break;
            }
        }
        p = fit.params().to_vec();
        match self.carry {
            Carry::Shift(parts) => {
                // The lengths of the exponentials are the parameters that stay.
                let shortest = p.iter().zip(parts).filter(|(_, k)| **k == Part::Keep);
                let shortest = shortest.fold(f64::INFINITY, |m, (v, _)| m.min(v.abs()));
                let held = d.known.iter().zip(parts).any(|(v, part)| v.is_some() && *part == Part::Solve);
                for (v, part) in p.iter_mut().zip(parts) {
                    match part {
                        Part::Solve => *v = f64::NAN,
                        Part::Keep => {}
                        Part::Place => *v += self.x0,
                        Part::Free => *v = if self.x0.abs() < 600.0 * shortest && !held { 0.0 } else { self.x0 },
                    }
                }
            }
            Carry::Turn(turn) => turn(&mut p, self.x0),
            Carry::Ratio(read, write) => {
                let [a, b, c, d] = read(&p);
                let (a, c) = (a - b * self.x0, c - d * self.x0);
                p = write([a + c * self.y0, b + d * self.y0, c, d]);
            }
            Carry::Power(i) => {
                p[i] = self.x0 + self.xu * p[i];
                p[i + 1] *= self.xu.powf(-p[i + 2]);
            }
            Carry::Nelder => {
                p[0] *= self.yu.powf(-p[2]);
                p[1] *= self.yu.powf(-p[2]) * self.xu.powf(-p[3]);
            }
        }
        p.iter_mut().zip(&d.known).for_each(|(p, k)| *p = k.unwrap_or(*p));
        complete(func, &func.sampled(&d.x), &mut p, &d.y, &d.sw)?;
        Some(p)
    }
}

/// Whether parameter `j` only moves the whole curve up and down, so that a shift of X leaves it alone.
fn is_offset(func: &FitFunction, j: usize) -> bool {
    let mut p = vec![1.0; func.params.len()];
    let mut change = |x: f64| {
        p[j] = 0.0;
        let zero = func.eval(&p, x);
        p[j] = 1.0;
        func.eval(&p, x) - zero
    };
    [0.0, 0.3, 0.7, 1.5].iter().all(|&x| (change(x) - 1.0).abs() < 1e-9)
}

//! Which starting values a library function uses: chosen after fitting, not before.
//!
//! The usual start (the hand-written guess, else 1 for every parameter) is always one of the candidates. Where there are
//! others ([`start`](crate::start)), each is fitted, and the fit goes on from the one that ends at the smallest sum of
//! squares. So no fit ends above the one from the usual start. The report is that of a plain fit from the chosen values.
//! See `docs/spec/fitting.md`, section 5.

use crate::library::min_max;
use crate::library::other_guess;
use crate::nlsf::{Algorithm, FitFunction, FitOptions, Fitter, InitFn};
use crate::start::{Data, Frame, carry, free_offset, has_trials, origin, trials};

/// Iterations of the short fits that sort the trials.
const SHORT: usize = 10;

/// Trials that are fitted to the end after the short fits.
const LONG: usize = 2;

/// More points than this are thinned out for the comparison.
const MANY: usize = 2000;

/// How a library function finds its starting values.
#[derive(Clone)]
pub(crate) struct Starts {
    name: String,
    /// The hand-written guess.
    near: Option<InitFn>,
}

/// A fit from one candidate.
struct Run {
    start: Vec<f64>,
    end: Vec<f64>,
    cost: f64,
    steps: usize,
}

/// `x`, `y` and the square roots of the weights.
type Points<'a> = (&'a [f64], &'a [f64], &'a [f64]);

fn run(func: &FitFunction, at: Points, opts: &FitOptions, start: Vec<f64>, limit: usize) -> Option<Run> {
    let mut fit = Fitter::from_start(func, at, opts, start.clone())?;
    let mut last = None;
    for _ in 0..limit {
        let s = fit.step();
        let done = s.converged;
        last = Some(s);
        if done {
            break;
        }
    }
    let (cost, steps) = last.map_or_else(|| (fit.cost(), 0), |s| (s.chi2, s.iteration));
    Some(Run { start, end: fit.params().to_vec(), cost, steps })
}

/// The same minimum, to the digits at which a fit stops.
fn agree(a: &Run, b: &Run) -> bool {
    (a.cost - b.cost).abs() <= 1e-6 * a.cost.min(b.cost)
}

/// The run with the smaller sum of squares; of two that are equal to rounding the one with fewer steps, else `a`.
fn better(a: Run, b: Run) -> Run {
    let equal = (a.cost - b.cost).abs() <= 1e-10 * a.cost.min(b.cost);
    if if equal { b.steps < a.steps } else { b.cost < a.cost } { b } else { a }
}

impl Starts {
    /// `None` for a function that has neither a guess nor trials.
    pub(crate) fn of(name: &str, near: Option<InitFn>) -> Option<Starts> {
        (near.is_some() || has_trials(name)).then(|| Starts { name: name.to_string(), near })
    }

    /// The starting values for points without weights.
    pub(crate) fn guess(&self, func: &FitFunction, x: &[f64], y: &[f64]) -> Vec<f64> {
        self.choose(func, x, y, &vec![1.0; x.len()], &FitOptions::default())
    }

    /// The offset of X, by its index, and the first X of data that lie far from zero: where that offset has to start so
    /// that the amplitudes of data sets recorded at different times are of one size.
    pub(crate) fn offset_far_away(&self, x: &[f64]) -> Option<(usize, f64)> {
        let (lo, hi) = min_max(x);
        free_offset(&self.name).filter(|_| lo.is_finite() && origin(lo, hi - lo) != 0.0).map(|j| (j, lo))
    }

    /// The starting values for a fit of `func` with these options; `sw`: the square roots of the weights. Parameters
    /// that `func` holds or that were typed keep their values.
    pub(crate) fn choose(&self, func: &FitFunction, x: &[f64], y: &[f64], sw: &[f64], opts: &FitOptions) -> Vec<f64> {
        self.pick(func, (x, y, sw), opts, true)
    }

    /// [`Starts::choose`]; without `moved` the data are taken where they are.
    pub(crate) fn pick(&self, func: &FitFunction, at: Points, opts: &FitOptions, moved: bool) -> Vec<f64> {
        let (x, y, sw) = at;
        let usual = func.start_vector(&self.near.as_ref().map(|f| f(x, y)).unwrap_or_default());
        let mut others: Vec<Vec<f64>> = other_guess(&self.name, x, y).into_iter().collect();
        let frame = carry(&self.name).filter(|_| moved).and_then(|c| Frame::new(c, x, y, self.name == "ExpAssoc"));
        if others.is_empty() && frame.is_none() && !has_trials(&self.name) {
            return usual;
        }
        let Some(d) = Data::new(func, x, y, sw) else { return usual };
        others.extend(frame.and_then(|f| f.start(self, func, &d)));
        others.extend(trials(&self.name, func, &d));
        for p in &mut others {
            *p = func.start_vector(p);
        }
        others.retain(|p| *p != usual);
        if others.is_empty() {
            return usual;
        }
        let thin = d.points();
        let thin: Points = (&thin.0, &thin.1, &thin.2);
        let many = x.len() > MANY;
        let all = if many { thin } else { at };
        // Without iterations the values are only shown: those of a full fit.
        let limit = if opts.max_iterations == 0 { FitOptions::default().max_iterations } else { opts.max_iterations };
        let full = |p: Vec<f64>| run(func, all, opts, p, limit);
        let first = full(usual.clone());
        let mut others = others.into_iter();
        let second = others.next().and_then(full);
        let same = matches!((&first, &second), (Some(a), Some(b)) if agree(a, b));
        let mut best = match (first, second) {
            (Some(a), Some(b)) => Some(better(a, b)),
            (a, b) => a.or(b),
        };
        if !same {
            let quick = FitOptions { algorithm: Algorithm::LevenbergMarquardt, ..opts.clone() };
            let mut short: Vec<Run> = others.filter_map(|p| run(func, thin, &quick, p, SHORT)).collect();
            short.sort_by(|a, b| a.cost.total_cmp(&b.cost));
            short.dedup_by(|b, a| agree(a, b));
            for s in short.into_iter().take(LONG) {
                let Some(r) = full(s.start) else { continue };
                let done = best.as_ref().is_some_and(|b| agree(b, &r));
                best = Some(match best {
                    Some(b) => better(b, r),
                    None => r,
                });
                if done {
                    break;
                }
            }
        }
        match best {
            None => usual,
            // From the values at which the thinned points end, all points need only a few iterations.
            Some(b) if many && b.start != usual => b.end,
            Some(b) => b.start,
        }
    }
}

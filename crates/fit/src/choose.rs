//! Which starting values a library function uses: chosen after fitting, not before.
//!
//! The usual start (the hand-written guess, else 1 for every parameter) is always one of the candidates. Where there are
//! others ([`start`](crate::start)), each is fitted, and the fit goes on from the one that ends at the smallest sum of
//! squares. So no fit ends above the one from the usual start. The report is that of a plain fit from the chosen values.
//! See `docs/spec/fitting.md`, section 5.

use crate::library::min_max;
use crate::library::other_guess;
use crate::nlsf::{Algorithm, FitFunction, FitOptions, Fitter, InitFn};
use crate::start::{Data, Frame, POINTS, carry, free_offset, has_trials, origin, trials};

/// Iterations of the short fits that sort the trials.
const SHORT: usize = 10;

/// Trials that are fitted to the end after the short fits.
const LONG: usize = 2;

/// Iterations of the fits that are compared when only the starting values are asked for.
const SHOWN: usize = 100;

/// The usual start is given up when it is after `PATIENCE` iterations still `HOPELESS` times above a fit that converged and
/// left noise only. In 772 such fits it never got below the other one, and a start that leads nowhere would else
/// use up all the iterations every time.
const PATIENCE: usize = 20;
const HOPELESS: f64 = 100.0;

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
    converged: bool,
    /// Some parameters replace each other completely at the end, such as two terms with the same rate.
    dependent: bool,
}

/// `x`, `y` and the square roots of the weights.
type Points<'a> = (&'a [f64], &'a [f64], &'a [f64]);

/// A fit of at most `limit` iterations. It is given up when it is still above `hopeless` after [`PATIENCE`] of them.
fn run(func: &FitFunction, at: Points, opts: &FitOptions, start: Vec<f64>, limit: usize, hopeless: f64) -> Option<Run> {
    let mut fit = Fitter::from_start(func, at, opts, start.clone())?;
    let mut last = None;
    for k in 1..=limit {
        let s = fit.step();
        let done = s.converged || k == PATIENCE && s.chi2 > hopeless;
        last = Some(s);
        if done {
            break;
        }
    }
    let (cost, steps, converged) = last.map_or_else(|| (fit.cost(), 0, false), |s| (s.chi2, s.iteration, s.converged));
    Some(Run { start, end: fit.params().to_vec(), cost, steps, converged, dependent: fit.is_dependent() })
}

/// Whether the residuals look like noise only: neighbours differ as much as any two points do, and the sign changes
/// often. A side minimum or a wrong shape leaves long runs of one sign. Never for few points.
fn only_noise(func: &FitFunction, (x, y, sw): Points, p: &[f64]) -> bool {
    if x.len() < 15 {
        return false;
    }
    let f = func.values(p, x, &[]);
    let mut r: Vec<(f64, f64)> = (0..x.len()).map(|i| (x[i], sw[i] * (y[i] - f[i]))).collect();
    r.sort_by(|a, b| a.0.total_cmp(&b.0));
    let squares: f64 = r.iter().map(|r| r.1 * r.1).sum();
    let steps: f64 = r.windows(2).map(|w| (w[1].1 - w[0].1).powi(2)).sum();
    let turns = r.windows(2).filter(|w| w[0].1 * w[1].1 < 0.0).count();
    steps > 1.5 * squares && turns as f64 > 0.4 * (r.len() - 1) as f64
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
        let uneven = self.near.is_some() && sw.iter().any(|w| *w != sw[0]);
        if others.is_empty() && frame.is_none() && !has_trials(&self.name) && !uneven {
            return usual;
        }
        let Some(d) = Data::new(func, x, y, sw) else { return usual };
        // The guess knows no weights: once more without the points that hardly count.
        if let (Some(near), Some(d)) = (&self.near, d.without_light_points()) {
            let (x, y) = d.all();
            others.push(near(x, y));
        }
        // Without iterations the values are only shown (the preview of the Fit window makes them at every change).
        let limit = if opts.max_iterations == 0 { SHOWN } else { opts.max_iterations };
        others.extend(frame.and_then(|f| f.start(self, func, &d, limit)));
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
        let many = x.len() > POINTS;
        let all = if many { thin } else { at };
        let full = |p: Vec<f64>, hopeless: f64| run(func, all, opts, p, limit, hopeless);
        let mut others = others.into_iter();
        let first = others.next().and_then(|p| full(p, f64::INFINITY));
        let good = first.as_ref().is_some_and(|r| r.converged && !r.dependent && only_noise(func, all, &r.end));
        let hopeless = first.as_ref().filter(|_| good).map_or(f64::INFINITY, |r| HOPELESS * r.cost);
        let from_usual = full(usual.clone(), hopeless);
        let same = matches!((&first, &from_usual), (Some(a), Some(b)) if !a.dependent && agree(a, b));
        let mut best = match (from_usual, first) {
            (Some(a), Some(b)) => Some(better(a, b)),
            (a, b) => a.or(b),
        };
        if !same && !good {
            let quick = FitOptions { algorithm: Algorithm::LevenbergMarquardt, ..opts.clone() };
            let mut short: Vec<Run> = others.filter_map(|p| run(func, thin, &quick, p, SHORT, f64::INFINITY)).collect();
            short.sort_by(|a, b| a.cost.total_cmp(&b.cost));
            short.dedup_by(|b, a| agree(a, b));
            for s in short.into_iter().take(LONG) {
                let Some(r) = full(s.start, f64::INFINITY) else { continue };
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

#[cfg(test)]
#[path = "../tests/start_values/cases.rs"]
#[allow(dead_code)]
mod cases;

#[cfg(test)]
mod tests {
    use super::cases::{CASES, Case};
    use crate::library;
    use crate::nlsf::{FitOptions, fit};

    /// A fit from the automatic start never ends above one from the usual start, whatever the data look like: noise of
    /// 20 %, a wrong direction, few points, a part of the curve in another place.
    #[test]
    fn no_fit_ends_above_the_one_from_the_usual_start() {
        // Two of the four for each function in turn.
        let kinds = [["noisy", "turned"], ["few", "moved"]];
        let one = |c: &Case, kind: &str| {
            let f = library::get(c.name).unwrap();
            let n = if kind == "few" { c.truth.len() + 3 } else { 30 };
            let mut x: Vec<f64> = (0..n).map(|i| c.x0 + (c.x1 - c.x0) * i as f64 / (n - 1) as f64).collect();
            if c.name == "Poisson" {
                x.iter_mut().for_each(|x| *x = x.round());
            }
            let v: Vec<f64> = x.iter().map(|&x| f.eval(c.truth, x)).collect();
            let size = v.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            let noise = |i: usize| (37.0 * (i + 1) as f64).sin() + (59.0 * (i * i + 1) as f64).cos();
            let mut y: Vec<f64> = v.iter().enumerate().map(|(i, v)| v + 0.05 * size * noise(i)).collect();
            match kind {
                "noisy" => y.iter_mut().enumerate().for_each(|(i, y)| *y += 0.15 * size * noise(i + 7)),
                "turned" => y.reverse(),
                "moved" => x.iter_mut().for_each(|x| *x += 0.6 * (c.x1 - c.x0)),
                _ => {}
            }
            let mut typed = f.clone();
            let near = f.starts.as_ref().and_then(|s| s.near.as_ref()).map(|g| g(&x, &y)).unwrap_or_default();
            let usual = f.start_vector(&near);
            typed.params.iter_mut().zip(usual).for_each(|(p, v)| p.initial = v);
            let opts = FitOptions { max_iterations: 40, ..FitOptions::default() };
            let Ok(former) = fit(&typed, &x, &y, &opts) else { return None };
            match fit(&f, &x, &y, &opts) {
                Ok(now) if now.stats.rss <= former.stats.rss * (1.0 + 1e-6) => None,
                Ok(now) => Some(format!("{} {kind}: {} above {}", c.name, now.stats.rss, former.stats.rss)),
                Err(e) => Some(format!("{} {kind}: {e}", c.name)),
            }
        };
        let jobs: Vec<(&Case, &str)> =
            CASES.iter().enumerate().flat_map(|(i, c)| kinds[i % 2].map(|k| (c, k))).collect();
        let bad: Vec<String> = std::thread::scope(|s| {
            let (jobs, one) = (&jobs, &one);
            let part = |k: usize| move || jobs.iter().skip(k).step_by(4).filter_map(|j| one(j.0, j.1)).collect();
            let threads: Vec<_> = (0..4).map(|k| s.spawn(part(k))).collect();
            threads.into_iter().flat_map(|t| -> Vec<String> { t.join().unwrap() }).collect()
        });
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}

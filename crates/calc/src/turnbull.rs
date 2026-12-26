//! Turnbull's nonparametric estimate of the failure distribution from arbitrarily censored rows (for Origin 2026b's
//! reliability and survival analysis; not in Origin 2016, so nothing here is measured in Origin;
//! `docs/spec/statistics.md` section 53).
//!
//! Each row is a set of times in which the unit failed: exact `[t, t]`, right-censored `(t, inf)`, left-censored
//! `(-inf, t]` or interval-censored `(a, b]` (the conventions of [`Obs`]). The estimate puts all its mass on the
//! Turnbull (innermost) intervals: a left end of some row followed, in the sorted ends, by a right end of some row with
//! no other end between them (at equal times a closed left end sorts before a right end, and a right end before an
//! open left end). The probabilities maximize `sum ln P(row)` and are found by the self-consistency (EM) iteration
//! `s_j <- s_j * g_j`, `g_j` the mean over rows of `[row covers j] / P(row)`, stopped when every `g_j` is at most
//! `1 + 1e-12` (as `sum s_j g_j = 1`, this is the Kuhn-Tucker condition, and the log-likelihood is then within
//! `n * 1e-12` of its maximum). A row
//! covers a run of neighbouring intervals, so one iteration costs a pass over the rows and one over the intervals.
//! With exact and right-censored rows only the estimate is the Kaplan-Meier estimator.
//!
//! Standard errors (T518) come from the observed information of `sum w ln P(row)` in the free probabilities: the
//! intervals left with no probability at the maximum (those whose `g_j` is below `1 - 1e-6`, or whose probability is
//! below 1e-10) are held at zero, the last interval that keeps probability is one minus the others, and the inverse of
//! `sum w d d' / P(row)^2` (`d` the row's derivative of `P(row)` in the free probabilities) is their covariance. The
//! survival's standard error follows by the delta method; with exact and right-censored rows only it is Greenwood's.

use crate::lifedata::Obs;
use crate::stability::invert;
use statrs::distribution::{ContinuousCDF, Normal};

/// The estimate.
#[derive(Debug, Clone, PartialEq)]
pub struct Turnbull {
    /// Lower end of each Turnbull interval (`-inf` before every time).
    pub lower: Vec<f64>,
    /// Upper end of each Turnbull interval (`inf` after every time).
    pub upper: Vec<f64>,
    /// Whether the lower end belongs to the interval (exact times), else the interval is `(lower, upper]`.
    pub lower_closed: Vec<bool>,
    /// Probability of failing in each interval.
    pub probability: Vec<f64>,
    /// Survival after each interval: `1 - ` the running sum of the probabilities.
    pub survival: Vec<f64>,
    /// The maximized `sum ln P(row)`.
    pub log_likelihood: f64,
    /// Self-consistency iterations used.
    pub iterations: usize,
    /// The Kuhn-Tucker condition held to 1e-12 within the iteration limit.
    pub converged: bool,
    /// Number of rows.
    pub n: usize,
    /// Standard error of each probability (0 for an interval held at zero; NaN when there are none, see
    /// [`Turnbull::se_unavailable`]).
    pub probability_se: Vec<f64>,
    /// Standard error of the survival after each interval (0 once no probability is left).
    pub survival_se: Vec<f64>,
    /// Intervals left with no probability, held at zero for the standard errors.
    pub held_at_zero: usize,
    /// Why there are no standard errors, if there are none.
    pub se_unavailable: Option<String>,
}

impl Turnbull {
    /// The normal-theory limits of the survival at the level `confidence` (between 0 and 1): the survival plus and
    /// minus `z` standard errors, clipped to 0..1 (NaN without standard errors).
    pub fn survival_limits(&self, confidence: f64) -> (Vec<f64>, Vec<f64>) {
        let z = Normal::new(0.0, 1.0).map_or(f64::NAN, |d| d.inverse_cdf(0.5 + confidence / 2.0));
        self.survival
            .iter()
            .zip(&self.survival_se)
            .map(|(s, se)| ((s - z * se).clamp(0.0, 1.0), (s + z * se).clamp(0.0, 1.0)))
            .map(|(a, b)| if a.is_nan() || b.is_nan() { (f64::NAN, f64::NAN) } else { (a, b) })
            .unzip()
    }

    /// The log-log limits of the survival at the level `confidence` (T530): with `v = se^2 / (S ln S)^2` the delta-method
    /// variance of `ln(-ln S)`, the survival raised to `exp(+z sqrt v)` (lower) and `exp(-z sqrt v)` (upper), always
    /// inside (0, 1); a survival of 0 or 1, or no standard error, is its own limit (NaN without standard errors).
    pub fn survival_limits_loglog(&self, confidence: f64) -> (Vec<f64>, Vec<f64>) {
        let z = Normal::new(0.0, 1.0).map_or(f64::NAN, |d| d.inverse_cdf(0.5 + confidence / 2.0));
        self.survival
            .iter()
            .zip(&self.survival_se)
            .map(|(&s, &se)| {
                if se.is_nan() {
                    (f64::NAN, f64::NAN)
                } else if s <= 0.0 || s >= 1.0 || se == 0.0 {
                    (s, s)
                } else {
                    let w = z * se / (s * s.ln()).abs();
                    (s.powf(w.exp()), s.powf((-w).exp()))
                }
            })
            .unzip()
    }
}

/// The most intervals that keep probability for which the standard errors are worked out (the information matrix
/// is dense).
const MAX_SE_INTERVALS: usize = 1500;

/// The standard errors of the probabilities and the survival (see the module notes): `cover` and `weights` are the
/// grouped rows, `s` the probabilities and `g` the mean of `[row covers j] / P(row)` at them.
#[allow(clippy::type_complexity)]
fn standard_errors(
    cover: &[(usize, usize)],
    weights: &[f64],
    s: &[f64],
    g: &[f64],
) -> Result<(Vec<f64>, Vec<f64>, usize), (String, usize)> {
    let m = s.len();
    let kept: Vec<usize> = (0..m).filter(|&j| s[j] > 1e-10 && g[j] > 1.0 - 1e-6).collect();
    let held = m - kept.len();
    if kept.len() > MAX_SE_INTERVALS {
        return Err((
            format!("more than {MAX_SE_INTERVALS} intervals hold probability; no standard errors were worked out"),
            held,
        ));
    }
    let q = kept.len().saturating_sub(1);
    // Position of each interval among the free probabilities (the last kept interval is not free).
    let mut free = vec![usize::MAX; m];
    for (i, &j) in kept.iter().take(q).enumerate() {
        free[j] = i;
    }
    let last = kept.last().copied();
    let mut info = vec![vec![0.0; q]; q];
    let mut prefix = vec![0.0; m + 1];
    for j in 0..m {
        prefix[j + 1] = prefix[j] + s[j];
    }
    // The derivative of a row's `P(row)` in the free probabilities is 1 for those it covers, or, when it covers the last
    // kept interval, -1 for those before it: the same value on one run `from..to`. A row therefore adds
    // `w / P(row)^2` to a square block of the matrix; the blocks are noted at `[from][to - 1]` and summed afterwards,
    // so that the cost does not grow with the rows times the square of the intervals.
    let place = |end: usize| kept[..q].partition_point(|&j| j < end);
    for (&(lo, hi), w) in cover.iter().zip(weights) {
        let p = prefix[hi] - prefix[lo];
        let covers_last = last.is_some_and(|l| lo <= l && l < hi);
        let (from, to) = if covers_last { (0, place(lo)) } else { (place(lo), place(hi)) };
        if from < to {
            info[from][to - 1] += w / (p * p);
        }
    }
    for a in 0..q {
        for b in (a + 1..q).rev() {
            info[a][b - 1] += info[a][b];
        }
        if a > 0 {
            let (above, row) = info.split_at_mut(a);
            for (v, u) in row[0][a..].iter_mut().zip(&above[a - 1][a..]) {
                *v += u;
            }
        }
    }
    for a in 1..q {
        let (upper, lower) = info.split_at_mut(a);
        for (b, row) in upper.iter().enumerate() {
            lower[0][b] = row[a];
        }
    }
    let cov = if q == 0 {
        Vec::new()
    } else {
        invert(&info).ok_or_else(|| {
            ("the information matrix is singular (the estimate is not unique); no standard errors".to_string(), held)
        })?
    };
    let mut probability_se = vec![0.0; m];
    for (i, &j) in kept.iter().take(q).enumerate() {
        probability_se[j] = cov[i][i].max(0.0).sqrt();
    }
    if let Some(l) = last {
        let total: f64 = cov.iter().flatten().sum();
        probability_se[l] = total.max(0.0).sqrt();
    }
    // The failure probability up to interval j is the sum of the free probabilities up to it until the last kept
    // interval, then 1; its variance grows by 2 * (the new row's sum over earlier ones) + the new diagonal.
    let mut survival_se = vec![0.0; m];
    let mut var = 0.0;
    let mut added: Vec<usize> = Vec::new();
    for j in 0..m {
        if last.is_some_and(|l| j >= l) {
            survival_se[j] = 0.0;
            continue;
        }
        if free[j] != usize::MAX {
            let i = free[j];
            var += 2.0 * added.iter().map(|&a| cov[i][a]).sum::<f64>() + cov[i][i];
            added.push(i);
        }
        survival_se[j] = var.max(0.0).sqrt();
    }
    Ok((probability_se, survival_se, held))
}

/// Why there is no estimate.
#[derive(Debug, Clone, PartialEq)]
pub enum TurnbullError {
    /// No rows.
    Empty,
    /// A row with a missing time, or an interval whose start is not before its end.
    BadRow(usize),
}

impl std::fmt::Display for TurnbullError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TurnbullError::Empty => write!(f, "there are no rows to estimate from"),
            TurnbullError::BadRow(i) => write!(f, "row {} is not a failure window", i + 1),
        }
    }
}

impl std::error::Error for TurnbullError {}

/// A position on the time line: the time, then 0 for "at the time" or 1 for "just after it" (an open left end).
type Key = (f64, u8);

fn ends(o: &Obs) -> Option<(Key, Key)> {
    let ok = |t: f64| t.is_finite();
    match *o {
        Obs::Exact(t) if ok(t) => Some(((t, 0), (t, 0))),
        Obs::Right(t) if ok(t) => Some(((t, 1), (f64::INFINITY, 0))),
        Obs::Left(t) if ok(t) => Some(((f64::NEG_INFINITY, 0), (t, 0))),
        Obs::Interval(a, b) if ok(a) && ok(b) && a < b => Some(((a, 1), (b, 0))),
        _ => None,
    }
}

fn cmp(a: &Key, b: &Key) -> std::cmp::Ordering {
    a.0.total_cmp(&b.0).then(a.1.cmp(&b.1))
}

/// The iteration limit.
const MAX_ITER: usize = 200_000;
/// The Kuhn-Tucker tolerance.
const TOL: f64 = 1e-12;

/// Turnbull's estimate from the rows (see the module notes).
pub fn turnbull(obs: &[Obs]) -> Result<Turnbull, TurnbullError> {
    if obs.is_empty() {
        return Err(TurnbullError::Empty);
    }
    let mut rows: Vec<(Key, Key)> = Vec::with_capacity(obs.len());
    for (i, o) in obs.iter().enumerate() {
        rows.push(ends(o).ok_or(TurnbullError::BadRow(i))?);
    }
    // Identical rows count once with a weight.
    rows.sort_by(|a, b| cmp(&a.0, &b.0).then(cmp(&a.1, &b.1)));
    let mut groups: Vec<((Key, Key), f64)> = Vec::new();
    for r in rows {
        match groups.last_mut() {
            Some((g, w)) if cmp(&g.0, &r.0).is_eq() && cmp(&g.1, &r.1).is_eq() => *w += 1.0,
            _ => groups.push((r, 1.0)),
        }
    }
    // The ends in order, left ends before right ends at the same position.
    let mut all: Vec<(Key, bool)> = groups.iter().flat_map(|((l, r), _)| [(*l, true), (*r, false)]).collect();
    all.sort_by(|a, b| cmp(&a.0, &b.0).then(b.1.cmp(&a.1)));
    all.dedup_by(|a, b| a.1 == b.1 && cmp(&a.0, &b.0).is_eq());
    let mut intervals: Vec<(Key, Key)> = Vec::new();
    for w in all.windows(2) {
        if w[0].1 && !w[1].1 {
            intervals.push((w[0].0, w[1].0));
        }
    }
    let m = intervals.len();
    // The run of intervals each row covers: those with the row's left end at or before theirs and right end at or after.
    let cover: Vec<(usize, usize)> = groups
        .iter()
        .map(|((l, r), _)| {
            let lo = intervals.partition_point(|iv| cmp(&iv.0, l).is_lt());
            let hi = intervals.partition_point(|iv| cmp(&iv.1, r).is_le());
            (lo, hi)
        })
        .collect();
    let weights: Vec<f64> = groups.iter().map(|(_, w)| *w).collect();
    let total = obs.len() as f64;
    let mut s = vec![1.0 / m as f64; m];
    let mut prefix = vec![0.0; m + 1];
    let mut grad = vec![0.0; m + 1];
    let mut iterations = 0;
    let mut converged = false;
    loop {
        for j in 0..m {
            prefix[j + 1] = prefix[j] + s[j];
        }
        grad.iter_mut().for_each(|g| *g = 0.0);
        for (&(lo, hi), w) in cover.iter().zip(&weights) {
            let p = prefix[hi] - prefix[lo];
            grad[lo] += w / p;
            grad[hi] -= w / p;
        }
        // grad[j] becomes the mean over rows of [row covers j] / P(row).
        let mut run = 0.0;
        let mut worst: f64 = 0.0;
        for g in grad.iter_mut().take(m) {
            run += *g;
            *g = run / total;
            worst = worst.max(*g - 1.0);
        }
        if worst <= TOL {
            converged = true;
            break;
        }
        if iterations == MAX_ITER {
            break;
        }
        iterations += 1;
        let mut sum = 0.0;
        for (v, g) in s.iter_mut().zip(&grad) {
            *v *= g;
            sum += *v;
        }
        s.iter_mut().for_each(|v| *v /= sum);
    }
    let log_likelihood = cover.iter().zip(&weights).map(|(&(lo, hi), w)| w * s[lo..hi].iter().sum::<f64>().ln()).sum();
    let (probability_se, survival_se, held_at_zero, se_unavailable) =
        match standard_errors(&cover, &weights, &s, &grad[..m]) {
            Ok((p, v, held)) => (p, v, held, None),
            Err((why, held)) => (vec![f64::NAN; m], vec![f64::NAN; m], held, Some(why)),
        };
    let mut left = 1.0;
    let survival = s
        .iter()
        .map(|p| {
            left -= p;
            left.max(0.0)
        })
        .collect();
    Ok(Turnbull {
        lower: intervals.iter().map(|iv| iv.0.0).collect(),
        upper: intervals.iter().map(|iv| iv.1.0).collect(),
        lower_closed: intervals.iter().map(|iv| iv.0.1 == 0 && iv.0.0.is_finite()).collect(),
        probability: s,
        survival,
        log_likelihood,
        iterations,
        converged,
        n: obs.len(),
        probability_se,
        survival_se,
        held_at_zero,
        se_unavailable,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exact_and_right_censored_rows_give_kaplan_meier() {
        // Failures at 1, 2 (twice), 4; censored at 2 and 3; 6 rows.
        let obs =
            [Obs::Exact(1.0), Obs::Exact(2.0), Obs::Exact(2.0), Obs::Right(2.0), Obs::Right(3.0), Obs::Exact(4.0)];
        let t = turnbull(&obs).unwrap();
        assert!(t.converged);
        assert_eq!(t.lower, vec![1.0, 2.0, 4.0]);
        assert_eq!(t.upper, vec![1.0, 2.0, 4.0]);
        assert!(t.lower_closed.iter().all(|c| *c));
        // Kaplan-Meier: 5/6, then 5/6 * 3/5 = 1/2, then at 4 one of one at risk: 0.
        let km = [5.0 / 6.0, 0.5, 0.0];
        for (a, b) in t.survival.iter().zip(km) {
            assert!((a - b).abs() < 1e-9, "{:?}", t.survival);
        }
    }

    #[test]
    fn exact_and_right_censored_standard_errors_are_greenwood() {
        // Failures at 1, 2, 2, 4, 5; censored at 3 and 6; 7 rows (the curve never reaches zero).
        let obs = [
            Obs::Exact(1.0),
            Obs::Exact(2.0),
            Obs::Exact(2.0),
            Obs::Right(3.0),
            Obs::Exact(4.0),
            Obs::Exact(5.0),
            Obs::Right(6.0),
        ];
        let t = turnbull(&obs).unwrap();
        assert_eq!(t.se_unavailable, None);
        // Greenwood: S^2 * sum d / (n (n - d)) over the failure times (at risk 7, 6, 3, 2).
        let steps = [(7.0, 1.0), (6.0, 2.0), (3.0, 1.0), (2.0, 1.0)];
        let (mut s, mut sum) = (1.0f64, 0.0f64);
        for (j, (n, d)) in steps.iter().enumerate() {
            s *= 1.0 - d / n;
            sum += d / (n * (n - d));
            let greenwood = s * sum.sqrt();
            assert!((t.survival[j] - s).abs() < 1e-9);
            assert!((t.survival_se[j] - greenwood).abs() < 1e-7, "{j}: {} vs {greenwood}", t.survival_se[j]);
        }
        // After the last failure the rest of the probability lies beyond 6, where the survival is 0 and certain.
        assert_eq!(*t.survival_se.last().unwrap(), 0.0);
        let (lo, hi) = t.survival_limits(0.95);
        assert!(lo[0] < t.survival[0] && t.survival[0] < hi[0] && hi[0] <= 1.0);
        assert!(lo.iter().chain(&hi).all(|v| (0.0..=1.0).contains(v)));
        // T530: the log-log limits hold the survival, stay strictly inside (0, 1) where it does, and are those of
        // ln(-ln S) +- z se / |S ln S| carried back.
        let (lo, hi) = t.survival_limits_loglog(0.95);
        for j in 0..4 {
            let s = t.survival[j];
            assert!(0.0 < lo[j] && lo[j] < s && s < hi[j] && hi[j] < 1.0, "{j}: {} {s} {}", lo[j], hi[j]);
            let w = 1.959963984540054 * t.survival_se[j] / (s * s.ln()).abs();
            assert!(((-lo[j].ln()).ln() - ((-s.ln()).ln() + w)).abs() < 1e-12);
        }
        assert_eq!((lo[4], hi[4]), (t.survival[4], t.survival[4]), "a survival of 0 is its own limit");
    }

    #[test]
    fn intervals_without_probability_are_held_at_zero() {
        // The small case of the reference: two intervals end with no probability.
        let nan = f64::NAN;
        let rows = [
            (1.0, 1.0),
            (nan, 2.0),
            (1.0, 3.0),
            (2.0, 4.0),
            (2.0, nan),
            (3.0, 3.0),
            (3.0, 6.0),
            (4.0, 5.0),
            (5.0, nan),
            (nan, 4.0),
            (6.0, 6.0),
            (2.5, 7.0),
        ];
        let obs: Vec<Obs> = rows.iter().map(|(a, b)| Obs::from_columns(*a, *b).unwrap()).collect();
        let t = turnbull(&obs).unwrap();
        assert_eq!(t.held_at_zero, 2);
        assert_eq!((t.probability_se[1], t.probability_se[3]), (0.0, 0.0));
        assert!(t.probability_se.iter().all(|v| v.is_finite()));
    }

    #[test]
    fn overlapping_windows_share_the_innermost_interval() {
        // (0, 2] and (1, 3] overlap in (1, 2]; (4, 5] stands alone.
        let obs = [Obs::Interval(0.0, 2.0), Obs::Interval(1.0, 3.0), Obs::Interval(4.0, 5.0)];
        let t = turnbull(&obs).unwrap();
        assert_eq!((t.lower.clone(), t.upper.clone()), (vec![1.0, 4.0], vec![2.0, 5.0]));
        assert!(!t.lower_closed[0]);
        assert!((t.probability[0] - 2.0 / 3.0).abs() < 1e-9 && (t.probability[1] - 1.0 / 3.0).abs() < 1e-9);
        assert!((t.log_likelihood - 3.0 * (1.0f64 / 3.0).ln() - 2.0 * 2.0f64.ln()).abs() < 1e-9);
    }

    #[test]
    fn censored_ends_reach_the_infinities() {
        let t = turnbull(&[Obs::Left(1.0), Obs::Right(3.0)]).unwrap();
        assert_eq!(t.lower, vec![f64::NEG_INFINITY, 3.0]);
        assert_eq!(t.upper, vec![1.0, f64::INFINITY]);
        assert!(!t.lower_closed[0] && !t.lower_closed[1]);
        assert!((t.probability[0] - 0.5).abs() < 1e-12);
        // A right end equal to an open left end does not meet it.
        let t = turnbull(&[Obs::Interval(1.0, 2.0), Obs::Interval(2.0, 3.0)]).unwrap();
        assert_eq!(t.lower, vec![1.0, 2.0]);
        // A closed (exact) left end meets a right end at the same time.
        let t = turnbull(&[Obs::Interval(1.0, 2.0), Obs::Exact(2.0)]).unwrap();
        assert_eq!((t.lower.clone(), t.upper.clone(), t.probability.clone()), (vec![2.0], vec![2.0], vec![1.0]));
    }

    #[test]
    fn bad_rows_are_refused() {
        assert_eq!(turnbull(&[]), Err(TurnbullError::Empty));
        assert_eq!(turnbull(&[Obs::Exact(1.0), Obs::Interval(3.0, 2.0)]), Err(TurnbullError::BadRow(1)));
        assert_eq!(turnbull(&[Obs::Right(f64::NAN)]), Err(TurnbullError::BadRow(0)));
    }
}

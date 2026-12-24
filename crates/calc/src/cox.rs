//! Cox proportional hazards regression (Origin's `phm_Cox`; `docs/spec/statistics.md` section 52). Breslow's ties,
//! the coefficients, errors, tests and baseline survival were measured in Origin (case file `cox`); Efron's ties,
//! strata, residuals and the proportional-hazards test are not in Origin 2016.
//!
//! The hazard of a case with covariates `x` is `h0(t) exp(x'b)`. With Breslow's handling of tied times, the partial
//! log-likelihood is `sum over failures i of [x_i'b - ln sum_{j: t_j >= t_i} exp(x_j'b)]`. It is maximized by
//! Newton's method from `b = 0` with step halving; the standard errors come from the inverse of the information
//! matrix, the hazard ratios are `exp(b)` with intervals `exp(b -+ z SE)`, and the likelihood-ratio, Wald and score
//! tests of `b = 0` use the chi-square distribution on as many degrees of freedom as covariates. The baseline
//! cumulative hazard is Breslow's `H0(t) = sum over failure times <= t of d / sum_{risk set} exp(x'b)`, and the survival
//! at the covariate means is `exp(-H0(t) exp(mean x'b))`. Checked against an independent numpy/scipy fit in
//! `crates/calc/tests/cox_reference.rs` (made by `tools/cox-ref.py`).
//!
//! **Efron's ties** (T445): at a time with `d` tied failures `D` the risk-set sum `S` is replaced, for `l = 0..d-1`, by
//! `S - (l/d) sum_{j in D} exp(x_j'b)` (and likewise in the gradient and information sums), so the tied failures leave
//! the risk set gradually; the baseline hazard increment is `sum_l 1 / (S - (l/d) sum_D exp(x'b))`. Without ties the
//! two rules agree.
//!
//! **Strata** (T451): with a stratum for each case the risk sets are taken within each stratum only; the partial
//! log-likelihood, its gradient and information are the sums over the strata, the coefficients are shared, and each
//! stratum has its own baseline (a survival curve at the covariate means per stratum).
//!
//! **Residuals and predictions** (T457): the martingale residual of case `i` is `d_i - H0(t_i) exp(x_i'b)` with its
//! stratum's baseline cumulative hazard (at `x = 0`) up to and including `t_i`; the deviance residual is `sign(M)
//! sqrt(-2 (M + d ln(d - M)))`; the Schoenfeld residual of a failure is `x_i` minus the risk-set mean of `x` at its
//! time (Efron: the mean of the `d` stepped means of its tie group). The survival at covariates `x` is the curve at
//! the means raised to `exp((x - mean)'b)`.
//!
//! **Proportional-hazards test** (T458): Grambsch and Therneau's test on the scaled Schoenfeld residuals against `g`,
//! the rank of the failure time among the failures (ties share their mean rank). With `U = sum (g_k - mean g) r_k`
//! over the `d` failures, `V` the covariance of `b` and `S = sum (g_k - mean g)^2`: covariate `j` has `d (V U)_j^2 /
//! (V_jj S)` on 1 degree of freedom, all together `d U' V U / S` on `p`. Other time scales `g` (T503, R's `cox.zph`
//! transforms): `km`, one minus the left-continuous Kaplan-Meier estimate of all the cases (strata pooled, no
//! covariates) just before the failure time; `identity`, the time itself; `log`, its logarithm.

use statrs::distribution::{ChiSquared, ContinuousCDF, Normal};

/// A fitted Cox model.
#[derive(Debug, Clone, PartialEq)]
pub struct Cox {
    pub coefficients: Vec<f64>,
    pub se: Vec<f64>,
    pub z: Vec<f64>,
    pub p: Vec<f64>,
    pub hazard_ratio: Vec<f64>,
    pub hr_low: Vec<f64>,
    pub hr_high: Vec<f64>,
    pub log_likelihood: f64,
    pub log_likelihood_null: f64,
    /// (statistic, p) of the likelihood-ratio, Wald and score tests.
    pub lr: (f64, f64),
    pub wald: (f64, f64),
    pub score: (f64, f64),
    pub n: usize,
    pub events: usize,
    /// Distinct failure times and the survival at the covariate means just after each (the first stratum's).
    pub times: Vec<f64>,
    pub survival: Vec<f64>,
    /// The `(times, survival)` curve of each stratum, in stratum order (one curve without strata; T451).
    pub curves: Vec<(Vec<f64>, Vec<f64>)>,
    /// The covariate means the curves are drawn at (T457).
    pub means: Vec<f64>,
    /// Per case, in input order: martingale and deviance residuals (T457).
    pub martingale: Vec<f64>,
    pub deviance: Vec<f64>,
    /// Per failure, in time order within strata: the case index and its Schoenfeld residuals (one per covariate).
    pub schoenfeld: Vec<(usize, Vec<f64>)>,
    /// The failure time of each Schoenfeld residual (T458).
    pub schoenfeld_times: Vec<f64>,
    /// The covariance of the coefficients, the inverse information (T458).
    pub cov: Vec<Vec<f64>>,
    /// The Kaplan-Meier estimate of all the cases just before each Schoenfeld residual's failure time (T503).
    pub km_before: Vec<f64>,
}

/// The time scale of the proportional-hazards test (T503).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhTransform {
    /// The rank of the failure time among the failures (ties share their mean rank).
    #[default]
    Rank,
    /// One minus the left-continuous Kaplan-Meier estimate (R's default).
    Km,
    /// The failure time.
    Identity,
    /// The logarithm of the failure time.
    Log,
}

/// The proportional-hazards test (T458): `(chi-square, p)` per covariate and for all of them.
#[derive(Debug, Clone, PartialEq)]
pub struct PhTest {
    pub per_covariate: Vec<(f64, f64)>,
    pub global: (f64, f64),
}

impl Cox {
    /// Grambsch and Therneau's proportional-hazards test against the rank of the failure times (T458).
    pub fn ph_test(&self) -> PhTest {
        self.ph_test_with(PhTransform::Rank)
    }

    /// The time scale `g` of each Schoenfeld residual under `transform` (T503).
    pub fn ph_times(&self, transform: PhTransform) -> Vec<f64> {
        let d = self.schoenfeld.len();
        match transform {
            PhTransform::Km => self.km_before.iter().map(|s| 1.0 - s).collect(),
            PhTransform::Identity => self.schoenfeld_times.clone(),
            PhTransform::Log => self.schoenfeld_times.iter().map(|t| t.ln()).collect(),
            PhTransform::Rank => {
                let mut idx: Vec<usize> = (0..d).collect();
                idx.sort_by(|&a, &b| self.schoenfeld_times[a].total_cmp(&self.schoenfeld_times[b]));
                let mut g = vec![0.0; d];
                let mut k = 0;
                while k < d {
                    let mut end = k;
                    while end < d && self.schoenfeld_times[idx[end]] == self.schoenfeld_times[idx[k]] {
                        end += 1;
                    }
                    let rank = (k + end + 1) as f64 / 2.0;
                    for &i in &idx[k..end] {
                        g[i] = rank;
                    }
                    k = end;
                }
                g
            }
        }
    }

    /// [`Cox::ph_test`] on the time scale `transform` (T503).
    pub fn ph_test_with(&self, transform: PhTransform) -> PhTest {
        let p = self.coefficients.len();
        let d = self.schoenfeld.len();
        let g = self.ph_times(transform);
        let mean = g.iter().sum::<f64>() / d as f64;
        let s: f64 = g.iter().map(|v| (v - mean).powi(2)).sum();
        let mut u = vec![0.0; p];
        for ((_, r), gk) in self.schoenfeld.iter().zip(&g) {
            for j in 0..p {
                u[j] += (gk - mean) * r[j];
            }
        }
        let vu: Vec<f64> = (0..p).map(|i| (0..p).map(|j| self.cov[i][j] * u[j]).sum()).collect();
        let df = d as f64;
        let chi = |stat: f64, k: usize| ChiSquared::new(k as f64).map_or(f64::NAN, |c| c.sf(stat.max(0.0)));
        let per_covariate = (0..p)
            .map(|j| {
                let stat = df * vu[j] * vu[j] / (self.cov[j][j] * s);
                (stat, chi(stat, 1))
            })
            .collect();
        let global = df * u.iter().zip(&vu).map(|(a, b)| a * b).sum::<f64>() / s;
        PhTest { per_covariate, global: (global, chi(global, p)) }
    }

    /// The survival curve of each stratum at covariates `x` (T457): the curve at the means to the power `exp((x -
    /// mean)'b)`.
    pub fn survival_at(&self, x: &[f64]) -> Vec<(Vec<f64>, Vec<f64>)> {
        let shift: f64 = x.iter().zip(&self.means).zip(&self.coefficients).map(|((a, m), b)| (a - m) * b).sum();
        let power = shift.exp();
        self.curves.iter().map(|(t, s)| (t.clone(), s.iter().map(|v| v.powf(power)).collect())).collect()
    }
}

/// Why the model could not be fitted.
#[derive(Debug, Clone, PartialEq)]
pub enum CoxError {
    Ragged,
    Missing(usize),
    NoCovariates,
    TooFewEvents(usize),
    /// A covariate (0-based) with the same value in every case.
    Constant(usize),
    BadLevel,
    NoConvergence,
}

impl std::fmt::Display for CoxError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CoxError::Ragged => f.write_str("the covariates, times and censor flags differ in length"),
            CoxError::Missing(r) => write!(f, "row {} has a missing value", r + 1),
            CoxError::NoCovariates => f.write_str("give at least one covariate column"),
            CoxError::TooFewEvents(k) => write!(f, "{k} failures are too few for this model"),
            CoxError::Constant(j) => write!(f, "covariate {} has the same value in every case", j + 1),
            CoxError::BadLevel => f.write_str("the confidence level must lie between 0 and 1"),
            CoxError::NoConvergence => {
                f.write_str("the fit did not converge (a covariate may separate the failures completely)")
            }
        }
    }
}

impl std::error::Error for CoxError {}

/// How tied failure times enter the partial likelihood (T445).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ties {
    /// Every tied failure sees the whole risk set.
    #[default]
    Breslow,
    /// The tied failures leave the risk set in equal steps.
    Efron,
}

/// The partial log-likelihood, its gradient and the information matrix at `b`; `order` sorts the cases by time and
/// `start[k]` is the first sorted index whose time equals that of sorted case `k` (the start of its risk set).
fn evaluate(
    x: &[Vec<f64>],
    failed: &[bool],
    order: &[usize],
    start: &[usize],
    b: &[f64],
    ties: Ties,
) -> (f64, Vec<f64>, Vec<Vec<f64>>) {
    let n = order.len();
    let p = b.len();
    let eta = |c: usize| x[c].iter().zip(b).map(|(a, cc)| a * cc).sum::<f64>();
    // Of the sorted cases from k on: the sum of the weights, and the weighted mean and co-moment about it.
    let mut suffix = vec![Moments::new(p); n + 1];
    for k in (0..n).rev() {
        let mut m = suffix[k + 1].clone();
        m.add(eta(order[k]), &x[order[k]]);
        suffix[k] = m;
    }
    let mut ll = 0.0;
    let mut grad = vec![0.0; p];
    let mut info = vec![vec![0.0; p]; p];
    let mut k = 0;
    while k < n {
        // The cases tied at this time: k..end, the risk set from k on.
        let mut end = k;
        while end < n && start[end] == start[k] {
            end += 1;
        }
        let tied: Vec<usize> = order[k..end].iter().copied().filter(|&c| failed[c]).collect();
        let d = tied.len();
        if d > 0 {
            // The failures' own moments, taken out of the risk set in steps of 1/d under Efron's rule.
            let mut own = Moments::new(p);
            for &c in &tied {
                let row = &x[c];
                ll += eta(c);
                own.add(eta(c), row);
                for i in 0..p {
                    grad[i] += row[i];
                }
            }
            let all = &suffix[k];
            let apart: Vec<f64> = (0..p).map(|i| all.mean[i] - own.mean[i]).collect();
            for l in 0..d {
                let f = if ties == Ties::Efron { l as f64 / d as f64 } else { 0.0 };
                let out = f * own.sum * (own.top - all.top).exp();
                let den = all.sum - out;
                ll -= all.top + den.ln();
                for i in 0..p {
                    grad[i] -= all.mean[i] + out / den * apart[i];
                    for j in 0..p {
                        let co = all.co[i][j]
                            - f * own.co[i][j] * (own.top - all.top).exp()
                            - out * all.sum / den * apart[i] * apart[j];
                        info[i][j] += co / den;
                    }
                }
            }
        }
        k = end;
    }
    (ll, grad, info)
}

/// The sum of weights `exp(x'b)` of some cases, their weighted mean and the co-moment `sum w (x - mean)(x - mean)'`,
/// built a case at a time. The sums are kept in units of the largest weight, `exp(top)`, so that no linear predictor
/// is too large or too small for them. The co-moment is a sum of squares, so it keeps its digits when one case carries almost all the
/// weight (as when the failures are separated); a difference of `sum w x x'` and the squared mean does not.
#[derive(Clone)]
struct Moments {
    top: f64,
    sum: f64,
    mean: Vec<f64>,
    co: Vec<Vec<f64>>,
}

impl Moments {
    fn new(p: usize) -> Self {
        Moments { top: f64::NEG_INFINITY, sum: 0.0, mean: vec![0.0; p], co: vec![vec![0.0; p]; p] }
    }

    fn add(&mut self, eta: f64, row: &[f64]) {
        if eta > self.top {
            let shrink = (self.top - eta).exp();
            self.sum *= shrink;
            self.co.iter_mut().flatten().for_each(|v| *v *= shrink);
            self.top = eta;
        }
        let w = (eta - self.top).exp();
        let sum = self.sum + w;
        if sum == 0.0 {
            return;
        }
        let (part, keep) = (w / sum, self.sum / sum);
        let apart: Vec<f64> = row.iter().zip(&self.mean).map(|(a, m)| a - m).collect();
        for (i, di) in apart.iter().enumerate() {
            self.mean[i] += part * di;
            for (j, dj) in apart.iter().enumerate() {
                self.co[i][j] += w * keep * di * dj;
            }
        }
        self.sum = sum;
    }
}

/// Fits the Cox model to times `t` with covariate rows `x`; `failed[i]` is false for a censored case. Breslow ties.
pub fn cox(x: &[Vec<f64>], t: &[f64], failed: &[bool], confidence: f64) -> Result<Cox, CoxError> {
    cox_with(x, t, failed, confidence, Ties::Breslow)
}

/// [`cox`] with the tie rule `ties` (T445).
pub fn cox_with(x: &[Vec<f64>], t: &[f64], failed: &[bool], confidence: f64, ties: Ties) -> Result<Cox, CoxError> {
    cox_stratified(x, t, failed, &vec![0; t.len()], confidence, ties)
}

/// The sums of [`evaluate`] over the strata.
fn evaluate_all(
    x: &[Vec<f64>],
    failed: &[bool],
    groups: &[(Vec<usize>, Vec<usize>)],
    b: &[f64],
    ties: Ties,
) -> (f64, Vec<f64>, Vec<Vec<f64>>) {
    let p = b.len();
    let (mut ll, mut grad, mut info) = (0.0, vec![0.0; p], vec![vec![0.0; p]; p]);
    for (order, start) in groups {
        let (l, g, h) = evaluate(x, failed, order, start, b, ties);
        ll += l;
        for i in 0..p {
            grad[i] += g[i];
            for j in 0..p {
                info[i][j] += h[i][j];
            }
        }
    }
    (ll, grad, info)
}

/// The inverse of an information matrix, solved in units of its own diagonal, so that a covariate with one value far
/// from the others (whose information is small in units of its whole range) is not taken for a redundant one. `None`
/// when a pivot is not above `floor` (in those units).
fn invert_information(info: &[Vec<f64>], floor: f64) -> Option<Vec<Vec<f64>>> {
    let p = info.len();
    let unit: Vec<f64> = (0..p).map(|i| info[i][i].sqrt()).collect();
    if unit.iter().any(|u| !(*u > 0.0 && u.is_finite())) {
        return None;
    }
    let scaled: Vec<Vec<f64>> =
        info.iter().zip(&unit).map(|(r, u)| r.iter().zip(&unit).map(|(v, w)| v / u / w).collect()).collect();
    let mut inv = vec![vec![0.0; p]; p];
    for c in 0..p {
        let e: Vec<f64> = (0..p).map(|r| f64::from(u8::from(r == c))).collect();
        for (r, v) in solve(&scaled, &e, floor)?.into_iter().enumerate() {
            inv[r][c] = v / unit[r] / unit[c];
        }
    }
    Some(inv)
}

/// Whether the failures are separated: a direction `d` of the coefficients has `d'(x_i - x_j) >= 0` for every failure
/// `i` and every case `j` of its risk set, and `> 0` for one of them. The partial likelihood then rises for ever along
/// `d` and has no maximum; otherwise (and with covariates that are not redundant) it has one, however steep.
///
/// There is no such direction exactly when the differences `v = x_i - x_j` have a positive combination that is 0, that
/// is, when `sum of l_v v = -sum of v` has a solution with `l >= 0`. That is the first phase of a linear program with
/// one row per covariate, solved here by the simplex method with Bland's rule (the columns are the pairs, taken as
/// needed, so that the cost stays that of a few passes over the cases). Where it has no solution the simplex multipliers are a separating direction, and it is checked pair by
/// pair, each against the rounding of its own terms, so the answer does not depend on the covariates' units or on how
/// far out some of their values lie.
fn separated(x: &[Vec<f64>], failed: &[bool], groups: &[(Vec<usize>, Vec<usize>)]) -> bool {
    let p = x[0].len();
    let difference = |i: usize, j: usize| -> Vec<f64> { (0..p).map(|k| x[i][k] - x[j][k]).collect() };
    // A direction and whether `d'v` is above the rounding of its own terms.
    let above = |d: &[f64], v: &[f64]| {
        let (sum, size) = d.iter().zip(v).fold((0.0, 0.0), |(s, m), (a, b)| (s + a * b, m + (a * b).abs()));
        sum > 1e-9 * size
    };
    // The first pair `(i, j)` with `d'(x_i - x_j) > 0`. Only the risk sets whose least `d'x_j` lies below `d'x_i` are
    // gone through.
    let first = |d: &[f64]| -> Option<Vec<f64>> {
        let at: Vec<f64> = x.iter().map(|r| r.iter().zip(d).map(|(a, b)| a * b).sum()).collect();
        for (order, start) in groups {
            let mut least = vec![f64::INFINITY; order.len() + 1];
            for k in (0..order.len()).rev() {
                least[k] = least[k + 1].min(at[order[k]]);
            }
            for k in 0..order.len() {
                let i = order[k];
                if failed[i] && at[i] > least[start[k]] {
                    let found = order[start[k]..].iter().map(|&j| difference(i, j)).find(|v| above(d, v));
                    if found.is_some() {
                        return found;
                    }
                }
            }
        }
        None
    };
    // Minus the sum of all the differences.
    let mut target = vec![0.0; p];
    for (order, start) in groups {
        let mut sums = vec![vec![0.0; p]; order.len() + 1];
        for k in (0..order.len()).rev() {
            sums[k] = sums[k + 1].iter().zip(&x[order[k]]).map(|(s, v)| s + v).collect();
        }
        for k in (0..order.len()).filter(|&k| failed[order[k]]) {
            let count = (order.len() - start[k]) as f64;
            for c in 0..p {
                target[c] += sums[start[k]][c] - count * x[order[k]][c];
            }
        }
    }
    // The basis: each column, its place in Bland's order (the artificial ones last) and its value.
    let artificial = usize::MAX - p;
    let mut basis: Vec<Vec<f64>> =
        (0..p).map(|k| (0..p).map(|r| if r == k { 1f64.copysign(target[k]) } else { 0.0 }).collect()).collect();
    let mut place: Vec<usize> = (0..p).map(|k| artificial + k).collect();
    let mut value: Vec<f64> = target.iter().map(|v| v.abs()).collect();
    let mut y = vec![0.0; p];
    for turn in 0..2000 * p {
        // y' B = the cost of the basis: 1 for an artificial column, 0 for a pair.
        let cost: Vec<f64> = place.iter().map(|&r| f64::from(u8::from(r >= artificial))).collect();
        let Some(multipliers) = solve(&basis, &cost, 0.0) else { break };
        y = multipliers;
        let Some(mut column) = first(&y) else { break };
        // A column's length only rescales its weight in the combination.
        let size = column.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        column.iter_mut().for_each(|v| *v /= size);
        let rows: Vec<Vec<f64>> = (0..p).map(|r| (0..p).map(|k| basis[k][r]).collect()).collect();
        let Some(along) = solve(&rows, &column, 0.0) else { break };
        let big = along.iter().fold(0.0f64, |m, v| m.max(v.abs()));
        let leaving = (0..p)
            .filter(|&k| along[k] > 1e-13 * big)
            .map(|k| (value[k].max(0.0) / along[k], place[k], k))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let Some((step, _, out)) = leaving else { break };
        for k in 0..p {
            value[k] -= step * along[k];
        }
        value[out] = step;
        basis[out] = column;
        place[out] = turn;
    }
    // A separating direction is one some pair goes with and no pair goes against.
    let against: Vec<f64> = y.iter().map(|v| -v).collect();
    y.iter().any(|v| *v != 0.0) && first(&y).is_none() && first(&against).is_some()
}

/// [`eliminate`], then one step of refinement on what the solution leaves over: each component then has its own
/// digits, which the separation test needs where the columns are of very different lengths.
fn solve(a: &[Vec<f64>], b: &[f64], floor: f64) -> Option<Vec<f64>> {
    let z = eliminate(a, b, floor)?;
    let left: Vec<f64> = a.iter().zip(b).map(|(r, v)| v - r.iter().zip(&z).map(|(e, z)| e * z).sum::<f64>()).collect();
    let more = eliminate(a, &left, floor)?;
    Some(z.iter().zip(more).map(|(z, m)| z + m).collect())
}

/// Solves `sum over k of a[i][k] z[k] = b[i]` for `z` by elimination, each row first in units of its largest entry;
/// `None` when a pivot is not above `floor`.
fn eliminate(a: &[Vec<f64>], b: &[f64], floor: f64) -> Option<Vec<f64>> {
    let n = b.len();
    let mut m: Vec<Vec<f64>> = a
        .iter()
        .zip(b)
        .map(|(r, v)| {
            let size = r.iter().fold(0.0f64, |s, v| s.max(v.abs()));
            r.iter().chain([v]).map(|e| e / size).collect()
        })
        .collect();
    for c in 0..n {
        let p = (c..n).max_by(|&i, &j| m[i][c].abs().total_cmp(&m[j][c].abs()))?;
        if !(m[p][c].abs() > floor && m[p][c].is_finite()) {
            return None;
        }
        m.swap(c, p);
        let d = m[c][c];
        for v in &mut m[c] {
            *v /= d;
        }
        let pivot = m[c].clone();
        for (r, row) in m.iter_mut().enumerate() {
            let f = row[c];
            if r != c && f != 0.0 {
                for (v, p) in row.iter_mut().zip(&pivot) {
                    *v -= f * p;
                }
            }
        }
    }
    Some(m.iter().map(|r| r[n]).collect())
}

/// Origin's stopping rule (measured with `phm_Cox`, case file `cox`): Newton's method ends at the first iterate
/// whose deviance `D = -2 ln L` differs from the last one's by less than this times `1 + D`, and every number is
/// taken at that iterate. It can be some 1e-5 (relative) short of the maximum. The application fits with it
/// ([`cox_to_tolerance`]); [`cox`], [`cox_with`] and [`cox_stratified`] go on to the maximum.
pub const ORIGIN_TOLERANCE: f64 = 5e-6;

/// [`cox_with`] with a stratum number for each case (T451): risk sets within strata, one baseline per stratum.
pub fn cox_stratified(
    x: &[Vec<f64>],
    t: &[f64],
    failed: &[bool],
    strata: &[usize],
    confidence: f64,
    ties: Ties,
) -> Result<Cox, CoxError> {
    cox_to_tolerance(x, t, failed, strata, confidence, ties, 0.0)
}

/// [`cox_stratified`] with its own stopping `tolerance` (see [`ORIGIN_TOLERANCE`]); 0 goes on to the maximum.
pub fn cox_to_tolerance(
    x: &[Vec<f64>],
    t: &[f64],
    failed: &[bool],
    strata: &[usize],
    confidence: f64,
    ties: Ties,
    tolerance: f64,
) -> Result<Cox, CoxError> {
    let n = t.len();
    if strata.len() != n {
        return Err(CoxError::Ragged);
    }
    if x.len() != n || failed.len() != n || x.iter().any(|r| r.len() != x.first().map_or(0, Vec::len)) {
        return Err(CoxError::Ragged);
    }
    let p = x.first().map_or(0, Vec::len);
    if p == 0 {
        return Err(CoxError::NoCovariates);
    }
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(CoxError::BadLevel);
    }
    if let Some(r) = (0..n).find(|&r| !t[r].is_finite() || x[r].iter().any(|v| !v.is_finite())) {
        return Err(CoxError::Missing(r));
    }
    let events = failed.iter().filter(|f| **f).count();
    if events == 0 {
        return Err(CoxError::TooFewEvents(events));
    }
    // The likelihood does not change with a shift of a covariate, and its unit only divides the coefficient.
    let (scaled, means, sizes) = crate::util::standard_columns(x);
    if let Some(j) = sizes.iter().position(|v| *v <= 0.0) {
        return Err(CoxError::Constant(j));
    }
    let raw = x;
    let x = &scaled[..];
    // The cases of each stratum sorted by time, and the start of each case's tie group within its stratum.
    let count = strata.iter().copied().max().map_or(0, |m| m + 1);
    let groups: Vec<(Vec<usize>, Vec<usize>)> = (0..count)
        .map(|s| {
            let mut order: Vec<usize> = (0..n).filter(|&c| strata[c] == s).collect();
            order.sort_by(|&a, &b| t[a].total_cmp(&t[b]).then(a.cmp(&b)));
            let mut start = vec![0; order.len()];
            for k in 1..order.len() {
                start[k] = if t[order[k]] == t[order[k - 1]] { start[k - 1] } else { k };
            }
            (order, start)
        })
        .filter(|(order, _)| !order.is_empty())
        .collect();
    if separated(raw, failed, &groups) {
        return Err(CoxError::NoConvergence);
    }
    let zero = vec![0.0; p];
    let (ll0, g0, i0) = evaluate_all(x, failed, &groups, &zero, ties);
    let mut b = zero.clone();
    let (mut ll, mut g, mut info) = (ll0, g0.clone(), i0.clone());
    // The iterate the stopping tolerance names; Newton still goes on, to tell a maximum from separated data.
    let mut settled: Option<(Vec<f64>, f64, Vec<Vec<f64>>)> = None;
    // Redundant covariates leave a pivot of rounding size at b = 0. Later an information matrix may come as close to
    // singular as a steep fit makes it.
    invert_information(&i0, 16.0 * f64::EPSILON * n as f64).ok_or(CoxError::NoConvergence)?;
    for _ in 0..100 {
        // Past the iterate that is reported, a matrix too close to singular to step from only ends the iteration.
        let Some(inv) = invert_information(&info, 0.0) else {
            if settled.is_some() {
                break;
            }
            return Err(CoxError::NoConvergence);
        };
        let step: Vec<f64> = (0..p).map(|i| (0..p).map(|j| inv[i][j] * g[j]).sum()).collect();
        let mut scale = 1.0;
        let mut moved = false;
        let last = ll;
        for _ in 0..40 {
            let cand: Vec<f64> = b.iter().zip(&step).map(|(a, d)| a + scale * d).collect();
            let (lc, gc, ic) = evaluate_all(x, failed, &groups, &cand, ties);
            if lc.is_finite() && lc >= ll - 1e-12 * ll.abs().max(1.0) {
                moved = lc > ll + 1e-15 * ll.abs().max(1.0);
                b = cand;
                ll = lc;
                g = gc;
                info = ic;
                break;
            }
            scale *= 0.5;
        }
        let small = step.iter().map(|v| v.abs()).fold(0.0, f64::max) < 1e-12;
        if settled.is_none() && moved && 2.0 * (ll - last).abs() < tolerance * (1.0 - 2.0 * ll) {
            settled = Some((b.clone(), ll, info.clone()));
        }
        if !moved || small {
            break;
        }
    }
    if b.iter().any(|v| !v.is_finite()) {
        return Err(CoxError::NoConvergence);
    }
    if let Some(at) = settled {
        (b, ll, info) = at;
    }
    let cov = invert_information(&info, 0.0).ok_or(CoxError::NoConvergence)?;
    let se: Vec<f64> = (0..p).map(|i| cov[i][i].max(0.0).sqrt()).collect();
    let nrm = Normal::new(0.0, 1.0).expect("the standard normal");
    let z: Vec<f64> = b.iter().zip(&se).map(|(c, s)| c / s).collect();
    let pv: Vec<f64> = z.iter().map(|v| 2.0 * nrm.sf(v.abs())).collect();
    let zq = nrm.inverse_cdf(0.5 + confidence / 2.0);
    let chi = |s: f64| ChiSquared::new(p as f64).map_or(f64::NAN, |d| d.sf(s.max(0.0)));
    let lr = 2.0 * (ll - ll0);
    let wald: f64 = (0..p).map(|i| (0..p).map(|j| b[i] * info[i][j] * b[j]).sum::<f64>()).sum();
    let inv0 = invert_information(&i0, 0.0).ok_or(CoxError::NoConvergence)?;
    let score: f64 = (0..p).map(|i| (0..p).map(|j| g0[i] * inv0[i][j] * g0[j]).sum::<f64>()).sum();
    // The baseline at the covariate means (Breslow's or Efron's increments), where the scaled covariates are 0.
    let weight = |c: usize| x[c].iter().zip(&b).map(|(a, cc)| a * cc).sum::<f64>().exp();
    let mut curves = Vec::new();
    let mut martingale = vec![0.0; n];
    let mut schoenfeld = Vec::new();
    for (order, _) in &groups {
        let m = order.len();
        let (mut times, mut survival) = (Vec::new(), Vec::new());
        let mut h0 = 0.0;
        let mut k = 0;
        while k < m {
            let tk = t[order[k]];
            let mut end = k;
            let mut d = 0usize;
            let mut tied = 0.0;
            let mut tied_x = vec![0.0; p];
            while end < m && t[order[end]] == tk {
                if failed[order[end]] {
                    d += 1;
                    let w = weight(order[end]);
                    tied += w;
                    for (a, v) in tied_x.iter_mut().zip(&x[order[end]]) {
                        *a += w * v;
                    }
                }
                end += 1;
            }
            if d > 0 {
                let risk: f64 = order[k..].iter().map(|&c| weight(c)).sum();
                let mut risk_x = vec![0.0; p];
                for &c in &order[k..] {
                    let w = weight(c);
                    for (a, v) in risk_x.iter_mut().zip(&x[c]) {
                        *a += w * v;
                    }
                }
                h0 += match ties {
                    Ties::Breslow => d as f64 / risk,
                    Ties::Efron => (0..d).map(|l| 1.0 / (risk - l as f64 / d as f64 * tied)).sum(),
                };
                // The risk-set mean of x at this time (Efron: the mean of the stepped means).
                let mean_x: Vec<f64> = (0..p)
                    .map(|i| match ties {
                        Ties::Breslow => risk_x[i] / risk,
                        Ties::Efron => {
                            (0..d)
                                .map(|l| {
                                    let f = l as f64 / d as f64;
                                    (risk_x[i] - f * tied_x[i]) / (risk - f * tied)
                                })
                                .sum::<f64>()
                                / d as f64
                        }
                    })
                    .collect();
                for &c in &order[k..end] {
                    if failed[c] {
                        schoenfeld.push((c, (0..p).map(|i| (x[c][i] - mean_x[i]) * sizes[i]).collect()));
                    }
                }
                times.push(tk);
                survival.push((-h0).exp());
            }
            // Every case at this time has the cumulative hazard up to and including it.
            for &c in &order[k..end] {
                martingale[c] = f64::from(u8::from(failed[c])) - h0 * weight(c);
            }
            k = end;
        }
        curves.push((times, survival));
    }
    let deviance: Vec<f64> = martingale
        .iter()
        .zip(failed)
        .map(|(mr, f)| {
            let d = f64::from(u8::from(*f));
            let inner = if *f { mr + d * (d - mr).ln() } else { *mr };
            mr.signum() * (-2.0 * inner).max(0.0).sqrt()
        })
        .collect();
    let (times, survival) = curves.first().cloned().unwrap_or_default();
    // Back to the covariates' own units.
    let b: Vec<f64> = b.iter().zip(&sizes).map(|(v, s)| v / s).collect();
    let se: Vec<f64> = se.iter().zip(&sizes).map(|(v, s)| v / s).collect();
    let cov: Vec<Vec<f64>> = (0..p).map(|i| (0..p).map(|j| cov[i][j] / (sizes[i] * sizes[j])).collect()).collect();
    // A ratio beyond the largest double is missing, as in Origin's table (not infinite).
    let ratio = |v: f64| Some(v.exp()).filter(|r| r.is_finite()).unwrap_or(f64::NAN);
    Ok(Cox {
        hazard_ratio: b.iter().map(|v| ratio(*v)).collect(),
        hr_low: b.iter().zip(&se).map(|(c, s)| ratio(c - zq * s)).collect(),
        hr_high: b.iter().zip(&se).map(|(c, s)| ratio(c + zq * s)).collect(),
        coefficients: b,
        se,
        z,
        p: pv,
        log_likelihood: ll,
        log_likelihood_null: ll0,
        lr: (lr, chi(lr)),
        wald: (wald, chi(wald)),
        score: (score, chi(score)),
        n,
        events,
        times,
        survival,
        curves,
        means,
        martingale,
        deviance,
        km_before: {
            // T503: the Kaplan-Meier estimate of all the cases just before each failure's time.
            let km = |at: f64| -> f64 {
                let mut times: Vec<f64> =
                    t.iter().zip(failed).filter(|(ti, f)| **f && **ti < at).map(|(ti, _)| *ti).collect();
                times.sort_by(f64::total_cmp);
                times.dedup();
                times
                    .iter()
                    .map(|&tau| {
                        let at_risk = t.iter().filter(|ti| **ti >= tau).count() as f64;
                        let died = t.iter().zip(failed).filter(|(ti, f)| **f && **ti == tau).count() as f64;
                        1.0 - died / at_risk
                    })
                    .product()
            };
            schoenfeld.iter().map(|(c, _)| km(t[*c])).collect()
        },
        schoenfeld_times: schoenfeld.iter().map(|(c, _)| t[*c]).collect(),
        schoenfeld,
        cov,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ph_test_takes_rs_time_transforms() {
        // T503: failures at 1, 2, 3 and 5; the Kaplan-Meier estimate just before them is 1, 5/6, 4/6 and 4/9
        // (6 at risk at 1, 5 at 2, 3 at 3, 1 at 5).
        let x = vec![vec![0.5], vec![1.2], vec![0.3], vec![2.0], vec![0.7], vec![1.5]];
        let t = [1.0, 2.0, 2.0, 3.0, 4.0, 5.0];
        let failed = [true, true, false, true, false, true];
        let m = cox(&x, &t, &failed, 0.95).unwrap();
        assert_eq!(m.schoenfeld_times, [1.0, 2.0, 3.0, 5.0]);
        let km = m.ph_times(PhTransform::Km);
        for (g, want) in km.iter().zip([0.0, 1.0 / 6.0, 1.0 / 3.0, 5.0 / 9.0]) {
            assert!((g - want).abs() < 1e-12, "{km:?}");
        }
        assert_eq!(m.ph_times(PhTransform::Identity), [1.0, 2.0, 3.0, 5.0]);
        assert_eq!(m.ph_times(PhTransform::Rank), [1.0, 2.0, 3.0, 4.0]);
        assert!((m.ph_times(PhTransform::Log)[3] - 5f64.ln()).abs() < 1e-15);
        // Rank stays the default; the scales give their own statistics.
        assert_eq!(m.ph_test_with(PhTransform::Rank), m.ph_test());
        let (a, b) = (m.ph_test_with(PhTransform::Km).global, m.ph_test_with(PhTransform::Identity).global);
        assert!(a.0.is_finite() && b.0.is_finite() && a.0 != b.0, "{a:?} {b:?}");
    }

    #[test]
    fn a_binary_covariate_without_ties_matches_the_hand_likelihood() {
        // Times 1..6, all failures; group 1 fails first. At b the partial likelihood has a closed form.
        let t = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0];
        let x: Vec<Vec<f64>> = [1.0, 1.0, 0.0, 1.0, 0.0, 0.0].iter().map(|v| vec![*v]).collect();
        let failed = [true; 6];
        let c = cox(&x, &t, &failed, 0.95).unwrap();
        let ll_at = |b: f64| {
            let w: Vec<f64> = x.iter().map(|r| (r[0] * b).exp()).collect();
            (0..6).map(|i| x[i][0] * b - w[i..].iter().sum::<f64>().ln()).sum::<f64>()
        };
        assert!((c.log_likelihood - ll_at(c.coefficients[0])).abs() < 1e-12);
        let h = 1e-5;
        let slope = (ll_at(c.coefficients[0] + h) - ll_at(c.coefficients[0] - h)) / (2.0 * h);
        assert!(slope.abs() < 1e-7, "the maximum: {slope}");
        assert!(c.coefficients[0] > 0.0, "group 1 fails sooner");
        assert!((c.hazard_ratio[0] - c.coefficients[0].exp()).abs() < 1e-15);
        assert_eq!(c.times.len(), 6);
        assert!(c.survival.windows(2).all(|w| w[1] < w[0]));
    }

    #[test]
    fn efron_equals_breslow_without_ties_and_differs_with_them() {
        let t = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let x: Vec<Vec<f64>> = [1.0, 0.0, 1.0, 1.0, 0.0, 0.0, 1.0].iter().map(|v| vec![*v]).collect();
        let failed = [true, true, true, false, true, true, true];
        let a = cox_with(&x, &t, &failed, 0.95, Ties::Breslow).unwrap();
        let b = cox_with(&x, &t, &failed, 0.95, Ties::Efron).unwrap();
        assert!(
            (a.coefficients[0] - b.coefficients[0]).abs() < 1e-12
                && (a.log_likelihood - b.log_likelihood).abs() < 1e-12
        );
        assert!((a.survival[2] - b.survival[2]).abs() < 1e-12);
        // Two failures at the same time: Efron's likelihood is higher at b = 0 (its denominators are smaller).
        let tied = [1.0, 1.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let a = cox_with(&x, &tied, &failed, 0.95, Ties::Breslow).unwrap();
        let b = cox_with(&x, &tied, &failed, 0.95, Ties::Efron).unwrap();
        assert!(b.log_likelihood_null > a.log_likelihood_null);
        // By hand at b = 0: risk sets 7, 5, 4, 2, 1 (the censored 4 leaves no failure); Efron's pair: 7 and 6.
        let breslow0 = -(2.0 * 7f64.ln() + 5f64.ln() + 3f64.ln() + 2f64.ln() + 1f64.ln());
        let efron0 = -(7f64.ln() + 6f64.ln() + 5f64.ln() + 3f64.ln() + 2f64.ln() + 1f64.ln());
        assert!((a.log_likelihood_null - breslow0).abs() < 1e-12, "{}", a.log_likelihood_null);
        assert!((b.log_likelihood_null - efron0).abs() < 1e-12, "{}", b.log_likelihood_null);
    }

    #[test]
    fn one_stratum_is_the_plain_model_and_strata_split_the_risk_sets() {
        let t = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let x: Vec<Vec<f64>> = [1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 1.0].iter().map(|v| vec![*v]).collect();
        let failed = [true, true, true, false, true, true, true, true];
        let plain = cox_with(&x, &t, &failed, 0.95, Ties::Breslow).unwrap();
        let one = cox_stratified(&x, &t, &failed, &[0; 8], 0.95, Ties::Breslow).unwrap();
        assert_eq!(plain, one);
        assert_eq!(plain.curves.len(), 1);
        // Two strata: at b = 0 each failure's risk set counts only its own stratum.
        let strata = [0, 0, 0, 0, 1, 1, 1, 1];
        let s = cox_stratified(&x, &t, &failed, &strata, 0.95, Ties::Breslow).unwrap();
        // Stratum 0 failures at 1, 2, 3 with risk sets 4, 3, 2; stratum 1 at 5, 6, 7, 8 with 4, 3, 2, 1.
        let null = -(4f64.ln() + 3f64.ln() + 2f64.ln() + 4f64.ln() + 3f64.ln() + 2f64.ln() + 1f64.ln());
        assert!((s.log_likelihood_null - null).abs() < 1e-12, "{}", s.log_likelihood_null);
        assert_eq!(s.curves.len(), 2);
        assert_eq!(s.curves[1].0, [5.0, 6.0, 7.0, 8.0]);
        assert!(cox_stratified(&x, &t, &failed, &[0; 3], 0.95, Ties::Breslow).is_err());
    }

    #[test]
    fn residuals_sum_as_they_should_and_curves_follow_the_covariates() {
        let t = [1.0, 2.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
        let x: Vec<Vec<f64>> = [1.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0, 0.0].iter().map(|v| vec![*v]).collect();
        let failed = [true, true, true, false, true, true, false, true];
        for ties in [Ties::Breslow, Ties::Efron] {
            let c = cox_with(&x, &t, &failed, 0.95, ties).unwrap();
            // At the maximum the Schoenfeld residuals sum to the score, 0.
            let s: f64 = c.schoenfeld.iter().map(|(_, r)| r[0]).sum();
            assert!(s.abs() < 1e-8, "{ties:?}: {s}");
            assert_eq!(c.schoenfeld.len(), c.events);
            // With Breslow's baseline the martingale residuals sum to 0 (each increment is d / risk).
            if ties == Ties::Breslow {
                let m: f64 = c.martingale.iter().sum();
                assert!(m.abs() < 1e-12, "{m}");
            }
            assert!(c.deviance.iter().zip(&c.martingale).all(|(d, m)| d.signum() == m.signum() || *m == 0.0));
        }
        let c = cox(&x, &t, &failed, 0.95).unwrap();
        // At the means the curve is the curve; at x = 1 it is the means' curve to exp((1 - mean) b).
        assert_eq!(c.survival_at(&c.means.clone())[0].1, c.survival);
        let one = c.survival_at(&[1.0]);
        let power = ((1.0 - c.means[0]) * c.coefficients[0]).exp();
        assert!((one[0].1[2] - c.survival[2].powf(power)).abs() < 1e-15);
    }

    #[test]
    fn as_few_failures_as_covariates_and_a_far_covariate_value_are_fitted() {
        // One failure whose covariate lies among those still at risk: -2 ln L = 2 ln 3 (Origin 2.1972).
        let x: Vec<Vec<f64>> = [-3.14e-7, -1.22e-6, 1.75e-7, -8.08e-7].iter().map(|v| vec![*v]).collect();
        let c = cox(&x, &[1.0, 0.171, 2.44, 2.0], &[true, false, false, false], 0.95).unwrap();
        assert!((-2.0 * c.log_likelihood - 2.1972).abs() < 5.1e-5, "{}", c.log_likelihood);
        // A value a million times further out than the rest changes nothing about whether there is a maximum.
        let t = [1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let failed = [true, true, false, true, true, false, true, true];
        for far in [1e6, -1e6, 4e9] {
            let x: Vec<Vec<f64>> = [0.3, -1.1, far, 0.8, -0.2, 1.4, -0.6, 0.1].iter().map(|v| vec![*v]).collect();
            let c = cox(&x, &t, &failed, 0.95).unwrap();
            assert!(c.se[0].is_finite() && c.se[0] > 0.0, "{far}: {:?}", c.se);
        }
    }

    #[test]
    fn bad_input_is_refused() {
        // Redundant covariates: the second is twice the first and three more.
        let twice: Vec<Vec<f64>> = [0.3, -1.1, 2.0, 0.8, -0.2, 1.4].iter().map(|v| vec![*v, 2.0 * v + 3.0]).collect();
        assert_eq!(cox(&twice, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[true; 6], 0.95), Err(CoxError::NoConvergence));
        assert_eq!(cox(&[vec![1.0]], &[1.0, 2.0], &[true, true], 0.95), Err(CoxError::Ragged));
        assert_eq!(cox(&[vec![], vec![]], &[1.0, 2.0], &[true, true], 0.95), Err(CoxError::NoCovariates));
        assert_eq!(cox(&[vec![1.0], vec![0.0]], &[1.0, 2.0], &[false, false], 0.95), Err(CoxError::TooFewEvents(0)));
        // One failure, the largest covariate of its risk set: separated.
        assert_eq!(cox(&[vec![1.0], vec![0.0]], &[1.0, 2.0], &[true, false], 0.95), Err(CoxError::NoConvergence));
        // Complete separation: every case with x = 1 fails before every case with x = 0.
        let x: Vec<Vec<f64>> = [1.0, 1.0, 1.0, 0.0, 0.0, 0.0].iter().map(|v| vec![*v]).collect();
        assert_eq!(cox(&x, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[true; 6], 0.95), Err(CoxError::NoConvergence));
    }

    /// Separation is told from a large coefficient by Newton's next step (see [`cox_to_tolerance`]).
    #[test]
    fn separated_failures_are_refused_however_they_separate() {
        let refused = |x: Vec<Vec<f64>>, t: Vec<f64>| {
            let failed = vec![true; t.len()];
            assert_eq!(cox(&x, &t, &failed, 0.95).map(|c| c.coefficients), Err(CoxError::NoConvergence), "{x:?}");
        };
        let column = |v: &[f64]| v.iter().map(|a| vec![*a]).collect::<Vec<_>>();
        let order = |n: usize| (1..=n).map(|k| k as f64).collect::<Vec<_>>();
        for n in [3, 4, 6, 12, 50, 400] {
            // A continuous covariate that falls (and one that rises) as the time grows: complete separation.
            refused(column(&order(n).iter().rev().copied().collect::<Vec<_>>()), order(n));
            refused(column(&order(n)), order(n));
        }
        // One covariate value far out, so that the gaps that separate are a small part of the range.
        refused(column(&[1e6, 5.0, 4.0, 3.0, 2.0, 1.0]), order(6));
        // Every failure has the largest value left in its risk set; the case that does not is censored.
        let x = column(&[1.0, 1.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0]);
        let failed = [true, true, true, false, true, true, true, true];
        assert_eq!(cox(&x, &order(8), &failed, 0.95).map(|c| c.coefficients), Err(CoxError::NoConvergence));
        // Only the sum of two covariates orders the failures.
        let sum = [[9.0, 1.0], [2.0, 7.0], [6.0, 2.0], [1.0, 6.0], [4.0, 2.0], [0.0, 5.0], [3.0, 1.0], [1.0, 2.0]];
        refused(sum.iter().map(|r| r.to_vec()).collect(), order(8));
    }
}

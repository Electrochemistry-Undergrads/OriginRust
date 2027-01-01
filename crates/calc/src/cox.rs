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
//! `crates/calc/tests/it/cox_reference.rs` (made by `tools/cox-ref.py`).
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
//!
//! **Covariates close to redundant** (T830): a year, its square and its cube are no combination of each other, but
//! Newton's method on them loses its digits and can stop far from the maximum. Where one covariate is close to a
//! combination of the others (or the iteration stalls), the model is fitted a second time on columns made orthogonal
//! within the strata ([`basis`]), and that fit is reported when it differs from the first; where neither reaches the
//! maximum the fit is refused. Every other fit is the plain iteration, digit for digit.

mod basis;

use num_bigint::{BigInt, Sign};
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
    /// Set for a fit on orthogonal columns (T830), for the proportional-hazards test.
    orthogonal: Option<Box<basis::Orthogonal>>,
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

    /// The scaled Schoenfeld residuals (T503), one row per failure in the order of `schoenfeld`: for covariate `j`,
    /// `b_j + d (V r)_j` with `d` the number of failures and `r` the failure's Schoenfeld residual. Their least-squares
    /// slope on the time scale is the test's `d (V U)_j` divided by the sum of squares `S` of the time scale (see
    /// [`Cox::ph_test_with`]), so the test's statistic is that slope squared times `S / (d V_jj)`; their mean is the
    /// coefficient.
    pub fn scaled_schoenfeld(&self) -> Vec<Vec<f64>> {
        let p = self.coefficients.len();
        let d = self.schoenfeld.len() as f64;
        let vr: Vec<Vec<f64>> = match &self.orthogonal {
            Some(o) => o.times_covariance(),
            None => self
                .schoenfeld
                .iter()
                .map(|(_, r)| (0..p).map(|j| (0..p).map(|i| self.cov[j][i] * r[i]).sum()).collect())
                .collect(),
        };
        vr.iter().map(|v| (0..p).map(|j| self.coefficients[j] + d * v[j]).collect()).collect()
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
        let mut vu: Vec<f64> = (0..p).map(|i| (0..p).map(|j| self.cov[i][j] * u[j]).sum()).collect();
        let mut uvu: f64 = u.iter().zip(&vu).map(|(a, b)| a * b).sum();
        // With covariates close to redundant the two products cancel; on the orthogonal columns they do not.
        if let Some(o) = &self.orthogonal {
            (vu, uvu) = o.scores(&g, mean);
        }
        let df = d as f64;
        // A statistic that is NaN (a time scale with -inf values) has no probability: not 1, as max(0) would give.
        let chi = |stat: f64, k: usize| {
            if stat.is_nan() {
                return f64::NAN;
            }
            ChiSquared::new(k as f64).map_or(f64::NAN, |c| c.sf(stat.max(0.0)))
        };
        let per_covariate = (0..p)
            .map(|j| {
                let stat = df * vu[j] * vu[j] / (self.cov[j][j] * s);
                (stat, chi(stat, 1))
            })
            .collect();
        let global = df * uvu / s;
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

/// The least-squares line `(slope, intercept)` of the values `s` on the time scale `g` (T503), or `None` with fewer than
/// two failures, a time scale without spread, or a value that is not finite (a time of 0 or less on the log scale gives
/// -inf or NaN, which has no line).
pub fn least_squares_line(g: &[f64], s: &[f64]) -> Option<(f64, f64)> {
    if g.len() < 2 || g.len() != s.len() || !g.iter().chain(s).all(|v| v.is_finite()) {
        return None;
    }
    if crate::util::spread(g) == 0.0 {
        return None;
    }
    let n = g.len() as f64;
    let (mean_g, mean_s) = (g.iter().sum::<f64>() / n, s.iter().sum::<f64>() / n);
    let sxx: f64 = g.iter().map(|v| (v - mean_g).powi(2)).sum();
    let sxy: f64 = g.iter().zip(s).map(|(a, b)| (a - mean_g) * (b - mean_s)).sum();
    let slope = sxy / sxx;
    let intercept = mean_s - slope * mean_g;
    (slope.is_finite() && intercept.is_finite()).then_some((slope, intercept))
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
    /// The covariates are redundant, or so nearly that the fit cannot be trusted (T830).
    Redundant,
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
            CoxError::Redundant => f.write_str(
                "a covariate is constant among the cases at risk, or it is (very nearly) a combination of the others: \
                 leave one out, or for large values such as years or dates subtract a constant first and use powers of \
                 the centred values",
            ),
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

/// The cases of the strata, one stratum after the other and each sorted by time, so that the risk set of a failure is
/// the rest of its stratum from its run of equal times on.
struct RiskSets {
    p: usize,
    /// The case at each sorted place.
    cases: Vec<usize>,
    /// The covariates at the sorted places, row after row.
    rows: Vec<f64>,
    failed: Vec<bool>,
    /// The runs of equal times of each stratum.
    strata: Vec<Vec<Run>>,
}

/// The sorted places `from..to` of the cases with one time in one stratum.
struct Run {
    from: usize,
    to: usize,
    failures: usize,
}

impl RiskSets {
    /// From the sorted cases of each stratum with the start of each case's run (places within the stratum).
    fn new(x: &[Vec<f64>], failed: &[bool], groups: &[(Vec<usize>, Vec<usize>)]) -> Self {
        let cases: Vec<usize> = groups.iter().flat_map(|(order, _)| order).copied().collect();
        let failed: Vec<bool> = cases.iter().map(|&c| failed[c]).collect();
        let mut from = 0;
        let mut strata = Vec::with_capacity(groups.len());
        for (_, start) in groups {
            let mut runs = Vec::new();
            for run in start.chunk_by(|a, b| a == b) {
                let to = from + run.len();
                runs.push(Run { from, to, failures: failed[from..to].iter().filter(|f| **f).count() });
                from = to;
            }
            strata.push(runs);
        }
        RiskSets { p: x[0].len(), rows: cases.iter().flat_map(|&c| &x[c]).copied().collect(), cases, failed, strata }
    }

    fn row(&self, k: usize) -> &[f64] {
        &self.rows[k * self.p..(k + 1) * self.p]
    }

    /// The linear predictor `x'b` at each sorted place.
    fn predictors(&self, b: &[f64]) -> Vec<f64> {
        self.rows.chunks_exact(self.p).map(|r| r.iter().zip(b).map(|(a, c)| a * c).sum()).collect()
    }

    /// The sorted places of the failures of a run.
    fn failures<'a>(&'a self, run: &Run) -> impl Iterator<Item = usize> + 'a {
        (run.from..run.to).filter(|&k| self.failed[k])
    }

    /// The partial log-likelihood, its gradient and the information matrix at `b`, summed over the strata. The moments
    /// of the risk sets grow from the last time back, a case at a time, so the cost is one step per case and one per
    /// failure. `kept` is room for them, used again from call to call.
    fn evaluate(&self, b: &[f64], ties: Ties, kept: &mut Vec<f64>) -> (f64, Vec<f64>, Vec<Vec<f64>>) {
        let p = self.p;
        let eta = self.predictors(b);
        let (mut ll, mut grad, mut info) = (0.0, vec![0.0; p], vec![vec![0.0; p]; p]);
        // The sums of one stratum.
        let (mut stratum_grad, mut stratum_info) = (vec![0.0; p], vec![0.0; p * p]);
        let (mut all, mut own, mut apart) = (Moments::new(p), Moments::new(p), vec![0.0; p]);
        for runs in &self.strata {
            // The moments of the risk set of each run with a failure, the last run first.
            kept.clear();
            all.clear();
            for run in runs.iter().rev() {
                for k in (run.from..run.to).rev() {
                    all.add(eta[k], self.row(k));
                }
                if run.failures > 0 {
                    kept.extend([all.top, all.sum]);
                    kept.extend(&all.mean);
                    kept.extend(&all.co);
                }
            }
            let mut stratum_ll = 0.0;
            stratum_grad.fill(0.0);
            stratum_info.fill(0.0);
            for (run, set) in runs.iter().filter(|r| r.failures > 0).zip(kept.chunks_exact(2 + p + p * p).rev()) {
                let (top, sum, (mean, co)) = (set[0], set[1], set[2..].split_at(p));
                // The failures' own moments, taken out of the risk set in steps of 1/d under Efron's rule.
                own.clear();
                for k in self.failures(run) {
                    stratum_ll += eta[k];
                    own.add(eta[k], self.row(k));
                    for (g, v) in stratum_grad.iter_mut().zip(self.row(k)) {
                        *g += v;
                    }
                }
                for ((a, m), o) in apart.iter_mut().zip(mean).zip(&own.mean) {
                    *a = m - o;
                }
                let unit = (own.top - top).exp();
                let d = run.failures;
                for l in 0..d {
                    let f = if ties == Ties::Efron { l as f64 / d as f64 } else { 0.0 };
                    let out = f * own.sum * unit;
                    let den = sum - out;
                    stratum_ll -= top + den.ln();
                    for i in 0..p {
                        stratum_grad[i] -= mean[i] + out / den * apart[i];
                        for j in 0..p {
                            let ij = i * p + j;
                            let co = co[ij] - f * own.co[ij] * unit - out * sum / den * apart[i] * apart[j];
                            stratum_info[ij] += co / den;
                        }
                    }
                }
            }
            ll += stratum_ll;
            for i in 0..p {
                grad[i] += stratum_grad[i];
                for j in 0..p {
                    info[i][j] += stratum_info[i * p + j];
                }
            }
        }
        (ll, grad, info)
    }
}

/// The sum of weights `exp(x'b)` of some cases, their weighted mean and the co-moment `sum w (x - mean)(x - mean)'`,
/// built a case at a time. The sums are kept in units of the largest weight, `exp(top)`, so that no linear predictor
/// is too large or too small for them. The co-moment is a sum of squares, so it keeps its digits when one case carries almost all the
/// weight (as when the failures are separated); a difference of `sum w x x'` and the squared mean does not.
struct Moments {
    top: f64,
    sum: f64,
    mean: Vec<f64>,
    /// Row after row.
    co: Vec<f64>,
    /// The case's distance from the mean, kept here so that a step needs no memory of its own.
    apart: Vec<f64>,
}

impl Moments {
    fn new(p: usize) -> Self {
        Moments { top: f64::NEG_INFINITY, sum: 0.0, mean: vec![0.0; p], co: vec![0.0; p * p], apart: vec![0.0; p] }
    }

    /// Back to no case.
    fn clear(&mut self) {
        self.top = f64::NEG_INFINITY;
        self.sum = 0.0;
        self.mean.fill(0.0);
        self.co.fill(0.0);
    }

    fn add(&mut self, eta: f64, row: &[f64]) {
        if eta > self.top {
            let shrink = (self.top - eta).exp();
            self.sum *= shrink;
            self.co.iter_mut().for_each(|v| *v *= shrink);
            self.top = eta;
        }
        let w = (eta - self.top).exp();
        let sum = self.sum + w;
        if sum == 0.0 {
            return;
        }
        let (part, keep) = (w / sum, self.sum / sum);
        for ((d, a), m) in self.apart.iter_mut().zip(row).zip(&mut self.mean) {
            *d = a - *m;
            *m += part * *d;
        }
        for (di, co) in self.apart.iter().zip(self.co.chunks_exact_mut(self.apart.len())) {
            for (dj, v) in self.apart.iter().zip(co) {
                *v += w * keep * di * dj;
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

/// The covariates made orthogonal within the strata, or `None` when one of them is a linear combination of the others
/// as far as the stored values can tell: what is left of it, case by case, is no more than their rounding. [`invert_information`] alone lets such a remainder
/// pass beside a third covariate, and a bound on the information matrix that would not also refuses covariates that are
/// only close to each other (a start and an end time), the more so the more cases there are.
///
/// The combination is found by Gram-Schmidt on the columns `scaled` (values over `sizes`) about their stratum means,
/// the column with the largest share left first; what is left is then worked out from the columns themselves.
///
/// The result is the weights of each orthogonal column (of unit length) on the scaled ones, and the smallest share
/// left of any column, 1 for covariates that are orthogonal as they are.
pub(crate) fn orthogonal_weights(
    x: &[Vec<f64>],
    scaled: &[Vec<f64>],
    sizes: &[f64],
    groups: &[(Vec<usize>, Vec<usize>)],
) -> Option<(Vec<Vec<f64>>, f64)> {
    let p = sizes.len();
    let cases: Vec<usize> = groups.iter().flat_map(|(order, _)| order).copied().collect();
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let take = |v: &mut [f64], f: f64, from: &[f64]| v.iter_mut().zip(from).for_each(|(v, q)| *v -= f * q);
    // The combination of the columns with the weights `w`, about its stratum means (twice, for the digits).
    let combine = |w: &[f64]| {
        let mut v: Vec<f64> = cases.iter().map(|&c| dot(&scaled[c], w)).collect();
        let mut rest = v.as_mut_slice();
        for (order, _) in groups {
            let (part, after) = rest.split_at_mut(order.len());
            for _ in 0..2 {
                let mean = part.iter().sum::<f64>() / part.len() as f64;
                part.iter_mut().for_each(|v| *v -= mean);
            }
            rest = after;
        }
        v
    };
    // Each column as what is left of it and the weights that give that.
    let mut left: Vec<(Vec<f64>, Vec<f64>, f64)> = (0..p)
        .map(|j| {
            let w: Vec<f64> = (0..p).map(|k| f64::from(u8::from(k == j))).collect();
            let v = combine(&w);
            let length = dot(&v, &v).sqrt();
            (v, w, length)
        })
        .collect();
    let mut basis: Vec<(Vec<f64>, Vec<f64>)> = Vec::with_capacity(p);
    let share = |c: &(Vec<f64>, Vec<f64>, f64)| dot(&c.0, &c.0).sqrt() / c.2;
    let mut least = 1.0f64;
    while let Some(at) = (0..left.len()).max_by(|&a, &b| share(&left[a]).total_cmp(&share(&left[b]))) {
        let (mut v, mut w, whole) = left.swap_remove(at);
        for (q, of) in &basis {
            let along = dot(&v, q);
            take(&mut w, along, of);
            take(&mut v, along, q);
        }
        let mut v = combine(&w);
        // What rounding the stored values, and working with them, can leave.
        let noise: f64 = cases
            .iter()
            .map(|&c| {
                let size = (0..p).map(|k| w[k].abs() * (x[c][k].abs() / sizes[k] + scaled[c][k].abs())).sum::<f64>();
                (f64::EPSILON * size).powi(2)
            })
            .sum::<f64>()
            .sqrt();
        let length = dot(&v, &v).sqrt();
        if !(length > 4.0 * noise && length.is_finite()) {
            return None;
        }
        least = least.min(length / whole);
        v.iter_mut().chain(&mut w).for_each(|a| *a /= length);
        for (other, weights, _) in &mut left {
            let along = dot(other, &v);
            take(other, along, &v);
            take(weights, along, &w);
        }
        basis.push((v, w));
    }
    Some((basis.into_iter().map(|(_, w)| w).collect(), least))
}

/// The covariates as whole numbers, each column in units of the last decimal place any of its values needs. A value is
/// taken as the shortest decimal that reads back to it, so that ties which hold in the numbers as written
/// (`0.3 = 3 * 0.1`) hold here. A column's unit only divides its coefficient, so separation is the same.
fn whole_numbers(x: &[Vec<f64>]) -> Vec<Vec<BigInt>> {
    // Each value as `digits * 10^power`.
    let decimal = |v: f64| -> (i64, i32) {
        let text = format!("{v:e}");
        let (mantissa, power) = text.split_once('e').expect("a finite number in e notation");
        let places = mantissa.split_once('.').map_or(0, |(_, after)| after.len());
        let digits = mantissa.replace('.', "").parse().expect("at most 17 digits");
        (digits, power.parse::<i32>().expect("an exponent") - places as i32)
    };
    let parts: Vec<Vec<(i64, i32)>> = x.iter().map(|r| r.iter().map(|v| decimal(*v)).collect()).collect();
    let least: Vec<i32> = (0..x[0].len())
        .map(|k| parts.iter().map(|r| r[k]).filter(|v| v.0 != 0).map(|v| v.1).min().unwrap_or(0))
        .collect();
    parts
        .iter()
        .map(|r| {
            r.iter()
                .zip(&least)
                .map(|(&(digits, power), &unit)| {
                    let shift = if digits == 0 { 0 } else { (power - unit) as u32 };
                    BigInt::from(digits) * BigInt::from(10).pow(shift)
                })
                .collect()
        })
        .collect()
}

/// Whether the failures are separated: a direction `d` of the coefficients has `d'(x_i - x_j) >= 0` for every failure
/// `i` and every case `j` of its risk set, and `> 0` for one of them. The partial likelihood then rises for ever along
/// `d` and has no maximum; otherwise (and with covariates that are not redundant) it has one, however steep.
///
/// There is no such direction exactly when the differences `v = x_i - x_j` have a positive combination that is 0, that
/// is, when `sum of l_v v = -sum of v` has a solution with `l >= 0`. That is the first phase of a linear program with
/// one row per covariate, solved here by the simplex method in whole numbers (Edmonds' integer pivoting), so that no
/// rounding enters. The columns are the pairs, taken as needed: the one furthest along the multipliers, and after a
/// step of length 0 the first one in a fixed order (Bland's rule), which cannot go round in a circle.
fn separated(x: &[Vec<f64>], failed: &[bool], groups: &[(Vec<usize>, Vec<usize>)]) -> bool {
    let p = x[0].len();
    let x = whole_numbers(x);
    let dot = |a: &[BigInt], b: &[BigInt]| a.iter().zip(b).map(|(a, b)| a * b).sum::<BigInt>();
    // Minus the sum of all the differences.
    let mut target = vec![BigInt::ZERO; p];
    for (order, start) in groups {
        let mut sums = vec![vec![BigInt::ZERO; p]; order.len() + 1];
        for k in (0..order.len()).rev() {
            sums[k] = sums[k + 1].iter().zip(&x[order[k]]).map(|(s, v)| s + v).collect();
        }
        for k in (0..order.len()).filter(|&k| failed[order[k]]) {
            let count = BigInt::from(order.len() - start[k]);
            for c in 0..p {
                target[c] += &sums[start[k]][c] - &count * &x[order[k]][c];
            }
        }
    }
    // The basis: `inverse` is `q` times its inverse and `value` is `q` times the basic variables, all whole numbers. A
    // column is named by its place (stratum, failure, case) for Bland's rule, the artificial ones last.
    let mut q = BigInt::from(1);
    let mut inverse: Vec<Vec<BigInt>> = (0..p)
        .map(|r| {
            let sign = if target[r].sign() == Sign::Minus { -1 } else { 1 };
            (0..p).map(|c| if r == c { BigInt::from(sign) } else { BigInt::ZERO }).collect()
        })
        .collect();
    let mut value: Vec<BigInt> = target.iter().map(|v| BigInt::from(v.magnitude().clone())).collect();
    let mut basis: Vec<(usize, usize, usize)> = (0..p).map(|k| (usize::MAX, k, 0)).collect();
    let mut bland = false;
    loop {
        let artificial: Vec<usize> = (0..p).filter(|&r| basis[r].0 == usize::MAX).collect();
        if artificial.iter().all(|&r| value[r] == BigInt::ZERO) {
            return false;
        }
        // The multipliers (times `q`), and `y'x` of each case.
        let y: Vec<BigInt> = (0..p).map(|c| artificial.iter().map(|&r| &inverse[r][c]).sum()).collect();
        let at: Vec<BigInt> = x.iter().map(|r| dot(r, &y)).collect();
        // A pair with `y'(x_i - x_j) > 0`, as (gain, name, i, j).
        let mut enter: Option<(BigInt, (usize, usize, usize), usize, usize)> = None;
        'strata: for (g, (order, start)) in groups.iter().enumerate() {
            // The position of the least `y'x` from each position on.
            let mut least = vec![order.len() - 1; order.len()];
            for k in (0..order.len() - 1).rev() {
                least[k] = if at[order[k]] < at[order[least[k + 1]]] { k } else { least[k + 1] };
            }
            for k in (0..order.len()).filter(|&k| failed[order[k]]) {
                let i = order[k];
                let low = least[start[k]];
                if at[i] <= at[order[low]] {
                    continue;
                }
                let m =
                    if bland { (start[k]..order.len()).find(|&m| at[order[m]] < at[i]).unwrap_or(low) } else { low };
                let gain = &at[i] - &at[order[m]];
                if enter.as_ref().is_none_or(|e| gain > e.0) {
                    enter = Some((gain, (g, k, m), i, order[m]));
                }
                if bland {
                    break 'strata;
                }
            }
        }
        // No pair goes along the multipliers while the artificial part is above 0: no solution, so `-y` separates.
        let Some((_, name, i, j)) = enter else { return true };
        let column: Vec<BigInt> = x[i].iter().zip(&x[j]).map(|(a, b)| a - b).collect();
        let along: Vec<BigInt> = inverse.iter().map(|r| dot(r, &column)).collect();
        let out = (0..p)
            .filter(|&r| along[r].sign() == Sign::Plus)
            .min_by(|&a, &b| (&value[a] * &along[b]).cmp(&(&value[b] * &along[a])).then(basis[a].cmp(&basis[b])))
            .expect("the artificial part is bounded below, so some row limits the step");
        bland = value[out] == BigInt::ZERO;
        let (pivot_row, pivot_value) = (inverse[out].clone(), value[out].clone());
        for r in (0..p).filter(|&r| r != out) {
            inverse[r] =
                inverse[r].iter().zip(&pivot_row).map(|(a, b)| (&along[out] * a - &along[r] * b) / &q).collect();
            value[r] = (&along[out] * &value[r] - &along[r] * &pivot_value) / &q;
        }
        q.clone_from(&along[out]);
        basis[out] = name;
    }
}

/// The Kaplan-Meier estimate of all the cases just before each case's time (T503), in one pass over the sorted times.
fn km_before_each(t: &[f64], failed: &[bool]) -> Vec<f64> {
    let mut order: Vec<usize> = (0..t.len()).collect();
    order.sort_by(|&a, &b| t[a].total_cmp(&t[b]));
    let mut before = vec![1.0; t.len()];
    let (mut survival, mut at_risk) = (1.0, t.len());
    for run in order.chunk_by(|&a, &b| t[a] == t[b]) {
        run.iter().for_each(|&c| before[c] = survival);
        let died = run.iter().filter(|&&c| failed[c]).count();
        survival *= 1.0 - died as f64 / at_risk as f64;
        at_risk -= run.len();
    }
    before
}

/// [`eliminate`], then one step of refinement on what the solution leaves over: each component then has its own
/// digits, also where the columns are of very different lengths.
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

/// What Newton's method ends with.
struct Iterated {
    b: Vec<f64>,
    ll: f64,
    info: Vec<Vec<f64>>,
    /// Whether the run ended at an answer: at the maximum (one more step promises next to nothing), or at the iterate the
    /// stopping tolerance settled on (Origin's rule, which stops a little short of the maximum by design).
    reached: bool,
}

/// The pivot, in units of the diagonal, that the information of a fit must keep for the fit to be trusted (T830; Argos's
/// choice, not measured). A pivot of 1e-9 leaves a covariate about 3e-5 of its length beyond the others. On 6000 random
/// sets with far values beside near copies, run on to the maximum, the standard errors were right to 9 % or better down
/// to it and up to 16 % off below it; a floor of 1e-6 refused 176 of these fits, 150 of them right to 1 %.
const TRUSTED_PIVOT: f64 = 1e-9;

/// Whether the iterate of a run is an answer (T830): the run ended at the maximum or where its stopping tolerance settled,
/// and the information there is not singular. A run that stalls short of both, as a far value beside near copies can
/// make Newton's method do, is not.
fn trusted(at: &Iterated) -> bool {
    at.reached && invert_information(&at.info, TRUSTED_PIVOT).is_some()
}

/// Twice the gain in likelihood that one more step promises, `g' I^-1 g`: the gradient in units of the information.
/// Infinite where the information cannot be inverted.
fn promised(info: &[Vec<f64>], g: &[f64]) -> f64 {
    invert_information(info, 0.0).map_or(f64::INFINITY, |inv| {
        let twice: f64 =
            g.iter().zip(&inv).map(|(a, row)| row.iter().zip(g).map(|(v, b)| a * v * b).sum::<f64>()).sum();
        twice.abs()
    })
}

/// Newton's method from 0 with step halving, where the likelihood, its gradient and information are `start`. `None`
/// when there is no iterate to report.
fn newton(sets: &RiskSets, ties: Ties, tolerance: f64, start: &(f64, Vec<f64>, Vec<Vec<f64>>)) -> Option<Iterated> {
    let p = sets.p;
    let mut kept = Vec::new();
    let mut b = vec![0.0; p];
    let (mut ll, mut g, mut info) = start.clone();
    // The iterate the stopping tolerance names; Newton still goes on, to tell a maximum from separated data.
    let mut settled: Option<(Vec<f64>, f64, Vec<Vec<f64>>)> = None;
    for _ in 0..100 {
        // Past the iterate that is reported, a matrix too close to singular to step from only ends the iteration.
        let Some(inv) = invert_information(&info, 0.0) else {
            if settled.is_some() {
                break;
            }
            return None;
        };
        let step: Vec<f64> = (0..p).map(|i| (0..p).map(|j| inv[i][j] * g[j]).sum()).collect();
        let mut scale = 1.0;
        let mut moved = false;
        let last = ll;
        for _ in 0..40 {
            let cand: Vec<f64> = b.iter().zip(&step).map(|(a, d)| a + scale * d).collect();
            let (lc, gc, ic) = sets.evaluate(&cand, ties, &mut kept);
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
        // The rule sees only the step just taken, which may gain next to nothing far from the maximum, most of all when
        // the halving cut it short: the next one must not promise more than the rule lets go either (T830; Argos's
        // choice, not measured; at half of this limit a measured case would leave Origin's numbers).
        let little = tolerance * (1.0 - 2.0 * ll);
        if settled.is_none() && moved && 2.0 * (ll - last).abs() < little && promised(&info, &g) <= little {
            settled = Some((b.clone(), ll, info.clone()));
        }
        if !moved || small {
            break;
        }
    }
    if b.iter().any(|v| !v.is_finite()) {
        return None;
    }
    let reached = settled.is_some() || promised(&info, &g) < 1e-8;
    if let Some(at) = settled {
        (b, ll, info) = at;
    }
    Some(Iterated { b, ll, info, reached })
}

/// A fit in the units of the scaled covariates, from which the report is made.
struct Solution {
    b: Vec<f64>,
    cov: Vec<Vec<f64>>,
    ll: f64,
    ll0: f64,
    wald: f64,
    score: f64,
    /// The linear predictor `x'b` at each sorted place, 0 at the covariate means but for its stratum's `offsets`.
    eta: Vec<f64>,
    /// Per stratum, what `eta` leaves out of the predictor (empty: nothing).
    offsets: Vec<f64>,
}

/// The Wald and score statistics of an iterate (both the same in any basis of the covariates).
fn wald_and_score(at: &Iterated, start: &(f64, Vec<f64>, Vec<Vec<f64>>)) -> Option<(f64, f64)> {
    let p = at.b.len();
    let form = |a: &[f64], m: &[Vec<f64>]| (0..p).map(|i| (0..p).map(|j| a[i] * m[i][j] * a[j]).sum::<f64>()).sum();
    Some((form(&at.b, &at.info), form(&start.1, &invert_information(&start.2, 0.0)?)))
}

/// The baseline of each stratum at the covariate means (Breslow's or Efron's increments), the martingale residuals in
/// input order and the Schoenfeld residuals in units of the columns of `sets` times `sizes`, at the linear predictors
/// `eta` of the sorted places, to which each stratum's `offsets` are still to be added (empty: nothing).
struct Baseline {
    curves: Vec<(Vec<f64>, Vec<f64>)>,
    martingale: Vec<f64>,
    schoenfeld: Vec<(usize, Vec<f64>)>,
}

fn baseline(sets: &RiskSets, eta: &[f64], offsets: &[f64], sizes: &[f64], t: &[f64], ties: Ties) -> Baseline {
    let p = sets.p;
    // A stratum far from the means of all cases has predictors whose exponential no double holds (T830). Where all of
    // a stratum's are so far, and close to each other, its weights are taken about its largest one, `shift`, which only
    // the survival at the means has to know.
    let mut weight = vec![0.0; eta.len()];
    let mut shifts = Vec::with_capacity(sets.strata.len());
    for runs in &sets.strata {
        let (Some(first), Some(last)) = (runs.first(), runs.last()) else {
            shifts.push(0.0);
            continue;
        };
        let at = first.from..last.to;
        let top = eta[at.clone()].iter().copied().fold(f64::NEG_INFINITY, f64::max);
        let low = eta[at.clone()].iter().copied().fold(f64::INFINITY, f64::min);
        let shift = if (low > 500.0 || top < -500.0) && top - low < 500.0 { top } else { 0.0 };
        for k in at {
            weight[k] = (eta[k] - shift).exp();
        }
        shifts.push(shift);
    }
    let mut curves = Vec::with_capacity(sets.strata.len());
    let mut martingale = vec![0.0; t.len()];
    let mut schoenfeld = Vec::new();
    let mut kept = Vec::new();
    let (mut tied_x, mut risk_x) = (vec![0.0; p], vec![0.0; p]);
    for (s, (runs, shift)) in sets.strata.iter().zip(shifts).enumerate() {
        // The baseline at `x = 0` of the weights used here, taken to the covariate means.
        let to_means = (-(shift + offsets.get(s).copied().unwrap_or(0.0))).exp();
        // The sums of `w` and `w x` over the risk set of each run with a failure, grown from the last time back.
        kept.clear();
        risk_x.fill(0.0);
        let mut risk = 0.0;
        for run in runs.iter().rev() {
            for k in (run.from..run.to).rev() {
                risk += weight[k];
                for (a, v) in risk_x.iter_mut().zip(sets.row(k)) {
                    *a += weight[k] * v;
                }
            }
            if run.failures > 0 {
                kept.push(risk);
                kept.extend(&risk_x);
            }
        }
        let mut risk_sets = kept.chunks_exact(1 + p).rev();
        let (mut times, mut survival) = (Vec::new(), Vec::new());
        let mut h0 = 0.0;
        for run in runs {
            let d = run.failures;
            if d > 0 {
                let set = risk_sets.next().expect("a risk set for each run with a failure");
                let (risk, risk_x) = (set[0], &set[1..]);
                let mut tied = 0.0;
                tied_x.fill(0.0);
                for k in sets.failures(run) {
                    tied += weight[k];
                    for (a, v) in tied_x.iter_mut().zip(sets.row(k)) {
                        *a += weight[k] * v;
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
                for k in sets.failures(run) {
                    let row = sets.row(k);
                    schoenfeld.push((sets.cases[k], (0..p).map(|i| (row[i] - mean_x[i]) * sizes[i]).collect()));
                }
                times.push(t[sets.cases[run.from]]);
                survival.push((-h0 * to_means).exp());
            }
            // Every case at this time has the cumulative hazard up to and including it.
            for k in run.from..run.to {
                martingale[sets.cases[k]] = f64::from(u8::from(sets.failed[k])) - h0 * weight[k];
            }
        }
        curves.push((times, survival));
    }
    Baseline { curves, martingale, schoenfeld }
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
    // The cases of each stratum sorted by time, and the start of each case's tie group within its stratum.
    let mut order: Vec<usize> = (0..n).collect();
    order.sort_by(|&a, &b| strata[a].cmp(&strata[b]).then(t[a].total_cmp(&t[b])).then(a.cmp(&b)));
    let groups: Vec<(Vec<usize>, Vec<usize>)> = order
        .chunk_by(|&a, &b| strata[a] == strata[b])
        .map(|order| {
            let mut start = vec![0; order.len()];
            for k in 1..order.len() {
                start[k] = if t[order[k]] == t[order[k - 1]] { start[k - 1] } else { k };
            }
            (order.to_vec(), start)
        })
        .collect();
    if separated(x, failed, &groups) {
        return Err(CoxError::NoConvergence);
    }
    let sets = RiskSets::new(&scaled, failed, &groups);
    let mut kept = Vec::new();
    let zero = sets.evaluate(&vec![0.0; p], ties, &mut kept);
    // Redundant covariates leave a pivot of rounding size at b = 0. Later an information matrix may come as close to
    // singular as a steep fit makes it.
    invert_information(&zero.2, 16.0 * f64::EPSILON * n as f64).ok_or(CoxError::Redundant)?;
    let (weights, least) = orthogonal_weights(x, &scaled, &sizes, &groups).ok_or(CoxError::Redundant)?;
    let at = newton(&sets, ties, tolerance, &zero);
    // An iterate that is not trusted is no answer on its own (T830); the fit on orthogonal columns may still be.
    let untrusted = at.as_ref().is_some_and(|a| !trusted(a));
    let plain = at.and_then(|at| {
        let (wald, score) = wald_and_score(&at, &zero)?;
        let cov = invert_information(&at.info, 0.0)?;
        // A variance that is not positive gives no standard error (`max(0)` would print 0): no answer either.
        if (0..p).any(|i| !(cov[i][i] > 0.0 && cov[i][i].is_finite())) {
            return None;
        }
        let eta = sets.predictors(&at.b);
        Some(Solution { b: at.b, cov, ll: at.ll, ll0: zero.0, wald, score, eta, offsets: Vec::new() })
    });
    let report = |solution: &Solution| report(solution, &sets, x, t, failed, &means, &sizes, confidence, ties);
    // Close to redundant, Newton's method loses digits: fit again on orthogonal columns (T830).
    let close = p > 1 && least < basis::CLOSE;
    let plain = plain.map(|s| report(&s));
    // No covariate is close to the others and there is an iterate to trust: it stands as it is (values far from the
    // rest, where Origin reports the same numbers).
    if !close && !untrusted && plain.is_some() {
        return plain.ok_or(CoxError::NoConvergence);
    }
    let other = basis::fit(x, &sizes, &weights, &groups, failed, ties, tolerance);
    let other = other.filter(|o| o.2).map(|(solution, orthogonal, _)| {
        let mut other = report(&solution);
        other.orthogonal = Some(Box::new(orthogonal.with_residuals(&sets.cases, t, &solution.eta, ties)));
        other
    });
    match (plain, other) {
        // Both at the same numbers: the plain iteration's, to the last digit.
        (Some(plain), Some(other)) => Ok(if basis::agree(&plain, &other) { plain } else { other }),
        (None, Some(other)) => Ok(other),
        // An untrusted iterate, with covariates close to redundant, is refused as redundancy's (T830).
        _ if close || untrusted => Err(CoxError::Redundant),
        _ => Err(CoxError::NoConvergence),
    }
}

/// The fitted model of `solution`, in the covariates' own units.
#[allow(clippy::too_many_arguments)]
fn report(
    solution: &Solution,
    sets: &RiskSets,
    x: &[Vec<f64>],
    t: &[f64],
    failed: &[bool],
    means: &[f64],
    sizes: &[f64],
    confidence: f64,
    ties: Ties,
) -> Cox {
    let (n, p) = (x.len(), sets.p);
    let Solution { b, cov, ll, ll0, wald, score, eta, offsets } = solution;
    let (ll, ll0, wald, score) = (*ll, *ll0, *wald, *score);
    let se: Vec<f64> = (0..p).map(|i| cov[i][i].max(0.0).sqrt()).collect();
    let nrm = Normal::new(0.0, 1.0).expect("the standard normal");
    let z: Vec<f64> = b.iter().zip(&se).map(|(c, s)| c / s).collect();
    let pv: Vec<f64> = z.iter().map(|v| 2.0 * nrm.sf(v.abs())).collect();
    let zq = nrm.inverse_cdf(0.5 + confidence / 2.0);
    let chi = |s: f64| ChiSquared::new(p as f64).map_or(f64::NAN, |d| d.sf(s.max(0.0)));
    let lr = 2.0 * (ll - ll0);
    let Baseline { curves, martingale, schoenfeld } = baseline(sets, eta, offsets, sizes, t, ties);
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
    let km = km_before_each(t, failed);
    let km_before: Vec<f64> = schoenfeld.iter().map(|(c, _): &(usize, Vec<f64>)| km[*c]).collect();
    let events = schoenfeld.len();
    // Back to the covariates' own units.
    let b: Vec<f64> = b.iter().zip(sizes).map(|(v, s)| v / s).collect();
    let se: Vec<f64> = se.iter().zip(sizes).map(|(v, s)| v / s).collect();
    let cov: Vec<Vec<f64>> = (0..p).map(|i| (0..p).map(|j| cov[i][j] / (sizes[i] * sizes[j])).collect()).collect();
    // A ratio beyond the largest double is missing, as in Origin's table (not infinite).
    let ratio = |v: f64| Some(v.exp()).filter(|r| r.is_finite()).unwrap_or(f64::NAN);
    Cox {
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
        means: means.to_vec(),
        martingale,
        deviance,
        km_before,
        schoenfeld_times: schoenfeld.iter().map(|(c, _)| t[*c]).collect(),
        schoenfeld,
        cov,
        orthogonal: None,
    }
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
        assert_eq!(cox(&twice, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[true; 6], 0.95), Err(CoxError::Redundant));
        assert_eq!(cox(&[vec![1.0]], &[1.0, 2.0], &[true, true], 0.95), Err(CoxError::Ragged));
        assert_eq!(cox(&[vec![], vec![]], &[1.0, 2.0], &[true, true], 0.95), Err(CoxError::NoCovariates));
        assert_eq!(cox(&[vec![1.0], vec![0.0]], &[1.0, 2.0], &[false, false], 0.95), Err(CoxError::TooFewEvents(0)));
        // One failure, the largest covariate of its risk set: separated.
        assert_eq!(cox(&[vec![1.0], vec![0.0]], &[1.0, 2.0], &[true, false], 0.95), Err(CoxError::NoConvergence));
        // Complete separation: every case with x = 1 fails before every case with x = 0.
        let x: Vec<Vec<f64>> = [1.0, 1.0, 1.0, 0.0, 0.0, 0.0].iter().map(|v| vec![*v]).collect();
        assert_eq!(cox(&x, &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0], &[true; 6], 0.95), Err(CoxError::NoConvergence));
    }

    #[test]
    fn covariates_redundant_but_for_rounding_are_refused_beside_a_third() {
        // SplitMix64 and, from two of its numbers, a normal one.
        let mut state = 5u64;
        let mut next = move || {
            state = state.wrapping_add(0x9E3779B97F4A7C15);
            let mut z = state;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D049BB133111EB);
            z ^ (z >> 31)
        };
        let unit = |v: u64| (v >> 11) as f64 / (1u64 << 53) as f64;
        for offset in [1_000_000, 2_450_000] {
            // `a` and `offset + a` as typed, so that they differ by the rounding of the second, and a third covariate.
            let x: Vec<Vec<f64>> = (0..60)
                .map(|_| {
                    let k = next() % 1000;
                    let typed = |whole: u64| format!("{}.{}", whole + k / 10, k % 10).parse().unwrap();
                    let radius = (-2.0 * (1.0 - unit(next())).ln()).sqrt();
                    vec![typed(0), typed(offset), radius * (std::f64::consts::TAU * unit(next())).cos()]
                })
                .collect();
            let t: Vec<f64> = (0..60).map(|_| -(1.0 - unit(next())).ln()).collect();
            for tolerance in [0.0, ORIGIN_TOLERANCE] {
                let r = cox_to_tolerance(&x, &t, &[true; 60], &[0; 60], 0.95, Ties::Breslow, tolerance);
                assert_eq!(r.map(|c| (c.coefficients, c.se)), Err(CoxError::Redundant), "offset {offset}");
            }
            // Nor where the strata shift the copy.
            let strata: Vec<usize> = (0..60).map(|i| i % 3).collect();
            let shifted: Vec<Vec<f64>> =
                x.iter().zip(&strata).map(|(r, s)| vec![r[0], r[1] + 1000.0 * *s as f64, r[2]]).collect();
            let r = cox_stratified(&shifted, &t, &[true; 60], &strata, 0.95, Ties::Breslow);
            assert_eq!(r.map(|c| c.coefficients), Err(CoxError::Redundant), "offset {offset}");
            // Without the copy the other two are fitted.
            let own: Vec<Vec<f64>> = x.iter().map(|r| vec![r[1], r[2]]).collect();
            assert!(cox(&own, &t, &[true; 60], 0.95).is_ok(), "offset {offset}");
        }
    }

    #[test]
    fn partly_separated_failures_are_refused_at_both_stopping_rules() {
        let refused = |x: &[Vec<f64>], t: &[f64], failed: &[bool]| {
            for tolerance in [0.0, ORIGIN_TOLERANCE] {
                let r = cox_to_tolerance(x, t, failed, &vec![0; t.len()], 0.95, Ties::Breslow, tolerance);
                assert_eq!(r.map(|c| c.coefficients), Err(CoxError::NoConvergence), "{x:?}");
            }
        };
        // No failure has covariate 2 = 1 while cases at risk do (the others are mixed): no maximum along -b2.
        let x = [
            [0.935, 0.0, 0.0, 0.0, 0.0],
            [-0.486, 1.0, 1.0, 1.0, 0.0],
            [-1.161, 0.0, 1.0, 0.0, 1.0],
            [-0.018, 0.0, 1.0, 0.0, 0.0],
            [-0.897, 0.0, 0.0, 1.0, 0.0],
            [-0.477, 0.0, 1.0, 1.0, 1.0],
            [0.683, 0.0, 0.0, 1.0, 0.0],
            [-0.396, 0.0, 1.0, 1.0, 0.0],
            [-1.121, 1.0, 0.0, 1.0, 1.0],
            [1.687, 0.0, 1.0, 0.0, 0.0],
            [-0.274, 0.0, 0.0, 0.0, 0.0],
        ]
        .map(|r| r.to_vec());
        let t = [13.0, 15.0, 11.0, 16.0, 19.0, 15.0, 12.0, 18.0, 17.0, 19.0, 13.0];
        let failed = [1, 0, 1, 1, 0, 1, 1, 1, 0, 1, 1].map(|f| f == 1);
        refused(&x, &t, &failed);
        // Columns of very different sizes.
        let x = [
            [0.0, 1.0, 0.0, 6.0],
            [0.0, 2.0, 20000.0, 0.0],
            [1e-6, 1.0, 10000.0, 6.0],
            [2e-6, 2.0, 20000.0, 0.0],
            [2e-6, 2.0, 10000.0, 3.0],
        ]
        .map(|r| r.to_vec());
        refused(&x, &[3.0, 3.0, 2.0, 3.0, 3.0], &[true; 5]);
        // The order is a tie in the numbers as written (0.3 - 3 * 0.1 = 0), not in their binary doubles.
        let x = [[0.3, 0.1], [0.0, 0.0], [1.2, 0.4], [0.0, 1.0]].map(|r| r.to_vec());
        refused(&x, &[1.0, 2.0, 3.0, 4.0], &[true, false, false, false]);
    }

    /// Complete separation, in the shapes that a size of coefficient would not tell apart.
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

    #[test]
    fn scaled_schoenfeld_slope_is_the_test_and_its_mean_the_coefficient() {
        // T503: ties, a censored case and two covariates. The sum of (g - mean g) times the scaled residuals, squared over
        // d V_jj S, is the test's statistic (its least-squares slope squared, times S / (d V_jj)); their mean is the
        // coefficient.
        let x = vec![
            vec![0.5, 1.0],
            vec![1.2, 0.0],
            vec![0.3, 1.0],
            vec![2.0, 0.5],
            vec![0.7, 0.2],
            vec![1.5, 1.0],
            vec![0.9, 0.4],
            vec![1.1, 0.8],
        ];
        let t = [1.0, 2.0, 2.0, 3.0, 4.0, 5.0, 5.0, 6.0];
        let failed = [true, true, false, true, false, true, true, true];
        let m = cox(&x, &t, &failed, 0.95).unwrap();
        let scaled = m.scaled_schoenfeld();
        let d = scaled.len() as f64;
        for transform in [PhTransform::Rank, PhTransform::Km, PhTransform::Identity, PhTransform::Log] {
            let g = m.ph_times(transform);
            let mean = g.iter().sum::<f64>() / d;
            let s: f64 = g.iter().map(|v| (v - mean).powi(2)).sum();
            let test = m.ph_test_with(transform);
            for j in 0..2 {
                let sum: f64 = g.iter().zip(&scaled).map(|(gk, row)| (gk - mean) * row[j]).sum();
                let stat = sum * sum / (d * m.cov[j][j] * s);
                assert!((stat - test.per_covariate[j].0).abs() <= 1e-9 * stat.max(1.0), "{transform:?} {j}: {stat}");
                let mean_s = scaled.iter().map(|row| row[j]).sum::<f64>() / d;
                assert!((mean_s - m.coefficients[j]).abs() <= 1e-6 * m.coefficients[j].abs().max(1.0), "{mean_s}");
            }
        }
    }

    #[test]
    fn least_squares_line_is_the_line_or_none() {
        let close = |got: Option<(f64, f64)>, want: (f64, f64)| {
            let (a, b) = got.expect("a line");
            assert!((a - want.0).abs() <= 1e-12 && (b - want.1).abs() <= 1e-12, "{got:?} vs {want:?}");
        };
        // The centred values (-1.5, -0.5, 0.5, 1.5) of g = 1..4 and s = 1, 0, 1, 0: slope -1 / 5, intercept 1.
        close(least_squares_line(&[1.0, 2.0, 3.0, 4.0], &[1.0, 0.0, 1.0, 0.0]), (-0.2, 1.0));
        // A flat s has slope 0 and its own value as intercept.
        assert_eq!(least_squares_line(&[1.0, 2.0, 3.0], &[5.0, 5.0, 5.0]), Some((0.0, 5.0)));
        // Fewer than two failures, a time scale without spread, lengths that differ: no line.
        assert_eq!(least_squares_line(&[1.0], &[2.0]), None);
        assert_eq!(least_squares_line(&[2.0, 2.0, 2.0], &[1.0, 2.0, 3.0]), None);
        assert_eq!(least_squares_line(&[1.0, 2.0], &[1.0]), None);
        // A time of 0 on the log scale is -inf, and a NaN is no number: neither has a line, and no NaN comes out.
        assert_eq!(least_squares_line(&[f64::NEG_INFINITY, 0.7, 1.4], &[1.0, 2.0, 3.0]), None);
        assert_eq!(least_squares_line(&[f64::NAN, 1.0, 2.0], &[1.0, 2.0, 3.0]), None);
        assert_eq!(least_squares_line(&[1.0, 2.0, 3.0], &[1.0, f64::NAN, 3.0]), None);
    }
}

//! Regression with life data: accelerated failure time models (Origin 2026b's "regression with life data"; not in
//! Origin 2016, so nothing here is measured in Origin; `docs/spec/statistics.md` section 48).
//!
//! `ln T = b0 + b1 x1 + ... + sigma W`, with `W` the standard smallest extreme value (Weibull; shape `1 / sigma`), the
//! standard normal (lognormal) or the extreme value with `sigma = 1` (exponential). With `z = (ln t - x'b) / sigma` a
//! failure adds `-ln sigma - ln t + ln g(z)` and a right-censored time `ln G(z)` (`g` and `G` the density and survival
//! function of `W`), so the log-likelihood is on the scale of the distribution fits of section 37. It is maximized by
//! Newton's method on `(b, ln sigma)` with the analytic gradient, a central-difference Hessian and step halving, from
//! the least-squares line of the failures' log times. Standard errors come from the inverse of the observed
//! information; the scale's from the delta method. Checked against scipy in `crates/calc/tests/it/lifereg_reference.rs`
//! (made by `tools/lifereg-ref.py`).
//!
//! **Nearly redundant covariates** (T830, `docs/spec/statistics.md` section 48): when the smallest share left of a
//! covariate after the others is below `1e-3`, the fit is made on the orthogonal columns of [`crate::cox::orthogonal_weights`]
//! (the model is the same; the maximum is found from well-conditioned columns) and the coefficients, covariance and
//! predictions are turned back. A covariate that is a combination of the others, or constant, is refused
//! ([`LifeRegError::Redundant`]); fewer failures than parameters are reported first.
//!
//! **Arbitrary censoring** (T515): rows may also be left-censored (failed before `t`: `ln F(z)`) or interval-censored
//! (failed between `a` and `b`: `ln(G(z_a) - G(z_b))`), with analytic gradients; the start is the least-squares line of
//! the uncensored-like log times (exact times, interval midpoints, half the left-censored times).
//!
//! **Percentiles** (T437): at covariates `x` the `p` percentile life is `exp(x'b + sigma w_p)`, `w_p = ln(-ln(1 - p))`
//! (smallest extreme value) or the normal quantile (lognormal); its interval is `exp(log percentile -+ z se)` with `se^2
//! = g' C g`, `C` the covariance of `(b, ln sigma)` and `g = (1, x, sigma w_p)` (no last term for the exponential).

use crate::lifedata::LifeDist;
use crate::stability::invert;
use statrs::distribution::{Continuous, ContinuousCDF, Normal};

/// A fitted accelerated failure time model.
#[derive(Debug, Clone, PartialEq)]
pub struct LifeRegression {
    pub dist: LifeDist,
    /// Intercept, then one coefficient per covariate (on log time).
    pub coefficients: Vec<f64>,
    pub se: Vec<f64>,
    pub z: Vec<f64>,
    pub p: Vec<f64>,
    /// `sigma` (1 for the exponential) and its standard error (NaN for the exponential).
    pub scale: f64,
    pub scale_se: f64,
    pub log_likelihood: f64,
    pub n: usize,
    pub failures: usize,
    /// The covariance of `(b, ln sigma)` (`b` alone for the exponential), the inverse observed information (T437).
    pub cov: Vec<Vec<f64>>,
    centred: Centred,
}

/// The fit on the covariates minus their means and over their sizes: predictions far from 0 keep their digits there.
/// When the covariates are nearly redundant they are also made orthogonal (T830): `weights[i][j]` is the weight of the
/// standardized covariate `i` in the fitted column `j`, and `theta` and `cov` are in those columns.
#[derive(Debug, Clone, PartialEq)]
struct Centred {
    means: Vec<f64>,
    sizes: Vec<f64>,
    weights: Option<Vec<Vec<f64>>>,
    /// `(b, ln sigma)` and its covariance.
    theta: Vec<f64>,
    cov: Vec<Vec<f64>>,
}

impl Centred {
    /// `1` and the covariates `x` in this frame.
    fn row(&self, x: &[f64]) -> Vec<f64> {
        let near: Vec<f64> = x.iter().zip(&self.means).zip(&self.sizes).map(|((v, m), s)| (v - m) / s).collect();
        let fitted: Vec<f64> = match &self.weights {
            None => near,
            Some(w) => (0..near.len()).map(|j| (0..near.len()).map(|i| near[i] * w[i][j]).sum()).collect(),
        };
        std::iter::once(1.0).chain(fitted).collect()
    }

    /// The fitted log time (location) at a row of [`Centred::row`].
    fn location(&self, row: &[f64]) -> f64 {
        row.iter().zip(&self.theta).map(|(a, b)| a * b).sum()
    }
}

/// A predicted percentile life (T437).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Percentile {
    /// The fraction failed, in (0, 1).
    pub p: f64,
    pub estimate: f64,
    /// The standard error of the log percentile.
    pub se_log: f64,
    pub lower: f64,
    pub upper: f64,
}

impl LifeRegression {
    /// The residuals of cases with covariates `x` (one row per case) and times `t` (T532): the standardized residual
    /// `e = (ln t - x'b) / scale` and the Cox-Snell residual `-ln S0(e)`, `S0` the survival of the standard error
    /// distribution (`exp(-exp(e))` for Weibull and exponential, `1 - Phi(e)` for lognormal). For a censored case
    /// they are censored values.
    pub fn residuals(&self, x: &[Vec<f64>], t: &[f64]) -> Vec<(f64, f64)> {
        x.iter()
            .zip(t)
            .map(|(row, &ti)| {
                let mu = self.centred.location(&self.centred.row(row));
                let e = (ti.ln() - mu) / self.scale;
                let cs = match self.dist {
                    LifeDist::Lognormal => -std_normal().sf(e).ln(),
                    _ => e.exp(),
                };
                (e, cs)
            })
            .collect()
    }

    /// The `p` percentile life at covariates `x` (one value per covariate) with its `confidence` interval.
    pub fn percentile(&self, x: &[f64], p: f64, confidence: f64) -> Percentile {
        let w = match self.dist {
            LifeDist::Lognormal => std_normal().inverse_cdf(p),
            _ => (-(-p).ln_1p()).ln(),
        };
        let mut g = self.centred.row(x);
        let eta = self.centred.location(&g);
        if self.dist != LifeDist::Exponential {
            g.push(self.scale * w);
        }
        let log = eta + self.scale * w;
        let var: f64 =
            (0..g.len()).map(|i| (0..g.len()).map(|j| g[i] * self.centred.cov[i][j] * g[j]).sum::<f64>()).sum();
        let se_log = var.max(0.0).sqrt();
        let z = std_normal().inverse_cdf(0.5 + confidence / 2.0);
        Percentile { p, estimate: log.exp(), se_log, lower: (log - z * se_log).exp(), upper: (log + z * se_log).exp() }
    }
}

/// Why the model could not be fitted.
#[derive(Debug, Clone, PartialEq)]
pub enum LifeRegError {
    Ragged,
    Missing(usize),
    NotPositive(usize),
    TooFewFailures(usize),
    NormalNotAllowed,
    NoConvergence,
    /// A covariate is constant, or a combination of the others as far as the values can tell (T830).
    Redundant,
}

impl std::fmt::Display for LifeRegError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LifeRegError::Ragged => f.write_str("the covariates, times and censor flags differ in length"),
            LifeRegError::Missing(r) => write!(f, "row {} has a missing value", r + 1),
            LifeRegError::NotPositive(r) => write!(f, "the time in row {} is not above 0", r + 1),
            LifeRegError::TooFewFailures(k) => write!(f, "{k} failures are too few for this model"),
            LifeRegError::NormalNotAllowed => {
                f.write_str("life-data regression takes Weibull, lognormal or exponential")
            }
            LifeRegError::NoConvergence => f.write_str("the fit did not converge (the information matrix is singular)"),
            LifeRegError::Redundant => f.write_str(
                "a covariate is constant, or it is (very nearly) a combination of the others: leave one out, or for \
                 large values such as years or dates subtract a constant first and use powers of the centred values",
            ),
        }
    }
}

impl std::error::Error for LifeRegError {}

fn std_normal() -> Normal {
    Normal::new(0.0, 1.0).expect("the standard normal")
}

/// `ln g(z)`, `ln G(z)` and their derivatives `d ln g / dz`, `d ln G / dz`.
fn terms(dist: LifeDist, z: f64) -> (f64, f64, f64, f64) {
    match dist {
        LifeDist::Lognormal => {
            let n = std_normal();
            let s = n.sf(z);
            let mills = if s > 1e-300 { n.pdf(z) / s } else { z + 1.0 / z };
            (n.ln_pdf(z), s.max(f64::MIN_POSITIVE).ln(), -z, -mills)
        }
        // Smallest extreme value: g = exp(z - e^z), G = exp(-e^z).
        _ => {
            let ez = z.exp();
            (z - ez, -ez, 1.0 - ez, -ez)
        }
    }
}

/// The density and survival function of the standardized error, `g(z)` and `G(z)`, and `F(z) = 1 - G(z)` computed
/// directly.
fn dens_surv(dist: LifeDist, z: f64) -> (f64, f64, f64) {
    match dist {
        LifeDist::Lognormal => {
            let n = std_normal();
            (n.pdf(z), n.sf(z), n.cdf(z))
        }
        _ => {
            let ez = z.exp();
            ((z - ez).exp(), (-ez).exp(), -(-ez).exp_m1())
        }
    }
}

/// A row beyond exact and right-censored (T515): left-censored at its time, or failed between its time and `b`
/// (the log of the upper end).
#[derive(Clone, Copy, PartialEq)]
enum Extra {
    None,
    Left,
    Interval(f64),
}

struct Data<'a> {
    x: &'a [Vec<f64>],
    lt: Vec<f64>,
    failed: Vec<bool>,
    extra: Vec<Extra>,
    dist: LifeDist,
}

impl Data<'_> {
    fn sigma_free(&self) -> bool {
        self.dist != LifeDist::Exponential
    }

    /// Log-likelihood and gradient at `theta = (b, ln sigma?)`.
    fn eval(&self, theta: &[f64]) -> (f64, Vec<f64>) {
        let k = self.x[0].len() + 1;
        let (ls, s) = if self.sigma_free() { (theta[k], theta[k].exp()) } else { (0.0, 1.0) };
        let mut ll = 0.0;
        let mut g = vec![0.0; theta.len()];
        for (((row, lt), failed), extra) in self.x.iter().zip(&self.lt).zip(&self.failed).zip(&self.extra) {
            let eta = theta[0] + row.iter().zip(&theta[1..k]).map(|(a, b)| a * b).sum::<f64>();
            let z = (lt - eta) / s;
            // Left- and interval-censored rows (T515): `d` is minus the derivative of the term along z, the d ln s
            // part is written out.
            if *extra != Extra::None {
                let (d, dls) = match *extra {
                    Extra::Left => {
                        let (gz, _, fz) = dens_surv(self.dist, z);
                        ll += fz.max(f64::MIN_POSITIVE).ln();
                        let d = gz / fz.max(f64::MIN_POSITIVE);
                        (d, -d * z)
                    }
                    Extra::Interval(lb) => {
                        let zb = (lb - eta) / s;
                        let (ga, sa, fa) = dens_surv(self.dist, z);
                        let (gb, sb, fb) = dens_surv(self.dist, zb);
                        // The difference from the nearer tail keeps its digits.
                        let diff = if fa > 0.5 { sa - sb } else { fb - fa }.max(f64::MIN_POSITIVE);
                        ll += diff.ln();
                        ((gb - ga) / diff, (ga * z - gb * zb) / diff)
                    }
                    Extra::None => unreachable!(),
                };
                g[0] -= d / s;
                for (j, a) in row.iter().enumerate() {
                    g[j + 1] -= d * a / s;
                }
                if self.sigma_free() {
                    g[k] += dls;
                }
                continue;
            }
            let (lg, lsv, dlg, dls) = terms(self.dist, z);
            let d = if *failed {
                ll += -ls - lt + lg;
                dlg
            } else {
                ll += lsv;
                dls
            };
            // dz/db_j = -x_j / s; dz/d ln s = -z.
            g[0] -= d / s;
            for (j, a) in row.iter().enumerate() {
                g[j + 1] -= d * a / s;
            }
            if self.sigma_free() {
                g[k] += -d * z - if *failed { 1.0 } else { 0.0 };
            }
        }
        (ll, g)
    }

    fn hessian(&self, theta: &[f64]) -> Vec<Vec<f64>> {
        let m = theta.len();
        // Column j: the central difference of the gradient along parameter j.
        let cols: Vec<Vec<f64>> = (0..m)
            .map(|j| {
                let e = 1e-5 * theta[j].abs().max(1.0);
                let mut up = theta.to_vec();
                let mut dn = theta.to_vec();
                up[j] += e;
                dn[j] -= e;
                let (gu, gd) = (self.eval(&up).1, self.eval(&dn).1);
                gu.iter().zip(&gd).map(|(a, b)| (a - b) / (2.0 * e)).collect()
            })
            .collect();
        // Symmetrized.
        (0..m).map(|i| (0..m).map(|j| 0.5 * (cols[j][i] + cols[i][j])).collect()).collect()
    }
}

/// Fits the accelerated failure time model of `dist` to times `t` with covariate rows `x`; `failed[i]` is false
/// for a right-censored time.
pub fn life_regression(
    x: &[Vec<f64>],
    t: &[f64],
    failed: &[bool],
    dist: LifeDist,
) -> Result<LifeRegression, LifeRegError> {
    if dist == LifeDist::Normal {
        return Err(LifeRegError::NormalNotAllowed);
    }
    let n = t.len();
    if x.len() != n || failed.len() != n || n == 0 || x.iter().any(|r| r.len() != x[0].len()) {
        return Err(LifeRegError::Ragged);
    }
    if let Some(r) = (0..n).find(|&r| !t[r].is_finite() || x[r].iter().any(|v| !v.is_finite())) {
        return Err(LifeRegError::Missing(r));
    }
    if let Some(r) = (0..n).find(|&r| t[r] <= 0.0) {
        return Err(LifeRegError::NotPositive(r));
    }
    let lt: Vec<f64> = t.iter().map(|v| v.ln()).collect();
    let data = Data { x, lt: lt.clone(), failed: failed.to_vec(), extra: vec![Extra::None; n], dist };
    fit(data, &lt, failed)
}

/// [`life_regression`] with arbitrarily censored rows (T515): exact, right-, left- and interval-censored, as
/// [`crate::lifedata::Obs`]. An interval starting at 0 counts as left-censored at its end.
pub fn life_regression_arbitrary(
    x: &[Vec<f64>],
    obs: &[crate::lifedata::Obs],
    dist: LifeDist,
) -> Result<LifeRegression, LifeRegError> {
    use crate::lifedata::Obs;
    if dist == LifeDist::Normal {
        return Err(LifeRegError::NormalNotAllowed);
    }
    let n = obs.len();
    if x.len() != n || n == 0 || x.iter().any(|r| r.len() != x[0].len()) {
        return Err(LifeRegError::Ragged);
    }
    let (mut lt, mut start, mut failed, mut extra, mut fitted) = (vec![], vec![], vec![], vec![], vec![]);
    for (r, o) in obs.iter().enumerate() {
        if x[r].iter().any(|v| !v.is_finite()) {
            return Err(LifeRegError::Missing(r));
        }
        let (t, s0, f, e, used) = match *o {
            Obs::Exact(t) => (t, t, true, Extra::None, true),
            Obs::Right(t) => (t, t, false, Extra::None, false),
            Obs::Left(t) => (t, t / 2.0, false, Extra::Left, true),
            Obs::Interval(a, b) if a <= 0.0 => (b, b / 2.0, false, Extra::Left, true),
            Obs::Interval(a, b) if b > 0.0 => (a, (a + b) / 2.0, false, Extra::Interval(b.ln()), true),
            _ => return Err(LifeRegError::NotPositive(r)),
        };
        if !t.is_finite() {
            return Err(LifeRegError::Missing(r));
        }
        if t <= 0.0 {
            return Err(LifeRegError::NotPositive(r));
        }
        lt.push(t.ln());
        start.push(s0.ln());
        failed.push(f);
        extra.push(e);
        fitted.push(used);
    }
    let data = Data { x, lt, failed, extra, dist };
    fit(data, &start, &fitted)
}

/// Climbs from `theta` to the maximum of the likelihood: the parameters, the log-likelihood and the inverse of the
/// observed information there. `None` when the likelihood or the information gives nothing usable.
fn maximize(data: &Data<'_>, mut theta: Vec<f64>) -> Option<(Vec<f64>, f64, Vec<Vec<f64>>)> {
    let (n, free) = (data.lt.len(), theta.len());
    let (mut ll, mut g) = data.eval(&theta);
    for _ in 0..500 {
        let gnorm = g.iter().map(|v| v.abs()).fold(0.0, f64::max);
        if gnorm < 1e-10 * (n as f64) {
            break;
        }
        let h = data.hessian(&theta);
        let neg: Vec<Vec<f64>> = h.iter().map(|r| r.iter().map(|v| -v).collect()).collect();
        let newton: Option<Vec<f64>> = invert(&neg)
            .map(|inv| (0..free).map(|i| (0..free).map(|j| inv[i][j] * g[j]).sum()).collect::<Vec<f64>>())
            // Away from the maximum the Hessian need not be negative definite: only an uphill Newton step is used.
            .filter(|s| s.iter().zip(&g).map(|(a, b)| a * b).sum::<f64>() > 0.0);
        // The gradient direction, scaled to a step of at most 1 in any parameter.
        let gradient: Vec<f64> = g.iter().map(|v| v / gnorm.max(1.0)).collect();
        let mut moved = false;
        for step in newton.iter().chain(std::iter::once(&gradient)) {
            let mut scale = 1.0;
            for _ in 0..60 {
                let cand: Vec<f64> = theta.iter().zip(step).map(|(a, d)| a + scale * d).collect();
                let (lc, gc) = data.eval(&cand);
                if lc.is_finite() && lc > ll {
                    theta = cand;
                    ll = lc;
                    g = gc;
                    moved = true;
                    break;
                }
                scale *= 0.5;
            }
            if moved {
                break;
            }
        }
        if !moved {
            break;
        }
    }
    if !ll.is_finite() {
        return None;
    }
    let h = data.hessian(&theta);
    let neg: Vec<Vec<f64>> = h.iter().map(|r| r.iter().map(|v| -v).collect()).collect();
    invert(&neg).map(|cov| (theta, ll, cov))
}

/// The fit shared by both entry points: `start_lt` are the log times of the start's least squares over the
/// rows where `used` holds (the failures, or every row that is not right-censored).
///
/// The covariates are taken about their means and scaled; the intercept, the coefficients and their covariance are
/// turned back at the end.
fn fit(data: Data<'_>, start_lt: &[f64], used: &[bool]) -> Result<LifeRegression, LifeRegError> {
    let (scaled, means, sizes) = crate::util::standard_columns(data.x);
    let n = data.lt.len();
    let p = sizes.len();
    // Too few failures comes before any check on the covariates: with no more rows than covariates the columns are
    // always dependent (and constant with one row), and that is not what is wrong with the data (T830).
    let k = p + 1;
    let failures = used.iter().filter(|f| **f).count();
    let free = if data.dist == LifeDist::Exponential { k } else { k + 1 };
    if failures < free {
        return Err(LifeRegError::TooFewFailures(failures));
    }
    if sizes.iter().any(|v| *v <= 0.0) {
        return Err(LifeRegError::Redundant);
    }
    // Nearly redundant covariates (T830) are fitted on orthogonal columns, as Cox does: the same model, but the
    // maximum is found from well-conditioned columns. A covariate that is a combination of the others is refused.
    let (fitted, weights) = if p >= 2 {
        let everything = vec![((0..n).collect::<Vec<usize>>(), Vec::new())];
        let (orth, least) =
            crate::cox::orthogonal_weights(data.x, &scaled, &sizes, &everything).ok_or(LifeRegError::Redundant)?;
        if least >= 1e-3 {
            (scaled, None)
        } else {
            let root = (n as f64).sqrt();
            let w: Vec<Vec<f64>> = (0..p).map(|i| (0..p).map(|j| orth[j][i] * root).collect()).collect();
            let q: Vec<Vec<f64>> =
                scaled.iter().map(|r| (0..p).map(|j| (0..p).map(|i| r[i] * w[i][j]).sum()).collect()).collect();
            (q, Some(w))
        }
    } else {
        (scaled, None)
    };
    let data = Data { x: &fitted, ..data };
    let (x, dist) = (data.x, data.dist);
    let k = p + 1;
    // Start: least squares of the failures' log times (all rows when that is singular).
    let rows: Vec<usize> = (0..n).filter(|&r| used[r]).collect();
    let ls_fit = |rows: &[usize]| -> Option<(Vec<f64>, f64)> {
        let mut xtx = vec![vec![0.0; k]; k];
        let mut xty = vec![0.0; k];
        for &r in rows {
            let xr: Vec<f64> = std::iter::once(1.0).chain(x[r].iter().copied()).collect();
            for i in 0..k {
                xty[i] += xr[i] * start_lt[r];
                for j in 0..k {
                    xtx[i][j] += xr[i] * xr[j];
                }
            }
        }
        let inv = invert(&xtx)?;
        let b: Vec<f64> = (0..k).map(|i| (0..k).map(|j| inv[i][j] * xty[j]).sum()).collect();
        let ss: f64 = rows
            .iter()
            .map(|&r| (start_lt[r] - b[0] - x[r].iter().zip(&b[1..]).map(|(a, c)| a * c).sum::<f64>()).powi(2))
            .sum();
        Some((b, (ss / rows.len() as f64).sqrt().max(0.1)))
    };
    let all: Vec<usize> = (0..n).collect();
    // Or no effect of the covariates at all: one far-out covariate can make the straight line useless.
    let flat = || {
        let v: Vec<f64> = rows.iter().map(|&r| start_lt[r]).collect();
        let m = crate::util::mean(&v);
        let sd = (v.iter().map(|a| (a - m).powi(2)).sum::<f64>() / v.len() as f64).sqrt();
        let b: Vec<f64> = std::iter::once(m).chain(std::iter::repeat_n(0.0, p)).collect();
        Some((b, sd.max(0.1)))
    };
    let climb = |start: Option<(Vec<f64>, f64)>| {
        let (mut theta, s0) = start?;
        if data.sigma_free() {
            theta.push(s0.ln());
        }
        maximize(&data, theta)
    };
    let (near_theta, ll, near) =
        climb(ls_fit(&rows).or_else(|| ls_fit(&all))).or_else(|| climb(flat())).ok_or(LifeRegError::NoConvergence)?;
    // The weight of standardized covariate r in fitted column j (the identity without orthogonal columns).
    let w_at = |r: usize, j: usize| weights.as_ref().map_or(f64::from(u8::from(r == j)), |w| w[r][j]);
    // The fitted coefficients g_j on the columns: the covariate coefficients are b_r = sum_j w_rj g_j / s_r and the
    // intercept is b_0 = g_0 - sum_r m_r b_r.
    let back: Vec<Vec<f64>> = (0..free)
        .map(|i| {
            (0..free)
                .map(|j| match (i, j) {
                    (0, 0) => 1.0,
                    (0, j) if j < k => -(0..p).map(|r| means[r] * w_at(r, j - 1) / sizes[r]).sum::<f64>(),
                    (i, j) if i < k && j < k && i > 0 && j > 0 => w_at(i - 1, j - 1) / sizes[i - 1],
                    (i, j) => f64::from(u8::from(i == j)),
                })
                .collect()
        })
        .collect();
    let theta: Vec<f64> = back.iter().map(|r| r.iter().zip(&near_theta).map(|(a, b)| a * b).sum()).collect();
    let cov: Vec<Vec<f64>> = (0..free)
        .map(|i| {
            let left: Vec<f64> = (0..free).map(|c| (0..free).map(|r| back[i][r] * near[r][c]).sum()).collect();
            (0..free).map(|j| left.iter().zip(&back[j]).map(|(a, b)| a * b).sum()).collect()
        })
        .collect();
    let se: Vec<f64> = (0..k).map(|i| cov[i][i].max(0.0).sqrt()).collect();
    let z: Vec<f64> = theta[..k].iter().zip(&se).map(|(b, s)| b / s).collect();
    let p = z.iter().map(|v| 2.0 * std_normal().sf(v.abs())).collect();
    let (scale, scale_se) = if data.sigma_free() {
        let s = theta[k].exp();
        (s, s * cov[k][k].max(0.0).sqrt())
    } else {
        (1.0, f64::NAN)
    };
    Ok(LifeRegression {
        dist,
        coefficients: theta[..k].to_vec(),
        se,
        z,
        p,
        scale,
        scale_se,
        log_likelihood: ll,
        n,
        failures,
        cov,
        centred: Centred { means, sizes, weights, theta: near_theta, cov: near },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lifedata::fit_right_censored;

    #[test]
    fn weibull_cox_snell_residuals_add_up_to_the_failures() {
        // The intercept's score equation of the Weibull model: the sum of exp(e) over all cases is the failures.
        let x: Vec<Vec<f64>> = (0..20).map(|i| vec![f64::from(i % 2), f64::from(i) / 10.0]).collect();
        let t: Vec<f64> =
            (0..20).map(|i| (2.0 - 0.5 * f64::from(i % 2) + 0.3 * (f64::from(i) * 1.7).sin()).exp()).collect();
        let failed: Vec<bool> = (0..20).map(|i| i % 5 != 2).collect();
        for dist in [LifeDist::Weibull, LifeDist::Exponential] {
            let fit = life_regression(&x, &t, &failed, dist).unwrap();
            let r = fit.residuals(&x, &t);
            let total: f64 = r.iter().map(|(_, cs)| cs).sum();
            assert!((total - fit.failures as f64).abs() < 1e-6, "{dist:?}: {total} vs {}", fit.failures);
        }
        let fit = life_regression(&x, &t, &failed, LifeDist::Lognormal).unwrap();
        let r = fit.residuals(&x, &t);
        // Lognormal: the Cox-Snell residual is -ln(1 - Phi(e)), increasing in e.
        let mut pairs = r.clone();
        pairs.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert!(pairs.windows(2).all(|w| w[1].1 >= w[0].1));
    }

    #[test]
    fn a_constant_covariate_model_is_the_distribution_fit() {
        // With one covariate whose coefficient is not needed the intercept matches the plain fit's log scale.
        let t = [2.0, 4.0, 6.0, 8.0, 9.0, 3.0, 5.0];
        let failed = [true, true, false, true, false, true, true];
        let x: Vec<Vec<f64>> = (0..7).map(|i| vec![f64::from(i % 2)]).collect();
        let fit = life_regression(&x, &t, &failed, LifeDist::Weibull).unwrap();
        assert!(fit.log_likelihood.is_finite() && fit.scale > 0.0);
        // Intercept only (a zero covariate column would be singular): compare with the distribution fit.
        let none: Vec<Vec<f64>> = (0..7).map(|_| Vec::new()).collect();
        let r = life_regression(&none, &t, &failed, LifeDist::Weibull).unwrap();
        let plain = fit_right_censored(&t, &failed.map(|f| !f), LifeDist::Weibull).unwrap();
        assert!((r.coefficients[0] - plain.params[1].ln()).abs() < 1e-7, "{:?} {:?}", r.coefficients, plain.params);
        assert!((1.0 / r.scale - plain.params[0]).abs() < 1e-6, "shape");
        assert!((r.log_likelihood - plain.log_likelihood).abs() < 1e-8);
        let e = life_regression(&none, &t, &failed, LifeDist::Exponential).unwrap();
        let pe = fit_right_censored(&t, &failed.map(|f| !f), LifeDist::Exponential).unwrap();
        assert!((e.coefficients[0] - pe.params[0].ln()).abs() < 1e-7 && e.scale == 1.0, "{:?} {:?}", e, pe.params);
    }

    #[test]
    fn the_median_of_the_exponential_is_ln_2_times_the_mean() {
        let t = [2.0, 4.0, 6.0, 8.0, 9.0, 3.0, 5.0];
        let failed = [true, true, false, true, false, true, true];
        let none: Vec<Vec<f64>> = (0..7).map(|_| Vec::new()).collect();
        let e = life_regression(&none, &t, &failed, LifeDist::Exponential).unwrap();
        let m = e.percentile(&[], 0.5, 0.95);
        assert!((m.estimate - e.coefficients[0].exp() * 2f64.ln()).abs() < 1e-12);
        // The log percentile's SE is the intercept's: the interval is symmetric on the log scale.
        assert!((m.se_log - e.se[0]).abs() < 1e-12);
        assert!(((m.upper / m.estimate).ln() - (m.estimate / m.lower).ln()).abs() < 1e-12);
        let w = life_regression(&none, &t, &failed, LifeDist::Weibull).unwrap();
        let (a, b) = (w.percentile(&[], 0.1, 0.9), w.percentile(&[], 0.1, 0.99));
        assert!(b.lower < a.lower && a.lower < a.estimate && a.estimate < a.upper && a.upper < b.upper);
    }

    #[test]
    fn bad_input_is_refused() {
        let x = vec![vec![1.0], vec![2.0]];
        assert_eq!(life_regression(&x, &[1.0], &[true], LifeDist::Weibull), Err(LifeRegError::Ragged));
        assert_eq!(
            life_regression(&x, &[1.0, 0.0], &[true, true], LifeDist::Weibull),
            Err(LifeRegError::NotPositive(1))
        );
        assert_eq!(
            life_regression(&x, &[1.0, 2.0], &[true, false], LifeDist::Weibull),
            Err(LifeRegError::TooFewFailures(1))
        );
        assert_eq!(
            life_regression(&x, &[1.0, 2.0], &[true, true], LifeDist::Normal),
            Err(LifeRegError::NormalNotAllowed)
        );
    }
}

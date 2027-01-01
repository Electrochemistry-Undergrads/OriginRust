//! The Cox fit on covariates made orthogonal within the strata (T830; Argos's own, not measured in Origin).
//!
//! Newton's method does not depend on the basis of the covariates: from 0 it takes the same iterates, with the same
//! likelihoods, so Origin's stopping rule ends at the same one. Only rounding differs. With a year, its square and its
//! cube the information matrix in the covariates themselves is all but singular and the predictor is a sum of large
//! terms that cancel; on orthogonal columns neither happens. The columns are combinations of the stored values summed
//! in twice the precision, so what little is left of one covariate after the others keeps its digits.

use super::{Cox, Iterated, RiskSets, Solution, Ties, baseline, invert_information, newton, trusted, wald_and_score};

/// The share of a column left after the others below which the fit is checked on orthogonal columns. Above it the
/// information matrix loses at most some 4 of its 16 digits.
pub(super) const CLOSE: f64 = 1e-2;

/// What the proportional-hazards test needs of a fit on orthogonal columns: the covariates are `q = x u`.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Orthogonal {
    /// Row after row: the weights of each orthogonal column on the covariates, in the covariates' units.
    u: Vec<Vec<f64>>,
    /// The covariance of the coefficients of the orthogonal columns.
    cov: Vec<Vec<f64>>,
    /// The orthogonal columns at the sorted places, and then the Schoenfeld residuals on them.
    rows: Option<Box<Columns>>,
    residuals: Vec<Vec<f64>>,
}

#[derive(Debug, Clone, PartialEq)]
struct Columns {
    sets: Vec<Vec<f64>>,
    failed: Vec<bool>,
    groups: Vec<(Vec<usize>, Vec<usize>)>,
}

impl Orthogonal {
    /// Keeps the Schoenfeld residuals on the orthogonal columns at the predictors `eta`.
    pub(super) fn with_residuals(mut self, cases: &[usize], t: &[f64], eta: &[f64], ties: Ties) -> Self {
        if let Some(columns) = self.rows.take() {
            let sets = RiskSets::new(&columns.sets, &columns.failed, &columns.groups);
            debug_assert_eq!(sets.cases, cases);
            let ones = vec![1.0; sets.p];
            self.residuals = baseline(&sets, eta, &[], &ones, t, ties).schoenfeld.into_iter().map(|r| r.1).collect();
        }
        self
    }

    /// `V r` of each Schoenfeld residual `r` (T503), in the covariates' units: the residuals on the orthogonal columns
    /// times their covariance, mapped back by `u`, so that nearly redundant covariates keep their digits.
    pub(super) fn times_covariance(&self) -> Vec<Vec<f64>> {
        self.residuals
            .iter()
            .map(|r| {
                let step: Vec<f64> = self.cov.iter().map(|row| row.iter().zip(r).map(|(a, b)| a * b).sum()).collect();
                self.u.iter().map(|row| row.iter().zip(&step).map(|(a, b)| a * b).sum()).collect()
            })
            .collect()
    }

    /// `V U` and `U' V U` of the proportional-hazards test on the time scale `g` with mean `mean`.
    pub(super) fn scores(&self, g: &[f64], mean: f64) -> (Vec<f64>, f64) {
        let p = self.u.len();
        let mut score = vec![0.0; p];
        for (r, gk) in self.residuals.iter().zip(g) {
            for (s, v) in score.iter_mut().zip(r) {
                *s += (gk - mean) * v;
            }
        }
        let step: Vec<f64> = self.cov.iter().map(|r| r.iter().zip(&score).map(|(a, b)| a * b).sum()).collect();
        let vu = self.u.iter().map(|r| r.iter().zip(&step).map(|(a, b)| a * b).sum()).collect();
        (vu, score.iter().zip(&step).map(|(a, b)| a * b).sum())
    }
}

/// `a + b` and what its rounding leaves out.
fn two_sum(a: f64, b: f64) -> (f64, f64) {
    let s = a + b;
    let back = s - a;
    (s, (a - (s - back)) + (b - back))
}

/// The sum of the terms, each a number in two parts, in twice the precision.
fn exact_sum(terms: impl Iterator<Item = (f64, f64)>) -> (f64, f64) {
    let (mut high, mut low) = (0.0, 0.0);
    for (a, b) in terms {
        let (s, e) = two_sum(high, a);
        high = s;
        low += e + b;
    }
    two_sum(high, low)
}

/// Fits on the orthogonal columns with the `weights` (on the covariates about their means over `sizes`): the solution in the
/// units of the scaled covariates, what the proportional-hazards test needs, and whether the iterate is trusted (T830).
#[allow(clippy::too_many_arguments)]
pub(super) fn fit(
    x: &[Vec<f64>],
    sizes: &[f64],
    weights: &[Vec<f64>],
    groups: &[(Vec<usize>, Vec<usize>)],
    failed: &[bool],
    ties: Ties,
    tolerance: f64,
) -> Option<(Solution, Orthogonal, bool)> {
    let (n, p) = (x.len(), sizes.len());
    // Columns of size about 1, as the scaled covariates are.
    let u: Vec<Vec<f64>> =
        (0..p).map(|k| weights.iter().map(|w| w[k] / sizes[k] * (n as f64).sqrt()).collect()).collect();
    // The means in two parts: what rounding takes from a mean moves the survival at the means of a steep fit.
    let exact: Vec<(f64, f64)> = (0..p)
        .map(|j| {
            let (high, low) = exact_sum(x.iter().map(|r| (r[j], 0.0)));
            let mean = high / n as f64;
            (mean, ((-mean).mul_add(n as f64, high) + low) / n as f64)
        })
        .collect();
    let apart: Vec<Vec<(f64, f64)>> = x
        .iter()
        .map(|r| {
            r.iter()
                .zip(&exact)
                .map(|(v, &(mean, rest))| {
                    let (high, low) = two_sum(*v, -mean);
                    two_sum(high, low - rest)
                })
                .collect()
        })
        .collect();
    let columns: Vec<Vec<(f64, f64)>> = apart
        .iter()
        .map(|r| {
            (0..p)
                .map(|j| {
                    exact_sum(r.iter().zip(&u).map(|(&(a, b), u)| {
                        let product = u[j] * a;
                        (product, u[j].mul_add(a, -product) + u[j] * b)
                    }))
                })
                .collect()
        })
        .collect();
    // For the iteration each column is taken about its mean in the stratum, which the likelihood does not see.
    let mut about = vec![vec![0.0; p]; n];
    let mut centres = vec![vec![0.0; p]; groups.len()];
    for ((order, _), centre) in groups.iter().zip(&mut centres) {
        for j in 0..p {
            let (high, low) = exact_sum(order.iter().map(|&c| columns[c][j]));
            let (mean, rest) = (high / order.len() as f64, low / order.len() as f64);
            centre[j] = mean + rest;
            for &c in order {
                about[c][j] = (columns[c][j].0 - mean) + (columns[c][j].1 - rest);
            }
        }
    }
    let sets = RiskSets::new(&about, failed, groups);
    let mut kept = Vec::new();
    let zero = sets.evaluate(&vec![0.0; p], ties, &mut kept);
    let at: Iterated = newton(&sets, ties, tolerance, &zero)?;
    let (wald, score) = wald_and_score(&at, &zero)?;
    let cov = invert_information(&at.info, 0.0)?;
    // Predictors from the columns about the stratum means: a level far from the others would take their digits.
    let eta = sets.predictors(&at.b);
    let offsets = centres.iter().map(|c| c.iter().zip(&at.b).map(|(a, b)| a * b).sum()).collect();
    // Back to the covariates: `b = u c`, `V = u W u'`.
    let dot = |a: &[f64], b: &[f64]| a.iter().zip(b).map(|(a, b)| a * b).sum::<f64>();
    let b = u.iter().zip(sizes).map(|(r, s)| dot(r, &at.b) * s).collect();
    let half: Vec<Vec<f64>> =
        u.iter().map(|r| (0..p).map(|j| (0..p).map(|i| r[i] * cov[i][j]).sum()).collect()).collect();
    let back: Vec<Vec<f64>> =
        (0..p).map(|i| (0..p).map(|j| dot(&half[i], &u[j]) * sizes[i] * sizes[j]).collect()).collect();
    // The variances back on the covariates must be positive too, as the plain fit's are (T830).
    let ok = trusted(&at) && (0..p).all(|i| back[i][i] > 0.0 && back[i][i].is_finite());
    let solution = Solution { b, cov: back, ll: at.ll, ll0: zero.0, wald, score, eta, offsets };
    // Residuals do not see a shift within a stratum, and keep their digits on the columns about the stratum means.
    let rows = Columns { sets: about, failed: failed.to_vec(), groups: groups.to_vec() };
    Some((solution, Orthogonal { u, cov, rows: Some(Box::new(rows)), residuals: Vec::new() }, ok))
}

/// Whether two reports of one model show the same numbers, to far more digits than a standard error leaves meaningful.
pub(super) fn agree(a: &Cox, b: &Cox) -> bool {
    let near = |a: f64, b: f64, unit: f64| (a - b).abs() <= 1e-6 * unit;
    let relative = |a: f64, b: f64| near(a, b, b.abs().max(1.0));
    let all = |a: &[f64], b: &[f64]| a.iter().zip(b).all(|(a, b)| relative(*a, *b));
    let ph = |c: &Cox| {
        let test = c.ph_test();
        test.per_covariate.iter().map(|v| v.0).chain([test.global.0]).collect::<Vec<_>>()
    };
    a.coefficients.iter().zip(&b.coefficients).zip(&b.se).all(|((a, b), s)| near(*a, *b, *s))
        && a.se.iter().zip(&b.se).all(|(a, b)| near(*a, *b, *b))
        && near(a.log_likelihood, b.log_likelihood, 1e-3 * b.log_likelihood.abs().max(1.0))
        && relative(a.wald.0, b.wald.0)
        && relative(a.score.0, b.score.0)
        && a.curves.iter().zip(&b.curves).all(|(a, b)| all(&a.1, &b.1))
        && all(&a.martingale, &b.martingale)
        && all(&ph(a), &ph(b))
}

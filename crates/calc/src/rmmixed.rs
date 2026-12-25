//! Two-way mixed-design ANOVA: one between-subjects factor A and one repeated factor B (the "Repeat" box of
//! Origin's two-way repeated measures dialog unticked for one factor), with type III sums of squares and groups of
//! any sizes. Follows OriginLab's published algorithm page; see `docs/spec/statistics.md` section 26.
//!
//! The within part works on each subject's scores of the orthonormal contrasts of B, as [`crate::rmanova`] does:
//! the error matrix is pooled within the groups, B is tested on the unweighted mean of the group means and the
//! interaction on the differences of the group means. The between part is the one-way ANOVA of the subjects' means.

use crate::anova::{Comparison, MeansComparison, exact_t, ptukey_upper, qtukey};
use crate::hypothesis::mean_rounding;
use crate::rmanova::{
    RmBetween, RmEffect, RmError, RmLevel, RmTerm, f_upper, helmert, multivariate, multivariate_general, sphericity,
    within_effect,
};
use crate::util::{centred, rounding_ss};
use nalgebra::DMatrix;
use statrs::distribution::{ContinuousCDF, FisherSnedecor, StudentsT};

/// One pair of means to compare: `diff` is `mean(i) - mean(j)`, Origin's sign.
#[derive(Debug, Clone, Copy)]
pub(crate) struct PairIn {
    i: usize,
    j: usize,
    diff: f64,
    se: f64,
    noise: f64,
}

impl PairIn {
    /// The pair `(i, j)` of `means` with error mean square `ms`, `ni` and `nj` numbers behind each mean.
    pub(crate) fn new(i: usize, j: usize, means: &[f64], ms: f64, ni: usize, nj: usize) -> Self {
        Self::with_se(i, j, means, (ms * (1.0 / ni as f64 + 1.0 / nj as f64)).sqrt(), ni.max(nj))
    }

    fn with_se(i: usize, j: usize, means: &[f64], se: f64, n: usize) -> Self {
        let noise = mean_rounding(n, means[i].abs()).max(mean_rounding(n, means[j].abs()));
        PairIn { i, j, diff: means[i] - means[j], se, noise }
    }
}

/// The pairs `(0, 1), (0, 2), ..., (1, 2), ...` of `k` means, Origin's order.
pub(crate) fn all_pairs(k: usize, pair: impl Fn(usize, usize) -> PairIn) -> Vec<PairIn> {
    (0..k).flat_map(|i| (i + 1..k).map(move |j| (i, j))).map(|(i, j)| pair(i, j)).collect()
}

/// The comparisons of `pairs` with `df` error degrees of freedom, in a family of `k` means (Tukey, Scheffe) and `m`
/// pairs (Bonferroni, Dunn-Sidak, Holm), which may be larger than the pairs listed. The statistic is unsigned (q for
/// Tukey, |t| for the others). The Holm methods list the pairs by increasing p and step down with the threshold of
/// the pair's rank in `m`; with fewer pairs listed than `m` that is never looser than Holm over the list alone.
pub(crate) fn compare_pairs(
    pairs: &[PairIn],
    df: f64,
    k: usize,
    m: usize,
    method: MeansComparison,
    alpha: f64,
) -> Vec<Comparison> {
    if method == MeansComparison::Dunnett || !df.is_finite() || pairs.iter().any(|p| !p.diff.is_finite()) {
        return Vec::new();
    }
    let Ok(t_dist) = StudentsT::new(0.0, 1.0, df) else { return Vec::new() };
    let t_crit = |a: f64| t_dist.inverse_cdf(1.0 - a / 2.0);
    let (kf, mf) = (k as f64, m as f64);
    let q_crit = (method == MeansComparison::Tukey).then(|| qtukey(1.0 - alpha, kf, df));
    let scheffe = (method == MeansComparison::Scheffe).then(|| FisherSnedecor::new(kf - 1.0, df).ok()).flatten();
    let f_crit = scheffe.as_ref().map(|d| d.inverse_cdf(1.0 - alpha));
    let mut out: Vec<Comparison> = pairs
        .iter()
        .filter(|p| p.se.is_finite())
        .map(|p| {
            let t = if p.se == 0.0 { exact_t(p.diff, p.noise) } else { p.diff / p.se }.abs();
            let lsd = if t.is_infinite() { 0.0 } else { (2.0 * t_dist.cdf(-t)).min(1.0) };
            let (stat, prob, half) = match method {
                MeansComparison::Bonferroni => (t, (mf * lsd).min(1.0), t_crit(alpha / mf) * p.se),
                MeansComparison::Sidak => {
                    (t, 1.0 - (1.0 - lsd).powf(mf), t_crit(1.0 - (1.0 - alpha).powf(1.0 / mf)) * p.se)
                }
                MeansComparison::Tukey => {
                    let q = std::f64::consts::SQRT_2 * t;
                    let crit = q_crit.expect("found above");
                    (q, ptukey_upper(q, kf, df), crit / std::f64::consts::SQRT_2 * p.se)
                }
                MeansComparison::Scheffe => {
                    let f = t * t / (kf - 1.0);
                    let prob = if f.is_infinite() { 0.0 } else { scheffe.as_ref().map_or(f64::NAN, |d| d.sf(f)) };
                    (t, prob, f_crit.map_or(f64::NAN, |c| ((kf - 1.0) * c).sqrt()) * p.se)
                }
                MeansComparison::HolmBonferroni | MeansComparison::HolmSidak => (t, lsd, f64::NAN),
                MeansComparison::FisherLsd | MeansComparison::Dunnett => (t, lsd, t_crit(alpha) * p.se),
            };
            Comparison {
                i: p.i,
                j: p.j,
                diff: p.diff,
                se: p.se,
                stat,
                p: prob,
                lcl: p.diff - half,
                ucl: p.diff + half,
                alpha,
                significant: prob < alpha,
            }
        })
        .collect();
    if method.is_holm() {
        out.sort_by(|a, b| a.p.total_cmp(&b.p));
        let mut failed = false;
        for (rank, c) in out.iter_mut().enumerate() {
            let left = (m - rank.min(m - 1)) as f64;
            c.alpha =
                if method == MeansComparison::HolmSidak { 1.0 - (1.0 - alpha).powf(1.0 / left) } else { alpha / left };
            failed |= c.p.is_nan() || c.p >= c.alpha;
            c.significant = !failed;
        }
    }
    out
}

/// Which factor's levels a comparison within the cells runs over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RmVaries {
    /// The groups of the between factor A, compared at one level of B.
    Between,
    /// The levels of the repeated factor B, compared in one group.
    Within,
}

/// The whole analysis. In the effects and the level statistics [`RmTerm::A`] is the between-subjects factor,
/// [`RmTerm::B`] the repeated one and [`RmTerm::Ab`] their interaction; the cells are numbered by group, then by
/// level of B.
#[derive(Debug, Clone, PartialEq)]
pub struct RmMixed {
    /// Number of subjects.
    pub n: usize,
    /// Subjects in each group of A.
    pub sizes: Vec<usize>,
    /// Levels of B.
    pub levels: usize,
    /// B and, with the interaction, A*B; both have the one within-subjects error term. Mauchly's test is that of the
    /// error, so both carry the same.
    pub effects: Vec<RmEffect>,
    pub intercept: RmBetween,
    pub factor: RmBetween,
    /// The between-subjects error.
    pub error: RmBetween,
    /// Cell means, group by group.
    cells: Vec<f64>,
    /// The variance of each level of B pooled within the groups.
    variances: Vec<f64>,
}

/// Analyses `data` (one row per subject, one number per level of the repeated factor B); `group[s]` is the level of
/// the between-subjects factor A of subject `s`, counted from 0. `interaction` puts A*B in the model; without it the
/// model is A + subjects within A + B, so the within error holds the interaction too.
pub fn rm_anova_mixed(data: &[Vec<f64>], group: &[usize], interaction: bool) -> Result<RmMixed, RmError> {
    let n = data.len();
    let p = data.first().map_or(0, Vec::len);
    let k = group.iter().max().map_or(0, |g| g + 1);
    if n < 2 {
        return Err(RmError::TooFewSubjects);
    }
    if p < 2 || k < 2 {
        return Err(RmError::TooFewLevels);
    }
    if group.len() != n || data.iter().any(|r| r.len() != p || r.iter().any(|v| !v.is_finite())) {
        return Err(RmError::BadData);
    }
    let mut sizes = vec![0usize; k];
    for &g in group {
        sizes[g] += 1;
    }
    if sizes.contains(&0) {
        return Err(RmError::BadData);
    }
    if n <= k {
        return Err(RmError::TooFewSubjects);
    }
    let (nf, kf, pf) = (n as f64, k as f64, p as f64);
    let inverse_sizes: f64 = sizes.iter().map(|&s| 1.0 / s as f64).sum();
    // The number that multiplies the squared unweighted mean of the group means.
    let weight = kf * kf / inverse_sizes;
    let members = |g: usize| (0..n).filter(move |&s| group[s] == g);

    let all = data.concat();
    // Within subjects: the contrasts of the numbers about the subject's mean.
    let about: Vec<f64> = data.iter().flat_map(|row| centred(row)).collect();
    let noise = rounding_ss(&all, &about);
    let w = helmert(p);
    let d = p - 1;
    let z = DMatrix::from_row_slice(n, p, &about) * w.transpose();
    let group_means: Vec<Vec<f64>> = (0..k)
        .map(|g| (0..d).map(|j| members(g).map(|s| z[(s, j)]).sum::<f64>() / sizes[g] as f64).collect())
        .collect();
    let mut sscp = DMatrix::<f64>::zeros(d, d);
    for g in 0..k {
        for s in members(g) {
            for a in 0..d {
                for b in 0..d {
                    sscp[(a, b)] += (z[(s, a)] - group_means[g][a]) * (z[(s, b)] - group_means[g][b]);
                }
            }
        }
    }
    let weighted: Vec<f64> = (0..d).map(|j| (0..n).map(|s| z[(s, j)]).sum::<f64>() / nf).collect();
    let mut between_groups = DMatrix::<f64>::zeros(d, d);
    for g in 0..k {
        for a in 0..d {
            for b in 0..d {
                between_groups[(a, b)] +=
                    sizes[g] as f64 * (group_means[g][a] - weighted[a]) * (group_means[g][b] - weighted[b]);
            }
        }
    }
    if between_groups.trace() <= noise {
        between_groups.fill(0.0);
    }
    if sscp.trace() <= noise {
        sscp.fill(0.0);
    }
    // Without the interaction B is the plain mean over the subjects and the interaction is part of the error.
    let (b_mean, b_weight, error, rank) = if interaction {
        let unweighted: Vec<f64> = (0..d).map(|j| group_means.iter().map(|m| m[j]).sum::<f64>() / kf).collect();
        (unweighted, weight, sscp, k)
    } else {
        (weighted, nf, sscp + &between_groups, 1)
    };
    let v = n - rank;
    let s = &error / v as f64;
    let ss_b = b_weight * b_mean.iter().map(|m| m * m).sum::<f64>();
    let ss_b = if ss_b <= noise { 0.0 } else { ss_b };
    let spher = sphericity(&s, n, rank);
    let ss_error = error.trace();
    let mut effects =
        vec![within_effect(RmTerm::B, d, ss_b, d, ss_error, v * d, spher, multivariate(&s, &b_mean, b_weight, v))];
    if interaction {
        effects.push(within_effect(
            RmTerm::Ab,
            d,
            between_groups.trace(),
            (k - 1) * d,
            ss_error,
            v * d,
            spher,
            multivariate_general(&between_groups, &error, k - 1, v),
        ));
    }

    // Between subjects: the one-way ANOVA of the subjects' means, each counting for p numbers.
    let about_grand = centred(&all);
    let noise = rounding_ss(&all, &about_grand);
    let above_noise = |ss: f64| if ss <= noise { 0.0 } else { ss };
    let subject: Vec<f64> = about_grand.chunks(p).map(|r| r.iter().sum::<f64>() / pf).collect();
    let means: Vec<f64> = (0..k).map(|g| members(g).map(|s| subject[s]).sum::<f64>() / sizes[g] as f64).collect();
    let grand = crate::util::mean(&all);
    let mean_of_means = grand + means.iter().sum::<f64>() / kf;
    let subject_mean = crate::util::mean(&subject);
    let ss_a = above_noise(pf * (0..k).map(|g| sizes[g] as f64 * (means[g] - subject_mean).powi(2)).sum::<f64>());
    let ss_err = above_noise(pf * (0..n).map(|s| (subject[s] - means[group[s]]).powi(2)).sum::<f64>());
    let ss_int = above_noise(pf * weight * mean_of_means * mean_of_means);
    let df_error = (n - k) as f64;
    let ms_error = ss_err / df_error;
    let row = |ss: f64, df: f64| {
        let ms = ss / df;
        let f = if ms_error == 0.0 { if ms == 0.0 { f64::NAN } else { f64::INFINITY } } else { ms / ms_error };
        RmBetween { ss, df, mean_sq: ms, f, p: f_upper(f, df, df_error) }
    };
    let cells: Vec<f64> = (0..k)
        .flat_map(|g| (0..p).map(move |j| (g, j)))
        .map(|(g, j)| members(g).map(|s| data[s][j]).sum::<f64>() / sizes[g] as f64)
        .collect();
    let variances: Vec<f64> = (0..p)
        .map(|j| {
            let ss: f64 = (0..k)
                .map(|g| {
                    let v: Vec<f64> = members(g).map(|s| data[s][j]).collect();
                    centred(&v).iter().map(|x| x * x).sum::<f64>()
                })
                .sum();
            ss / df_error
        })
        .collect();
    Ok(RmMixed {
        n,
        sizes,
        levels: p,
        effects,
        intercept: row(ss_int, 1.0),
        factor: row(ss_a, (k - 1) as f64),
        error: RmBetween { ss: ss_err, df: df_error, mean_sq: ms_error, f: f64::NAN, p: f64::NAN },
        cells,
        variances,
    })
}

impl RmMixed {
    pub fn interaction(&self) -> bool {
        self.effects.len() > 1
    }

    /// The effect of `term` (B or A*B), when it is in the model.
    pub fn effect(&self, term: RmTerm) -> Option<&RmEffect> {
        self.effects.iter().find(|e| e.term == term)
    }

    /// Number of groups (A), levels (B) or cells (A*B).
    pub fn level_count(&self, term: RmTerm) -> usize {
        match term {
            RmTerm::A => self.sizes.len(),
            RmTerm::B => self.levels,
            RmTerm::Ab => self.cells.len(),
        }
    }

    /// The mean of level `j` of B: with the interaction the unweighted mean of the groups' cell means (the least
    /// squares mean of the type III model), without it the mean of all subjects. With equal groups they agree.
    fn level_b(&self, j: usize) -> f64 {
        let p = self.levels;
        let cell = |g: usize| self.cells[g * p + j];
        if self.interaction() {
            (0..self.sizes.len()).map(cell).sum::<f64>() / self.sizes.len() as f64
        } else {
            (0..self.sizes.len()).map(|g| self.sizes[g] as f64 * cell(g)).sum::<f64>() / self.n as f64
        }
    }

    /// The factor `f` with which a variance gives the variance of a level mean of B: `sum(1/n_i) / k^2`, or
    /// `1 / N` without the interaction (both `1 / N` with equal groups).
    fn level_b_factor(&self) -> f64 {
        if self.interaction() {
            let k = self.sizes.len() as f64;
            self.sizes.iter().map(|&s| 1.0 / s as f64).sum::<f64>() / (k * k)
        } else {
            1.0 / self.n as f64
        }
    }

    /// Mean, standard error and `1 - alpha` limits (t with `N - k` degrees of freedom) of every level of a term
    /// (every cell for the interaction). The standard errors are those of the model: for a group, the square root of
    /// the between error mean square over `p n_i`; for a level of B and a cell, from the variances pooled within the
    /// groups.
    pub fn level_stats(&self, term: RmTerm, alpha: f64) -> Vec<RmLevel> {
        let t = StudentsT::new(0.0, 1.0, self.error.df).map_or(f64::NAN, |d| d.inverse_cdf(1.0 - alpha / 2.0));
        let p = self.levels;
        (0..self.level_count(term))
            .map(|i| {
                let (mean, var) = match term {
                    RmTerm::A => (
                        self.cells[i * p..(i + 1) * p].iter().sum::<f64>() / p as f64,
                        self.error.mean_sq / (p * self.sizes[i]) as f64,
                    ),
                    RmTerm::B => (self.level_b(i), self.variances[i] * self.level_b_factor()),
                    RmTerm::Ab => (self.cells[i], self.variances[i % p] / self.sizes[i / p] as f64),
                };
                let se = var.sqrt();
                RmLevel { mean, se, lcl: mean - t * se, ucl: mean + t * se }
            })
            .collect()
    }

    /// Pairwise comparisons of the groups (A, with the between error) or of the levels of B (with the within error
    /// alone, as in Origin's printed table). Returns the degrees of freedom and the pairs; Dunnett is not offered.
    pub fn compare_factor(&self, term: RmTerm, method: MeansComparison, alpha: f64) -> (f64, Vec<Comparison>) {
        let p = self.levels;
        let means: Vec<f64> = self.level_stats(term, alpha).iter().map(|l| l.mean).collect();
        let k = means.len();
        let (df, pairs) = match term {
            RmTerm::A => {
                let ms = self.error.mean_sq;
                let pair = |i, j| PairIn::new(i, j, &means, ms, p * self.sizes[i], p * self.sizes[j]);
                (self.error.df, all_pairs(k, pair))
            }
            RmTerm::B => {
                let Some(row) = self.effect(term).map(|e| e.rows[0]) else { return (f64::NAN, Vec::new()) };
                let se = (2.0 * row.mean_sq_error * self.level_b_factor()).sqrt();
                (row.df_error, all_pairs(k, |i, j| PairIn::with_se(i, j, &means, se, self.n)))
            }
            RmTerm::Ab => return (f64::NAN, Vec::new()),
        };
        (df, compare_pairs(&pairs, df, k, k * (k - 1) / 2, method, alpha))
    }

    /// The simple effects of the model with the interaction. [`RmVaries::Within`] compares the levels of B in group
    /// `at` with the within error; [`RmVaries::Between`] compares the groups at level `at` of B with the variance of
    /// that level pooled within the groups (the exact test there). The family of the single-step methods is all
    /// pairs of cells. Origin prints no such table for a mixed design: these choices are Argos's.
    pub fn compare_cells(
        &self,
        varies: RmVaries,
        at: usize,
        method: MeansComparison,
        alpha: f64,
    ) -> (f64, Vec<Comparison>) {
        let (k, p) = (self.sizes.len(), self.levels);
        let none = (f64::NAN, Vec::new());
        let Some(row) = self.effect(RmTerm::Ab).and(self.effect(RmTerm::B)).map(|e| e.rows[0]) else { return none };
        let (df, pairs) = match varies {
            RmVaries::Within if at < k => {
                let means = &self.cells[at * p..(at + 1) * p];
                let n = self.sizes[at];
                let pair = |i, j| PairIn::new(i, j, means, row.mean_sq_error, n, n);
                (row.df_error, all_pairs(p, pair))
            }
            RmVaries::Between if at < p => {
                let means: Vec<f64> = (0..k).map(|g| self.cells[g * p + at]).collect();
                let ms = self.variances[at];
                (self.error.df, all_pairs(k, |i, j| PairIn::new(i, j, &means, ms, self.sizes[i], self.sizes[j])))
            }
            _ => return none,
        };
        let cells = k * p;
        (df, compare_pairs(&pairs, df, cells, cells * (cells - 1) / 2, method, alpha))
    }
}

//! Pairwise comparisons after the rank tests: Dunn's test (after Kruskal-Wallis, the median test and Friedman) and
//! the Wilcoxon-Nemenyi-McDonald-Thompson test (after Friedman).
//!
//! Origin's dialogs offer both, but its help prints no formula, so these are the textbook ones (Dunn 1964;
//! Hollander and Wolfe, large-sample form). The p-value adjustment of Dunn's test is a choice; Origin's own is not
//! known. Checked against numpy and scipy (`tests/reference_rank_comparisons.rs`), not measured in Origin.

use crate::anova::ptukey_upper;
use crate::nonparam::midranks;
use statrs::distribution::{ContinuousCDF, Normal};

/// How the p-values of all pairs of Dunn's test are adjusted for their number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PAdjust {
    None,
    #[default]
    Bonferroni,
    Holm,
}

impl PAdjust {
    pub const ALL: [PAdjust; 3] = [PAdjust::Bonferroni, PAdjust::Holm, PAdjust::None];

    pub fn label(self) -> &'static str {
        match self {
            PAdjust::None => "None",
            PAdjust::Bonferroni => "Bonferroni",
            PAdjust::Holm => "Holm",
        }
    }
}

/// The adjusted p-values of `p`, in the same order. Holm: the `r`-th smallest of `m` (from 0) times `m - r`, never
/// below the one before it; both are at most 1.
pub fn adjust_p(p: &[f64], how: PAdjust) -> Vec<f64> {
    let m = p.len();
    match how {
        PAdjust::None => p.to_vec(),
        PAdjust::Bonferroni => p.iter().map(|&v| (v * m as f64).min(1.0)).collect(),
        PAdjust::Holm => {
            let mut order: Vec<usize> = (0..m).collect();
            order.sort_by(|&a, &b| p[a].total_cmp(&p[b]));
            let mut out = vec![0.0; m];
            let mut so_far = 0.0_f64;
            for (r, &i) in order.iter().enumerate() {
                so_far = so_far.max((p[i] * (m - r) as f64).min(1.0));
                out[i] = so_far;
            }
            out
        }
    }
}

/// One compared pair of groups (or treatments).
#[derive(Debug, Clone, PartialEq)]
pub struct RankPair {
    pub i: usize,
    pub j: usize,
    /// Mean rank of group `j` minus that of group `i`.
    pub diff: f64,
    /// Standard error of `diff`.
    pub se: f64,
    /// Dunn: Z, `diff / se`. Nemenyi: the studentized range q, `sqrt 2 |diff| / se`.
    pub stat: f64,
    /// The p-value of this pair alone (Dunn). Nemenyi's is already one for all pairs.
    pub p: f64,
    /// The p-value after the adjustment for the number of pairs.
    pub p_adjusted: f64,
}

/// The pairs in the order of the ANOVA comparisons: (1,2), (1,3), (2,3), (1,4), ...
fn pairs(k: usize) -> impl Iterator<Item = (usize, usize)> {
    (1..k).flat_map(|j| (0..j).map(move |i| (i, j)))
}

fn z_pairs(mean_ranks: &[f64], se: impl Fn(usize, usize) -> f64, adjust: PAdjust) -> Vec<RankPair> {
    let normal = Normal::new(0.0, 1.0).expect("standard normal");
    let mut out: Vec<RankPair> = pairs(mean_ranks.len())
        .map(|(i, j)| {
            let diff = mean_ranks[j] - mean_ranks[i];
            let se = se(i, j);
            // No spread at all (every number tied): nothing differs.
            let z = if se > 0.0 { diff / se } else { 0.0 };
            let p = if se > 0.0 { (2.0 * normal.cdf(-z.abs())).min(1.0) } else { 1.0 };
            RankPair { i, j, diff, se, stat: z, p, p_adjusted: p }
        })
        .collect();
    let adjusted = adjust_p(&out.iter().map(|c| c.p).collect::<Vec<_>>(), adjust);
    for (c, a) in out.iter_mut().zip(adjusted) {
        c.p_adjusted = a;
    }
    out
}

/// Dunn's test of independent groups on the ranks of all numbers together (NaN ignored), with the correction for
/// ties: `se^2 = (N (N + 1) / 12 - sum(t^3 - t) / (12 (N - 1))) (1 / n_i + 1 / n_j)`. Empty when there are fewer
/// than two groups or a group has no number.
pub fn dunn(groups: &[&[f64]], adjust: PAdjust) -> Vec<RankPair> {
    let data: Vec<Vec<f64>> = groups.iter().map(|g| g.iter().copied().filter(|v| !v.is_nan()).collect()).collect();
    if data.len() < 2 || data.iter().any(Vec::is_empty) {
        return Vec::new();
    }
    let pooled: Vec<f64> = data.iter().flatten().copied().collect();
    let (ranks, ties) = midranks(&pooled);
    let n = pooled.len() as f64;
    let mut at = 0;
    let means: Vec<f64> = data
        .iter()
        .map(|g| {
            let sum: f64 = ranks[at..at + g.len()].iter().sum();
            at += g.len();
            sum / g.len() as f64
        })
        .collect();
    let tie: f64 = ties.iter().map(|&t| (t as f64).powi(3) - t as f64).sum();
    // All numbers equal: the variance is zero, and must not be a rounding error of it.
    let variance = if ties.first() == Some(&pooled.len()) {
        0.0
    } else {
        (n * (n + 1.0) / 12.0 - tie / (12.0 * (n - 1.0))).max(0.0)
    };
    z_pairs(&means, |i, j| (variance * (1.0 / data[i].len() as f64 + 1.0 / data[j].len() as f64)).sqrt(), adjust)
}

/// Dunn's test after Friedman, from the rank sums of `k` treatments in `n` blocks: the standard error of a
/// difference of rank sums is `sqrt(n k (k + 1) / 6)`. No correction for ties, as the Friedman statistic has none.
pub fn dunn_blocks(rank_sums: &[f64], n: usize, adjust: PAdjust) -> Vec<RankPair> {
    let (nf, k) = (n as f64, rank_sums.len() as f64);
    if n == 0 || rank_sums.len() < 2 {
        return Vec::new();
    }
    let means: Vec<f64> = rank_sums.iter().map(|s| s / nf).collect();
    let se = (k * (k + 1.0) / (6.0 * nf)).sqrt();
    z_pairs(&means, |_, _| se, adjust)
}

/// The Wilcoxon-Nemenyi-McDonald-Thompson test after Friedman, large-sample form:
/// `q = |R_i - R_j| / sqrt(n k (k + 1) / 12)` (rank sums) against the studentized range of `k` means with infinite
/// degrees of freedom. No correction for ties.
pub fn nemenyi(rank_sums: &[f64], n: usize) -> Vec<RankPair> {
    let k = rank_sums.len() as f64;
    let mut out = dunn_blocks(rank_sums, n, PAdjust::None);
    for c in &mut out {
        c.stat = std::f64::consts::SQRT_2 * c.diff.abs() / c.se;
        c.p = ptukey_upper(c.stat, k, f64::INFINITY);
        c.p_adjusted = c.p;
    }
    out
}

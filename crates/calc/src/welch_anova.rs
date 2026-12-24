//! Welch's one-way ANOVA for groups with different variances, and the Games-Howell comparison of its means: what
//! Origin's One-Way ANOVA gives with "Equal Variance Assumed" switched off (`docs/spec/statistics.md`, section 2.3).
//!
//! OriginLab names the two methods but publishes no formulas, so these are the textbook ones (Welch 1951; Games and
//! Howell 1976), as R's `oneway.test`, scipy and pingouin compute them. With `w = n / s^2` of each of the `k` groups,
//! `W` their sum, `m` the mean of the group means weighted by `w` and `L = sum (1 - w / W)^2 / (n - 1)`:
//! `F = (sum w (mean - m)^2 / (k - 1)) / (1 + 2 (k - 2) L / (k^2 - 1))` with `k - 1` and `(k^2 - 1) / (3 L)` degrees of
//! freedom. A pair has the standard error `sqrt(si^2 / ni + sj^2 / nj)` and Satterthwaite's degrees of freedom; its q,
//! `sqrt 2 |diff| / se`, follows the studentized range of `k` means.

use crate::anova::{Comparison, exact_t, f_probability, ptukey_upper, qtukey, sums_of_squares};
use crate::hypothesis::{SampleStats, mean_rounding};
use crate::power::t_upper_point;
use crate::util::{centred, largest, mean};

/// Why Welch's ANOVA could not be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WelchError {
    /// Fewer than two groups.
    TooFewGroups,
    /// A group without two numbers has no variance.
    TooFewData { group: usize, n: usize },
    /// A number is infinite.
    NotFinite,
}

impl std::fmt::Display for WelchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WelchError::TooFewGroups => write!(f, "an ANOVA needs at least two groups"),
            WelchError::TooFewData { group, n } => write!(
                f,
                "Welch's ANOVA needs the variance of every group, so at least two numbers in each; group {} has {n}",
                group + 1
            ),
            WelchError::NotFinite => write!(f, "Welch's ANOVA needs finite numbers"),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WelchAnova {
    /// Descriptive statistics of each group, in the order given.
    pub groups: Vec<SampleStats>,
    /// NaN, as `df2` and `p`, when a group has no variance: its weight would be infinite.
    pub f: f64,
    pub df1: f64,
    pub df2: f64,
    pub p: f64,
    /// The first group without variance.
    pub constant: Option<usize>,
    /// The variances are over this common unit.
    unit: f64,
    centres: Vec<Centre>,
    variances: Vec<f64>,
}

/// A mean in two parts, so that a difference of two means carries the rounding of their own groups only and not that of
/// the level or of a group far away.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Centre {
    /// The rounded mean.
    near: f64,
    /// The mean of what the numbers of the group differ from it.
    rest: f64,
    /// How far the rounding of the numbers and of these sums can move the mean.
    rounding: f64,
}

impl Centre {
    fn of(group: &[f64]) -> Self {
        let near = mean(group);
        let about: Vec<f64> = group.iter().map(|v| v - near).collect();
        let rounding = 2.0 * f64::EPSILON * largest(group) + mean_rounding(group.len(), largest(&about));
        Centre { near, rest: mean(&about), rounding }
    }

    /// `self - other`; 0 when it is not more than rounding.
    fn minus(&self, other: &Centre) -> f64 {
        let diff = (self.near - other.near) + (self.rest - other.rest);
        if diff.abs() <= self.rounding + other.rounding { 0.0 } else { diff }
    }
}

/// A pair of [`WelchAnova::games_howell`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GamesHowell {
    /// `stat` is the studentized range q.
    pub pair: Comparison,
    /// Satterthwaite's degrees of freedom (NaN when neither group varies).
    pub df: f64,
}

/// Welch's one-way ANOVA of the groups; NaN entries are ignored.
pub fn welch_anova(groups: &[&[f64]]) -> Result<WelchAnova, WelchError> {
    if groups.len() < 2 {
        return Err(WelchError::TooFewGroups);
    }
    let numbers: Vec<Vec<f64>> = groups.iter().map(|g| g.iter().copied().filter(|v| !v.is_nan()).collect()).collect();
    if let Some(group) = numbers.iter().position(|g| g.len() < 2) {
        return Err(WelchError::TooFewData { group, n: numbers[group].len() });
    }
    let about = centred(&numbers.concat());
    if about.iter().any(|v| !v.is_finite()) {
        return Err(WelchError::NotFinite);
    }
    let stats: Vec<SampleStats> = numbers.iter().map(|g| SampleStats::of(g)).collect();
    let widest = largest(&about);
    let unit = if widest > 0.0 { widest } else { 1.0 };
    let level = numbers.iter().fold(0.0_f64, |m, g| m.max(largest(g)));
    let equal_means = sums_of_squares(&numbers, level).0 == 0.0;
    let mut rest = &about[..];
    let means: Vec<f64> = numbers
        .iter()
        .map(|g| {
            let (group, after) = rest.split_at(g.len());
            rest = after;
            if equal_means { 0.0 } else { mean(group) / unit }
        })
        .collect();
    let centres = if equal_means {
        vec![Centre { near: 0.0, rest: 0.0, rounding: 0.0 }; numbers.len()]
    } else {
        numbers.iter().map(|g| Centre::of(g)).collect()
    };
    let variances: Vec<f64> = stats.iter().map(|s| (s.sd / unit).powi(2)).collect();

    let k = stats.len() as f64;
    let df1 = k - 1.0;
    let constant = variances.iter().position(|v| *v == 0.0);
    let (mut f, mut df2, mut p) = (f64::NAN, f64::NAN, f64::NAN);
    if constant.is_none() {
        // Over the largest weight, so that the weights of very small variances stay in range.
        let least = stats.iter().zip(&variances).map(|(s, v)| v / s.n as f64).fold(f64::INFINITY, f64::min);
        let w: Vec<f64> = stats.iter().zip(&variances).map(|(s, v)| least / (v / s.n as f64)).collect();
        let total: f64 = w.iter().sum();
        let centre = w.iter().zip(&means).map(|(w, m)| w * m).sum::<f64>() / total;
        let between: f64 = w.iter().zip(&means).map(|(w, m)| w * (m - centre).powi(2)).sum::<f64>() / least / df1;
        let l: f64 = (0..w.len())
            .map(|i| {
                let others: f64 = w.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, v)| v).sum();
                (others / total).powi(2) / (stats[i].n as f64 - 1.0)
            })
            .sum();
        f = between / (1.0 + 2.0 * (k - 2.0) * l / (k * k - 1.0));
        df2 = (k * k - 1.0) / (3.0 * l);
        p = f_probability(f, df1, df2);
    }
    Ok(WelchAnova { groups: stats, f, df1, df2, p, constant, unit, centres, variances })
}

/// The point of the studentized range with the share `alpha` above it: [`qtukey`], found in a few steps, because every pair
/// has its own degrees of freedom. The logarithm of the tail is nearly a line in the logarithm of the point; the start is
/// Bonferroni's point for all pairs, which is a little too large.
fn range_point(alpha: f64, k: f64, df: f64) -> f64 {
    let gap = |x: f64| ptukey_upper(x.exp(), k, df).ln() - alpha.ln();
    let start = t_upper_point(alpha / (k * (k - 1.0)), df).map(|t| (std::f64::consts::SQRT_2 * t).ln());
    if let Some(mut x) = start.filter(|x| x.is_finite()) {
        let (mut last, mut g_last) = (x - 0.03, gap(x - 0.03));
        for _ in 0..30 {
            let g = gap(x);
            let next = x - (g * (x - last) / (g - g_last)).clamp(-1.0, 1.0);
            if !next.is_finite() {
                break;
            }
            if (next - x).abs() < 1e-9 {
                return next.exp();
            }
            (last, g_last, x) = (x, g, next);
        }
    }
    qtukey(1.0 - alpha, k, df)
}

impl WelchAnova {
    /// The Games-Howell comparison of every pair of means, in the order of [`crate::Anova::compare`].
    pub fn games_howell(&self, alpha: f64) -> Vec<GamesHowell> {
        let k = self.groups.len();
        let mut out = Vec::with_capacity(k * (k - 1) / 2);
        for j in 1..k {
            for i in 0..j {
                let (gi, gj) = (&self.groups[i], &self.groups[j]);
                let (vi, vj) = (self.variances[i] / gi.n as f64, self.variances[j] / gj.n as f64);
                let (fi, fj) = (gi.n as f64 - 1.0, gj.n as f64 - 1.0);
                let diff = self.centres[j].minus(&self.centres[i]) / self.unit;
                let se = (vi + vj).sqrt();
                let (share_i, share_j) = (vi / (vi + vj), vj / (vi + vj));
                // It lies between the smaller of the two and their sum; rounding must not take it below.
                let df = (1.0 / (share_i * share_i / fi + share_j * share_j / fj)).max(fi.min(fj));
                let df = if se > 0.0 { df } else { f64::NAN };
                let t = if se > 0.0 { diff.abs() / se } else { exact_t(diff.abs(), 0.0) };
                let q = std::f64::consts::SQRT_2 * t;
                let p = if se > 0.0 {
                    ptukey_upper(q, k as f64, df)
                } else if t == 0.0 {
                    1.0
                } else {
                    0.0
                };
                let half =
                    if se > 0.0 { range_point(alpha, k as f64, df) / std::f64::consts::SQRT_2 * se } else { 0.0 };
                let u = self.unit;
                let pair = Comparison {
                    i,
                    j,
                    diff: diff * u,
                    se: se * u,
                    stat: q,
                    p,
                    lcl: (diff - half) * u,
                    ucl: (diff + half) * u,
                    alpha,
                    significant: p < alpha,
                };
                out.push(GamesHowell { pair, df });
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_point_is_the_inverse_of_the_tail() {
        for alpha in [0.4, 0.1, 0.05, 1e-3, 1e-4] {
            for k in [2.0, 3.0, 8.0, 25.0] {
                for df in [1.0, 1.7, 3.0, 12.4, 300.0, 6000.0] {
                    let q = range_point(alpha, k, df);
                    let p = ptukey_upper(q, k, df);
                    assert!((p / alpha - 1.0).abs() < 1e-7, "{alpha} {k} {df}: {q} has {p}");
                }
            }
        }
        // scipy, `studentized_range.isf(0.05, 25, 1.7)`.
        assert!((range_point(0.05, 25.0, 1.7) / 21.875420892261545 - 1.0).abs() < 1e-8);
        assert!((range_point(0.05, 4.0, 10.0) - qtukey(0.95, 4.0, 10.0)).abs() < 1e-7);
    }
}

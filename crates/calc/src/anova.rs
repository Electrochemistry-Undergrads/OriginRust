//! One-way analysis of variance with the usual means comparisons.
//!
//! The summary table, the descriptive statistics of the groups and the means comparisons (Tukey,
//! Bonferroni, Sidak, Fisher's least significant difference, Scheffe) follow what Origin
//! reports for "One-Way ANOVA" (see `docs/spec/statistics.md`).

use crate::effectsize::{EffectSize, effect_size};
use crate::hypothesis::{SampleStats, mean_rounding};
use crate::power::anova_term_powers;
use crate::util::{centred, largest, mean, rounding_at};
use statrs::distribution::{ContinuousCDF, FisherSnedecor, Normal, StudentsT};
use statrs::function::gamma::ln_gamma;
use std::collections::BTreeSet;

/// The rows of the ANOVA summary table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnovaRow {
    pub df: f64,
    pub sum_sq: f64,
    pub mean_sq: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Anova {
    /// Descriptive statistics of each group, in the order given.
    pub groups: Vec<SampleStats>,
    /// Between groups ("Model" in Origin's table).
    pub model: AnovaRow,
    /// Within groups ("Error").
    pub error: AnovaRow,
    /// Corrected total.
    pub total: AnovaRow,
    pub f: f64,
    pub p: f64,
    /// Share of the total variation that the groups explain: `SS model / SS total`.
    pub r_squared: f64,
    /// Square root of the error mean square.
    pub root_mse: f64,
    /// `root_mse` divided by the grand mean.
    pub cov: f64,
    pub grand_mean: f64,
}

/// The method of a means comparison.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeansComparison {
    Tukey,
    Bonferroni,
    Sidak,
    /// Fisher's least significant difference: no adjustment for the number of comparisons.
    FisherLsd,
    Scheffe,
    /// Holm's step-down procedure with the Bonferroni thresholds `alpha / (m - rank)`.
    HolmBonferroni,
    /// Holm's step-down procedure with the Sidak thresholds `1 - (1 - alpha)^(1 / (m - rank))`.
    HolmSidak,
    /// Dunnett: every group against one control group (the first group unless the caller says otherwise),
    /// with simultaneous confidence intervals. See [`crate::dunnett`]. Not in Origin's independent one-way ANOVA (an Argos extension); statistic, labels and control follow its repeated-measures Dunnett.
    Dunnett,
}

impl MeansComparison {
    /// The five single-step methods; the Holm methods are listed apart in [`MeansComparison::WITH_HOLM`].
    pub const ALL: [MeansComparison; 5] = [
        MeansComparison::Tukey,
        MeansComparison::Bonferroni,
        MeansComparison::Sidak,
        MeansComparison::FisherLsd,
        MeansComparison::Scheffe,
    ];

    /// Every method of the one-way ANOVA, Origin's order.
    pub const WITH_HOLM: [MeansComparison; 7] = [
        MeansComparison::Tukey,
        MeansComparison::Bonferroni,
        MeansComparison::Sidak,
        MeansComparison::FisherLsd,
        MeansComparison::Scheffe,
        MeansComparison::HolmBonferroni,
        MeansComparison::HolmSidak,
    ];

    /// [`MeansComparison::WITH_HOLM`] and Dunnett's many-to-one test (an Argos extension, measured in Origin's repeated-measures ANOVA only).
    pub const WITH_DUNNETT: [MeansComparison; 8] = [
        MeansComparison::Tukey,
        MeansComparison::Bonferroni,
        MeansComparison::Sidak,
        MeansComparison::FisherLsd,
        MeansComparison::Scheffe,
        MeansComparison::HolmBonferroni,
        MeansComparison::HolmSidak,
        MeansComparison::Dunnett,
    ];

    /// True for the step-down methods: their table is sorted by p-value and has no confidence limits.
    pub fn is_holm(self) -> bool {
        matches!(self, MeansComparison::HolmBonferroni | MeansComparison::HolmSidak)
    }

    pub fn label(self) -> &'static str {
        match self {
            MeansComparison::HolmBonferroni => "Bonferroni-Holm",
            MeansComparison::HolmSidak => "Sidak-Holm",
            MeansComparison::Dunnett => "Dunnett",
            MeansComparison::Tukey => "Tukey",
            MeansComparison::Bonferroni => "Bonferroni",
            MeansComparison::Sidak => "Sidak",
            MeansComparison::FisherLsd => "Fisher LSD",
            MeansComparison::Scheffe => "Scheffe",
        }
    }
}

/// One pairwise comparison of the means of group `i` and group `j` (`i < j`, counted from 0).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Comparison {
    pub i: usize,
    pub j: usize,
    /// `mean(j) - mean(i)`.
    pub diff: f64,
    /// Standard error of the difference, `sqrt(MSE (1/ni + 1/nj))`.
    pub se: f64,
    /// The statistic the p-value comes from: the studentized range q for Tukey, F for Scheffe, |t| for the others.
    pub stat: f64,
    pub p: f64,
    /// Lower and upper limit of the confidence interval (NaN for the Holm methods, which have none).
    pub lcl: f64,
    pub ucl: f64,
    /// The significance level this comparison was judged at: the nominal level, or for the Holm methods the
    /// threshold of its rank in the sorted list.
    pub alpha: f64,
    /// True where `p < alpha` (for the Holm methods: where this and every smaller p-value are below their thresholds).
    pub significant: bool,
}

/// Why an ANOVA could not be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnovaError {
    /// Fewer than two groups.
    TooFewGroups,
    /// A group has no numbers.
    EmptyGroup(usize),
    /// Every group has one number: there is no within-group variation to compare with.
    NoReplication,
    /// The numbers are so large or so small that their squares do not fit a double (finite numbers only).
    OutOfRange,
}

impl std::fmt::Display for AnovaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AnovaError::TooFewGroups => write!(f, "an ANOVA needs at least two groups"),
            AnovaError::EmptyGroup(i) => write!(f, "group {} has no numbers", i + 1),
            AnovaError::NoReplication => {
                write!(f, "every group has a single number; the ANOVA needs at least one group with two")
            }
            AnovaError::OutOfRange => write!(
                f,
                "the numbers are too large or too small for sums of squares; divide or multiply them by a constant first"
            ),
        }
    }
}

/// The sums of squares between and within groups of numbers rounded at `level`; one that is rounding is 0. They are
/// those of the numbers about their mean: means near 1e12 have few digits left for them.
pub(crate) fn sums_of_squares(groups: &[Vec<f64>], level: f64) -> (f64, f64) {
    let about = centred(&groups.concat());
    let (mut between, mut within, mut rest) = (0.0, 0.0, &about[..]);
    for g in groups {
        let (group, after) = rest.split_at(g.len());
        between += g.len() as f64 * mean(group).powi(2);
        within += centred(group).iter().map(|v| v * v).sum::<f64>();
        rest = after;
    }
    let noise = rounding_at(about.len(), level, about.iter().map(|v| v * v).sum());
    let above_noise = |ss: f64| if ss <= noise { 0.0 } else { ss };
    (above_noise(between), above_noise(within))
}

/// The upper tail of F; 0 for an infinite F (no error) and NaN for one that does not exist (0/0, no degrees of freedom).
pub(crate) fn f_probability(f: f64, df1: f64, df2: f64) -> f64 {
    if f.is_nan() {
        f64::NAN
    } else if f.is_infinite() {
        0.0
    } else {
        FisherSnedecor::new(df1, df2).map_or(f64::NAN, |d| d.sf(f))
    }
}

/// One-way ANOVA of the groups; NaN entries are ignored.
pub fn anova_one_way(groups: &[&[f64]]) -> Result<Anova, AnovaError> {
    if groups.len() < 2 {
        return Err(AnovaError::TooFewGroups);
    }
    let stats: Vec<SampleStats> = groups.iter().map(|g| SampleStats::of(g)).collect();
    if let Some(i) = stats.iter().position(|s| s.n == 0) {
        return Err(AnovaError::EmptyGroup(i));
    }
    let k = stats.len() as f64;
    let n: f64 = stats.iter().map(|s| s.n as f64).sum();
    if n <= k {
        return Err(AnovaError::NoReplication);
    }
    let grand_mean = if stats.iter().all(|s| s.mean == stats[0].mean) {
        stats[0].mean
    } else {
        stats.iter().map(|s| s.mean * s.n as f64).sum::<f64>() / n
    };
    let numbers: Vec<Vec<f64>> = groups.iter().map(|g| g.iter().copied().filter(|v| !v.is_nan()).collect()).collect();
    // The squares of the deviations from the mean must fit a double: refuse finite numbers whose spread (largest
    // minus smallest) would overflow or whose squares would vanish. Equal numbers have no spread and are not refused.
    // Infinite input keeps its own handling (the comparisons of such data must not panic: its test).
    let all: Vec<f64> = numbers.iter().flatten().copied().collect();
    if all.iter().all(|v| v.is_finite()) {
        let lo = all.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = all.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if lo < hi {
            let spread = hi - lo;
            if !spread.is_finite() || spread > 1e150 || spread < 1e-150 {
                return Err(AnovaError::OutOfRange);
            }
        }
    }
    let level = numbers.iter().fold(0.0_f64, |m, g| m.max(largest(g)));
    let (ss_model, ss_error) = sums_of_squares(&numbers, level);
    let (df_model, df_error) = (k - 1.0, n - k);
    let (ms_model, ms_error) = (ss_model / df_model, ss_error / df_error);
    let f = ms_model / ms_error;
    let p = f_probability(f, df_model, df_error);
    let ss_total = ss_model + ss_error;
    let root_mse = ms_error.sqrt();
    Ok(Anova {
        groups: stats,
        model: AnovaRow { df: df_model, sum_sq: ss_model, mean_sq: ms_model },
        error: AnovaRow { df: df_error, sum_sq: ss_error, mean_sq: ms_error },
        total: AnovaRow { df: n - 1.0, sum_sq: ss_total, mean_sq: ss_total / (n - 1.0) },
        f,
        p,
        r_squared: ss_model / ss_total,
        root_mse,
        cov: root_mse / grand_mean,
        grand_mean,
    })
}

impl Anova {
    /// Power of the F test at the level `alpha` for designs of `sizes` numbers in all groups together (see
    /// [`crate::power::anova_term_powers`]).
    pub fn powers(&self, alpha: f64, sizes: &[f64]) -> Vec<f64> {
        let (n, groups) = (self.total.df + 1.0, self.groups.len() as f64);
        anova_term_powers((self.model.sum_sq, self.model.df), self.error.mean_sq, n, groups, alpha, sizes)
    }

    /// The effect sizes of the factor.
    pub fn effect_size(&self) -> EffectSize {
        let part = |r: &AnovaRow| (r.sum_sq, r.df);
        effect_size(part(&self.model), part(&self.error), self.total.sum_sq, self.total.df + 1.0)
    }

    /// All pairwise comparisons of the group means with the given method, at significance level `alpha`
    /// (the confidence level of the intervals is `1 - alpha`). Pairs come in Origin's order: (1,2), (1,3), (2,3), (1,4), (2,4), (3,4), ...
    pub fn compare(&self, method: MeansComparison, alpha: f64) -> Vec<Comparison> {
        self.compare_with_control(method, 0, alpha)
    }

    /// Like [`Anova::compare`]; `control` (counted from 0) is the control group of Dunnett's test and
    /// ignored by the other methods.
    pub fn compare_with_control(&self, method: MeansComparison, control: usize, alpha: f64) -> Vec<Comparison> {
        let levels: Vec<(usize, f64)> = self.groups.iter().map(|g| (g.n, g.mean)).collect();
        let mut out = if method == MeansComparison::Dunnett {
            compare_to_control(&levels, control, self.error.mean_sq, self.error.df, alpha)
        } else {
            compare_means(&levels, self.error.mean_sq, self.error.df, method, alpha)
        };
        // The one-way table reports the size of the statistic; the two-way table keeps the sign.
        if !method.is_holm() {
            for c in &mut out {
                c.stat = c.stat.abs();
            }
        }
        out
    }
}

/// The rounding of a difference of two of the means.
fn mean_noise(levels: &[(usize, f64)]) -> f64 {
    levels.iter().fold(0.0, |m, l| f64::max(m, mean_rounding(l.0, l.1.abs())))
}

/// The t statistic of a difference without error: 0 for equal means (up to rounding), infinite otherwise.
pub(crate) fn exact_t(diff: f64, noise: f64) -> f64 {
    if diff.abs() <= noise { 0.0 } else { f64::INFINITY.copysign(diff) }
}

/// All pairwise comparisons of means, the way Origin's ANOVA tools do them: `levels` holds the size and
/// mean of each group (or factor level, or cell), `mse` and `dfe` the error mean square and its degrees of
/// freedom from the ANOVA table. The statistic of the t-based methods keeps the sign of the difference
/// (the studentized range q and Scheffe's F are never negative).
pub fn compare_means(
    levels: &[(usize, f64)],
    mse: f64,
    dfe: f64,
    method: MeansComparison,
    alpha: f64,
) -> Vec<Comparison> {
    if method == MeansComparison::Dunnett {
        return compare_to_control(levels, 0, mse, dfe, alpha);
    }
    let k = levels.len();
    let pairs = k * k.saturating_sub(1) / 2;
    let mut out = Vec::with_capacity(pairs);
    // A non-finite error mean square (infinite data) gives no usable comparisons; statrs would panic on NaN.
    if !mse.is_finite() || !dfe.is_finite() || levels.iter().any(|l| !l.1.is_finite()) {
        return out;
    }
    let Ok(t_dist) = StudentsT::new(0.0, 1.0, dfe) else {
        return out;
    };
    let t_crit = |a: f64| t_dist.inverse_cdf(1.0 - a / 2.0);
    let m = pairs as f64;
    let noise = mean_noise(levels);
    // The critical values depend on the number of groups only, so they are found once.
    let q_crit = (method == MeansComparison::Tukey).then(|| qtukey(1.0 - alpha, k as f64, dfe));
    // Origin lists the pairs column by column: (1,2), (1,3), (2,3), (1,4), (2,4), (3,4), ...
    for j in 1..k {
        for i in 0..j {
            let ((ni, mi), (nj, mj)) = (levels[i], levels[j]);
            let diff = mj - mi;
            let se = (mse * (1.0 / ni as f64 + 1.0 / nj as f64)).sqrt();
            let t = if se == 0.0 { exact_t(diff, noise) } else { diff / se };
            let p_lsd = if t.is_infinite() { 0.0 } else { 2.0 * t_dist.cdf(-t.abs()) };
            let (stat, p, half) = match method {
                MeansComparison::HolmBonferroni | MeansComparison::HolmSidak => (t, p_lsd, f64::NAN),
                MeansComparison::Dunnett => unreachable!("handled above"),
                MeansComparison::FisherLsd => (t, p_lsd, t_crit(alpha) * se),
                MeansComparison::Bonferroni => (t, (m * p_lsd).min(1.0), t_crit(alpha / m) * se),
                MeansComparison::Sidak => {
                    (t, 1.0 - (1.0 - p_lsd).powf(m), t_crit(1.0 - (1.0 - alpha).powf(1.0 / m)) * se)
                }
                MeansComparison::Tukey => {
                    let q = std::f64::consts::SQRT_2 * t.abs();
                    let half = q_crit.expect("found above") / std::f64::consts::SQRT_2 * se;
                    (q, ptukey_upper(q, k as f64, dfe), half)
                }
                MeansComparison::Scheffe => {
                    let f = t * t / (k as f64 - 1.0);
                    let dist = FisherSnedecor::new(k as f64 - 1.0, dfe).expect("positive degrees of freedom");
                    let crit = dist.inverse_cdf(1.0 - alpha);
                    (f, if f.is_infinite() { 0.0 } else { dist.sf(f) }, ((k as f64 - 1.0) * crit).sqrt() * se)
                }
            };
            out.push(Comparison {
                i,
                j,
                diff,
                se,
                stat,
                p,
                lcl: diff - half,
                ucl: diff + half,
                alpha,
                significant: p < alpha,
            });
        }
    }
    if method.is_holm() {
        holm_step_down(&mut out, method, alpha);
    }
    out
}

/// Holm's step-down procedure on the plain pairwise comparisons: sort by p-value (equal p-values keep their
/// pair order), the pair of rank `r` (from 0, `m` pairs) is tested at `alpha / (m - r)` (Bonferroni) or
/// `1 - (1 - alpha)^(1 / (m - r))` (Sidak), and once one pair is not significant no later one is either.
fn holm_step_down(list: &mut [Comparison], method: MeansComparison, alpha: f64) {
    let m = list.len();
    // NaN p-values (impossible with finite data) sort last.
    list.sort_by(|a, b| a.p.partial_cmp(&b.p).unwrap_or(std::cmp::Ordering::Equal));
    let mut still = true;
    for (r, c) in list.iter_mut().enumerate() {
        let left = (m - r) as f64;
        c.alpha =
            if method == MeansComparison::HolmSidak { 1.0 - (1.0 - alpha).powf(1.0 / left) } else { alpha / left };
        still = still && c.p < c.alpha;
        c.significant = still;
    }
}

/// Dunnett's comparison of every level with level `control` (counted from 0), the way [`compare_means`] takes its
/// arguments. Each comparison has `i = control` and `j` the other level; `diff` is `mean(j) - mean(control)`.
/// The p-values are adjusted for the whole family and the intervals are simultaneous.
pub fn compare_to_control(levels: &[(usize, f64)], control: usize, mse: f64, dfe: f64, alpha: f64) -> Vec<Comparison> {
    if control >= levels.len() || !mse.is_finite() || !dfe.is_finite() || levels.iter().any(|l| !l.1.is_finite()) {
        return Vec::new();
    }
    let (nc, mc) = levels[control];
    let noise = mean_noise(levels);
    let others: Vec<usize> = (0..levels.len()).filter(|&j| j != control).collect();
    let sizes: Vec<usize> = others.iter().map(|&j| levels[j].0).collect();
    let loadings = crate::dunnett::dunnett_loadings(&sizes, nc);
    let d = crate::dunnett::dunnett_critical(alpha, &loadings, dfe);
    others
        .into_iter()
        .map(|j| {
            let (nj, mj) = levels[j];
            let diff = mj - mc;
            let se = (mse * (1.0 / nj as f64 + 1.0 / nc as f64)).sqrt();
            let t = if se == 0.0 { exact_t(diff, noise) } else { diff / se };
            let p = if t.is_infinite() { 0.0 } else { crate::dunnett::dunnett_p(t, &loadings, dfe) };
            Comparison {
                i: control,
                j,
                diff,
                se,
                stat: t,
                p,
                lcl: diff - d * se,
                ucl: diff + d * se,
                alpha,
                significant: p < alpha,
            }
        })
        .collect()
}

// ----- studentized range distribution ----------------------------------------------------------

/// Nodes and weights of the 16-point Gauss-Legendre rule on [-1, 1].
fn gauss_legendre_16() -> &'static [(f64, f64); 16] {
    static RULE: std::sync::OnceLock<[(f64, f64); 16]> = std::sync::OnceLock::new();
    RULE.get_or_init(|| {
        let n = 16usize;
        let mut out = [(0.0, 0.0); 16];
        for i in 0..n / 2 {
            // Newton iteration for the i-th positive root of the Legendre polynomial P16.
            let mut x = (std::f64::consts::PI * (i as f64 + 0.75) / (n as f64 + 0.5)).cos();
            let mut dp = 1.0;
            for _ in 0..100 {
                let (mut p0, mut p1) = (1.0, x);
                for k in 2..=n {
                    let kf = k as f64;
                    let p2 = ((2.0 * kf - 1.0) * x * p1 - (kf - 1.0) * p0) / kf;
                    p0 = p1;
                    p1 = p2;
                }
                dp = n as f64 * (x * p1 - p0) / (x * x - 1.0);
                let dx = p1 / dp;
                x -= dx;
                if dx.abs() < 1e-15 {
                    break;
                }
            }
            let w = 2.0 / ((1.0 - x * x) * dp * dp);
            out[i] = (-x, w);
            out[n - 1 - i] = (x, w);
        }
        out
    })
}

/// Integral of `f` over [a, b] with `panels` panels of the 16-point rule.
fn integrate(f: impl Fn(f64) -> f64, a: f64, b: f64, panels: usize) -> f64 {
    let rule = gauss_legendre_16();
    let h = (b - a) / panels as f64;
    let mut sum = 0.0;
    for p in 0..panels {
        let (lo, mid) = (a + h * p as f64, a + h * (p as f64 + 0.5));
        sum += rule.iter().map(|(x, w)| w * f(mid + x * h / 2.0)).sum::<f64>() * h / 2.0;
        let _ = lo;
    }
    sum
}

/// A range whose probability, about `exp(-w^2 / 4)`, is below the smallest number. Without this limit the panels of the
/// integrals grow with `w`: means that differ by 1E10 of their errors took hours (T762).
const WIDEST_RANGE: f64 = 60.0;

/// Probability that the range of `k` independent standard normal numbers is at most `w`.
fn range_cdf(w: f64, k: f64) -> f64 {
    if w <= 0.0 {
        return 0.0;
    }
    if w > WIDEST_RANGE {
        return 1.0;
    }
    let norm = Normal::new(0.0, 1.0).expect("standard normal");
    let phi = |z: f64| (-0.5 * z * z).exp() / (2.0 * std::f64::consts::PI).sqrt();
    // The integrand is k phi(z) [Phi(z) - Phi(z - w)]^(k - 1); it is negligible outside [-9, 9 + w].
    let panels = (((w + 18.0) / 3.0).ceil() as usize).max(6);
    let v = k * integrate(|z| phi(z) * (norm.cdf(z) - norm.cdf(z - w)).powf(k - 1.0), -9.0, 9.0 + w, panels);
    v.clamp(0.0, 1.0)
}

/// Probability that the range of `k` independent standard normal numbers exceeds `w` (T261), with no
/// `1 - cdf` cancellation: `k` times the integral of `phi(z) [Phi(z)^(k-1) - (Phi(z) - Phi(z - w))^(k-1)]`,
/// the bracket written as `Phi(z)^(k-1) (1 - (1 - Phi(z - w) / Phi(z))^(k-1))` through `expm1`/`ln_1p`.
fn range_sf(w: f64, k: f64) -> f64 {
    if w <= 0.0 {
        return 1.0;
    }
    if w > WIDEST_RANGE {
        return 0.0;
    }
    let norm = Normal::new(0.0, 1.0).expect("standard normal");
    let phi = |z: f64| (-0.5 * z * z).exp() / (2.0 * std::f64::consts::PI).sqrt();
    let n = k - 1.0;
    let f = |z: f64| {
        let a = norm.cdf(z);
        if a <= 0.0 {
            return 0.0;
        }
        let d = norm.cdf(z - w);
        phi(z) * a.powf(n) * -(n * (-d / a).ln_1p()).exp_m1()
    };
    let panels = (((w + 18.0) / 3.0).ceil() as usize).max(6);
    (k * integrate(f, -9.0, 9.0 + w, panels)).clamp(0.0, 1.0)
}

/// `ln P(Z > x)` for a standard normal `Z`, also far in the tail.
fn ln_normal_sf(x: f64) -> f64 {
    if x < 5.0 {
        Normal::new(0.0, 1.0).expect("standard normal").sf(x).ln()
    } else {
        // The asymptotic series, good to ~1e-6 relative here (the value only places a window).
        let x2 = x * x;
        -0.5 * x2 - x.ln() - 0.5 * (2.0 * std::f64::consts::PI).ln() + (1.0 - 1.0 / x2 + 3.0 / (x2 * x2)).ln()
    }
}

/// Upper tail `P(Q > q)` of the studentized range with `k` means and `df` degrees of freedom (T261):
/// the Tukey p-value, computed directly so that small p keep their digits (about 1e-9 relative
/// against an adaptive high-precision quadrature over k 2..20, df 1..1000, q 0.5..25). The integral
/// over the scale `s` is taken where its integrand is within e^-46 of its largest value, found from
/// the pair bound `k (k - 1) P(Z > q s / sqrt 2)`.
pub fn ptukey_upper(q: f64, k: f64, df: f64) -> f64 {
    if q.is_nan() || k < 2.0 || df < 1.0 {
        return f64::NAN;
    }
    if q <= 0.0 {
        return 1.0;
    }
    if q.is_infinite() {
        return 0.0;
    }
    if df > 5000.0 {
        return range_sf(q, k);
    }
    let half = df / 2.0;
    let ln_c = std::f64::consts::LN_2 + half * half.ln() - ln_gamma(half);
    let ln_density = |s: f64| ln_c + (df - 1.0) * s.ln() - df * s * s / 2.0;
    let pair = (k * (k - 1.0)).ln();
    let top = 1.0 + 12.0 / (2.0 * df).sqrt() + if df < 4.0 { 6.0 } else { 0.0 } + 3.0;
    const SCAN: usize = 4000;
    let scan: Vec<(f64, f64)> = (0..SCAN)
        .map(|i| {
            let s = 1e-6 + (top - 1e-6) * i as f64 / (SCAN - 1) as f64;
            (s, ln_density(s) + (pair + ln_normal_sf(q * s / std::f64::consts::SQRT_2)).min(0.0))
        })
        .collect();
    let best = scan.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
    let kept = scan.iter().filter(|p| p.1 > best - 46.0).map(|p| p.0);
    let (lo, hi) = kept.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), s| (a.min(s), b.max(s)));
    if !(lo.is_finite() && hi.is_finite()) {
        return 0.0;
    }
    // A large `q` leaves only small scales, narrower than the steps of the scan.
    let (lo, hi) = ((lo - 0.01).max(0.0), (hi + 0.01).min(WIDEST_RANGE / q));
    if lo >= hi {
        return 0.0;
    }
    let density = |s: f64| if s <= 0.0 { 0.0 } else { ln_density(s).exp() };
    let panels = ((hi - lo) * (2.0 * df).sqrt()).ceil().clamp(8.0, 400.0) as usize;
    let f = |s: f64| density(s) * range_sf(q * s, k);
    // With a fraction in `df` (Welch's degrees of freedom) the density has no Taylor series at 0, where the rule loses
    // digits: the first panel is taken in ever smaller parts (T773).
    if lo == 0.0 && df.fract() != 0.0 && df < 10.0 {
        let first = (hi - lo) / panels as f64;
        let mut sum = integrate(f, first, hi, panels - 1);
        let mut end = first;
        for _ in 0..16 {
            sum += integrate(f, 0.25 * end, end, 1);
            end *= 0.25;
        }
        return (sum + integrate(f, 0.0, end, 1)).clamp(0.0, 1.0);
    }
    integrate(f, lo, hi, panels).clamp(0.0, 1.0)
}

/// Distribution function of the studentized range with `k` means and `df` degrees of freedom.
pub fn ptukey(q: f64, k: f64, df: f64) -> f64 {
    if q.is_nan() || k < 2.0 || df < 1.0 {
        return f64::NAN;
    }
    if q <= 0.0 {
        return 0.0;
    }
    if q.is_infinite() {
        return 1.0;
    }
    if df > 5000.0 {
        return range_cdf(q, k);
    }
    // The range is divided by s = sqrt(chi-square / df); s has the density below.
    let half = df / 2.0;
    let ln_c = std::f64::consts::LN_2 + half * half.ln() - ln_gamma(half);
    let density = |s: f64| if s <= 0.0 { 0.0 } else { (ln_c + (df - 1.0) * s.ln() - df * s * s / 2.0).exp() };
    let spread = 12.0 / (2.0 * df).sqrt();
    let (lo, hi) = ((1.0 - spread).max(0.0), 1.0 + spread + if df < 4.0 { 6.0 } else { 0.0 });
    let panels = ((hi - lo) * (2.0 * df).sqrt() / 2.0).ceil().clamp(8.0, 400.0) as usize;
    integrate(|s| density(s) * range_cdf(q * s, k), lo, hi, panels).clamp(0.0, 1.0)
}

/// Quantile of the studentized range: the `q` with `ptukey(q, k, df) = p`.
pub fn qtukey(p: f64, k: f64, df: f64) -> f64 {
    if !(p > 0.0 && p < 1.0) || k < 2.0 || df < 1.0 {
        return f64::NAN;
    }
    let (mut lo, mut hi) = (0.0, 4.0);
    while ptukey(hi, k, df) < p {
        lo = hi;
        hi *= 2.0;
        if hi > 1e4 {
            return f64::INFINITY;
        }
    }
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if ptukey(mid, k, df) < p {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo < 1e-9 * hi {
            break;
        }
    }
    0.5 * (lo + hi)
}

/// The largest number of letter columns [`grouping_letters`] builds before it gives up.
const MAX_LETTER_COLUMNS: usize = 200;

/// Letter of column `k` (from 0): `A` to `Z`, then `a` to `z`, then `(53)`, `(54)`, ...
fn letter_name(k: usize) -> String {
    match k {
        0..=25 => char::from(b'A' + k as u8).to_string(),
        26..=51 => char::from(b'a' + (k - 26) as u8).to_string(),
        _ => format!("({})", k + 1),
    }
}

/// Grouping letters of all pairwise comparisons of means (Argos's own rule, not measured in Origin).
///
/// The groups are sorted by mean, largest first; equal means keep their input order, and groups without a finite mean
/// are left out. Two groups that share a letter are not significantly different, and two groups with no common letter
/// are. The letters are the maximal sets of groups with no significant pair among them, built with Piepho's "insert
/// and absorb" (2004): a set holding both groups of a significant pair is split into two sets, one without each group,
/// and sets contained in another set are dropped. Sets are named `A`, `B`, ... in the order of their members' positions
/// in the sorted list, and a group's letters are the names of the sets that hold it.
///
/// `pairs` gives the comparisons; only those with `significant` set count, and `i` and `j` index `means`. The result
/// holds `(index into means, letters)` in the sorted order, or `None` when more than 200 sets would be needed.
pub fn grouping_letters(means: &[f64], pairs: &[Comparison]) -> Option<Vec<(usize, String)>> {
    let mut order: Vec<usize> = (0..means.len()).filter(|&g| means[g].is_finite()).collect();
    order.sort_by(|&a, &b| means[b].total_cmp(&means[a]));
    // Position in the sorted order of each group (None for a group without a finite mean).
    let mut pos = vec![None; means.len()];
    for (p, &g) in order.iter().enumerate() {
        pos[g] = Some(p);
    }
    let mut sets: Vec<BTreeSet<usize>> = vec![(0..order.len()).collect()];
    for c in pairs.iter().filter(|c| c.significant) {
        let (Some(a), Some(b)) = (pos.get(c.i).copied().flatten(), pos.get(c.j).copied().flatten()) else {
            continue;
        };
        let mut next = Vec::with_capacity(sets.len() + 1);
        for set in sets {
            if set.contains(&a) && set.contains(&b) {
                let mut without_a = set.clone();
                without_a.remove(&a);
                let mut without_b = set;
                without_b.remove(&b);
                next.push(without_a);
                next.push(without_b);
            } else {
                next.push(set);
            }
        }
        sets = absorb(next);
        if sets.len() > MAX_LETTER_COLUMNS {
            return None;
        }
    }
    // Sort the sets by their members' positions, compared as lists (lexicographically).
    sets.sort_by(|x, y| x.iter().cmp(y.iter()));
    let names: Vec<String> = (0..sets.len()).map(letter_name).collect();
    Some(
        order
            .iter()
            .enumerate()
            .map(|(p, &g)| {
                let letters: String = sets
                    .iter()
                    .zip(&names)
                    .filter(|(set, _)| set.contains(&p))
                    .map(|(_, name)| name.as_str())
                    .collect();
                (g, letters)
            })
            .collect(),
    )
}

/// Drop every set that is contained in another set, keeping one of equal sets.
fn absorb(mut sets: Vec<BTreeSet<usize>>) -> Vec<BTreeSet<usize>> {
    let mut kept: Vec<BTreeSet<usize>> = Vec::with_capacity(sets.len());
    // Largest first, so a set is only ever compared with the bigger (or equal, already kept) sets.
    sets.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for set in sets {
        if !kept.iter().any(|k| set.is_subset(k)) {
            kept.push(set);
        }
    }
    kept
}

#[cfg(test)]
mod tukey_tail_tests {
    use super::ptukey_upper;

    /// `P(Q > q)` from an adaptive high-precision quadrature (scipy `quad`, relative tolerance 1e-12, the
    /// same cancellation-free integrand); the k = 2 rows agree with `2 P(T > q / sqrt 2)` to 1e-14.
    const REFERENCE: [(f64, f64, f64, f64); 8] = [
        (8.97858790416298, 3.0, 15.0, 3.678711232499328e-05),
        (17.8000750676449, 3.0, 9.0, 1.3761194050103154e-06),
        (6.468828739551899, 3.0, 15.0, 0.001001447274124174),
        (25.0, 10.0, 2.0, 0.01600565451916198),
        (15.0, 2.0, 200.0, 3.863544761365098e-21),
        (9.0, 5.0, 1000.0, 2.987101215807594e-09),
        (3.0, 20.0, 5.0, 0.775591900208846),
        (0.5, 3.0, 15.0, 0.9337176483467026),
    ];

    #[test]
    fn tukey_tails_keep_their_digits() {
        for (q, k, df, want) in REFERENCE {
            let got = ptukey_upper(q, k, df);
            assert!(((got - want) / want).abs() < 2e-9, "P(Q > {q}; {k}, {df}) = {got:e}, want {want:e}");
        }
        assert_eq!(ptukey_upper(0.0, 3.0, 10.0), 1.0);
        assert_eq!(ptukey_upper(f64::INFINITY, 3.0, 10.0), 0.0);
        assert!(ptukey_upper(1.0, 1.0, 10.0).is_nan());
    }

    /// Degrees of freedom with a fraction, as Welch's have them: scipy's `studentized_range.sf` and a quadrature in numpy.
    #[test]
    fn tukey_tails_with_a_fraction_of_a_degree_of_freedom() {
        for (q, k, df, want) in [
            (3.0, 3.0, 1.2, 0.3755541954334381),
            (8.0, 4.0, 1.5, 0.11779686472385356),
            (20.0, 5.0, 2.5, 0.00668183632147166),
            (6.0, 3.0, 3.4, 0.03853914513813347),
            (4.5, 8.0, 5.7, 0.1712665938836698),
            (3.3, 4.0, 9.6, 0.15712729147745028),
        ] {
            let got = ptukey_upper(q, k, df);
            assert!(((got - want) / want).abs() < 1e-9, "P(Q > {q}; {k}, {df}) = {got:e}, want {want:e}");
        }
    }

    #[test]
    fn origin_2016_is_less_accurate_here() {
        // The one-way case of HANDOFF A1 (groups of 6, 7 and 5, pair G3 - G2, 2026-11-20): Origin 2016
        // gives 3.6693e-5; the exact value is 3.6787e-5 (scipy's studentized_range agrees), so Argos
        // keeps the exact value.
        let p = ptukey_upper(8.97858790416298, 3.0, 15.0);
        let origin = 3.669_285_681_429_102e-5;
        assert!((p - 3.678711232499328e-05).abs() < 1e-13 && (p - origin).abs() > 9e-8, "{p:e}");
    }
}

#[cfg(test)]
mod tests {
    /// Equal values everywhere: 0 / 0, not the quotient of two rounding errors. A strong effect keeps its small p.
    #[test]
    fn equal_values_have_no_f_and_a_strong_effect_keeps_a_small_p() {
        let same = anova_one_way(&[&[0.1; 3][..], &[0.1; 7], &[0.1; 6]]).unwrap();
        assert!(same.p.is_nan(), "{same:?}");
        let far = anova_one_way(&[&[1.0, 1.1, 0.9, 1.0, 1.05], &[900.0, 900.1, 899.9, 900.0, 900.05]]).unwrap();
        assert!(far.p > 0.0 && far.p < 1e-25, "{}", far.p);
    }

    #[test]
    fn infinite_data_do_not_panic_in_comparisons() {
        let (a, b, c) = ([1.0, 2.0, 3.0], [2.0, f64::INFINITY, 4.0], [5.0, 6.0, 8.0]);
        let an = anova_one_way(&[&a, &b, &c]).unwrap();
        for m in [MeansComparison::FisherLsd, MeansComparison::Tukey, MeansComparison::Scheffe, MeansComparison::Sidak]
        {
            let _ = compare_means(&[(3, 2.0), (3, f64::INFINITY), (3, 6.0)], an.error.mean_sq, an.error.df, m, 0.05);
        }
    }

    #[test]
    fn tukey_with_few_error_degrees_of_freedom_is_fast() {
        let t = std::time::Instant::now();
        let q = qtukey(0.95, 4.0, 3.0);
        assert!((q - 6.8200).abs() < 0.01, "q = {q}");
        assert!(t.elapsed().as_secs_f64() < 2.0);
    }

    #[test]
    fn constant_groups_do_not_hang_or_panic() {
        let (a, b, c) = ([3.0; 3], [4.0; 3], [5.0; 3]);
        let an = anova_one_way(&[&a, &b, &c]).unwrap();
        assert_eq!(an.p, 0.0);
        for m in [
            MeansComparison::Tukey,
            MeansComparison::Bonferroni,
            MeansComparison::Sidak,
            MeansComparison::FisherLsd,
            MeansComparison::Scheffe,
        ] {
            let r = an.compare(m, 0.05);
            assert_eq!(r.len(), 3);
            assert!(r.iter().all(|c| c.significant));
        }
        let same = anova_one_way(&[&[3.0; 6], &[3.0; 4]]).unwrap();
        assert!(same.p.is_nan());
        let r = same.compare(MeansComparison::Tukey, 0.05);
        assert!(!r[0].significant);
    }

    use super::*;

    #[test]
    fn studentized_range_matches_published_critical_values() {
        // Table values of the 5 % point: q(3 means, 20 df) = 3.578, q(4, 10) = 4.327, q(2, 5) = 3.635.
        assert!((qtukey(0.95, 3.0, 20.0) - 3.5779).abs() < 2e-3);
        assert!((qtukey(0.95, 4.0, 10.0) - 4.3266).abs() < 2e-3);
        assert!((qtukey(0.95, 2.0, 5.0) - 3.6354).abs() < 2e-3);
        // With two means the range is |t| times sqrt 2.
        let t = StudentsT::new(0.0, 1.0, 7.0).unwrap().inverse_cdf(0.975);
        assert!((qtukey(0.95, 2.0, 7.0) - t * std::f64::consts::SQRT_2).abs() < 1e-6);
    }

    #[test]
    fn two_groups_agree_with_the_t_test() {
        let a = [1.0, 2.0, 3.0, 4.5];
        let b = [3.0, 4.0, 6.0, 7.0, 7.5];
        let an = anova_one_way(&[&a, &b]).unwrap();
        let t = crate::hypothesis::ttest_two(&b, &a, 0.0, crate::hypothesis::Tail::Two, 0.05, true).unwrap();
        assert!((an.f - t.t * t.t).abs() < 1e-10);
        assert!((an.p - t.p).abs() < 1e-10);
        let tukey = an.compare(MeansComparison::Tukey, 0.05);
        assert!((tukey[0].p - t.p).abs() < 1e-6);
    }

    #[test]
    fn errors_are_named() {
        assert_eq!(anova_one_way(&[&[1.0, 2.0]]), Err(AnovaError::TooFewGroups));
        assert_eq!(anova_one_way(&[&[1.0, 2.0], &[f64::NAN]]), Err(AnovaError::EmptyGroup(1)));
        assert_eq!(anova_one_way(&[&[1.0], &[2.0]]), Err(AnovaError::NoReplication));
    }

    #[test]
    fn numbers_too_large_or_too_small_for_squares_are_refused() {
        let big = [[1e160, 2e160, 3e160], [5e160, 6e160, 8e160]];
        let small = [[1e-320, 2e-320, 3e-320], [5e-320, 6e-320, 8e-320]];
        for groups in [big, small] {
            let refs: Vec<&[f64]> = groups.iter().map(|g| &g[..]).collect();
            assert_eq!(anova_one_way(&refs), Err(AnovaError::OutOfRange));
        }
        // Infinite input is not refused here: it keeps its own handling (see infinite_data_do_not_panic_in_comparisons).
        assert!(anova_one_way(&[&[1.0, f64::INFINITY], &[2.0, 3.0]]).is_ok());
        // Scaled down to 1e-60 the squares fit: F of 1,2,3 and 5,6,8 is 16.9 (scipy.stats.f_oneway).
        let scaled = [[1e-60, 2e-60, 3e-60], [5e-60, 6e-60, 8e-60]];
        let refs: Vec<&[f64]> = scaled.iter().map(|g| &g[..]).collect();
        let a = anova_one_way(&refs).unwrap();
        assert!((a.f - 16.9).abs() < 1e-9, "F = {}", a.f);
        // Equal numbers have no spread at all: still a valid (zero) result, not a refusal, at any size.
        for v in [1e200, 1.1e-140, 1e308] {
            let equal = [[v, v, v], [v, v, v]];
            let refs: Vec<&[f64]> = equal.iter().map(|g| &g[..]).collect();
            let a = anova_one_way(&refs).unwrap_or_else(|e| panic!("{v}: {e}"));
            assert_eq!(a.model.sum_sq, 0.0, "{v}");
            assert_eq!(a.error.sum_sq, 0.0, "{v}");
            assert!(a.f.is_nan(), "{v}: F is {}", a.f);
        }
        // The spread decides: just above 1e150 is refused, just below is not; the same below 1e-150.
        let edge = |lo: f64, hi: f64| {
            let g = [[lo, lo, lo], [hi, hi, hi]];
            let refs: Vec<&[f64]> = g.iter().map(|g| &g[..]).collect();
            anova_one_way(&refs)
        };
        assert!(edge(0.0, 1.0000001e150).is_err());
        assert!(edge(0.0, 0.9999e150).is_ok());
        assert!(edge(0.0, 1.0001e-150).is_ok());
        assert!(edge(0.0, 0.9999e-150).is_err());
        // The message says what to do.
        assert!(AnovaError::OutOfRange.to_string().contains("divide or multiply them by a constant first"));
    }
}

//! Western blot band quantification (Origin 2027's assay apps, "analyze Western blot experiments"; not in Origin
//! 2016, so nothing here is measured in Origin; `docs/spec/statistics.md` section 54).
//!
//! Each lane has a group, a target band intensity and a loading-control band intensity (densitometry volumes, such
//! as those of an image tool). With a background `b` subtracted from both bands, the lane's **normalized ratio** is
//! `(target - b) / (loading - b)`, and its **fold change** is that ratio over the control group's mean ratio, so the
//! control's mean fold change is 1. Per group: the mean and sample SD of the ratio and of the fold change, the
//! standard error of the mean fold change (`SD / sqrt(n)`), its t interval with `n - 1` degrees of freedom and
//! Welch's two-sided t test of the group's fold changes against the control's.
//!
//! **Across the groups** (T593): the one-way ANOVA of the lanes' fold changes (`F = MS between / MS within` on
//! `k - 1` and `N - k` degrees of freedom) and Dunnett's many-to-one test of each group against the control with the
//! pooled variance `MS within`: `t = (mean - mean_control) / sqrt(MSW (1/n + 1/n_c))`, two-sided, adjusted over the
//! `k - 1` comparisons (`crate::dunnett`).
//!
//! **Every pair** (T620): Tukey-Kramer comparisons of the mean fold changes, `diff = mean_a - mean_b`, standard error
//! `sqrt(MSW / 2 (1/n_a + 1/n_b))`, adjusted probability `P(Q > |diff| / SE)` of the studentized range with `k` means
//! and `N - k` degrees of freedom (`crate::anova::ptukey_upper`) and the simultaneous interval
//! `diff -+ q(confidence) SE`.
//!
//! **On log2 fold changes** (T621, [`quantify_log2`]): a lane's fold change is its ratio over the control's
//! geometric-mean ratio, and every statistic above runs on `log2(fold)`. The means and their intervals are shown
//! back on the fold scale (`2^mean`, the geometric mean fold change), the SD and SEM stay in log2 units, and a Tukey
//! pair's difference becomes the ratio of the two geometric means (`2^diff`, interval likewise). Ratios must be
//! above zero.
//!
//! **Rounding** (T762): a ratio carries the rounding of both bands, which counts the more the closer a band is to the
//! background. Lanes whose ratios differ by no more have an SD of 0, and the tests follow the one-way ANOVA
//! (`crate::anova`): without error, means that differ have a probability of 0 and F does not exist when none do.
//!
//! Checked against numpy and scipy (`tools/western-ref.py`) in the tests below.

use crate::anova::{exact_t, f_probability, sums_of_squares};
use crate::hypothesis::{SampleStats, mean_rounding};
use crate::util::{largest, mean};
use statrs::distribution::{ContinuousCDF, StudentsT};

/// One group's result.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupResult {
    pub n: usize,
    pub mean_ratio: f64,
    pub sd_ratio: f64,
    pub mean_fold: f64,
    pub sd_fold: f64,
    pub sem_fold: f64,
    pub fold_low: f64,
    pub fold_high: f64,
    /// Welch's two-sided test against the control (NaN for the control itself).
    pub p: f64,
    /// Dunnett's adjusted two-sided test against the control with the pooled variance (T593; NaN for the control).
    pub p_dunnett: f64,
}

/// The one-way ANOVA of the lanes' fold changes across the groups (T593).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anova {
    pub f: f64,
    pub df_between: f64,
    pub df_within: f64,
    pub p: f64,
}

/// A Tukey-Kramer comparison of two groups (T620): indices into [`Western::groups`] (`a < b`) and
/// `mean_a - mean_b` with its simultaneous interval and adjusted probability.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pair {
    pub a: usize,
    pub b: usize,
    pub diff: f64,
    pub low: f64,
    pub high: f64,
    pub p: f64,
}

/// One lane used: its group, normalized ratio and fold change.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub group: String,
    pub ratio: f64,
    pub fold: f64,
}

/// The quantification: the lanes used (in row order) and the groups (in order of first appearance).
#[derive(Debug, Clone, PartialEq)]
pub struct Western {
    pub lanes: Vec<Lane>,
    pub groups: Vec<(String, GroupResult)>,
    pub anova: Anova,
    /// Every pair of groups (T620), in the order (0, 1), (0, 2), .., (1, 2), ..
    pub pairs: Vec<Pair>,
    /// The statistics ran on log2 fold changes (T621).
    pub log2: bool,
}

/// Why the quantification failed.
#[derive(Debug, Clone, PartialEq)]
pub enum WesternError {
    Ragged,
    NoControl,
    TooFewLanes(String),
    /// A lane (0-based among the rows given) whose loading band is not above the background.
    NoLoading(usize),
    ControlNotPositive,
    BadLevel,
    /// A lane (0-based among the rows given) whose ratio is not above zero, which has no log (T621).
    NonPositiveRatio(usize),
}

impl std::fmt::Display for WesternError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WesternError::Ragged => f.write_str("the groups, target and loading-control bands differ in length"),
            WesternError::NoControl => f.write_str("no lane belongs to the control group"),
            WesternError::TooFewLanes(g) => write!(f, "group {g} needs at least two lanes"),
            WesternError::NoLoading(i) => {
                write!(f, "lane {} has a loading-control band at or below the background", i + 1)
            }
            WesternError::ControlNotPositive => {
                f.write_str("the control group's mean normalized ratio is not positive")
            }
            WesternError::BadLevel => f.write_str("the confidence level must lie between 0 and 1"),
            WesternError::NonPositiveRatio(i) => {
                write!(f, "lane {} has a ratio at or below zero, which has no log2 fold change", i + 1)
            }
        }
    }
}

impl std::error::Error for WesternError {}

/// Quantifies every group against `control`; `groups[i]` is lane i's group. Lanes with a missing band are skipped.
pub fn quantify(
    groups: &[String],
    target: &[f64],
    loading: &[f64],
    background: f64,
    control: &str,
    confidence: f64,
) -> Result<Western, WesternError> {
    quantify_scaled(groups, target, loading, background, control, confidence, false)
}

/// [`quantify`] on log2 fold changes (T621; see the module notes).
pub fn quantify_log2(
    groups: &[String],
    target: &[f64],
    loading: &[f64],
    background: f64,
    control: &str,
    confidence: f64,
) -> Result<Western, WesternError> {
    quantify_scaled(groups, target, loading, background, control, confidence, true)
}

fn quantify_scaled(
    groups: &[String],
    target: &[f64],
    loading: &[f64],
    background: f64,
    control: &str,
    confidence: f64,
    log2: bool,
) -> Result<Western, WesternError> {
    if groups.len() != target.len() || groups.len() != loading.len() {
        return Err(WesternError::Ragged);
    }
    if !(confidence > 0.0 && confidence < 1.0) {
        return Err(WesternError::BadLevel);
    }
    let b = if background.is_finite() { background } else { 0.0 };
    // Group, ratio and the size of the numbers whose rounding the ratio carries.
    let mut lanes: Vec<(String, f64, f64)> = Vec::new();
    for (i, ((g, t), l)) in groups.iter().zip(target).zip(loading).enumerate() {
        if !(t.is_finite() && l.is_finite()) {
            continue;
        }
        if l - b <= 0.0 {
            return Err(WesternError::NoLoading(i));
        }
        let ratio = (t - b) / (l - b);
        if log2 && ratio <= 0.0 {
            return Err(WesternError::NonPositiveRatio(i));
        }
        let level = 0.5 * (t.abs() + b.abs() + ratio.abs() * (l.abs() + b.abs())) / (l - b);
        lanes.push((g.clone(), ratio, level));
    }
    let mut names: Vec<String> = Vec::new();
    for (g, ..) in &lanes {
        if !names.contains(g) {
            names.push(g.clone());
        }
    }
    if !names.iter().any(|n| n == control) {
        return Err(WesternError::NoControl);
    }
    let of = |name: &str| -> Vec<f64> { lanes.iter().filter(|l| l.0 == name).map(|l| l.1).collect() };
    if let Some(n) = names.iter().find(|n| of(n).len() < 2) {
        return Err(WesternError::TooFewLanes(n.clone()));
    }
    // T621: on the log2 scale the control's geometric-mean ratio is the reference.
    let mc = if log2 {
        let logs: Vec<f64> = of(control).iter().map(|r| r.ln()).collect();
        mean(&logs).exp()
    } else {
        mean(&of(control))
    };
    if mc.is_nan() || mc <= 0.0 {
        return Err(WesternError::ControlNotPositive);
    }
    let scaled = |ratio: f64| if log2 { (ratio / mc).log2() } else { ratio / mc };
    let folds = |name: &str| -> Vec<f64> { of(name).into_iter().map(scaled).collect() };
    let ratio_level = |name: &str| largest(&lanes.iter().filter(|l| l.0 == name).map(|l| l.2).collect::<Vec<_>>());
    let fold_level = |name: &str| -> f64 {
        let of_lane = |(_, ratio, level): &(String, f64, f64)| {
            if log2 { level / ratio / std::f64::consts::LN_2 + scaled(*ratio).abs() } else { level / mc }
        };
        largest(&lanes.iter().filter(|l| l.0 == name).map(of_lane).collect::<Vec<_>>())
    };
    let level = names.iter().map(|n| fold_level(n)).fold(0.0, f64::max);
    let stats = |name: &str| SampleStats::rounded_at(&folds(name), fold_level(name));
    let (cm, csd, cn) = {
        let c = stats(control);
        (c.mean, c.sd, c.n as f64)
    };
    let groups = names
        .iter()
        .map(|name| {
            let r = SampleStats::rounded_at(&of(name), ratio_level(name));
            let SampleStats { n: count, mean: mf, sd: sf, sem } = stats(name);
            let n = count as f64;
            let (low, high) = match StudentsT::new(0.0, 1.0, n - 1.0) {
                Ok(d) => {
                    let tq = d.inverse_cdf(0.5 + confidence / 2.0);
                    (mf - tq * sem, mf + tq * sem)
                }
                Err(_) => (f64::NAN, f64::NAN),
            };
            let p = if name == control {
                f64::NAN
            } else {
                let (va, vb) = (sf * sf / n, csd * csd / cn);
                let se = (va + vb).sqrt();
                let df = (va + vb).powi(2) / (va * va / (n - 1.0) + vb * vb / (cn - 1.0));
                match StudentsT::new(0.0, 1.0, df) {
                    Ok(d) if se > 0.0 => 2.0 * d.sf(((mf - cm) / se).abs()),
                    // No spread in either group.
                    _ if se == 0.0 && (mf - cm).abs() > mean_rounding(count.max(cn as usize), level) => 0.0,
                    _ => f64::NAN,
                }
            };
            (
                name.clone(),
                GroupResult {
                    n: count,
                    mean_ratio: r.mean,
                    sd_ratio: r.sd,
                    mean_fold: mf,
                    sd_fold: sf,
                    sem_fold: sem,
                    fold_low: low,
                    fold_high: high,
                    p,
                    p_dunnett: f64::NAN,
                },
            )
        })
        .collect::<Vec<_>>();
    let mut groups = groups;
    let numbers: Vec<Vec<f64>> = names.iter().map(|n| folds(n)).collect();
    let sums = sums_of_squares(&numbers, level);
    let rounding = mean_rounding(numbers.iter().map(Vec::len).max().unwrap_or(0), level);
    let anova = across_groups(&mut groups, control, sums, rounding);
    let mut pairs = tukey_pairs(&groups, sums.1 / anova.df_within, anova.df_within, confidence, rounding);
    if log2 {
        // Back on the fold scale: geometric means and ratios of geometric means.
        for (_, g) in &mut groups {
            (g.mean_fold, g.fold_low, g.fold_high) = (g.mean_fold.exp2(), g.fold_low.exp2(), g.fold_high.exp2());
        }
        for p in &mut pairs {
            (p.diff, p.low, p.high) = (p.diff.exp2(), p.low.exp2(), p.high.exp2());
        }
    }
    Ok(Western {
        lanes: lanes.into_iter().map(|(group, ratio, _)| Lane { group, ratio, fold: ratio / mc }).collect(),
        groups,
        anova,
        pairs,
        log2,
    })
}

/// Tukey-Kramer comparisons of every pair of groups (T620), from the pooled variance `msw` of the fold changes.
/// `rounding` is that of a difference of two means.
fn tukey_pairs(groups: &[(String, GroupResult)], msw: f64, df: f64, confidence: f64, rounding: f64) -> Vec<Pair> {
    let k = groups.len() as f64;
    let q = crate::anova::qtukey(confidence, k, df);
    let mut out = Vec::new();
    for a in 0..groups.len() {
        for b in a + 1..groups.len() {
            let (ga, gb) = (&groups[a].1, &groups[b].1);
            let diff = ga.mean_fold - gb.mean_fold;
            let se = (msw / 2.0 * (1.0 / ga.n as f64 + 1.0 / gb.n as f64)).sqrt();
            let q_of_pair = if se == 0.0 { exact_t(diff, rounding) } else { diff / se };
            let p = crate::anova::ptukey_upper(q_of_pair.abs(), k, df);
            out.push(Pair { a, b, diff, low: diff - q * se, high: diff + q * se, p });
        }
    }
    out
}

/// The one-way ANOVA of the fold changes from its sums of squares between and within the groups, and Dunnett's tests
/// against the control, written into `groups` (T593). `rounding` is that of a difference of two means.
fn across_groups(
    groups: &mut [(String, GroupResult)],
    control: &str,
    (ss_between, ss_within): (f64, f64),
    rounding: f64,
) -> Anova {
    let k = groups.len() as f64;
    let total: f64 = groups.iter().map(|(_, g)| g.n as f64).sum();
    let (df1, df2) = (k - 1.0, total - k);
    let msw = ss_within / df2;
    let f = (ss_between / df1) / msw;
    let p = f_probability(f, df1, df2);
    let Some(c) = groups.iter().position(|(n, _)| n == control) else {
        return Anova { f, df_between: df1, df_within: df2, p };
    };
    let (cm, cn) = (groups[c].1.mean_fold, groups[c].1.n);
    let sizes: Vec<usize> = groups.iter().enumerate().filter(|(i, _)| *i != c).map(|(_, (_, g))| g.n).collect();
    let loadings = crate::dunnett::dunnett_loadings(&sizes, cn);
    for (i, (_, g)) in groups.iter_mut().enumerate() {
        if i == c || !msw.is_finite() {
            continue;
        }
        let (diff, se) = (g.mean_fold - cm, (msw * (1.0 / g.n as f64 + 1.0 / cn as f64)).sqrt());
        let t = if se == 0.0 { exact_t(diff, rounding) } else { diff / se };
        g.p_dunnett = if t.is_infinite() { 0.0 } else { crate::dunnett::dunnett_p(t, &loadings, df2) };
    }
    Anova { f, df_between: df1, df_within: df2, p }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() <= 1e-12 * b.abs().max(1.0)
    }

    #[test]
    fn three_groups_match_scipy() {
        // tools/western-ref.py: three groups, background 100.
        let g: Vec<String> = ["ctrl", "ctrl", "ctrl", "drug", "drug", "drug", "drug", "dose2", "dose2", "dose2"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let target = [1200.0, 1350.0, 1100.0, 2600.0, 2900.0, 2400.0, 2750.0, 800.0, 950.0, 700.0];
        let loading = [5000.0, 5200.0, 4800.0, 5100.0, 4900.0, 5000.0, 5300.0, 5000.0, 5100.0, 4950.0];
        let w = quantify(&g, &target, &loading, 100.0, "ctrl", 0.95).unwrap();
        let names: Vec<&str> = w.groups.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["ctrl", "drug", "dose2"]);
        let c = &w.groups[0].1;
        assert!(close(c.mean_ratio, 0.227451264193621) && close(c.sd_ratio, 0.0163682191650878));
        assert!(
            close(c.mean_fold, 1.0) && close(c.sd_fold, 0.0719636323988693) && close(c.sem_fold, 0.0415482225373505)
        );
        assert!(close(c.fold_low, 0.821232426883431) && close(c.fold_high, 1.17876757311657) && c.p.is_nan());
        let d = &w.groups[1].1;
        assert_eq!(d.n, 4);
        assert!(close(d.mean_ratio, 0.51558411826269) && close(d.mean_fold, 2.26678941570442), "{d:?}");
        assert!(close(d.sd_fold, 0.21241204814456) && close(d.sem_fold, 0.10620602407228));
        assert!(close(d.fold_low, 1.92879444679672) && close(d.fold_high, 2.60478438461212));
        assert!((d.p - 0.000456504969967942).abs() < 1e-10, "{}", d.p);
        let e = &w.groups[2].1;
        assert!(close(e.mean_fold, 0.639797840665761) && close(e.fold_low, 0.385769778047637));
        assert!((e.p - 0.00995796821593658).abs() < 1e-10, "{}", e.p);
        assert!(close(w.lanes[3].fold, 2.19827311917848) && close(w.lanes[9].fold, 0.543902627425604));
        // T593: scipy.stats.f_oneway and scipy.stats.dunnett (quasi-Monte Carlo, so Dunnett to about 1e-5).
        assert!((w.anova.f - 109.624157001117).abs() < 1e-9 && (w.anova.p - 5.20948041538117e-06).abs() < 1e-15);
        assert_eq!((w.anova.df_between, w.anova.df_within), (2.0, 7.0));
        assert!(c.p_dunnett.is_nan());
        // scipy's quasi-Monte Carlo value (2.943e-5) is only good to about 1e-5 this far in the tail; the
        // quadrature of crate::dunnett gives 2.429e-5 (not checked against a second exact method).
        assert!((d.p_dunnett - 2.94315211090135e-05).abs() < 1e-5, "{}", d.p_dunnett);
        assert!((e.p_dunnett - 0.0425192099967807).abs() < 1e-5, "{}", e.p_dunnett);
        // T620: scipy.stats.tukey_hsd (diff = mean_a - mean_b, 95% interval, adjusted p).
        let expect = [
            (0, 1, -1.26678941570442, 3.38315894485852e-05, -1.61382802672738, -0.91975080468146),
            (0, 2, 0.360202159334239, 0.0562047335356854, -0.01079772136, 0.731202040028477),
            (1, 2, 1.62699157503866, 6.32271650113925e-06, 1.2799529640157, 1.97403018606162),
        ];
        assert_eq!(w.pairs.len(), 3);
        for (pair, (a, b, diff, p, low, high)) in w.pairs.iter().zip(expect) {
            assert_eq!((pair.a, pair.b), (a, b));
            assert!(close(pair.diff, diff), "{pair:?}");
            assert!((pair.p - p).abs() < 1e-8 * p.max(1e-3), "{pair:?} vs {p}");
            assert!((pair.low - low).abs() < 1e-8 && (pair.high - high).abs() < 1e-8, "{pair:?}");
        }
        assert_eq!(w.lanes.len(), 10);
    }

    #[test]
    fn log2_fold_changes_match_scipy() {
        // T621: tools/western-ref.py, the same lanes on log2(ratio / geometric mean of the control's ratios).
        let g: Vec<String> = ["ctrl", "ctrl", "ctrl", "drug", "drug", "drug", "drug", "dose2", "dose2", "dose2"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let target = [1200.0, 1350.0, 1100.0, 2600.0, 2900.0, 2400.0, 2750.0, 800.0, 950.0, 700.0];
        let loading = [5000.0, 5200.0, 4800.0, 5100.0, 4900.0, 5000.0, 5300.0, 5000.0, 5100.0, 4950.0];
        let w = quantify_log2(&g, &target, &loading, 100.0, "ctrl", 0.95).unwrap();
        assert!(w.log2);
        let near = |a: f64, b: f64| (a - b).abs() <= 1e-10 * b.abs().max(1.0);
        let (c, d, e) = (&w.groups[0].1, &w.groups[1].1, &w.groups[2].1);
        assert!(near(c.mean_fold, 1.0) && near(c.sd_fold, 0.103034483280781), "{c:?}");
        assert!(near(c.fold_low, 0.837434439042665) && near(c.fold_high, 1.19412332879834));
        assert!(near(d.mean_fold, 2.26344046844311) && near(d.sd_fold, 0.131938230028671), "{d:?}");
        assert!(near(d.fold_low, 1.95690564481869) && near(d.fold_high, 2.61799170938599));
        assert!(near(d.p, 4.65336095826741e-05) && near(e.p, 0.0241479603520089), "{} {}", d.p, e.p);
        assert!(near(e.mean_fold, 0.63548787642787) && near(e.fold_low, 0.427954341617417));
        assert!(near(w.anova.f, 118.978915763018) && near(w.anova.p, 3.94478637248475e-06), "{:?}", w.anova);
        let expect = [
            (0.441805302123913, 6.87934544498781e-05, 0.344335280671064, 0.566865888980064),
            (1.57359414253673, 0.00382501929355195, 1.20550565864167, 2.05407457665193),
            (3.56173666312266, 3.58908046449447e-06, 2.77595490066976, 4.56994746361744),
        ];
        for (pair, (ratio, p, low, high)) in w.pairs.iter().zip(expect) {
            assert!(near(pair.diff, ratio) && near(pair.low, low) && near(pair.high, high), "{pair:?}");
            assert!((pair.p - p).abs() < 1e-8 * p.max(1e-3), "{pair:?} vs {p}");
        }
        // A ratio at or below zero has no log.
        let r = quantify_log2(&g, &[0.0; 10], &loading, 100.0, "ctrl", 0.95);
        assert_eq!(r, Err(WesternError::NonPositiveRatio(0)));
    }

    #[test]
    fn bad_input_is_refused_and_missing_bands_are_skipped() {
        let g: Vec<String> = ["c", "c", "t", "t", "t"].iter().map(|s| s.to_string()).collect();
        let w = quantify(&g, &[1.0, 2.0, 4.0, f64::NAN, 6.0], &[1.0, 1.0, 1.0, 1.0, 1.0], 0.0, "c", 0.95).unwrap();
        assert_eq!(w.lanes.len(), 4, "the lane without a target band is left out");
        assert!(close(w.groups[1].1.mean_fold, 5.0 / 1.5));
        assert_eq!(quantify(&g, &[1.0], &[1.0; 5], 0.0, "c", 0.95), Err(WesternError::Ragged));
        assert_eq!(quantify(&g, &[1.0; 5], &[1.0; 5], 0.0, "x", 0.95), Err(WesternError::NoControl));
        assert_eq!(
            quantify(&g, &[1.0; 5], &[1.0, 1.0, 1.0, 0.5, 1.0], 0.5, "c", 0.95),
            Err(WesternError::NoLoading(3))
        );
        assert_eq!(quantify(&g[1..], &[1.0; 4], &[1.0; 4], 0.0, "c", 0.95), Err(WesternError::TooFewLanes("c".into())));
        assert_eq!(quantify(&g, &[0.0; 5], &[1.0; 5], 0.0, "c", 0.95), Err(WesternError::ControlNotPositive));
        assert_eq!(quantify(&g, &[1.0; 5], &[1.0; 5], 0.0, "c", 1.0), Err(WesternError::BadLevel));
    }
}

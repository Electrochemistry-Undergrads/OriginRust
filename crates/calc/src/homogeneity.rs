//! Tests for equal variances of the groups of an ANOVA: Levene's test on the absolute and on the squared deviations
//! from the group means, and the Brown-Forsythe test on the absolute deviations from the group medians.
//!
//! Each is the one-way ANOVA of the deviations, as OriginLab's published algorithm pages of the one-way and two-way
//! ANOVA define them (`docs/spec/statistics.md`, section 2.1). For a design with several factors the groups are its
//! finest cells.

use crate::anova2::{TwoWayRow, f_test};
use crate::util::{centred, largest, mean, rounding_at};

/// A test for equal variances.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqualVarianceTest {
    /// Levene's test on `|y - group mean|`.
    LeveneAbsolute,
    /// Levene's test on `(y - group mean)^2`.
    LeveneSquared,
    /// The Brown-Forsythe test, on `|y - group median|`.
    BrownForsythe,
}

impl EqualVarianceTest {
    /// Every test, in the order of Origin's dialog.
    pub const ALL: [EqualVarianceTest; 3] =
        [EqualVarianceTest::LeveneAbsolute, EqualVarianceTest::LeveneSquared, EqualVarianceTest::BrownForsythe];

    /// The title of its table.
    pub fn label(self) -> &'static str {
        match self {
            EqualVarianceTest::LeveneAbsolute => "Levene's Test (Absolute Deviations)",
            EqualVarianceTest::LeveneSquared => "Levene's Test (Squared Deviations)",
            EqualVarianceTest::BrownForsythe => "Brown-Forsythe Test",
        }
    }
}

/// The table of a test for equal variances. F and p are NaN when the deviations do not vary within any group.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Levene {
    pub model: TwoWayRow,
    pub error: TwoWayRow,
}

fn median(v: &[f64]) -> f64 {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    let half = s.len() / 2;
    if s.len() % 2 == 1 { s[half] } else { 0.5 * (s[half - 1] + s[half]) }
}

/// Tests the groups for equal variances; NaN entries and empty groups are left out. `None` for fewer than two groups,
/// no more numbers than groups, or numbers that are not finite.
///
/// The error sum of squares is summed within the groups. A group whose deviations are all equal (one or two numbers,
/// constant, or two values equally often) adds 0; when every group is like that F and p do not exist (NaN).
pub fn equal_variance_test<G: AsRef<[f64]>>(groups: &[G], test: EqualVarianceTest) -> Option<Levene> {
    let groups: Vec<Vec<f64>> = groups
        .iter()
        .map(|g| g.as_ref().iter().copied().filter(|v| !v.is_nan()).collect::<Vec<f64>>())
        .filter(|g| !g.is_empty())
        .collect();
    let n: usize = groups.iter().map(Vec::len).sum();
    if groups.len() < 2 || n <= groups.len() || groups.iter().flatten().any(|v| !v.is_finite()) {
        return None;
    }
    let about: Vec<Vec<f64>> = groups.iter().map(|g| centred(g)).collect();
    // The deviations over a power of two near the largest one: exact, and their fourth powers stay in range.
    let widest = about.iter().fold(0.0_f64, |m, g| m.max(largest(g)));
    let unit = if widest > 0.0 { 2f64.powi((widest.log2().floor() as i32).clamp(-1000, 1000)) } else { 1.0 };
    let squared = test == EqualVarianceTest::LeveneSquared;
    // Size, mean and sum of squares of the deviations of each group, and the largest rounding of any deviation.
    let (mut used, mut level, mut size) = (Vec::with_capacity(groups.len()), 0.0_f64, 0.0);
    for (group, about) in groups.iter().zip(&about) {
        let about: Vec<f64> = about.iter().map(|v| v / unit).collect();
        let centre = if test == EqualVarianceTest::BrownForsythe { median(&about) } else { 0.0 };
        let dev: Vec<f64> = about.iter().map(|v| if squared { v * v } else { (v - centre).abs() }).collect();
        // The numbers are rounded at their level; the square of a deviation `d` multiplies that by `2 d`.
        let rounded = largest(group) / unit * if squared { 2.0 * largest(&about) } else { 1.0 };
        let squares: f64 = dev.iter().map(|v| v * v).sum();
        let ss: f64 = centred(&dev).iter().map(|v| v * v).sum();
        let ss = if ss <= rounding_at(dev.len(), rounded, squares) { 0.0 } else { ss };
        used.push((dev.len() as f64, mean(&dev), ss));
        level = level.max(rounded);
        size += squares;
    }
    let grand = used.iter().map(|(k, m, _)| k * m).sum::<f64>() / n as f64;
    let ss_model: f64 = used.iter().map(|(k, m, _)| k * (m - grand).powi(2)).sum();
    let ss_model = if ss_model <= rounding_at(n, level, size) { 0.0 } else { ss_model };
    let ss_error: f64 = used.iter().map(|(_, _, ss)| ss).sum();
    let (df_model, df_error) = ((groups.len() - 1) as f64, (n - groups.len()) as f64);
    let (f, p) =
        if ss_error > 0.0 { f_test(ss_model, df_model, ss_error / df_error, df_error) } else { (f64::NAN, f64::NAN) };
    let back = |ss: f64| if squared { ss * unit * unit * unit * unit } else { ss * unit * unit };
    let row = |ss: f64, df: f64, f: f64, p: f64| TwoWayRow { df, sum_sq: back(ss), mean_sq: back(ss / df), f, p };
    Some(Levene { model: row(ss_model, df_model, f, p), error: row(ss_error, df_error, f64::NAN, f64::NAN) })
}

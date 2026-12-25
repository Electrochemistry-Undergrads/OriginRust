//! The standard deviations of process capability (T775) by the formulas of OriginLab's published page "Algorithm for
//! Capability Analysis" (Statistical Process Control app), with the degrees of freedom it gives them.
//!
//! The control chart constants are the usual tables with three decimals (d2, d4) and four (d3): the numbers printed in
//! OriginLab's tutorials come out with d2(2) = 1.128, d2(8) = 2.847 and d3(8) = 0.8198, and not with more decimals.

use super::{BetweenSigma, CapabilityError, WithinSigma};
use crate::util::spread;

/// d2, d3 and d4 (mean, standard deviation and median of the range of `n` standard normal values) for `n` = 2 to 25.
const CONSTANTS: [(f64, f64, f64); 24] = [
    (1.128, 0.8525, 0.954),
    (1.693, 0.8884, 1.588),
    (2.059, 0.8798, 1.978),
    (2.326, 0.8641, 2.257),
    (2.534, 0.8480, 2.472),
    (2.704, 0.8332, 2.645),
    (2.847, 0.8198, 2.791),
    (2.970, 0.8078, 2.915),
    (3.078, 0.7971, 3.024),
    (3.173, 0.7873, 3.121),
    (3.258, 0.7785, 3.207),
    (3.336, 0.7704, 3.285),
    (3.407, 0.7630, 3.356),
    (3.472, 0.7562, 3.422),
    (3.532, 0.7499, 3.482),
    (3.588, 0.7441, 3.538),
    (3.640, 0.7386, 3.591),
    (3.689, 0.7335, 3.640),
    (3.735, 0.7287, 3.686),
    (3.778, 0.7242, 3.729),
    (3.819, 0.7199, 3.771),
    (3.858, 0.7159, 3.810),
    (3.895, 0.7121, 3.847),
    (3.931, 0.7084, 3.882),
];

/// The largest subgroup or moving range the constants are known for.
pub const MAX_RANGE: usize = 25;

/// d2, d3 and d4 for `n` = 2 to [`MAX_RANGE`].
pub fn range_constants(n: usize) -> Option<(f64, f64, f64)> {
    constants(n)
}

fn constants(n: usize) -> Option<(f64, f64, f64)> {
    n.checked_sub(2).and_then(|i| CONSTANTS.get(i)).copied()
}

/// The unbiasing constant c4 of a standard deviation from `n` values: `sqrt(2 / (n - 1)) G(n / 2) / G((n - 1) / 2)`.
pub fn c4(n: f64) -> f64 {
    use statrs::function::gamma::ln_gamma;
    if n > 1e4 {
        // The difference of the logarithms has no digits left; this series is exact to 1e-17 here.
        let m = 1.0 / (4.0 * (n - 1.0));
        return 1.0 - m * (1.0 - m / 2.0);
    }
    (2.0 / (n - 1.0)).sqrt() * (ln_gamma(n / 2.0) - ln_gamma((n - 1.0) / 2.0)).exp()
}

/// The unbiasing constant c4' of the root of half the mean squared successive difference of `n` normal values, its mean
/// for a standard deviation of 1. The squared differences are a quadratic form `Q` with the generating function
/// `M(t) = det(1 + t D'D / (n - 1))^(-1/2)`, whose determinant has a closed form, and
/// `E sqrt(Q) = 1 / (2 sqrt(pi)) * integral of (1 - M(t)) t^(-3/2) dt`.
pub fn c4_successive(n: usize) -> f64 {
    let steps = n as f64 - 1.0;
    let sum: f64 = (-320..=320)
        .map(|i| {
            let v = 0.25 * f64::from(i);
            let s = v.exp() / steps;
            // y = s e^phi with cosh phi = 1 + 1 / 2s, less 1; r = e^-phi.
            let y1 = s + s / ((s + 0.25).sqrt() + 0.5);
            let short = (1.0 + s / ((s + 0.25).sqrt() + 0.5)) / (1.0 + y1);
            let r = 1.0 - short;
            let ends = -(2.0 * n as f64 * (-short).ln_1p()).exp_m1() / (short * (1.0 + r));
            let ln_det = steps * y1.ln_1p() + ends.ln();
            -(-0.5 * ln_det).exp_m1() * (-0.5 * v).exp()
        })
        .sum();
    0.25 * sum / (2.0 * std::f64::consts::PI.sqrt())
}

/// The largest value minus the smallest; 0 for values that are equal up to rounding.
pub(crate) fn range(g: &[f64]) -> f64 {
    if spread(g) <= 0.0 {
        return 0.0;
    }
    let (lo, hi) = g.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(*v), b.max(*v)));
    hi - lo
}

/// The values of each subgroup.
pub(super) fn groups<'a>(x: &'a [f64], sizes: &'a [usize]) -> impl Iterator<Item = &'a [f64]> {
    let mut at = 0;
    sizes.iter().map(move |m| {
        at += m;
        &x[at - m..at]
    })
}

/// The factor of `sum (n_i - 1)` in the degrees of freedom of S bar, by the mean subgroup size (rounded to a whole
/// number, which the page does not say).
fn sbar_factor(mean_size: f64) -> f64 {
    match mean_size.round() as usize {
        0..=2 => 0.88,
        3 => 0.92,
        4 => 0.94,
        5 => 0.95,
        6 | 7 => 0.96,
        8 | 9 => 0.97,
        10..=17 => 0.98,
        18..=64 => 0.99,
        _ => 1.0,
    }
}

/// The deviation of single values from the moving ranges of `width` neighbours or the successive differences, and its
/// degrees of freedom.
pub fn successive_sd(x: &[f64], how: WithinSigma, width: usize, unbias: bool) -> Result<(f64, f64), CapabilityError> {
    let n = x.len();
    if how == WithinSigma::Mssd {
        if n < 2 {
            return Err(CapabilityError::TooFewValues);
        }
        let steps = (n - 1) as f64;
        // Over the largest step, so that the squares stay within the numbers a computer has.
        let largest = x.windows(2).map(range).fold(0.0, f64::max);
        if largest == 0.0 {
            return Ok((0.0, steps));
        }
        let ss: f64 = x.windows(2).map(|w| (range(w) / largest).powi(2)).sum();
        let s = largest * (ss / (2.0 * steps)).sqrt();
        return Ok((if unbias { s / c4_successive(n) } else { s }, steps));
    }
    let (d2, _, d4) = constants(width).ok_or(CapabilityError::BadMovingRange(width))?;
    if n < width {
        return Err(CapabilityError::TooFewValues);
    }
    let mut ranges: Vec<f64> = x.windows(width).map(range).collect();
    let k = ranges.len();
    let sd = match how {
        WithinSigma::Auto | WithinSigma::Ranges => ranges.iter().sum::<f64>() / k as f64 / d2,
        WithinSigma::MedianRange => {
            ranges.sort_by(f64::total_cmp);
            (ranges[(k - 1) / 2] + ranges[k / 2]) / 2.0 / d4
        }
        _ => return Err(CapabilityError::PooledNeedsSubgroups),
    };
    Ok((sd, k as f64))
}

/// The within deviation of subgroups of the given sizes and its degrees of freedom. Subgroups of one value do not count
/// in the ranges and in S bar.
pub fn subgroup_sd(x: &[f64], sizes: &[usize], how: WithinSigma, unbias: bool) -> Result<(f64, f64), CapabilityError> {
    let freedom = sizes.iter().map(|m| m.saturating_sub(1)).sum::<usize>() as f64;
    if freedom == 0.0 {
        return Err(CapabilityError::PooledNeedsSubgroups);
    }
    let larger = || groups(x, sizes).filter(|g| g.len() > 1);
    let (mut num, mut den) = (0.0, 0.0);
    match how {
        WithinSigma::Auto | WithinSigma::Pooled => {
            let ss: f64 = larger().map(spread).sum();
            let s = (ss / freedom).sqrt();
            Ok((if unbias { s / c4(freedom + 1.0) } else { s }, freedom))
        }
        WithinSigma::Ranges => {
            for g in larger() {
                let (d2, d3, _) = constants(g.len()).ok_or(CapabilityError::GroupTooLarge(g.len()))?;
                let f = (d2 / d3).powi(2);
                num += f * range(g) / d2;
                den += f;
            }
            Ok((num / den, 0.9 * freedom))
        }
        WithinSigma::Sbar => {
            for g in larger() {
                let m = g.len() as f64;
                let s = (spread(g) / (m - 1.0)).sqrt();
                if unbias {
                    let c = c4(m);
                    let h = c * c / (1.0 - c * c);
                    num += h * s / c;
                    den += h;
                } else {
                    num += s;
                    den += 1.0;
                }
            }
            let mean_size = x.len() as f64 / sizes.iter().filter(|m| **m > 0).count() as f64;
            Ok((num / den, sbar_factor(mean_size) * freedom))
        }
        WithinSigma::MedianRange | WithinSigma::Mssd => Err(CapabilityError::NeedsSingleValues),
    }
}

/// The deviation between subgroups and the degrees of freedom of the between/within deviation (Satterthwaite's, from the
/// mean squares of a one-way analysis of variance). The deviation of the subgroup means is that of `how`, and
/// `s_b^2 = s_xbar^2 - s_w^2 / m` (0 when that is negative) with the harmonic mean `m` of the sizes, for which the page
/// names one size only.
pub fn between_sd(
    x: &[f64],
    sizes: &[usize],
    s_within: f64,
    how: BetweenSigma,
    width: usize,
    unbias: bool,
) -> Result<(f64, f64), CapabilityError> {
    let sizes: Vec<usize> = sizes.iter().copied().filter(|m| *m > 0).collect();
    let (l, n) = (sizes.len() as f64, x.len() as f64);
    if sizes.len() < 2 || n <= l {
        return Err(CapabilityError::BetweenNeedsSubgroups);
    }
    let means: Vec<f64> = groups(x, &sizes).map(crate::util::mean).collect();
    let how = match how {
        BetweenSigma::Ranges => WithinSigma::Ranges,
        BetweenSigma::MedianRange => WithinSigma::MedianRange,
        BetweenSigma::Mssd => WithinSigma::Mssd,
    };
    let s_means = successive_sd(&means, how, width, unbias)?.0;
    let inverse = sizes.iter().map(|m| 1.0 / *m as f64).sum::<f64>() / l;
    let sd = (s_means * s_means - s_within * s_within * inverse).max(0.0).sqrt();
    // In units of the overall spread, so that the squares of the mean squares stay in range.
    let total = spread(x);
    let error = groups(x, &sizes).map(spread).sum::<f64>() / total;
    let (df_b, df_e) = (l - 1.0, n - l);
    let (ms_b, ms_e) = ((1.0 - error).max(0.0) / df_b, error / df_e);
    let m = (n * n - sizes.iter().map(|m| (*m as f64).powi(2)).sum::<f64>()) / (n * (l - 1.0));
    let top = ((ms_b + (m - 1.0) * ms_e) / m).powi(2);
    let bottom = ((m - 1.0) * ms_e / m).powi(2) / df_e + (ms_b / m).powi(2) / df_b;
    Ok((sd, top / bottom))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constants_of_standard_deviations() {
        // One squared difference: sqrt(d^2 / 2) is the absolute value of a normal variable, mean sqrt(2 / pi).
        assert!((c4_successive(2) - (2.0 / std::f64::consts::PI).sqrt()).abs() < 1e-12, "{}", c4_successive(2));
        // Large n: 1 - Var(Q) / 8 = 1 - (3 n - 4) / (8 (n - 1)^2), up to terms in 1 / n^2.
        for n in [1_000usize, 1_000_000] {
            let k = (n - 1) as f64;
            let near = 1.0 - (3.0 * n as f64 - 4.0) / (8.0 * k * k);
            assert!((c4_successive(n) - near).abs() < 1.0 / (k * k) + 1e-13, "{n}: {}", c4_successive(n));
        }
        assert!((c4(4.0) - 0.921_317_731_923_561_3).abs() < 1e-14);
        // The series and the gamma functions meet.
        assert!((c4(10_000.0) - c4(10_000.1)).abs() < 1e-8);
    }
}

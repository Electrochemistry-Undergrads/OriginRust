//! When a sum of squares of a least-squares fit is only rounding (T762).
//!
//! Points that lie on the fitted curve leave residuals of the size of the last places of the numbers, and a constant y
//! has such a spread about its mean. Standard errors, t, F and R-square made of them are random numbers, so these sums
//! of squares count as 0: the errors are then exactly 0, as in Origin (`docs/spec/fitting-linear.md`, "Exact data").
//! The limit is that of the ANOVAs (`rounding_ss` of the calculation crate): two units in the last place.

/// The largest weighted sum of squares that rounding leaves: `level` gives the size of the numbers behind each point and
/// `spread` is the weighted sum of squares of y about its mean.
pub(crate) fn rounding_ss(w: &[f64], level: impl Fn(usize) -> f64, spread: f64) -> f64 {
    let points: f64 = w.iter().enumerate().map(|(i, w)| w * (2.0 * f64::EPSILON * level(i)).powi(2)).sum();
    // The last term is for a y of zeros, where the squares of parameters near 1e-160 are lost.
    points + (64.0 * f64::EPSILON).powi(2) * spread + f64::MIN_POSITIVE
}

/// `ss`, or 0 where it is no more than `noise`.
pub(crate) fn above(ss: f64, noise: f64) -> f64 {
    if ss <= noise { 0.0 } else { ss }
}

/// The weighted mean of `y` and its weighted sum of squares about it, 0 when `y` is constant but for rounding.
pub(crate) fn mean_and_spread(y: &[f64], w: &[f64]) -> (f64, f64) {
    let sum: f64 = w.iter().sum();
    let about = |m: f64| y.iter().zip(w).map(|(y, w)| w * (y - m)).sum::<f64>() / sum;
    let mean = about(0.0);
    // Once more, because the mean of values with a large offset is itself rounded. What a number of that size cannot hold
    // of it is `rest`.
    let mean = mean + about(mean);
    let rest = about(mean);
    let ss: f64 = y.iter().zip(w).map(|(y, w)| w * (y - mean - rest).powi(2)).sum();
    (mean, above(ss, rounding_ss(w, |i| y[i], 0.0)))
}

/// A coefficient, or 0 where it is no more than the rounding `noise` of a fit without error can make of it; `variance`
/// is its diagonal element of `(X'WX)^-1`.
pub(crate) fn coefficient(value: f64, noise: f64, variance: f64) -> f64 {
    if value.abs() <= (noise * variance).sqrt() { 0.0 } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_constant_has_no_spread_and_two_neighbouring_numbers_far_from_0_do() {
        for level in [1e-12, 0.1, 1.0, 1e12] {
            assert_eq!(mean_and_spread(&[level * 0.3; 7], &[1.0; 7]).1, 0.0);
            assert_eq!(mean_and_spread(&[0.3, 0.1 + 0.2, 0.3].map(|v| v * level), &[1.0; 3]).1, 0.0);
        }
        let (mean, ss) = mean_and_spread(&[1e12, 1e12 + 1.0, 1e12 + 2.0], &[1.0; 3]);
        assert_eq!((mean, ss), (1e12 + 1.0, 2.0));
    }
}

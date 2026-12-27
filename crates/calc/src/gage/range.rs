//! The range constants of the gage studies (T795): d2 and d3 of the range of `m` standard normal values, and d2* for the mean
//! of `g` such ranges, the root of the mean square of that mean (`d2*(m, g)^2 = d2(m)^2 + d3(m)^2 / g`, the expectation of
//! the square of the average range over `g` groups, in units of sigma).
//!
//! d2 and d3 come from a numerical integration of the distribution of the range (the control chart table of `qc` holds
//! them to six decimals, and the integration agrees with it). With `F(w) = m * integral of
//! phi(x) (Phi(x + w) - Phi(x))^(m-1) dx`, E[W] = integral of (1 - F(w)) dw and E[W^2] = integral of 2 w (1 - F(w)) dw,
//! by the trapezoid rule over x and Simpson's rule over w on one grid (step 0.01). The test suite checks the integration
//! against the table for m = 2 to 10 and against scipy's quad for m = 12 and 30.

use statrs::function::erf::erf;

/// The grid step in x and in w.
const STEP: f64 = 0.01;
/// The x values run from `-X_HALF` to `X_HALF`.
const X_HALF: f64 = 9.0;
/// The range is integrated up to this width; for any sample size the survival beyond it is far below 1e-15.
const W_MAX: f64 = 14.0;

/// Standard normal distribution function.
fn phi_cdf(x: f64) -> f64 {
    0.5 * (1.0 + erf(x / std::f64::consts::SQRT_2))
}

/// The mean and the standard deviation of the range of `m` standard normal values, from numerical integration.
/// `m` must be at least 2.
pub fn integrated_range_moments(m: usize) -> (f64, f64) {
    let nx = (2.0 * X_HALF / STEP).round() as usize;
    let nw = (W_MAX / STEP).round() as usize;
    // Phi on the grid X_MIN + i * STEP for i up to nx + nw, so that x + w falls on the grid for w = j * STEP.
    let x_min = -X_HALF;
    let cdf: Vec<f64> = (0..=nx + nw).map(|i| phi_cdf(x_min + i as f64 * STEP)).collect();
    let dens: Vec<f64> = (0..=nx)
        .map(|k| {
            let x = x_min + k as f64 * STEP;
            (-0.5 * x * x).exp() / (2.0 * std::f64::consts::PI).sqrt()
        })
        .collect();
    let power = m as i32 - 1;
    let survival: Vec<f64> = (0..=nw)
        .map(|j| {
            let f: f64 =
                m as f64 * (0..=nx).map(|k| dens[k] * (cdf[k + j] - cdf[k]).max(0.0).powi(power)).sum::<f64>() * STEP;
            1.0 - f
        })
        .collect();
    let mean = simpson(&survival, |_| 1.0);
    let second = simpson(&survival, |w| 2.0 * w);
    (mean, (second - mean * mean).max(0.0).sqrt())
}

/// Simpson's rule over the grid `survival[j]` at w = j * STEP, weighted by `weight(w)`, from 0 to the last point.
fn simpson(survival: &[f64], weight: impl Fn(f64) -> f64) -> f64 {
    let n = survival.len() - 1;
    let mut sum = 0.0;
    for (j, s) in survival.iter().enumerate() {
        let w = j as f64 * STEP;
        let c = if j == 0 || j == n {
            1.0
        } else if j % 2 == 1 {
            4.0
        } else {
            2.0
        };
        sum += c * s * weight(w);
    }
    sum * STEP / 3.0
}

/// d2 (the mean) and d3 (the standard deviation) of the range of `m` standard normal values, by the integration above for
/// every `m` (the control chart table of `qc` has them to six decimals; the integration agrees with it to that precision).
/// `None` below 2.
pub fn range_moments(m: usize) -> Option<(f64, f64)> {
    (m >= 2).then(|| integrated_range_moments(m))
}

/// Hartley's d2* for `g` groups of `m` values: the constant that turns the average range of the groups into sigma, here
/// `sqrt(d2^2 + d3^2 / g)`. For one group it is the root mean square of the range (`sqrt(2)` for m = 2, `1.91` for m = 3).
/// It agrees with the printed d2* table of AIAG MSA-4 to two decimals; the table's own rounding is not reproduced.
pub fn d2_star(m: usize, g: usize) -> Option<f64> {
    let (d2, d3) = range_moments(m)?;
    (g >= 1).then(|| (d2 * d2 + d3 * d3 / g as f64).sqrt())
}

/// The degrees of freedom of a range-based standard deviation (Hartley's d2*, the one of `m` measurements in each of `g`
/// parts): the nu that solves d2 / d2* = c4(nu + 1), where c4(n) = sqrt(2 / (n - 1)) Gamma(n / 2) / Gamma((n - 1) / 2),
/// rounded to one decimal as the printed tables are. The printed p values of OriginLab's linearity report give 4.7 for
/// (6, 1) and 31.5 for (6, 7). None when `m` is below 2 or `g` is 0.
pub fn range_df(m: usize, g: usize) -> Option<f64> {
    use statrs::function::gamma::ln_gamma;
    let (d2, _) = range_moments(m)?;
    let ratio = d2 / d2_star(m, g)?;
    let c4 = |nu: f64| (0.5 * (2.0f64).ln() - 0.5 * (nu).ln() + ln_gamma((nu + 1.0) / 2.0) - ln_gamma(nu / 2.0)).exp();
    // c4 rises from 0 towards 1 as nu grows: bisect on nu in [1e-3, 1e5].
    let (mut lo, mut hi) = (1e-3f64, 1e5f64);
    if !(ratio > c4(lo) && ratio < c4(hi)) {
        return None;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if c4(mid) < ratio { lo = mid } else { hi = mid }
    }
    Some(((0.5 * (lo + hi)) * 10.0).round() / 10.0)
}

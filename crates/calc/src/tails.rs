//! Points and tails of the beta, F and chi-square distributions for large samples (T770), where the library's own lose
//! their digits or do not end: its incomplete beta function stops after 140 terms, too few near the middle of the
//! distribution from about 10 000 values on, and its chi-square point is wrong or never found from about 1e11 degrees of
//! freedom on.

use crate::distfit::gamma_quantile;
use statrs::distribution::{ContinuousCDF, Normal};
use statrs::function::gamma::ln_gamma;

/// `ln Gamma(a)` less Stirling's `(a - 1/2) ln a - a + ln(2 pi) / 2`.
fn stirling_rest(a: f64) -> f64 {
    if a < 20.0 {
        return ln_gamma(a) - ((a - 0.5) * a.ln() - a + 0.5 * (2.0 * std::f64::consts::PI).ln());
    }
    let q = 1.0 / (a * a);
    (1.0 / 12.0 - q * (1.0 / 360.0 - q * (1.0 / 1260.0 - q * (1.0 / 1680.0 - q / 1188.0)))) / a
}

/// `a ln(a / m) + m - a`, without the loss of digits for `m` near `a`.
fn deviance(a: f64, m: f64) -> f64 {
    let d = (m - a) / a;
    if d.abs() > 0.1 {
        return a * (d - (m / a).ln());
    }
    // d - ln(1 + d) = d^2 / 2 - d^3 / 3 + ...
    let (mut sum, mut power) = (0.0, d);
    for k in 2..40 {
        power *= -d;
        let term = -power / k as f64;
        sum += term;
        if term.abs() <= f64::EPSILON * sum.abs() {
            break;
        }
    }
    a * sum
}

/// `x^a (1 - x)^b / B(a, b)`, the density times `x (1 - x)`; Stirling's formula is split off, so that large parameters
/// keep their digits.
fn beta_weight(a: f64, b: f64, x: f64) -> f64 {
    let n = a + b;
    let rest = stirling_rest(n) - stirling_rest(a) - stirling_rest(b);
    let d = deviance(a, n * x) + deviance(b, n * (1.0 - x));
    (a / n * b / (2.0 * std::f64::consts::PI)).sqrt() * (rest - d).exp()
}

/// The distribution function of Beta(a, b) at `x`: the usual continued fraction, run to its end (the number of terms
/// grows with the root of the larger parameter).
pub(crate) fn beta_cdf(a: f64, b: f64, x: f64) -> f64 {
    if x.is_nan() || a.is_nan() || b.is_nan() || a <= 0.0 || b <= 0.0 {
        return f64::NAN;
    }
    if x <= 0.0 || x >= 1.0 {
        return if x <= 0.0 { 0.0 } else { 1.0 };
    }
    let weight = beta_weight(a, b, x);
    if x > (a + 1.0) / (a + b + 2.0) {
        1.0 - weight * beta_fraction(b, a, 1.0 - x) / b
    } else {
        weight * beta_fraction(a, b, x) / a
    }
}

/// The continued fraction of the incomplete beta function (Lentz's method).
fn beta_fraction(a: f64, b: f64, x: f64) -> f64 {
    const TINY: f64 = 1e-300;
    let keep = |v: f64| if v.abs() < TINY { TINY } else { v };
    let mut c = 1.0;
    let mut d = 1.0 / keep(1.0 - (a + b) * x / (a + 1.0));
    let mut h = d;
    for m in 1..1_000_000 {
        let m = m as f64;
        let even = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        d = 1.0 / keep(1.0 + even * d);
        c = keep(1.0 + even / c);
        h *= d * c;
        let odd = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / keep(1.0 + odd * d);
        c = keep(1.0 + odd / c);
        h *= d * c;
        if (d * c - 1.0).abs() < 1e-15 {
            break;
        }
    }
    h
}

/// The point of Beta(a, b) with `p` below it: Newton's steps inside a bracket that is halved whenever a step leaves it
/// or gains little, down to neighbouring numbers.
pub(crate) fn beta_point(a: f64, b: f64, p: f64) -> f64 {
    let (mut lo, mut hi) = (0.0_f64, 1.0_f64);
    let mut x = a / (a + b);
    for step in 1..=1200 {
        let off = beta_cdf(a, b, x) - p;
        if off < 0.0 {
            lo = x;
        } else {
            hi = x;
        }
        let newton = x - off * x * (1.0 - x) / beta_weight(a, b, x);
        // The step after this one would be far smaller still.
        if (newton - x).abs() <= 4.0 * f64::EPSILON * x + 1e-13 * x.min((newton - a / (a + b)).abs()) {
            return newton;
        }
        // Every fourth step halves, so that the search ends for the flattest distributions too.
        let next = if newton > lo && newton < hi && step % 4 != 0 { newton } else { 0.5 * (lo + hi) };
        if next <= lo || next >= hi {
            break;
        }
        x = next;
    }
    0.5 * (lo + hi)
}

/// The F distribution with `df1` and `df2` degrees of freedom, `r` times as wide: the share below its point `share` and
/// the share above its point `1 - share`.
pub(crate) fn f_beyond(df1: f64, df2: f64, share: f64, r: f64) -> (f64, f64) {
    // F = df2 x / (df1 (1 - x)) with x from Beta(df1 / 2, df2 / 2); 1 / F likewise with the parameters exchanged.
    let below = |a: f64, b: f64, r: f64| {
        let x = beta_point(a, b, share);
        beta_cdf(a, b, x / (x + r * (1.0 - x)))
    };
    (below(df1 / 2.0, df2 / 2.0, r), below(df2 / 2.0, df1 / 2.0, 1.0 / r))
}

/// The point of the chi-square distribution with `p` below it, and the same less the degrees of freedom `df`.
///
/// Above 100 000 degrees of freedom it is the Cornish-Fisher expansion around the normal point.
pub(crate) fn chi2_point(df: f64, p: f64) -> (f64, f64) {
    if df < 2e-3 && p <= 0.5 {
        // At most 0.5^(2 / df), nothing beside df.
        return (0.0, -df);
    }
    if df <= 1e5 {
        let point = 2.0 * gamma_quantile(df / 2.0, p);
        return (point, point - df);
    }
    let z = Normal::new(0.0, 1.0).expect("standard normal").inverse_cdf(p);
    let (q, w) = (z * z, (2.0 * df).sqrt());
    let excess = z * w + 2.0 / 3.0 * (q - 1.0) + z * (q - 7.0) / (9.0 * w)
        - ((6.0 * q + 14.0) * q - 32.0) / (405.0 * df)
        + z * ((9.0 * q + 256.0) * q - 433.0) / (4860.0 * w * df);
    (df + excess, excess)
}

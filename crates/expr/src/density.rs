//! Kernel densities and maximum likelihood fits (T834): `kernelwidth`, `ksdensity`, `ks2density`, and the internal
//! functions behind `gamfit` and `wblfit` of Before Formula Scripts (see [`crate::ast`]).
//!
//! The formulas are OriginLab's, from the published help pages of the functions (not measured here). Argos's choices,
//! which the help does not give, are: missing values are left out (a row of `ks2density` with either value missing
//! is left out); the quartiles of `kernelwidth` are those of the violin plot ([`quantile`] method 0); when the IQR is
//! 0 the spread is the SD; a density is missing for no data or a width not above 0; the fits are missing for fewer
//! than 2 values, a value not above 0, or equal values. The gamma shape is solved as in `calc`'s `distfit`.

use crate::funcs::{Func, NA};
use crate::special::polygamma;
use crate::stats_fn::{Check, ColumnFn, column_fn, mean_of, pairs, present, quantile, sorted};
use std::f64::consts::PI;

fn one(v: f64) -> Vec<f64> {
    vec![crate::funcs::finite(v)]
}

/// Mean of values that are all present, without overflow for values near the largest double (T834): when the plain
/// sum overflows, the values are divided by their largest magnitude first. Used here only, so other functions keep
/// their own means.
fn mean_scaled(v: &[f64]) -> f64 {
    let plain = mean_of(v);
    let big = v.iter().fold(0.0_f64, |m, x| m.max(x.abs()));
    if plain.is_finite() || !(big > 0.0 && big.is_finite()) {
        return plain;
    }
    let u: Vec<f64> = v.iter().map(|x| x / big).collect();
    big * mean_of(&u)
}

/// Whether all values are the same (their spread is then 0, not rounding noise).
fn constant(v: &[f64]) -> bool {
    v.windows(2).all(|w| w[0] == w[1])
}

/// `K(u) = exp(-u^2 / 2) / sqrt(2 pi)`.
fn gauss(u: f64) -> f64 {
    (-0.5 * u * u).exp() / (2.0 * PI).sqrt()
}

/// `kernelwidth(vX)`: `0.9 s n^(-1/5)` with `s = min(SD, IQR / 1.349)`, the SD alone when the IQR is 0. Missing for
/// fewer than 2 values or a zero SD.
fn kernel_width(x: &[f64]) -> f64 {
    let v = present(x);
    let n = v.len();
    if n < 2 || constant(&v) {
        return NA;
    }
    // Squares of values near 1e154 overflow and squares of values near 1e-154 underflow, so the spreads are taken of
    // the values divided by their largest magnitude, and the width is multiplied back by that magnitude.
    let big = v.iter().fold(0.0_f64, |m, a| m.max(a.abs()));
    let u: Vec<f64> = v.iter().map(|a| a / big).collect();
    let m = mean_of(&u);
    let sd = (u.iter().map(|a| (a - m) * (a - m)).sum::<f64>() / (n - 1) as f64).sqrt();
    let s = sorted(&u);
    let iqr = quantile(&s, 0.75, 0) - quantile(&s, 0.25, 0);
    let spread = if iqr > 0.0 { sd.min(iqr / 1.349) } else { sd };
    0.9 * big * spread * (n as f64).powf(-0.2)
}

/// `ksdensity(x, vX, w) = 1 / (n w) sum K((x - vX_i) / w)`; the number `x` is the first number, `w` the second.
fn ksdensity(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let (x, w) = (s[0], s[1]);
    let v = present(&c[0]);
    if x.is_nan() || v.is_empty() || w.is_nan() || w <= 0.0 {
        return one(NA);
    }
    let total: f64 = v.iter().map(|&a| gauss((x - a) / w)).sum();
    one(total / (v.len() as f64 * w))
}

/// `ks2density(x, y, vX, vY, wx, wy) = 1/n sum 1 / (2 pi wx wy) exp(-(x - vX_i)^2 / (2 wx^2) - (y - vY_i)^2 / (2 wy^2))`.
/// A row with either value missing is left out.
fn ks2density(c: &[Vec<f64>], s: &[f64]) -> Vec<f64> {
    let (x, y, wx, wy) = (s[0], s[1], s[2], s[3]);
    let p = pairs(&c[0], &c[1]);
    if x.is_nan() || y.is_nan() || p.is_empty() || wx.is_nan() || wy.is_nan() || wx <= 0.0 || wy <= 0.0 {
        return one(NA);
    }
    let total: f64 = p
        .iter()
        .map(|&(a, b)| {
            let (u, v) = ((x - a) / wx, (y - b) / wy);
            (-0.5 * (u * u + v * v)).exp()
        })
        .sum();
    one(total / (p.len() as f64 * 2.0 * PI * wx * wy))
}

/// `ln k - digamma(k)`; by its asymptotic series for a large `k`, where the difference of the two loses all digits.
fn ln_minus_digamma(k: f64) -> f64 {
    if k < 100.0 {
        return k.ln() - polygamma(k, 0.0);
    }
    let i = 1.0 / k;
    let i2 = i * i;
    i * 0.5 + i2 * (1.0 / 12.0 - i2 * (1.0 / 120.0 - i2 / 252.0))
}

/// Trigamma function (derivative of digamma) by the recurrence up to 8 and the asymptotic series.
fn trigamma(mut x: f64) -> f64 {
    if x.is_nan() || x <= 0.0 {
        return f64::NAN;
    }
    let mut acc = 0.0;
    while x < 8.0 {
        acc += 1.0 / (x * x);
        x += 1.0;
    }
    let i = 1.0 / x;
    let i2 = i * i;
    acc + i
        + 0.5 * i2
        + i * i2 * (1.0 / 6.0 - i2 * (1.0 / 30.0 - i2 * (1.0 / 42.0 - i2 * (1.0 / 30.0 - i2 * 5.0 / 66.0))))
}

/// `k trigamma(k) - 1`, by its asymptotic series for a large `k` for the same reason.
fn k_trigamma_minus_1(k: f64) -> f64 {
    if k < 100.0 {
        return k * trigamma(k) - 1.0;
    }
    let i = 1.0 / k;
    let i2 = i * i;
    i * (0.5 + i * (1.0 / 6.0 - i2 * (1.0 / 30.0 - i2 / 42.0)))
}

/// Maximum likelihood shape of the gamma distribution: solves `ln k - digamma(k) = s` by Newton's method, from
/// Minka's starting value (as `calc`'s `gamma_shape`).
fn gamma_shape(s: f64) -> f64 {
    let mut k = (3.0 - s + ((s - 3.0).powi(2) + 24.0 * s).sqrt()) / (12.0 * s);
    for _ in 0..100 {
        if !(k.is_finite() && k > 0.0) {
            return f64::NAN;
        }
        let f = ln_minus_digamma(k) - s;
        let df = -k_trigamma_minus_1(k) / k;
        let next = (k - f / df).max(k / 4.0);
        let done = (next - k).abs() <= 1e-15 * k;
        k = next;
        if done {
            break;
        }
    }
    k
}

/// The values of a fit: at least 2, all above 0, not all equal.
fn positive_values(c: &[Vec<f64>]) -> Option<Vec<f64>> {
    let v = present(&c[0]);
    (v.len() >= 2 && v.iter().all(|&x| x > 0.0) && !constant(&v)).then_some(v)
}

/// Gamma `(shape, scale)` by maximum likelihood: shape `k` with `ln k - digamma(k) = ln(mean) - mean(ln x)`, scale
/// `mean / k`. Missing when the statistic is not above 0.
fn gamma_fit(c: &[Vec<f64>]) -> Option<(f64, f64)> {
    let v = positive_values(c)?;
    let m = mean_scaled(&v);
    let s = m.ln() - mean_of(&v.iter().map(|x| x.ln()).collect::<Vec<_>>());
    if s.is_nan() || s <= 0.0 {
        return None;
    }
    let k = gamma_shape(s);
    let scale = m / k;
    (k.is_finite() && k > 0.0 && scale.is_finite() && scale > 0.0).then_some((k, scale))
}

/// Weibull `(shape, scale)` by maximum likelihood: the root of an increasing function of the shape, by bisection on
/// its logarithm, for the data divided by their maximum (as `calc`'s `weibull_estimates`).
fn weibull_fit(c: &[Vec<f64>]) -> Option<(f64, f64)> {
    let x = positive_values(c)?;
    let xmax = x.iter().copied().fold(f64::MIN, f64::max);
    let l: Vec<f64> = x.iter().map(|v| (v / xmax).ln()).collect();
    let mean_l = l.iter().sum::<f64>() / l.len() as f64;
    let g = |c: f64| {
        let w: Vec<f64> = l.iter().map(|li| (c * li).exp()).collect();
        let sw: f64 = w.iter().sum();
        let swl: f64 = w.iter().zip(&l).map(|(w, li)| w * li).sum();
        swl / sw - 1.0 / c - mean_l
    };
    let (mut lo, mut hi) = (1.0_f64, 1.0_f64);
    while g(lo) > 0.0 && lo > 1e-12 {
        lo /= 2.0;
    }
    while g(hi) < 0.0 && hi < 1e12 {
        hi *= 2.0;
    }
    let (mut a, mut b) = (lo.ln(), hi.ln());
    for _ in 0..200 {
        let m = 0.5 * (a + b);
        if g(m.exp()) < 0.0 {
            a = m;
        } else {
            b = m;
        }
        if b - a < 1e-16 {
            break;
        }
    }
    let shape = (0.5 * (a + b)).exp();
    let scale = xmax * (l.iter().map(|li| (shape * li).exp()).sum::<f64>() / x.len() as f64).powf(1.0 / shape);
    (shape.is_finite() && shape > 0.0 && scale.is_finite() && scale > 0.0).then_some((shape, scale))
}

const WIDTH: &[Check] = &[(2, |v| v > 0.0, "the width of ksdensity is above 0")];
const WIDTHS: &[Check] =
    &[(4, |v| v > 0.0, "the wx of ks2density is above 0"), (5, |v| v > 0.0, "the wy of ks2density is above 0")];

/// Formula functions of this file. `_gamfit_a` and the others are the fits' outputs, used by Before Formula Scripts.
pub(crate) static TABLE: &[(&str, Func)] = &[
    column_fn!("kernelwidth", ColumnFn::new(1, 1, &[0], |c, _| one(kernel_width(&c[0])))),
    column_fn!("ksdensity", ColumnFn::new(3, 3, &[1], ksdensity).checks(WIDTH)),
    column_fn!("ks2density", ColumnFn::new(6, 6, &[2, 3], ks2density).checks(WIDTHS)),
    column_fn!("_gamfit_a", ColumnFn::new(1, 1, &[0], |c, _| one(gamma_fit(c).map_or(NA, |p| p.0)))),
    column_fn!("_gamfit_b", ColumnFn::new(1, 1, &[0], |c, _| one(gamma_fit(c).map_or(NA, |p| p.1)))),
    // wblfit's a is the scale and b the shape.
    column_fn!("_wblfit_a", ColumnFn::new(1, 1, &[0], |c, _| one(weibull_fit(c).map_or(NA, |p| p.1)))),
    column_fn!("_wblfit_b", ColumnFn::new(1, 1, &[0], |c, _| one(weibull_fit(c).map_or(NA, |p| p.0)))),
];

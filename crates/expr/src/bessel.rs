//! Bessel, Airy and Kelvin functions under Origin's names (T786).
//!
//! `K` and the Kelvin functions are trapezoidal sums of their integrals, which converge exponentially; `I` is a sum of
//! positive terms; `J` and `Y` of any real order come from Steed's two continued fractions, with Temme's series below 2
//! and Hankel's expansion for large arguments. Near a zero of a function the error is small beside the height of its
//! waves, not beside its value.

use crate::funcs::{NA, bessel_j0, bessel_j1, gamma, lgamma, sin_pi};
use crate::numeric::{line_integral, ln_poisson};
use std::f64::consts::{FRAC_PI_4, PI, SQRT_2};

// ---------------------------------------------------------------------------------------------
// J and Y
// ---------------------------------------------------------------------------------------------

/// The fractions need about as many steps as the argument is large; above this the function gives up.
const LARGEST: f64 = 1e7;

/// `sin(pi t)` and `cos(pi t)`.
fn sin_cos_pi(t: f64) -> (f64, f64) {
    (sin_pi(t), sin_pi(t + 0.5))
}

/// `J_n(x)` and `Y_n(x)` for a real order `n >= 0` and `x > 0`.
fn bessel_jy(n: f64, x: f64) -> (f64, f64) {
    if x > 30.0 && x > 0.2 * n * n {
        return hankel(n, x);
    }
    if n > x && n * (0.5 * x).ln() - lgamma(n + 1.0) < -760.0 {
        return (0.0, f64::NEG_INFINITY);
    }
    if n.max(x) > LARGEST {
        return (NA, NA);
    }
    let steps = if x < 2.0 { (n + 0.5).floor() } else { (n - x + 1.5).floor().max(0.0) };
    let m = n - steps;
    let steps = steps as u32;
    // Y grows with the order, so it goes up without loss.
    let up = |mut y: f64, mut y_next: f64| {
        for k in 0..steps {
            (y, y_next) = (y_next, 2.0 * (m + f64::from(k) + 1.0) / x * y_next - y);
        }
        if y.is_nan() { f64::NEG_INFINITY } else { y }
    };
    if x < 1e-9 {
        // The first term of the series is all of J.
        let (y, y_next) = temme(m, x);
        return ((0.5 * x).powf(n) / gamma(n + 1.0), up(y, y_next));
    }

    // The quotient J'/J at the order n, with the sign of J (Lentz's method).
    let mut sign = 1.0;
    let mut h = (n / x).max(1e-300);
    let (mut c, mut d) = (h, 0.0);
    for k in 1..200_000_000u32 {
        // Not by adding 2 / x, whose rounding would pile up.
        let b = 2.0 * (n + f64::from(k)) / x;
        d = b - d;
        c = b - 1.0 / c;
        d = if d == 0.0 { 1e300 } else { 1.0 / d };
        if c == 0.0 {
            c = 1e-300;
        }
        let step = c * d;
        h *= step;
        if d < 0.0 {
            sign = -sign;
        }
        if (step - 1.0).abs() < 2e-16 {
            break;
        }
    }
    // Down to the order m, where Y is computed too.
    let top = sign * 1e-300;
    let (mut j, mut dj) = (top, h * top);
    for k in 0..steps {
        let at = n - f64::from(k);
        let next = at / x * j + dj;
        dj = (at - 1.0) / x * next - j;
        j = next;
    }
    if j == 0.0 {
        j = 1e-300;
    }
    let f = dj / j;
    let wronskian = 2.0 / (PI * x);
    let (jm, y, y_next) = if x < 2.0 {
        let (y, y_next) = temme(m, x);
        let dy = m / x * y - y_next;
        (wronskian / (dy - f * y), y, y_next)
    } else {
        let (p, q) = steed(m, x);
        let g = (p - f) / q;
        let jm = (wronskian / ((p - f) * g + q)).sqrt().copysign(j);
        let y = g * jm;
        (jm, y, m / x * y - p * y - q * jm)
    };
    (top * (jm / j), up(y, y_next))
}

/// The expansion for an argument large beside the order.
fn hankel(n: f64, x: f64) -> (f64, f64) {
    let mu = 4.0 * n * n;
    let (mut p, mut q, mut term) = (1.0, 0.0, 1.0f64);
    for k in 1..=200u32 {
        let odd = f64::from(2 * k - 1);
        let next = term * (mu - odd * odd) / (f64::from(k) * 8.0 * x);
        if next.abs() < 1e-18 || (next.abs() > term.abs() && odd > 2.0 * n) {
            break;
        }
        term = next;
        match k % 4 {
            1 => q += term,
            2 => p -= term,
            3 => q -= term,
            _ => p += term,
        }
    }
    // The phase x - (n/2 + 1/4) pi in two parts: the difference itself would be rounded to the spacing of x.
    let (sin, cos) = x.sin_cos();
    let (s, c) = sin_cos_pi((0.5 * n) % 2.0 + 0.25);
    let (cos, sin) = (cos * c + sin * s, sin * c - cos * s);
    let height = (2.0 / PI / x).sqrt();
    (height * (p * cos - q * sin), height * (p * sin + q * cos))
}

/// Taylor coefficients of `1 / Gamma(1 + z)`.
const RECIPROCAL_GAMMA: [f64; 21] = [
    1.0,
    0.577_215_664_901_532_9,
    -0.655_878_071_520_253_9,
    -0.042_002_635_034_095_24,
    0.166_538_611_382_291_5,
    -0.042_197_734_555_544_34,
    -0.009_621_971_527_876_973,
    0.007_218_943_246_663_1,
    -0.001_165_167_591_859_065,
    -0.000_215_241_674_114_950_98,
    0.000_128_050_282_388_116_2,
    -0.000_020_134_854_780_788_24,
    -1.250_493_482_142_670_6e-6,
    1.133_027_231_981_695_8e-6,
    -2.056_338_416_977_607e-7,
    6.116_095_104_481_416e-9,
    5.002_007_644_469_223e-9,
    -1.181_274_570_487_02e-9,
    1.043_426_711_691_100_5e-10,
    7.782_263_439_905_071e-12,
    -3.696_805_618_642_206e-12,
];

/// `Y_m(x)` and `Y_{m+1}(x)` for `|m| <= 1/2` and `x < 2`: Temme's series.
fn temme(m: f64, x: f64) -> (f64, f64) {
    let square = m * m;
    let even = RECIPROCAL_GAMMA.iter().step_by(2).rev().fold(0.0, |s, c| s * square + c);
    let odd = -RECIPROCAL_GAMMA.iter().skip(1).step_by(2).rev().fold(0.0, |s, c| s * square + c);
    let ln = (2.0 / x).ln();
    let s = m * ln;
    let shc = if s.abs() < 1e-5 { 1.0 + s * s / 6.0 } else { s.sinh() / s };
    let pim = PI * m;
    let factor = if pim.abs() < 1e-5 { 1.0 + pim * pim / 6.0 } else { pim / pim.sin() };
    let mut f = 2.0 / PI * factor * (s.cosh() * odd + shc * ln * even);
    let mut p = s.exp() * gamma(1.0 + m) / PI;
    let mut q = (-s).exp() * gamma(1.0 - m) / PI;
    let half = 0.5 * pim;
    let r = if half.abs() < 1e-5 { PI * half } else { 2.0 / m * half.sin().powi(2) };
    let mut c = 1.0;
    let (mut sum, mut sum1) = (f + r * q, p);
    for k in 1..60 {
        let k = f64::from(k);
        f = (k * f + p + q) / (k * k - square);
        c *= -0.25 * x * x / k;
        p /= k - m;
        q /= k + m;
        let add = c * (f + r * q);
        sum += add;
        sum1 += c * p - k * add;
        if add.abs() < 1e-17 * (1.0 + sum.abs()) {
            break;
        }
    }
    (-sum, -2.0 / x * sum1)
}

/// `p + iq`, the logarithmic derivative of `J + iY`, for `x >= 2`.
fn steed(m: f64, x: f64) -> (f64, f64) {
    // K = a1 / (b1 + a2 / (b2 + ...)) with a_k = (k - 1/2)^2 - m^2 and b_k = 2 (x + i k), from the far end.
    let terms = 30 + (400.0 / x + m.abs()) as u32;
    let (mut re, mut im) = (0.0, 0.0);
    for k in (1..=terms).rev() {
        let k = f64::from(k);
        let a = (k - 0.5) * (k - 0.5) - m * m;
        let (br, bi) = (2.0 * x + re, 2.0 * k + im);
        let size = br * br + bi * bi;
        (re, im) = (a * br / size, -a * bi / size);
    }
    (-0.5 / x - im / x, 1.0 + re / x)
}

/// `J` of a real order. A negative argument has a real value only for a whole order.
pub(crate) fn bessel_j(n: f64, x: f64) -> f64 {
    if n.is_nan() || x.is_nan() {
        return NA;
    }
    if n == 0.0 {
        return bessel_j0(x);
    }
    if n == 1.0 {
        return bessel_j1(x);
    }
    let whole = n == n.trunc();
    let odd = n % 2.0 != 0.0;
    if x < 0.0 {
        return if whole { bessel_j(n, -x) * if odd { -1.0 } else { 1.0 } } else { NA };
    }
    if n < 0.0 && whole {
        return bessel_j(-n, x) * if odd { -1.0 } else { 1.0 };
    }
    if x == 0.0 {
        return if n > 0.0 { 0.0 } else { NA };
    }
    if n > 0.0 {
        return bessel_jy(n, x).0;
    }
    let (j, y) = bessel_jy(-n, x);
    let (s, c) = sin_cos_pi(-n);
    // At a half order the cosine is exactly 0 and the other function may be infinite.
    product(c, j) - product(s, y)
}

pub(crate) fn bessel_y(n: f64, x: f64) -> f64 {
    if n.is_nan() || x.is_nan() || x <= 0.0 {
        return NA;
    }
    if n >= 0.0 {
        return bessel_jy(n, x).1;
    }
    let (j, y) = bessel_jy(-n, x);
    let (s, c) = sin_cos_pi(-n);
    product(s, j) + product(c, y)
}

fn product(a: f64, b: f64) -> f64 {
    if a == 0.0 { 0.0 } else { a * b }
}

// ---------------------------------------------------------------------------------------------
// I and K
// ---------------------------------------------------------------------------------------------

/// The sum for `I` has about six times the square root of the argument of terms; above this it gives up.
const LARGEST_SUM: f64 = 1e12;

/// `I` of a real order, times `exp(-|x|)` when `scaled`.
pub(crate) fn bessel_i(n: f64, x: f64, scaled: bool) -> f64 {
    if n.is_nan() || x.is_nan() {
        return NA;
    }
    let whole = n == n.trunc();
    if x < 0.0 {
        return if whole { bessel_i(n, -x, scaled) * if n % 2.0 == 0.0 { 1.0 } else { -1.0 } } else { NA };
    }
    if n < 0.0 {
        let first = bessel_i(-n, x, scaled);
        if whole {
            return first;
        }
        if x == 0.0 {
            return NA;
        }
        let k = bessel_k(-n, x, false) * if scaled { (-x).exp() } else { 1.0 };
        return first + 2.0 / PI * sin_pi(-n) * k;
    }
    if x == 0.0 {
        return if n == 0.0 { 1.0 } else { 0.0 };
    }
    let growth = if scaled { 0.0 } else { x };
    if x > 50.0 && x > n * n {
        let mu = 4.0 * n * n;
        let (mut sum, mut term) = (1.0, 1.0f64);
        for k in 1..=100u32 {
            let odd = f64::from(2 * k - 1);
            term *= (odd * odd - mu) / (f64::from(k) * 8.0 * x);
            sum += term;
            if term.abs() < 1e-17 {
                break;
            }
        }
        return sum * (growth - 0.5 * (2.0 * PI * x).ln()).exp();
    }
    // exp(-x) I is the sum of (h^k e^-h / k!) (h^(k+n) e^-h / Gamma(k+n+1)) with h = x / 2, from its largest term.
    let h = 0.5 * x;
    let peak = (2.0 * h * (h / (n + n.hypot(x)))).floor();
    let ln_largest = ln_poisson(peak, h) + ln_poisson(peak + n, h) + growth;
    if ln_largest < -800.0 {
        return 0.0;
    }
    // Infinite, or more terms than are worth their time; above 2^53 the count would not even move.
    if ln_largest > 800.0 || n.max(x) > LARGEST_SUM {
        return NA;
    }
    let mut sum = 1.0;
    let (mut term, mut k) = (1.0, peak);
    while term > 1e-18 * sum {
        k += 1.0;
        term *= h / k * (h / (k + n));
        sum += term;
    }
    (term, k) = (1.0, peak);
    while k > 0.0 && term > 1e-18 * sum {
        term *= k / h * ((k + n) / h);
        sum += term;
        k -= 1.0;
    }
    sum * ln_largest.exp()
}

/// `K` of a real order for `x > 0`, times `exp(x)` when `scaled`: half the integral of `exp(n t - x cosh t)`.
pub(crate) fn bessel_k(n: f64, x: f64, scaled: bool) -> f64 {
    if n.is_nan() || x.is_nan() || x <= 0.0 {
        return NA;
    }
    let n = n.abs();
    let shift = if scaled { 0.0 } else { x };
    let g = |t: f64| {
        let s = (0.5 * t).sinh();
        n * t - 2.0 * x * s * s - shift
    };
    0.5 * line_integral(g, (n / x).asinh())
}

/// The order `nu / 4` of Origin's `bessel_i_nu` and `bessel_k_nu`: `nu` is a whole number from 1 to 3 or -3 to -1.
fn quarter_order(nu: f64) -> Option<f64> {
    let nu = nu.trunc();
    (1.0..=3.0).contains(&nu.abs()).then_some(nu / 4.0)
}

pub(crate) fn bessel_i_quarter(x: f64, nu: f64, scaled: bool) -> f64 {
    quarter_order(nu).map_or(NA, |n| bessel_i(n, x, scaled))
}

pub(crate) fn bessel_k_quarter(x: f64, nu: f64, scaled: bool) -> f64 {
    quarter_order(nu).map_or(NA, |n| bessel_k(n, x, scaled))
}

// ---------------------------------------------------------------------------------------------
// Airy functions
// ---------------------------------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) enum Airy {
    Ai,
    AiSlope,
    Bi,
    BiSlope,
}

/// `Ai(0)` and `-Ai'(0)`.
const AIRY_START: (f64, f64) = (0.355_028_053_887_817_2, 0.258_819_403_792_806_8);

pub(crate) fn airy(kind: Airy, x: f64) -> f64 {
    let root3 = 3f64.sqrt();
    if x.is_nan() {
        return NA;
    }
    if x.abs() <= 1.0 {
        // The two power series, or their derivatives.
        let slope = matches!(kind, Airy::AiSlope | Airy::BiSlope);
        let cube = x * x * x;
        let (mut f, mut g) = (1.0, x);
        let (mut sum_f, mut sum_g) = if slope { (0.0, 1.0) } else { (f, g) };
        for k in 1..20 {
            let k = 3.0 * f64::from(k);
            if slope {
                // The derivatives of x^k and x^(k+1), from the terms without their last factor.
                sum_f += f * x * x / (k - 1.0);
                sum_g += g * x * x / k;
            }
            f *= cube / ((k - 1.0) * k);
            g *= cube / (k * (k + 1.0));
            if !slope {
                sum_f += f;
                sum_g += g;
            }
        }
        let (a, b) = (AIRY_START.0 * sum_f, AIRY_START.1 * sum_g);
        return if matches!(kind, Airy::Ai | Airy::AiSlope) { a - b } else { root3 * (a + b) };
    }
    let a = x.abs();
    let z = 2.0 / 3.0 * a * a.sqrt();
    let third = 1.0 / 3.0;
    if x > 0.0 {
        return match kind {
            Airy::Ai => (a / 3.0).sqrt() / PI * bessel_k(third, z, false),
            Airy::AiSlope => -a / (PI * root3) * bessel_k(2.0 * third, z, false),
            // I of the negative order is I of the positive one and a share of K.
            Airy::Bi => (a / 3.0).sqrt() * (2.0 * bessel_i(third, z, false) + root3 / PI * bessel_k(third, z, false)),
            Airy::BiSlope => {
                a / root3 * (2.0 * bessel_i(2.0 * third, z, false) + root3 / PI * bessel_k(2.0 * third, z, false))
            }
        };
    }
    let slope = matches!(kind, Airy::AiSlope | Airy::BiSlope);
    let (j, y) = bessel_jy(if slope { 2.0 * third } else { third }, z);
    match kind {
        Airy::Ai => 0.5 * a.sqrt() * (j - y / root3),
        Airy::Bi => -0.5 * a.sqrt() * (j / root3 + y),
        Airy::AiSlope => 0.5 * a * (j + y / root3),
        Airy::BiSlope => 0.5 * a * (j / root3 - y),
    }
}

// ---------------------------------------------------------------------------------------------
// Kelvin functions
// ---------------------------------------------------------------------------------------------

/// `ber x` and `bei x`: `I0(x exp(i pi/4))`.
pub(crate) fn kelvin_first(x: f64) -> (f64, f64) {
    let x = x.abs();
    if x < 5.0 {
        let q = 0.25 * x * x;
        let (mut ber, mut bei, mut term) = (0.0, 0.0, 1.0);
        for k in 0..60u32 {
            match k % 4 {
                0 => ber += term,
                1 => bei += term,
                2 => ber -= term,
                _ => bei -= term,
            }
            let next = f64::from(k + 1);
            term *= q / (next * next);
        }
        return (ber, bei);
    }
    if x > 1100.0 {
        return (f64::INFINITY, f64::INFINITY);
    }
    let z = x / SQRT_2;
    let n = x as u32 + 60;
    let (mut re, mut im) = (0.0, 0.0);
    for k in 0..n {
        let t = z * (2.0 * PI * f64::from(k) / f64::from(n)).cos();
        let size = t.exp();
        re += size * t.cos();
        im += size * t.sin();
    }
    (re / f64::from(n), im / f64::from(n))
}

/// `ker x` and `kei x` for `x >= 0`: `K0(x exp(i pi/4))`.
pub(crate) fn kelvin_second(x: f64) -> (f64, f64) {
    if x == 0.0 {
        return (f64::INFINITY, -FRAC_PI_4);
    }
    if x > 1100.0 {
        return (0.0, 0.0);
    }
    let z = x / SQRT_2;
    let h = (0.5 / x.sqrt()).min(0.1);
    let (mut re, mut im) = (0.5 * (-z).exp() * z.cos(), -0.5 * (-z).exp() * z.sin());
    for k in 1..100_000 {
        let t = z * (h * f64::from(k)).cosh();
        let size = (-t).exp();
        re += size * t.cos();
        im -= size * t.sin();
        if t > z + 42.0 {
            break;
        }
    }
    (h * re, h * im)
}

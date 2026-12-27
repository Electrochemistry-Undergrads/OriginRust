//! The numerics that the distribution functions (`dist.rs`) and the special functions (`special.rs`, `bessel.rs`) share
//! (T786): the normal tails, the incomplete gamma and beta functions with both tails, quadrature and a root finder.
//!
//! A probability is always computed as a pair of its two tails, each from a formula with positive terms, so that a
//! tail of 1e-50 keeps its digits. `1 - p` is only taken where `p` is at most about a half.

use crate::funcs::{erf, gamma};
use std::f64::consts::{FRAC_1_SQRT_2, FRAC_2_SQRT_PI, PI, SQRT_2, TAU};
use std::sync::LazyLock;

/// The two tails of a distribution function at a point; they add up to 1.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Tails {
    pub lower: f64,
    pub upper: f64,
}

impl Tails {
    pub fn from_lower(lower: f64) -> Self {
        // Not `min`, which would turn a missing value into 1.
        let lower = if lower > 1.0 { 1.0 } else { lower };
        Tails { lower, upper: 1.0 - lower }
    }

    pub fn from_upper(upper: f64) -> Self {
        Self::from_lower(upper).swapped()
    }

    pub fn swapped(self) -> Self {
        Tails { lower: self.upper, upper: self.lower }
    }
}

// ---------------------------------------------------------------------------------------------
// The normal distribution
// ---------------------------------------------------------------------------------------------

/// `exp(factor * x^2)` without the rounding of the square, which the exponential would magnify.
pub(crate) fn exp_square(factor: f64, x: f64) -> f64 {
    let square = x * x;
    let rest = x.mul_add(x, -square);
    let v = (factor * square).exp();
    if v == 0.0 || v.is_infinite() { v } else { v * (factor * rest).exp() }
}

/// Chebyshev coefficients of `(1 + 2 x) exp(x^2) erfc(x)` in `t = (x - 3) / (x + 3)`, the first one halved. Computed
/// with mpmath (50 digits) from the values at 80 Chebyshev points.
const ERFCX: [f64; 27] = [
    1.17756257419656,
    0.005353904539615676,
    -0.09377550342284209,
    0.05436652555744322,
    -0.018976596707845208,
    0.004453426061462712,
    -0.0006335531710553147,
    1.7661719523171593e-05,
    1.2841532864056671e-05,
    -2.0072285659059913e-06,
    -1.807522790414837e-07,
    7.549828343825093e-08,
    1.885668523838603e-09,
    -2.699519049798364e-09,
    -1.460079119939105e-11,
    1.0361607445969489e-10,
    1.475715976623473e-12,
    -4.277340064396911e-12,
    -2.07922492859799e-13,
    1.8134502003176963e-13,
    1.973425574544739e-14,
    -7.287943737592673e-15,
    -1.5169878690228116e-15,
    2.3514112258781403e-16,
    1.0006111691821667e-16,
    -2.0572528169538546e-18,
    -5.608608218863183e-18,
];

/// `exp(x^2) erfc(x)`.
pub(crate) fn erfcx(x: f64) -> f64 {
    if x < 0.0 {
        return 2.0 * exp_square(1.0, x) - erfcx(-x);
    }
    let t = 1.0 - 6.0 / (x + 3.0);
    let (mut b, mut before) = (0.0, 0.0);
    for c in ERFCX.iter().skip(1).rev() {
        (b, before) = (2.0 * t * b - before + c, b);
    }
    (t * b - before + ERFCX[0]) / (1.0 + 2.0 * x)
}

/// `P(Z > z)` of a standard normal `Z`.
pub(crate) fn normal_upper(z: f64) -> f64 {
    if z < 0.0 {
        return 1.0 - normal_upper(-z);
    }
    let bell = exp_square(-0.5, z);
    if bell == 0.0 { 0.0 } else { 0.5 * bell * erfcx(z * FRAC_1_SQRT_2) }
}

pub(crate) fn normal_tails(z: f64) -> Tails {
    if z > 0.0 { Tails::from_upper(normal_upper(z)) } else { Tails::from_lower(normal_upper(-z)) }
}

/// `ln P(Z < z)`, also where the probability itself is below the smallest number.
pub(crate) fn ln_normal_lower(z: f64) -> f64 {
    if z > 0.0 { (-normal_upper(z)).ln_1p() } else { -0.5 * z * z + (0.5 * erfcx(-z * FRAC_1_SQRT_2)).ln() }
}

/// `P(a < Z < a + width)`, with its digits for a narrow interval and far out in a tail.
pub(crate) fn normal_interval(a: f64, width: f64) -> f64 {
    let b = a + width;
    if a > 0.0 {
        return normal_interval(-b, width);
    }
    if width * (1.0 - a) < 2.0 {
        let half = 0.5 * width;
        return gauss(&|t| normal_density(a + half + t), -half, half);
    }
    if b > 0.0 { 0.5 * (normal_central(b) + normal_central(-a)) } else { normal_upper(-b) - normal_upper(-a) }
}

/// The normal density at `z`.
pub(crate) fn normal_density(z: f64) -> f64 {
    exp_square(-0.5, z) / TAU.sqrt()
}

/// `P(-z < Z < z)`, with its digits also for a small `z`.
pub(crate) fn normal_central(z: f64) -> f64 {
    erf(z * FRAC_1_SQRT_2)
}

/// The `x >= 0` with `erf(x) = e`, where `c = 1 - e` is given too because one of the two has lost its digits.
fn inverse_erf(e: f64, c: f64) -> f64 {
    if e <= 0.0 {
        return 0.0;
    }
    if c <= 0.0 {
        return f64::INFINITY;
    }
    if e < 0.5 {
        let mut x = e / FRAC_2_SQRT_PI * (1.0 + PI / 12.0 * e * e);
        for _ in 0..4 {
            // Newton's step and the second-order term of Halley's.
            let step = (erf(x) - e) / (FRAC_2_SQRT_PI * (-x * x).exp());
            x -= step / (1.0 + x * step);
        }
        return x;
    }
    // Newton on ln erfc, which is nearly a parabola.
    let t = (-2.0 * (0.5 * c).ln()).sqrt();
    let start =
        t - (2.515_517 + t * (0.802_853 + t * 0.010_328)) / (1.0 + t * (1.432_788 + t * (0.189_269 + t * 0.001_308)));
    let mut x = (start * FRAC_1_SQRT_2).max(0.4);
    for _ in 0..4 {
        let scaled = erfcx(x);
        let off = scaled.ln() - x * x - c.ln();
        x += off * scaled / FRAC_2_SQRT_PI;
    }
    x
}

/// Inverse of the error function from -1 to 1; infinite at the ends.
pub(crate) fn erf_inverse(y: f64) -> f64 {
    let a = y.abs();
    if a <= 1.0 { inverse_erf(a, 1.0 - a).copysign(y) } else { f64::NAN }
}

/// Inverse of the complementary error function from 0 to 2; infinite at the ends.
pub(crate) fn erfc_inverse(y: f64) -> f64 {
    if !(0.0..=2.0).contains(&y) {
        f64::NAN
    } else if y <= 1.0 {
        inverse_erf(1.0 - y, y)
    } else {
        -inverse_erf(y - 1.0, 2.0 - y)
    }
}

/// The point of the standard normal distribution with `p` below it.
pub(crate) fn normal_point(p: f64) -> f64 {
    -SQRT_2 * erfc_inverse(2.0 * p)
}

// ---------------------------------------------------------------------------------------------
// Gamma function
// ---------------------------------------------------------------------------------------------

/// `zeta(k) - 1` for `k` = 2, 3, ...
const ZETA_LESS_1: [f64; 27] = [
    0.644_934_066_848_226_4,
    0.202_056_903_159_594_3,
    0.082_323_233_711_138_19,
    0.036_927_755_143_369_93,
    0.017_343_061_984_449_14,
    0.008_349_277_381_922_827,
    0.004_077_356_197_944_34,
    0.002_008_392_826_082_214_4,
    0.000_994_575_127_818_085_3,
    0.000_494_188_604_119_464_6,
    0.000_246_086_553_308_048_3,
    0.000_122_713_347_578_489_15,
    0.000_061_248_135_058_704_83,
    0.000_030_588_236_307_020_49,
    0.000_015_282_259_408_651_87,
    7.637_197_637_899_762e-6,
    3.817_293_264_999_84e-6,
    1.908_212_716_553_939e-6,
    9.539_620_338_727_962e-7,
    4.769_329_867_878_064e-7,
    2.384_505_027_277_33e-7,
    1.192_199_259_653_110_7e-7,
    5.960_818_905_125_948e-8,
    2.980_350_351_465_228e-8,
    1.490_155_482_836_504_2e-8,
    7.450_711_789_835_43e-9,
    3.725_334_024_788_457e-9,
];

pub(crate) const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;

/// `ln Gamma(1 + a)` for `|a| <= 0.5`, with all its digits near `a = 0`.
pub(crate) fn ln_gamma_1p(a: f64) -> f64 {
    let mut sum = 0.0;
    for (i, z) in ZETA_LESS_1.iter().enumerate().rev() {
        let k = (i + 2) as f64;
        sum = -a * sum + z / k;
    }
    // sum is z2/2 - z3/3 a + z4/4 a^2 - ...
    a * (1.0 - EULER_GAMMA + a * sum) - a.ln_1p()
}

/// `ln(1 + d) - d`, without cancellation for a small `d`.
fn ln_1p_less(d: f64) -> f64 {
    if d.abs() > 0.4 {
        return d.ln_1p() - d;
    }
    // ln(1 + d) = 2 artanh(r) with r = d / (2 + d), and d = 2 r + r d.
    let r = d / (2.0 + d);
    let q = r * r;
    let (mut term, mut sum, mut k) = (r * q, 0.0, 3.0);
    loop {
        let add = 2.0 * term / k;
        sum += add;
        if add.abs() <= 1e-17 * (sum - r * d).abs() {
            return sum - r * d;
        }
        term *= q;
        k += 2.0;
    }
}

/// `ln Gamma(a + 1)` less Stirling's `(a + 1/2) ln a - a + ln(2 pi) / 2`, for `a > 0`.
fn stirling_rest(a: f64) -> f64 {
    if a < 0.5 {
        return ln_gamma_1p(a) - ((a + 0.5) * a.ln() - a + 0.5 * TAU.ln());
    }
    if a < 16.0 {
        // The quotient is near 1, and its factors are far from overflow.
        return (gamma(a + 1.0) / (TAU.sqrt() * a.powf(a + 0.5) * (-a).exp())).ln();
    }
    let q = 1.0 / (a * a);
    (1.0 / 12.0
        - q * (1.0 / 360.0
            - q * (1.0 / 1260.0 - q * (1.0 / 1680.0 - q * (1.0 / 1188.0 - q * (691.0 / 360_360.0 - q / 156.0))))))
        / a
}

/// `a ln(a / m) + m - a`: how far `a` is from the mean `m`, 0 at `m = a`.
fn deviance(a: f64, m: f64) -> f64 {
    let d = (m - a) / a;
    if d.is_infinite() {
        m
    } else if d.abs() > 0.4 {
        a * (d - (m / a).ln())
    } else {
        -a * ln_1p_less(d)
    }
}

/// `ln(m^a exp(-m) / Gamma(a + 1))`: the Poisson probability of `a` at mean `m`, for any real `a >= 0`.
pub(crate) fn ln_poisson(a: f64, m: f64) -> f64 {
    if a == 0.0 { -m } else { -stirling_rest(a) - deviance(a, m) - 0.5 * (TAU * a).ln() }
}

/// The logarithm of the density of `ln sqrt(X / df)` at `s`, with `X` from the chi-square distribution.
pub(crate) fn ln_chi_scale_density(df: f64) -> impl Fn(f64) -> f64 {
    let a = 0.5 * df;
    let top = (2.0 * a).ln() - stirling_rest(a) - 0.5 * (TAU * a).ln();
    move |s| top - a * ((2.0 * s).exp_m1() - 2.0 * s)
}

/// `m^a exp(-m) / Gamma(a + 1)`.
pub(crate) fn poisson_weight(a: f64, m: f64) -> f64 {
    if m == 0.0 {
        return if a == 0.0 { 1.0 } else { 0.0 };
    }
    if a == 0.0 {
        return (-m).exp();
    }
    if a < 16.0 && (1e-15..700.0).contains(&m) {
        return m.powf(a) * (-m).exp() / gamma(a + 1.0);
    }
    if a < 0.5 {
        return (a * m.ln() - m - ln_gamma_1p(a)).exp();
    }
    (-stirling_rest(a) - deviance(a, m)).exp() / (TAU * a).sqrt()
}

/// The share of the mean `m` in the density of the gamma distribution: `m^(a-1) exp(-m) / Gamma(a)`.
pub(crate) fn gamma_density(a: f64, m: f64) -> f64 {
    if a < 1.0 { poisson_weight(a, m) * (a / m) } else { poisson_weight(a - 1.0, m) }
}

/// The regularized incomplete gamma functions P(a, x) and Q(a, x) for `a > 0`, `x >= 0`.
pub(crate) fn gamma_tails(a: f64, x: f64) -> Tails {
    if x <= 0.0 {
        return Tails { lower: 0.0, upper: 1.0 };
    }
    if x == f64::INFINITY {
        return Tails { lower: 1.0, upper: 0.0 };
    }
    if a <= 0.5 && x < 1.0 {
        // P = c (1 + a s) with c = x^a / Gamma(1 + a) and s the sum of (-x)^n / ((a + n) n!).
        let ln_c = a * x.ln() - ln_gamma_1p(a);
        let (mut power, mut s) = (1.0, 0.0);
        for n in 1..40 {
            let n = f64::from(n);
            power *= -x / n;
            s += power / (a + n);
            if power.abs() < 1e-18 {
                break;
            }
        }
        let c = ln_c.exp();
        return Tails { lower: c * (1.0 + a * s), upper: -ln_c.exp_m1() - c * a * s };
    }
    let below = x < a + 1.0 && (a > 0.5 || x < 1.0);
    let weight = poisson_weight(a, x);
    if weight == 0.0 {
        return if below { Tails { lower: 0.0, upper: 1.0 } } else { Tails { lower: 1.0, upper: 0.0 } };
    }
    if a > 1e6 {
        if below {
            // The density integrated from x downward, relative to its value there.
            let slope = (a - x - 1.0) / x;
            let bend = (a - 1.0) / (x * x);
            let g = |s: f64| slope * s - (a - 1.0) * ln_1p_less(-s / x);
            return Tails::from_lower(weight * (a / x) * falling_integral(g, slope, bend, x));
        }
        let slope = (x - a + 1.0) / x;
        let g = |s: f64| slope * s - (a - 1.0) * ln_1p_less(s / x);
        return Tails::from_upper(weight * (a / x) * falling_integral(g, slope, (a - 1.0) / (x * x), f64::INFINITY));
    }
    if below {
        let (mut term, mut sum, mut k) = (1.0, 1.0, a);
        while term > 1e-17 * sum {
            k += 1.0;
            term *= x / k;
            sum += term;
        }
        return Tails::from_lower(weight * sum);
    }
    // Legendre's continued fraction, summed by Lentz's method.
    let mut b = x + 1.0 - a;
    let mut c = 1e300;
    let mut d = 1.0 / b;
    let mut h = d;
    for n in 1..1_000_000 {
        let n = f64::from(n);
        let numerator = -n * (n - a);
        b += 2.0;
        d = 1.0 / nonzero(numerator * d + b);
        c = nonzero(b + numerator / c);
        let step = c * d;
        h *= step;
        if (step - 1.0).abs() < 3e-16 {
            break;
        }
    }
    Tails::from_upper(weight * a * h)
}

fn nonzero(v: f64) -> f64 {
    if v.abs() < 1e-300 { 1e-300 } else { v }
}

/// The integral of `exp(-g(s))` from 0 to `end`, where `g` starts at 0 about as `slope s + bend s^2 / 2` and keeps
/// growing. Used for parameters above a million, where series and continued fractions need too many terms.
fn falling_integral(g: impl Fn(f64) -> f64, slope: f64, bend: f64, end: f64) -> f64 {
    const DEPTH: f64 = 42.0;
    let (slope, bend) = (slope.max(0.0), bend.max(0.0));
    let mut far = 2.0 * DEPTH / (slope + (slope * slope + 2.0 * bend * DEPTH).sqrt());
    for _ in 0..200 {
        if far >= end || g(far) >= DEPTH - 4.0 {
            break;
        }
        far *= 1.3;
    }
    panels(|s| (-g(s)).exp(), 0.0, far.min(end), 12)
}

// ---------------------------------------------------------------------------------------------
// Beta function
// ---------------------------------------------------------------------------------------------

/// `x^a y^b / B(a, b)` with `y = 1 - x`: the density of the beta distribution times `x y`.
pub(crate) fn beta_weight(a: f64, b: f64, x: f64, y: f64) -> f64 {
    if x <= 0.0 || y <= 0.0 {
        return 0.0;
    }
    let n = a + b;
    let rest = stirling_rest(n) - stirling_rest(a) - stirling_rest(b);
    let far = deviance(a, n * x) + deviance(b, n * y);
    (a / n * b / TAU).sqrt() * (rest - far).exp()
}

/// The probability of `k` of `n` with probability `p` each, `q = 1 - p`; `k` between 0 and `n`.
pub(crate) fn binomial_weight(k: f64, n: f64, p: f64, q: f64) -> f64 {
    if k == 0.0 {
        return (n * (-p).ln_1p()).exp();
    }
    if k == n {
        return p.powf(n);
    }
    if p == 0.0 || q == 0.0 {
        return 0.0;
    }
    let rest = stirling_rest(n) - stirling_rest(k) - stirling_rest(n - k);
    let far = deviance(k, n * p) + deviance(n - k, n * q);
    (n / (TAU * k * (n - k))).sqrt() * (rest - far).exp()
}

/// `ln B(a, b)`, also for a small `a` beside a large `b`, where the logarithms of the gamma functions nearly cancel.
fn ln_beta(a: f64, b: f64) -> f64 {
    use crate::funcs::lgamma;
    let (a, b) = (a.min(b), a.max(b));
    if b < 10.0 {
        return lgamma(a) + lgamma(b) - lgamma(a + b);
    }
    let far = (b - 0.5) * (a / b).ln_1p() + a * (a + b).ln() - a;
    lgamma(a) - far + stirling_rest(b) - stirling_rest(a + b)
}

/// The regularized incomplete beta function `I_x(a, b)` and its complement, for `a, b > 0` and `y = 1 - x`, both of
/// which the caller knows with all their digits.
pub(crate) fn beta_tails(a: f64, b: f64, x: f64, y: f64) -> Tails {
    if x <= 0.0 {
        return Tails { lower: 0.0, upper: 1.0 };
    }
    if y <= 0.0 {
        return Tails { lower: 1.0, upper: 0.0 };
    }
    // From the side where the fraction converges fast; the other tail is then not small, except for a parameter near 0.
    if x <= (a + 1.0) / (a + b + 2.0) {
        let lower = beta_lower(a, b, x, y);
        if lower > 0.9 && x > 1e-4 { Tails { lower, upper: beta_lower(b, a, y, x) } } else { Tails::from_lower(lower) }
    } else {
        let upper = beta_lower(b, a, y, x);
        if upper > 0.9 && y > 1e-4 { Tails { lower: beta_lower(a, b, x, y), upper } } else { Tails::from_upper(upper) }
    }
}

fn beta_lower(a: f64, b: f64, x: f64, y: f64) -> f64 {
    let weight = beta_weight(a, b, x, y);
    if weight == 0.0 {
        return if x < (a + 1.0) / (a + b + 2.0) { 0.0 } else { 1.0 };
    }
    if a > 1e6 && x <= (a + 1.0) / (a + b + 2.0) {
        let slope = (a - 1.0) / x - (b - 1.0) / y;
        let bend = (a - 1.0) / (x * x) + (b - 1.0) / (y * y);
        let g = |s: f64| slope * s - (a - 1.0) * ln_1p_less(-s / x) - (b - 1.0) * ln_1p_less(s / y);
        return (weight / (x * y) * falling_integral(g, slope, bend, x)).min(1.0);
    }
    // The continued fraction of the incomplete beta function (Lentz's method).
    let mut c = 1.0;
    let mut d = 1.0 / nonzero(1.0 - (a + b) * x / (a + 1.0));
    let mut h = d;
    for m in 1..2_000_000 {
        let m = f64::from(m);
        let even = m * (b - m) * x / ((a + 2.0 * m - 1.0) * (a + 2.0 * m));
        d = 1.0 / nonzero(1.0 + even * d);
        c = nonzero(1.0 + even / c);
        h *= d * c;
        let odd = -(a + m) * (a + b + m) * x / ((a + 2.0 * m) * (a + 2.0 * m + 1.0));
        d = 1.0 / nonzero(1.0 + odd * d);
        c = nonzero(1.0 + odd / c);
        let step = d * c;
        h *= step;
        if (step - 1.0).abs() < 3e-16 {
            break;
        }
    }
    (weight * h / a).min(1.0)
}

// ---------------------------------------------------------------------------------------------
// Inverse functions
// ---------------------------------------------------------------------------------------------

/// The `u` where a tail that grows (`rising`) or falls with `u` has the size `target`. `tail` returns the tail and the
/// size of its derivative. Newton's method on the logarithm of the tail, inside a bracket.
pub(crate) fn solve_tail(target: f64, start: f64, rising: bool, tail: impl Fn(f64) -> (f64, f64)) -> f64 {
    let ln_target = target.ln();
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    let (mut u, mut reach) = (start, 1.0);
    let mut last = f64::INFINITY;
    for round in 0..400 {
        let (value, density) = tail(u);
        if value == target {
            return u;
        }
        // Too large a tail: go toward the side where it falls.
        if (value > target) == rising {
            hi = u;
        } else {
            lo = u;
        }
        let step = (ln_target - value.ln()) * value / density * if rising { 1.0 } else { -1.0 };
        let mut next = u + step;
        let settled = step.abs() <= 2e-15 * u.abs().max(1.0);
        if settled && next.is_finite() {
            return next;
        }
        let inside = next > lo && next < hi;
        // A step that does not shrink the error is replaced by halving, or by reaching further out.
        if !inside || (round > 8 && step.abs() > 0.5 * last) {
            next = if lo.is_finite() && hi.is_finite() {
                0.5 * (lo + hi)
            } else {
                reach *= 2.0;
                if lo.is_finite() { lo + reach } else { hi - reach }
            };
            if next <= lo || next >= hi {
                return u;
            }
        }
        last = if step.is_finite() { step.abs() } else { f64::INFINITY };
        u = next;
    }
    u
}

/// The point of the gamma distribution with shape `a` and scale 1 that has `p` below it, for `p` from 0 up to 1.
pub(crate) fn gamma_point(a: f64, p: f64) -> f64 {
    if p <= 0.0 {
        return 0.0;
    }
    let lower = p <= 0.5;
    let target = if lower { p } else { 1.0 - p };
    // Where the lower tail is x^a / Gamma(a + 1) to the last digit.
    let ln_small = (p.ln() + if a <= 0.5 { ln_gamma_1p(a) } else { crate::funcs::lgamma(a + 1.0) }) / a;
    if ln_small < -40.0 {
        return ln_small.exp();
    }
    let start = if a > 2.0 {
        // Wilson and Hilferty's cube.
        let w = 1.0 / (9.0 * a);
        (a * (1.0 - w + normal_point(p) * w.sqrt()).max(0.05).powi(3)).ln()
    } else {
        ln_small.min(1.0)
    };
    let u = solve_tail(target, start, lower, |u| {
        let x = u.exp();
        let t = gamma_tails(a, x);
        (if lower { t.lower } else { t.upper }, a * poisson_weight(a, x))
    });
    u.exp()
}

/// `ln(x / y)` of the point of the beta distribution with `p` below it, for `p` between 0 and 1. `x` and `y = 1 - x`
/// both follow from it with their digits.
pub(crate) fn beta_point_logit(a: f64, b: f64, p: f64) -> f64 {
    let lower = p <= 0.5;
    let target = if lower { p } else { 1.0 - p };
    // Next to the ends the tail is a power, x^a / (a B(a, b)), also where x itself is below the smallest number.
    let power = |a: f64, b: f64| {
        let u = (target.ln() + a.ln() + ln_beta(a, b)) / a;
        (u + (1.0 + b).ln() < -40.0).then_some(u)
    };
    if let Some(u) = if lower { power(a, b) } else { power(b, a).map(|u| -u) } {
        return u;
    }
    solve_tail(target, (a / b).ln(), lower, |u| {
        let (x, y) = from_logit(u);
        let t = beta_tails(a, b, x, y);
        (if lower { t.lower } else { t.upper }, beta_weight(a, b, x, y))
    })
}

/// `x` and `1 - x` for `u = ln(x / (1 - x))`.
pub(crate) fn from_logit(u: f64) -> (f64, f64) {
    (1.0 / (1.0 + (-u).exp()), 1.0 / (1.0 + u.exp()))
}

// ---------------------------------------------------------------------------------------------
// Quadrature
// ---------------------------------------------------------------------------------------------

/// Points and weights of the 16-point Gauss-Legendre rule on [-1, 1].
static GAUSS: LazyLock<[(f64, f64); 16]> = LazyLock::new(|| {
    let mut rule = [(0.0, 0.0); 16];
    for (i, slot) in rule.iter_mut().enumerate() {
        let mut x = (PI * (i as f64 + 0.75) / 16.5).cos();
        let mut slope = 1.0;
        for _ in 0..8 {
            let (mut before, mut p) = (1.0, x);
            for n in 2..=16 {
                let n = f64::from(n);
                (before, p) = (p, ((2.0 * n - 1.0) * x * p - (n - 1.0) * before) / n);
            }
            slope = 16.0 * (x * p - before) / (x * x - 1.0);
            x -= p / slope;
        }
        *slot = (x, 2.0 / ((1.0 - x * x) * slope * slope));
    }
    rule
});

fn gauss(f: &impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    let (mid, half) = (0.5 * (a + b), 0.5 * (b - a));
    GAUSS.iter().map(|(x, w)| w * f(mid + half * x)).sum::<f64>() * half
}

/// The integral over `count` panels of equal width.
pub(crate) fn panels(f: impl Fn(f64) -> f64, a: f64, b: f64, count: u32) -> f64 {
    let h = (b - a) / f64::from(count);
    (0..count).map(|i| gauss(&f, a + h * f64::from(i), a + h * f64::from(i + 1))).sum()
}

/// The integral of a function without sign changes, refined where halving a panel changes it.
pub(crate) fn adaptive(f: impl Fn(f64) -> f64, a: f64, b: f64) -> f64 {
    fn refine(f: &impl Fn(f64) -> f64, a: f64, b: f64, whole: f64, scale: f64, depth: u32) -> f64 {
        let mid = 0.5 * (a + b);
        let (left, right) = (gauss(f, a, mid), gauss(f, mid, b));
        let off = (left + right - whole).abs();
        if depth == 0 || off.is_nan() || off <= 1e-15 * scale.max(left + right) {
            return left + right;
        }
        refine(f, a, mid, left, scale, depth - 1) + refine(f, mid, b, right, scale, depth - 1)
    }
    const START: u32 = 8;
    let h = (b - a) / f64::from(START);
    let edges = |i: u32| (a + h * f64::from(i), if i + 1 == START { b } else { a + h * f64::from(i + 1) });
    let first: Vec<f64> = (0..START).map(|i| gauss(&f, edges(i).0, edges(i).1)).collect();
    let scale = first.iter().sum();
    first.iter().enumerate().map(|(i, whole)| refine(&f, edges(i as u32).0, edges(i as u32).1, *whole, scale, 40)).sum()
}

/// The integral over the whole line of `exp(g)` for a smooth `g` with one maximum that falls at least linearly on both
/// sides. The trapezoidal rule converges exponentially there; its step is fitted to the width of the peak.
pub(crate) fn line_integral(g: impl Fn(f64) -> f64, near: f64) -> f64 {
    line_integral_with_step(g, near, 0.1)
}

/// Just above the logarithm of the smallest number.
const LN_NOTHING: f64 = -740.0;

/// The same with a step of at most `coarsest`, for a curve that turns within a shorter distance beside its peak.
pub(crate) fn line_integral_with_step(g: impl Fn(f64) -> f64, near: f64, coarsest: f64) -> f64 {
    // The top: first walked up to, then found by golden sections.
    let mut step = if g(near + 0.5) >= g(near) { 0.5 } else { -0.5 };
    let (mut m, mut behind) = (near, near - step);
    for _ in 0..200 {
        if g(m + step) < g(m) {
            break;
        }
        behind = m;
        m += step;
        step *= 1.6;
    }
    if g(m) == f64::NEG_INFINITY {
        return 0.0;
    }
    let (mut lo, mut hi) = (behind.min(m + step), behind.max(m + step));
    let golden = 0.5 * (5f64.sqrt() - 1.0);
    let (mut p, mut q) = (hi - golden * (hi - lo), lo + golden * (hi - lo));
    let (mut gp, mut gq) = (g(p), g(q));
    let (mut at_lo, mut at_hi) = (g(lo), g(hi));
    while gp.max(gq) - at_lo.min(at_hi) > 0.1 && hi - lo > 1e-14 * (1.0 + lo.abs()) {
        if gp > gq {
            (hi, at_hi, q, gq) = (q, gq, p, gp);
            p = hi - golden * (hi - lo);
            gp = g(p);
        } else {
            (lo, at_lo, p, gp) = (p, gp, q, gq);
            q = lo + golden * (hi - lo);
            gq = g(q);
        }
    }
    let m = 0.5 * (lo + hi);
    let top = g(m);
    if top.is_nan() {
        return top;
    }
    // Nothing is left of the integral. A part of `g` that is the logarithm of a number too small to be written would fall
    // to minus infinity beside such a top, and the steps would be far too small.
    if top < LN_NOTHING {
        return 0.0;
    }
    // How far the curve falls by a half on each side.
    let half_width = |sign: f64| {
        let mut w = 1.0;
        while top - g(m + sign * w) > 0.5 && w > 1e-12 {
            w *= 0.5;
        }
        w
    };
    let h = (0.5 * half_width(1.0).min(half_width(-1.0))).min(coarsest);
    let mut sum = 1.0;
    for sign in [-1.0, 1.0] {
        for k in 1..4_000_000 {
            let term = (g(m + sign * h * f64::from(k)) - top).exp();
            sum += term;
            if term < 1e-18 {
                break;
            }
        }
    }
    sum * h * top.exp()
}

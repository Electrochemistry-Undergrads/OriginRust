//! Special functions under Origin's names (T786): error, gamma, incomplete, integral, elliptic, theta and Lambert W
//! functions. The Bessel family is in `bessel.rs`, the distributions in `dist.rs`.
//!
//! Names, argument order and domains follow OriginLab's published function reference (one page per function; the list
//! with Argos's own choices is in `docs/spec/expression-language.md`, section 3.2). Whole-number arguments are cut
//! toward zero, and an argument outside a function's domain gives a missing value.

use crate::bessel::{
    Airy, airy, bessel_i, bessel_i_quarter, bessel_j, bessel_k, bessel_k_quarter, bessel_y, kelvin_first, kelvin_second,
};
use crate::dist::{f_tails, with_numbers};
use crate::funcs::{Func, NA, bessel_j0, bessel_j1, lgamma, sin_pi};
use crate::numeric::{
    EULER_GAMMA, beta_tails, erf_inverse, erfc_inverse, erfcx, exp_square, gamma_tails, normal_central, normal_tails,
};
use std::f64::consts::{E, FRAC_2_SQRT_PI, FRAC_PI_2, PI};

/// Looked up after the table in `funcs.rs`.
pub(crate) static TABLE: &[(&str, Func)] = &[
    ("erfinv", Func::U(erf_inverse)),
    ("inverf", Func::U(erf_inverse)),
    ("erfcinv", Func::U(erfc_inverse)),
    ("erfcx", Func::U(erfcx)),
    ("erfi", Func::U(erfi)),
    ("prob", Func::U(normal_central)),
    ("invprob", Func::U(|p| std::f64::consts::SQRT_2 * erf_inverse(p))),
    ("cumul_normal", Func::U(|x| normal_tails(x).lower)),
    ("cumul_normal_complem", Func::U(|x| normal_tails(x).upper)),
    ("gammaln", Func::U(log_gamma)),
    ("log_gamma", Func::U(log_gamma)),
    ("incgamma", Func::B(incomplete_gamma)),
    ("incomplete_gamma", Func::B(incomplete_gamma)),
    ("real_polygamma", Func::B(polygamma)),
    ("incbeta", Func::N(with_numbers!(|x, a, b| incomplete_beta(x, a, b)), 3)),
    // Upper tail, unlike the other incomplete functions: the page prints incf(0.5, 1, 2) = 0.55278640450326.
    ("incf", Func::N(with_numbers!(|x, m, n| f_tails(x, m, n).map_or(NA, |t| t.upper)), 3)),
    ("y0", Func::U(|x| bessel_y(0.0, x))),
    ("y1", Func::U(|x| bessel_y(1.0, x))),
    ("jn", Func::B(|x, n| bessel_j(n.trunc(), x))),
    ("yn", Func::B(|x, n| bessel_y(n.trunc(), x))),
    ("bessel_j0", Func::U(bessel_j0)),
    ("bessel_j1", Func::U(bessel_j1)),
    ("bessel_y0", Func::U(|x| bessel_y(0.0, x))),
    ("bessel_y1", Func::U(|x| bessel_y(1.0, x))),
    ("bessel_i0", Func::U(|x| bessel_i(0.0, x, false))),
    ("bessel_i0_scaled", Func::U(|x| bessel_i(0.0, x, true))),
    ("bessel_i1", Func::U(|x| bessel_i(1.0, x, false))),
    ("bessel_i1_scaled", Func::U(|x| bessel_i(1.0, x, true))),
    ("bessel_i_nu", Func::B(|x, nu| bessel_i_quarter(x, nu, false))),
    ("bessel_i_nu_scaled", Func::B(|x, nu| bessel_i_quarter(x, nu, true))),
    ("bessel_k0", Func::U(|x| bessel_k(0.0, x, false))),
    ("bessel_k0_scaled", Func::U(|x| bessel_k(0.0, x, true))),
    ("bessel_k1", Func::U(|x| bessel_k(1.0, x, false))),
    ("bessel_k1_scaled", Func::U(|x| bessel_k(1.0, x, true))),
    ("bessel_k_nu", Func::B(|x, nu| bessel_k_quarter(x, nu, false))),
    ("bessel_k_nu_scaled", Func::B(|x, nu| bessel_k_quarter(x, nu, true))),
    // The scale of J and Y is exp(-|Im z|), 1 for a real argument.
    ("besselj", Func::Span(|v| scaled(v, |n, x, _| bessel_j(n, x)), 2, 3)),
    ("bessely", Func::Span(|v| scaled(v, |n, x, _| bessel_y(n, x)), 2, 3)),
    ("besseli", Func::Span(|v| scaled(v, bessel_i), 2, 3)),
    ("besselk", Func::Span(|v| scaled(v, bessel_k), 2, 3)),
    ("airy_ai", Func::U(|x| airy(Airy::Ai, x))),
    ("airy_ai_deriv", Func::U(|x| airy(Airy::AiSlope, x))),
    ("airy_bi", Func::U(|x| airy(Airy::Bi, x))),
    ("airy_bi_deriv", Func::U(|x| airy(Airy::BiSlope, x))),
    ("kelvin_ber", Func::U(|x| kelvin_first(x).0)),
    ("kelvin_bei", Func::U(|x| kelvin_first(x).1)),
    ("kelvin_ker", Func::U(|x| if x >= 0.0 { kelvin_second(x).0 } else { NA })),
    ("kelvin_kei", Func::U(|x| if x >= 0.0 { kelvin_second(x).1 } else { NA })),
    ("exp_integral", Func::U(exp_integral)),
    ("cos_integral", Func::U(|x| if x > 0.0 { trig_integrals(x).0 } else { NA })),
    ("sin_integral", Func::U(|x| trig_integrals(x.abs()).1.copysign(x))),
    ("fresnel_c", Func::U(|x| fresnel(x.abs()).0.copysign(x))),
    ("fresnel_s", Func::U(|x| fresnel(x.abs()).1.copysign(x))),
    ("elliptic_integral_rc", Func::B(elliptic_rc)),
    ("elliptic_integral_rd", Func::N(with_numbers!(|x, y, z| elliptic_rd(x, y, z)), 3)),
    ("elliptic_integral_rf", Func::N(with_numbers!(|x, y, z| elliptic_rf(x, y, z)), 3)),
    ("elliptic_integral_rj", Func::N(with_numbers!(|x, y, z, r| elliptic_rj(x, y, z, r)), 4)),
    ("jacobian_theta", Func::N(with_numbers!(|k, x, q| jacobian_theta(k, x, q)), 3)),
    ("lambertW", Func::Span(lambert_w, 1, 3)),
];

/// `besselj(nu, z[, scale])` and its relatives; the scale is 0 or 1.
fn scaled(v: &[f64], f: impl Fn(f64, f64, bool) -> f64) -> f64 {
    match v.get(2).map_or(0.0, |s| s.trunc()) {
        0.0 => f(v[0], v[1], false),
        1.0 => f(v[0], v[1], true),
        _ => NA,
    }
}

// ---------------------------------------------------------------------------------------------
// Error and gamma functions
// ---------------------------------------------------------------------------------------------

/// The imaginary error function of a real number: a series with positive terms.
fn erfi(x: f64) -> f64 {
    if x.is_nan() || x.abs() > 27.0 {
        return NA;
    }
    let square = x * x;
    let (mut term, mut sum, mut k) = (x, x, 0.0);
    while term.abs() > 1e-18 * sum.abs() {
        k += 1.0;
        // term is x^(2k+1) / k!
        term *= square / k;
        sum += term / (2.0 * k + 1.0);
    }
    FRAC_2_SQRT_PI * sum
}

fn log_gamma(x: f64) -> f64 {
    if x > 0.0 { lgamma(x) } else { NA }
}

fn incomplete_gamma(a: f64, x: f64) -> f64 {
    if a > 0.0 && a <= 1e15 && x >= 0.0 { gamma_tails(a, x).lower } else { NA }
}

fn incomplete_beta(x: f64, a: f64, b: f64) -> f64 {
    if a > 0.0 && b > 0.0 && a.max(b) <= 1e15 && (0.0..=1.0).contains(&x) {
        beta_tails(a, b, x, 1.0 - x).lower
    } else {
        NA
    }
}

/// `B_2, B_4, ...`
const BERNOULLI: [f64; 12] = [
    1.0 / 6.0,
    -1.0 / 30.0,
    1.0 / 42.0,
    -1.0 / 30.0,
    5.0 / 66.0,
    -691.0 / 2730.0,
    7.0 / 6.0,
    -3617.0 / 510.0,
    43_867.0 / 798.0,
    -174_611.0 / 330.0,
    854_513.0 / 138.0,
    -236_364_091.0 / 2730.0,
];

/// The `k`-th derivative of the digamma function, `k` from 0 to 6.
pub(crate) fn polygamma(x: f64, k: f64) -> f64 {
    let k = k.trunc();
    if x.is_nan() || !(0.0..=6.0).contains(&k) || (x <= 0.0 && x == x.floor()) {
        return NA;
    }
    let order = k as u32;
    let sign = if order.is_multiple_of(2) { -1.0 } else { 1.0 };
    if x < 0.0 {
        // psi_k(1 - x) (-1)^k - psi_k(x) = pi d^k/dx^k cot(pi x), a polynomial in the cotangent.
        let c = sin_pi(x + 0.5) / sin_pi(x);
        let mut poly = vec![0.0, 1.0];
        for _ in 0..order {
            // d/dt P(cot t) = -(1 + c^2) P'(c)
            let mut next = vec![0.0; poly.len() + 1];
            for (i, p) in poly.iter().enumerate().skip(1) {
                next[i - 1] -= i as f64 * p;
                next[i + 1] -= i as f64 * p;
            }
            poly = next;
        }
        let slope = poly.iter().rev().fold(0.0, |s, p| s * c + p);
        return -sign * polygamma(1.0 - x, k) - PI.powi(order as i32 + 1) * slope;
    }
    let factorial = |n: u32| (1..=n).fold(1.0, |f, i| f * f64::from(i));
    // Up to a large argument, then Stirling's series.
    let (mut far, mut sum) = (x, 0.0);
    while far < 22.0 {
        sum += far.powi(-(order as i32) - 1);
        far += 1.0;
    }
    let square = 1.0 / (far * far);
    let mut power = far.powi(-(order as i32));
    let mut tail = 0.0;
    // (2j + k - 1)! / (2j)!
    for (j, b) in (1u32..).zip(BERNOULLI) {
        power *= square;
        let ratio = if order == 0 {
            1.0 / f64::from(2 * j)
        } else {
            (2 * j + 1..2 * j + order).fold(1.0, |f, i| f * f64::from(i))
        };
        tail += b * ratio * power;
    }
    if order == 0 {
        return far.ln() - 0.5 / far - tail - sum;
    }
    let power = far.powi(-(order as i32));
    sign * (factorial(order - 1) * power + 0.5 * factorial(order) * power / far + tail + factorial(order) * sum)
}

// ---------------------------------------------------------------------------------------------
// Integrals
// ---------------------------------------------------------------------------------------------

/// A complex number, for the continued fractions below.
#[derive(Clone, Copy)]
struct Complex(f64, f64);

impl Complex {
    fn plus(self, re: f64, im: f64) -> Self {
        Complex(self.0 + re, self.1 + im)
    }

    /// `k / self`.
    fn under(self, k: f64) -> Self {
        let size = self.0 * self.0 + self.1 * self.1;
        Complex(k * self.0 / size, -k * self.1 / size)
    }

    fn times(self, o: Self) -> Self {
        Complex(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
}

/// `exp(z) E1(z) = 1 / (z + 1 - 1 / (z + 3 - 4 / (z + 5 - ...)))`.
fn scaled_exp_integral(re: f64, im: f64, terms: u32) -> Complex {
    let mut t = Complex(0.0, 0.0);
    for k in (1..=terms).rev() {
        let k = f64::from(k);
        t = t.plus(re + 2.0 * k + 1.0, im).under(-k * k);
    }
    t.plus(re + 1.0, im).under(1.0)
}

/// `E1(x)` for `x > 0`.
fn exp_integral(x: f64) -> f64 {
    if x.is_nan() || x <= 0.0 {
        return NA;
    }
    if x < 1.0 {
        let (mut term, mut sum) = (1.0, 0.0);
        for k in 1..30 {
            let k = f64::from(k);
            term *= -x / k;
            sum -= term / k;
        }
        return sum - x.ln() - EULER_GAMMA;
    }
    (-x).exp() * scaled_exp_integral(x, 0.0, 20 + (130.0 / x) as u32).0
}

/// `Ci(x)` and `Si(x)` for `x >= 0`.
fn trig_integrals(x: f64) -> (f64, f64) {
    if x.is_nan() {
        return (NA, NA);
    }
    if x < 3.0 {
        let (mut term, mut ci, mut si) = (1.0, 0.0, 0.0);
        for k in 0..40u32 {
            let n = f64::from(k);
            let part = if k == 0 { 0.0 } else { term / n };
            match k % 4 {
                0 => ci += part,
                1 => si += part,
                2 => ci -= part,
                _ => si -= part,
            }
            term *= x / (n + 1.0);
        }
        return (EULER_GAMMA + x.ln() + ci, si);
    }
    // E1(ix) = -Ci(x) + i (Si(x) - pi/2)
    let (sin, cos) = x.sin_cos();
    let e = scaled_exp_integral(0.0, x, 40 + (400.0 / x) as u32).times(Complex(cos, -sin));
    (-e.0, FRAC_PI_2 + e.1)
}

/// The Fresnel integrals `C(x)` and `S(x)` for `x >= 0`.
fn fresnel(x: f64) -> (f64, f64) {
    if x.is_nan() {
        return (NA, NA);
    }
    if x < 1.6 {
        let t = FRAC_PI_2 * x * x;
        let (mut term, mut c, mut s) = (x, 0.0, 0.0);
        for k in 0..40u32 {
            let part = term / f64::from(2 * k + 1);
            match k % 4 {
                0 => c += part,
                1 => s += part,
                2 => c -= part,
                _ => s -= part,
            }
            term *= t / f64::from(k + 1);
        }
        return (c, s);
    }
    // C + iS = (1 + i)/2 (1 - exp(i pi x^2 / 2) w), with w the scaled complementary error function at
    // z = sqrt(pi)/2 (1 - i) x, from its continued fraction.
    let z = x / FRAC_2_SQRT_PI;
    let mut t = Complex(z, -z);
    for k in (1..=20 + (300.0 / (x * x)) as u32).rev() {
        t = t.under(0.5 * f64::from(k)).plus(z, -z);
    }
    let w = t.under(0.5 * FRAC_2_SQRT_PI);
    // x^2 / 2 modulo 2, with the rounding of the square.
    let square = x * x;
    let turn = (0.5 * square) % 2.0 + 0.5 * x.mul_add(x, -square);
    let e = Complex(sin_pi(turn + 0.5), sin_pi(turn)).times(w);
    let v = Complex(0.5, 0.5).times(Complex(1.0 - e.0, -e.1));
    (v.0, v.1)
}

// ---------------------------------------------------------------------------------------------
// Elliptic integrals: Carlson's duplication
// ---------------------------------------------------------------------------------------------

/// How small the spread of the arguments must get before the series; its first neglected term is the sixth power.
const NARROW: f64 = 1e-3;

/// Sums of larger arguments leave the range of numbers.
const LARGEST: f64 = 1e300;

fn elliptic_rf(x: f64, y: f64, z: f64) -> f64 {
    if !(x.min(y).min(z) >= 0.0 && x.max(y).max(z) <= LARGEST) || x + y <= 0.0 || x + z <= 0.0 || y + z <= 0.0 {
        return NA;
    }
    let (mut x, mut y, mut z) = (x, y, z);
    loop {
        let mean = (x + y + z) / 3.0;
        let (a, b) = ((mean - x) / mean, (mean - y) / mean);
        let c = -a - b;
        if a.abs().max(b.abs()).max(c.abs()) < NARROW {
            let (e2, e3) = (a * b - c * c, a * b * c);
            return (1.0 - e2 / 10.0 + e3 / 14.0 + e2 * e2 / 24.0 - 3.0 * e2 * e3 / 44.0) / mean.sqrt();
        }
        let (rx, ry, rz) = (x.sqrt(), y.sqrt(), z.sqrt());
        let shift = rx * ry + rx * rz + ry * rz;
        (x, y, z) = (0.25 * (x + shift), 0.25 * (y + shift), 0.25 * (z + shift));
    }
}

/// For a negative `y` the Cauchy principal value.
fn elliptic_rc(x: f64, y: f64) -> f64 {
    if !(0.0..=LARGEST).contains(&x) || y == 0.0 || y.is_nan() || y.abs() > LARGEST {
        return NA;
    }
    if y < 0.0 {
        return (x / (x - y)).sqrt() * elliptic_rc(x - y, -y);
    }
    let (mut x, mut y) = (x, y);
    loop {
        let mean = (x + 2.0 * y) / 3.0;
        let s = (y - mean) / mean;
        if s.abs() < NARROW {
            return (1.0 + s * s * (0.3 + s * (1.0 / 7.0 + s * (0.375 + s * 9.0 / 22.0)))) / mean.sqrt();
        }
        let shift = 2.0 * x.sqrt() * y.sqrt() + y;
        (x, y) = (0.25 * (x + shift), 0.25 * (y + shift));
    }
}

/// The series of `R_J` and `R_D` in the deviations `a`, `b`, `c` and twice `d` from the mean.
fn third_kind_series(a: f64, b: f64, c: f64, d: f64) -> f64 {
    let e2 = a * b + a * c + b * c - 3.0 * d * d;
    let e3 = a * b * c + 2.0 * e2 * d + 4.0 * d * d * d;
    let e4 = (2.0 * a * b * c + e2 * d + 3.0 * d * d * d) * d;
    let e5 = a * b * c * d * d;
    1.0 - 3.0 * e2 / 14.0 + e3 / 6.0 + 9.0 * e2 * e2 / 88.0 - 3.0 * e4 / 22.0 - 9.0 * e2 * e3 / 52.0 + 3.0 * e5 / 26.0
}

fn elliptic_rd(x: f64, y: f64, z: f64) -> f64 {
    if x.min(y) < 0.0 || x + y <= 0.0 || z <= 0.0 || x.max(y).max(z) > LARGEST {
        return NA;
    }
    let (mut x, mut y, mut z) = (x, y, z);
    let (mut share, mut sum) = (1.0, 0.0);
    loop {
        let mean = (x + y + 3.0 * z) / 5.0;
        let (a, b) = ((mean - x) / mean, (mean - y) / mean);
        let c = -(a + b) / 3.0;
        if a.abs().max(b.abs()).max(c.abs()) < NARROW {
            return 3.0 * sum + share * third_kind_series(a, b, c, c) / (mean * mean.sqrt());
        }
        let (rx, ry, rz) = (x.sqrt(), y.sqrt(), z.sqrt());
        let shift = rx * ry + rx * rz + ry * rz;
        sum += share / (rz * (z + shift));
        share *= 0.25;
        (x, y, z) = (0.25 * (x + shift), 0.25 * (y + shift), 0.25 * (z + shift));
    }
}

/// For a negative `p` the Cauchy principal value.
fn elliptic_rj(x: f64, y: f64, z: f64, p: f64) -> f64 {
    if !(x.min(y).min(z) >= 0.0 && x.max(y).max(z) <= LARGEST)
        || x + y <= 0.0
        || x + z <= 0.0
        || y + z <= 0.0
        || p == 0.0
        || p.abs() > LARGEST
    {
        return NA;
    }
    if p < 0.0 {
        // Carlson's transformation to a positive last argument.
        let mut v = [x, y, z];
        v.sort_by(f64::total_cmp);
        let [x, y, z] = v;
        let q = -p;
        let up = y + (z - y) * (y - x) / (y + q);
        let whole = (up - y) * elliptic_rj(x, y, z, up) - 3.0 * elliptic_rf(x, y, z)
            + 3.0 * (x * y / (x * z + up * q) * z).sqrt() * elliptic_rc(x * z + up * q, up * q);
        return whole / (y + q);
    }
    let (mut x, mut y, mut z, mut p) = (x, y, z, p);
    let (mut share, mut sum) = (1.0, 0.0);
    loop {
        let mean = (x + y + z + 2.0 * p) / 5.0;
        let (a, b, c) = ((mean - x) / mean, (mean - y) / mean, (mean - z) / mean);
        let d = -(a + b + c) / 2.0;
        if a.abs().max(b.abs()).max(c.abs()).max(d.abs()) < NARROW {
            return 6.0 * sum + share * third_kind_series(a, b, c, d) / (mean * mean.sqrt());
        }
        let (rx, ry, rz) = (x.sqrt(), y.sqrt(), z.sqrt());
        let shift = rx * ry + rx * rz + ry * rz;
        let rp = p.sqrt();
        let (dx, dy, dz) = (rp + rx, rp + ry, rp + rz);
        // The factors are ordered so that neither tiny nor huge arguments leave the range of numbers.
        let e = (p - x) / dx / dx * ((p - y) / dy / dy) * ((p - z) / dz / dz);
        sum += share / dx / dy / dz * elliptic_rc(1.0, 1.0 + e);
        share *= 0.25;
        (x, y, z, p) = (0.25 * (x + shift), 0.25 * (y + shift), 0.25 * (z + shift), 0.25 * (p + shift));
    }
}

// ---------------------------------------------------------------------------------------------
// Theta and Lambert W
// ---------------------------------------------------------------------------------------------

/// `theta_k(x, q)` with the period 1 of NAG's definition (`cos(2 n pi x)`), `k` from 0 to 4 and 4 the same as 0.
fn jacobian_theta(k: f64, x: f64, q: f64) -> f64 {
    let k = k.trunc();
    if !(0.0..=4.0).contains(&k) || !(0.0..=1.0).contains(&q) {
        return NA;
    }
    // All four from the even ones, theta_2 and theta_3, by half a period.
    let half = matches!(k as u8, 1 | 2);
    let shift = match k as u8 {
        1 => -0.5,
        2 | 3 => 0.0,
        _ => 0.5,
    };
    let x = x % 2.0 + shift;
    if q == 1.0 {
        return if x == x.round() { NA } else { 0.0 };
    }
    if q < 0.3 {
        let cos = |t: f64| sin_pi(t + 0.5);
        let sum: f64 = (0..12)
            .map(|n| {
                let n = f64::from(n);
                if half {
                    2.0 * q.powf((n + 0.5) * (n + 0.5)) * cos((2.0 * n + 1.0) * x)
                } else if n == 0.0 {
                    1.0
                } else {
                    2.0 * q.powf(n * n) * cos(2.0 * n * x)
                }
            })
            .sum();
        return sum;
    }
    // Poisson's sum: bells of the width sqrt(-ln q) around the whole numbers.
    let width = -q.ln() / PI;
    let middle = -x.round();
    let sum: f64 = (-8..=8)
        .map(|n| {
            let n = middle + f64::from(n);
            let bell = exp_square(-PI / width, x + n);
            if half && n % 2.0 != 0.0 { -bell } else { bell }
        })
        .sum();
    sum / width.sqrt()
}

/// `lambertW(x[, branch[, offset]])`: the real branches 0 and -1 of the inverse of `w exp(w)`. With `offset` 1 the first
/// argument is the distance from the end of the domain, `-1/e`.
fn lambert_w(v: &[f64]) -> f64 {
    if v.iter().any(|a| a.is_nan()) {
        return NA;
    }
    let branch = v.get(1).map_or(0.0, |b| b.trunc());
    let offset = v.get(2).map_or(0.0, |o| o.trunc());
    if !(branch == 0.0 || branch == -1.0) || !(offset == 0.0 || offset == 1.0) {
        return NA;
    }
    /// `1/e` in two parts.
    const INVERSE_E: (f64, f64) = (0.367_879_441_171_442_33, -1.242_875_367_278_836_3e-17);
    let (x, above) = if offset == 1.0 {
        (v[0] - INVERSE_E.0 - INVERSE_E.1, v[0])
    } else {
        (v[0], (v[0] + INVERSE_E.0) + INVERSE_E.1)
    };
    // The nearest number to -1/e lies a little below it.
    if above < 0.0 && above > -2e-17 {
        return -1.0;
    }
    if above < 0.0 || (branch == -1.0 && x >= 0.0) {
        return NA;
    }
    if above * E < 0.3 {
        // Next to the branch point, for u = w + 1: 1 + (u - 1) exp(u) = u^2/2 + u^3/3 + u^4/8 + ... = e (x + 1/e).
        let target = above * E;
        let p = (2.0 * target).sqrt() * if branch == 0.0 { 1.0 } else { -1.0 };
        if p == 0.0 {
            return -1.0;
        }
        let mut u = p * (1.0 - p * (1.0 / 3.0 - p * (11.0 / 72.0 - p * 43.0 / 540.0)));
        for _ in 0..8 {
            let (mut term, mut sum) = (u, 0.0);
            for k in 2..40 {
                let k = f64::from(k);
                term *= u / k;
                sum += term * (k - 1.0);
            }
            let step = (sum - target) / (u * u.exp());
            u -= step;
            if step.abs() < 1e-16 * u.abs() {
                break;
            }
        }
        return u - 1.0;
    }
    if branch == 0.0 && x < 3.0 {
        let mut w = if x < 0.0 { x * (1.0 - x) } else { x.ln_1p() };
        for _ in 0..30 {
            // Halley's method.
            let e = w.exp();
            let f = w * e - x;
            let step = f / (e * (w + 1.0) - 0.5 * (w + 2.0) * f / (w + 1.0));
            w -= step;
            if step.abs() <= 1e-16 * w.abs() {
                break;
            }
        }
        return w;
    }
    // w + ln|w| = ln|x| on both branches.
    let l = x.abs().ln();
    let mut w = l - l.abs().ln();
    for _ in 0..50 {
        let step = (w + w.abs().ln() - l) * w / (w + 1.0);
        w -= step;
        if step.abs() <= 1e-16 * w.abs() {
            break;
        }
    }
    w
}

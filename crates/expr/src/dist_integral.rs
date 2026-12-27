//! Distributions without a closed form (T786): Landau, studentized range, non-central t, chi-square, beta and F, and the
//! bivariate normal. Each is an integral or a sum of positive terms, so small probabilities keep their digits.

use crate::numeric::{
    Tails, adaptive, beta_tails, beta_weight, gamma_tails, line_integral, line_integral_with_step,
    ln_chi_scale_density, ln_normal_lower, normal_density, normal_interval, normal_upper, panels, poisson_weight,
    solve_tail,
};
use std::f64::consts::{FRAC_PI_2, LN_2, PI, TAU};

// ---------------------------------------------------------------------------------------------
// Landau
// ---------------------------------------------------------------------------------------------

/// The exponent of the integrand of Zolotarev's representation at the angle `pi r / (1 + r)`; it rises from 0 at `r = 0`
/// about as `r` for large `r`.
fn landau_exponent(r: f64) -> f64 {
    let v = PI / (1.0 + r);
    let w = r * v;
    let (sin, cos) = if r < 1.0 { (w.sin(), w.cos()) } else { (v.sin(), -v.cos()) };
    (w / sin).ln() + 1.0 - w * cos / sin
}

/// Where the exponent reaches `d >= 0`.
fn landau_reach(d: f64) -> f64 {
    let (mut lo, mut hi) = (0.0, d + 2.0);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if landau_exponent(mid) < d {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    0.5 * (lo + hi)
}

/// The tails and the density of the standard Landau distribution (the stable law with exponent 1 and skewness 1) at `z`:
/// averages over the angle of `exp(-G)`, `1 - exp(-G)` and `G exp(-G)` with `G = g exp(landau_exponent)`.
pub(crate) fn landau(z: f64) -> (Tails, f64) {
    let ln_g = LN_2 - PI.ln() - 1.0 - FRAC_PI_2 * z;
    if ln_g > 6.62 {
        return (Tails { lower: 0.0, upper: 1.0 }, 0.0);
    }
    let g = ln_g.exp();
    // exp(-G) is done where G is 45 above its start. Below the transition at G = 1 the rest falls as exp(d).
    let end = landau_reach(if ln_g < -30.0 { 45f64.ln() - ln_g } else { (45.0 / g).ln_1p() });
    let transition = landau_reach((-ln_g).max(0.0));
    let start = (transition - 45.0).max(0.0);
    let count = (end - start).ceil().max(8.0) as u32;
    let area = |r: f64| 1.0 / ((1.0 + r) * (1.0 + r));
    let full = |r: f64| (ln_g + landau_exponent(r)).exp();
    let tails = if transition < 1.0 {
        // exp(-G) relative to its start, which can be very small.
        let rest = |r: f64| (-g * landau_exponent(r).exp_m1()).exp() * area(r);
        Tails::from_lower((-g).exp() * panels(rest, 0.0, end, count))
    } else {
        Tails::from_upper(panels(|r| -(-full(r)).exp_m1() * area(r), start, end, count) + 1.0 / (1.0 + end))
    };
    let density = if transition < 1.0 {
        let rest = |r: f64| full(r) * (-g * landau_exponent(r).exp_m1()).exp() * area(r);
        (-g).exp() * panels(rest, 0.0, end, count)
    } else {
        panels(|r| full(r) * (-full(r)).exp() * area(r), start, end, count)
    };
    (tails, FRAC_PI_2 * density)
}

/// The point of the standard Landau distribution with `p` below it.
pub(crate) fn landau_point(p: f64) -> f64 {
    let lower = p <= 0.5;
    solve_tail(if lower { p } else { 1.0 - p }, 0.0, lower, |z| {
        let (tails, density) = landau(z);
        (if lower { tails.lower } else { tails.upper }, density)
    })
}

// ---------------------------------------------------------------------------------------------
// Studentized range
// ---------------------------------------------------------------------------------------------

/// The logarithm of the probability that the range of `k` standard normal numbers is below (or above) `w`, for `w` up to
/// `LARGEST_RANGE`. It is finite also where the probability is below the smallest number: a cliff there would have the
/// integral over it take steps that are far too small.
fn ln_normal_range(w: f64, k: f64, upper: bool) -> f64 {
    if w == 0.0 {
        return if upper { 0.0 } else { f64::NEG_INFINITY };
    }
    let n = k - 1.0;
    // The largest base of the power, taken out of the sum.
    let most = if upper { 1.0 } else { normal_interval(-0.5 * w, w) };
    // The bell of the integrand is narrower for many numbers.
    let h = (0.6 / k.sqrt()).clamp(0.02, 0.2);
    let steps = ((w + 19.0) / h).ceil() as u32;
    let mut sum = 0.0;
    for i in 0..=steps {
        let z = -9.5 + h * f64::from(i);
        let bell = normal_density(z);
        let term = if upper {
            let all = normal_upper(-z);
            let below = normal_upper(w - z);
            all.powf(n) * -(n * (-below / all).ln_1p()).exp_m1()
        } else if w < 0.05 {
            (normal_interval(z - w, w) / most).powf(n)
        } else if z > w {
            ((normal_upper(z - w) - normal_upper(z)) / most).powf(n)
        } else {
            ((normal_upper(-z) - normal_upper(w - z)) / most).powf(n)
        };
        sum += bell * term;
    }
    ((h * k * sum).ln() + n * most.ln()).min(0.0)
}

/// A wider range has a probability below 1e-260 for up to 200 numbers, which is still well above the smallest number.
const LARGEST_RANGE: f64 = 50.0;

/// The studentized range of `k` means with `df` degrees of freedom: one tail at `q`.
fn range_tail(q: f64, df: f64, k: f64, upper: bool) -> f64 {
    let density = ln_chi_scale_density(df);
    let near = if upper { (20.0 / q).ln().min(0.0) } else { 0.0 };
    line_integral(|s| density(s) + ln_normal_range((q * s.exp()).min(LARGEST_RANGE), k, upper), near).min(1.0)
}

pub(crate) fn studentized_range(q: f64, df: f64, k: f64) -> f64 {
    let lower = range_tail(q, df, k, false);
    if lower < 0.9 { lower } else { 1.0 - range_tail(q, df, k, true) }
}

/// The point of the studentized range with `p` below it, for `p` between 0 and 1.
pub(crate) fn studentized_range_point(p: f64, df: f64, k: f64) -> f64 {
    let upper = p > 0.5;
    let target = if upper { 1.0 - p } else { p };
    // The secant method on the logarithms of q and of the tail, where the curve is nearly straight, inside a bracket.
    let off = |u: f64| range_tail(u.exp(), df, k, upper).ln() - target.ln();
    let (mut a, mut b) = (1.0, 1.2);
    let (mut off_a, mut off_b) = (off(a), off(b));
    let (mut lo, mut hi) = (f64::NEG_INFINITY, f64::INFINITY);
    for _ in 0..100 {
        for (u, d) in [(a, off_a), (b, off_b)] {
            if (d > 0.0) == upper {
                lo = lo.max(u);
            } else {
                hi = hi.min(u);
            }
        }
        let mut next = b - off_b * (b - a) / (off_b - off_a);
        if !(next > lo && next < hi && (next - b).abs() < 3.0) {
            next = match (lo.is_finite(), hi.is_finite()) {
                (true, true) => 0.5 * (lo + hi),
                (true, false) => lo + 1.0,
                _ => hi - 1.0,
            };
        }
        (a, off_a) = (b, off_b);
        (b, off_b) = (next, off(next));
        // The next step would be far below the rounding.
        if off_b == 0.0 || (b - a).abs() < 1e-9 * (1.0 + b.abs()) || hi - lo < 1e-15 {
            break;
        }
    }
    b.exp()
}

// ---------------------------------------------------------------------------------------------
// Non-central distributions
// ---------------------------------------------------------------------------------------------

/// `P(T <= t)` of the non-central t distribution: the normal probability of `t U - delta` averaged over
/// `U = sqrt(chi-square / df)`.
pub(crate) fn noncentral_t(t: f64, df: f64, delta: f64) -> f64 {
    if t * delta > 0.0 && delta.abs() > 10.0 && t.abs() > (0.5 * delta.abs()).max(10.0 * (2.0 * df).sqrt()) {
        // The other order: the probability that U is above (z + delta) / t, averaged over the normal z. It is the
        // smoother one for a large t.
        let share = |z: f64| {
            let u = ((z + delta) / t).max(0.0);
            let tails = gamma_tails(0.5 * df, 0.5 * df * u * u);
            if t > 0.0 { tails.upper } else { tails.lower }
        };
        return (line_integral(|z| -0.5 * z * z + share(z).ln(), 0.0) / TAU.sqrt()).min(1.0);
    }
    // The normal probability goes from 0 to 1 within 1 / delta of the place where t U = delta.
    let step = if t * delta > 0.0 { (0.7 / delta.abs()).min(0.1) } else { 0.1 };
    let density = ln_chi_scale_density(df);
    line_integral_with_step(|s| density(s) + ln_normal_lower(t * s.exp() - delta), 0.0, step).min(1.0)
}

/// The sum over `j` of the Poisson probability of `j` at the mean `half` times `term(j)`. The terms fall with `j`;
/// `step(j)` is `term(j) - term(j + 1)`, so all of them follow from the last by additions only.
fn poisson_mixture(half: f64, term: impl Fn(f64) -> f64, step: impl Fn(f64) -> f64) -> f64 {
    // Far enough above the mean that the weight is below 1e-20 of the largest.
    let mut j = (half + 10.0 * half.sqrt() + 40.0).floor();
    let mut weight = poisson_weight(j, half);
    while j > half && weight < 1e-30 {
        j -= 1.0;
        weight = poisson_weight(j, half);
    }
    let mut value = term(j);
    let mut sum = 0.0;
    loop {
        sum += weight * value;
        if j == 0.0 || half == 0.0 {
            break;
        }
        weight *= j / half;
        j -= 1.0;
        value += step(j);
        // Below the mean the weights fall faster and faster, and no term is above 1.
        if j < half && (weight == 0.0 || weight * (j + 1.0) < 1e-18 * sum) {
            break;
        }
    }
    if half == 0.0 { term(0.0) } else { sum.min(1.0) }
}

pub(crate) fn noncentral_chi2(x: f64, df: f64, lambda: f64) -> f64 {
    let (a, m) = (0.5 * df, 0.5 * x);
    // Without degrees of freedom the first term is the whole probability at 0.
    let term = |j: f64| if a + j == 0.0 { 1.0 } else { gamma_tails(a + j, m).lower };
    poisson_mixture(0.5 * lambda, term, |j| poisson_weight(a + j, m))
}

/// `y = 1 - x`.
pub(crate) fn noncentral_beta(x: f64, y: f64, a: f64, b: f64, lambda: f64) -> f64 {
    poisson_mixture(0.5 * lambda, |j| beta_tails(a + j, b, x, y).lower, |j| beta_weight(a + j, b, x, y) / (a + j))
}

// ---------------------------------------------------------------------------------------------
// Bivariate normal
// ---------------------------------------------------------------------------------------------

/// `P(X <= h, Y <= k)` with the correlation `rho`: Plackett's integral over the correlation, started at the independent
/// case for a positive `rho` and at the opposite case for a negative one, so that only positive parts are added.
pub(crate) fn bivariate_normal(h: f64, k: f64, rho: f64) -> f64 {
    // Beyond this the probability of one variable is 0 or 1 to the last digit.
    let (h, k) = (h.clamp(-40.0, 40.0), k.clamp(-40.0, 40.0));
    let lower = |z: f64| normal_upper(-z);
    if rho == 1.0 {
        return lower(h.min(k));
    }
    // P(-k < X <= h), the whole probability for the correlation -1.
    let opposite = || if h > -k { normal_interval(-k, h + k) } else { 0.0 };
    if rho == -1.0 {
        return opposite();
    }
    let part = |angle: f64| {
        // The exponent is ((h - k)^2 / cos^2 + ... ) written without a difference of large numbers.
        let sin = angle.sin();
        let cos2 = angle.cos().powi(2);
        let far = if sin > 0.0 {
            (h - k).powi(2) / (2.0 * cos2) + h * k / (1.0 + sin)
        } else {
            (h + k).powi(2) / (2.0 * cos2) - h * k / (1.0 - sin)
        };
        (-far).exp() / TAU
    };
    let end = rho.asin();
    if rho >= 0.0 {
        (lower(h) * lower(k) + adaptive(part, 0.0, end)).min(1.0)
    } else {
        (opposite() + adaptive(part, -FRAC_PI_2, end)).min(1.0)
    }
}

/// The shift between the location of the page's formula and that of the standard Landau distribution.
pub(crate) fn landau_shift(sigma: f64) -> f64 {
    2.0 / PI * sigma.ln()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_landau_exponent_starts_at_zero_and_grows() {
        assert!(landau_exponent(1e-6).abs() < 1e-10);
        assert!((landau_exponent(landau_reach(3.0)) - 3.0).abs() < 1e-12);
        // Both ways to write the angle agree where they meet.
        assert!((landau_exponent(1.0 - 1e-12) - landau_exponent(1.0)).abs() < 1e-11);
    }
}

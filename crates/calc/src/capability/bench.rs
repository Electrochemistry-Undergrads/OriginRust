//! Benchmark Z values and the parts per million outside the limits with their confidence limits (T775), by the formulas
//! of OriginLab's published page "Algorithm for Capability Analysis" (Statistical Process Control app).
//!
//! Tails are carried as logarithms: a process 40 deviations from a limit has a tail of 1e-350, below the smallest number a
//! computer has, and still a Z of 40.

use super::{Ppm, normal};
use statrs::distribution::{ChiSquared, ContinuousCDF};

const NONE: (f64, f64) = (f64::NAN, f64::NAN);

/// Benchmark Z values of one deviation, with confidence limits. Missing values are NaN.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bench {
    /// Deviations from the mean down to the lower limit.
    pub z_lsl: f64,
    /// Deviations from the mean up to the upper limit.
    pub z_usl: f64,
    /// The normal point with the whole share outside both limits above it.
    pub z_bench: f64,
    pub z_bench_ci: (f64, f64),
    /// The confidence limits of the expected parts per million below, above and outside.
    pub below_ci: (f64, f64),
    pub above_ci: (f64, f64),
    pub total_ci: (f64, f64),
}

impl Bench {
    pub(super) const EMPTY: Bench = Bench {
        z_lsl: f64::NAN,
        z_usl: f64::NAN,
        z_bench: f64::NAN,
        z_bench_ci: NONE,
        below_ci: NONE,
        above_ci: NONE,
        total_ci: NONE,
    };
}

/// The confidence level of intervals: two-sided, or one-sided bounds at the level.
#[derive(Debug, Clone, Copy)]
pub(super) struct Level {
    pub confidence: f64,
    pub one_sided: bool,
}

impl Level {
    /// The share left out at each end that is given.
    pub fn tail(self) -> f64 {
        if self.one_sided { 1.0 - self.confidence } else { (1.0 - self.confidence) / 2.0 }
    }

    /// The normal point of [`Level::tail`].
    pub fn z(self) -> f64 {
        -normal().inverse_cdf(self.tail())
    }
}

/// The logarithm of the normal density.
fn ln_density(z: f64) -> f64 {
    -0.5 * z * z - 0.5 * (2.0 * std::f64::consts::PI).ln()
}

/// The logarithm of the normal probability above `z`.
pub(super) fn ln_sf(z: f64) -> f64 {
    if z < 0.0 {
        return (-normal().cdf(z)).ln_1p();
    }
    if z < 5.0 {
        return normal().sf(z).ln();
    }
    // Laplace's continued fraction of Mills' ratio.
    let ratio = (1..=60).rev().fold(z, |f, k| z + f64::from(k) / f);
    ln_density(z) - ratio.ln()
}

/// The normal point with the logarithms of the shares above and below it.
pub(super) fn z_of(ln_above: f64, ln_below: f64) -> f64 {
    if ln_above.is_nan() || ln_below.is_nan() {
        return f64::NAN;
    }
    if ln_above > ln_below {
        return -z_of(ln_below, ln_above);
    }
    if ln_above == f64::NEG_INFINITY {
        return f64::INFINITY;
    }
    let mut z = if ln_above > -700.0 { -normal().inverse_cdf(ln_above.exp()) } else { (-2.0 * ln_above).sqrt() };
    for _ in 0..8 {
        let l = ln_sf(z);
        // Newton's step on the logarithm, whose slope is minus the density over the share.
        let step = (l - ln_above) * (l - ln_density(z)).exp();
        z += step;
        if step.abs() <= 1e-15 * z.abs().max(1.0) {
            break;
        }
    }
    z
}

/// `ln(exp(a) + exp(b))`.
fn ln_add(a: f64, b: f64) -> f64 {
    let (hi, lo) = if a >= b { (a, b) } else { (b, a) };
    if lo == f64::NEG_INFINITY { hi } else { hi + (lo - hi).exp().ln_1p() }
}

/// `ln(exp(a) - exp(b))`, NaN for `b` above `a`.
fn ln_less(a: f64, b: f64) -> f64 {
    if b == f64::NEG_INFINITY { a } else { a + (-(b - a).exp()).ln_1p() }
}

/// The logarithms of the shares outside and inside, from those below and above each limit: `(below, above)` for the lower
/// limit, then for the upper one.
pub(super) fn outside(lower: (f64, f64), upper: (f64, f64)) -> (f64, f64) {
    let out = ln_add(lower.0, upper.1);
    // Inside from whichever tail is the shorter one, so that the difference keeps its digits.
    let inside = if out < -0.7 {
        (-out.exp()).ln_1p()
    } else if upper.0 < lower.1 {
        ln_less(upper.0, lower.0)
    } else {
        ln_less(lower.1, upper.1)
    };
    (out, inside)
}

/// The benchmark values for a mean `z_lsl` deviations above the lower and `z_usl` below the upper limit (NaN: no such
/// limit), from `n` values and a deviation with `nu` degrees of freedom (NaN: no intervals).
pub(super) fn bench(z_lsl: f64, z_usl: f64, n: f64, nu: f64, level: Level) -> Bench {
    let both = !z_lsl.is_nan() && !z_usl.is_nan();
    if !both {
        let z = if z_lsl.is_nan() { z_usl } else { z_lsl };
        let (z_ci, ppm) = one_limit(z, n, nu, level);
        let mut b = Bench { z_lsl, z_usl, z_bench: z, z_bench_ci: z_ci, total_ci: ppm, ..Bench::EMPTY };
        if z_lsl.is_nan() {
            b.above_ci = ppm;
        } else {
            b.below_ci = ppm;
        }
        return b;
    }
    let (ln_p, ln_q) = outside((ln_sf(z_lsl), ln_sf(-z_lsl)), (ln_sf(-z_usl), ln_sf(z_usl)));
    let mut b = Bench { z_lsl, z_usl, z_bench: z_of(ln_p, ln_q), ..Bench::EMPTY };
    b.below_ci = one_limit(z_lsl, n, nu, level).1;
    b.above_ci = one_limit(z_usl, n, nu, level).1;
    if !nu.is_finite() {
        return b;
    }
    // The variance of ln(p / (1 - p)) by the delta method; the deviation cancels.
    let over = |z: f64| (ln_density(z) - ln_p - ln_q).exp();
    let by_mean = over(z_usl) - over(z_lsl);
    let by_variance = (z_usl * over(z_usl) + z_lsl * over(z_lsl)) / 2.0;
    let half = level.z() * (by_mean * by_mean / n + by_variance * by_variance * 2.0 / nu).sqrt();
    let logit = ln_p - ln_q;
    // The logarithms of p and 1 - p at a logit.
    let shares = |l: f64| (-ln_add(0.0, -l), -ln_add(0.0, l));
    let (low, high) = (shares(logit - half), shares(logit + half));
    b.z_bench_ci = (z_of(high.0, high.1), if level.one_sided { f64::NAN } else { z_of(low.0, low.1) });
    b.total_ci = (if level.one_sided { f64::NAN } else { 1e6 * low.0.exp() }, 1e6 * high.0.exp());
    b
}

/// The confidence limits of a single Z and of the parts per million beyond its limit.
fn one_limit(z: f64, n: f64, nu: f64, level: Level) -> ((f64, f64), (f64, f64)) {
    if !z.is_finite() || !nu.is_finite() {
        return (NONE, NONE);
    }
    let error = (1.0 / n + z * z / (2.0 * nu)).sqrt();
    let half = level.z() * error;
    let ppm = |z: f64| 1e6 * ln_sf(z).exp();
    if level.one_sided {
        let low = lower_bound(z, n, nu, level.confidence, error);
        return ((low, f64::NAN), (f64::NAN, ppm(low)));
    }
    ((z - half, z + half), (ppm(z + half), ppm(z - half)))
}

/// The one-sided lower confidence bound of a Z: `d / sqrt(n)` with the noncentrality `d` for which a noncentral t variable
/// lies below `sqrt(n) z` with the probability `confidence`. `error` is about the standard error of `z`. For a negative `z`
/// and a level near one half the bound lies above `z`.
fn lower_bound(z: f64, n: f64, nu: f64, confidence: f64, error: f64) -> f64 {
    let t = n.sqrt() * z;
    let f = |bound: f64| noncentral_t(t, nu, n.sqrt() * bound) - confidence;
    // The probability falls with the noncentrality: away from `z` in steps that double until the sign of `f` changes.
    let end = |step: f64, sign: f64| (1..=21).map(|k| z + step * f64::from((1 << k) - 1)).find(|b| sign * f(*b) >= 0.0);
    let (Some(mut low), Some(mut high)) = (end(-error, 1.0), end(error, -1.0)) else { return f64::NAN };
    for _ in 0..200 {
        let mid = 0.5 * (low + high);
        if mid <= low || mid >= high {
            break;
        }
        if f(mid) >= 0.0 {
            low = mid
        } else {
            high = mid
        }
        if high - low <= 1e-14 * mid.abs().max(error) {
            break;
        }
    }
    0.5 * (low + high)
}

/// The distribution function of the noncentral t distribution at `t`: the mean of `Phi(t s - d)` over `s`, the root of a
/// chi-square variable over its degrees of freedom `nu`. The trapezoid rule on the logarithm of `s` is exact to rounding
/// here, because everything is smooth and falls off at both ends.
fn noncentral_t(t: f64, nu: f64, d: f64) -> f64 {
    let width = 1.0 / (2.0 * nu).sqrt();
    let share = |z: f64| if z > 0.0 { normal().sf(z) } else { 1.0 - normal().cdf(z) };
    if t.abs() * width > 100.0 {
        // The normal part is narrow beside that of the deviation: over it instead, with the share of the chi-square.
        let Ok(chi) = ChiSquared::new(nu) else { return f64::NAN };
        let sum = (-36..=36).map(|i| {
            let x = 0.25 * f64::from(i);
            let s = (x + d) / t;
            let beyond = if s <= 0.0 { 1.0 } else { chi.sf(nu * s * s) };
            ln_density(x).exp() * if t > 0.0 { beyond } else { 1.0 - beyond }
        });
        return 0.25 * sum.sum::<f64>();
    }
    let step = 0.2 * width.min(1.0 / (1.0 + t.abs())).min(0.5);
    // The density of u = ln s, less its largest logarithm: exp(nu (u - (e^(2 u) - 1) / 2)).
    let density = |u: f64| (nu * (u - 0.5 * (2.0 * u).exp_m1())).exp();
    let (mut sum, mut all) = (0.0, 0.0);
    for up in [1.0, -1.0] {
        let mut i = if up > 0.0 { 0.0 } else { 1.0 };
        loop {
            let u = up * i * step;
            let w = density(u);
            if w < 1e-18 {
                break;
            }
            all += w;
            sum += w * share(d - t * u.exp());
            i += 1.0;
        }
    }
    sum / all
}

/// The expected parts per million beyond limits at these Z values (NaN: no limit).
pub(super) fn expected(z_lsl: f64, z_usl: f64) -> Ppm {
    let share = |z: f64| if z.is_nan() { 0.0 } else { ln_sf(z).exp() };
    Ppm::of(share(z_lsl), share(z_usl))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tails_and_points_go_together_far_out() {
        for z in [-40.0, -8.3, -1.0, 0.0, 0.3, 4.999, 5.0, 8.0, 40.0, 1e6] {
            let back = z_of(ln_sf(z), ln_sf(-z));
            assert!((back - z).abs() <= 1e-13 * f64::abs(z).max(1.0), "{z}: {back}");
        }
    }

    #[test]
    fn the_exact_lower_bound_of_one_limit() {
        // Z, n, degrees of freedom, level and the bound from scipy.stats.nct with scipy.optimize.brentq. With Z below 0
        // and a level near one half the bound lies above Z.
        for (z, n, nu, level, want) in [
            (-1.3, 2.0, 1.0, 0.500001, -0.9594226756462048),
            (-1.3, 2.0, 1.0, 0.51, -0.9853844973373592),
            (-1.3, 2.0, 1.0, 0.9999, -5.75755021222638),
            (-50.0, 3.0, 2.0, 0.51, -42.2317050154474),
            (-50.0, 3.0, 2.0, 0.9, -75.87927524324371),
            (-200.0, 8.0, 7.0, 0.500001, -190.42550264292822),
            (0.0, 5.0, 4.0, 0.51, -0.011211156597635219),
            (0.0, 5.0, 4.0, 0.9999, -1.663194734184286),
            (3.0, 2.0, 1.0, 0.55, 1.8411699408667979),
            (3.0, 2.0, 1.0, 0.9999, -2.053616772836111),
            (4.8, 150.0, 149.0, 0.500001, 4.789471556668188),
            (4.8, 150.0, 149.0, 0.9999, 3.7486794484156407),
        ] {
            let got = one_limit(z, n, nu, Level { confidence: level, one_sided: true }).0.0;
            assert!((got - want).abs() <= 1e-9 * f64::abs(want).max(1.0), "{z} {n} {level}: {got} vs {want}");
        }
    }

    #[test]
    fn the_noncentral_t_distribution_against_closed_forms() {
        // d = 0 is Student's distribution: for 1 degree of freedom 1/2 + atan(t) / pi, for 2 a square root.
        for t in [-3.0f64, -0.4, 0.0, 1.0, 12.0] {
            let one = 0.5 + t.atan() / std::f64::consts::PI;
            let two = 0.5 + t / (2.0 * (2.0 + t * t).sqrt());
            assert!((noncentral_t(t, 1.0, 0.0) - one).abs() < 1e-11, "{t}");
            assert!((noncentral_t(t, 2.0, 0.0) - two).abs() < 1e-11, "{t}");
        }
        // t = 0 leaves the normal part alone.
        assert!((noncentral_t(0.0, 7.0, 1.5) - normal().sf(1.5)).abs() < 1e-14);
        // Both ways of integrating meet.
        let (nu, t) = (20.0f64, 100.0 * 40f64.sqrt());
        let (a, b) = (noncentral_t(t * 0.9999, nu, 600.0), noncentral_t(t * 1.0001, nu, 600.0));
        assert!((a - b).abs() < 1e-3 && a > 0.05 && b < 0.95, "{a} {b}");
    }
}

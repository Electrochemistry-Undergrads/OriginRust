//! The p-values of the goodness-of-fit tests of Origin's Distribution Fit (`docs/spec/statistics.md`, 16.1).
//!
//! The rules follow OriginLab's published algorithm page of the Distribution Fit (critical values of
//! D'Agostino and Stephens, 1986, with linear interpolation) and the description of the NAG routine it names for
//! the plain Kolmogorov-Smirnov test. Two rules are not on those pages and were found by fitting the numbers that
//! Origin printed: the effective sample size `n + 2` of [`ks_p`] above 100 numbers, and the factor of the Weibull
//! A2 (`0.2 / sqrt(n)`, where the page has `0.2 / n`). `tests/origin_distfit.rs` compares every measured row.

use crate::distfit::Family;
use crate::normality::ad_normal_p;
use statrs::function::gamma::ln_gamma;

/// A p-value as a table of critical values gives it: a number, or only a bound outside the table.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GofP {
    Value(f64),
    /// `>bound`
    Above(f64),
    /// `>=bound`
    AtLeast(f64),
    /// `<bound`
    Below(f64),
    /// `<=bound`
    AtMost(f64),
}

impl GofP {
    /// The sign Origin prints before the bound (empty for a number), and the number.
    pub fn parts(self) -> (&'static str, f64) {
        match self {
            GofP::Value(p) => ("", p),
            GofP::Above(p) => (">", p),
            GofP::AtLeast(p) => (">=", p),
            GofP::Below(p) => ("<", p),
            GofP::AtMost(p) => ("<=", p),
        }
    }

    /// True if the distribution is rejected at the 5 % level.
    pub fn rejects(self) -> bool {
        self.parts().1 < 0.05
    }
}

/// Largest sample size for which [`ks_p`] uses the exact one-sided probability.
const KS_EXACT_ONE_SIDED: usize = 100;

/// The exact probability that the one-sided Kolmogorov-Smirnov distance of `n` numbers is `d` or more (Smirnov; the
/// sum of Birnbaum and Tingey, every term of which is positive).
fn smirnov_sf(n: usize, d: f64) -> f64 {
    if d.is_nan() {
        return f64::NAN;
    }
    if d <= 0.0 {
        return 1.0;
    }
    if d >= 1.0 {
        return 0.0;
    }
    let nf = n as f64;
    let ln_fact = ln_gamma(nf + 1.0);
    let mut sum = 0.0;
    for j in 0..n {
        let jf = j as f64;
        let rest = 1.0 - d - jf / nf;
        if rest <= 0.0 {
            break;
        }
        let ln_choose = ln_fact - ln_gamma(jf + 1.0) - ln_gamma(nf - jf + 1.0);
        sum += (ln_choose + (jf - 1.0) * (d + jf / nf).ln() + (nf - jf) * rest.ln()).exp();
    }
    (d * sum).clamp(0.0, 1.0)
}

/// Origin's p-value of the plain Kolmogorov-Smirnov test for a two-sided distance `d` of `n` numbers: twice the
/// one-sided probability, at most 1. That probability is exact up to 100 numbers and `exp(-2 (n + 2) d^2)` above.
/// Doubling is close for a small p and too large for a p above about 0.1 (the exact two-sided p is
/// `1 - kolmogorov_cdf(n, d)`).
pub fn ks_p(n: usize, d: f64) -> f64 {
    let one_sided =
        if n <= KS_EXACT_ONE_SIDED { smirnov_sf(n, d) } else { (-2.0 * (n as f64 + 2.0) * d.max(0.0).powi(2)).exp() };
    (2.0 * one_sided).min(1.0)
}

/// Critical values and their p-values: ascending values, descending p.
type Table = [(f64, f64)];

/// The p-value of `x` by linear interpolation in the table; outside it, the side `x` is on.
fn interpolate(table: &Table, x: f64) -> Result<f64, std::cmp::Ordering> {
    use std::cmp::Ordering::{Greater, Less};
    if x < table[0].0 {
        return Err(Less);
    }
    table
        .windows(2)
        .find(|w| x <= w[1].0)
        .map(|w| w[0].1 + (w[1].1 - w[0].1) * (x - w[0].0) / (w[1].0 - w[0].0))
        .ok_or(Greater)
}

// The tables are Origin's, as its page prints them and its measured p-values confirm, also where a simulation gives
// another value: 0.96 in place of the 0.995 of the normal (the measured 0.04722 for D* = 0.9061 needs 0.995), and the
// Weibull values are those of Kuiper's V, not of D, so that test almost never rejects.
const KS_NORMAL: &Table = &[(0.775, 0.15), (0.819, 0.1), (0.895, 0.05), (0.995, 0.025), (1.035, 0.01)];
const KS_EXPONENTIAL: &Table = &[(0.926, 0.15), (0.995, 0.1), (1.094, 0.05), (1.184, 0.025), (1.298, 0.01)];
const KS_WEIBULL: &Table = &[(1.372, 0.1), (1.477, 0.05), (1.577, 0.025), (1.671, 0.01)];
const KS_GAMMA: &Table =
    &[(0.74, 0.25), (0.78, 0.2), (0.8, 0.15), (0.858, 0.1), (0.928, 0.05), (0.99, 0.025), (1.069, 0.01), (1.13, 0.005)];

/// The p-value of the K-S modified statistic `d` of `n` numbers against the fitted `family`.
pub fn ks_modified_p(family: Family, n: usize, d: f64) -> GofP {
    let nf = n as f64;
    let q = nf.sqrt();
    let (table, x) = match family {
        Family::Normal | Family::Lognormal => (KS_NORMAL, d * (q - 0.01 + 0.85 / q)),
        Family::Exponential => (KS_EXPONENTIAL, (d - 0.2 / nf) * (q + 0.26 + 0.5 / q)),
        Family::Gamma => (KS_GAMMA, d * (q + 0.3 / q)),
        Family::Weibull => (KS_WEIBULL, d * q),
    };
    match interpolate(table, x) {
        Ok(p) => GofP::Value(p),
        Err(std::cmp::Ordering::Less) => GofP::Above(table[0].1),
        Err(_) => GofP::AtMost(table[table.len() - 1].1),
    }
}

const AD_WEIBULL: &Table = &[(0.474, 0.25), (0.637, 0.1), (0.757, 0.05), (0.877, 0.025), (1.038, 0.01)];
/// For a gamma shape up to 1, above 1 up to 8, and above 8.
const AD_GAMMA: [&Table; 3] = [
    &[(0.486, 0.25), (0.657, 0.1), (0.786, 0.05), (0.917, 0.025), (1.092, 0.01), (1.227, 0.005)],
    &[(0.473, 0.25), (0.637, 0.1), (0.759, 0.05), (0.883, 0.025), (1.048, 0.01), (1.173, 0.005)],
    &[(0.47, 0.25), (0.631, 0.1), (0.752, 0.05), (0.873, 0.025), (1.035, 0.01), (1.159, 0.005)],
];

/// The p-value of `z = A2 (1 + 0.6 / n)` of an exponential distribution whose mean was estimated.
///
/// OriginLab's page prints the third exponent with `- 0.3 z^2`. That makes p jump from 0.08 up to 0.13 at 0.95; with
/// `+ 0.3 z^2` the pieces join, and a simulation agrees (z = 0.736: 0.253, this 0.2505, the page's sign 0.181). No
/// measured row lies in that range. The decision at 5 % is the same with both.
fn ad_exponential_p(z: f64) -> f64 {
    let p = if z <= 0.26 {
        1.0 - (-12.2204 + 67.459 * z - 110.3 * z * z).exp()
    } else if z <= 0.51 {
        1.0 - (-6.1327 + 20.218 * z - 18.663 * z * z).exp()
    } else if z <= 0.95 {
        (0.9209 - 3.353 * z + 0.3 * z * z).exp()
    } else if z <= 10.03 {
        (0.731 - 3.009 * z + 0.15 * z * z).exp()
    } else {
        0.0
    };
    p.clamp(0.0, 1.0)
}

/// The p-value of the Anderson-Darling statistic `a2` of `n` numbers against the fitted `family`; `params` as in
/// `DistFit::params` (the shape of the gamma chooses its table). None for an `a2` that is not a number.
pub fn ad_p(family: Family, params: &[f64], n: usize, a2: f64) -> Option<GofP> {
    if a2.is_nan() {
        return None;
    }
    let nf = n as f64;
    let (table, x) = match family {
        Family::Normal | Family::Lognormal => {
            return Some(GofP::Value(ad_normal_p(a2 * (1.0 + 0.75 / nf + 2.25 / (nf * nf)))));
        }
        Family::Exponential => return Some(GofP::Value(ad_exponential_p(a2 * (1.0 + 0.6 / nf)))),
        Family::Weibull => (AD_WEIBULL, a2 * (1.0 + 0.2 / nf.sqrt())),
        Family::Gamma => {
            let k = params[0];
            (AD_GAMMA[if k <= 1.0 { 0 } else { usize::from(k > 8.0) + 1 }], a2)
        }
    };
    Some(match interpolate(table, x) {
        Ok(p) => GofP::Value(p),
        Err(std::cmp::Ordering::Less) => GofP::AtLeast(table[0].1),
        Err(_) => GofP::Below(table[table.len() - 1].1),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_one_sided_probability_is_scipys() {
        // scipy.stats.ksone.sf(d, n), scipy 1.18
        let cases = [
            (3, 0.2, 0.712),
            (3, 0.9, 0.0009999999999999994),
            (5, 0.4, 0.15455999999999998),
            (12, 0.05, 0.9144830320941844),
            (12, 0.29089, 0.10764733925207721),
            (12, 0.56883, 0.00016850447379233985),
            (30, 0.13558, 0.3042973152196286),
            (30, 0.5, 9.233655014802096e-08),
            (50, 0.02, 0.9472237641358117),
            (77, 0.3, 6.070711042605712e-07),
            (100, 0.01, 0.9732196650552324),
            (100, 0.08, 0.2638568897514003),
            (100, 0.2, 0.0002775963664037337),
            (100, 0.6, 2.956411078198119e-35),
        ];
        for (n, d, want) in cases {
            let got = smirnov_sf(n, d);
            assert!((got - want).abs() <= 1e-11 * want, "n {n}, d {d}: {got:e}, scipy {want:e}");
        }
        assert_eq!((smirnov_sf(10, 0.0), smirnov_sf(10, 1.0)), (1.0, 0.0));
        assert!(smirnov_sf(10, f64::NAN).is_nan());
    }

    #[test]
    fn the_plain_p_is_twice_the_one_sided_one_at_most_1() {
        assert_eq!(ks_p(12, 0.09), 1.0);
        assert_eq!(ks_p(100, 0.2), 2.0 * smirnov_sf(100, 0.2));
        assert!((ks_p(101, 0.2) - 2.0 * (-2.0_f64 * 103.0 * 0.04).exp()).abs() < 1e-18);
        // No jump worth the name where the rule changes.
        assert!((ks_p(101, 0.1) / ks_p(100, 0.1) - 1.0).abs() < 0.04);
        assert_eq!((ks_p(5, 1.0), ks_p(500, 0.0)), (0.0, 1.0));
    }

    #[test]
    fn a_critical_value_of_the_tables_gives_its_own_p_and_the_outside_a_bound() {
        // The Weibull factor is sqrt(n): 100 numbers make the statistic a tenth of the critical value.
        assert_eq!(ks_modified_p(Family::Weibull, 100, 0.1371), GofP::Above(0.1));
        assert_eq!(ks_modified_p(Family::Weibull, 100, 0.1673), GofP::AtMost(0.01));
        for (d, want) in [(0.137_200_000_1, 0.1), (0.1477, 0.05), (0.1577, 0.025), (0.1671, 0.01), (0.14245, 0.075)] {
            let (sign, p) = ks_modified_p(Family::Weibull, 100, d).parts();
            assert!(sign.is_empty() && (p - want).abs() < 1e-6, "{d}: {sign}{p}");
        }
        assert_eq!(ks_modified_p(Family::Normal, 10, 0.1), GofP::Above(0.15));
        assert_eq!(ks_modified_p(Family::Lognormal, 10, 0.5), GofP::AtMost(0.01));
        assert_eq!(ks_modified_p(Family::Exponential, 10, 0.1), GofP::Above(0.15));
        assert_eq!(ks_modified_p(Family::Exponential, 10, 0.9), GofP::AtMost(0.01));
        assert_eq!(ks_modified_p(Family::Gamma, 10, 0.1), GofP::Above(0.25));
        assert_eq!(ks_modified_p(Family::Gamma, 10, 0.5), GofP::AtMost(0.005));
        // The shape of the gamma chooses the table: 1 and 8 belong to the lower one.
        for (k, x) in [(0.5, 0.786), (1.0, 0.786), (1.01, 0.759), (8.0, 0.759), (8.01, 0.752)] {
            assert_eq!(ad_p(Family::Gamma, &[k, 1.0], 20, x), Some(GofP::Value(0.05)), "shape {k}");
        }
        assert_eq!(ad_p(Family::Gamma, &[2.0, 1.0], 20, 0.4), Some(GofP::AtLeast(0.25)));
        assert_eq!(ad_p(Family::Gamma, &[2.0, 1.0], 20, 2.0), Some(GofP::Below(0.005)));
        assert_eq!(ad_p(Family::Weibull, &[2.0, 1.0], 20, f64::NAN), None);
    }

    #[test]
    fn the_exponential_a2_formula_falls_and_joins_at_its_breaks() {
        let mut last = 1.0;
        for i in 0..=2000 {
            let p = ad_exponential_p(i as f64 * 0.006);
            assert!(p <= last + 1e-4 && (0.0..=1.0).contains(&p), "{i}: {p} after {last}");
            last = p;
        }
        for z in [0.26, 0.51, 0.95] {
            assert!((ad_exponential_p(z) - ad_exponential_p(z + 1e-9)).abs() < 2e-3, "{z}");
        }
        // 200000 simulated samples of 50 numbers each: the share above z.
        for (z, p) in [(0.45, 0.574), (0.6, 0.375), (0.736, 0.253), (0.9, 0.159), (1.321, 0.0506)] {
            assert!((ad_exponential_p(z) - p).abs() < 0.02, "{z}: {}", ad_exponential_p(z));
        }
        assert_eq!(ad_exponential_p(10.04), 0.0);
    }

    #[test]
    fn the_decision_is_taken_at_5_percent() {
        assert!(GofP::AtMost(0.01).rejects() && GofP::Value(0.049).rejects() && GofP::Below(0.005).rejects());
        assert!(!GofP::Value(0.05).rejects() && !GofP::Above(0.1).rejects() && !GofP::AtLeast(0.25).rejects());
    }
}

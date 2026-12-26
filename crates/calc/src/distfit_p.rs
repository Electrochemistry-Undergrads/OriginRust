//! The p-values of the goodness-of-fit tests of Origin's Distribution Fit (statistics.md 16.1): K-S modified
//! and Anderson-Darling, each read from a table of critical values or a published approximation that depends
//! on the family.

use crate::Family;
use crate::normality::ad_normal_p;

/// A p-value as Origin's goodness-of-fit table shows it: a number, or only the side of a table bound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum GofP {
    Value(f64),
    /// `>x`
    Above(f64),
    /// `>=x`
    AtLeast(f64),
    /// `<=x`
    AtMost(f64),
    /// `<x`
    Below(f64),
}

impl GofP {
    /// The number, or the bound: what the decision at a significance level is taken on.
    pub fn value(self) -> f64 {
        match self {
            GofP::Value(p) | GofP::Above(p) | GofP::AtLeast(p) | GofP::AtMost(p) | GofP::Below(p) => p,
        }
    }

    /// The side written before a bound, empty for a number.
    pub fn sign(self) -> &'static str {
        match self {
            GofP::Value(_) => "",
            GofP::Above(_) => ">",
            GofP::AtLeast(_) => ">=",
            GofP::AtMost(_) => "<=",
            GofP::Below(_) => "<",
        }
    }
}

/// A table of the modified K-S statistic: the critical values and the p at each. Below the first value the p
/// is above its p, from the last value on it is at most the last p; between, it is interpolated linearly.
struct Table {
    critical: &'static [f64],
    p: &'static [f64],
}

impl Table {
    fn p(&self, x: f64) -> GofP {
        let last = self.critical.len() - 1;
        if x < self.critical[0] {
            return GofP::Above(self.p[0]);
        }
        match (1..=last).find(|&i| x < self.critical[i]) {
            Some(i) => {
                let (lo, hi) = (self.critical[i - 1], self.critical[i]);
                GofP::Value(self.p[i - 1] - (x - lo) * (self.p[i - 1] - self.p[i]) / (hi - lo))
            }
            None => GofP::AtMost(self.p[last]),
        }
    }
}

/// The p of the modified K-S statistic `d` of a fit to `n` numbers. The statistic is scaled by a factor of
/// `n` that belongs to the family (Stephens' modified statistics).
pub(crate) fn ks_modified_p(family: Family, n: usize, d: f64) -> GofP {
    let n = n as f64;
    let root = n.sqrt();
    let (x, table) = match family {
        Family::Normal | Family::Lognormal => (
            (root - 0.01 + 0.85 / root) * d,
            Table { critical: &[0.775, 0.819, 0.895, 0.995, 1.035], p: &[0.15, 0.1, 0.05, 0.025, 0.01] },
        ),
        Family::Exponential => (
            (root + 0.26 + 0.5 / root) * (d - 0.2 / n),
            Table { critical: &[0.926, 0.995, 1.094, 1.184, 1.298], p: &[0.15, 0.1, 0.05, 0.025, 0.01] },
        ),
        Family::Gamma => (
            (root + 0.3 / root) * d,
            Table {
                critical: &[0.74, 0.78, 0.8, 0.858, 0.928, 0.99, 1.069, 1.13],
                p: &[0.25, 0.2, 0.15, 0.1, 0.05, 0.025, 0.01, 0.005],
            },
        ),
        Family::Weibull => (root * d, Table { critical: &[1.372, 1.477, 1.557, 1.671], p: &[0.1, 0.05, 0.025, 0.01] }),
    };
    table.p(x)
}

/// The p of the Anderson-Darling statistic `a2` of a fit to `n` numbers; `shape` is the gamma's.
pub(crate) fn ad_p(family: Family, n: usize, a2: f64, shape: f64) -> GofP {
    let n = n as f64;
    match family {
        // D'Agostino and Stephens, for estimated mean and standard deviation.
        Family::Normal | Family::Lognormal => {
            let z = a2 * (1.0 + 0.75 / n + 2.25 / (n * n));
            // 153.467 = 5.709 / (2 * 0.0186): where the formula stops falling.
            if z >= 153.467 { GofP::Below(0.005) } else { GofP::Value(ad_normal_p(z)) }
        }
        Family::Exponential => {
            let x = a2 * (1.0 + 0.6 / n);
            GofP::Value(if x > 10.03 {
                0.0
            } else if x > 0.95 {
                (0.731 - (3.009 - 0.15 * x) * x).exp()
            } else if x > 0.51 {
                (0.9209 - (3.353 - 0.3 * x) * x).exp()
            } else if x > 0.26 {
                1.0 - ((20.218 - 18.663 * x) * x - 6.1327).exp()
            } else {
                1.0 - ((67.459 - 110.3 * x) * x - 12.2204).exp()
            })
        }
        Family::Gamma => {
            // Critical values by the fitted shape (a shape that is not a number falls in the last group).
            let critical: &[f64; 6] = if shape > 0.0 && shape <= 1.0 {
                &[0.486, 0.657, 0.786, 0.917, 1.092, 1.227]
            } else if shape > 1.0 && shape <= 8.0 {
                &[0.473, 0.637, 0.759, 0.883, 1.048, 1.173]
            } else {
                &[0.47, 0.631, 0.752, 0.873, 1.035, 1.159]
            };
            let p = [0.25, 0.1, 0.05, 0.025, 0.01, 0.005];
            if a2 <= critical[0] {
                GofP::AtLeast(p[0])
            } else {
                match (1..6).find(|&i| a2 <= critical[i]) {
                    Some(i) => {
                        let (lo, hi) = (critical[i - 1], critical[i]);
                        GofP::Value(p[i - 1] - (a2 - lo) * (p[i - 1] - p[i]) / (hi - lo))
                    }
                    None => GofP::Below(p[5]),
                }
            }
        }
        Family::Weibull => {
            let x = a2 * (1.0 + 0.2 / n.sqrt());
            let critical = [0.474, 0.637, 0.757, 0.877, 1.038];
            let p = [0.25, 0.1, 0.05, 0.025, 0.01];
            if x < critical[0] {
                GofP::AtLeast(p[0])
            } else {
                match (1..5).find(|&i| x <= critical[i]) {
                    Some(i) => {
                        let (lo, hi) = (critical[i - 1], critical[i]);
                        GofP::Value(p[i - 1] - (x - lo) * (p[i - 1] - p[i]) / (hi - lo))
                    }
                    None => GofP::Below(p[4]),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::normality::origin_kolmogorov_smirnov_p;

    #[test]
    fn the_rows_printed_in_originlabs_tutorial_are_reproduced() {
        // The two report tables in the pictures of OriginLab's published tutorial "Distribution Fit" (617 numbers: the
        // size that gives its SD of Estimate). The data are Origin's sample file, so only the printed statistics are
        // used here; the tolerance of a p is what the 5 decimals of its statistic allow.
        const N: usize = 617;
        for (d, p) in [(0.03457, 0.45539), (0.02828, 0.74285)] {
            assert!(
                (origin_kolmogorov_smirnov_p(N, d) - p).abs() < 3e-4,
                "K-S {d}: {} against {p}",
                origin_kolmogorov_smirnov_p(N, d)
            );
        }
        let near = |what: &str, got: GofP, want: f64, tol: f64| {
            assert!(matches!(got, GofP::Value(p) if (p - want).abs() < tol), "{what}: {got:?}, Origin printed {want}");
        };
        near("lognormal K-S modified", ks_modified_p(Family::Lognormal, N, 0.03295), 0.0998, 1e-4);
        assert_eq!(ks_modified_p(Family::Weibull, N, 0.06783), GofP::AtMost(0.01));
        assert_eq!(ks_modified_p(Family::Gamma, N, 0.02797), GofP::Above(0.25));
        near("lognormal A-D", ad_p(Family::Lognormal, N, 0.68316, 3.94262), 0.07408, 1e-5);
        assert_eq!(ad_p(Family::Weibull, N, 4.90331, 2.95464), GofP::Below(0.01));
        // the shape is above 8: the third gamma table (the second one gives 0.18606)
        near("gamma A-D", ad_p(Family::Gamma, N, 0.54291, 8.18942), 0.18207, 1e-5);
    }
}

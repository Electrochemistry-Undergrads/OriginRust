//! Fisher's exact test of a 2 x 2 table with Origin's arithmetic (statistics.md 15.2).
//!
//! The one-sided probabilities are the textbook hypergeometric tails. The two-sided value is not the textbook
//! "all tables no more probable than this one": it is decided from differences of rounded cumulative
//! probabilities, so a table exactly as probable as the observed one (the mirror table of equal margins) is
//! counted or left out by the last bits of the sums. Those bits are Origin's: the logarithm of a point
//! probability from deviance terms and Stirling's series, `ln(1 + x)` as `x R_C((1 + x/2)^2, 1 + x)` (Carlson),
//! and a tail as that probability times a sum of term ratios cut at `1e-9`. They are bit for bit equal to
//! Origin's `nag_hypergeom_dist` on the tables measured; `ln` and `exp` are the platform's, so on a platform
//! whose library rounds differently a mirror tie can fall the other way.

/// `ln x! + x - x ln x`, the part of `ln x!` left after the leading terms: Stirling's series above 2.
fn stirling_rest(x: u64) -> f64 {
    match x {
        0 => 0.0,
        1 => 1.0,
        2 => std::f64::consts::LN_2 + 2.0 - 2.0 * std::f64::consts::LN_2,
        _ => {
            let x = x as f64;
            let z = 1.0 / x;
            let z2 = z * z;
            let series = (((((1.0 / 156.0 * z2 - 691.0 / 360_360.0) * z2 + 1.0 / 1188.0) * z2 - 1.0 / 1680.0) * z2
                + 1.0 / 1260.0)
                * z2
                - 1.0 / 360.0)
                * z2
                + 1.0 / 12.0;
            z * series + ((std::f64::consts::PI + std::f64::consts::PI) * x).ln() * 0.5
        }
    }
}

/// Carlson's `R_C(x, y)` for positive arguments: duplication until the deviation is below 0.00123, then the
/// fifth-order series.
fn carlson_rc(mut x: f64, mut y: f64) -> f64 {
    loop {
        let mean = (x + y + y) / 3.0;
        let s = (y + mean) / mean - 2.0;
        if s.abs() < 0.00123 {
            return (s * s * ((((9.0 / 22.0 * s + 0.375) * s + 1.0 / 7.0) * s) + 0.3) + 1.0) / mean.sqrt();
        }
        let lambda = (x.sqrt() + x.sqrt()) * y.sqrt() + y;
        x = (x + lambda) * 0.25;
        y = (y + lambda) * 0.25;
    }
}

/// `ln(1 + x)` for `x >= 0`, rounded as Origin rounds it (not `f64::ln_1p`, which differs in the last bits).
fn ln_one_plus(x: f64) -> f64 {
    if x >= 1.0 {
        (x + 1.0).ln()
    } else {
        let half = 0.5 * x + 1.0;
        x * carlson_rc(half * half, x + 1.0)
    }
}

/// The hypergeometric distribution of the number `k` of marked items among `m` drawn from `n` of which `l`
/// are marked.
#[derive(Debug, Clone, Copy)]
struct Hypergeometric {
    n: u64,
    l: u64,
    m: u64,
}

impl Hypergeometric {
    fn lowest(self) -> u64 {
        (self.l + self.m).saturating_sub(self.n)
    }

    fn highest(self) -> u64 {
        self.l.min(self.m)
    }

    /// `ln P(X = k)` for `k` in the support.
    fn ln_pmf(self, k: u64) -> f64 {
        let Hypergeometric { n, l, m } = self;
        let rest = n + k - l - m;
        // k n - l m: how far `k` is from its mean, times n.
        let d = (i128::from(k) * i128::from(n) - i128::from(l) * i128::from(m)) as f64;
        let (kf, nf, lf, mf) = (k as f64, n as f64, l as f64, m as f64);
        let restf = rest as f64;
        // Each term is `-count * ln(count / expected count)`, written as a `ln(1 + x)` with a small `x`.
        let term = |count: f64, below: f64, above: f64| {
            if d < 0.0 { count * ln_one_plus(-d / below) } else { -count * ln_one_plus(d / above) }
        };
        let cross = |count: f64, below: f64, above: f64| {
            if d < 0.0 { -count * ln_one_plus(-d / below) } else { count * ln_one_plus(d / above) }
        };
        let a = if k == 0 { 0.0 } else { term(kf, kf * nf, lf * mf) };
        let b = if k == l { 0.0 } else { cross(lf - kf, (nf - mf) * lf, (lf - kf) * nf) };
        let c = if k == m { 0.0 } else { cross(mf - kf, (nf - lf) * mf, (mf - kf) * nf) };
        let e = if rest == 0 { 0.0 } else { term(restf, nf * restf, (nf - lf) * (nf - mf)) };
        a + b
            + c
            + e
            + (stirling_rest(l) + stirling_rest(m) + stirling_rest(n - l) + stirling_rest(n - m)
                - stirling_rest(k)
                - stirling_rest(l - k)
                - stirling_rest(m - k)
                - stirling_rest(rest)
                - stirling_rest(n))
    }

    /// `P(X <= k) / P(X = k)`: the terms are counted downwards until one is below `1e-9`, then added from the
    /// smallest.
    fn lower_ratio(self, k: u64) -> f64 {
        let Hypergeometric { n, l, m } = self;
        let mut a = k as f64 + 1.0;
        let mut b = (n + k - l) as f64 - (m as f64 - 1.0);
        let mut c = (l - k) as f64;
        let mut e = (m - k) as f64;
        let (mut term, mut terms) = (1.0_f64, 0u64);
        loop {
            a -= 1.0;
            b -= 1.0;
            c += 1.0;
            e += 1.0;
            term = (term * a * b) / (c * e);
            terms += 1;
            // Also ends where the factor `a` or `b` is 0 (the end of the support).
            if term.is_nan() || term <= 1e-9 {
                break;
            }
        }
        let mut sum = 1.0;
        for _ in 1..terms {
            a += 1.0;
            b += 1.0;
            c -= 1.0;
            e -= 1.0;
            sum = (sum * a * b) / (c * e) + 1.0;
        }
        sum
    }

    /// `P(X > k) / P(X = k)`, summed the same way.
    fn upper_ratio(self, k: u64) -> f64 {
        let Hypergeometric { n, l, m } = self;
        let mut a = (l - k) as f64;
        let mut b = (m - k) as f64;
        let mut c = (k + 1) as f64;
        let mut e = (k + n - l) as f64 - (m as f64 - 1.0);
        let (mut term, mut terms) = (1.0_f64, 0u64);
        loop {
            term = (term * a * b) / (c * e);
            a -= 1.0;
            b -= 1.0;
            c += 1.0;
            e += 1.0;
            terms += 1;
            if term.is_nan() || term <= 1e-9 {
                break;
            }
        }
        let mut sum = 0.0;
        for _ in 0..terms {
            a += 1.0;
            b += 1.0;
            c -= 1.0;
            e -= 1.0;
            sum = ((sum + 1.0) * a * b) / (c * e);
        }
        sum
    }

    /// `(P(X <= k), P(X > k), P(X = k))`. The side away from the mean is summed, the other is its complement.
    fn tails(self, k: u64) -> (f64, f64, f64) {
        let Hypergeometric { n, l, m } = self;
        if l == 0 || m == 0 || l == n || m == n {
            return (1.0, 0.0, 1.0);
        }
        if k < self.lowest() {
            return (0.0, 1.0, 0.0);
        }
        let ln_p = self.ln_pmf(k);
        let p = if ln_p >= f64::MIN_POSITIVE.ln() { ln_p.exp() } else { 0.0 };
        let (nf, lf, mf) = (n as f64, l as f64, m as f64);
        let split = (lf * mf / nf - 0.5) - (((nf - mf) - mf) * ((nf - lf) - lf)) / (6.0 * nf * nf);
        if (k as f64) < split {
            let lower = p * self.lower_ratio(k);
            (lower, 1.0 - lower, p)
        } else {
            let upper = p * self.upper_ratio(k);
            (1.0 - upper, upper, p)
        }
    }
}

/// `(left, right, two-sided)` probabilities of the table `a b / c d`: `P(X <= a)`, `P(X >= a)` with `X` the
/// count of the first cell, and Origin's two-sided value.
pub(crate) fn fisher_exact(a: u64, b: u64, c: u64, d: u64) -> (f64, f64, f64) {
    // The table is turned so that the cell looked at, `k`, is not above its expected count: the smaller of one
    // diagonal (ties go to the first cell named).
    let lower_side = u128::from(d) * u128::from(a) <= u128::from(c) * u128::from(b);
    let (k, x, y) = match lower_side {
        true if d < a => (d, b, c),
        true => (a, c, b),
        false if b < c => (b, d, a),
        false => (c, a, d),
    };
    let h = Hypergeometric { n: a + b + c + d, l: x + k, m: y + k };
    let (at_most, above, point) = h.tails(k);
    let below = if k > 0 { h.tails(k - 1).0 } else { 0.0 };
    let observed = at_most - below;
    let at_least = above + point;
    let (left, right) = if lower_side { (at_most, at_least) } else { (at_least, at_most) };

    // Two-sided: go down from the top of the support to the first count whose probability, as the difference
    // of two cumulative values, is above the observed one; that count's successors are the other tail.
    // Counts too improbable to move a cumulative value are skipped (the probability falls above the mode).
    let top = h.highest();
    let floor = (observed * 0.999).max(1e-22).ln();
    let mode = ((h.l as f64 + 1.0) * (h.m as f64 + 1.0) / (h.n as f64 + 2.0)) as u64;
    let (mut low, mut high) = (mode.clamp(k, top), top);
    while low < high {
        let mid = low + (high - low).div_ceil(2);
        if h.ln_pmf(mid) >= floor {
            low = mid;
        } else {
            high = mid - 1;
        }
    }
    let mut two = 1.0;
    let mut j = top.min(low + 2);
    let mut at_j = h.tails(j).0;
    while j > k {
        j -= 1;
        let next = h.tails(j).0;
        if at_j - next > observed {
            two = (at_most + 1.0) - at_j;
            break;
        }
        at_j = next;
    }
    (left.min(1.0), right.min(1.0), two.min(1.0))
}

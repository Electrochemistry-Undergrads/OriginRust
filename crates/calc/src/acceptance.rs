//! Acceptance sampling by attributes (T369, Origin 2026b's Acceptance Sampling app): a single sampling
//! plan takes a sample of `n` items from a lot and accepts the lot when at most `c` of them are defective.
//! The probability of acceptance at a fraction defective `p` is the binomial `P(X <= c)` with `X ~ B(n, p)`
//! (a "type B" operating characteristic, which treats the lot as large).
//!
//! - [`design`] finds the plan with the smallest sample size whose producer's risk (rejecting a lot at the
//!   acceptable quality level AQL) is at most `alpha` and whose consumer's risk (accepting a lot at the lot
//!   tolerance percent defective LTPD) is at most `beta`.
//! - With a lot size `N` the `_lot` functions give the exact (type A) numbers: the sample is drawn without
//!   replacement, so `X` is hypergeometric for a lot with `D = round(p N)` defective items (T369). The AQL and
//!   the LTPD are then whole numbers of defective items, `round(AQL N)` and `round(LTPD N)`.
//! - With a lot size `N` and rectifying inspection (rejected lots are sorted completely), the average
//!   outgoing quality is `AOQ(p) = p Pa(p) (N - n) / N`, its maximum over `p` is the AOQL, and the average
//!   total inspection is `ATI(p) = n + (1 - Pa(p)) (N - n)`.

use statrs::distribution::{Binomial, DiscreteCDF, Hypergeometric};

/// A single sampling plan: sample size and acceptance number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SamplingPlan {
    pub n: u64,
    pub c: u64,
}

/// Why a plan cannot be found or evaluated.
#[derive(Debug, Clone, PartialEq)]
pub enum AcceptanceError {
    /// An input outside its range, named.
    Bad(String),
    /// No plan with a sample of at most this size meets both risks.
    TooLarge(u64),
}

impl std::fmt::Display for AcceptanceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AcceptanceError::Bad(s) => f.write_str(s),
            AcceptanceError::TooLarge(n) => {
                write!(f, "no plan with a sample of at most {n} items meets both risks; widen AQL to LTPD or the risks")
            }
        }
    }
}

impl std::error::Error for AcceptanceError {}

/// The largest sample size [`design`] tries.
pub const MAX_SAMPLE: u64 = 1_000_000;

/// The largest lot the exact (hypergeometric) numbers are computed for (T369). Beyond it the log-factorials
/// behind the probability lose their digits (at a lot of 1e12 a probability comes out above 1), so it is refused.
pub const MAX_EXACT_LOT: u64 = 100_000_000;

/// The largest sample the exact numbers are computed for: the search and the AOQL cost grow with it.
pub const MAX_EXACT_SAMPLE: u64 = 5_000;

/// The probability of accepting a lot whose fraction defective is `p`: `P(X <= c)`, `X ~ B(n, p)`.
/// NaN for `p` outside 0 to 1.
pub fn accept_probability(plan: SamplingPlan, p: f64) -> f64 {
    if !(0.0..=1.0).contains(&p) {
        return f64::NAN;
    }
    if plan.c >= plan.n {
        return 1.0;
    }
    Binomial::new(p, plan.n).map_or(f64::NAN, |b| b.cdf(plan.c))
}

fn check_fraction(name: &str, v: f64) -> Result<(), AcceptanceError> {
    if v > 0.0 && v < 1.0 {
        Ok(())
    } else {
        Err(AcceptanceError::Bad(format!("{name} must be between 0 and 1 (not included), not {v}")))
    }
}

/// The probability of accepting a lot of `lot` items with `defective` of them defective: the hypergeometric
/// `P(X <= c)` for a sample of `n` drawn without replacement (T369, the exact "type A" curve). NaN when the
/// lot is smaller than the sample, has fewer defective items than it is asked about, or is above [`MAX_EXACT_LOT`].
pub fn accept_probability_lot(plan: SamplingPlan, lot: u64, defective: u64) -> f64 {
    if lot < plan.n || defective > lot || lot > MAX_EXACT_LOT {
        return f64::NAN;
    }
    if plan.c >= plan.n.min(defective) {
        return 1.0;
    }
    Hypergeometric::new(lot, defective, plan.n).map_or(f64::NAN, |h| h.cdf(plan.c))
}

/// The number of defective items in a lot of `lot` items at the fraction `p`, rounded to a whole item.
pub fn defectives(lot: u64, p: f64) -> u64 {
    (p * lot as f64).round() as u64
}

/// The smallest `n > c` with `Pa(n) <= beta`, if one is at most `max_n` (`Pa` falls as `n` grows).
fn smallest_n(c: u64, beta: f64, max_n: u64, pa: impl Fn(u64) -> f64) -> Option<u64> {
    let mut hi = c + 1;
    while pa(hi) > beta {
        if hi >= max_n {
            return None;
        }
        hi = (hi * 2).min(max_n);
    }
    let mut lo = c; // Pa(c) = 1 > beta
    while hi - lo > 1 {
        let mid = lo + (hi - lo) / 2;
        if pa(mid) <= beta { hi = mid } else { lo = mid }
    }
    Some(hi)
}

fn check_design(aql: f64, ltpd: f64, alpha: f64, beta: f64) -> Result<(), AcceptanceError> {
    check_fraction("AQL", aql)?;
    check_fraction("LTPD", ltpd)?;
    check_fraction("the producer's risk", alpha)?;
    check_fraction("the consumer's risk", beta)?;
    if aql >= ltpd {
        return Err(AcceptanceError::Bad(format!("AQL ({aql}) must be below LTPD ({ltpd})")));
    }
    Ok(())
}

/// The shared search of [`design`] and [`design_lot`]: for each acceptance number from 0 up, the smallest
/// sample (at most `max_n`) meeting the consumer's risk is taken; the first that also meets the producer's
/// risk is the plan. `pa(plan, at_ltpd)` is the probability of acceptance at the AQL or the LTPD.
fn search(
    pa: &dyn Fn(SamplingPlan, bool) -> f64,
    alpha: f64,
    beta: f64,
    max_n: u64,
) -> Result<SamplingPlan, AcceptanceError> {
    for c in 0..max_n {
        let Some(n) = smallest_n(c, beta, max_n, |n| pa(SamplingPlan { n, c }, true)) else {
            return Err(AcceptanceError::TooLarge(max_n));
        };
        if pa(SamplingPlan { n, c }, false) >= 1.0 - alpha {
            return Ok(SamplingPlan { n, c });
        }
    }
    Err(AcceptanceError::TooLarge(max_n))
}

/// The single sampling plan with the smallest sample size that accepts a lot at `aql` with probability at
/// least `1 - alpha` and one at `ltpd` with probability at most `beta` (a "type B" plan, the lot is large).
pub fn design(aql: f64, ltpd: f64, alpha: f64, beta: f64) -> Result<SamplingPlan, AcceptanceError> {
    check_design(aql, ltpd, alpha, beta)?;
    let pa = |plan: SamplingPlan, at_ltpd: bool| accept_probability(plan, if at_ltpd { ltpd } else { aql });
    search(&pa, alpha, beta, MAX_SAMPLE)
}

fn check_lot(lot: u64) -> Result<(), AcceptanceError> {
    if lot > MAX_EXACT_LOT {
        return Err(AcceptanceError::Bad(format!(
            "the exact curve is for a lot of at most {MAX_EXACT_LOT} items, not {lot}; drop Exact for a larger lot"
        )));
    }
    Ok(())
}

/// Refuses an exact evaluation the numbers are not accurate or quick for: a lot above [`MAX_EXACT_LOT`] or a
/// sample above [`MAX_EXACT_SAMPLE`] (T369).
pub fn check_exact(plan: SamplingPlan, lot: u64) -> Result<(), AcceptanceError> {
    check_lot(lot)?;
    if plan.n > MAX_EXACT_SAMPLE {
        return Err(AcceptanceError::Bad(format!(
            "the exact curve is for a sample of at most {MAX_EXACT_SAMPLE} items, not {}",
            plan.n
        )));
    }
    Ok(())
}

/// [`design`] for a finite lot of `lot` items (T369, exact): the AQL and the LTPD are `defectives(lot, ..)`
/// defective items, and the sample is at most the lot and [`MAX_EXACT_SAMPLE`]. Fails when both round to the
/// same number of items.
pub fn design_lot(aql: f64, ltpd: f64, alpha: f64, beta: f64, lot: u64) -> Result<SamplingPlan, AcceptanceError> {
    check_design(aql, ltpd, alpha, beta)?;
    check_lot(lot)?;
    let (d_aql, d_ltpd) = (defectives(lot, aql), defectives(lot, ltpd));
    if d_aql == d_ltpd {
        return Err(AcceptanceError::Bad(format!(
            "AQL and LTPD are the same number of defective items in a lot of {lot}"
        )));
    }
    let pa =
        |plan: SamplingPlan, at_ltpd: bool| accept_probability_lot(plan, lot, if at_ltpd { d_ltpd } else { d_aql });
    search(&pa, alpha, beta, lot.min(MAX_EXACT_SAMPLE))
}

/// Checks a plan given by hand.
pub fn check_plan(plan: SamplingPlan) -> Result<(), AcceptanceError> {
    if plan.n == 0 || plan.c >= plan.n {
        return Err(AcceptanceError::Bad(format!(
            "the sample size must be above 0 and above the acceptance number (n {}, c {})",
            plan.n, plan.c
        )));
    }
    Ok(())
}

/// Average outgoing quality with rectifying inspection for a lot of `lot` items with `defective` defective
/// items (T369, exact): `p Pa (N - n) / N` with `p = defective / N`.
pub fn aoq_lot(plan: SamplingPlan, lot: u64, defective: u64) -> f64 {
    if lot < plan.n {
        return f64::NAN;
    }
    let p = defective as f64 / lot as f64;
    p * accept_probability_lot(plan, lot, defective) * (lot - plan.n) as f64 / lot as f64
}

/// Average total inspection per lot with `defective` defective items (T369, exact).
pub fn ati_lot(plan: SamplingPlan, lot: u64, defective: u64) -> f64 {
    if lot < plan.n {
        return f64::NAN;
    }
    plan.n as f64 + (1.0 - accept_probability_lot(plan, lot, defective)) * (lot - plan.n) as f64
}

/// The AOQL of a finite lot (T369, exact) and the fraction defective where it is reached. AOQ changes smoothly
/// with the number of defective items: the largest of 2000 evenly spaced numbers (every number for a lot of up
/// to 2000 items) is found first, and then the largest between its neighbours by a ternary search, which
/// finishes by trying the last few numbers one by one.
pub fn aoql_lot(plan: SamplingPlan, lot: u64) -> (f64, f64) {
    if lot == 0 || lot < plan.n {
        return (f64::NAN, f64::NAN);
    }
    let f = |d: u64| aoq_lot(plan, lot, d);
    let steps = lot.min(2000);
    let grid = |k: u64| (k as u128 * lot as u128 / steps as u128) as u64;
    let (mut best, mut best_k) = (f64::NEG_INFINITY, 0);
    for k in 0..=steps {
        let v = f(grid(k));
        if v > best {
            (best, best_k) = (v, k);
        }
    }
    let (mut lo, mut hi) = (grid(best_k.saturating_sub(1)), grid((best_k + 1).min(steps)));
    while hi - lo > 2 {
        let (m1, m2) = (lo + (hi - lo) / 3, hi - (hi - lo) / 3);
        if f(m1) < f(m2) { lo = m1 } else { hi = m2 }
    }
    let (mut q, mut at) = (f64::NEG_INFINITY, lo);
    for d in lo..=hi {
        let v = f(d);
        if v > q {
            (q, at) = (v, d);
        }
    }
    (q, at as f64 / lot as f64)
}

/// The numbers of defective items at which an exact OC curve of a lot of `lot` items is drawn: from 0 to the
/// first number, at least `at_least` (the LTPD's), where the probability of acceptance is below 0.001 (at
/// most `lot`). At most 101 values, evenly spread and rounded; the whole range when it is short enough.
pub fn curve_defectives(plan: SamplingPlan, lot: u64, at_least: u64) -> Vec<u64> {
    const THRESHOLD: f64 = 0.001;
    let pa = |d: u64| accept_probability_lot(plan, lot, d);
    let mut lo = at_least.min(lot);
    let mut hi = lo;
    let mut step = 1u64;
    while hi < lot && pa(hi) >= THRESHOLD {
        lo = hi;
        hi = (hi + step).min(lot);
        step = step.saturating_mul(2);
    }
    let end = if pa(hi) >= THRESHOLD {
        lot
    } else {
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if pa(mid) < THRESHOLD { hi = mid } else { lo = mid }
        }
        hi
    };
    if end < 100 {
        return (0..=end).collect();
    }
    let mut out: Vec<u64> = (0..=100u64).map(|i| (end as f64 * i as f64 / 100.0).round() as u64).collect();
    out.dedup();
    out
}

/// Average outgoing quality at `p` with rectifying inspection of lots of `lot` items.
pub fn aoq(plan: SamplingPlan, lot: u64, p: f64) -> f64 {
    if lot < plan.n {
        return f64::NAN;
    }
    p * accept_probability(plan, p) * (lot - plan.n) as f64 / lot as f64
}

/// Average total inspection per lot at `p`.
pub fn ati(plan: SamplingPlan, lot: u64, p: f64) -> f64 {
    if lot < plan.n {
        return f64::NAN;
    }
    plan.n as f64 + (1.0 - accept_probability(plan, p)) * (lot - plan.n) as f64
}

/// The AOQL (the largest average outgoing quality) and the fraction defective where it is reached: a scan
/// of 2000 points narrowed by golden-section search to 1e-12.
pub fn aoql(plan: SamplingPlan, lot: u64) -> (f64, f64) {
    let f = |p: f64| aoq(plan, lot, p);
    let steps = 2000;
    let (mut best, mut at) = (f64::NEG_INFINITY, 0.0);
    for i in 0..=steps {
        let p = i as f64 / steps as f64;
        let v = f(p);
        if v > best {
            (best, at) = (v, p);
        }
    }
    let h = 1.0 / steps as f64;
    let (mut a, mut b) = ((at - h).max(0.0), (at + h).min(1.0));
    let g = (5f64.sqrt() - 1.0) / 2.0;
    while b - a > 1e-12 {
        let (x1, x2) = (b - g * (b - a), a + g * (b - a));
        if f(x1) < f(x2) { a = x1 } else { b = x2 }
    }
    let p = (a + b) / 2.0;
    (f(p), p)
}

/// The fractions defective an OC curve is drawn at: `points` evenly spaced values from 0 to the first
/// fraction where the probability of acceptance has fallen below 0.001 (at most 1), but at least to
/// `at_least` (for example the LTPD).
pub fn curve_fractions(plan: SamplingPlan, at_least: f64, points: usize) -> Vec<f64> {
    let mut end = at_least.clamp(0.0, 1.0);
    let step = 0.001;
    let mut p = end;
    while p < 1.0 && accept_probability(plan, p) >= 0.001 {
        p += step;
    }
    end = end.max(p.min(1.0));
    if end <= 0.0 {
        end = 1.0;
    }
    let k = points.max(2) - 1;
    (0..=k).map(|i| end * i as f64 / k as f64).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_with_c_at_least_n_accepts_everything_and_bad_inputs_are_refused() {
        assert_eq!(accept_probability(SamplingPlan { n: 3, c: 3 }, 0.5), 1.0);
        assert_eq!(accept_probability(SamplingPlan { n: 10, c: 0 }, 0.0), 1.0);
        assert!(accept_probability(SamplingPlan { n: 10, c: 0 }, 1.5).is_nan());
        assert!(design(0.05, 0.01, 0.05, 0.1).is_err());
        assert!(design(0.0, 0.05, 0.05, 0.1).is_err());
        assert!(check_plan(SamplingPlan { n: 5, c: 5 }).is_err());
        assert!(aoq(SamplingPlan { n: 50, c: 1 }, 20, 0.1).is_nan());
    }

    #[test]
    fn the_designed_plan_meets_both_risks_and_one_less_item_does_not() {
        let plan = design(0.01, 0.05, 0.05, 0.10).unwrap();
        assert!(accept_probability(plan, 0.01) >= 0.95);
        assert!(accept_probability(plan, 0.05) <= 0.10);
        let smaller = SamplingPlan { n: plan.n - 1, c: plan.c };
        assert!(accept_probability(smaller, 0.05) > 0.10);
    }

    #[test]
    fn aoq_is_largest_at_the_aoql() {
        let plan = SamplingPlan { n: 50, c: 1 };
        let (q, p) = aoql(plan, 1000);
        for i in 1..100 {
            assert!(aoq(plan, 1000, i as f64 / 100.0) <= q + 1e-15);
        }
        assert!(p > 0.0 && p < 0.2);
        assert_eq!(ati(plan, 1000, 0.0), 50.0);
        assert!((ati(plan, 1000, 1.0) - 1000.0).abs() < 1e-9);
    }

    #[test]
    fn the_exact_curve_matches_hand_counts_and_the_exact_fractions() {
        // 10 items, 4 defective, sample 3, accept at most 1 defective: (C(4,0) C(6,3) + C(4,1) C(6,2)) / C(10,3).
        let hand = (20.0 + 60.0) / 120.0;
        assert!((accept_probability_lot(SamplingPlan { n: 3, c: 1 }, 10, 4) - hand).abs() < 1e-12);
        // Exact values, from the fractions sum C(D,i) C(N-D,n-i) / C(N,n) (checked with exact rationals).
        let cases = [
            (50, 5, 10, 1, 0.7418999792331363),
            (100, 10, 20, 1, 0.3630494342076572),
            (200, 2, 50, 0, 0.5615577889447236),
            (500, 25, 125, 3, 0.09051223122009004),
            (1000, 50, 50, 1, 0.27169117580505153),
        ];
        for (lot, d, n, c, want) in cases {
            let got = accept_probability_lot(SamplingPlan { n, c }, lot, d);
            assert!((got - want).abs() <= 1e-9 * want, "N {lot} D {d} n {n} c {c}: {got} vs {want}");
        }
    }

    #[test]
    fn the_exact_curve_is_stable_for_a_million_items_and_close_to_the_binomial() {
        let plan = SamplingPlan { n: 132, c: 3 };
        let exact = accept_probability_lot(plan, 1_000_000, 50_000);
        assert!(exact.is_finite() && (0.0..=1.0).contains(&exact));
        assert!((exact - accept_probability(plan, 0.05)).abs() < 1e-3, "{exact}");
        assert!((accept_probability_lot(plan, 1_000_000, 10_000) - accept_probability(plan, 0.01)).abs() < 1e-3);
    }

    #[test]
    fn a_sample_as_large_as_the_lot_accepts_exactly_up_to_c() {
        let plan = SamplingPlan { n: 100, c: 3 };
        for d in 0..=100 {
            let want = if d <= 3 { 1.0 } else { 0.0 };
            assert_eq!(accept_probability_lot(plan, 100, d), want, "D {d}");
        }
        assert!(
            accept_probability_lot(SamplingPlan { n: 101, c: 3 }, 100, 1).is_nan(),
            "the sample is larger than the lot"
        );
    }

    #[test]
    fn the_lot_design_meets_both_risks_and_is_no_larger_than_the_large_lot_plan() {
        let lot = 500;
        let plan = design_lot(0.01, 0.05, 0.05, 0.10, lot).unwrap();
        assert!(plan.n <= design(0.01, 0.05, 0.05, 0.10).unwrap().n, "{plan:?}");
        assert!(accept_probability_lot(plan, lot, defectives(lot, 0.01)) >= 0.95);
        assert!(accept_probability_lot(plan, lot, defectives(lot, 0.05)) <= 0.10);
        let smaller = SamplingPlan { n: plan.n - 1, c: plan.c };
        assert!(accept_probability_lot(smaller, lot, defectives(lot, 0.05)) > 0.10);
        // AQL and LTPD that round to the same number of items cannot be told apart.
        assert!(design_lot(0.001, 0.002, 0.05, 0.10, 100).is_err());
    }

    #[test]
    fn the_exact_aoql_is_the_largest_aoq_over_every_number_of_defectives() {
        let plan = SamplingPlan { n: 50, c: 1 };
        let (q, at) = aoql_lot(plan, 200);
        let brute = (0..=200).map(|d| aoq_lot(plan, 200, d)).fold(f64::NEG_INFINITY, f64::max);
        assert!((q - brute).abs() < 1e-15, "{q} vs {brute}");
        assert!(at > 0.0 && at < 0.2, "{at}");
        // Inspection: with no defective item every lot is accepted, with all defective none is.
        assert_eq!(ati_lot(plan, 200, 0), 50.0);
        assert!((ati_lot(plan, 200, 200) - 200.0).abs() < 1e-9);
    }

    #[test]
    fn the_exact_aoq_and_ati_are_their_formulas_at_the_hypergeometric_probability() {
        // n 50, c 1, N 1000, D 50: P(accept) 0.27169117580505153 (the fractions above, checked with rationals).
        let plan = SamplingPlan { n: 50, c: 1 };
        let pa = 0.27169117580505153;
        assert!((aoq_lot(plan, 1000, 50) - 0.05 * pa * 0.95).abs() < 1e-12);
        assert!((ati_lot(plan, 1000, 50) - (50.0 + (1.0 - pa) * 950.0)).abs() < 1e-9);
    }

    #[test]
    fn the_exact_aoql_is_the_brute_force_maximum_for_a_lot_of_five_thousand() {
        // Past 2000 items the search is a grid refined near its best point; here it must find the true maximum.
        let plan = SamplingPlan { n: 50, c: 1 };
        let brute = (0..=5000).map(|d| aoq_lot(plan, 5000, d)).fold(f64::NEG_INFINITY, f64::max);
        let (q, _) = aoql_lot(plan, 5000);
        assert!((q - brute).abs() <= 1e-15 * brute.max(1.0), "{q} vs {brute}");
    }

    #[test]
    fn the_exact_curve_is_refused_above_its_lot_and_sample_bounds_and_accurate_at_the_lot_bound() {
        let plan = SamplingPlan { n: 132, c: 3 };
        // At the bound the log-factorials still keep their digits: the hypergeometric is the binomial to 1e-4.
        let at_bound = accept_probability_lot(plan, MAX_EXACT_LOT, 1_000_000);
        assert!((at_bound - accept_probability(plan, 0.01)).abs() < 1e-4, "{at_bound}");
        // A lot of 1e12 gave probabilities above 1 before the bound: it is not computed at all now.
        assert!(accept_probability_lot(plan, 1_000_000_000_000, 1).is_nan());
        assert!(check_exact(plan, MAX_EXACT_LOT).is_ok());
        assert!(check_exact(plan, MAX_EXACT_LOT + 1).is_err());
        assert!(check_exact(SamplingPlan { n: MAX_EXACT_SAMPLE + 1, c: 0 }, 1000).is_err());
        assert!(design_lot(0.01, 0.05, 0.05, 0.10, MAX_EXACT_LOT + 1).is_err());
    }

    #[test]
    fn the_exact_curve_points_are_whole_numbers_of_items_up_to_the_threshold() {
        let plan = SamplingPlan { n: 50, c: 1 };
        let d = curve_defectives(plan, 1000, 50);
        assert_eq!(d[0], 0);
        assert!(d.len() <= 101 && d.windows(2).all(|w| w[0] < w[1]));
        let end = *d.last().unwrap();
        assert!((50..=1000).contains(&end));
        assert!(accept_probability_lot(plan, 1000, end) < 0.001 + 1e-12);
        assert_eq!(curve_defectives(SamplingPlan { n: 3, c: 2 }, 5, 1), [0, 1, 2, 3, 4, 5]);
    }
}

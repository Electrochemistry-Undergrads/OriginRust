//! Descriptive statistics with weights and variance divisors against mpmath, made by `tools/colstats-ref.py` (T763; none
//! of these numbers come from Origin), and the edge cases of the quantities.

use argos_calc::{
    VarianceDivisor, mean_confidence_limits, more_stats, quantile_origin, quantiles_with, stats, stats_with,
};

struct Case {
    name: &'static str,
    data: &'static [f64],
    weights: Option<&'static [f64]>,
    divisor: VarianceDivisor,
    want: [f64; 22],
}

include!("../fixtures/colstats_reference.rs");

#[test]
fn quantities_with_weights_and_divisors_match_mpmath() {
    for c in CASES {
        let s = stats_with(c.data, c.weights, c.divisor);
        let m = more_stats(c.data, c.weights, c.divisor);
        let got = [
            s.mean,
            s.sum,
            s.variance,
            s.sd,
            s.sem,
            s.skewness,
            s.kurtosis,
            s.q1,
            s.median,
            s.q3,
            m.uncorrected_ss,
            m.corrected_ss,
            m.mean_abs_dev,
            m.geometric_mean,
            m.geometric_sd,
            m.mode,
            m.sum_weights,
            m.harmonic_mean,
            m.index_min,
            m.index_max,
            m.median_abs_dev,
            m.robust_cv,
        ];
        for (i, (g, w)) in got.into_iter().zip(c.want).enumerate() {
            // The squares of 1e200 are beyond an f64: only the quantities of the logarithms and reciprocals count.
            if c.name == "far_products" && !matches!(i, 0 | 1 | 13..=21) {
                continue;
            }
            let what = format!("{} {:?} {:?} field {i}: {g} vs {w}", c.name, c.divisor, c.weights.is_some());
            if w.is_nan() {
                assert!(g.is_nan(), "{what}");
            } else {
                assert!(g == w || (g - w).abs() <= 1e-12 * w.abs().max(1e-300), "{what}");
            }
        }
    }
}

#[test]
fn missing_weights_leave_the_row_out_and_zero_weights_count_in_n() {
    let data = [5.0, f64::NAN, 1.0, 9.0, 3.0];
    let weights = [1.0, 1.0, 0.0, f64::NAN, 1.0];
    let s = stats_with(&data, Some(&weights), VarianceDivisor::Df);
    assert_eq!((s.n, s.missing, s.mean, s.median, s.min, s.max), (3, 2, 4.0, 4.0, 1.0, 5.0));
    let m = more_stats(&data, Some(&weights), VarianceDivisor::Df);
    assert_eq!((m.sum_weights, m.index_min, m.index_max, m.harmonic_mean), (2.0, 3.0, 1.0, 0.0));
    // Origin takes the limits of the mean from the standard error, SD / sqrt(sum of weights).
    let (lower, upper) = mean_confidence_limits(&s, 0.95);
    assert!(((upper - lower) / 2.0 - 4.302652729749464 * s.sem).abs() < 1e-12, "{lower} {upper}");
    // No weight at all: no moments; the percentiles are the unweighted ones, as for any equal weights (`allw0`).
    let none = stats_with(&[1.0, 2.0], Some(&[0.0, 0.0]), VarianceDivisor::N);
    assert!(none.mean.is_nan() && none.sd.is_nan() && none.median == 1.5);
    assert!(more_stats(&[1.0, 1.0], Some(&[0.0, 0.0]), VarianceDivisor::Df).corrected_ss == 0.0);
}

#[test]
fn weights_of_one_give_the_unweighted_statistics() {
    let data: Vec<f64> = (0..57).map(|i| ((i * 37 % 101) as f64).sqrt()).collect();
    for n in 1..=data.len() {
        let (d, ones) = (&data[..n], vec![1.0; n]);
        let ps: Vec<f64> = (0..=100).map(|p| p as f64 / 100.0).collect();
        assert_eq!(quantiles_with(d, None, &ps), quantiles_with(d, Some(&ones), &ps), "{n}");
        for divisor in [VarianceDivisor::Df, VarianceDivisor::Wdf, VarianceDivisor::Wvr] {
            let (a, b) = (stats(d), stats_with(d, Some(&ones), divisor));
            assert!(a.sd.is_nan() && b.sd.is_nan() || (a.sd - b.sd).abs() < 1e-13, "{n} {divisor:?}");
        }
    }
}

#[test]
fn nothing_and_one_number() {
    let m = more_stats(&[f64::NAN], None, VarianceDivisor::Df);
    assert_eq!((m.sum_weights, m.uncorrected_ss, m.corrected_ss), (0.0, 0.0, 0.0));
    for v in [m.mean_abs_dev, m.geometric_mean, m.geometric_sd, m.mode, m.harmonic_mean, m.index_min, m.robust_cv] {
        assert!(v.is_nan());
    }
    let m = more_stats(&[4.0], None, VarianceDivisor::Df);
    assert_eq!((m.geometric_mean, m.harmonic_mean, m.median_abs_dev), (4.0, 4.0, 0.0));
    assert!(m.mode.is_nan());
    assert!(m.geometric_sd.is_nan());
    assert_eq!(stats_with(&[4.0], None, VarianceDivisor::N).sd, 0.0);
    assert!(stats_with(&[4.0], None, VarianceDivisor::Df).sd.is_nan());
}

#[test]
fn a_percentile_at_a_whole_position_averages_two_values_whatever_the_rounding_of_p() {
    // 100 * 0.07 is 7.000000000000001 in binary: P7 of 1 to 100 was 8.
    let v: Vec<f64> = (1..=100).map(f64::from).collect();
    for p in 1..100 {
        assert_eq!(quantile_origin(&v, p as f64 / 100.0), p as f64 + 0.5, "P{p}");
    }
}

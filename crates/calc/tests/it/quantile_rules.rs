//! The interpolation rules of the quantiles (Origin's "Interpolation of Quantiles", T839). Expected numbers: the brief of
//! T839, checked with exact fractions and, for sets A and B, with numpy.percentile (averaged_inverted_cdf,
//! closest_observation, inverted_cdf, weibull, interpolated_inverted_cdf) for the five rules that are not Tukey's hinges. The Tukey Q3 with
//! odd m uses x(n - k + 1), see `tukey_hinges`.

use argos_calc::{
    QuantileMethod, VarianceDivisor, percentiles_with_method, quantile_by, stats_with_method, tukey_hinges,
};

fn sorted(v: &[f64]) -> Vec<f64> {
    let mut s = v.to_vec();
    s.sort_by(f64::total_cmp);
    s
}

const A: [f64; 10] = [7.0, 1.0, 12.0, 4.0, 9.0, 15.0, 2.0, 20.0, 5.0, 10.0];
const B: [f64; 7] = [3.0, 8.0, 1.0, 9.0, 4.0, 6.0, 2.0];
const C: [f64; 6] = [11.0, 3.0, 5.0, 2.0, 8.0, 13.0];

/// The values at the percents 25, 50, 75, 10, 90 of a set.
fn five(v: &[f64], m: QuantileMethod) -> [f64; 5] {
    let s = sorted(v);
    [25.0, 50.0, 75.0, 10.0, 90.0].map(|p| quantile_by(&s, p, m))
}

fn close(a: &[f64], b: &[f64]) {
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(b) {
        assert!((x - y).abs() < 1e-12, "{a:?} != {b:?}");
    }
}

#[test]
fn averaging_matches_origin_percentiles() {
    close(&five(&A, QuantileMethod::Averaging), &[4.0, 8.0, 12.0, 1.5, 17.5]);
    close(&five(&B, QuantileMethod::Averaging), &[2.0, 4.0, 8.0, 1.0, 9.0]);
}

#[test]
fn nearest_neighbor_rule() {
    close(&five(&A, QuantileMethod::NearestNeighbor), &[2.0, 7.0, 12.0, 1.0, 15.0]);
    close(&five(&B, QuantileMethod::NearestNeighbor), &[2.0, 4.0, 6.0, 1.0, 8.0]);
}

#[test]
fn empirical_rule() {
    close(&five(&A, QuantileMethod::Empirical), &[4.0, 7.0, 12.0, 1.0, 15.0]);
    close(&five(&B, QuantileMethod::Empirical), &[2.0, 4.0, 8.0, 1.0, 9.0]);
}

#[test]
fn weighted_right_rule() {
    close(&five(&A, QuantileMethod::WeightedRight), &[3.5, 8.0, 12.75, 1.1, 19.5]);
    close(&five(&B, QuantileMethod::WeightedRight), &[2.0, 4.0, 8.0, 1.0, 9.0]);
    let c = sorted(&C);
    assert_eq!(quantile_by(&c, 25.0, QuantileMethod::WeightedRight), 2.75);
    assert_eq!(quantile_by(&c, 75.0, QuantileMethod::WeightedRight), 11.5);
}

#[test]
fn weighted_left_rule() {
    close(&five(&A, QuantileMethod::WeightedLeft), &[3.0, 7.0, 11.0, 1.0, 15.0]);
    close(&five(&B, QuantileMethod::WeightedLeft), &[1.75, 3.5, 6.5, 1.0, 8.3]);
}

#[test]
fn tukey_hinges_match_the_brief() {
    assert_eq!(tukey_hinges(&sorted(&A)), [4.0, 8.0, 12.0]);
    assert_eq!(tukey_hinges(&sorted(&B)), [2.5, 4.0, 7.0]);
    assert_eq!(tukey_hinges(&sorted(&C)), [3.0, 6.5, 11.0]);
    // The Q1 of B is 2.5 (IQR 4.5).
    let s = stats_with_method(&B, None, VarianceDivisor::Df, QuantileMethod::Tukey);
    assert_eq!((s.q1, s.median, s.q3), (2.5, 4.0, 7.0));
    assert!((s.iqr - 4.5).abs() < 1e-12);
}

#[test]
fn tukey_percent_other_than_quartiles_uses_averaging() {
    close(&five(&A, QuantileMethod::Tukey)[3..], &[1.5, 17.5]);
}

#[test]
fn quartiles_of_stats_follow_the_method() {
    let s = stats_with_method(&A, None, VarianceDivisor::Df, QuantileMethod::WeightedRight);
    assert_eq!((s.q1, s.median, s.q3), (3.5, 8.0, 12.75));
    let default = stats_with_method(&A, None, VarianceDivisor::Df, QuantileMethod::Averaging);
    assert_eq!((default.q1, default.median, default.q3), (4.0, 8.0, 12.0));
}

#[test]
fn percentiles_with_method_matches_quantile_by() {
    let got = percentiles_with_method(&A, None, &[25.0, 90.0], QuantileMethod::NearestNeighbor);
    close(&got, &[2.0, 15.0]);
}

#[test]
fn ties_and_one_value() {
    // Ties: all values equal, every rule gives that value.
    let flat = [4.0, 4.0, 4.0, 4.0];
    for m in [
        QuantileMethod::Averaging,
        QuantileMethod::NearestNeighbor,
        QuantileMethod::Empirical,
        QuantileMethod::WeightedRight,
        QuantileMethod::WeightedLeft,
        QuantileMethod::Tukey,
    ] {
        assert!(five(&flat, m).iter().all(|q| *q == 4.0), "{m:?}");
    }
    // One value: every rule gives it.
    let one = [7.0];
    for m in [
        QuantileMethod::Averaging,
        QuantileMethod::NearestNeighbor,
        QuantileMethod::WeightedRight,
        QuantileMethod::Tukey,
    ] {
        assert!(five(&one, m).iter().all(|q| *q == 7.0), "{m:?}");
    }
    // Empty: NaN.
    assert!(quantile_by(&[], 50.0, QuantileMethod::Empirical).is_nan());
    assert!(tukey_hinges(&[]).iter().all(|q| q.is_nan()));
}

#[test]
fn position_that_is_whole_in_rounding_counts_as_whole() {
    // 250 * 64.4 / 100 is 161.00000000000003 in floating point: a whole position, so the empirical rule gives x(161),
    // not x(162). The brief's tolerance is 4 * EPSILON * (n + 1).
    let v: Vec<f64> = (1..=250).map(f64::from).collect();
    assert_eq!(quantile_by(&v, 64.4, QuantileMethod::Empirical), 161.0);
    // 7 percent of 100 points is exactly 7, so the averaging rule takes (x7 + x8) / 2 and the empirical rule x7.
    let w: Vec<f64> = (1..=100).map(f64::from).collect();
    assert_eq!(quantile_by(&w, 7.0, QuantileMethod::Empirical), 7.0);
    assert_eq!(quantile_by(&w, 7.0, QuantileMethod::Averaging), 7.5);
    // 125 * 64.4 / 100 is 80.50000000000001: a half position, so the nearest neighbor rule takes x(80) (even j).
    let u: Vec<f64> = (1..=125).map(f64::from).collect();
    assert_eq!(quantile_by(&u, 64.4, QuantileMethod::NearestNeighbor), 80.0);
}

#[test]
fn nearest_neighbor_half_positions_with_rounding() {
    // Half positions from n p = j + 1/2: x(j) for even j, x(j + 1) for odd j, also when the product is off by rounding.
    let ids = |n: usize| (1..=n).map(|i| i as f64).collect::<Vec<f64>>();
    let cases = [
        (250, 32.2, 80.0),
        (250, 64.6, 162.0),
        (500, 16.1, 80.0),
        (500, 32.3, 162.0),
        (500, 64.9, 324.0),
        (500, 65.1, 326.0),
    ];
    for (n, percent, want) in cases {
        let v = ids(n);
        assert_eq!(quantile_by(&v, percent, QuantileMethod::NearestNeighbor), want, "n {n}, {percent} %");
    }
}

#[test]
fn names_and_words() {
    assert_eq!(QuantileMethod::default(), QuantileMethod::Averaging);
    assert_eq!(QuantileMethod::parse("Right"), Some(QuantileMethod::WeightedRight));
    assert_eq!(QuantileMethod::parse("nearest"), Some(QuantileMethod::NearestNeighbor));
    assert_eq!(QuantileMethod::parse("median"), None);
    for m in [
        QuantileMethod::Averaging,
        QuantileMethod::NearestNeighbor,
        QuantileMethod::Empirical,
        QuantileMethod::WeightedRight,
        QuantileMethod::WeightedLeft,
        QuantileMethod::Tukey,
    ] {
        assert_eq!(QuantileMethod::parse(m.word()), Some(m));
    }
    assert_eq!(QuantileMethod::Tukey.name(), "Tukey Hinges");
}

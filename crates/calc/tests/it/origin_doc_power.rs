//! Power and sample size against the numbers printed in OriginLab's published tutorial "Power and Sample Size"
//! (https://docs.originlab.com/tutorials/power-samplesize/, the pictures of the result sheets; T770), at the digits
//! printed there, and against scipy (`tools/power-estimation-ref.py`).

#[path = "../fixtures/power_estimation_reference.rs"]
mod fixtures;

use argos_calc::estimation_size::{EstimatedParameter, EstimationError, EstimationPlan, IntervalSide};
use argos_calc::hypothesis::Tail;
use argos_calc::{PowerError, RateOptions, RateTest, rate_power_with, rate_powers_with, rate_sample_sizes_with};

/// The sizes for `powers`, each with its actual power, as the published result sheets list them.
#[track_caller]
fn sizes(test: RateTest, a: f64, b: f64, tail: Option<Tail>, powers: &[f64], printed: &[(f64, f64)], print_step: f64) {
    let o = RateOptions { tail, ..Default::default() };
    let two = tail.is_none();
    let found = rate_sample_sizes_with(test, powers, a, b, 0.05, two, o).unwrap();
    for (n, (size, power)) in found.sizes.iter().zip(printed) {
        assert_eq!(n, size, "{test:?}: {:?}", found.sizes);
        let p = rate_power_with(test, *n, a, b, 0.05, two, o).unwrap();
        assert!((p - power).abs() <= print_step / 2.0, "{test:?} {n}: {p} vs {power}");
    }
}

#[test]
fn the_sample_sizes_and_actual_powers_of_the_published_tutorial() {
    let greater = Some(Tail::Upper);
    sizes(RateTest::OneVariance, 0.02, 0.04, None, &[0.8, 0.9], &[(38.0, 0.80667), (48.0, 0.90211)], 1e-5);
    sizes(RateTest::OneProportion, 0.05, 0.02, greater, &[0.8, 0.9], &[(191.0, 0.80116), (289.0, 0.90033)], 1e-5);
    sizes(RateTest::TwoProportions, 0.3, 0.15, greater, &[0.8], &[(95.0, 0.80082)], 1e-5);
    let rates = [(5.0, 0.85799), (6.0, 0.90281), (8.0, 0.9554)];
    sizes(RateTest::OnePoissonRate, 8.0, 5.0, greater, &[0.8, 0.9, 0.95], &rates, 1e-5);
    sizes(RateTest::TwoPoissonRates, 12.0, 8.0, greater, &[0.8], &[(8.0, 0.81191)], 1e-5);
}

#[test]
fn the_powers_of_the_published_two_variance_tutorial() {
    for (levene, printed) in [(true, [0.12877, 0.15164]), (false, [0.14226, 0.16783])] {
        let o = RateOptions { levene, ..Default::default() };
        let p = rate_powers_with(RateTest::TwoVariances, &[40.0, 50.0], 0.75, 1.0, 0.05, true, o).unwrap();
        for (p, want) in p.iter().zip(printed) {
            assert!((p - want).abs() <= 5e-6, "levene {levene}: {p} vs {want}");
        }
    }
}

#[test]
fn the_size_of_the_published_estimation_tutorial() {
    // Standard deviation 200 (estimated), margin of error 25, 95 % two-sided: 249.
    let plan = EstimationPlan {
        parameter: EstimatedParameter::Mean { sd_known: false },
        value: 200.0,
        level: 0.95,
        side: IntervalSide::TwoSided,
        exposure: 1.0,
    };
    assert_eq!(plan.sample_size(25.0), Ok(249.0));
}

#[test]
fn powers_and_sizes_match_scipy() {
    for &(kind, a, b, alpha, tail, ratio, exposure, powers, sizes) in fixtures::POWERS {
        let test = match kind {
            "Pooled" => RateTest::TwoProportions,
            "Levene" | "F" => RateTest::TwoVariances,
            "OneRate" => RateTest::OnePoissonRate,
            _ => RateTest::TwoPoissonRates,
        };
        let tail = match tail {
            "Two" => Tail::Two,
            "Upper" => Tail::Upper,
            _ => Tail::Lower,
        };
        let o = RateOptions { ratio, exposure, levene: kind == "Levene", tail: Some(tail), ..Default::default() };
        let what = format!("{kind} {a} {b} alpha {alpha} {tail:?} ratio {ratio} exposure {exposure:?}");
        for &(n, want) in powers {
            let got = rate_power_with(test, n, a, b, alpha, tail == Tail::Two, o).unwrap();
            assert!((got - want).abs() < 1e-10, "{what} n {n}: {got} vs {want}");
        }
        for &(target, want) in sizes {
            let found = rate_sample_sizes_with(test, &[target], a, b, alpha, tail == Tail::Two, o).unwrap();
            assert_eq!(found.sizes, [want], "{what} power {target}");
        }
    }
}

/// Compares the plans of a fixture; `slack` is the allowed error of a margin from the margin and the planning value.
fn check_estimates(cases: &[fixtures::EstimationCase], slack: impl Fn(f64, f64) -> f64) {
    for &(what, value, level, side, exposure, margins, sizes) in cases {
        let parameter = match what {
            "Mean" => EstimatedParameter::Mean { sd_known: false },
            "MeanKnown" => EstimatedParameter::Mean { sd_known: true },
            "StandardDeviation" => EstimatedParameter::StandardDeviation,
            "Variance" => EstimatedParameter::Variance,
            "Proportion" => EstimatedParameter::Proportion,
            "PoissonRate" => EstimatedParameter::PoissonRate,
            _ => EstimatedParameter::PoissonMean,
        };
        let side = match side {
            "TwoSided" => IntervalSide::TwoSided,
            "LowerBound" => IntervalSide::LowerBound,
            _ => IntervalSide::UpperBound,
        };
        let plan = EstimationPlan { parameter, value, level, side, exposure };
        for &(n, lower, upper) in margins {
            let (lo, hi) = plan.margins(n).unwrap();
            for (got, want, there) in
                [(lo, lower, side != IntervalSide::UpperBound), (hi, upper, side != IntervalSide::LowerBound)]
            {
                if there {
                    assert!((got - want).abs() <= slack(want, value), "{plan:?} n {n}: {got} vs {want}");
                } else {
                    assert!(got.is_nan(), "{plan:?}");
                }
            }
        }
        for &(margin, want) in sizes {
            assert_eq!(plan.sample_size(margin), Ok(want), "{plan:?} margin {margin}");
        }
    }
}

#[test]
fn margins_and_estimation_sizes_match_scipy() {
    check_estimates(fixtures::ESTIMATES, |margin, value| 1e-9 * margin.abs().max(value));
}

/// Expected counts up to 1e15 and samples of 1e7, where the library's chi-square and beta distributions fail.
#[test]
fn margins_of_large_counts_and_samples_keep_their_digits() {
    // The second part is the rounding of scipy's limit, of which the reference subtracts the value.
    check_estimates(fixtures::LARGE_ESTIMATES, |margin, value| 1e-8 * margin.abs() + 4e-16 * value);
    let rate = EstimationPlan {
        parameter: EstimatedParameter::PoissonRate,
        value: 1.0,
        level: 0.95,
        side: IntervalSide::TwoSided,
        exposure: 1e200,
    };
    let m = rate.margin(1e4).unwrap();
    assert!((m / 1.959963984540054e-102 - 1.0).abs() < 1e-12, "{m}");
    for (value, exposure) in [(1e200, 1e200), (1e-200, 1e-200), (1e-315, 1.0), (1e-300, 1e305)] {
        let r = EstimationPlan { value, exposure, ..rate }.margin(1e4);
        assert_eq!(r, Err(EstimationError::BadCount), "{value} {exposure}");
    }
    // Hardly any count expected: the lower limit is 0.
    let (lower, upper) = EstimationPlan { exposure: 1e-9, ..rate }.margins(1.0).unwrap();
    assert!(lower == 1.0 && (upper / 3.688879454113936e9 - 1.0).abs() < 1e-8, "{lower} {upper}");
}

#[test]
fn f_test_powers_of_large_samples_match_scipy() {
    for &(r, ratio, powers) in fixtures::LARGE_F {
        let o = RateOptions { levene: false, ratio, ..Default::default() };
        for &(n, want) in powers {
            let p = rate_power_with(RateTest::TwoVariances, n, r, 1.0, 0.05, true, o).unwrap();
            assert!((p - want).abs() < 1e-9, "{r} {ratio} {n}: {p} vs {want}");
        }
    }
}

#[test]
fn a_side_named_by_hand_is_kept_and_a_test_for_the_other_side_has_no_size() {
    let o = RateOptions { tail: Some(Tail::Lower), ..Default::default() };
    let p = rate_power_with(RateTest::OnePoissonRate, 5.0, 8.0, 5.0, 0.05, false, o).unwrap();
    assert!(p < 0.05, "looking for a smaller rate where it is larger: {p}");
    for test in [RateTest::OnePoissonRate, RateTest::TwoPoissonRates, RateTest::TwoVariances] {
        let r = rate_sample_sizes_with(test, &[0.8], 8.0, 5.0, 0.05, false, o);
        assert_eq!(r, Err(PowerError::WrongSide), "{test:?}");
    }
    // Without a side the test looks in the direction of the effect, whichever it is.
    let free = RateOptions::default();
    let up = rate_power_with(RateTest::TwoPoissonRates, 9.0, 8.0, 5.0, 0.05, false, free).unwrap();
    let down = rate_power_with(RateTest::TwoPoissonRates, 9.0, 5.0, 8.0, 0.05, false, free).unwrap();
    assert!((up - down).abs() < 1e-14);
}

#[test]
fn one_observation_of_a_rate_is_a_sample_and_bad_input_is_refused() {
    let o = RateOptions { exposure: (1000.0, 1.0), ..Default::default() };
    let found = rate_sample_sizes_with(RateTest::OnePoissonRate, &[0.8], 6.0, 5.0, 0.05, true, o).unwrap();
    assert_eq!((found.sizes[0], found.below_lowest[0]), (1.0, false));
    for exposure in [(0.0, 1.0), (-1.0, 1.0), (f64::NAN, 1.0), (f64::INFINITY, 1.0)] {
        let o = RateOptions { exposure, ..Default::default() };
        for test in [RateTest::OnePoissonRate, RateTest::TwoPoissonRates] {
            assert_eq!(rate_powers_with(test, &[5.0], 6.0, 5.0, 0.05, true, o), Err(PowerError::BadInput));
            assert_eq!(rate_sample_sizes_with(test, &[0.8], 6.0, 5.0, 0.05, true, o), Err(PowerError::BadInput));
        }
    }
    // Longer observations count like more of them, and units of time do not matter.
    let long = RateOptions { exposure: (4.0, 4.0), ..Default::default() };
    let p = rate_power_with(RateTest::TwoPoissonRates, 5.0, 3.0, 2.0, 0.05, true, long).unwrap();
    let q = rate_power_with(RateTest::TwoPoissonRates, 20.0, 3.0, 2.0, 0.05, true, RateOptions::default()).unwrap();
    let r = RateOptions { exposure: (4e-9, 4e-9), ..Default::default() };
    let r = rate_power_with(RateTest::TwoPoissonRates, 5.0, 3e9, 2e9, 0.05, true, r).unwrap();
    assert!((p - q).abs() < 1e-14 && (p - r).abs() < 1e-14, "{p} {q} {r}");
    // An effect too small for the search says so.
    let r = rate_sample_sizes_with(RateTest::TwoPoissonRates, &[0.8], 1.0, 1.0 + 1e-7, 0.05, true, o);
    assert!(matches!(r, Err(PowerError::TooLarge { .. })), "{r:?}");
}

#[test]
fn a_small_second_group_does_not_end_the_search_for_a_size() {
    // Below 20 the second group (a tenth of the first) has fewer than 2 values and the test no power.
    for (test, levene) in
        [(RateTest::TwoProportions, false), (RateTest::TwoVariances, false), (RateTest::TwoVariances, true)]
    {
        let (a, b) = if test == RateTest::TwoProportions { (0.6, 0.3) } else { (3.0, 1.0) };
        let o = RateOptions { ratio: 0.1, levene, ..Default::default() };
        let n = rate_sample_sizes_with(test, &[0.8], a, b, 0.05, true, o).unwrap().sizes[0];
        let at = |n: f64| rate_power_with(test, n, a, b, 0.05, true, o).unwrap();
        assert!(n >= 20.0 && at(n) >= 0.8 && at(n - 1.0) < 0.8, "{test:?} {levene}: {n}");
    }
}

#[test]
fn estimation_refuses_what_it_cannot_plan() {
    let plan = EstimationPlan {
        parameter: EstimatedParameter::Proportion,
        value: 0.5,
        level: 0.95,
        side: IntervalSide::TwoSided,
        exposure: 1.0,
    };
    assert_eq!(EstimationPlan { value: 1.0, ..plan }.margin(10.0), Err(EstimationError::BadProportion));
    assert_eq!(EstimationPlan { value: 0.0, ..plan }.margin(10.0), Err(EstimationError::BadValue));
    assert_eq!(EstimationPlan { level: 95.0, ..plan }.margin(10.0), Err(EstimationError::BadLevel));
    assert_eq!(plan.margin(2.5), Err(EstimationError::BadSize { smallest: 1.0 }));
    assert_eq!(plan.sample_size(0.0), Err(EstimationError::BadMargin));
    assert!(matches!(plan.sample_size(1e-9), Err(EstimationError::TooLarge { .. })));
    let bound = EstimationPlan { side: IntervalSide::LowerBound, level: 0.3, ..plan };
    assert_eq!(bound.margin(10.0), Err(EstimationError::BoundLevel));
    let sd = EstimationPlan { parameter: EstimatedParameter::StandardDeviation, ..plan };
    assert_eq!(sd.margin(1.0), Err(EstimationError::BadSize { smallest: 2.0 }));
    let rate = EstimationPlan { parameter: EstimatedParameter::PoissonRate, exposure: 0.0, ..plan };
    assert_eq!(rate.margin(3.0), Err(EstimationError::BadExposure));
    assert!(matches!(plan.margin(1e8), Err(EstimationError::TooLarge { .. })));
    // Large samples: the exact limits run into the normal ones (relative 1e-3) for every parameter.
    const N: f64 = 1e7;
    let z = 1.959963984540054;
    for (parameter, value, want) in [
        (EstimatedParameter::Mean { sd_known: false }, 2.0, z * 2.0 / N.sqrt()),
        (EstimatedParameter::StandardDeviation, 2.0, z * 2.0 / (2.0 * N).sqrt()),
        (EstimatedParameter::Variance, 2.0, z * 2.0 * (2.0 / N).sqrt()),
        (EstimatedParameter::Proportion, 0.2, z * 0.4 / N.sqrt()),
        (EstimatedParameter::PoissonMean, 4.0, z * 2.0 / N.sqrt()),
    ] {
        let m = EstimationPlan { parameter, value, ..plan }.margin(N).unwrap();
        assert!((m / want - 1.0).abs() < 1e-3, "{parameter:?}: {m} vs {want}");
    }
}

/// Reference: mpmath, `tools/power-estimation-ref.py`. The library's F point is a little off at a million values and is not
/// found at a hundred million.
#[test]
fn anova_powers_of_large_samples_match_mpmath() {
    for (n, levels, css, alpha, want) in [
        (3000.0, 5.0, 2e-3, 0.01, 0.24567575230803),
        (4000.0, 5.0, 2e-3, 0.01, 0.36580650203346),
        (1e6, 2.0, 1e-5, 0.05, 0.88537884671557),
        (5e8, 4.0, 3e-8, 0.05, 0.91701563778656),
    ] {
        let p = argos_calc::anova_power(n, levels, css, 1.0, alpha).unwrap();
        assert!((p - want).abs() < 1e-10, "{n} {levels}: {p} vs {want}");
    }
    for (css, want) in [(1e-3, 9636.0), (1e-5, 963_470.0), (1e-7, 96_346_890.0)] {
        assert_eq!(argos_calc::anova_sample_sizes(&[0.8], 3.0, css, 1.0, 0.05).unwrap().sizes, [want]);
    }
    let none = argos_calc::anova_sample_sizes(&[0.8], 3.0, 1e-9, 1.0, 0.05);
    assert_eq!(none, Err(PowerError::TooLarge { limit: 1e9 }));
}

#[test]
fn large_samples_keep_their_digits() {
    // The library's Student quantile is 1.83 at 1e7 degrees of freedom and does not end at 1e8; scipy 1.95996....
    let p = argos_calc::t_power(argos_calc::PowerTest::OneSample, 1e7 + 1.0, 0.0, 1.0, 0.05, true).unwrap();
    assert!((p - 0.05).abs() < 1e-8, "no effect: the power is alpha, {p}");
    let n =
        argos_calc::t_sample_sizes(argos_calc::PowerTest::OneSample, &[0.8], 2e-4, 1.0, 0.05, true).unwrap().sizes[0];
    // The normal power (scipy) reaches 0.8 at 196221512.7; the t test needs about z^2 / 2 = 1.9 more.
    assert_eq!(n, 196_221_515.0);
    // A tiny difference is not "no difference": the search says that it ends.
    let none = argos_calc::t_sample_sizes(argos_calc::PowerTest::OneSample, &[0.8], 1e-5, 1.0, 0.05, true);
    assert_eq!(none, Err(PowerError::TooLarge { limit: 1e9 }));
    let o = RateOptions { levene: true, ..Default::default() };
    let p = rate_power_with(RateTest::TwoVariances, 5e8, 1.0, 1.0, 0.05, true, o).unwrap();
    assert!((p - 0.05).abs() < 1e-8, "{p}");
    let f = RateOptions::default();
    // scipy.
    let p = rate_power_with(RateTest::TwoVariances, 1e6 + 1.0, 1.006, 1.0, 0.05, true, f).unwrap();
    assert!((p - 0.848746462633).abs() < 1e-8, "{p}");
    let r = rate_power_with(RateTest::TwoVariances, 1e8, 1.006, 1.0, 0.05, true, f);
    assert!(matches!(r, Err(PowerError::TooLarge { .. })));
}

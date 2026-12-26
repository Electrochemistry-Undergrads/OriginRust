//! The time series tools (T776) against numpy, scipy and statsmodels, made by `tools/timeseries-ref.py`, and their
//! behaviour on shifted, scaled, exact and unusable data. The numbers Origin printed are in `origin_published_tsa.rs`.

#[path = "../fixtures/timeseries_reference.rs"]
mod fixtures;

use argos_calc::decompose::DecomposeModel::{Additive, Multiplicative};
use argos_calc::decompose::{DecomposeModel, decompose};
use argos_calc::expsmooth::{
    Damping, Init, SeasonUpdate, SmoothError, SmoothModel, Smoothed, smooth_as, smooth_auto_as,
};
use argos_calc::timeseries::{
    Accuracy, Coefficient, SeriesError, TrendModel, accuracy, arima_weights, decompose_line, moving_average,
    trend_analysis,
};

fn want(name: &str) -> &'static [f64] {
    fixtures::VALUES.iter().find(|(n, _)| *n == name).unwrap_or_else(|| panic!("no reference {name:?}")).1
}

fn same(got: &[f64], name: &str, tol: f64) {
    let want = want(name);
    assert_eq!(got.len(), want.len(), "{name}");
    for (i, (a, b)) in got.iter().zip(want).enumerate() {
        let near = if b.is_nan() { a.is_nan() } else { (a - b).abs() <= tol * b.abs().max(1e-3) };
        assert!(near, "{name} {i}: {a} against {b}");
    }
}

fn row(a: &Accuracy) -> [f64; 3] {
    [a.mape, a.mad, a.msd]
}

fn all(c: &[Coefficient]) -> Vec<f64> {
    c.iter().flat_map(|c| [c.value, c.se, c.t, c.p]).collect()
}

#[test]
fn decompositions_match_numpy_and_statsmodels() {
    for (name, m, model, trend, h) in [
        ("monthly additive", 12, Additive, true, 5),
        ("quarterly multiplicative", 4, Multiplicative, true, 6),
        ("weekly seasonal only", 7, Additive, false, 9),
        ("quarterly seasonal only", 4, Multiplicative, false, 3),
    ] {
        let d = decompose_line(want(&format!("{name} y")), m, model, trend, h).unwrap();
        for (got, what) in [
            (&d.indices, "indices"),
            (&d.trend, "trend"),
            (&d.fitted, "fitted"),
            (&d.adjusted, "adjusted"),
            (&d.detrended, "detrended"),
            (&d.variation, "variation"),
            (&d.forecast, "forecast"),
            (&row(&d.accuracy).to_vec(), "accuracy"),
        ] {
            same(got, &format!("{name} {what}"), 1e-10);
        }
        let c = if trend { all(&d.coefficients) } else { vec![d.coefficients[0].value] };
        same(&c, &format!("{name} coefficients"), 1e-8);
    }
}

#[test]
fn trends_match_statsmodels_and_scipy() {
    let y = want("growth y");
    for (model, name) in [
        (TrendModel::Linear, "growth linear"),
        (TrendModel::Quadratic, "growth quadratic"),
        (TrendModel::Exponential, "growth exponential"),
    ] {
        let t = trend_analysis(y, model, 4).unwrap();
        let c = if model == TrendModel::Exponential {
            t.coefficients.iter().flat_map(|c| [c.value, c.se, c.t]).collect()
        } else {
            all(&t.coefficients)
        };
        same(&c, &format!("{name} coefficients"), 1e-8);
        same(&row(&t.accuracy), &format!("{name} accuracy"), 1e-9);
        same(&t.forecast, &format!("{name} forecast"), 1e-10);
    }
    for name in ["rising", "falling"] {
        let t = trend_analysis(want(&format!("{name} y")), TrendModel::Logistic, 3).unwrap();
        let c: Vec<f64> = t.coefficients.iter().flat_map(|c| [c.value, c.se]).collect();
        same(&c, &format!("{name} coefficients"), 1e-5);
        same(&row(&t.accuracy), &format!("{name} accuracy"), 1e-7);
        same(&t.forecast, &format!("{name} forecast"), 1e-7);
    }
}

#[test]
fn moving_averages_match_numpy() {
    let y = want("moving y");
    for m in [5, 4] {
        let t = moving_average(y, m, false, 2, 0.9).unwrap();
        let c = moving_average(y, m, true, 2, 0.9).unwrap();
        same(&t.smoothed, &format!("moving {m} trailing"), 1e-12);
        same(&c.smoothed, &format!("moving {m} centred"), 1e-12);
        same(&row(&t.accuracy), &format!("moving {m} accuracy"), 1e-11);
        same(&[t.lower[1], t.forecast[1], t.upper[1]], &format!("moving {m} limits"), 1e-12);
        assert_eq!((c.accuracy, &c.forecast), (t.accuracy, &t.forecast), "centring moves the smoothed values only");
    }
}

fn origin(y: &[f64], model: SmoothModel, m: usize, c: &[f64], init: Init, h: usize) -> Result<Smoothed, SmoothError> {
    smooth_as(y, model, m, Some(c), Damping::None, h, 0.95, init, SeasonUpdate::NewLevel)
}

#[test]
fn smoothing_in_origins_form_matches_numpy() {
    let y = want("quarterly multiplicative y");
    for (init, tag) in [
        (Init::FirstPoints(0), "all"),
        (Init::FirstPoints(13), "13"),
        (Init::Heuristic, "first period"),
        (Init::Detrended, "detrended"),
    ] {
        for (model, name) in
            [(SmoothModel::WintersAdditive, "additive"), (SmoothModel::WintersMultiplicative, "multiplicative")]
        {
            let s = origin(y, model, 4, &[0.3, 0.1, 0.4], init, 6).unwrap();
            let half: Vec<f64> = s.upper.iter().zip(&s.forecast).map(|(u, f)| u - f).collect();
            for (got, what) in [
                (&s.fitted, "fitted"),
                (&s.smoothed, "smoothed"),
                (&s.forecast, "forecast"),
                (&half, "half widths"),
                (&row(&accuracy(y, &s.fitted)).to_vec(), "accuracy"),
            ] {
                same(got, &format!("{name} {tag} {what}"), 1e-10);
            }
        }
    }
    let y = want("monthly additive y");
    for (k, name) in [(0, "holt all"), (6, "holt 6")] {
        let s = origin(y, SmoothModel::Holt, 0, &[0.4, 0.2], Init::FirstPoints(k), 1).unwrap();
        same(&s.fitted, name, 1e-11);
    }
}

#[test]
fn arima_constants_reach_the_least_squares_and_the_largest_likelihood() {
    for (name, trend) in [("level", false), ("trend", true)] {
        let y = want(&format!("{name} y"));
        let w = arima_weights(y, trend).unwrap();
        same(&w, &format!("{name} weights"), 1e-5);
        // Neither the unit nor the level of the data matters.
        let moved: Vec<f64> = y.iter().map(|v| 1e-9 * (v + 30.0)).collect();
        for (a, b) in arima_weights(&moved, trend).unwrap().iter().zip(&w) {
            assert!((a - b).abs() < 1e-5, "{a} {b}");
        }
    }
    // A straight line follows every step; values about one level take none.
    let line: Vec<f64> = (0..12).map(|i| 5.0 + 0.3 * f64::from(i)).collect();
    assert_eq!(arima_weights(&line, false).unwrap(), [1.0]);
    let level: Vec<f64> = (0..40).map(|i| 9.0 + f64::from(i % 2)).collect();
    assert!(arima_weights(&level, false).unwrap()[0] < 0.05);
    assert!(matches!(arima_weights(&[3.0; 20], false), Err(SeriesError::NoWeights(_))));
    assert_eq!(arima_weights(&[1.0, 2.0, 1.0], false), Err(SeriesError::TooShort { n: 3, need: 5 }));
}

#[test]
fn units_and_levels_do_not_change_the_fit() {
    let y = want("growth y");
    let base = trend_analysis(y, TrendModel::Quadratic, 2).unwrap();
    for (scale, shift) in [(1e180, 0.0), (1e-180, 0.0), (1.0, 1e9), (-1.0, 0.0)] {
        let z: Vec<f64> = y.iter().map(|v| scale * v + shift).collect();
        let t = trend_analysis(&z, TrendModel::Quadratic, 2).unwrap();
        for k in 1..3 {
            let (a, b) = (t.coefficients[k], base.coefficients[k]);
            assert!((a.value / scale - b.value).abs() < 2e-6 * b.value.abs(), "{scale} {shift}: {a:?} {b:?}");
            assert!((a.se / scale.abs() - b.se).abs() < 1e-6 * b.se);
        }
        assert!(((t.forecast[1] - shift) / scale - base.forecast[1]).abs() < 1e-5);
    }
    for scale in [1e150, 1e-150] {
        let z: Vec<f64> = want("rising y").iter().map(|v| scale * v).collect();
        let t = trend_analysis(&z, TrendModel::Logistic, 0).unwrap();
        assert!((t.coefficients[2].value - want("rising coefficients")[4]).abs() < 1e-7);
        let z: Vec<f64> = y.iter().map(|v| scale * v).collect();
        let t = trend_analysis(&z, TrendModel::Exponential, 0).unwrap();
        assert!((t.coefficients[1].value - want("growth exponential coefficients")[3]).abs() < 1e-10);
    }
}

#[test]
fn a_logistic_curve_that_hardly_bends_is_found() {
    // B0 and B1 are nearly one coefficient here. The optimum is Newton's in 50 digits (mpmath, from scipy's).
    let y = [0.373, 0.398, 0.538, 0.48, 0.623, 0.551, 0.886, 0.445, 0.895, 1.0];
    let t = trend_analysis(&y, TrendModel::Logistic, 1).unwrap();
    for (c, want) in t.coefficients.iter().zip([7.41818811103046, -4.88226120255774, 1.02738057568192]) {
        assert!((c.value / want - 1.0).abs() < 1e-6, "{c:?} against {want}");
    }
    assert!((10.0 * t.accuracy.msd - 0.157261944666949).abs() < 1e-14, "{t:?}");
}

#[test]
fn a_logistic_curve_through_much_scatter_is_found() {
    // The steep starts have the smaller sums of squares and lead nowhere; the optimum is scipy's least_squares.
    let y = [0.199, 0.039, 0.802, 0.652, 0.336, 0.764, 0.908, 0.233, 0.654, 0.742, 1.0, 0.9];
    let t = trend_analysis(&y, TrendModel::Logistic, 1).unwrap();
    for (c, want) in t.coefficients.iter().zip([1.04189903, 3.01591549, 0.77034299]) {
        assert!((c.value / want - 1.0).abs() < 1e-6, "{c:?} against {want}");
    }
}

#[test]
fn a_logistic_search_that_converges_slowly_is_not_given_up() {
    // Without second derivatives the search needs 600 to 750 steps here. The optima are scipy's least_squares.
    let s = [
        0.018, 0.021, 0.039, 0.049, 0.071, 0.111, 0.225, 0.351, 0.422, 0.458, 0.503, 0.97, 1.494, 1.444, 0.861, 1.249,
        0.832,
    ];
    let w = [0.556, 0.58, 0.68, 1.245, 0.427, 0.786, 1.486, 0.595, 0.871, 0.944, 0.639, 0.752];
    for (y, ss) in [(&s[..], 0.638535), (&w[..], 0.90869)] {
        let t = trend_analysis(y, TrendModel::Logistic, 1).unwrap();
        assert!((y.len() as f64 * t.accuracy.msd / ss - 1.0).abs() < 1e-5, "{t:?}");
    }
}

/// A logistic curve of 2000 values with its turn at `mid`, a lower level of 0.01 and a small ripple.
fn turning(rate: f64, mid: f64) -> Vec<f64> {
    (1..=2000)
        .map(|t| 1.0 / (1.0 + 0.5 * (rate * (f64::from(t) - mid)).exp()) + 0.01 + 0.001 * f64::from(t % 7 - 3))
        .collect()
}

#[test]
fn a_logistic_curve_that_turns_fast_in_a_long_series_is_found() {
    for (rate, mid) in [(0.6, 100.0), (0.6, 1000.3), (-0.6, 100.0), (0.6, 1900.0), (1.8, 1000.3)] {
        let t = trend_analysis(&turning(rate, mid), TrendModel::Logistic, 0).unwrap();
        let [b0, b1, b2] = [t.coefficients[0], t.coefficients[1], t.coefficients[2]];
        assert!((b0.value - 0.99).abs() < 0.002 && (b2.value.ln() / rate - 1.0).abs() < 0.05, "{rate} {mid}: {t:?}");
        assert!(t.accuracy.msd < 2e-4 && b2.se > 0.0, "{rate} {mid}: {t:?}");
        // B1 is e^(-rate mid) or so: far outside the range for the last one only.
        if rate * mid > 1000.0 {
            assert!(b1.value.is_nan() && b1.se.is_nan() && b1.p.is_nan(), "{b1:?}");
        } else {
            // Its error stays a number although the square of that leaves the range.
            assert!(b1.se > 0.0 && b1.t.is_finite(), "{rate} {mid}: {b1:?}");
        }
    }
    // The error of ln B1 is the middle of the series times that of ln B2.
    let t = trend_analysis(&turning(0.6, 1000.3), TrendModel::Logistic, 0).unwrap();
    let [b1, b2] = [t.coefficients[1], t.coefficients[2]];
    assert!(((b1.se / b1.value) / (1000.5 * b2.se / b2.value) - 1.0).abs() < 0.01, "{t:?}");
}

/// A step from 0.2 to 1.2 away from the middle: no logistic curve has that lower level, so the best one is a slow turn
/// through it. The sums of squares and `B2` are scipy's `least_squares`.
#[test]
fn a_logistic_curve_is_not_searched_with_a_second_level() {
    let step: Vec<f64> =
        (1..=600).map(|t| ((1.0 / (1.0 + (-(f64::from(t) - 186.3)).exp()) + 0.2) * 1e6).round() / 1e6).collect();
    let mirrored: Vec<f64> = step.iter().rev().copied().collect();
    let noisy: Vec<f64> = (1..=600)
        .map(|t| {
            let noise = 0.1 * (f64::from(t * 7919 % 1000) / 1000.0 - 0.5);
            ((1.0 / (1.0 + (-0.525 * (f64::from(t) - 180.5)).exp()) + 0.2 + noise) * 1e6).round() / 1e6
        })
        .collect();
    for (y, ss, b2) in
        [(step, 7.209_112_70, 0.609_712), (mirrored, 7.209_112_70, 1.0 / 0.609_712), (noisy, 7.231_791_98, 0.781_281)]
    {
        let t = trend_analysis(&y, TrendModel::Logistic, 0).unwrap();
        let got = t.accuracy.msd * y.len() as f64;
        assert!((got - ss).abs() < 1e-6, "{got} against {ss}");
        assert!((t.coefficients[2].value / b2 - 1.0).abs() < 1e-5, "{} against {b2}", t.coefficients[2].value);
    }
}

#[test]
fn exact_series_leave_no_noise() {
    // A line far from 0, a pattern on a line, a constant.
    let line: Vec<f64> = (0..20).map(|i| 1e6 + 0.1 * f64::from(i)).collect();
    let t = trend_analysis(&line, TrendModel::Linear, 1).unwrap();
    assert_eq!((t.accuracy.msd, t.accuracy.mape, t.coefficients[1].se, t.coefficients[1].p), (0.0, 0.0, 0.0, 0.0));
    assert!(t.residual.iter().all(|v| *v == 0.0));
    let t = trend_analysis(&line, TrendModel::Quadratic, 1).unwrap();
    assert!(t.coefficients[2].value.abs() < 1e-9 && t.accuracy.msd == 0.0, "{t:?}");
    let flat = trend_analysis(&[0.1; 9], TrendModel::Linear, 2).unwrap();
    assert_eq!((flat.coefficients[0].value, flat.coefficients[1].value), (0.1, 0.0));
    assert!(flat.coefficients[1].p.is_nan() && flat.forecast == [0.1, 0.1], "{flat:?}");
    let pattern = [1.0, -2.0, 0.4, 0.6];
    let y: Vec<f64> = (0..20).map(|i| 300.7 + 0.1 * f64::from(i) + pattern[i as usize % 4]).collect();
    let d = decompose_line(&y, 4, Additive, true, 4).unwrap();
    assert_eq!((d.accuracy.msd, d.coefficients[0].se), (0.0, 0.0), "{d:?}");
    assert!(d.variation.iter().all(|v| v.is_nan()), "no spread to share");
    assert!((d.forecast[1] - (300.7 + 2.1 - 2.0)).abs() < 1e-10);
    let d = decompose_line(&[7.3; 12], 3, Multiplicative, true, 2).unwrap();
    assert!(d.indices == [1.0; 3] && d.forecast == [7.3, 7.3] && d.accuracy.msd == 0.0, "{d:?}");
    // The moving average of equal values is that value.
    let m = moving_average(&[0.1; 12], 7, true, 1, 0.95).unwrap();
    assert!(m.smoothed[3] == 0.1 && m.accuracy.msd == 0.0 && m.lower == [0.1]);
}

#[test]
fn a_zero_in_the_data_has_no_percent_error() {
    let a = accuracy(&[0.0, 1.0, 2.0], &[f64::NAN, 1.5, 2.5]);
    assert_eq!((a.n, a.mad, a.msd, a.mape), (2, 0.5, 0.25, 37.5), "a value without a fit does not count");
    assert!(accuracy(&[0.0, 1.0], &[0.5, 1.0]).mape.is_nan());
    assert!(accuracy(&[1.0], &[f64::NAN]).msd.is_nan());
}

#[test]
fn unusable_series_are_refused() {
    let gap = [1.0, f64::NAN, 3.0, 4.0, 5.0];
    assert_eq!(trend_analysis(&gap, TrendModel::Linear, 1), Err(SeriesError::Missing(1)));
    assert_eq!(trend_analysis(&[1.0, 2.0], TrendModel::Linear, 1), Err(SeriesError::TooShort { n: 2, need: 3 }));
    assert_eq!(trend_analysis(&[1.0, 0.0, 2.0, 3.0], TrendModel::Exponential, 1), Err(SeriesError::NotPositive(1)));
    // A straight line and equal values have no logistic curve.
    let line: Vec<f64> = (0..30).map(|i| 100.0 + f64::from(i % 3)).collect();
    for y in [vec![4.0; 10], line] {
        if let Ok(t) = trend_analysis(&y, TrendModel::Logistic, 1) {
            assert!(t.fitted.iter().all(|v| v.is_finite()), "{t:?}");
        }
    }
    assert_eq!(trend_analysis(&[4.0; 10], TrendModel::Logistic, 1), Err(SeriesError::NoLogistic));
    assert_eq!(moving_average(&[1.0, 2.0], 0, false, 1, 0.95), Err(SeriesError::BadLength(0)));
    assert_eq!(moving_average(&[1.0, 2.0], 2, false, 1, 0.95), Err(SeriesError::TooShort { n: 2, need: 3 }));
    let y = want("quarterly multiplicative y");
    assert_eq!(origin(y, SmoothModel::Holt, 0, &[0.1, 0.1], Init::Detrended, 1), Err(SmoothError::NoSeason));
    for k in [1, 24] {
        let e = origin(y, SmoothModel::Holt, 0, &[0.1, 0.1], Init::FirstPoints(k), 1);
        assert_eq!(e, Err(SmoothError::BadFirstPoints(k)));
    }
    // The automatic choice passes over the models that cannot start this way.
    let a = smooth_auto_as(y, 4, 2, 0.95, Init::Detrended, SeasonUpdate::NewLevel).unwrap();
    assert_eq!(a.aics.len(), 4, "{:?}", a.aics);
}

/// An exact season has indices that are exactly 0 where the pattern is, in both additive methods.
#[test]
fn a_zero_seasonal_index_is_not_rounding_noise() {
    let y: Vec<f64> = (0..24)
        .map(|i| 100.0 + 3.0 * f64::from(i) + 10.0 * (std::f64::consts::TAU * f64::from(i) / 12.0).sin())
        .collect();
    let line = decompose_line(&y, 12, DecomposeModel::Additive, true, 0).unwrap();
    let classical = decompose(&y, 12, DecomposeModel::Additive).unwrap();
    for indices in [&line.indices, &classical.indices] {
        assert_eq!((indices[0], indices[6]), (0.0, 0.0), "{indices:?}");
    }
    assert_eq!((line.accuracy.mad, line.accuracy.msd), (0.0, 0.0));
    assert!(line.residual.iter().all(|v| *v == 0.0));
    assert!(classical.residual.iter().all(|v| v.is_nan() || *v == 0.0));
}

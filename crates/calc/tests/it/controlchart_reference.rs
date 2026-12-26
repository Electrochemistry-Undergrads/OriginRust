//! Control charts (T792) against `tools/controlchart-ref.py`, a separate numpy reading of OriginLab's published
//! "Algorithm for Control Charts" with the tests for special causes by brute force over windows.

use argos_calc::controlchart::{Chart, ChartType, Data, Options, Tests, chart};
use serde_json::Value;

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()
}

fn close(got: &[f64], want: &Value, what: &str) {
    let want = numbers(want);
    assert_eq!(got.len(), want.len(), "{what}");
    for (i, (a, b)) in got.iter().zip(&want).enumerate() {
        assert!((a.is_nan() && b.is_nan()) || (a - b).abs() <= 1e-9 * b.abs().max(1.0), "{what}[{i}]: {a} != {b}");
    }
}

fn made(case: &Value) -> Chart {
    let kind = ChartType::parse(case["chart"].as_str().unwrap()).unwrap();
    let k: [f64; 8] = numbers(&case["k"]).try_into().unwrap();
    let options = Options {
        chart: kind,
        fir: case["fir"].as_f64(),
        reset: case["reset"].as_bool().unwrap_or(false),
        target: case["target"].as_f64(),
        tests: Tests { on: [true; 8], k },
        ..Options::default()
    };
    if kind.is_attribute() {
        let (counts, sizes) = (numbers(&case["counts"]), numbers(&case["sizes"]));
        chart(Data::Counts { counts: &counts, sizes: &sizes }, &options).unwrap()
    } else {
        let values = numbers(&case["values"]);
        let sizes: Vec<usize> = numbers(&case["sizes"]).iter().map(|&n| n as usize).collect();
        chart(Data::Values { values: &values, sizes: &sizes }, &options).unwrap()
    }
}

#[test]
fn charts_and_tests_match_the_separate_reading_of_the_algorithm_page() {
    let cases: Value = serde_json::from_str(include_str!("../data/controlchart_reference.json")).unwrap();
    for (n, case) in cases.as_array().unwrap().iter().enumerate() {
        let got = made(case);
        let want = &case["expected"];
        let what = format!("case {n} ({})", case["chart"]);
        if let Some(s) = want["sigma"].as_f64() {
            let g = got.sigma_within.unwrap();
            assert!((g - s).abs() < 1e-9 * s, "{what}: sigma {g} != {s}");
        }
        if let Some(s) = want["sigma_z"].as_f64() {
            let g = got.sigma_z.unwrap();
            assert!((g - s).abs() < 1e-9 * s, "{what}: sigma z {g} != {s}");
        }
        let panels = want["panels"].as_array().unwrap();
        assert_eq!(got.panels.len(), panels.len(), "{what}");
        for (p, (g, w)) in got.panels.iter().zip(panels).enumerate() {
            let what = format!("{what} panel {p}");
            close(&g.points, &w["points"], &format!("{what} points"));
            if !g.lower.is_empty() {
                close(&g.lower, &w["lower"], &format!("{what} lower"));
            }
            close(&g.center, &w["center"], &format!("{what} center"));
            close(&g.lcl, &w["lcl"], &format!("{what} lcl"));
            close(&g.ucl, &w["ucl"], &format!("{what} ucl"));
            let failed: std::collections::BTreeMap<String, Vec<usize>> =
                g.failed.iter().map(|(t, v)| (t.to_string(), v.clone())).collect();
            let expected: std::collections::BTreeMap<String, Vec<usize>> =
                serde_json::from_value(w["failed"].clone()).unwrap();
            assert_eq!(failed, expected, "{what} failed points");
        }
    }
}

#[test]
fn flat_shifted_and_refused_data() {
    let options = |chart| Options { chart, tests: Tests { on: [true; 8], ..Tests::default() }, ..Options::default() };
    // Equal values: no spread, and nothing fails but the run within one sigma, which has no sigma to be within.
    let flat = [20.1; 40];
    let c = chart(Data::Values { values: &flat, sizes: &[4; 10] }, &options(ChartType::XbarR)).unwrap();
    assert_eq!(c.sigma_within, Some(0.0));
    assert!(c.panels.iter().all(|p| p.failed.is_empty()), "{c:?}");
    // Far from 0, the same charts as near it.
    let near: Vec<f64> = (0..60).map(|i| (f64::from(i) * 1.7).sin() + 0.01 * f64::from(i)).collect();
    let far: Vec<f64> = near.iter().map(|v| v + 1e9).collect();
    for kind in [ChartType::Imr, ChartType::Ewma, ChartType::Cusum, ChartType::MovingAverage] {
        let a = chart(Data::Values { values: &near, sizes: &[1; 60] }, &options(kind)).unwrap();
        let b = chart(Data::Values { values: &far, sizes: &[1; 60] }, &options(kind)).unwrap();
        for (p, q) in a.panels.iter().zip(&b.panels) {
            assert_eq!(p.failed, q.failed, "{kind:?}");
        }
    }
    let one = [1.0];
    let sizes = [1];
    assert!(chart(Data::Values { values: &one, sizes: &sizes }, &options(ChartType::XbarR)).is_err());
    assert!(chart(Data::Values { values: &one, sizes: &sizes }, &options(ChartType::Imr)).is_err());
    assert!(chart(Data::Values { values: &near, sizes: &[30, 30] }, &options(ChartType::XbarR)).is_err(), "no d2");
    assert!(chart(Data::Values { values: &near, sizes: &[2; 30] }, &options(ChartType::Imr)).is_err());
    let counts = [5.0, 7.0];
    assert!(chart(Data::Counts { counts: &counts, sizes: &[4.0, 9.0] }, &options(ChartType::P)).is_err());
    // All defective: the proportion is 1 and there is no variation for a Laney chart to scale.
    assert!(chart(Data::Counts { counts: &counts, sizes: &counts }, &options(ChartType::LaneyP)).is_err());
    let zero = chart(Data::Counts { counts: &[0.0, 0.0], sizes: &[4.0, 9.0] }, &options(ChartType::P)).unwrap();
    assert!(zero.panels[0].failed.is_empty());
}

/// Tied ranges and values stay tied when the data lie far from 0: a range of 0.01 near 1000 is rounded at 1000.
#[test]
fn shifting_the_data_does_not_change_the_failed_points() {
    let tests = argos_calc::controlchart::parse_tests("1,2=4,3=3,4=4").unwrap();
    let mut seed = 12345_u64;
    for set in 0..200 {
        // Two-decimal values with many ties.
        let hundredths: Vec<u64> = (0..24)
            .map(|_| {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
                (seed >> 33) % 8
            })
            .collect();
        let failed = |shift: u64, kind, size: usize| {
            let values: Vec<f64> = hundredths.iter().map(|&h| (100 * shift + h) as f64 / 100.0).collect();
            let sizes = vec![size; values.len() / size];
            let options = Options { chart: kind, tests, ..Options::default() };
            let c = chart(Data::Values { values: &values, sizes: &sizes }, &options).unwrap();
            c.panels.into_iter().map(|p| p.failed).collect::<Vec<_>>()
        };
        for (kind, size) in
            [(ChartType::R, 2), (ChartType::S, 3), (ChartType::XbarR, 4), (ChartType::Imr, 1), (ChartType::Ewma, 2)]
        {
            assert_eq!(failed(0, kind, size), failed(1000, kind, size), "set {set} {}", kind.key());
        }
    }
}

/// Values that are equal up to rounding have no range, and nothing fails on them.
#[test]
fn nearly_constant_data_fail_no_test() {
    let values: Vec<f64> = (0..30).map(|i| if i % 2 == 0 { 0.1 + 0.2 } else { 0.3 }).collect();
    for kind in [ChartType::Imr, ChartType::MovingAverage, ChartType::Ewma, ChartType::Cusum] {
        let options = Options { chart: kind, tests: Tests { on: [true; 8], ..Tests::default() }, ..Options::default() };
        let c = chart(Data::Values { values: &values, sizes: &[1; 30] }, &options).unwrap();
        for p in &c.panels {
            assert_eq!(p.failed, [], "{} {}", kind.key(), p.code);
        }
    }
}

#[test]
fn a_subgroup_of_one_has_no_limits_and_no_spread_no_negative_zero() {
    let values = [1.0, 2.0, 4.0, 2.0, 3.0, 5.0, 7.0];
    for kind in [ChartType::R, ChartType::S] {
        let options = Options { chart: kind, ..Options::default() };
        let c = chart(Data::Values { values: &values, sizes: &[3, 3, 1] }, &options).unwrap();
        let p = &c.panels[0];
        assert!(p.points[2].is_nan() && p.center[2].is_nan() && p.lcl[2].is_nan() && p.ucl[2].is_nan(), "{p:?}");
        assert_eq!(p.lcl[0], 0.0);
    }
    let options = Options { chart: ChartType::Cusum, ..Options::default() };
    let c = chart(Data::Values { values: &[20.1; 30], sizes: &[1; 30] }, &options).unwrap();
    assert!(c.panels[0].lcl.iter().all(|&l| l == 0.0 && l.is_sign_positive()));
}

#[test]
fn a_moving_range_length_outside_2_to_25_says_so() {
    let values = [1.0; 40];
    for range_length in [1, 26] {
        let options = Options { chart: ChartType::Imr, range_length, ..Options::default() };
        let e = chart(Data::Values { values: &values, sizes: &[1; 40] }, &options).unwrap_err();
        assert_eq!(e.to_string(), "the length of a moving range must be 2 to 25");
    }
}

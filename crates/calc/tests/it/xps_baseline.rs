//! The XPS baselines (T781, analysis-tools.md 11.9) against numpy/scipy computations of the formulas on
//! OriginLab's Algorithms (Peak Analyzer) page, and the new Straight Line and Min&Max baselines.

#[path = "../fixtures/xps_baseline.rs"]
mod fx;

use argos_calc::xps::*;
use argos_calc::*;

fn opts(method: XpsMethod) -> XpsOptions {
    XpsOptions { method, ..XpsOptions::default() }
}

const SHIRLEY: XpsMethod = XpsMethod::Shirley { final_height: None };
const TOUGAARD: XpsMethod = XpsMethod::TougaardHeight { final_height: None };

#[track_caller]
fn close(got: &[f64], want: &[f64], tol: f64) {
    assert_eq!(got.len(), want.len());
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        assert!((g - w).abs() <= tol, "[{i}]: {g} vs {w}");
    }
}

fn reversed(v: &[f64]) -> Vec<f64> {
    v.iter().rev().copied().collect()
}

#[test]
fn shirley_solves_the_printed_formula() {
    let r = xps_baseline(fx::X, fx::Y, &opts(SHIRLEY)).unwrap();
    close(&r.baseline, fx::SHIRLEY, 1e-9);
    assert!((r.factor - 0.07137664711070936).abs() < 1e-9, "{}", r.factor);
    assert_eq!((r.final_height, r.start_x, r.end_x), (2.5, fx::X[0], fx::X[40]));
    // The fixed points of the formula: 0 at one end, the step between the ends at the other.
    assert_eq!(r.baseline[0], 0.0);
    assert!((r.baseline[40] - (fx::Y[40] - fx::Y[0])).abs() < 1e-12);
    // A typed Final Height.
    let r = xps_baseline(fx::X, fx::Y, &opts(XpsMethod::Shirley { final_height: Some(2.2) })).unwrap();
    close(&r.baseline, fx::SHIRLEY_H22, 1e-9);
    // Rows 6 to 35: 0 outside (Origin's page), flat outside when snapped.
    let mut o = XpsOptions { range: XpsRange::Rows(Some(35), Some(6)), ..opts(SHIRLEY) };
    let r = xps_baseline(fx::X, fx::Y, &o).unwrap();
    close(&r.baseline[5..35], fx::SHIRLEY_ROWS, 1e-9);
    assert!(r.baseline[..5].iter().chain(&r.baseline[35..]).all(|v| *v == 0.0));
    o.snap = true;
    let s = xps_baseline(fx::X, fx::Y, &o).unwrap();
    assert!(s.baseline[..=5].iter().all(|v| *v == fx::Y[5]));
    assert!(s.baseline[34..].iter().all(|v| (v - fx::Y[34]).abs() < 1e-12), "{:?}", &s.baseline[34..]);
    // The same range by its energies, the second one Auto in the next.
    o.range = XpsRange::Energy(Some(fx::X[5]), Some(fx::X[34]));
    assert_eq!(xps_baseline(fx::X, fx::Y, &o).unwrap(), s);
    let half = |range| xps_baseline(fx::X, fx::Y, &XpsOptions { range, ..opts(SHIRLEY) }).unwrap();
    assert_eq!(half(XpsRange::Energy(Some(fx::X[5]), None)), half(XpsRange::Rows(Some(6), None)));
}

#[test]
fn tougaard_is_one_pass_of_the_printed_formula() {
    let r = xps_baseline(fx::X, fx::Y, &opts(TOUGAARD)).unwrap();
    close(&r.baseline, fx::TOUGAARD, 1e-9);
    assert!((r.factor - 19098.05516224017).abs() < 1e-6, "{}", r.factor);
    let auto = XpsMethod::TougaardParameter { parameter: None };
    assert_eq!(xps_baseline(fx::X, fx::Y, &opts(auto)).unwrap(), r);
    let given = XpsMethod::TougaardParameter { parameter: Some(2866.0) };
    close(&xps_baseline(fx::X, fx::Y, &opts(given)).unwrap().baseline, fx::TOUGAARD_2866, 1e-9);
    // Integrals of a continuous curve by scipy.integrate.quad.
    let x: Vec<f64> = (0..=6000).map(|i| f64::from(i) * 0.01).collect();
    let y: Vec<f64> = x.iter().map(|s| (-(s - 20.0) * (s - 20.0) / 8.0).exp()).collect();
    let o = XpsOptions { start: XpsStart::LowX, ..opts(XpsMethod::TougaardParameter { parameter: Some(1e5) }) };
    let b = xps_baseline(&x, &y, &o).unwrap().baseline;
    assert!((b[6000] - 1.906485500754259).abs() < 1e-5, "{}", b[6000]);
    assert!((b[3500] - 2.1342248463552497).abs() < 1e-5, "{}", b[3500]);
}

/// Neither the scan's direction nor a shift changes the baseline; a kinetic energy axis starts it at high X.
#[test]
fn reversed_mirrored_and_shifted_data_give_the_same_baseline() {
    let (xr, yr) = (reversed(fx::X), reversed(fx::Y));
    let kinetic: Vec<f64> = xr.iter().map(|x| 1486.6 - x).collect();
    let up: Vec<f64> = fx::Y.iter().map(|y| y + 1e6).collect();
    for m in [SHIRLEY, TOUGAARD] {
        let b = xps_baseline(fx::X, fx::Y, &opts(m)).unwrap().baseline;
        close(&reversed(&xps_baseline(&xr, &yr, &opts(m)).unwrap().baseline), &b, 1e-10);
        let k = xps_baseline(&kinetic, &yr, &opts(m)).unwrap();
        close(&reversed(&k.baseline), &b, 1e-10);
        assert_eq!(k.start_x, kinetic[40], "the high kinetic energy end");
        close(&xps_baseline(fx::X, &up, &opts(m)).unwrap().baseline, &b, 1e-7);
        // Snapped, the Shirley baseline is the same whichever end it starts from.
        let snap = |start| xps_baseline(fx::X, fx::Y, &XpsOptions { start, snap: true, ..opts(m) }).unwrap().baseline;
        let (low, high) = (snap(XpsStart::LowX), snap(XpsStart::HighX));
        if m == SHIRLEY {
            close(&low, &high, 1e-9);
        }
        assert!((low[0] - fx::Y[0]).abs() < 1e-12 && (low[40] - fx::Y[40]).abs() < 1e-12);
        assert!((high[0] - fx::Y[0]).abs() < 1e-12 && (high[40] - fx::Y[40]).abs() < 1e-12);
    }
}

/// Without a step in the data the step of the baseline is the running area of the peak.
#[test]
fn shirley_of_a_known_background_gives_the_peak_back() {
    let x: Vec<f64> = (0..801).map(|i| f64::from(i) * 0.025).collect();
    let peak: Vec<f64> = x.iter().map(|x| 5.0 * (-(x - 10.0) * (x - 10.0) / 0.5).exp()).collect();
    let mut running = vec![0.0; 801];
    for i in 1..801 {
        running[i] = running[i - 1] + 0.0125 * (peak[i] + peak[i - 1]);
    }
    let y: Vec<f64> = (0..801).map(|i| 3.0 + peak[i] + 0.8 * running[i] / running[800]).collect();
    let r = xps_baseline(&x, &y, &XpsOptions { snap: true, ..opts(SHIRLEY) }).unwrap();
    for i in 0..801 {
        assert!((r.baseline[i] - (y[i] - peak[i])).abs() < 1e-9, "[{i}]");
    }
}

#[test]
fn missing_flat_and_impossible_data() {
    // A missing row keeps its row number and has no baseline.
    let mut y = fx::Y.to_vec();
    y[10] = f64::NAN;
    let r = xps_baseline(fx::X, &y, &XpsOptions { range: XpsRange::Rows(Some(6), Some(35)), ..opts(SHIRLEY) }).unwrap();
    assert!(r.baseline[10].is_nan() && r.baseline[4] == 0.0 && (r.start_x, r.end_x) == (fx::X[5], fx::X[34]));
    // Flat data: the baseline is the data's level.
    for m in [SHIRLEY, TOUGAARD, XpsMethod::TougaardParameter { parameter: None }] {
        let r = xps_baseline(fx::X, &[0.1; 41], &XpsOptions { snap: true, ..opts(m) }).unwrap();
        assert!(r.baseline.iter().all(|v| *v == 0.1) && r.factor == 0.0);
    }
    // No peak on the step: nothing for the iteration to settle on, and it says so.
    let ramp: Vec<f64> = (0..41).map(f64::from).collect();
    let why = xps_baseline(&ramp, &ramp, &opts(SHIRLEY)).unwrap_err();
    assert!(why.contains("Shirley baseline does not"), "{why}");
    let few = XpsOptions { range: XpsRange::Rows(Some(3), Some(4)), ..opts(SHIRLEY) };
    assert!(xps_baseline(fx::X, fx::Y, &few).unwrap_err().contains("three points"));
    assert!(xps_baseline(&[], &[], &opts(SHIRLEY)).is_err());
    let step: Vec<f64> = (0..41).map(|i| if i == 40 { 1.0 } else { 0.0 }).collect();
    assert!(xps_baseline(&ramp, &step, &opts(TOUGAARD)).unwrap_err().contains("Tougaard"));
    assert!(xps_baseline(&[2.0, 1.0, 3.0, 4.0], &[1.0; 4], &opts(SHIRLEY)).is_err());
}

#[test]
fn the_auto_values_are_the_ends_of_the_range() {
    let o = XpsOptions { range: XpsRange::Rows(Some(6), None), ..opts(TOUGAARD) };
    let a = xps_auto(fx::X, fx::Y, &o).unwrap();
    assert_eq!((a.rows, a.energies, a.final_height), ((6, 41), (fx::X[5], fx::X[40]), fx::Y[5]));
    assert_eq!(a.parameter, Some(xps_baseline(fx::X, fx::Y, &o).unwrap().factor));
    assert_eq!(xps_auto(fx::X, fx::Y, &opts(SHIRLEY)).unwrap().parameter, None);
}

/// The Peak Analyzer quick start page shows A 3.04082 and B -0.04082 for a curve from (1, 3) to (50, 1).
#[test]
fn straight_line_has_origins_auto_values() {
    let x: Vec<f64> = (1..=50).map(f64::from).collect();
    let mut y: Vec<f64> = x.iter().map(|x| 80.0 * (-(x - 25.0) * (x - 25.0) / 50.0).exp()).collect();
    (y[0], y[49]) = (3.0, 1.0);
    let (a, b) = straight_line(&x, &y, None, None).unwrap();
    assert_eq!((format!("{a:.5}"), format!("{b:.5}")), ("3.04082".into(), "-0.04082".into()));
    assert_eq!(straight_line(&x, &y, Some(2.0), None).unwrap(), (2.0, b));
    let run = |baseline| analyze_peaks(&x, &y, &ChainOptions { baseline, ..Default::default() }).unwrap().baseline;
    assert_eq!(run(ChainBaseline::Line { intercept: None, slope: None }), run(ChainBaseline::EndPoints));
    let typed = run(ChainBaseline::Line { intercept: Some(2.0), slope: Some(0.5) });
    assert!(typed.iter().zip(&x).all(|(v, x)| (v - (2.0 + 0.5 * x)).abs() < 1e-12));
}

/// A slope far smaller than the intercept keeps its digits: X is a frequency in Hz.
#[test]
fn a_typed_line_is_exact_on_a_large_x_scale() {
    let x: Vec<f64> = (0..101).map(|i| 5e14 + f64::from(i) * 1e12).collect();
    let line = |x: f64| 100.0 + 1e-14 * x;
    let y: Vec<f64> = (0..101).map(|i| line(x[i]) + 50.0 * (-((i as f64 - 50.0) / 6.0).powi(2)).exp()).collect();
    for (intercept, slope) in [(Some(100.0), Some(1e-14)), (Some(100.0), None), (None, Some(1e-14))] {
        let baseline = ChainBaseline::Line { intercept, slope };
        let r = analyze_peaks(&x, &y, &ChainOptions { baseline, ..Default::default() }).unwrap();
        assert!(r.baseline.iter().zip(&x).all(|(v, &x)| (v - line(x)).abs() < 1e-9), "{}", r.baseline[0]);
        assert_eq!(r.peaks.len(), 1);
        assert!((r.peaks[0].height - 50.0).abs() < 1e-9);
    }
}

/// Min&Max: positive peaks stand on the minimum of the data, negative ones hang from the maximum.
#[test]
fn min_max_measures_each_direction_from_its_own_level() {
    let x: Vec<f64> = (0..400).map(|i| f64::from(i) * 0.05).collect();
    let g = |x: f64, c: f64, h: f64| h * (-(x - c) * (x - c) / 0.5).exp();
    let y: Vec<f64> = x.iter().map(|&x| g(x, 5.0, 100.0) + g(x, 14.0, -180.0)).collect();
    let run = |direction| {
        let find = FindOptions { direction, filter: PeakFilter::Number(1), ..Default::default() };
        analyze_peaks(&x, &y, &ChainOptions { baseline: ChainBaseline::MinMax, find, ..Default::default() }).unwrap()
    };
    let both = run(PeakDirection::Both);
    let h: Vec<f64> = both.peaks.iter().map(|p| p.height).collect();
    assert_eq!(both.peaks.iter().map(|p| p.index).collect::<Vec<_>>(), [100, 280]);
    assert!((h[0] - 280.0).abs() < 1e-9 && (h[1] + 280.0).abs() < 1e-9, "{h:?}");
    assert!((both.baseline[0] + 180.0).abs() < 1e-9);
    assert!((both.negative_baseline.as_ref().unwrap()[0] - 100.0).abs() < 1e-9);
    // Each peak is integrated on the curve above, or below, its own level.
    for p in &both.peaks {
        assert_eq!(both.corrected_for(p)[p.index], p.height);
        assert!(p.area * p.height > 0.0 && p.area_percent > 0.0, "{p:?}");
    }
    let up = run(PeakDirection::Positive);
    assert_eq!((up.peaks.len(), up.negative_baseline), (1, None));
    assert!((run(PeakDirection::Negative).baseline[0] - 100.0).abs() < 1e-9);
}

/// The chain subtracts the XPS baseline and hands its reasons on; the settings survive JSON.
#[test]
fn the_chain_takes_the_xps_baseline() {
    let o = XpsOptions { snap: true, ..opts(SHIRLEY) };
    let mut chain = ChainOptions { baseline: ChainBaseline::Xps(o), ..Default::default() };
    let r = analyze_peaks(fx::X, fx::Y, &chain).unwrap();
    assert_eq!(r.peaks.len(), 2, "{:?}", r.peaks);
    assert!((r.corrected[15] - (fx::Y[15] - 2.5 - fx::SHIRLEY[15])).abs() < 1e-9);
    assert_eq!(r.xps.as_ref().unwrap().start_x, fx::X[0]);
    let text = serde_json::to_string(&chain).unwrap();
    assert_eq!(serde_json::from_str::<ChainOptions>(&text).unwrap(), chain);
    // Settings saved before the new modes keep their own numbers.
    let old = r#"{"Als":{"asymmetric":0.001,"threshold":0.05,"smoothing":5.0,"iterations":10}}"#;
    let ChainBaseline::Als(als) = serde_json::from_str(old).unwrap() else { panic!("ALS") };
    assert_eq!((als.smoothing, AlsOptions::default().smoothing), (5.0, 4.0));
    assert_eq!(serde_json::from_str::<ChainBaseline>("\"EndPoints\"").unwrap(), ChainBaseline::EndPoints);
    chain.baseline = ChainBaseline::Xps(XpsOptions { range: XpsRange::Rows(Some(90), None), ..o });
    assert!(matches!(analyze_peaks(fx::X, fx::Y, &chain), Err(ChainError::Xps(w)) if w.contains("three points")));
}

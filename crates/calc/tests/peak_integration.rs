//! The quantities and windows Origin's Integrate Peaks page documents beside its defaults (T800):
//! half widths, centroid, curve area, fixed windows, windows from anchor points and Integrate From Y=0.
//! Reference: `tools/peak-integration-ref.py` (numpy and scipy) on two skewed peaks over a slope.

use argos_calc::{
    ChainBaseline, ChainError, ChainOptions, InterpMethod, LimitMode, PeakDirection, analyze_peaks,
    analyze_peaks_from_zero,
};

fn skewed(x: f64, h: f64, c: f64, w: f64, a: f64) -> f64 {
    let v = 1.0 + 2.0 * a * (x - c) / w;
    if v > 0.0 { h * (-std::f64::consts::LN_2 * (v.ln() / a).powi(2)).exp() } else { 0.0 }
}

fn data() -> (Vec<f64>, Vec<f64>) {
    let x: Vec<f64> = (0..301).map(|i| f64::from(i) * 0.1).collect();
    let y =
        x.iter().map(|&x| 0.3 + 0.02 * x + skewed(x, 5.0, 6.0, 1.7, 0.4) + skewed(x, 3.0, 18.0, 2.1, -0.3)).collect();
    (x, y)
}

fn options(limits: LimitMode) -> ChainOptions {
    let mut o = ChainOptions { baseline: ChainBaseline::EndPoints, limits, ..ChainOptions::default() };
    o.find.direction = PeakDirection::Positive;
    o
}

fn close(got: f64, want: f64, what: &str) {
    assert!((got - want).abs() <= 1e-11 * want.abs().max(1.0), "{what}: {got} instead of {want}");
}

const FIXED: LimitMode = LimitMode::Fixed { left: 1.03, right: 2.57 };
/// Row, area, centroid, left and right half width, area of the whole curve.
type Row = (usize, [f64; 5]);
const FROM_BASELINE: [Row; 2] = [
    (60, [9.255210247041973, 6.351715887105466, 0.7005761998990536, 1.04590050813108, 16.512867396308128]),
    (180, [5.371988596383662, 18.056407115536135, 1.2249744945858012, 0.9072109584377266, 16.512867396308128]),
];
const FROM_ZERO: [Row; 2] = [
    (60, [10.822650247127276, 6.419480735197367, 0.7005761998990536, 1.04590050813108, 34.512867396843106]),
    (180, [7.803428596438192, 18.28871760068165, 1.2249744945858012, 0.9072109584377266, 34.512867396843106]),
];

fn check(r: &argos_calc::ChainResult, want: &[Row; 2]) {
    assert_eq!(r.peaks.len(), 2);
    for (p, (row, v)) in r.peaks.iter().zip(want) {
        assert_eq!(p.index, *row);
        close(p.area, v[0], "area");
        close(p.centroid, v[1], "centroid");
        close(p.left_half, v[2], "left half width");
        close(p.right_half, v[3], "right half width");
        close(p.fwhm, v[2] + v[3], "FWHM");
        close(r.curve_area, v[4], "curve area");
        close(p.area_percent, 100.0 * v[0] / v[4], "percent");
        close(p.left_x, p.center - 1.03, "left limit");
        close(p.right_x, p.center + 2.57, "right limit");
    }
}

#[test]
fn a_fixed_window_matches_numpy_from_the_baseline_and_from_zero() {
    let (x, y) = data();
    check(&analyze_peaks(&x, &y, &options(FIXED)).unwrap(), &FROM_BASELINE);
    check(&analyze_peaks_from_zero(&x, &y, &options(FIXED), None).unwrap(), &FROM_ZERO);
}

/// The left half width is the part below the centre in X, whichever way the rows run.
#[test]
fn falling_x_gives_the_same_numbers() {
    let (mut x, mut y) = data();
    x.reverse();
    y.reverse();
    // The peaks are listed by rising X all the same.
    let r = analyze_peaks(&x, &y, &options(FIXED)).unwrap();
    for (p, (row, v)) in r.peaks.iter().zip(&FROM_BASELINE) {
        assert_eq!(p.index, 300 - row);
        for (got, want) in [p.area, p.centroid, p.left_half, p.right_half, r.curve_area].iter().zip(v) {
            close(*got, *want, "falling X");
        }
        close(p.area_percent, 100.0 * v[0] / v[4], "percent stays positive");
    }
}

/// A window narrower than the peak integrates the window but still reports the peak's own width.
#[test]
fn a_narrow_window_keeps_the_width_of_the_peak() {
    let (x, y) = data();
    let r = analyze_peaks(&x, &y, &options(LimitMode::Fixed { left: 0.25, right: 0.0 })).unwrap();
    close(r.peaks[0].fwhm, FROM_BASELINE[0].1[2] + FROM_BASELINE[0].1[3], "FWHM");
    close(r.peaks[0].right_x, 6.0, "a right half width of 0 ends at the centre");
    // Beyond the data the window stops at the last point.
    let r = analyze_peaks(&x, &y, &options(LimitMode::Fixed { left: 100.0, right: 100.0 })).unwrap();
    assert_eq!((r.peaks[1].left_x, r.peaks[1].right_x), (0.0, 30.0));
    close(r.peaks[1].area, r.curve_area, "the whole curve");
}

#[test]
fn windows_from_anchor_points() {
    let (x, y) = data();
    let line = |v: f64| 0.3 + 0.02 * v;
    let with = |anchors: &[f64]| ChainOptions {
        baseline: ChainBaseline::Anchors(anchors.iter().map(|&a| (a, line(a))).collect(), InterpMethod::Linear),
        ..options(LimitMode::AnchorPoints)
    };
    let r = analyze_peaks(&x, &y, &with(&[2.05, 3.33, 12.47, 25.0])).unwrap();
    assert_eq!((r.peaks[0].left_x, r.peaks[0].right_x), (3.33, 12.47));
    assert_eq!((r.peaks[1].left_x, r.peaks[1].right_x), (12.47, 25.0));
    // No anchor before the first peak or after the last one: the ends of the data.
    let r = analyze_peaks(&x, &y, &with(&[9.0, 12.0])).unwrap();
    assert_eq!((r.peaks[0].left_x, r.peaks[0].right_x), (0.0, 9.0));
    assert_eq!((r.peaks[1].left_x, r.peaks[1].right_x), (12.0, 30.0));
    let refused = analyze_peaks(&x, &y, &options(LimitMode::AnchorPoints));
    assert!(matches!(refused, Err(ChainError::Limits(why)) if why.contains("User Defined")));
}

#[test]
fn impossible_widths_are_refused_and_cancelling_areas_have_no_centroid() {
    let (x, y) = data();
    for (left, right) in [(-1.0, 1.0), (0.0, 0.0), (f64::NAN, 1.0), (1.0, f64::INFINITY)] {
        let r = analyze_peaks(&x, &y, &options(LimitMode::Fixed { left, right }));
        assert!(matches!(r, Err(ChainError::Limits(_))), "{left} {right}");
    }
    // A whole period of a sine: the area is 0 but for rounding.
    let x: Vec<f64> = (0..=100).map(f64::from).collect();
    let y: Vec<f64> = x.iter().map(|&x| (x * std::f64::consts::TAU / 100.0).sin()).collect();
    let mut o = ChainOptions { limits: LimitMode::Fixed { left: 100.0, right: 100.0 }, ..ChainOptions::default() };
    o.find.direction = PeakDirection::Positive;
    let r = analyze_peaks(&x, &y, &o).unwrap();
    assert!(r.peaks[0].centroid.is_nan(), "{}", r.peaks[0].centroid);
}

/// A shift and a scale of both axes move the numbers along (no loss far from X = 0).
#[test]
fn shifted_and_scaled_data() {
    let (x, y) = data();
    let far: Vec<f64> = x.iter().map(|v| 1e6 + 1e-3 * v).collect();
    let big: Vec<f64> = y.iter().map(|v| 1e-9 * v).collect();
    let r = analyze_peaks(&far, &big, &options(LimitMode::Fixed { left: 1.03e-3, right: 2.57e-3 })).unwrap();
    for (p, (_, v)) in r.peaks.iter().zip(&FROM_BASELINE) {
        assert!((p.area / (1e-12 * v[0]) - 1.0).abs() < 1e-5, "{}", p.area);
        assert!(((p.centroid - 1e6) * 1e3 - v[1]).abs() < 1e-5, "{}", p.centroid);
        assert!((p.left_half * 1e3 - v[2]).abs() < 1e-5, "{}", p.left_half);
    }
}

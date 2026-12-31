//! Data Height, logarithmic bins and the curves of a histogram (T806). The densities themselves are checked
//! against scipy in `argos_calc::histogram`.

use argos_core::distribution_look::{DistributionCurve, HistHeight, HistScale, HistogramCurve};
use argos_core::graph::HistogramStyle;

use crate::histogram::{bars, cumulative, curve, range_top};

const DATA: [f64; 20] = [2., 3., 3., 4., 5., 5., 6., 7., 8., 9., 11., 12., 14., 17., 19., 23., 31., 40., 58., 95.];

fn style(height: HistHeight) -> HistogramStyle {
    HistogramStyle { height, bin_size: Some(20.0), begin: Some(0.0), end: Some(100.0), ..Default::default() }
}

fn close(a: &[f64], b: &[f64]) {
    assert!(a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-12), "{a:?} {b:?}");
}

/// `numpy.histogram(x, linspace(0, 100, 6))`, with `weights` and with `density=True`.
#[test]
fn the_three_heights_are_numpys() {
    close(&bars(&DATA, &style(HistHeight::Count)).unwrap().y, &[15.0, 2.0, 2.0, 0.0, 1.0]);
    close(&bars(&DATA, &style(HistHeight::RelativeFrequency)).unwrap().y, &[0.75, 0.1, 0.1, 0.0, 0.05]);
    close(&bars(&DATA, &style(HistHeight::Density)).unwrap().y, &[0.0375, 0.005, 0.005, 0.0, 0.0025]);
}

/// `numpy.logspace(0, 2, 5)`: bars from edge to edge, centred on the geometric mean, with densities over the
/// widths in the data.
#[test]
fn logarithmic_bins_have_their_own_edges_and_widths() {
    let s = HistogramStyle {
        height: HistHeight::Density,
        bins: Some(4),
        begin: Some(1.0),
        end: Some(100.0),
        scale: HistScale::Log10,
        ..Default::default()
    };
    let b = bars(&DATA, &s).unwrap();
    let edges = b.edges.unwrap();
    close(&edges.iter().map(|e| e.0).collect::<Vec<_>>(), &[1.0, 3.1622776601683795, 10.0, 31.622776601683793]);
    close(&[b.x[0]], &[3.1622776601683795f64.sqrt()]);
    close(&b.y, &[0.06937129433613964, 0.05118663534509926, 0.016186635345099253, 0.002193712943361397]);
    let (xs, percent) = cumulative(&DATA, &s).unwrap();
    close(&xs, &b.x);
    close(&percent, &[15.0, 50.0, 85.0, 100.0]);
}

/// The curve is the density times `n w`, `w` or 1.
#[test]
fn the_curve_follows_the_height_of_the_bars() {
    let normal: HistogramCurve = DistributionCurve::Normal.into();
    let at = |h| curve(&normal, &DATA, &style(h)).unwrap().points;
    let (count, relative, density) =
        (at(HistHeight::Count), at(HistHeight::RelativeFrequency), at(HistHeight::Density));
    for i in [0, 37, 200] {
        assert!((count[i].1 - density[i].1 * 20.0 * 20.0).abs() < 1e-12);
        assert!((relative[i].1 - density[i].1 * 20.0).abs() < 1e-12);
    }
    // scipy.stats.norm(18.6, 22.348154286204487).pdf(0)
    assert!((density[0].1 - 0.01262558234888403).abs() < 1e-14);
    // On bins of the logarithm a bin is x ln 10 times as wide as its step.
    let s = HistogramStyle { scale: HistScale::Log10, bins: None, bin_size: Some(0.5), ..style(HistHeight::Count) };
    let s = HistogramStyle { begin: Some(1.0), ..s };
    let count = curve(&normal, &DATA, &s).unwrap().points;
    let density = curve(&normal, &DATA, &HistogramStyle { height: HistHeight::Density, ..s }).unwrap().points;
    let (x, d) = density[50];
    assert!((count[50].1 - d * 20.0 * 0.5 * x * std::f64::consts::LN_10).abs() < 1e-10);
}

/// With a number of bins Origin counts the curve with the automatic bin size (opj-format spec).
#[test]
fn a_number_of_bins_leaves_the_curve_at_the_automatic_size() {
    let normal: HistogramCurve = DistributionCurve::Normal.into();
    let by_number = HistogramStyle { bins: Some(4), ..Default::default() };
    let automatic = HistogramStyle::default();
    assert_eq!(curve(&normal, &DATA, &by_number).unwrap().points, curve(&normal, &DATA, &automatic).unwrap().points);
}

#[test]
fn discrete_curves_stand_on_whole_numbers_and_the_others_keep_to_their_support() {
    let poisson: HistogramCurve = DistributionCurve::Poisson.into();
    let c = curve(&poisson, &DATA, &style(HistHeight::Density)).unwrap();
    assert_eq!(c.points.first().unwrap().0, 0.0);
    assert!(c.points.windows(2).all(|w| w[1].0 - w[0].0 == 1.0));
    assert_eq!(c.parameters, "lambda = 18.6");
    let exponential: HistogramCurve = DistributionCurve::Exponential.into();
    let below = HistogramStyle { begin: Some(-20.0), ..style(HistHeight::Density) };
    let c = curve(&exponential, &DATA, &below).unwrap();
    assert!(c.points[0].0 > 0.0 && (c.points[0].1 - 1.0 / 18.6).abs() < 1e-9);
    assert!(curve(&exponential, &[-1.0, -2.0], &Default::default()).is_none());
    // Kernel Smooth reaches two bandwidths past the values and has an area of 1 as a density.
    let kernel: HistogramCurve = DistributionCurve::KernelSmooth.into();
    let c = curve(&kernel, &DATA, &style(HistHeight::Density)).unwrap();
    assert!(c.points[0].0 < 2.0 && c.points.last().unwrap().0 > 95.0);
    let area: f64 = c.points.windows(2).map(|w| (w[1].0 - w[0].0) * (w[1].1 + w[0].1) / 2.0).sum();
    assert!((area - 1.0).abs() < 0.04, "{area}");
}

/// More than `MAX_BINS` bins are not drawn: the counting makes one counter per bin.
#[test]
fn a_bin_size_that_would_need_too_many_bins_draws_nothing() {
    for width in [1e-300, 1e-5] {
        let s = HistogramStyle { bin_size: Some(width), ..Default::default() };
        assert!(bars(&DATA, &s).is_none(), "{width}");
        assert!(cumulative(&DATA, &s).is_none(), "{width}");
        assert!(curve(&DistributionCurve::Normal.into(), &DATA, &s).is_none(), "{width}");
    }
}

/// A Weibull density with shape below 1 is infinite at zero: the Y range takes the highest sampled point inside
/// the bars, capped at three times the tallest bar (15 here); a curve that stays below the tallest bar adds nothing.
#[test]
fn the_range_of_a_curve_is_its_sampled_top_capped_at_three_bars() {
    let heights = bars(&DATA, &style(HistHeight::Count)).unwrap().y;
    let weibull = HistogramCurve { p1: Some(0.5), p2: Some(10.0), ..DistributionCurve::Weibull.into() };
    let steep = curve(&weibull, &DATA, &style(HistHeight::Count)).unwrap();
    assert!(steep.points.iter().any(|p| p.1 > 1000.0), "the density is huge near zero");
    assert_eq!(range_top(&steep, &heights), Some(45.0));
    let normal: HistogramCurve = DistributionCurve::Normal.into();
    let flat = curve(&normal, &DATA, &style(HistHeight::Count)).unwrap();
    let top = flat.points.iter().map(|p| p.1).fold(f64::MIN, f64::max);
    // A curve below the tallest bar (15 here) does not reach higher than the bars: it adds nothing to the range (T806).
    assert!(top < 15.0, "{top}");
    assert_eq!(range_top(&flat, &heights), None, "a curve below the bars does not change the range");
    assert_eq!(range_top(&flat, &[0.0, 0.0]), None, "no bar is tall enough to scale a range");
}

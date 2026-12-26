//! The search for starting values where one fit is not all: global fits, a fit made step by step, parameters that end on a
//! bound, and data on which the search once ended above the fit from the usual start. See `docs/spec/fitting.md`,
//! section 5.
//!
//! The files in `start_values` are random data of comparisons with the version before T749.

use argos_fit::FitReport;
use argos_fit::global::{GlobalDataset, GlobalOptions, ParamOverride, fit_global};
use argos_fit::library;
use argos_fit::nlsf::{FitFunction, FitOptions, fit};
use argos_fit::report::Weighting;

/// The columns of a file with one line of names.
fn columns(text: &str) -> Vec<Vec<f64>> {
    let rows: Vec<Vec<f64>> =
        text.lines().skip(1).map(|l| l.split(',').map(|v| v.trim().parse().unwrap()).collect()).collect();
    (0..rows[0].len()).map(|j| rows.iter().map(|r| r[j]).collect()).collect()
}

/// `f` with the values of the report typed for every parameter.
fn typed(f: &FitFunction, r: &FitReport) -> FitFunction {
    let mut f = f.clone();
    f.params.iter_mut().zip(&r.params).for_each(|(p, q)| p.initial = q.value);
    f
}

/// Three sets of a sum of two equal terms with one constant shared. Searched one by one the terms come out in another
/// order in one of them, and the stacked fit ended 7 times above the one from 1 for every parameter, without a warning.
#[test]
fn a_global_fit_is_not_above_the_one_from_the_usual_start() {
    let c = columns(include_str!("../start_values/twositebind.csv"));
    let sets: Vec<GlobalDataset> = (1..4).map(|k| GlobalDataset { x: c[0].clone(), y: c[k].clone() }).collect();
    let f = library::get("TwoSiteBind").unwrap();
    let shared = |name: &str| f.params.iter().map(|p| p.name == name).collect::<Vec<bool>>();
    let mut ones = f.clone();
    ones.params.iter_mut().for_each(|p| p.initial = 1.0);
    for name in ["k1", "k2", "Bmax1"] {
        let opts = GlobalOptions::new(shared(name));
        let now = fit_global(&f, &sets, &opts).unwrap().combined;
        let usual = fit_global(&ones, &sets, &opts).unwrap().combined;
        assert!(now.stats.rss <= usual.stats.rss * (1.0 + 1e-6), "{name}: {} above {}", now.stats.rss, usual.stats.rss);
        assert!(now.stats.rss < 0.1771, "{name}: {}", now.stats.rss);
    }
    // More than 200 points in each set: thinned for the search.
    let many: Vec<GlobalDataset> =
        sets.iter().map(|s| GlobalDataset { x: s.x.repeat(12), y: s.y.repeat(12) }).collect();
    let now = fit_global(&f, &many, &GlobalOptions::new(shared("k1"))).unwrap().combined;
    assert!(now.stats.rss < 12.0 * 0.177, "{}", now.stats.rss);
    // A shared value that is held is known to the search in every set.
    let mut opts = GlobalOptions::new(shared("k1"));
    let j = f.params.iter().position(|p| p.name == "k1").unwrap();
    opts.overrides.push(ParamOverride { dataset: 0, param: j, initial: Some(0.8), fixed: Some(true) });
    let held = fit_global(&f, &sets, &opts).unwrap();
    assert!(held.datasets.iter().all(|r| r.params[j].value == 0.8 && r.stats.r_squared > 0.99));
}

/// The button 1 Iteration leaves its values as typed ones, so the fit that goes on from there keeps the start for good.
/// After one iteration a peak upside down led here.
#[test]
fn a_fit_begun_with_one_iteration_ends_like_a_direct_one() {
    let c = columns(include_str!("../start_values/schulzflory.csv"));
    let f = library::get("SchulzFlory").unwrap();
    let direct = fit(&f, &c[0], &c[1], &FitOptions::default()).unwrap();
    for steps in [1, 2, 5] {
        let few = FitOptions { max_iterations: steps, ..FitOptions::default() };
        let first = fit(&f, &c[0], &c[1], &few).unwrap();
        let then = fit(&typed(&f, &first), &c[0], &c[1], &FitOptions::default()).unwrap();
        assert!(then.stats.rss < direct.stats.rss * (1.0 + 1e-6), "{} above {}", then.stats.rss, direct.stats.rss);
    }
}

/// A lower level of 0 lies on its bound, where the iteration stops above the smallest sum of squares (1.19500 by scipy).
#[test]
fn a_level_on_its_bound_does_not_stop_the_search() {
    let c = columns(include_str!("../start_values/slogistic4_level_0.csv"));
    let r = fit(&library::get("SLogistic4").unwrap(), &c[0], &c[1], &FitOptions::default()).unwrap();
    assert!(r.stats.rss < 1.19501, "{} {:?}", r.stats.rss, r.warnings);
}

const ON_BOUND: &str = "with a parameter on its bound the fit stopped where the sum of squares still falls";

/// Origin's iteration stops above the smallest sum of squares when a parameter comes to rest on its bound (section 6).
/// Argos does the same and says so.
#[test]
fn a_fit_that_stops_short_on_a_bound_says_so() {
    let x: Vec<f64> = (1..=30).map(|i| f64::from(i) * 0.3).collect();
    let y: Vec<f64> =
        x.iter().enumerate().map(|(i, x)| 1.5 + 4.0 * (-x / 2.0).exp() + 0.02 * (37.0 * i as f64).sin()).collect();
    let f = library::get("ExpDec1").unwrap().with_bounds("t1", None, Some(1.5));
    let short = fit(&f, &x, &y, &FitOptions::default()).unwrap();
    let held = fit(&f.clone().with_fixed("t1", 1.5), &x, &y, &FitOptions::default()).unwrap();
    assert!(short.stats.rss > 1.5 * held.stats.rss, "{} {}", short.stats.rss, held.stats.rss);
    assert!(short.warnings.iter().any(|w| w.contains(ON_BOUND)), "{:?}", short.warnings);
    // From the smallest sum of squares within the bounds there is nothing to say but that the bound was reached.
    let best = fit(&typed(&f, &held), &x, &y, &FitOptions::default()).unwrap();
    assert!(best.stats.rss <= held.stats.rss);
    assert_eq!(best.warnings, ["parameter t1 reached its upper bound"]);
}

/// The usual start was given up after 20 iterations here, though it ends 19 % below the other one after 98.
#[test]
fn the_usual_start_is_kept_while_the_other_fit_is_unsure() {
    let c = columns(include_str!("../start_values/hvl_weighted.csv"));
    let opts = FitOptions { weighting: Weighting::Statistical, ..FitOptions::default() };
    let r = fit(&library::get("HVL").unwrap(), &c[0], &c[1], &opts).unwrap();
    assert!(r.stats.rss < 0.004795, "{}", r.stats.rss);
}

/// `a x^b` on seconds since 1970 cannot follow anything but a level line. The slope of the logarithms gave an amplitude
/// beyond the range of the numbers, and the fit was refused or ended above that line.
#[test]
fn a_power_far_from_zero_is_not_above_the_level_line() {
    let f = library::get("Allometric1").unwrap();
    for (n, span) in [(15, 1.0), (40, 10.0), (80, 3.0)] {
        let x: Vec<f64> = (0..n).map(|i| 1.7e9 + span * f64::from(i) / f64::from(n - 1)).collect();
        let y: Vec<f64> = (0..n).map(|i| 2.5 * (1.0 + f64::from(i)).powf(0.6)).collect();
        let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
        assert!(r.stats.r_squared > -1e-9 && !r.warnings.is_empty(), "{n}: {} {:?}", r.stats.r_squared, r.warnings);
    }
}

/// The advice for data far from zero is wrong where all X are equal.
#[test]
fn equal_x_values_are_named_as_the_reason() {
    let y = [1.0, 2.0, 1.5, 1.2, 1.9, 1.1, 1.4, 1.6];
    for x in [3.0, 0.5] {
        let e = fit(&library::get("Gauss").unwrap(), &[x; 8], &y, &FitOptions::default()).unwrap_err().to_string();
        assert!(e.contains("all X values are equal") && !e.contains("far from zero"), "{e}");
    }
}

/// More than 200 points are thinned for the search, with half of them around the peak. Where the function does not
/// describe the data, their smallest sum of squares lies elsewhere than that of all points: the fits ended 2 % and 3 %
/// above the one from the usual start, without a warning.
#[test]
fn thinned_points_do_not_mislead_a_function_that_does_not_fit() {
    let f = library::get("BentHyperblSmp").unwrap();
    let mut ones = f.clone();
    ones.params.iter_mut().for_each(|p| p.initial = 1.0);
    for n in [300, 1000] {
        let x: Vec<f64> = (0..n).map(|i| 10.0 * f64::from(i) / f64::from(n - 1)).collect();
        let y: Vec<f64> = x
            .iter()
            .enumerate()
            .map(|(i, x)| 1.0 + 3.0 * (-(x - 4.0).powi(2)).exp() + 0.02 * (37.0 * i as f64).sin())
            .collect();
        let now = fit(&f, &x, &y, &FitOptions::default()).unwrap().stats.rss;
        let usual = fit(&ones, &x, &y, &FitOptions::default()).unwrap().stats.rss;
        assert!(now <= usual * (1.0 + 1e-6), "{n} points: {now} above {usual}");
    }
}

/// From two equal phases only rounding decides which one becomes the faster; here the fit from them ends at 0.07224, 3 %
/// above the one the version before T749 reached.
#[test]
fn two_phases_also_start_unequal() {
    let x: Vec<f64> = (0..7).map(|i| 80.0 * f64::from(i) / 6.0).collect();
    let y = [
        0.7036448464609278,
        8.993705178924477,
        10.977228208688057,
        12.763540850843171,
        13.805007505365072,
        14.29617455527022,
        14.772638788167828,
    ];
    let r = fit(&library::get("ExpAssoc").unwrap(), &x, &y, &FitOptions::default()).unwrap();
    assert!(r.stats.rss < 0.07004, "{} {:?}", r.stats.rss, r.warnings);
}

/// With every parameter held there is nothing to fit; the report is that of the curve as it is. The errors once came from
/// the singular values of a matrix without columns, which panicked.
#[test]
fn a_fit_with_every_parameter_held_reports_the_curve() {
    let x: Vec<f64> = (1..=12).map(f64::from).collect();
    let y: Vec<f64> = x.iter().map(|x| 0.5_f64.powf(*x)).collect();
    let mut f = library::get("Exp1p2").unwrap();
    f.params.iter_mut().for_each(|p| (p.initial, p.fixed) = (0.5, true));
    let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
    assert_eq!((r.params[0].value, r.params[0].std_error), (0.5, 0.0));
    assert!(r.warnings.is_empty(), "{:?}", r.warnings);
}

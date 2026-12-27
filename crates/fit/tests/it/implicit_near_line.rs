//! Circle and ellipse fits of points that lie almost on a line or on a short arc (T758). The circles are compared with
//! the root of the normal equations at 50 digits (mpmath), after a search over a grid of centres for the global minimum;
//! the ellipses with the best of 300 random starts of a separate program, which also fitted the parabola, the pair of
//! lines and the line. Origin's own answers to such data were not measured.

use argos_fit::implicit::{ImplicitFit, ImplicitFunction, ImplicitOptions, fit_implicit};
use argos_fit::{FitReport, FitStatus};

type Points = (Vec<f64>, Vec<f64>);

/// Twenty points with a fixed scatter of `noise`.
fn points(noise: f64, at: impl Fn(f64) -> (f64, f64)) -> Points {
    (0..20)
        .map(|i| {
            let (i, (x, y)) = (f64::from(i), at(f64::from(i)));
            (x + noise * (17.0 * i).sin(), y + noise * (29.0 * i).sin())
        })
        .unzip()
}

/// The line y = 1 + 2 x.
fn line() -> Points {
    points(0.05, |i| (i / 2.0, 1.0 + i))
}

/// 8.6 degrees of a circle of radius 100 about 0.
fn arc() -> Points {
    points(0.05, |i| (100.0 * (1.0 + 0.15 * i / 19.0).cos(), 100.0 * (1.0 + 0.15 * i / 19.0).sin()))
}

/// The top of an ellipse with half axes 4 and 2 about 0.
fn top() -> Points {
    points(0.01, |i| (4.0 * (1.2 + 0.7 * i / 19.0).cos(), 2.0 * (1.2 + 0.7 * i / 19.0).sin()))
}

fn fit(function: ImplicitFunction, (x, y): &Points) -> ImplicitFit {
    fit_implicit(function, x, y, &ImplicitOptions::default()).unwrap()
}

fn values(r: &FitReport) -> Vec<f64> {
    r.params.iter().map(|p| p.value).collect()
}

fn errors(r: &FitReport) -> Vec<f64> {
    r.params.iter().map(|p| p.std_error).collect()
}

fn close(got: &[f64], want: &[f64], tolerance: f64, what: &str) {
    assert_eq!(got.len(), want.len());
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= tolerance * w.abs(), "{what}: {got:?} instead of {want:?}");
    }
}

fn says(r: &FitReport, text: &str) -> bool {
    r.warnings.iter().any(|w| w.contains(text))
}

#[test]
fn a_circle_through_a_noisy_line_reaches_the_minimum_and_says_that_it_is_a_line() {
    let r = fit(ImplicitFunction::Circle, &line()).report;
    assert_eq!(r.status, FitStatus::Converged);
    close(&[r.stats.rss], &[0.026610434534763], 1e-11, "sum of squares");
    close(&values(&r), &[65919.386488213, -32972.435821259, 73706.26444097], 1e-6, "circle");
    close(&errors(&r), &[2322440.334, 1162122.476, 2596970.869], 1e-6, "errors");
    assert!(says(&r, "no significant curvature"), "{:?}", r.warnings);
}

#[test]
fn a_circle_through_a_short_arc_reaches_the_minimum() {
    for (data, value, error, rss) in [
        (
            arc(),
            [2.143812604024, 3.9357149145854, 95.520992768006],
            [3.769701387, 6.9672377, 7.910921484],
            0.021732281822968,
        ),
        (
            top(),
            [0.0030915456107305, -5.669747098601, 7.6705502433066],
            [0.01613203523, 0.32617853, 0.324242328],
            0.0010133131149485,
        ),
    ] {
        let r = fit(ImplicitFunction::Circle, &data).report;
        assert_eq!(r.status, FitStatus::Converged);
        close(&[r.stats.rss], &[rss], 1e-11, "sum of squares");
        close(&values(&r), &value, 1e-9, "circle");
        close(&errors(&r), &error, 1e-7, "errors");
        // A straight line is far worse here.
        assert!(!says(&r, "no significant curvature"), "{:?}", r.warnings);
    }
}

/// The same curves far from zero and in other units: positions move and lengths scale, nothing else.
#[test]
fn a_short_arc_goes_with_the_unit_and_the_offset() {
    for function in [ImplicitFunction::Circle, ImplicitFunction::Ellipse] {
        let base = fit(function, &arc()).report;
        for (unit, offset) in [(1e-12, 0.0), (1e12, 0.0), (1e-9, 3.0), (1.0, 1e3), (1e6, -1e3)] {
            let (x, y) = arc();
            let far = |v: Vec<f64>| v.iter().map(|v| (v + offset) * unit).collect::<Vec<f64>>();
            let r = fit(function, &(far(x), far(y))).report;
            assert_eq!(r.status, base.status);
            close(&[r.stats.rss / unit / unit], &[base.stats.rss], 1e-9, "sum of squares");
            let mut got: Vec<f64> = values(&r).iter().map(|v| v / unit).collect();
            got[0] -= offset;
            got[1] -= offset;
            close(&got, &values(&base), 1e-5, &format!("{function:?}, unit {unit}, offset {offset}"));
            let got: Vec<f64> = errors(&r).iter().map(|v| v / unit).collect();
            close(&got, &errors(&base), 1e-5, &format!("{function:?} errors, unit {unit}, offset {offset}"));
        }
    }
}

/// The search ended at sums of squares of 23.2 and 0.0085 before.
#[test]
fn an_ellipse_through_a_short_arc_reaches_the_minimum() {
    for (data, value, rss) in [
        (arc(), [8.609240, -107.519735, 124.840144, 205.760442], 0.02170464),
        (top(), [0.005587759, 1.210786595, 2.54722161, 0.78903556], 0.00099621519),
    ] {
        let r = fit(ImplicitFunction::Ellipse, &data).report;
        assert_eq!(r.status, FitStatus::Converged);
        close(&[r.stats.rss], &[rss], 1e-6, "sum of squares");
        close(&values(&r), &value, 1e-5, "ellipse");
        assert!(says(&r, "the points do not determine"), "{:?}", r.warnings);
    }
}

#[test]
fn an_ellipse_through_a_noisy_line_has_no_best_size() {
    let (x, y) = line();
    let f = fit(ImplicitFunction::Ellipse, &(x.clone(), y));
    let r = &f.report;
    assert_eq!(r.status, FitStatus::Other("no best ellipse: a parabola fits at least as well".into()));
    assert!(says(r, "grows without end"), "{:?}", r.warnings);
    // The parabola (0.0266104295) is better than the line (0.0266116952) and every ellipse.
    close(&[r.stats.rss], &[0.0266104295], 1e-7, "sum of squares");
    assert!(values(r).iter().chain(&errors(r)).all(|v| v.is_nan()), "no half-finished numbers: {:?}", r.params);
    close(&[f.distances.iter().map(|d| d * d).sum()], &[r.stats.rss], 1e-12, "distances");
    assert!(f.feet.iter().zip(&x).all(|(f, x)| (f.0 - x).abs() < 0.2));
}

/// Turned by half a turn these points are themselves, so that the line is a minimum for either side. The circle with a
/// radius of 6905 is 8e-6 of the sum of squares worse.
#[test]
fn a_circle_through_points_without_a_side_has_no_best_radius() {
    let x: Vec<f64> = (-3..=3).map(f64::from).collect();
    let y = vec![-0.1, 0.1, -0.1, 0.0, 0.1, -0.1, 0.1];
    let r = fit(ImplicitFunction::Circle, &(x, y)).report;
    assert_eq!(r.status, FitStatus::Other("no best circle: a straight line fits at least as well".into()));
    close(&[r.stats.rss], &[0.05427461632134], 1e-12, "sum of squares of the line");
    assert!(values(&r).iter().all(|v| v.is_nan()));
}

#[test]
fn points_on_a_line_lie_on_their_own_line() {
    let steps: Vec<f64> = (0..8).map(f64::from).collect();
    let slanted: Vec<f64> = steps.iter().map(|v| 0.1 * v + 1e6).collect();
    for function in [ImplicitFunction::Circle, ImplicitFunction::Ellipse] {
        for x in [vec![2.0; 8], slanted.clone()] {
            let f = fit(function, &(x.clone(), steps.clone()));
            assert!(matches!(&f.report.status, FitStatus::Other(s) if s.contains("degenerate")), "{:?}", f.report);
            assert!(f.feet.iter().zip(x.iter().zip(&steps)).all(|(f, p)| f == &(*p.0, *p.1)), "{:?}", f.feet);
            assert!(f.distances.iter().all(|d| *d == 0.0));
        }
    }
}

#[test]
fn the_corners_of_a_square_have_one_circle_and_many_ellipses() {
    let corners = (vec![0.0, 1.0, 1.0, 0.0, 0.0, 1.0], vec![0.0, 0.0, 1.0, 1.0, 0.0, 0.0]);
    let r = fit(ImplicitFunction::Circle, &corners).report;
    close(&values(&r), &[0.5, 0.5, 0.5f64.sqrt()], 1e-12, "circle");
    let r = fit(ImplicitFunction::Ellipse, &corners).report;
    assert_eq!(r.status, FitStatus::Other("the points do not determine one ellipse".into()));
}

#[test]
fn starting_values_do_not_count_missing_cells() {
    let (mut x, mut y) = top();
    let whole = ImplicitFunction::Ellipse.initial(&x, &y);
    x.push(f64::NAN);
    y.push(1.0);
    assert_eq!(ImplicitFunction::Ellipse.initial(&x, &y), whole);
}

/// Own starting values are followed to their minimum; the report says when it is not the best one.
#[test]
fn own_starting_values_that_miss_the_best_circle_are_reported() {
    let (x, y) = (vec![2.0, 2.0, 5.0, 2.0, 2.0, 2.0], vec![2.0, 0.0, 3.0, 5.0, 3.0, 4.0]);
    let from = |initial: Vec<f64>| {
        let opts = ImplicitOptions { initial, ..Default::default() };
        fit_implicit(ImplicitFunction::Circle, &x, &y, &opts).unwrap().report
    };
    let best = from(Vec::new());
    close(&values(&best), &[3.39781125, 2.40633175, 2.08866755], 1e-7, "best circle");
    let other = from(vec![-4.0, 8.0, 1.0]);
    close(&[other.stats.rss], &[6.1819366234], 1e-9, "the minimum near the starting values");
    assert!(says(&other, "automatic starting values reach a smaller sum"), "{:?}", other.warnings);
    assert!(!says(&from(vec![3.0, 2.0, 2.0]), "automatic starting values"));
}

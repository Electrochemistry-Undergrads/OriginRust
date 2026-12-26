//! Gridding methods (T789) against scipy and numpy solves of the same formulas, and their basic properties. The
//! comparison with Origin's matrices is in `crates/core/tests/it/origin_cases.rs` (suite `matrix_grid`).

use argos_calc::gridding::{Boundary, Duplicates, GridError, Method, Surface, merge_duplicates};

const POINTS: [(f64, f64, f64); 9] = [
    (0.0, 0.0, 1.0),
    (4.0, 0.5, 2.5),
    (9.0, 1.0, 0.5),
    (1.0, 5.0, 3.0),
    (5.0, 4.0, 4.0),
    (8.0, 6.0, 2.0),
    (2.0, 9.0, 1.5),
    (6.0, 8.0, 3.5),
    (10.0, 10.0, 2.2),
];
const QUERIES: [(f64, f64); 4] = [(3.0, 3.0), (7.5, 2.0), (5.0, 9.0), (9.5, 9.0)];

fn read(points: &[(f64, f64, f64)], method: Method) -> Vec<f64> {
    let mut s = Surface::new(points, method, 4).unwrap();
    QUERIES.iter().map(|&(x, y)| s.at(x, y)).collect()
}

fn close(got: &[f64], want: &[f64], tolerance: f64) {
    for (g, w) in got.iter().zip(want) {
        assert!((g - w).abs() <= tolerance, "{got:?} against {want:?}");
    }
}

#[test]
fn the_exact_thin_plate_spline_is_that_of_scipy() {
    // scipy.interpolate.RBFInterpolator(kernel="thin_plate_spline", degree=1) on the unit-square points.
    let got = read(&POINTS, Method::ThinPlateSpline { smoothing: 0.0 });
    close(&got, &[3.635285, 1.78496792, 3.08248437, 2.18073053], 1e-7);
}

#[test]
fn kriging_solves_the_published_system() {
    // numpy.linalg.solve of the system of the interp2 page with gamma = h^lambda on the unit-square points.
    let kriging = |lambda| Method::Kriging { lambda, radius: 2.0, min_points: 2, max_points: 100 };
    let got = read(&POINTS, kriging(1.0));
    close(&got, &[3.1872118230213746, 1.7078964282191809, 2.9036928673863276, 2.2373491794519103], 1e-9);
    let got = read(&POINTS, kriging(1.5));
    close(&got, &[3.452967216175405, 1.7304008830685804, 3.0043221742559023, 2.2149874220810406], 1e-9);
}

#[test]
fn the_weighted_average_uses_one_over_three_d_squared_plus_one() {
    let got = read(&POINTS, Method::WeightedAverage { radius: 2.0 });
    close(&got, &[2.4101175826635584, 2.2385841216124316, 2.4646666236157677, 2.3884629040876466], 1e-12);
}

#[test]
fn a_radius_without_points_leaves_the_cell_missing() {
    let got = read(&POINTS[..3], Method::WeightedAverage { radius: 0.05 });
    assert!(got.iter().all(|v| v.is_nan()), "{got:?}");
    let none = read(&POINTS, Method::Kriging { lambda: 1.0, radius: 0.001, min_points: 0, max_points: 100 });
    assert!(none.iter().all(|v| v.is_nan()), "{none:?}");
}

/// OriginLab's `ocmath_2d_kriging_scat`: with too few points the radius grows, the cell is not left empty.
#[test]
fn kriging_enlarges_a_radius_with_too_few_points() {
    let small = read(&POINTS, Method::Kriging { lambda: 1.0, radius: 0.001, min_points: 10, max_points: 100 });
    let all = read(&POINTS, Method::Kriging { lambda: 1.0, radius: 2.0, min_points: 2, max_points: 100 });
    close(&small, &all, 1e-12);
}

#[test]
fn exact_methods_return_the_points() {
    let methods = [
        Method::Nearest,
        Method::RENKA_CLINE,
        Method::SHEPARD,
        Method::ThinPlateSpline { smoothing: 0.0 },
        Method::Kriging { lambda: 1.0, radius: 2.0, min_points: 3, max_points: 100 },
    ];
    for m in methods {
        let mut s = Surface::new(&POINTS, m, 9).unwrap();
        for &(x, y, z) in &POINTS {
            assert!((s.at(x, y) - z).abs() < 1e-9, "{m:?} at ({x}, {y}): {}", s.at(x, y));
        }
    }
}

/// Points with a large offset and different ranges of X and Y.
fn lattice(f: impl Fn(f64, f64) -> f64) -> Vec<(f64, f64, f64)> {
    let mut v = Vec::new();
    for i in 0..40u32 {
        // A scattered but fixed set of places.
        let (a, b) = ((f64::from(i) * 0.618_033_988_7) % 1.0, (f64::from(i) * 0.754_877_666_2) % 1.0);
        let (x, y) = (1000.0 + 20.0 * a, 5.0 + 0.01 * b);
        v.push((x, y, f(x, y)));
    }
    v
}

#[test]
fn planes_and_quadratics_are_reproduced() {
    let plane = |x: f64, y: f64| 3.0 + 0.5 * (x - 1000.0) - 200.0 * (y - 5.0);
    let quad = |x: f64, y: f64| {
        let (a, b) = ((x - 1000.0) / 20.0, (y - 5.0) * 100.0);
        1.0 + a * a - 2.0 * a * b + 0.5 * b * b + b
    };
    let q = [(1004.0, 5.003), (1011.0, 5.007), (1017.0, 5.002)];
    for m in [Method::RENKA_CLINE, Method::SHEPARD, Method::ThinPlateSpline { smoothing: 0.0 }] {
        let points = lattice(plane);
        let mut s = Surface::new(&points, m, 3).unwrap();
        for &(x, y) in &q {
            assert!((s.at(x, y) - plane(x, y)).abs() < 1e-8, "{m:?}: {} {}", s.at(x, y), plane(x, y));
        }
    }
    for m in [Method::RENKA_CLINE, Method::SHEPARD] {
        let points = lattice(quad);
        let mut s = Surface::new(&points, m, 3).unwrap();
        // Renka-Cline has exact gradients but a cubic between them, which is not the quadratic.
        let tolerance = if m == Method::SHEPARD { 1e-8 } else { 0.03 };
        for &(x, y) in &q {
            assert!((s.at(x, y) - quad(x, y)).abs() < tolerance, "{m:?}: {} {}", s.at(x, y), quad(x, y));
        }
    }
}

#[test]
fn few_points_still_give_a_surface() {
    // Three points: the local fits fall back to a plane.
    let three = [(0.0, 0.0, 1.0), (1.0, 0.0, 2.0), (0.0, 1.0, 3.0)];
    for m in [Method::RENKA_CLINE, Method::SHEPARD] {
        let mut s = Surface::new(&three, m, 1).unwrap();
        assert!((s.at(0.25, 0.25) - 1.75).abs() < 1e-9, "{m:?}: {}", s.at(0.25, 0.25));
    }
}

#[test]
fn refusals_say_why() {
    let line = [(0.0, 0.0, 1.0), (1.0, 1.0, 2.0), (2.0, 2.0, 3.0)];
    assert_eq!(Surface::new(&line, Method::RENKA_CLINE, 1).err(), Some(GridError::Collinear));
    let bad = Surface::new(&POINTS, Method::Kriging { lambda: 2.0, radius: 1.0, min_points: 3, max_points: 100 }, 1);
    assert!(bad.err().unwrap().to_string().contains("between 0 and 2"));
    assert_eq!(Surface::new(&POINTS[..2], Method::SHEPARD, 1).err(), Some(GridError::TooFewPoints(3)));
}

#[test]
fn duplicates_are_merged_by_the_chosen_value() {
    let p = [(1.0, 1.0, 4.0), (2.0, 1.0, 1.0), (1.0, 1.0 + 1e-12, 10.0), (1.0, 1.0, 1.0)];
    let value = |how| merge_duplicates(&p, 1e-8, 1e-8, how)[0].2;
    assert_eq!(merge_duplicates(&p, 1e-8, 1e-8, Duplicates::Mean).len(), 2);
    assert_eq!(value(Duplicates::Mean), 5.0);
    assert_eq!(value(Duplicates::Median), 4.0);
    assert_eq!(value(Duplicates::Maximum), 10.0);
    assert_eq!(value(Duplicates::Minimum), 1.0);
    assert_eq!(value(Duplicates::Sum), 15.0);
    // Without a tolerance only equal places are joined.
    assert_eq!(merge_duplicates(&p, 0.0, 0.0, Duplicates::Mean).len(), 3);
    // x1 = -x2 is not a duplicate.
    assert_eq!(merge_duplicates(&[(-1.0, 0.0, 1.0), (1.0, 0.0, 2.0)], 1e-8, 1e-8, Duplicates::Mean).len(), 2);
}

#[test]
fn the_boundary_is_that_of_the_points() {
    let b = Boundary::new(&[(0.0, 0.0, 0.0), (10.0, 0.0, 0.0), (0.0, 1.0, 0.0)]).unwrap();
    assert!(b.holds(1.0, 0.1) && b.holds(5.0, 0.5) && b.holds(0.0, 0.0));
    assert!(!b.holds(6.0, 0.6) && !b.holds(-0.1, 0.0));
}

#[test]
fn factors_beyond_64_neighbours_are_used() {
    // A 10 x 10 lattice with a bump: the surface must depend on q above 64.
    let points: Vec<(f64, f64, f64)> = (0..100)
        .map(|i| {
            let (x, y) = ((i % 10) as f64, (i / 10) as f64 + 0.01 * (i % 3) as f64);
            (x, y, (-((x - 4.0) * (x - 4.0) + (y - 5.0) * (y - 5.0)) / 4.0).exp())
        })
        .collect();
    let at = |q| Surface::new(&points, Method::Shepard { q, w: 9 }, 1).unwrap().at(4.3, 5.2);
    assert!((at(64) - at(99)).abs() > 1e-9);
}

/// The work of Kriging is counted from the points each place really uses: a cluster with one far point passes an
/// estimate for evenly spread points but puts nearly all of them in reach of every place.
#[test]
fn kriging_on_clustered_points_is_refused_rather_than_endless() {
    let mut points: Vec<(f64, f64, f64)> = (0..2000).map(|i| ((i % 50) as f64, (i / 50) as f64, 1.0)).collect();
    points.push((1000.0, 800.0, 1.0));
    let method = Method::Kriging { lambda: 1.0, radius: 50.0, min_points: 10, max_points: 100 };
    let s = Surface::new(&points, method, 10_000).unwrap();
    let places = |n: u32| {
        (0..n * n).map(move |k| (f64::from(k % n) * 49.0 / f64::from(n), f64::from(k / n) * 39.0 / f64::from(n)))
    };
    assert_eq!(s.check_work(places(100)).err(), Some(GridError::TooMuchWork));
    assert_eq!(s.check_work(places(3)).err(), None);
}

#[test]
fn points_on_a_slanted_line_are_refused() {
    let line: Vec<(f64, f64, f64)> =
        (0..7).map(|i| (f64::from(i), 0.7 * f64::from(i) + 0.3, f64::from(i).sin())).collect();
    for m in [Method::RENKA_CLINE, Method::SHEPARD, Method::ThinPlateSpline { smoothing: 0.0 }] {
        assert_eq!(Surface::new(&line, m, 1).err(), Some(GridError::Collinear), "{m:?}");
    }
    let smooth = Method::ThinPlateSpline { smoothing: 0.5 };
    assert_eq!(Surface::new(&line, smooth, 1).err(), Some(GridError::Collinear));
}

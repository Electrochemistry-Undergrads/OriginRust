//! Formula functions and matrix operations against references computed without Argos (T748).
//! `tests/data/independent_formulas_matrices.json` holds synthetic inputs and the expected numbers
//! from mpmath 60 digits (special functions, pseudo-inverses), numpy/scipy 1.18 (matrices,
//! `scipy.ndimage`, `scipy.interpolate.griddata`, `numpy.fft.fft2`) and Python's `datetime`.
//! None of these numbers is a measurement of Origin.

use argos_calc::tricontour::TriMesh;
use argos_core::matrix::{MatrixSheet, spaced};
use argos_core::matrix_convert::xyz_to_matrix;
use argos_core::matrix_image::{EdgeFilter, ImageOp};
use argos_expr::{Expr, SimpleHost};
use serde_json::Value;

fn fixture() -> Value {
    serde_json::from_str(include_str!("data/independent_formulas_matrices.json")).unwrap()
}

/// A missing number is `null` in the fixture and NaN here.
fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(f64::NAN)
}

fn nums(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(num).collect()
}

fn ev(src: &str) -> f64 {
    Expr::parse(src).unwrap().eval(&SimpleHost::new()).unwrap()
}

/// Equal within `rel` of the expected number plus `abs`; missing only matches missing.
fn close(got: f64, want: f64, rel: f64, abs: f64) -> bool {
    (got.is_nan() && want.is_nan()) || (got - want).abs() <= rel * want.abs() + abs
}

fn report(bad: Vec<String>) {
    assert!(bad.is_empty(), "{} differ:\n{}", bad.len(), bad.join("\n"));
}

fn special(names: &[&str], rel: f64, abs: f64) {
    let fx = fixture();
    let mut bad = Vec::new();
    for case in fx["special"].as_array().unwrap() {
        if !names.contains(&case["fn"].as_str().unwrap()) {
            continue;
        }
        let src = case["expr"].as_str().unwrap();
        let (got, want) = (ev(src), num(&case["want"]));
        if !close(got, want, rel, abs) {
            bad.push(format!("{src}: {got:e}, mpmath {want:e}, rel {:e}", (got / want - 1.0).abs()));
        }
    }
    report(bad);
}

#[test]
fn erf_and_erfc_into_the_tails_mpmath() {
    // Relative 3e-13: erfc(x) for x near 26 has a condition number of 2x^2, about 1400.
    special(&["erf", "erfc"], 3e-13, 0.0);
}

#[test]
fn gamma_mpmath() {
    special(&["gamma"], 1e-12, 0.0);
}

/// Next to a pole the reflection formula must reduce the argument before taking `sin(pi x)`.
/// Cross-checked with scipy.special.gamma and C's `tgamma`.
#[test]
fn gamma_next_to_a_negative_integer_mpmath() {
    special(&["gamma_pole"], 1e-13, 0.0);
}

#[test]
fn lgamma_mpmath() {
    // Absolute 1e-14 for the zeros at 1, 2 and on the negative axis.
    special(&["lgamma"], 1e-12, 1e-14);
}

#[test]
fn beta_mpmath() {
    special(&["beta"], 1e-11, 0.0);
}

/// `beta(a, b)` with one large argument: the difference of two large log gammas must not be
/// taken. `beta(a, 2)` is `1 / (a (a + 1))` exactly, which checks mpmath.
#[test]
fn beta_with_a_large_argument_mpmath() {
    special(&["beta_large"], 1e-11, 0.0);
}

/// At 1e8 and 1e15 the phase `x - pi/4` cannot be formed in one double; C's `j0` and `j1`
/// (glibc) agree with mpmath here. Tolerance: 1e-9 of the amplitude `sqrt(2 / (pi x))`.
#[test]
fn bessel_at_very_large_arguments_mpmath() {
    let mut bad = Vec::new();
    for case in fixture()["special"].as_array().unwrap() {
        if case["fn"] == "bessel_large" {
            let src = case["expr"].as_str().unwrap();
            let x: f64 = src[3..src.len() - 1].parse().unwrap();
            let amplitude = (2.0 / (std::f64::consts::PI * x)).sqrt();
            let (got, want) = (ev(src), num(&case["want"]));
            if !close(got, want, 0.0, 1e-9 * amplitude) {
                bad.push(format!("{src}: {got:e}, mpmath {want:e}"));
            }
        }
    }
    report(bad);
}

#[test]
fn bessel_j0_j1_mpmath() {
    // Absolute 1e-14: the zeros, and the phase rounding up to x = 1e5.
    special(&["j0", "j1"], 1e-13, 1e-14);
}

#[test]
fn rounding_halves_negatives_and_remainders_by_hand() {
    let fx = fixture();
    let mut bad = Vec::new();
    for case in fx["rounding"].as_array().unwrap() {
        let src = case[0].as_str().unwrap();
        let (got, want) = (ev(src), num(&case[1]));
        if !close(got, want, 2.3e-16, 0.0) {
            bad.push(format!("{src}: {got:?}, want {want:?}"));
        }
    }
    report(bad);
}

#[test]
fn date_parts_over_the_whole_calendar_python_datetime() {
    let mut bad = Vec::new();
    for case in fixture()["dates"].as_array().unwrap() {
        let v = nums(case);
        let date = format!("date({}, {}, {})", v[0], v[1], v[2]);
        if ev(&date) != v[3] {
            bad.push(format!("{date}: {}, want {}", ev(&date), v[3]));
        }
        for (part, want) in [("year", v[0]), ("month", v[1]), ("day", v[2]), ("weekday", v[4])] {
            let src = format!("{part}({date})");
            if ev(&src) != want {
                bad.push(format!("{src}: {}, want {want}", ev(&src)));
            }
        }
    }
    report(bad);
}

#[test]
fn time_parts_of_a_date_and_time_by_hand() {
    let mut bad = Vec::new();
    for case in fixture()["times"].as_array().unwrap() {
        let v = nums(case);
        let t = format!("date({}, {}, {}) + time({}, {}, {})", v[0], v[1], v[2], v[3], v[4], v[5]);
        let got = [("hour", v[3]), ("minute", v[4]), ("second", v[5]), ("day", v[2])];
        for (part, want) in got {
            let g = ev(&format!("{part}({t})"));
            // A date number of 5e6 holds a time to about 40 microseconds; parts are in milliseconds.
            if (g - want).abs() > 1e-9 {
                bad.push(format!("{part}({t}): {g}, want {want}"));
            }
        }
    }
    report(bad);
}

#[test]
fn column_statistics_skip_gaps_and_survive_large_offsets_numpy() {
    let fx = &fixture()["columns"];
    let (a, b) = (nums(&fx["a"]), nums(&fx["b"]));
    let host = SimpleHost::new().short("A", &a).short("B", &b);
    let mut bad = Vec::new();
    for case in fx["scalar"].as_array().unwrap() {
        let src = case[0].as_str().unwrap();
        let got = Expr::parse(src).unwrap().eval(&host).unwrap();
        if !close(got, num(&case[1]), 1e-12, 0.0) {
            bad.push(format!("{src}: {got}, numpy {}", case[1]));
        }
    }
    // scipy.stats.rankdata (average ranks) of the values that are there.
    let rank = Expr::parse("rank(col(B))").unwrap().eval_rows(&host, b.len()).unwrap();
    if !rank.iter().zip(nums(&fx["rank"])).all(|(&g, w)| close(g, w, 0.0, 0.0)) {
        bad.push(format!("rank: {rank:?}"));
    }
    report(bad);
}

fn sheet(m: &Value) -> MatrixSheet {
    let (r, c) = (m["r"].as_u64().unwrap() as usize, m["c"].as_u64().unwrap() as usize);
    MatrixSheet::from_values("m", 1, r, c, nums(&m["v"]), (1.0, c as f64), (1.0, r as f64)).unwrap()
}

/// Cell by cell within `rel` of the value plus `abs`; adds at most one line per matrix to `bad`.
fn same(bad: &mut Vec<String>, what: &str, got: &MatrixSheet, want: &Value, rel: f64, abs: f64) {
    let w = nums(&want["v"]);
    let (r, c) = (want["r"].as_u64().unwrap() as usize, want["c"].as_u64().unwrap() as usize);
    if (got.rows, got.cols) != (r, c) {
        bad.push(format!("{what}: size {} x {}, want {r} x {c}", got.rows, got.cols));
        return;
    }
    let off: Vec<usize> = (0..w.len()).filter(|&k| !close(got.values()[k], w[k], rel, abs)).collect();
    if let Some(&k) = off.first() {
        bad.push(format!(
            "{what}: {} of {} cells, first row {} column {}: {} want {}",
            off.len(),
            w.len(),
            k / c,
            k % c,
            got.values()[k],
            w[k]
        ));
    }
}

#[test]
fn inverse_and_pseudoinverse_mpmath_and_numpy() {
    let mut bad = Vec::new();
    for case in fixture()["inverse"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let tol = num(&case["tol"]);
        let (got, _) = sheet(&case["a"]).inverse().unwrap();
        // Relative to the largest expected element: small elements carry the same rounding.
        let big = nums(&case["want"]["v"]).iter().fold(0.0f64, |m, v| m.max(v.abs()));
        same(&mut bad, name, &got, &case["want"], 0.0, tol * big);
    }
    report(bad);
}

#[test]
fn expand_and_shrink_scipy_map_coordinates() {
    let ops = &fixture()["ops"];
    let a = sheet(&ops["base"]);
    let mut bad = Vec::new();
    same(&mut bad, "expand 3 x 2", &a.expand(3, 2).unwrap(), &ops["expand_3x2"], 1e-13, 1e-12);
    same(&mut bad, "shrink 2 x 3", &a.shrink(2, 3).unwrap(), &ops["shrink_2x3"], 1e-13, 1e-12);
    report(bad);
}

/// Bilinear interpolation gives a node that falls on an old cell that cell's value, whatever its
/// neighbours hold: the spec says the first and last column and row stay where they are.
#[test]
fn expand_keeps_the_corner_cells_next_to_a_missing_one() {
    let v = vec![1.0, f64::NAN, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
    let a = MatrixSheet::from_values("m", 1, 3, 3, v, (1.0, 3.0), (1.0, 3.0)).unwrap();
    let e = a.expand(2, 2).unwrap();
    let got = [e.value(0, 0), e.value(0, 5), e.value(5, 0), e.value(5, 5)];
    assert_eq!(got, [1.0, 3.0, 7.0, 9.0], "corners after expand: {:?}", e.values());
}

/// The same by Resize > Bilinear: new cell (0, 0) sits exactly on old cell (0, 0), so the missing
/// cell beside it has no weight there; (1, 0) of 5 x 5 is halfway between 1 and 4.
#[test]
fn bilinear_resize_ignores_a_missing_cell_of_zero_weight() {
    let v = vec![1.0, f64::NAN, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
    let a = MatrixSheet::from_values("m", 1, 3, 3, v, (1.0, 3.0), (1.0, 3.0)).unwrap();
    let e = ImageOp::Resize { rows: 5, cols: 5, bilinear: true }.apply(&a).unwrap();
    assert_eq!([e.value(0, 0), e.value(1, 0)], [1.0, 2.5], "resized: {:?}", e.values());
}

#[test]
fn image_filters_and_adjustments_scipy_ndimage() {
    let ops = &fixture()["ops"];
    let a = sheet(&ops["base"]);
    let mut list = vec![
        ("smooth", ImageOp::Smooth),
        ("sharpen", ImageOp::Sharpen),
        ("median2", ImageOp::Median(2)),
        ("median3", ImageOp::Median(3)),
        ("median4", ImageOp::Median(4)),
        ("median7", ImageOp::Median(7)),
        ("brightness", ImageOp::Brightness(-30.0)),
        ("contrast", ImageOp::Contrast(1.7)),
        ("gamma", ImageOp::Gamma(2.2)),
        ("levels", ImageOp::Levels { input: (-20.0, 30.0), output: (200.0, 10.0) }),
        ("resize_nearest", ImageOp::Resize { rows: 7, cols: 3, bilinear: false }),
        ("resize_bilinear", ImageOp::Resize { rows: 7, cols: 3, bilinear: true }),
    ];
    for (name, filter) in [
        ("edge_sobel_h", EdgeFilter::SobelHorizontal),
        ("edge_sobel_v", EdgeFilter::SobelVertical),
        ("edge_sobel_b", EdgeFilter::SobelBoth),
        ("edge_prewitt_h", EdgeFilter::PrewittHorizontal),
        ("edge_prewitt_v", EdgeFilter::PrewittVertical),
        ("edge_prewitt_b", EdgeFilter::PrewittBoth),
    ] {
        // Thresholds lie halfway between two neighbouring responses, so no cell is on the edge.
        list.push((name, ImageOp::EdgeDetection { filter, threshold: num(&ops[name]["t"]) }));
    }
    let mut bad = Vec::new();
    for (name, op) in list {
        same(&mut bad, name, &op.apply(&a).unwrap(), &ops[name], 1e-13, 1e-12);
    }
    report(bad);
}

#[test]
fn fft2_numpy() {
    let fx = &fixture()["fft"];
    let a = sheet(&fx["a"]);
    let (re, im) = argos_calc::fft2::fft2(a.values(), &[], a.rows, a.cols, false);
    let mut bad = Vec::new();
    for (name, got, want) in [("real", re, &fx["re"]), ("imaginary", im, &fx["im"])] {
        let m = MatrixSheet::from_values(name, 2, a.rows, a.cols, got, (1.0, 2.0), (1.0, 2.0)).unwrap();
        same(&mut bad, name, &m, want, 0.0, 1e-9);
    }
    report(bad);
}

#[test]
fn regular_xyz_keeps_a_plane_and_leaves_the_gap_missing_by_hand() {
    let fx = &fixture()["xyz"];
    let pts: Vec<Vec<f64>> = fx["pts"].as_array().unwrap().iter().map(nums).collect();
    let col = |k: usize| pts.iter().map(|p| p[k]).collect::<Vec<_>>();
    let m = xyz_to_matrix(&col(0), &col(1), &col(2), "m").unwrap();
    assert_eq!([m.x_from, m.x_to, m.y_from, m.y_to], [-2.0, 2.0, 1e6, 1e6 + 1.0]);
    let mut bad = Vec::new();
    same(&mut bad, "plane", &m, &fx["want"], 0.0, 1e-9);
    report(bad);
}

#[test]
fn scattered_gridding_matches_scipy_griddata_linear() {
    let mut bad = Vec::new();
    for case in fixture()["scatter"].as_array().unwrap() {
        let (c, r) = (case["c"].as_u64().unwrap() as usize, case["r"].as_u64().unwrap() as usize);
        let (x, y) = (nums(&case["x"]), nums(&case["y"]));
        let mesh = TriMesh::new(&x, &y, &nums(&case["z"])).unwrap();
        let range = |v: &[f64]| v.iter().fold((f64::MAX, f64::MIN), |r, &a| (r.0.min(a), r.1.max(a)));
        let ((x1, x2), (y1, y2)) = (range(&x), range(&y));
        let reader = mesh.reader();
        let got: Vec<f64> = (0..c * r)
            .map(|k| reader.at((spaced(x1, x2, k % c, c), spaced(y1, y2, k / c, r))).unwrap_or(f64::NAN))
            .collect();
        let w = nums(&case["want"]["v"]);
        let tol = num(&case["tol"]);
        // Nodes on the hull itself may fall either way by rounding: allow those on the grid border.
        let border = |k: usize| k < c || k >= c * (r - 1) || k.is_multiple_of(c) || k % c == c - 1;
        let off: Vec<usize> = (0..w.len())
            .filter(|&k| !close(got[k], w[k], 0.0, tol))
            .filter(|&k| !(border(k) && (w[k].is_nan() || got[k].is_nan())))
            .collect();
        if let Some(&k) = off.first() {
            let missing = off.iter().filter(|&&k| got[k].is_nan()).count();
            bad.push(format!(
                "{}: {} of {} nodes differ ({missing} missing only in Argos), first {k}: {} want {}",
                case["name"],
                off.len(),
                w.len(),
                got[k],
                w[k]
            ));
        }
    }
    report(bad);
}

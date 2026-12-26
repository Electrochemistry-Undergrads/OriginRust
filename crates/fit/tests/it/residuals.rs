//! The residual analysis of fits against statsmodels (`tools/fit-residuals-ref.py`, `data/residuals_ref.json`).

use argos_fit::global::{GlobalDataset, GlobalOptions, fit_global};
use argos_fit::library;
use argos_fit::linear::{LinearOptions, PolyOptions, fit_linear_with_curve, fit_polynomial_with_curve};
use argos_fit::multi::{MultiOptions, fit_multiple};
use argos_fit::nlsf::{FitFunction, FitOptions, fit};
use argos_fit::report::{FitReport, Weighting};
use argos_fit::residuals::{
    Analysis, FitPoints, analyse, function_points, global_points, lack_of_fit, normal_plot, outliers, point_weights,
};
use serde_json::Value;

struct Reference(Value);

impl Reference {
    fn read() -> Self {
        let t = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/residuals_ref.json")).unwrap();
        Reference(serde_json::from_str(&t).unwrap())
    }
    fn list(&self, name: &str) -> Vec<f64> {
        numbers(&self.0[name])
    }
    /// Compares every list of a case; `at` is the first row of the case that `a` holds.
    #[track_caller]
    fn check(&self, case: &str, a: &Analysis, at: usize, tol: f64) {
        for (name, got) in [
            ("residual", &a.regular),
            ("leverage", &a.leverage),
            ("standardized", &a.standardized),
            ("studentized", &a.studentized),
            ("deleted", &a.deleted),
            ("cook", &a.cook),
            ("atkinson", &a.atkinson),
        ] {
            let want = numbers(&self.0["cases"][case][name]);
            for (i, (g, w)) in got.iter().zip(&want[at..]).enumerate() {
                assert!((g - w).abs() <= tol * w.abs().max(0.1), "{case} {name}[{i}]: got {g}, reference {w}");
            }
        }
    }
    #[track_caller]
    fn check_lack(&self, case: &str, x: &[f64], y: &[f64], r: &FitReport, points: &FitPoints) {
        let l = lack_of_fit(&[x], y, &r.fitted, &points.weights, points.free).unwrap();
        let want = &self.0["lack_of_fit"][case];
        assert_eq!(l.lack_df as f64, want["lack_df"].as_f64().unwrap(), "{case}");
        assert_eq!(l.pure_df as f64, want["pure_df"].as_f64().unwrap(), "{case}");
        assert_eq!(l.error_df, r.stats.dof, "{case}");
        for (name, got) in [("lack_ss", l.lack_ss), ("pure_ss", l.pure_ss), ("f", l.f_value), ("prob", l.prob_f)] {
            let want = want[name].as_f64().unwrap();
            assert!((got - want).abs() <= 1e-9 * want.abs(), "{case} {name}: got {got}, reference {want}");
        }
        assert!((l.error_ss - r.stats.rss).abs() <= 1e-12 * r.stats.rss, "{case}: {} {}", l.error_ss, r.stats.rss);
    }
}

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect()
}

fn line(x: &[f64], y: &[f64], opts: &LinearOptions) -> (FitReport, FitPoints) {
    let (r, curve) = fit_linear_with_curve(x, y, opts).unwrap();
    let points = curve.points(x, point_weights(&opts.weighting, y, &r.fitted));
    (r, points)
}

#[test]
fn straight_lines_and_parabolas_match_statsmodels() {
    let f = Reference::read();
    let (x, y) = (f.list("x"), f.list("y"));
    let fixed = LinearOptions { fix_intercept: Some(1.25), ..Default::default() };
    let weighted = LinearOptions { weighting: Weighting::Direct(f.list("w")), ..Default::default() };
    for (case, opts) in
        [("line", LinearOptions::default()), ("line_fixed_intercept", fixed), ("line_weighted", weighted)]
    {
        let (r, points) = line(&x, &y, &opts);
        f.check(case, &analyse(&r, &y, &points), 0, 1e-11);
        f.check_lack(case, &x, &y, &r, &points);
    }
    let (r, curve) = fit_polynomial_with_curve(&x, &y, 2, &PolyOptions::default()).unwrap();
    let points = curve.points(&x, point_weights(&Weighting::None, &y, &r.fitted));
    f.check("parabola", &analyse(&r, &y, &points), 0, 1e-11);
    f.check_lack("parabola", &x, &y, &r, &points);
}

#[test]
fn a_far_origin_and_another_scale_do_not_change_the_analysis() {
    let f = Reference::read();
    let (x, y) = (f.list("x"), f.list("y"));
    // Times in seconds since 1970, and values of 1e-12.
    let far: Vec<f64> = x.iter().map(|v| 1.7e9 + v).collect();
    let (r, points) = line(&far, &y, &LinearOptions::default());
    f.check("line_far", &analyse(&r, &y, &points), 0, 1e-6);
    let small: Vec<f64> = y.iter().map(|v| v * 1e-12).collect();
    let (r, points) = line(&x, &small, &LinearOptions::default());
    let mut a = analyse(&r, &small, &points);
    a.regular.iter_mut().for_each(|v| *v *= 1e12);
    f.check("line", &a, 0, 1e-10);
}

#[test]
fn left_out_points_have_no_values_and_do_not_disturb_the_others() {
    let f = Reference::read();
    let (mut x, mut y) = (f.list("x"), f.list("y"));
    x.insert(3, f64::NAN);
    y.insert(3, 4.0);
    x.insert(0, 1.0);
    y.insert(0, f64::NAN);
    let (r, points) = line(&x, &y, &LinearOptions::default());
    let mut a = analyse(&r, &y, &points);
    for list in [&mut a.regular, &mut a.leverage, &mut a.standardized, &mut a.studentized, &mut a.deleted] {
        assert!(list[0].is_nan() && list[4].is_nan());
    }
    for l in [
        &mut a.regular,
        &mut a.leverage,
        &mut a.standardized,
        &mut a.studentized,
        &mut a.deleted,
        &mut a.cook,
        &mut a.atkinson,
    ] {
        l.remove(4);
        l.remove(0);
    }
    f.check("line", &a, 0, 1e-11);
}

#[test]
fn multiple_regression_matches_statsmodels() {
    let f = Reference::read();
    let (x, y, z) = (f.list("x"), f.list("y"), f.list("z"));
    let xs = vec![x, z];
    for (case, fix) in [("two_variables", None), ("two_variables_fixed_intercept", Some(1.25))] {
        let opts = MultiOptions { fix_intercept: fix, ..Default::default() };
        let r = fit_multiple(&xs, &[], &y, &opts).unwrap();
        let points = argos_fit::multi::points(&xs, &opts, &r);
        f.check(case, &analyse(&r, &y, &points), 0, 1e-11);
    }
}

#[test]
fn nonlinear_and_global_fits_match_the_analytic_derivatives() {
    let f = Reference::read();
    let (x, y, y2) = (f.list("xe"), f.list("ye"), f.list("ye2"));
    let func = FitFunction::from_formula("decay", "y0 + A*exp(-x/t)", &["y0", "A", "t"]).unwrap();
    // Tighter than the default, so that the parameters agree with scipy's.
    let r = fit(&func, &x, &y, &FitOptions { tolerance: 1e-15, ..Default::default() }).unwrap();
    let points = function_points(&func, &r, &x, point_weights(&Weighting::None, &y, &r.fitted));
    assert_eq!(points.free, 3);
    f.check("decay", &analyse(&r, &y, &points), 0, 1e-7);
    // The sum of the leverages is the number of parameters.
    assert!((points.leverage.iter().sum::<f64>() - 3.0).abs() < 1e-12);

    let sets = [GlobalDataset { x: x.clone(), y: y.clone() }, GlobalDataset { x: x.clone(), y: y2.clone() }];
    let shared = vec![false, false, true];
    let opts = GlobalOptions { tolerance: 1e-15, ..GlobalOptions::new(shared.clone()) };
    let g = fit_global(&func, &sets, &opts).unwrap();
    let w = vec![vec![1.0; x.len()]; 2];
    let points = global_points(&func, &g.datasets, &sets, &w, &shared);
    assert_eq!(points[0].free, 5);
    f.check("two_decays_shared_t", &analyse(&g.datasets[0], &y, &points[0]), 0, 1e-7);
    f.check("two_decays_shared_t", &analyse(&g.datasets[1], &y2, &points[1]), x.len(), 1e-7);
}

/// Years on the X axis: the powers of X differ in a part of 1e-8 only, and still every parameter counts.
#[test]
fn polynomials_far_from_zero_keep_every_parameter() {
    let f = Reference::read();
    let (x, y) = (f.list("xf"), f.list("yf"));
    let every = |points: &FitPoints, free: usize| {
        assert_eq!((points.free, points.rank), (free, free));
        let sum = points.leverage.iter().sum::<f64>();
        assert!((sum - free as f64).abs() < 1e-9, "{sum}");
    };
    let (r, curve) = fit_polynomial_with_curve(&x, &y, 3, &PolyOptions::default()).unwrap();
    let points = curve.points(&x, vec![1.0; x.len()]);
    every(&points, 4);
    f.check("cubic_far", &analyse(&r, &y, &points), 0, 1e-10);
    let fixed = PolyOptions { fix_intercept: Some(0.0), ..Default::default() };
    let (r, curve) = fit_polynomial_with_curve(&x, &y, 4, &fixed).unwrap();
    let points = curve.points(&x, vec![1.0; x.len()]);
    every(&points, 4);
    f.check("quartic_far_fixed_intercept", &analyse(&r, &y, &points), 0, 1e-5);
    // The same cubic by iteration, with numeric derivatives.
    let func = library::get("Cubic").unwrap();
    let r = fit(&func, &x, &y, &FitOptions::default()).unwrap();
    let points = function_points(&func, &r, &x, vec![1.0; x.len()]);
    every(&points, 4);
    let a = analyse(&r, &y, &points);
    f.check("cubic_far", &a, 0, 1e-5);
    assert_eq!(outliers(&a), [14]);
    // A quartic, whose smallest direction is 1e-10 of the largest.
    let x: Vec<f64> = (1990..2020).map(f64::from).collect();
    let y: Vec<f64> = x.iter().map(|v| 3.0 + 0.1 * (v - 1990.0) + 0.5 * (1.7 * v).sin()).collect();
    let func = library::get("Poly4").unwrap();
    let r = fit(&func, &x, &y, &FitOptions::default()).unwrap();
    every(&function_points(&func, &r, &x, vec![1.0; x.len()]), 5);
}

#[test]
fn nearly_equal_variables_keep_every_parameter() {
    let f = Reference::read();
    let y = f.list("yf");
    let xs = vec![f.list("xf"), f.list("zf")];
    let r = fit_multiple(&xs, &[], &y, &MultiOptions::default()).unwrap();
    let points = argos_fit::multi::points(&xs, &MultiOptions::default(), &r);
    assert_eq!((points.free, points.rank), (3, 3));
    f.check("nearly_equal_variables", &analyse(&r, &y, &points), 0, 1e-5);
}

#[test]
fn a_superfluous_parameter_leaves_the_leverages_empty_and_says_why() {
    let f = Reference::read();
    let (x, y) = (f.list("x"), f.list("y"));
    let func = library::get("Line").unwrap();
    let r = fit(&func, &x, &y, &FitOptions::default()).unwrap();
    let points = function_points(&func, &r, &x, vec![1.0; x.len()]);
    f.check("line", &analyse(&r, &y, &points), 0, 1e-6);
    // Two offsets, and a column without any effect.
    let columns = [vec![1.0; x.len()], x.clone(), vec![3.0; x.len()], vec![0.0; x.len()]];
    let (h, rank) = argos_fit::residuals::leverages(&columns, &vec![1.0; x.len()], 0.0);
    assert!(rank == 2 && h.iter().all(|v| v.is_nan()), "{h:?}");
    let func = FitFunction::from_formula("two offsets", "a + b + c*x", &["a", "b", "c"]).unwrap();
    let r = fit(&func, &x, &y, &FitOptions::default()).unwrap();
    let points = function_points(&func, &r, &x, vec![1.0; x.len()]);
    assert_eq!((points.free, points.rank), (3, 2));
    let a = analyse(&r, &y, &points);
    assert!(a.leverage.iter().chain(&a.studentized).chain(&a.cook).all(|v| v.is_nan()));
    assert!(a.standardized.iter().all(|v| v.is_finite()) && a.note.unwrap().contains("depend on each other"));
}

#[test]
fn undefined_values_stay_empty_and_say_why() {
    let x: Vec<f64> = (0..6).map(f64::from).collect();
    // A perfect line: the residuals are rounding.
    let y: Vec<f64> = x.iter().map(|v| 0.1 + 0.3 * v).collect();
    let (r, points) = line(&x, &y, &LinearOptions::default());
    let a = analyse(&r, &y, &points);
    assert!(a.standardized.iter().chain(&a.studentized).chain(&a.deleted).chain(&a.cook).all(|v| v.is_nan()));
    assert!(a.leverage.iter().all(|v| v.is_finite()) && a.note.unwrap().contains("only rounding"));
    // The same for values that do not vary, whose sum of squares the fit sets to 0.
    let y = [5.0; 6];
    let (r, points) = line(&x, &y, &LinearOptions::default());
    let a = analyse(&r, &y, &points);
    assert!(a.standardized.iter().all(|v| v.is_nan()) && a.note.unwrap().contains("only rounding"));
    // No degrees of freedom.
    let (r, points) = line(&[1.0, 2.0], &[1.0, 5.0], &LinearOptions::default());
    let a = analyse(&r, &[1.0, 5.0], &points);
    assert!(a.studentized[0].is_nan() && a.note.unwrap().contains("degrees of freedom"));
    // One degree of freedom: without a point none is left, so there is no deleted residual.
    let y = [1.0, 2.0, 2.5];
    let (r, points) = line(&x[..3], &y, &LinearOptions::default());
    let a = analyse(&r, &y, &points);
    assert!(a.studentized[0].is_finite() && a.deleted.iter().all(|v| v.is_nan()));
    // The last point alone fixes the slope: the line goes through it whatever its value.
    let (x, y) = ([1.0, 1.0, 1.0, 4.0], [2.0, 2.5, 2.2, 9.0]);
    let (r, points) = line(&x, &y, &LinearOptions::default());
    let a = analyse(&r, &y, &points);
    assert!((a.leverage[3] - 1.0).abs() < 1e-12 && a.studentized[3].is_nan() && a.studentized[1].is_finite());
    assert!(a.cook[3].is_nan() && a.note.is_none());
    // The other points lie on a line: without the odd one no scatter is left.
    let (x, y) = ([0.0, 1.0, 2.0, 3.0, 4.0], [0.0, 1.0, 5.0, 3.0, 4.0]);
    let (r, points) = line(&x, &y, &LinearOptions::default());
    let a = analyse(&r, &y, &points);
    assert!(a.deleted[2].is_nan() && a.studentized[2].is_finite() && a.deleted[1].is_finite(), "{a:?}");
}

#[test]
fn outliers_are_beyond_two_studentized_residuals() {
    let x: Vec<f64> = (0..10).map(f64::from).collect();
    let mut y: Vec<f64> = x.iter().map(|v| 1.0 + 0.5 * v + 0.05 * (v * 2.3).sin()).collect();
    y[4] += 2.0;
    let (r, points) = line(&x, &y, &LinearOptions::default());
    let a = analyse(&r, &y, &points);
    assert_eq!(outliers(&a), [4]);
    assert!(a.deleted[4] > a.studentized[4] && a.studentized[4] > a.standardized[4]);
}

#[test]
fn a_lack_of_fit_test_that_cannot_be_made_says_why() {
    let w = [1.0; 5];
    let why = |x: &[f64], y: &[f64], free| lack_of_fit(&[x], y, &[0.0; 5], &w, free).unwrap_err();
    assert!(why(&[1.0, 2.0, 3.0, 4.0, 5.0], &w, 2).contains("no X value occurs more than once"));
    assert!(why(&[1.0, 1.0, 2.0, 2.0, 2.0], &w, 2).contains("2 X values, 2 parameters"));
    assert!(why(&[1.0, 1.0, 2.0, 2.0, 3.0], &[1.0, 1.0, 4.0, 4.0, 6.0], 2).contains("all equal"));
    // Two variables: only equal pairs are repeats, and -0 is 0.
    let (a, b) = ([0.0, -0.0, 1.0, 1.0, 2.0], [1.0, 1.0, 1.0, 2.0, 2.0]);
    let l = lack_of_fit(&[&a, &b], &[1.0, 2.0, 3.0, 4.0, 5.0], &[0.0; 5], &w, 3).unwrap();
    assert_eq!((l.distinct, l.lack_df, l.pure_df, l.pure_ss), (4, 1, 1, 0.5));
}

/// Means that lie on the line but for rounding: the sum of squares is 0 and not 4e-25.
#[test]
fn a_lack_of_fit_that_is_only_rounding_is_zero() {
    let x = [1.0, 1.0, 2.0, 2.0, 3.0, 3.0, 4.0, 4.0];
    for offset in [0.0, 1000.0, 1e6] {
        let y = [0.9, 1.1, 1.8, 2.2, 2.7, 3.3, 3.9, 4.1].map(|v| v + offset);
        let (r, points) = line(&x, &y, &LinearOptions::default());
        let l = lack_of_fit(&[&x], &y, &r.fitted, &points.weights, points.free).unwrap();
        assert_eq!((l.lack_ss, l.lack_ms, l.f_value, l.prob_f), (0.0, 0.0, 0.0, 1.0), "offset {offset}");
        assert!((l.pure_ss - 0.3).abs() < 1e-8);
    }
}

#[test]
fn normal_plot_uses_bloms_percentiles_of_the_ordered_residuals() {
    let p = normal_plot(&[3.0, f64::NAN, -1.0, 2.0]);
    assert_eq!(p.ordered, [-1.0, 2.0, 3.0]);
    for (got, i) in p.percent.iter().zip([1.0, 2.0, 3.0]) {
        assert!((got - 100.0 * (i - 0.375) / 3.25).abs() < 1e-12);
    }
}

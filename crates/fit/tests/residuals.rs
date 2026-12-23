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

#[test]
fn too_many_parameters_still_have_leverages() {
    // Two offsets: one of them adds nothing to the design.
    let f = Reference::read();
    let (x, y) = (f.list("x"), f.list("y"));
    let func = library::get("Line").unwrap();
    let r = fit(&func, &x, &y, &FitOptions::default()).unwrap();
    let points = function_points(&func, &r, &x, vec![1.0; x.len()]);
    f.check("line", &analyse(&r, &y, &points), 0, 1e-6);
    let columns = [vec![1.0; x.len()], x.clone(), vec![3.0; x.len()], vec![0.0; x.len()]];
    let h = argos_fit::residuals::leverages(&columns, &vec![1.0; x.len()]);
    assert!((h.iter().sum::<f64>() - 2.0).abs() < 1e-12, "{h:?}");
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

#[test]
fn normal_plot_uses_bloms_percentiles_of_the_ordered_residuals() {
    let p = normal_plot(&[3.0, f64::NAN, -1.0, 2.0]);
    assert_eq!(p.ordered, [-1.0, 2.0, 3.0]);
    for (got, i) in p.percent.iter().zip([1.0, 2.0, 3.0]) {
        assert!((got - 100.0 * (i - 0.375) / 3.25).abs() < 1e-12);
    }
}

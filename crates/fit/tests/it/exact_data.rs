//! Points on the fitted curve and constant y (T762): no standard error, t, F or R-square is made of rounding. Origin gives
//! errors of exactly 0 and r = 1 on a perfect line (`docs/spec/fitting-linear.md`, "Exact data"). A small spread on a
//! high level is a real one; its numbers come from `tools/rounding-ref.py` (statsmodels).

use argos_fit::compare::{ModelSummary, Verdict, compare, rank};
use argos_fit::compare_data::compare_datasets;
use argos_fit::implicit::{ImplicitFunction, ImplicitOptions, fit_implicit};
use argos_fit::linear::{LinearOptions, PolyOptions, fit_linear, fit_polynomial};
use argos_fit::multi::{MultiOptions, fit_multiple};
use argos_fit::nlsf::{FitFunction, FitOptions, fit};
use argos_fit::rout::rout;
use argos_fit::subset::best_subsets;
use argos_fit::xerr::{XErrMethod, XErrOptions, fit_linear_xerr};
use argos_fit::{FitReport, Parameter};

const V: [f64; 10] = [3.0, 1.0, 4.0, 1.0, 5.0, 9.0, 2.0, 6.0, 5.0, 3.0];
const W: [f64; 10] = [2.0, 7.0, 1.0, 8.0, 2.0, 8.0, 1.0, 8.0, 2.0, 8.0];
const Z: [f64; 10] = [1.0, 2.0, 2.0, 5.0, 3.0, 7.0, 7.0, 8.0, 4.0, 6.0];
/// The errors follow the scatter, so a perfect line has errors of 0 (Origin by default scales them only upward).
const SCALED: XErrOptions = XErrOptions {
    confidence_level: 0.95,
    scale_errors: Some(true),
    method: XErrMethod::York,
    correlation: 0.0,
    sd_x: 1.0,
    sd_y: 1.0,
};
const UNITS: [f64; 4] = [1e-12, 0.1, 1.0, 1e12];

fn close(got: f64, want: f64, rel: f64, what: &str) {
    assert!((got - want).abs() <= rel * want.abs(), "{what}: got {got}, want {want}");
}

fn line(x: &[f64], y: &[f64]) -> FitReport {
    fit_linear(x, y, &LinearOptions::default()).unwrap()
}

fn poly(x: &[f64], y: &[f64], order: usize) -> FitReport {
    fit_polynomial(x, y, order, &PolyOptions::default()).unwrap()
}

/// Error 0, and p = 0 or, for a value of 0, none.
fn exact(p: &Parameter, zero: bool) {
    assert_eq!(p.std_error, 0.0, "{p:?}");
    assert!(if zero { p.value == 0.0 && p.prob_t.is_nan() } else { p.prob_t == 0.0 }, "{p:?}");
}

fn xs() -> Vec<f64> {
    (0..12).map(|i| 0.1 * f64::from(i * i) - 1.7).collect()
}

fn of(x: &[f64], unit: f64, c: [f64; 3]) -> Vec<f64> {
    x.iter().map(|x| (c[0] + c[1] * x + c[2] * x * x) * unit).collect()
}

#[test]
fn points_on_a_line_or_parabola_have_no_error() {
    for unit in UNITS {
        for from in [0.0, 1000.0] {
            let x: Vec<f64> = xs().iter().map(|x| x + from).collect();
            for (c0, c1) in [(0.7, 0.3), (0.0, 0.3), (-3.3, 1.9)] {
                let y = of(&x, unit, [c0, c1, 0.0]);
                let r = line(&x, &y);
                exact(&r.params[0], c0 == 0.0);
                exact(&r.params[1], false);
                let a = r.anova.as_ref().unwrap();
                assert_eq!((r.stats.rss, r.stats.r_squared, r.stats.pearson_r), (0.0, 1.0, Some(1.0)));
                assert_eq!((a.f_value, a.prob_f), (f64::INFINITY, 0.0));
                exact(&poly(&x, &y, 2).params[2], true);
                let errors = vec![0.1; x.len()];
                let r = fit_linear_xerr(&x, &y, &errors, &errors, &SCALED).unwrap();
                exact(&r.params[0], c0 == 0.0);
                exact(&r.params[1], false);
            }
            exact(&poly(&x, &of(&x, unit, [0.7, 0.3, 1.1]), 3).params[3], true);
        }
    }
}

#[test]
fn a_constant_y_has_no_r_square_and_no_f() {
    let x = xs();
    // 0.1 + 0.2 is the number after 0.3.
    let y: Vec<f64> = (0..12).map(|i| if i % 3 == 0 { 0.1 + 0.2 } else { 0.3 }).collect();
    let func = FitFunction::from_formula("line", "a + b*x", &["a", "b"]).unwrap();
    let z: Vec<f64> = (0..12).map(|i| f64::from(i * 7 % 5)).collect();
    let reports = [
        line(&x, &y),
        poly(&x, &y, 3),
        fit_multiple(&[x.clone(), z.clone()], &[], &y, &MultiOptions::default()).unwrap(),
        fit(&func, &x, &y, &FitOptions::default()).unwrap(),
    ];
    for r in &reports {
        assert!(r.stats.r_squared.is_nan() && r.stats.adj_r_squared.is_nan(), "{:?}", r.stats);
        assert_eq!(r.stats.rss, 0.0, "{}", r.model);
        assert!(r.params[1..].iter().all(|p| p.value == 0.0 && p.prob_t.is_nan()), "{:?}", r.params);
    }
    // Of zeros, where the search leaves parameters near 1e-160.
    let r = fit(&func, &x, &[0.0; 12], &FitOptions::default()).unwrap();
    assert!(r.params.iter().all(|p| p.value == 0.0 && p.prob_t.is_nan()), "{:?}", r.params);
    let errors: Vec<f64> = (0..12).map(|i| 1.0 + 0.1 * f64::from(i % 3)).collect();
    for unit in UNITS {
        let y: Vec<f64> = y.iter().map(|v| 11.0 * v * unit).collect();
        let sy: Vec<f64> = errors.iter().map(|e| e * unit).collect();
        let r = fit_linear_xerr(&x, &y, &[0.1; 12], &sy, &SCALED).unwrap();
        exact(&r.params[0], false);
        exact(&r.params[1], true);
    }
    assert!(reports[..3].iter().all(|r| r.anova.as_ref().unwrap().f_value.is_nan()));
    assert!(best_subsets(&[x, z], &y).unwrap_err().to_string().contains("does not vary"));
}

#[test]
fn a_small_spread_on_a_high_level_is_no_rounding() {
    let y = V.map(|v| v + 1e12);
    let r = line(&W, &y);
    let a = r.anova.as_ref().unwrap();
    close(r.params[1].value, 0.07849133537206972, 1e-9, "slope");
    close(r.params[1].std_error, 0.26302854830665356, 1e-9, "its error");
    close(r.stats.r_squared, 0.01100880295746709, 1e-9, "R2");
    close(a.f_value, 0.08905076599579582, 1e-9, "F");
    close(a.prob_f, 0.7729913615627247, 1e-9, "p");
    let r = fit_multiple(&[W.to_vec(), Z.to_vec()], &[], &y, &MultiOptions::default()).unwrap();
    close(r.params[2].value, 0.4252606333512803, 1e-9, "coefficient of Z");
    close(r.params[2].std_error, 0.40047521177672124, 1e-9, "its error");
    close(r.anova.as_ref().unwrap().prob_f, 0.5703567094382441, 1e-9, "p of the plane");
    let r = poly(&W, &y, 2);
    close(r.params[2].std_error, 0.3217312239467311, 1e-9, "error of the square");
    close(r.stats.adj_r_squared, -0.2566410502201497, 1e-9, "adjusted R2");
    let s = best_subsets(&[W.to_vec(), Z.to_vec()], &y).unwrap();
    close(s.models[2].rss, 46.762737996182274, 1e-9, "RSS of both");
}

#[test]
fn a_plane_and_its_subsets() {
    for unit in UNITS {
        let y: Vec<f64> = W.iter().map(|w| (0.7 + 0.3 * w) * unit).collect();
        let xs = [W.to_vec(), Z.to_vec()];
        let r = fit_multiple(&xs, &[], &y, &MultiOptions::default()).unwrap();
        exact(&r.params[0], false);
        exact(&r.params[1], false);
        exact(&r.params[2], true);
        let s = best_subsets(&xs, &y).unwrap();
        for best in [s.best_adj_r2, s.best_cp, s.best_aic, s.best_bic] {
            assert_eq!(s.models[best].vars, [0], "unit {unit}: {:?}", s.models);
        }
        assert_eq!(s.models[2].rss, 0.0);
    }
}

#[test]
fn a_model_without_residuals_wins_and_two_of_them_do_not_compete() {
    let x = xs();
    let of_line = of(&x, 0.1, [0.7, 0.3, 0.0]);
    let of_square = of(&x, 0.1, [0.7, 0.3, 1.1]);
    let summary = |r: &FitReport| ModelSummary::from_report(r);
    let c = compare(&summary(&line(&x, &of_square)), &summary(&poly(&x, &of_square, 2)));
    assert_eq!((c.ftest.f, c.ftest.prob, c.ftest.verdict), (f64::INFINITY, 0.0, Verdict::Model(1)));
    assert_eq!((c.aic_verdict, c.bic_verdict), (Verdict::Model(1), Verdict::Model(1)));
    assert_eq!((c.aic_weight, c.bic_delta), ([0.0, 1.0], [f64::INFINITY, 0.0]));
    let c = compare(&summary(&line(&x, &of_line)), &summary(&poly(&x, &of_line, 2)));
    assert!(c.ftest.f.is_nan() && c.ftest.prob.is_nan(), "{:?}", c.ftest);
    let none = Verdict::NoConclusion;
    assert_eq!((c.aic_verdict, c.bic_verdict, c.ftest.verdict), (none, none, none));
    // The ranking puts them first, the one with the fewest parameters before the others.
    let rows = rank(&[
        ModelSummary { name: "rest".into(), rss: 1.0, n: 12, params: 1 },
        summary(&poly(&x, &of_line, 2)),
        summary(&line(&x, &of_line)),
    ]);
    assert_eq!(rows.iter().map(|r| r.summary.params).collect::<Vec<_>>(), [2, 3, 1]);
    assert_eq!(rows.iter().map(|r| r.aic_weight).collect::<Vec<_>>(), [0.5, 0.5, 0.0]);
}

#[test]
fn two_datasets_on_lines() {
    let x = xs();
    let joined: Vec<f64> = x.iter().chain(&x).copied().collect();
    let test = |c: [f64; 3], d: [f64; 3]| {
        let (a, b) = (of(&x, 0.1, c), of(&x, 0.1, d));
        let both: Vec<f64> = a.iter().chain(&b).copied().collect();
        compare_datasets(&line(&x, &a), &line(&x, &b), &line(&joined, &both)).unwrap()
    };
    let same = test([0.7, 0.3, 0.0], [0.7, 0.3, 0.0]);
    assert!(same.f.is_nan() && same.prob.is_nan() && same.different().is_none());
    let slopes = test([0.7, 0.3, 0.0], [0.7, 0.4, 0.0]);
    assert_eq!((slopes.f, slopes.different()), (f64::INFINITY, Some(true)));
    // The intercepts agree, the slopes do not.
    assert!(slopes.differences[0].prob.is_nan() && slopes.differences[1].prob == 0.0, "{:?}", slopes.differences);
}

#[test]
fn rout_does_not_judge_rounding() {
    let func = FitFunction::from_formula("line", "a + b*x", &["a", "b"]).unwrap();
    let x = xs();
    let mut y = of(&x, 1.0, [0.7, 0.3, 0.0]);
    let run = |y: &[f64]| rout(&func, &x, y, &FitOptions::default(), 0.01).unwrap().1.outliers;
    assert!(run(&y).is_empty());
    y[4] += 5.0;
    assert_eq!(run(&y), [4]);
}

#[test]
fn points_on_a_circle_or_ellipse_have_no_error() {
    for unit in UNITS {
        for (centre, half) in [([0.0, 0.0], [1.3, 1.3]), ([7.1, -0.3], [0.9, 0.9]), ([0.0, 2.0], [3.0, 1.7])] {
            let at = |k: i32| f64::from(k) * 0.7;
            let x: Vec<f64> = (0..11).map(|k| (centre[0] + half[0] * at(k).cos()) * unit).collect();
            let y: Vec<f64> = (0..11).map(|k| (centre[1] + half[1] * at(k).sin()) * unit).collect();
            let f = if half[0] == half[1] { ImplicitFunction::Circle } else { ImplicitFunction::Ellipse };
            let r = fit_implicit(f, &x, &y, &ImplicitOptions::default()).unwrap().report;
            assert_eq!(r.stats.rss, 0.0, "{:?}", r.params);
            for (p, c) in r.params.iter().zip(centre.iter().chain(&half)) {
                exact(p, *c == 0.0);
                close(p.value, c * unit, 1e-12, &p.name);
            }
        }
    }
}

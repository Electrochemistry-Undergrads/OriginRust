//! Fitting numbers checked without Origin (task T748): the expected values are in
//! `fixtures/independent_fits.rs`, computed with numpy, scipy 1.18 and mpmath from the definitions
//! (not from Argos's code), and the certified values of the NIST StRD nonlinear regression sets.

#[path = "../fixtures/independent_fits.rs"]
mod fx;

use argos_fit::bands::nl_bands;
use argos_fit::compare::{ModelSummary, rank};
use argos_fit::compare_data::compare_datasets;
use argos_fit::implicit::{ImplicitFunction, ImplicitOptions, fit_implicit};
use argos_fit::library;
use argos_fit::linear::{LinearOptions, PolyOptions, fit_linear, fit_polynomial_with_curve};
use argos_fit::multipeak::{FitBaseline, PeakShape, PeakStart, multi_peak_function, peak_summaries};
use argos_fit::nlsf::{FitFunction, FitOptions, fit};
use argos_fit::report::{FitReport, Weighting};
use argos_fit::subset::best_subsets;
use argos_fit::xerr::{XErrOptions, fit_linear_xerr};

/// `got` within `tol` of `want`, relative to `max(|want|, floor)`.
#[track_caller]
fn close(got: f64, want: f64, tol: f64, what: &str) {
    assert!((got - want).abs() <= tol * want.abs().max(1e-9), "{what}: got {got}, reference {want}");
}

fn values(r: &FitReport) -> Vec<f64> {
    r.params.iter().map(|p| p.value).collect()
}

fn errors(r: &FitReport) -> Vec<f64> {
    r.params.iter().map(|p| p.std_error).collect()
}

#[track_caller]
fn all_close(got: &[f64], want: &[f64], tol: f64, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: length");
    for (i, (g, w)) in got.iter().zip(want).enumerate() {
        close(*g, *w, tol, &format!("{what}[{i}]"));
    }
}

/// York et al. 2004, equations written out in the reference script (minimum found by scipy
/// least_squares): Pearson's data with York's weights, errors unscaled and scaled.
#[test]
fn york_parameters_and_standard_errors() {
    let x = [0.0, 0.9, 1.8, 2.6, 3.3, 4.4, 5.2, 6.1, 6.5, 7.4];
    let y = [5.9, 5.4, 4.4, 4.6, 3.5, 3.7, 2.8, 2.8, 2.4, 1.5];
    let sx: Vec<f64> =
        [1000.0_f64, 1000.0, 500.0, 800.0, 200.0, 80.0, 60.0, 20.0, 1.8, 1.0].iter().map(|w| 1.0 / w.sqrt()).collect();
    let sy: Vec<f64> =
        [1.0_f64, 1.8, 4.0, 8.0, 20.0, 20.0, 70.0, 70.0, 100.0, 500.0].iter().map(|w| 1.0 / w.sqrt()).collect();
    let [a, b, sa, sb, sa_s, sb_s, chi, cov] = fx::YORK.try_into().unwrap();
    for (scale, ea, eb) in [(false, sa, sb), (true, sa_s, sb_s)] {
        let r = fit_linear_xerr(&x, &y, &sx, &sy, &XErrOptions { scale_errors: Some(scale), ..Default::default() })
            .unwrap();
        all_close(&values(&r), &[a, b], 1e-8, "York line");
        all_close(&errors(&r), &[ea, eb], 1e-7, "York errors");
        close(r.stats.reduced_chi_sqr, chi, 1e-8, "York reduced chi-square");
        if scale {
            close(r.covariance[1], cov, 1e-7, "York covariance");
        }
    }
}

/// NIST StRD certified values: Misra1a (BoxLuc1 form), MGH09 and Lanczos3, from the second set of
/// starting values.
#[test]
fn nist_certified_parameters_and_errors() {
    let y = [10.07, 14.73, 17.94, 23.93, 29.61, 35.18, 40.02, 44.82, 50.76, 55.05, 61.01, 66.40, 75.47, 81.78];
    let x = [77.6, 114.9, 141.1, 190.8, 239.9, 289.0, 332.8, 378.4, 434.8, 477.3, 536.8, 593.1, 689.1, 760.0];
    let f = library::get("BoxLucas1").unwrap().with_initial("a", 250.0).with_initial("b", 5e-4);
    let r = fit(&f, &x, &y, &FitOptions::default()).unwrap();
    all_close(&values(&r), &[2.3894212918e2, 5.5015643181e-4], 1e-6, "Misra1a");
    all_close(&errors(&r), &[2.7070075241, 7.2668688436e-6], 1e-5, "Misra1a errors");
    close(r.stats.rss, 1.2455138894e-1, 1e-8, "Misra1a RSS");

    let y = [0.1957, 0.1947, 0.1735, 0.1600, 0.0844, 0.0627, 0.0456, 0.0342, 0.0323, 0.0235, 0.0246];
    let x = [4.0, 2.0, 1.0, 0.5, 0.25, 0.167, 0.125, 0.1, 0.0833, 0.0714, 0.0625];
    let f = FitFunction::from_formula("MGH09", "b1*(x^2+x*b2)/(x^2+x*b3+b4)", &["b1", "b2", "b3", "b4"])
        .unwrap()
        .with_initial("b1", 0.25)
        .with_initial("b2", 0.39)
        .with_initial("b3", 0.415)
        .with_initial("b4", 0.39);
    let r = fit(&f, &x, &y, &FitOptions { tolerance: 1e-14, ..Default::default() }).unwrap();
    all_close(&values(&r), &[1.9280693458e-1, 1.9128232873e-1, 1.2305650693e-1, 1.3606233068e-1], 1e-4, "MGH09");
    all_close(&errors(&r), &[1.1435312227e-2, 1.9633220911e-1, 8.0842031232e-2, 9.0025542308e-2], 1e-4, "MGH09 errors");
    close(r.stats.rss, 3.0750560385e-4, 1e-8, "MGH09 RSS");

    let y = [
        2.5134, 2.0443, 1.6684, 1.3664, 1.1232, 0.9269, 0.7679, 0.6389, 0.5338, 0.4479, 0.3776, 0.3197, 0.2720, 0.2325,
        0.1997, 0.1723, 0.1493, 0.1301, 0.1138, 0.1000, 0.0883, 0.0783, 0.0698, 0.0624,
    ];
    let x: Vec<f64> = (0..24).map(|i| 0.05 * f64::from(i)).collect();
    let names = ["b1", "b2", "b3", "b4", "b5", "b6"];
    let mut f = FitFunction::from_formula("Lanczos3", "b1*exp(-b2*x)+b3*exp(-b4*x)+b5*exp(-b6*x)", &names).unwrap();
    for (n, v) in names.iter().zip([0.5, 0.7, 3.6, 4.2, 4.0, 6.3]) {
        f = f.with_initial(n, v);
    }
    let r = fit(&f, &x, &y, &FitOptions { tolerance: 1e-15, max_iterations: 2000, ..Default::default() }).unwrap();
    all_close(
        &values(&r),
        &[8.6816414977e-2, 9.5498101505e-1, 8.4400777463e-1, 2.9515951832, 1.5825685901, 4.9863565084],
        1e-3,
        "Lanczos3",
    );
    all_close(
        &errors(&r),
        &[1.7197908859e-2, 9.7041624475e-2, 4.1488663282e-2, 1.0766312506e-1, 5.8371576281e-2, 3.4436403035e-2],
        1e-2,
        "Lanczos3 errors",
    );
}

/// Instrumental weights, unsorted X, one missing Y: errors, covariance, chi-square, R-square and
/// the 90 % bands (scipy least_squares with the analytic Jacobian).
#[test]
fn weighted_exponential_statistics_and_bands() {
    let f = FitFunction::from_formula("e", "y0 + A*exp(-x/t)", &["y0", "A", "t"])
        .unwrap()
        .with_initial("y0", 1.0)
        .with_initial("A", 7.0)
        .with_initial("t", 2.0);
    for scale in [true, false] {
        let opts = FitOptions {
            weighting: Weighting::Instrumental(fx::W_E.to_vec()),
            scale_errors: Some(scale),
            tolerance: 1e-14,
            ..Default::default()
        };
        let r = fit(&f, fx::W_X, fx::W_Y, &opts).unwrap();
        all_close(&values(&r), fx::W_P, 1e-6, "weighted parameters");
        all_close(&errors(&r), if scale { fx::W_SE } else { fx::W_SE_UNSCALED }, 1e-6, "weighted errors");
        let [n, dof, rss, chi, r2, adj] = fx::W_STATS.try_into().unwrap();
        assert_eq!((r.stats.n_points, r.stats.dof), (n as usize, dof as usize));
        close(r.stats.rss, rss, 1e-8, "weighted RSS");
        close(r.stats.reduced_chi_sqr, chi, 1e-8, "reduced chi-square");
        close(r.stats.r_squared, r2, 1e-8, "R-square");
        close(r.stats.adj_r_squared, adj, 1e-8, "adjusted R-square");
        if scale {
            all_close(&r.covariance, fx::W_COV, 1e-5, "covariance");
        }
        // The bands use the scaled covariance whatever the errors' setting (fitting-bands.md).
        let b = nl_bands(&f, &r, fx::B_X, 0.90, scale).unwrap();
        let conf: Vec<f64> = b.conf_upper.iter().zip(&b.fit).map(|(u, v)| u - v).collect();
        let pred: Vec<f64> = b.pred_upper.iter().zip(&b.fit).map(|(u, v)| u - v).collect();
        all_close(&conf, fx::B_CONF, 1e-5, "confidence half width");
        all_close(&pred, fx::B_PRED, 1e-5, "prediction half width");
    }
}

fn check_peaks(shape: PeakShape, x: &[f64], y: &[f64], p: &[f64], se: &[f64], sum: &[f64]) {
    let starts = [PeakStart { center: 5.2, fwhm: 1.6, height: 5.0 }, PeakStart { center: 6.8, fwhm: 2.2, height: 2.5 }];
    let f = multi_peak_function(shape, FitBaseline::Constant, &starts);
    let r = fit(&f, x, y, &FitOptions { tolerance: 1e-14, ..Default::default() }).unwrap();
    let v = values(&r);
    all_close(&v, p, 1e-5, "peak parameters");
    all_close(&errors(&r), se, 1e-4, "peak errors");
    let got: Vec<f64> = peak_summaries(shape, FitBaseline::Constant, &v)
        .iter()
        .flat_map(|s| [s.center, s.height, s.fwhm, s.area])
        .collect();
    // The Voigt FWHM is the approximation the catalog states (0.02 %).
    all_close(&got, sum, if shape == PeakShape::Voigt { 3e-4 } else { 1e-5 }, "peak summary");
}

/// Two overlapping peaks on a constant baseline, uneven X (scipy least_squares; FWHM by root
/// finding on each fitted peak; Voigt from scipy.special.voigt_profile).
#[test]
fn two_gauss_peaks() {
    check_peaks(PeakShape::Gauss, fx::MG_X, fx::MG_Y, fx::MG_P, fx::MG_SE, fx::MG_SUM);
}

#[test]
fn two_lorentz_peaks() {
    check_peaks(PeakShape::Lorentz, fx::ML_X, fx::ML_Y, fx::ML_P, fx::ML_SE, fx::ML_SUM);
}

#[test]
fn two_voigt_peaks() {
    check_peaks(PeakShape::Voigt, fx::MV_X, fx::MV_Y, fx::MV_P, fx::MV_SE, fx::MV_SUM);
}

/// Axis-aligned ellipse at x offset 1000, points on an uneven arc: orthogonal distance fit by
/// scipy least_squares over the centre, the axes and one foot angle per point.
#[test]
fn ellipse_by_orthogonal_distance() {
    let r = fit_implicit(ImplicitFunction::Ellipse, fx::EL_X, fx::EL_Y, &ImplicitOptions::default()).unwrap().report;
    all_close(&values(&r), fx::EL_P, 1e-6, "ellipse");
    all_close(&errors(&r), fx::EL_SE, 1e-4, "ellipse errors");
    let [rss, r2, adj] = fx::EL_STATS.try_into().unwrap();
    close(r.stats.rss, rss, 1e-7, "ellipse RSS");
    close(r.stats.r_squared, r2, 1e-8, "ellipse R-square");
    close(r.stats.adj_r_squared, adj, 1e-8, "ellipse adjusted R-square");
}

/// Two datasets of different sizes, one line for both or two: F = ((RSS_s-RSS_1-RSS_2)/p) /
/// ((RSS_1+RSS_2)/(n-2p)) with numpy least squares and scipy.stats.f.sf.
#[test]
fn compare_two_datasets() {
    let o = LinearOptions::default();
    let a = fit_linear(fx::CD_X1, fx::CD_Y1, &o).unwrap();
    let b = fit_linear(fx::CD_X2, fx::CD_Y2, &o).unwrap();
    let x = [fx::CD_X1, fx::CD_X2].concat();
    let y = [fx::CD_Y1, fx::CD_Y2].concat();
    let c = compare_datasets(&a, &b, &fit_linear(&x, &y, &o).unwrap()).unwrap();
    let [f, p, r1, r2, rs] = fx::CD_F.try_into().unwrap();
    assert_eq!((c.df1, c.df2), (2, 10));
    all_close(&[c.f, c.prob, c.rss[0], c.rss[1], c.rss_shared], &[f, p, r1, r2, rs], 1e-10, "F-test");
    all_close(&values(&a), fx::CD_P1, 1e-10, "line 1");
    all_close(&errors(&a), fx::CD_SE1, 1e-10, "line 1 errors");
    all_close(&values(&b), fx::CD_P2, 1e-10, "line 2");
    all_close(&errors(&b), fx::CD_SE2, 1e-10, "line 2 errors");
}

/// AICc, BIC and Akaike weights of four models (formulas of fitting.md 11 in numpy), ranked by BIC
/// as Origin does.
#[test]
fn rank_orders_by_bic() {
    let m: Vec<ModelSummary> = [(3.2, 2), (1.9, 3), (1.85, 5), (7.0, 2)]
        .iter()
        .enumerate()
        .map(|(i, &(rss, params))| ModelSummary { name: i.to_string(), rss, n: 12, params })
        .collect();
    let ranked = rank(&m);
    let order: Vec<&str> = ranked.iter().map(|r| r.summary.name.as_str()).collect();
    assert_eq!(order, ["1", "0", "2", "3"]);
    for r in &ranked {
        let i: usize = r.summary.name.parse().unwrap();
        close(r.aic, fx::RANK_AICC[i], 1e-12, "AICc");
        close(r.aic_weight, fx::RANK_W[i], 1e-10, "Akaike weight");
        close(r.bic, fx::RANK_BIC[i], 1e-12, "BIC");
    }
}

/// All 15 subsets of four predictors, one of them offset by 1e6 (numpy lstsq on centred columns).
#[test]
fn best_subset_criteria_with_an_offset_predictor() {
    let xs: Vec<Vec<f64>> = fx::BS_X.chunks(fx::BS_Y.len()).map(<[f64]>::to_vec).collect();
    let r = best_subsets(&xs, fx::BS_Y).unwrap();
    assert_eq!(r.models.len(), 15);
    for row in fx::BS_ROWS.chunks(7) {
        let mask = row[0] as usize;
        let m = r.models.iter().find(|m| m.vars.iter().map(|&i| 1 << i).sum::<usize>() == mask).unwrap();
        all_close(&[m.rss, m.r_squared, m.adj_r_squared, m.cp, m.aic, m.bic], &row[1..], 1e-7, &format!("set {mask}"));
    }
}

/// Polynomials over the years 2000 to 2020 (mpmath normal equations at 60 digits).
#[test]
fn polynomial_over_years() {
    for (order, c, se, at) in [(2, fx::PY2_C, fx::PY2_SE, fx::PY2_AT2015), (4, fx::PY4_C, fx::PY4_SE, fx::PY4_AT2015)] {
        let (r, curve) = fit_polynomial_with_curve(fx::YR_X, fx::YR_Y, order, &PolyOptions::default()).unwrap();
        all_close(&values(&r), c, 1e-6, "coefficients");
        all_close(&errors(&r), se, 1e-6, "coefficient errors");
        close(r.stats.rss, at[2], 1e-8, "RSS");
        close(curve.eval(2015.0), at[0], 1e-10, "value at 2015");
        let b = curve.bands(&[2015.0], 0.95).unwrap();
        close(b.conf_upper[0] - b.fit[0], at[1], 1e-7, "confidence half width at 2015");
    }
}

/// Library functions against their formulas (fit-function-catalog.md) evaluated with scipy:
/// `voigt_profile`, Student t (Pearson VII), `exponnorm`, `lognorm`, `weibull_min`.
#[test]
fn library_functions_against_their_formulas() {
    let mut bad = Vec::new();
    for &(name, p, x, want) in fx::FUNCS {
        let f = library::get(name).unwrap();
        for (&t, &w) in x.iter().zip(want) {
            let got = f.eval(p, t);
            if got.is_nan() || (got - w).abs() > 1e-9 * w.abs().max(1.0) {
                bad.push(format!("{name} {p:?} at {t}: {got} vs {w}"));
            }
        }
    }
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The EC50 that the marks use is the X of the half response, for an asymmetric 5PL too
/// (scipy brentq on the curve), rising or falling.
#[test]
fn logistic5_ec50_is_the_half_response() {
    for (&(h, s), &want) in [(2.0, 0.4), (1.3, 2.5), (-2.0, 0.4)].iter().zip(fx::EC50_5PL) {
        let mut params = fit_linear(&[1.0, 2.0, 3.0], &[1.0, 2.0, 2.5], &LinearOptions::default()).unwrap().params;
        let proto = params[0].clone();
        params = [("Amin", 1.0), ("Amax", 9.0), ("x0", 4.0), ("h", h), ("s", s)]
            .iter()
            .map(|&(n, v)| {
                let mut p = proto.clone();
                (p.name, p.value) = (n.to_string(), v);
                p
            })
            .collect();
        let got = library::derived_values("Logistic5", &params).into_iter().find(|d| d.0 == "EC50").unwrap().1;
        close(got, want, 1e-10, "EC50");
    }
}

/// Predictors as timestamps (offset 1.7e9) or tiny (1e-13, a current in A): the subset table must
/// give the same residual sums of squares as for the unshifted, unscaled predictor (numpy lstsq on
/// the centred data; multiple linear regression of the same columns agrees with numpy).
#[test]
fn best_subsets_do_not_depend_on_the_offset_or_unit_of_a_predictor() {
    let a: Vec<f64> = (0..12).map(|i| f64::from((i * 7) % 12) - 5.5).collect();
    let b: Vec<f64> = (0..12).map(|i| f64::from((i * 5) % 7) - 3.0).collect();
    let y: Vec<f64> = (0..12).map(|i| 2.0 + 3.0 * a[i] + 0.5 * b[i] + 0.3 * f64::from(i as u32).sin()).collect();
    let base = best_subsets(&[a.clone(), b.clone()], &y).unwrap();
    for (what, moved) in [
        ("offset 1.7e9", a.iter().map(|v| 1.7e9 + v).collect::<Vec<_>>()),
        ("scale 1e-13", a.iter().map(|v| 1e-13 * v).collect()),
    ] {
        let r = best_subsets(&[moved, b.clone()], &y).unwrap();
        for m in &base.models {
            let got = r.models.iter().find(|g| g.vars == m.vars).unwrap();
            close(got.rss, m.rss, 1e-6, &format!("{what}, predictors {:?}", m.vars));
        }
    }
}

/// A narrow Gauss far from x = 0 (m/z 10000 with width 0.05; x = 1e6 with width 1): a shift of x
/// must move xc only. Argos is compared with its own fit of the shifted data, which the reference
/// script's scipy fit reproduces.
#[test]
fn a_peak_far_from_zero_has_the_same_errors_as_near_zero() {
    for (offset, w) in [(1.0e4, 0.05), (1.0e6, 1.0)] {
        let d: Vec<f64> = (0..81).map(|i| (f64::from(i) - 40.0) * w / 20.0).collect();
        let x: Vec<f64> = d.iter().map(|d| offset + d).collect();
        // Use the offsets actually representable in x.
        let d: Vec<f64> = x.iter().map(|x| x - offset).collect();
        let y: Vec<f64> = d
            .iter()
            .enumerate()
            .map(|(i, d)| 1.0 + 2.4 * (-2.0 * ((d - 0.1 * w) / w).powi(2)).exp() + 0.02 * (37.0 * i as f64).sin())
            .collect();
        let start = |xc: f64| {
            library::get("Gauss")
                .unwrap()
                .with_initial("y0", 1.0)
                .with_initial("xc", xc)
                .with_initial("w", w)
                .with_initial("A", 3.0 * w)
        };
        let near = fit(&start(0.0), &d, &y, &FitOptions::default()).unwrap();
        let far = fit(&start(offset), &x, &y, &FitOptions::default()).unwrap();
        close(far.stats.rss, near.stats.rss, 1e-4, &format!("RSS at offset {offset}"));
        all_close(&errors(&far), &errors(&near), 1e-2, &format!("errors at offset {offset}"));
    }
}

/// A circle moved to (1e6, 2e6) keeps its radius, errors and sum of squares (compared with the fit
/// of the same points near the origin).
#[test]
fn a_circle_far_from_zero_has_the_same_errors_as_near_zero() {
    let x: Vec<f64> = (0..20).map(|i| 2.0 * f64::from(i).cos() + 0.05 * (17.0 * f64::from(i)).sin()).collect();
    let y: Vec<f64> = (0..20).map(|i| 2.0 * f64::from(i).sin() + 0.05 * (29.0 * f64::from(i)).sin()).collect();
    let far_x: Vec<f64> = x.iter().map(|v| 1.0e6 + v).collect();
    let far_y: Vec<f64> = y.iter().map(|v| 2.0e6 + v).collect();
    let o = ImplicitOptions::default();
    let near = fit_implicit(ImplicitFunction::Circle, &x, &y, &o).unwrap().report;
    let far = fit_implicit(ImplicitFunction::Circle, &far_x, &far_y, &o).unwrap().report;
    close(far.stats.rss, near.stats.rss, 1e-5, "circle RSS");
    close(values(&far)[2], values(&near)[2], 1e-6, "radius");
    all_close(&errors(&far), &errors(&near), 1e-2, "circle errors");
}

/// A sine far from x = 0, where a small part of the phase shift is many periods: scipy least_squares on x minus the
/// offset gives the errors, and so must the shifted data.
#[test]
fn a_sine_far_from_zero_has_the_same_errors_as_near_zero() {
    for (offset, w) in [(1.0e6, 1.0), (1.0e6, 1.5), (1.0e6, 3.0), (1.0e9, 1.25)] {
        // Steps of 1/8 are exact at every offset.
        let d: Vec<f64> = (0..81).map(|i| f64::from(i) / 8.0).collect();
        let x: Vec<f64> = d.iter().map(|d| offset + d).collect();
        let y: Vec<f64> = d
            .iter()
            .map(|d| 1.0 + 3.0 * (std::f64::consts::PI * (d - 0.4) / w).sin() + 0.05 * (37.0 * d * d).sin())
            .collect();
        let start = |xc: f64| {
            library::get("Sine")
                .unwrap()
                .with_initial("y0", 1.0)
                .with_initial("xc", xc)
                .with_initial("w", w)
                .with_initial("A", 3.0)
        };
        let near = fit(&start(0.5), &d, &y, &FitOptions::default()).unwrap();
        let far = fit(&start(offset + 0.5), &x, &y, &FitOptions::default()).unwrap();
        close(far.stats.rss, near.stats.rss, 1e-6, &format!("RSS at offset {offset}, w {w}"));
        all_close(&errors(&far), &errors(&near), 1e-4, &format!("errors at offset {offset}, w {w}"));
    }
}

/// An arc of an ellipse in metres and in nanometres: every parameter and error goes with the unit. At the unit 1 scipy
/// least_squares on Newton foot points gives the same numbers as Argos for data of this kind.
#[test]
fn an_ellipse_fit_goes_with_the_unit() {
    let arc = |unit: f64| -> (Vec<f64>, Vec<f64>) {
        (0..40)
            .map(|i| {
                let (t, i) = (f64::from(i) * 2.5 / 39.0, f64::from(i));
                let (ex, ey) = (0.02 * (17.0 * i).sin(), 0.02 * (29.0 * i).sin());
                (unit * (1.0 + 4.0 * t.cos() + ex), unit * (2.0 + 2.0 * t.sin() + ey))
            })
            .unzip()
    };
    let o = ImplicitOptions::default();
    let (x, y) = arc(1.0);
    let base = fit_implicit(ImplicitFunction::Ellipse, &x, &y, &o).unwrap().report;
    for unit in [1e-9, 1e-3, 1e6] {
        let (x, y) = arc(unit);
        let r = fit_implicit(ImplicitFunction::Ellipse, &x, &y, &o).unwrap().report;
        let scaled = |v: Vec<f64>| v.iter().map(|v| v / unit).collect::<Vec<f64>>();
        // `close` takes 1e-9 for the smallest size; the scaled numbers are of the order of 1.
        all_close(&scaled(values(&r)), &values(&base), 1e-6, &format!("ellipse, unit {unit}"));
        all_close(&scaled(errors(&r)), &errors(&base), 1e-5, &format!("ellipse errors, unit {unit}"));
    }
}

/// A fit that ends below the line at the mean says so.
#[test]
fn a_fit_worse_than_the_mean_warns() {
    let x: Vec<f64> = (0..10).map(f64::from).collect();
    let y: Vec<f64> = x.iter().map(|x| 5.0 + x).collect();
    let f = library::get("Gauss").unwrap();
    let f = f.with_initial("y0", 0.0).with_initial("xc", 500.0).with_initial("w", 1.0).with_initial("A", 1.0);
    let o = FitOptions { max_iterations: 0, ..Default::default() };
    let r = fit(&f, &x, &y, &o).unwrap();
    assert!(r.stats.r_squared < 0.0);
    assert!(r.warnings.iter().any(|w| w.contains("R-Square below 0")), "{:?}", r.warnings);
}

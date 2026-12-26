//! Gadgets > Quick Sigmoidal Fit (T141, graphing "Quick Sigmoidal Fit gadget"; measured against Origin,
//! 2026-12-08). The numbers below are what Origin's gadget showed on these generated curves over its default
//! range (X axis -2 to 22, range 2.8 to 14.8).

use super::*;
use crate::gadget::{GadgetKind, SIGMOID_FUNCTIONS, sigmoid_number};

/// `x = 0 to 20 step 0.2`; a Boltzmann curve (A1 1, A2 8, x0 9, dx 1.5) plus `0.05 sin(7.3 x)`, or a Hill curve
/// (Vmax 10, k 6, n 3) plus `0.03 sin(7.3 x)`.
fn curve(hill: bool) -> (Vec<f64>, Vec<f64>) {
    let x: Vec<f64> = (0..=100).map(|i| f64::from(i) * 0.2).collect();
    let y = x
        .iter()
        .map(|&x| {
            if hill {
                10.0 * x.powi(3) / (6.0_f64.powi(3) + x.powi(3)) + 0.03 * (x * 7.3).sin()
            } else {
                8.0 + (1.0 - 8.0) / (1.0 + ((x - 9.0) / 1.5).exp()) + 0.05 * (x * 7.3).sin()
            }
        })
        .collect();
    (x, y)
}

fn open(hill: bool) -> (Harness<'static, ArgosApp>, WindowId) {
    // A folder for each call: tests run side by side, and each removes its folder when it has read the file.
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("argos-app-ui-sigmoid-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("sigmoid.csv");
    let (x, y) = curve(hill);
    let mut text = String::from("x,y\n");
    for (a, b) in x.iter().zip(&y) {
        text.push_str(&format!("{a},{b}\n"));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartSigmoid { graph }, &ctx);
    settle(&mut h);
    let _ = std::fs::remove_dir_all(&dir);
    (h, graph)
}

fn close(a: f64, b: f64, tolerance: f64) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn the_sigmoid_gadget_opens_over_20_to_70_percent_and_fits_boltzmann_as_origin() {
    let (mut h, graph) = open(false);
    let g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::Sigmoid);
    assert_eq!(g.sigmoid_function(), "Boltzmann", "the default function");
    let (lo, hi) = (g.x0.min(g.x1), g.x0.max(g.x1));
    // The data's X axis runs from -2 to 22: Origin's range is 2.8 to 14.8.
    assert!(close(lo, 2.8, 1e-9) && close(hi, 14.8, 1e-9), "{lo} to {hi}");
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let fit = g.sigmoid(&x, &y).expect("the fit succeeds");
    // Origin's label: A1 = 0.99802, A2 = 7.99585, x0 = 8.99641, dx = 1.49927, span = 6.99782, EC50 = 8074.06417.
    for (name, want) in [("A1", 0.99802), ("A2", 7.99585), ("x0", 8.99641), ("dx", 1.49927), ("span", 6.99782)] {
        assert!(close(fit.value(name), want, 6e-5), "{name} {} against {want}", fit.value(name));
    }
    assert!(close(fit.value("EC50"), 8074.06417, 2.0), "EC50 {}", fit.value("EC50"));
    // Origin's report: errors, Reduced Chi-Sqr 0.00132, Adj. R-Square 0.99979.
    for (i, want) in [0.01612, 0.01781, 0.0129, 0.01369].into_iter().enumerate() {
        assert!(close(fit.errors[i], want, 6e-5), "error {i}: {} against {want}", fit.errors[i]);
    }
    assert!(close(fit.reduced_chi_sqr, 0.00132, 6e-6) && close(fit.adj_r_squared, 0.99979, 6e-6));
    assert_eq!(fit.label_lines().len(), 4, "Function, then two items to a line");
    assert_eq!(fit.label_lines()[0], "Function = Boltzmann");
    assert!(fit.label_lines()[1].starts_with("A1 = 0.998") && fit.label_lines()[1].contains(", A2 = 7.99"));
    assert!(fit.label_lines()[3].starts_with("span = 6.99"));
    // Too few points.
    let mut narrow = g;
    (narrow.x0, narrow.x1) = (0.0, 0.5);
    assert!(narrow.sigmoid(&x, &y).is_none(), "too few points");
    h.state_mut().graphs.get_mut(&graph).unwrap().gadget = Some(g);
    settle(&mut h);
}

#[test]
fn a_boltzmann_fit_of_a_hill_curve_matches_origin() {
    let (h, graph) = open(true);
    let g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let fit = g.sigmoid(&x, &y).expect("the fit succeeds");
    // Origin: A1 = -4.24086, A2 = 9.50511, x0 = 4.21568, dx = 2.51225, span = 13.74597, EC50 = 67.74033.
    for (name, want) in [("A1", -4.24086), ("A2", 9.50511), ("x0", 4.21568), ("dx", 2.51225), ("span", 13.74597)] {
        assert!(close(fit.value(name), want, 2e-4), "{name} {} against {want}", fit.value(name));
    }
    assert!(close(fit.value("EC50"), 67.74033, 0.05), "EC50 {}", fit.value("EC50"));
}

#[test]
fn hill_on_a_hill_curve_matches_origin() {
    let (mut h, graph) = open(true);
    let ctx = h.ctx.clone();
    let i = SIGMOID_FUNCTIONS.iter().position(|f| *f == "Hill").unwrap();
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::SigmoidFunction(i) }, &ctx);
    settle(&mut h);
    let g = h.state().graphs[&graph].gadget.unwrap();
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let fit = g.sigmoid(&x, &y).expect("Hill fits");
    // Origin: Vmax = 10.00254, k = 6.00108, n = 2.99807, and nothing derived (three items: two lines).
    for (name, want) in [("Vmax", 10.00254), ("k", 6.00108), ("n", 2.99807)] {
        assert!(close(fit.value(name), want, 2e-4), "{name} {} against {want}", fit.value(name));
    }
    assert_eq!(fit.label_lines().len(), 3, "{:?}", fit.label_lines());
}

#[test]
fn dose_response_and_logistic_are_offered_and_match_origin() {
    let (mut h, graph) = open(false);
    let ctx = h.ctx.clone();
    let index = |name: &str| SIGMOID_FUNCTIONS.iter().position(|f| *f == name).unwrap();
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    // DoseResp: A1 1.00263, A2 8.001, LOGx0 9.00217, p 0.28966, span 6.99837, EC20 8.38753E6, EC50 1.005E9, EC80 1.2042E11.
    h.state_mut()
        .apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::SigmoidFunction(index("DoseResp")) }, &ctx);
    settle(&mut h);
    let g = h.state().graphs[&graph].gadget.unwrap();
    assert_eq!(g.sigmoid_function(), "DoseResp");
    let fit = g.sigmoid(&x, &y).expect("DoseResp fits");
    for (name, want) in [("A1", 1.00263), ("A2", 8.001), ("LOGx0", 9.00217), ("p", 0.28966), ("span", 6.99837)] {
        assert!(close(fit.value(name), want, 2e-4), "{name} {} against {want}", fit.value(name));
    }
    assert!(close(fit.value("EC50") / 1.005e9, 1.0, 5e-4), "EC50 {}", fit.value("EC50"));
    assert!(close(fit.value("EC20") / 8.38753e6, 1.0, 5e-4) && close(fit.value("EC80") / 1.2042e11, 1.0, 5e-4));
    let lines = fit.label_lines();
    assert_eq!(lines.len(), 5, "Function, then four lines of two: {lines:?}");
    assert!(lines[2].starts_with("LOGx0 = 9.00") && lines[2].contains(", p = 0.289"));
    assert!(lines[3].starts_with("span = 6.99") && lines[3].contains(", EC20 = 8.38"), "{lines:?}");
    assert!(lines[4].contains("EC50 = 1.00") && lines[4].contains("EC80 = 1.204"), "{lines:?}");
    // Logistic: A1 1.20772, A2 8.38204, x0 9.20689, p 5.78188, EC20 7.24409, EC50 9.20689, EC80 11.7015 (no span).
    h.state_mut()
        .apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::SigmoidFunction(index("Logistic")) }, &ctx);
    settle(&mut h);
    let g = h.state().graphs[&graph].gadget.unwrap();
    let fit = g.sigmoid(&x, &y).expect("Logistic fits");
    for (name, want) in
        [("A1", 1.20772), ("A2", 8.38204), ("x0", 9.20689), ("p", 5.78188), ("EC20", 7.24409), ("EC80", 11.7015)]
    {
        assert!(close(fit.value(name), want, 2e-3), "{name} {} against {want}", fit.value(name));
    }
    assert!(fit.value("span").is_nan(), "Logistic has no span");
    assert_eq!(fit.label_lines().len(), 5);
}

#[test]
fn the_labels_print_numbers_as_origin_does() {
    assert_eq!(sigmoid_number(0.998024176041012), "0.99802");
    assert_eq!(sigmoid_number(8.001), "8.001", "trailing zeros dropped");
    assert_eq!(sigmoid_number(-4.240863), "-4.24086");
    assert_eq!(sigmoid_number(8074.064171), "8074.06417");
    assert_eq!(sigmoid_number(8.38753e6), "8.38753E6");
    assert_eq!(sigmoid_number(1.005e9), "1.005E9");
    assert_eq!(sigmoid_number(1.2042e11), "1.2042E11");
}

#[test]
fn new_output_adds_the_fit_curve_to_the_source_sheet_and_the_report_to_the_results_log() {
    let (mut h, graph) = open(false);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let before = project(&h).workbook(book).unwrap().sheets[0].columns.len();
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
    settle(&mut h);
    let sheet = &project(&h).workbook(book).unwrap().sheets[0];
    assert_eq!(sheet.columns.len(), before + 2);
    let (cx, cy) = (&sheet.columns[before], &sheet.columns[before + 1]);
    assert_eq!((cx.long_name.as_str(), cy.long_name.as_str()), ("SigmoidalFit X1", "SigmoidalFit Y1"));
    assert_eq!(cy.comments, "Boltzmann Fit of y");
    let (xs, ys) = (cx.numeric().unwrap(), cy.numeric().unwrap());
    // Origin: 1000 points from the range's start to its end (2.8 to 14.8), first value 1.11268, last 7.85758.
    // (The curve is a refit over 2.8 to 14.8 including the end rows, so it lies up to 0.005 off the curve of the
    // reported parameters, which are those of the opening fit.)
    assert_eq!(xs.len(), 1000);
    assert!(close(xs[0], 2.8, 1e-9) && close(xs[999], 14.8, 1e-9));
    assert!(close(ys[0], 1.1126826, 5e-4) && close(ys[999], 7.8575752, 5e-4), "{} {}", ys[0], ys[999]);
    assert_eq!(h.state().logs.results.len(), 1);
    assert!(h.state().logs.results[0].title.contains("Boltzmann"));
}

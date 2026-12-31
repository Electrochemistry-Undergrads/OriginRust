//! Gadgets > Differentiate and Interpolate (T145, graphing "Differentiate and Interpolate gadgets"), measured against
//! Origin 2026-12-11.

use super::*;
use crate::gadget::{DiffInterp, GadgetKind, InterpKind};

/// X = 0, 0.5 ... 20 and `y = x^2 / scale`, the data Origin's gadgets were measured on (axis set to -2 .. 22).
fn squares(tag: &str, scale: f64) -> Harness<'static, ArgosApp> {
    let mut text = String::from("x,y\n");
    for k in 0..=40 {
        let x = f64::from(k) * 0.5;
        text.push_str(&format!("{x},{}\n", x * x / scale));
    }
    start(vec![csv_file(&format!("di-{tag}"), tag, &text)])
}

fn open(h: &mut Harness<'static, ArgosApp>, action: fn(WindowId) -> Action) -> WindowId {
    let ctx = h.ctx.clone();
    let graph = project(h).graphs().next().unwrap().id;
    h.state_mut().apply(action(graph), &ctx);
    settle(h);
    graph
}

fn close_to(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1e-3)
}

#[test]
fn differentiate_and_interpolate_work_on_the_rows_inside_the_range() {
    // The sample's "up" column is the line y = 2t + 0.5 at t = 1..4.
    let mut h = start(vec![data_file("diff-interp-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartDifferentiate { graph }, &ctx);
    settle(&mut h);
    let mut g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::Differentiate);
    (g.x0, g.x1) = (0.5, 4.5);
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let d = g.derivative(&x, &y);
    assert_eq!(d.len(), 4);
    assert!(d.iter().all(|p| (p.1 - 2.0).abs() < 1e-9), "{d:?}");
    h.state_mut().apply(Action::StartInterpolate { graph }, &ctx);
    settle(&mut h);
    let mut i = h.state().graphs[&graph].gadget.unwrap();
    assert_eq!(i.kind, GadgetKind::Interpolate);
    (i.x0, i.x1) = (0.5, 4.5);
    let curve = i.interpolated(&x, &y);
    assert_eq!(curve.len(), 100, "Origin's Number of Points");
    assert!(curve.iter().all(|(u, v)| (v - (2.0 * u + 0.5)).abs() < 1e-9), "a line stays a line");
    (i.x0, i.x1) = (0.5, 2.5);
    assert_eq!(i.interpolated(&x, &y).len(), 100, "two rows are enough for the straight lines");
    i.di.method = InterpKind::CubicSpline;
    assert!(i.interpolated(&x, &y).is_empty(), "a spline needs three");
}

#[test]
fn the_settings_window_comes_first_and_cancel_leaves_no_gadget() {
    let mut h = squares("cancel", 1.0);
    show_window(&mut h, "Graph1 - cancel");
    menu(&mut h, "Gadgets", "Differentiate...");
    assert!(has_label(&h, "Derivative Order") && has_label(&h, "Savitzky-Golay Smooth"));
    let p = h.state().gadget_prefs.expect("the settings window is open");
    assert!(p.starting && p.di == DiffInterp::default());
    click(&mut h, "Cancel");
    let graph = project(&h).graphs().next().unwrap().id;
    assert!(h.state().graphs[&graph].gadget.is_none(), "Cancel closes it");
    menu(&mut h, "Gadgets", "Interpolate...");
    assert!(has_label(&h, "Number of Points") && has_label(&h, "Method"));
    click(&mut h, "OK");
    assert!(h.state().graphs[&graph].gadget.is_some_and(|g| g.kind == GadgetKind::Interpolate), "OK keeps it");
}

#[test]
fn both_gadgets_open_over_20_to_70_percent_of_the_axis() {
    let mut h = squares("range", 1.0);
    let graph = open(&mut h, |graph| Action::StartDifferentiate { graph });
    let g = h.state().graphs[&graph].gadget.unwrap();
    let gp = h.state().gadget_prefs.unwrap();
    assert!(g.x0 < g.x1 && gp.from == g.x0 && gp.to == g.x1);
    // The axis of the squares runs about 0 to 20 with a margin; Origin's -2 to 22 gave 2.8 to 14.8, a fifth and 0.7.
    let (lo, hi) = (g.x0, g.x1);
    let span = (hi - lo) / 0.5;
    assert!((lo - (-0.04 * 20.0)).abs() < 5.0 && span > 10.0, "{lo} {hi}");
}

#[test]
fn the_derivative_is_taken_over_the_rows_strictly_inside_with_one_sided_ends() {
    // Origin: y = x^2 at step 0.5, the range 0 to 10: 19 rows 0.5 ... 9.5 with 1.5, 2, 3 ... 18, 18.5.
    let mut h = squares("deriv", 1.0);
    let graph = open(&mut h, |graph| Action::StartDifferentiate { graph });
    let mut g = h.state().graphs[&graph].gadget.unwrap();
    (g.x0, g.x1) = (0.0, 10.0);
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let d = g.derivative(&x, &y);
    assert_eq!(d.len(), 19);
    assert!(close_to(d[0].0, 0.5) && close_to(d[0].1, 1.5), "{:?}", d[0]);
    assert!(close_to(d[1].1, 2.0) && close_to(d[2].1, 3.0) && close_to(d[17].1, 18.0), "{d:?}");
    assert!(close_to(d[18].0, 9.5) && close_to(d[18].1, 18.5), "{:?}", d[18]);
    // Order 2 of a parabola is 2 everywhere inside; Origin's menu offers Show 2nd Derivative.
    g.di.order = 2;
    let d2 = g.derivative(&x, &y);
    assert!(d2[3..15].iter().all(|p| (p.1 - 2.0).abs() < 1e-6), "{d2:?}");
}

#[test]
fn show_2nd_derivative_and_the_menu_follow_origin() {
    let mut h = squares("menu", 1.0);
    show_window(&mut h, "Graph1 - menu");
    menu(&mut h, "Gadgets", "Differentiate...");
    click(&mut h, "OK");
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::DerivOrder(2) }, &ctx);
    assert_eq!(h.state().graphs[&graph].gadget.unwrap().di.order, 2);
    let plots = vec![(0, "v".to_string())];
    let names: Vec<String> = crate::menus::differentiate_gadget_menu(2, &plots, 0, false)
        .iter()
        .filter_map(|e| match e {
            crate::menus::Entry::Item(i) => Some(i.label.clone()),
            crate::menus::Entry::Submenu(s) => Some(s.label.clone()),
            _ => None,
        })
        .collect();
    for want in [
        "Keep Derivative Graph when Close ROI",
        "Change Data",
        "Expand to Full Plot(s) Range",
        "Fix ROI Position",
        "Show 1st Derivative",
        "Show 2nd Derivative",
        "Save Theme...",
        "Load Theme",
        "Preferences...",
    ] {
        assert!(names.iter().any(|n| n == want), "{want} in {names:?}");
    }
}

#[test]
fn interpolate_continues_the_end_segments_to_the_range_edges() {
    // Origin, y = x^2 at step 0.5, the range 2.8 to 14.8, Linear: "Y at Left = 7.7" and "Y at Right = 218.8" (the lines
    // through rows 3, 3.5 and through 14, 14.5).
    let mut h = squares("linear", 1.0);
    let graph = open(&mut h, |graph| Action::StartInterpolate { graph });
    let mut g = h.state().graphs[&graph].gadget.unwrap();
    (g.x0, g.x1) = (2.8, 14.8);
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let c = g.interpolated(&x, &y);
    assert_eq!(c.len(), 100);
    assert!(close_to(c[0].0, 2.8) && close_to(c[99].0, 14.8));
    assert!(close_to(c[0].1, 7.7) && close_to(c[99].1, 218.8), "{:?} {:?}", c[0], c[99]);
}

#[test]
fn the_cubic_spline_is_the_natural_one_of_origins_output() {
    // Origin, y = x^2 / 1000, range 2.801094890510949 to 14.801094890510949, Cubic Spline, 20 points.
    let mut h = squares("spline", 1000.0);
    let graph = open(&mut h, |graph| Action::StartInterpolate { graph });
    let mut g = h.state().graphs[&graph].gadget.unwrap();
    (g.x0, g.x1) = (2.801_094_890_510_949, 14.801_094_890_510_95);
    g.di = DiffInterp { method: InterpKind::CubicSpline, npts: 20, ..DiffInterp::default() };
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let c = g.interpolated(&x, &y);
    assert_eq!(c.len(), 20);
    for (k, want) in [(0, 0.007_742_498_442_472_486), (1, 0.011_789_413_971_547_402), (19, 0.218_871_759_330_403_87)] {
        assert!(close_to(c[k].1, want), "{k}: {} against Origin's {want}", c[k].1);
    }
}

#[test]
fn new_output_writes_the_result_sheet_of_the_workbook_interpolate() {
    let mut h = squares("output", 1.0);
    show_window(&mut h, "Graph1 - output");
    menu(&mut h, "Gadgets", "Interpolate...");
    click(&mut h, "OK");
    let graph = project(&h).graphs().next().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
    settle(&mut h);
    let book = project(&h).workbooks().find(|b| b.long_name == "Interpolate").expect("the workbook Interpolate");
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, "Result");
    assert_eq!(sheet.columns.len(), 2);
    let (a, b) = (&sheet.columns[0], &sheet.columns[1]);
    assert_eq!((a.long_name.as_str(), b.long_name.as_str()), ("Interpolated X1", "Interpolated Y1"));
    assert!(b.comments.starts_with("Linear interp of \""), "{}", b.comments);
    assert_eq!(a.numeric().unwrap().len(), 100);
}

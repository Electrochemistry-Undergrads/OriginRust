//! Gadgets > Statistics and Quick Fit (T143, graphing "Statistics and Quick Fit gadgets").

use super::*;
use crate::gadget::GadgetKind;

/// The Quick Fit line of a gadget's range (order 1): intercept, slope and R-squared.
struct Line {
    intercept: f64,
    slope: f64,
    r2: f64,
}

fn line_of(g: &crate::gadget::Integrator, x: &[f64], y: &[f64]) -> Option<Line> {
    let g = crate::gadget::Integrator { y0: 0.0, ..*g };
    let f = g.quick_fit(x, y)?;
    Some(Line { intercept: f.coeffs[0], slope: f.coeffs[1], r2: f.r2.unwrap_or(1.0) })
}

#[test]
fn statistics_and_quick_fit_work_on_the_rows_inside_the_range() {
    // The sample's "up" column: 2.5, 4.5, 6.5, 8.5 at t = 1..4 (y = 2t + 0.5).
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartStatisticsGadget { graph }, &ctx);
    settle(&mut h);
    let mut g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::Statistics);
    (g.x0, g.x1) = (0.5, 3.5);
    let (x, y) = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let s = g.stats(&x, &y).unwrap();
    assert_eq!((s.n, s.mean, s.min, s.max), (3, 4.5, 2.5, 6.5));
    assert!((s.sd - 2.0).abs() < 1e-12);
    h.state_mut().apply(Action::StartQuickFit { graph }, &ctx);
    settle(&mut h);
    let mut f = h.state().graphs[&graph].gadget.unwrap();
    assert_eq!(f.kind, GadgetKind::QuickFit);
    (f.x0, f.x1) = (0.5, 4.5);
    let l = line_of(&f, &x, &y).unwrap();
    assert!((l.slope - 2.0).abs() < 1e-12 && (l.intercept - 0.5).abs() < 1e-12 && (l.r2 - 1.0).abs() < 1e-12);
    (f.x0, f.x1) = (0.5, 1.5);
    assert!(line_of(&f, &x, &y).is_none(), "one point");
}

#[test]
fn statistics_leaves_out_rows_on_the_range_ends_and_quick_fit_opens_at_20_to_70_percent() {
    // Measured in Origin: x = 0..20 step 1 with the range 5 to 15 counted 9 rows (6 to 14), mean 10, SD 2.73861.
    let x: Vec<f64> = (0..=20).map(f64::from).collect();
    let y = x.clone();
    let g = crate::gadget::Integrator {
        kind: GadgetKind::Statistics,
        layer: 0,
        plot: 0,
        x0: 5.0,
        x1: 15.0,
        y0: 0.0,
        y1: 1.0,
        end_point_baseline: false,
        circle: false,
        absolute: false,
        snap: false,
        keep_graph: false,
        di: Default::default(),
        rise: Default::default(),
        hide_asymptotes: false,
    };
    let s = g.stats(&x, &y).unwrap();
    assert_eq!((s.n, s.mean), (9, 10.0));
    assert!((s.sd - 2.738_612_787).abs() < 1e-8);
    // The default range of both gadgets: 20 % to 70 % of the X axis.
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    let geom = argos_plot::layout_geometry(project(&h), graph).unwrap().remove(0);
    for (action, kind) in [
        (Action::StartStatisticsGadget { graph }, GadgetKind::Statistics),
        (Action::StartQuickFit { graph }, GadgetKind::QuickFit),
    ] {
        h.state_mut().apply(action, &ctx);
        settle(&mut h);
        let g = h.state().graphs[&graph].gadget.unwrap();
        assert_eq!(g.kind, kind);
        assert!((g.x0 - geom.x.from_unit(0.2)).abs() < 1e-9 && (g.x1 - geom.x.from_unit(0.7)).abs() < 1e-9);
    }
}

#[test]
fn quick_fit_of_a_line_gives_intercept_slope_and_x_intercept_as_measured() {
    // Measured: y = 2 + 3x reads Intercept 2, Slope 3, X Intercept -0.66667; y = x^2 on 0.5..8 (step 0.1) gives
    // slope 8.5 (twice the mean X) and intercept -13.25.
    let x: Vec<f64> = (0..=100).map(|i| f64::from(i) * 0.1).collect();
    let mut g = crate::gadget::Integrator {
        kind: GadgetKind::QuickFit,
        layer: 0,
        plot: 0,
        x0: 0.45,
        x1: 8.05,
        y0: 0.0,
        y1: 1.0,
        end_point_baseline: false,
        circle: false,
        absolute: false,
        snap: false,
        keep_graph: false,
        di: Default::default(),
        rise: Default::default(),
        hide_asymptotes: false,
    };
    let line: Vec<f64> = x.iter().map(|v| 2.0 + 3.0 * v).collect();
    let l = line_of(&g, &x, &line).unwrap();
    assert!((l.intercept - 2.0).abs() < 1e-9 && (l.slope - 3.0).abs() < 1e-9);
    assert!((-l.intercept / l.slope + 0.666_667).abs() < 1e-6);
    let sq: Vec<f64> = x.iter().map(|v| v * v).collect();
    g.x1 = 8.05;
    let p = line_of(&g, &x, &sq).unwrap();
    assert!((p.slope - 8.5).abs() < 1e-9 && (p.intercept + 13.25).abs() < 1e-9);
    // T762: a constant has no slope and no scatter, not those of the rounding of its sum.
    let flat = vec![0.1; x.len()];
    let (l, s) = (line_of(&g, &x, &flat).unwrap(), g.stats(&x, &flat).unwrap());
    assert_eq!((l.intercept, l.slope, l.r2, s.mean, s.sd), (0.1, 0.0, 1.0, 0.1, 0.0));
}

/// The sample's gadget of `kind` on graph `graph`, with the range set to `(x0, x1)`.
fn open_with_range(h: &mut Harness<'static, ArgosApp>, graph: WindowId, kind: GadgetKind, range: (f64, f64)) {
    let ctx = h.ctx.clone();
    let action = match kind {
        GadgetKind::Statistics => Action::StartStatisticsGadget { graph },
        _ => Action::StartQuickFit { graph },
    };
    h.state_mut().apply(action, &ctx);
    settle(h);
    let g = h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap();
    (g.x0, g.x1) = range;
}

fn centre(h: &Harness<'static, ArgosApp>, graph: WindowId) -> egui::Pos2 {
    h.state().graphs[&graph].gadget_rect.unwrap().center()
}

fn gadget(h: &Harness<'static, ArgosApp>, graph: WindowId) -> crate::gadget::Integrator {
    h.state().graphs[&graph].gadget.expect("the gadget is open")
}

fn last_result(h: &Harness<'static, ArgosApp>) -> Vec<String> {
    h.state().logs.results.last().expect("a Results Log block").lines.clone()
}

#[test]
fn new_output_of_statistics_prints_the_rows_on_screen_to_the_results_log() {
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::Statistics, (0.5, 3.5));
    let revision = h.state().doc.revision();
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
    settle(&mut h);
    // Rows 1 to 3 (x = 1, 2, 3) hold 2.5, 4.5, 6.5; the table has no sheet, so the document does not change.
    let lines = last_result(&h);
    let want = [
        "Input Range Index\t[1:3]",
        "N\t3",
        "Sum\t13.5",
        "Mean\t4.5",
        "Median\t4.5",
        "SD\t2",
        "Minimum\t2.5",
        "Maximum\t6.5",
    ];
    assert_eq!(lines.len(), 9, "{lines:?}");
    assert!(lines[0].starts_with("Dataset Identifier\t"), "{lines:?}");
    assert_eq!(&lines[1..], &want, "{lines:?}");
    assert_eq!(h.state().doc.revision(), revision, "no sheet, no undo step");
    assert_eq!(h.state().logs.results.last().unwrap().title, "Statistics");
}

#[test]
fn fix_roi_position_toggles_and_expand_takes_every_row_into_new_output() {
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::Statistics, (0.5, 3.5));
    for on in [true, false] {
        h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::ToggleFixed }, &ctx);
        settle(&mut h);
        assert_eq!(h.state().graphs[&graph].gadget.unwrap().rise.fixed, on);
    }
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::ExpandRange }, &ctx);
    settle(&mut h);
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
    settle(&mut h);
    assert_eq!(last_result(&h)[2], "N\t4");
    assert_eq!(last_result(&h)[1], "Input Range Index\t[1:4]");
}

#[test]
fn fix_roi_position_keeps_the_statistics_range_still_when_dragged() {
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::Statistics, (0.5, 3.5));
    // Not fixed: dragging the range moves it.
    let before = gadget(&h, graph);
    let at = centre(&h, graph);
    drag(&mut h, at, at + egui::vec2(30.0, 0.0));
    settle(&mut h);
    assert!(gadget(&h, graph).x0 > before.x0, "a free range moves");
    // Fix ROI Position on: the same drag leaves both edges where they are.
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::ToggleFixed }, &ctx);
    settle(&mut h);
    let before = gadget(&h, graph);
    let at = centre(&h, graph);
    drag(&mut h, at, at + egui::vec2(30.0, 0.0));
    settle(&mut h);
    let after = gadget(&h, graph);
    assert_eq!((after.x0, after.x1), (before.x0, before.x1), "a fixed range does not move");
}

#[test]
fn statistics_rows_start_at_the_first_row_the_plot_draws() {
    // Set As Begin on worksheet row 2 (0-based 1; the gadget measures only the rows the plot draws, T87).
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    let y = project(&h).graph(graph).unwrap().layers[0].plots[0].y;
    h.state_mut().doc.apply("Set As Begin", |p| {
        p.set_data_range_end(&[y], argos_core::data_range::RangeEnd::Begin, 1).unwrap();
    });
    open_with_range(&mut h, graph, GadgetKind::Statistics, (0.5, 3.5));
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
    settle(&mut h);
    let lines = last_result(&h);
    assert_eq!(lines[1], "Input Range Index\t[2:3]", "{lines:?}");
    assert_eq!(lines[2], "N\t2", "{lines:?}");
}

#[test]
fn change_data_switches_the_measured_plot_and_fit_order_is_kept() {
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    // A second plot of the layer: the column "down" (30.5, 20.5, 10.5, 0.5 at t = 1..4).
    let down = sheet(&h).column_by_name("down").unwrap().id;
    h.state_mut().doc.apply("Add plot", |p| p.add_plot(graph, 0, down).unwrap());
    open_with_range(&mut h, graph, GadgetKind::Statistics, (0.5, 4.5));
    // Change Data to a plot the layer does not have is refused; to the second plot it works.
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::ChangeData(5) }, &ctx);
    settle(&mut h);
    assert_eq!(gadget(&h, graph).plot, 0);
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::ChangeData(1) }, &ctx);
    settle(&mut h);
    assert_eq!(gadget(&h, graph).plot, 1);
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
    settle(&mut h);
    let lines = last_result(&h);
    assert!(lines[0].contains("down"), "{lines:?}");
    // SD of 30.5, 20.5, 10.5, 0.5 is sqrt(500 / 3) = 12.9099.
    let rows: Vec<&str> = lines[2..].iter().map(String::as_str).collect();
    assert_eq!(
        rows,
        ["N\t4", "Sum\t62", "Mean\t15.5", "Median\t15.5", "SD\t12.9099", "Minimum\t0.5", "Maximum\t30.5"],
        "{lines:?}"
    );
    // Quick Fit: started on the first plot (order 1, the measured line: y = 2 t + 0.5 there), then Change Data and
    // a higher order, which keep each other.
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (0.5, 4.5));
    let up = crate::gadget::plot_xy(project(&h), graph, 0, 0).unwrap();
    let line = line_of(&gadget(&h, graph), &up.0, &up.1).unwrap();
    assert!((line.intercept - 0.5).abs() < 1e-9 && (line.slope - 2.0).abs() < 1e-9, "{}", line.slope);
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::ChangeData(1) }, &ctx);
    settle(&mut h);
    let revision = h.state().doc.revision();
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FitOrder(3) }, &ctx);
    settle(&mut h);
    let g = gadget(&h, graph);
    assert_eq!((g.plot, g.fit_order()), (1, 3));
    assert_eq!(h.state().doc.revision(), revision, "a fit changes no document");
}

#[test]
fn quick_fit_orders_give_the_polynomial_and_its_label() {
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (-1.0, 11.0));
    let x: Vec<f64> = (0..=100).map(|i| f64::from(i) * 0.1).collect();
    let y: Vec<f64> = x.iter().map(|v| 1.0 + 2.0 * v + 3.0 * v * v).collect();
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FitOrder(2) }, &ctx);
    settle(&mut h);
    let mut g = h.state().graphs[&graph].gadget.unwrap();
    let f = g.quick_fit(&x, &y).expect("a quadratic fits");
    for (c, want) in f.coeffs.iter().zip([1.0, 2.0, 3.0]) {
        assert!((c - want).abs() < 1e-9, "{:?}", f.coeffs);
    }
    // The label of a higher order names the function and lists Intercept, B1, B2 two to a line.
    assert_eq!(
        crate::gadget::Integrator::quick_fit_label(Some(&f), x.len(), 2),
        "Function = Quadratic\nIntercept = 1, B1 = 2\nB2 = 3"
    );
    // Order 1 keeps the measured line, with literal numbers: y = 2 + 3x gives 2 and 3, and X Intercept -2/3.
    g.y0 = 0.0;
    let line: Vec<f64> = x.iter().map(|v| 2.0 + 3.0 * v).collect();
    let (l, p) = (line_of(&g, &x, &line).unwrap(), g.quick_fit(&x, &line).unwrap());
    assert!((p.coeffs[0] - 2.0).abs() < 1e-9 && (p.coeffs[1] - 3.0).abs() < 1e-9, "{:?}", p.coeffs);
    assert!((l.intercept - 2.0).abs() < 1e-9 && (l.slope - 3.0).abs() < 1e-9);
    assert_eq!(
        crate::gadget::Integrator::quick_fit_label(Some(&p), x.len(), 1),
        "Intercept = 2, Slope = 3\nX Intercept = -0.666667"
    );
    // Too few points for the order, and a repeated X: refused, not a made-up fit.
    g.y0 = 7.0;
    (g.x0, g.x1) = (-1.0, 5.0);
    let five: Vec<f64> = (0..5).map(f64::from).collect();
    assert!(g.quick_fit(&five, &five).is_none(), "five points cannot give a seventh order");
    assert_eq!(crate::gadget::Integrator::quick_fit_label(None, 5, 7), "Quick Fit: too few points in the range");
    g.y0 = 2.0;
    (g.x0, g.x1) = (-1.0, 1.0);
    assert!(g.quick_fit(&[0.0, 0.0, 0.0, 0.0, 1.0, 1.0], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0]).is_none());
}

#[test]
fn a_badly_scaled_x_is_fitted_right_or_refused() {
    // Years 1990 to 2020: the quadratic 1 + 0.5 t + 0.2 t^2 (t = (year - 2005) / 15) has the exact coefficients
    // 3507.522, -3.531111 and 0.000888889 at the origin; the printed powers of x cancel at seventh order.
    let years: Vec<f64> = (1990..=2020).map(f64::from).collect();
    let y: Vec<f64> = years
        .iter()
        .map(|x| {
            let t = (x - 2005.0) / 15.0;
            1.0 + 0.5 * t + 0.2 * t * t
        })
        .collect();
    let sine: Vec<f64> = years.iter().map(|x| ((x - 2005.0) / 15.0 * 3.0).sin()).collect();
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (1980.0, 2030.0));
    let mut g = h.state().graphs[&graph].gadget.unwrap();
    g.y0 = 2.0;
    let f = g.quick_fit(&years, &y).expect("the quadratic is well scaled enough at second order");
    assert!((f.coeffs[0] - 3507.522).abs() < 0.01, "{:?}", f.coeffs);
    assert!((f.coeffs[1] + 3.531111).abs() < 1e-5, "{:?}", f.coeffs);
    assert!((f.coeffs[2] - 0.000888889).abs() < 1e-9, "{:?}", f.coeffs);
    // Seventh order on the same years, exact or sine: refused, and the label says so.
    g.y0 = 7.0;
    assert!(g.quick_fit(&years, &y).is_none(), "the printed coefficients would be wrong");
    assert!(g.quick_fit(&years, &sine).is_none());
    assert_eq!(
        crate::gadget::Integrator::quick_fit_label(None, years.len(), 7),
        "Quick Fit: cannot be fitted accurately in the range"
    );
}

#[test]
fn a_straight_line_is_never_refused_and_flat_data_fit_at_every_order() {
    let mut h = start(vec![data_file("stats-fit-gadgets")]);
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (0.0, 11.0));
    let mut g = h.state().graphs[&graph].gadget.unwrap();
    let label = |g: &crate::gadget::Integrator, x: &[f64], y: &[f64]| {
        crate::gadget::Integrator::quick_fit_label(g.quick_fit(x, y).as_ref(), x.len(), g.fit_order())
    };
    let x: Vec<f64> = (1..=10).map(f64::from).collect();
    // Nearly flat data: the slope is the exact 0.035 / 82.5.
    g.y0 = 1.0;
    let nearly = [1000.12, 1000.15, 1000.11, 1000.14, 1000.13, 1000.12, 1000.16, 1000.11, 1000.14, 1000.13];
    assert!(label(&g, &x, &nearly).starts_with("Intercept = 1000.13, Slope = 0.000424242\n"));
    let offset: Vec<f64> = x.iter().map(|v| 1234567.0 + v).collect();
    let f = g.quick_fit(&x, &offset).expect("a line on a large Y");
    assert!((f.coeffs[0] - 1234567.0).abs() < 1e-6 && (f.coeffs[1] - 1.0).abs() < 1e-9, "{:?}", f.coeffs);
    // Constants, at order 1 and at the higher orders: the constant, and exactly 0 for the rest.
    for order in 1..=7_u8 {
        g.y0 = f64::from(order);
        for c in [1234.5678, 1234567.0] {
            let f = g.quick_fit(&x, &[c; 10]).unwrap_or_else(|| panic!("constant {c} at order {order}"));
            assert!((f.coeffs[0] - c).abs() < 1e-9 && f.coeffs[1..].iter().all(|v| *v == 0.0), "{:?}", f.coeffs);
        }
    }
    g.y0 = 2.0;
    assert_eq!(label(&g, &x, &[1234.5678; 10]), "Function = Quadratic\nIntercept = 1234.57, B1 = 0\nB2 = 0");
    // Day numbers: the line goes through the data and the slope is right.
    g.y0 = 1.0;
    (g.x0, g.x1) = (2459999.0, 2460031.0);
    let days: Vec<f64> = (0..=30).map(|i| 2460000.0 + f64::from(i)).collect();
    let y: Vec<f64> = (0..=30).map(|i| 2.0 + 0.5 * f64::from(i)).collect();
    let f = g.quick_fit(&days, &y).expect("a line on day numbers");
    assert!((f.coeffs[1] - 0.5).abs() < 1e-9 && (f.coeffs[0] + 1229998.0).abs() < 1e-3, "{:?}", f.coeffs);
    assert!((f.eval(2460030.0) - 17.0).abs() < 1e-9);
}

#[test]
fn quick_fit_menu_offers_the_seven_functions_with_a_tick_and_fix_roi() {
    let plots = vec![(0usize, "up".to_string()), (1, "down".to_string())];
    let menu = crate::menus::quick_fit_gadget_menu(&plots, 0, 2, false);
    let functions = menu
        .iter()
        .find_map(|e| match e {
            crate::menus::Entry::Submenu(s) if s.label == "Change Function" => Some(&s.entries),
            _ => None,
        })
        .expect("a Change Function submenu");
    assert_eq!(functions.len(), 7);
    let names: Vec<String> = functions
        .iter()
        .map(|e| match e {
            crate::menus::Entry::Item(i) => {
                assert!(i.cmd.is_some(), "{} is working", i.label);
                i.label.clone()
            }
            _ => panic!("a function is an item"),
        })
        .collect();
    assert_eq!(names[1], "\u{2713} Quadratic");
    assert_eq!(names[6], "7th Order");
    assert!(menu.iter().any(|e| matches!(e, crate::menus::Entry::Item(i)
        if i.label == "Fix ROI Position" && i.cmd == Some(crate::menus::Cmd::Gadget(crate::gadget::GadgetOp::ToggleFixed)))));
}

#[test]
fn statistics_menu_offers_new_output_expand_and_fix_roi() {
    let plots = vec![(0usize, "up".to_string())];
    let menu = crate::menus::statistics_gadget_menu(&plots, 0, true);
    let item = |label: &str| {
        menu.iter().find_map(|e| match e {
            crate::menus::Entry::Item(i) if i.label.ends_with(label) => Some(i.cmd.clone()),
            _ => None,
        })
    };
    assert_eq!(item("New Output (O)"), Some(Some(crate::menus::Cmd::Gadget(crate::gadget::GadgetOp::NewOutput))));
    assert!(item("Expand to Full Plot(s) Range").is_some_and(|c| c.is_some()));
    assert_eq!(item("Fix ROI Position"), Some(Some(crate::menus::Cmd::Gadget(crate::gadget::GadgetOp::ToggleFixed))));
}

/// The Find X/Y window of a gadget: the two tables of the fit of its range, written as sheets (T779).
fn find_values(h: &Harness<'static, ArgosApp>, name: &str) -> Vec<Vec<f64>> {
    let sheet = project(h).workbooks().next().unwrap().sheets.iter().find(|s| s.name == name).expect("the sheet");
    sheet.columns.iter().map(|c| c.numeric().unwrap_or(&[]).to_vec()).collect()
}

#[test]
fn find_xy_of_quick_fit_writes_the_two_tables_of_the_range_fit() {
    // up = 2 t + 0.5 on t = 1 to 4: Y 5.5 gives X 2.5, and X 10 gives Y 20.5.
    let mut h = start(vec![data_file("quick-find-xy")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (0.5, 4.5));
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FindXY }, &ctx);
    settle(&mut h);
    let find = h.state().gadget_find.as_ref().expect("the Find X/Y window opens");
    assert_eq!(find.name, "Linear");
    assert!(find.line && find.find_x.on && find.find_y.on, "both tables are ticked");
    let before = project(&h).workbooks().next().unwrap().sheets.len();
    h.state_mut().gadget_find.as_mut().unwrap().find_x.values = "5.5".into();
    h.state_mut().gadget_find.as_mut().unwrap().find_y.values = "10".into();
    h.state_mut().find_xy_gadget_ok();
    settle(&mut h);
    assert!(h.state().gadget_find.is_none(), "OK closes the window");
    assert_eq!(project(&h).workbooks().next().unwrap().sheets.len(), before + 2);
    let x = find_values(&h, "FitLinearFindXfromY1");
    assert!((x[1][0] - 2.5).abs() < 1e-9, "{x:?}");
    let y = find_values(&h, "FitLinearFindYfromX1");
    assert!((y[1][0] - 20.5).abs() < 1e-9, "{y:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Find X/Y"));
}

#[test]
fn find_xy_of_quick_fit_follows_the_order_and_keeps_its_sheets_when_the_range_moves() {
    let mut h = start(vec![data_file("quick-find-xy-order")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (0.5, 4.5));
    // A quadratic through a line: the square term is 0, so the same X.
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FitOrder(2) }, &ctx);
    settle(&mut h);
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FindXY }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().gadget_find.as_ref().unwrap().name, "Polynomial, order 2");
    h.state_mut().gadget_find.as_mut().unwrap().find_x.values = "5.5".into();
    h.state_mut().gadget_find.as_mut().unwrap().find_y.on = false;
    h.state_mut().find_xy_gadget_ok();
    settle(&mut h);
    let x = find_values(&h, "FitPolynomialFindXfromY1");
    assert!((x[1][0] - 2.5).abs() < 1e-6, "{x:?}");
    // The range moves afterwards: the sheet keeps its curve and its numbers.
    let g = h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap();
    (g.x0, g.x1) = (0.5, 2.5);
    settle(&mut h);
    assert_eq!(find_values(&h, "FitPolynomialFindXfromY1")[1][0], x[1][0]);
}

#[test]
fn find_xy_without_a_fit_in_the_range_opens_nothing() {
    let mut h = start(vec![data_file("quick-find-xy-empty")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (100.0, 200.0));
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FindXY }, &ctx);
    settle(&mut h);
    assert!(h.state().gadget_find.is_none());
    assert!(h.state().status.contains("no fit in the range"), "{}", h.state().status);
}

#[test]
fn find_xy_is_a_live_entry_of_the_quick_fit_and_sigmoid_menus() {
    use crate::gadget::GadgetOp;
    let has = |entries: Vec<crate::menus::Entry>| {
        entries.iter().any(|e| {
            matches!(e, crate::menus::Entry::Item(i) if i.label == "Find X/Y..." && i.cmd == Some(menus::Cmd::Gadget(GadgetOp::FindXY)))
        })
    };
    let plots = [(0usize, "up".to_string())];
    assert!(has(crate::menus::quick_fit_gadget_menu(&plots, 0, 1, false)));
    assert!(has(crate::menus::sigmoid_gadget_menu("Boltzmann", &plots, 0, false, true)));
}

#[test]
fn find_xy_window_follows_the_order_and_closes_with_its_fit() {
    let mut h = start(vec![data_file("quick-find-xy-live")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (0.5, 4.5));
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FindXY }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().gadget_find.as_ref().unwrap().name, "Linear");
    // The window is not modal: the order changes while it is open, and its label follows.
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FitOrder(2) }, &ctx);
    settle(&mut h);
    let find = h.state().gadget_find.as_ref().expect("the window stays open");
    assert_eq!((find.name.as_str(), find.line), ("Polynomial, order 2", false));
    // Another kind of gadget on the same graph has no Find X/Y: the window closes.
    h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap().kind = GadgetKind::Integrate;
    settle(&mut h);
    assert!(h.state().gadget_find.is_none());
}

#[test]
fn find_xy_window_stays_open_when_the_range_loses_its_fit() {
    let mut h = start(vec![data_file("quick-find-xy-lost")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (0.5, 4.5));
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FindXY }, &ctx);
    settle(&mut h);
    let g = h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap();
    (g.x0, g.x1) = (100.0, 200.0);
    settle(&mut h);
    let find = h.state_mut().gadget_find.as_mut().expect("the window stays open");
    find.find_x.values = "5.5".into();
    find.find_y.on = false;
    let sheets = |h: &Harness<'static, ArgosApp>| project(h).workbooks().map(|b| b.sheets.len()).sum::<usize>();
    let before = sheets(&h);
    h.state_mut().find_xy_gadget_ok();
    settle(&mut h);
    let find = h.state().gadget_find.as_ref().expect("OK without a fit leaves the window open");
    assert_eq!(find.problem.as_deref(), Some("There is no fit in the range."));
    assert_eq!(sheets(&h), before, "nothing is written");
}

#[test]
fn find_xy_ok_names_the_sheets_it_added() {
    let mut h = start(vec![data_file("quick-find-xy-names")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    open_with_range(&mut h, graph, GadgetKind::QuickFit, (0.5, 4.5));
    h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::FindXY }, &ctx);
    settle(&mut h);
    h.state_mut().find_xy_gadget_ok();
    settle(&mut h);
    assert_eq!(h.state().status, "Find X/Y: added FitLinearFindXfromY1, FitLinearFindYfromX1");
}

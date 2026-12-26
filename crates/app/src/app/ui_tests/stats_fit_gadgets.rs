//! Gadgets > Statistics and Quick Fit (T143, graphing "Statistics and Quick Fit gadgets").

use super::*;
use crate::gadget::GadgetKind;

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
    let l = f.line_fit(&x, &y).unwrap();
    assert!((l.slope - 2.0).abs() < 1e-12 && (l.intercept - 0.5).abs() < 1e-12 && (l.r2 - 1.0).abs() < 1e-12);
    (f.x0, f.x1) = (0.5, 1.5);
    assert!(f.line_fit(&x, &y).is_none(), "one point");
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
        di: Default::default(),
        rise: Default::default(),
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
        di: Default::default(),
        rise: Default::default(),
    };
    let line: Vec<f64> = x.iter().map(|v| 2.0 + 3.0 * v).collect();
    let l = g.line_fit(&x, &line).unwrap();
    assert!((l.intercept - 2.0).abs() < 1e-9 && (l.slope - 3.0).abs() < 1e-9);
    assert!((-l.intercept / l.slope + 0.666_667).abs() < 1e-6);
    let sq: Vec<f64> = x.iter().map(|v| v * v).collect();
    g.x1 = 8.05;
    let p = g.line_fit(&x, &sq).unwrap();
    assert!((p.slope - 8.5).abs() < 1e-9 && (p.intercept + 13.25).abs() < 1e-9);
    // T762: a constant has no slope and no scatter, not those of the rounding of its sum.
    let flat = vec![0.1; x.len()];
    let (l, s) = (g.line_fit(&x, &flat).unwrap(), g.stats(&x, &flat).unwrap());
    assert_eq!((l.intercept, l.slope, l.r2, s.mean, s.sd), (0.1, 0.0, 1.0, 0.1, 0.0));
}

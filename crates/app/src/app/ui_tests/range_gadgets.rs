//! Change Data, Fix ROI Position and Expand to Full Plot(s) Range on the range gadgets that offer them (T142; graphing.md
//! "Gadget menus"). Each gadget is opened on two curves of one layer, "v" (plot 1) and "w" (plot 2).

use super::*;
use crate::gadget::{GadgetKind, GadgetOp, Integrator};

type App = Harness<'static, ArgosApp>;

/// A graph of two curves over t = 0, 0.1 ... 12: "v" rises from 0 to 10 between t = 2 and 4 and falls back between 8
/// and 9, "w" rises from 1 to 5 between 3 and 5 and stays.
fn two_curves(tag: &str) -> (App, WindowId) {
    let mut text = String::from("t,v,w\n");
    for i in 0..=120 {
        let t = f64::from(i) / 10.0;
        let v = (10.0 * (t - 2.0) / 2.0).clamp(0.0, 10.0) - (10.0 * (t - 8.0)).clamp(0.0, 10.0);
        let w = 1.0 + (2.0 * (t - 3.0)).clamp(0.0, 4.0);
        text.push_str(&format!("{t},{v},{w}\n"));
    }
    let mut h = start(vec![csv_file(&format!("range-{tag}"), tag, &text)]);
    show_window(&mut h, &format!("Graph1 - {tag}"));
    let graph = graph(&h).id;
    (h, graph)
}

fn gadget(h: &App, graph: WindowId) -> Integrator {
    h.state().graphs[&graph].gadget.expect("the gadget is open")
}

fn set_range(h: &mut App, graph: WindowId, x0: f64, x1: f64) {
    let g = h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap();
    (g.x0, g.x1) = (x0, x1);
    settle(h);
}

/// Opens the gadget by its Action, and its settings window when it has one (Interpolate's), with OK.
fn open_gadget(h: &mut App, graph: WindowId, start: fn(WindowId) -> Action) {
    let ctx = h.ctx.clone();
    h.state_mut().apply(start(graph), &ctx);
    settle(h);
    if h.state().gadget_prefs.is_some() {
        click(h, "OK");
    }
}

/// Right-clicks the range and chooses `entry` (a label as the menu shows it).
fn gadget_menu(h: &mut App, graph: WindowId, entry: &str) {
    h.state_mut().focus(graph);
    settle(h);
    pause(h);
    right_click_at(h, range_center(h, graph));
    click(h, entry);
}

/// A point low in the range: the FFT gadget's floating FFTPREVIEW window lies over the middle of the graph.
fn range_center(h: &App, graph: WindowId) -> egui::Pos2 {
    let r = h.state().graphs[&graph].gadget_rect.expect("the gadget is drawn");
    egui::pos2(r.center().x, r.bottom() - 10.0)
}

/// Change Data > Plot(2): w switches the measured curve and keeps the range and the gadget's own settings.
fn change_data_to_second_plot(h: &mut App, graph: WindowId) {
    h.state_mut().focus(graph);
    settle(h);
    pause(h);
    right_click_at(h, range_center(h, graph));
    click(h, "Change Data \u{23f5}");
    click(h, "Plot(2): w");
    assert_eq!(gadget(h, graph).plot, 1);
}

/// The menu's Change Data, Fix ROI Position and Expand work, and Fix ROI Position stops dragging, on `kind`.
fn check_range_menus(kind: GadgetKind, start: fn(WindowId) -> Action, tag: &str) -> (App, WindowId) {
    let (mut h, graph) = two_curves(tag);
    open_gadget(&mut h, graph, start);
    assert_eq!(gadget(&h, graph).kind, kind);
    // Right of the floating windows of FFT and Differentiate (they cover the left middle of the graph).
    set_range(&mut h, graph, 6.0, 9.0);
    let undo = h.state().doc.undo_label().map(String::from);
    change_data_to_second_plot(&mut h, graph);
    assert_eq!(h.state().doc.undo_label().map(String::from), undo, "Change Data makes no undo step");
    let before = gadget(&h, graph);
    assert_eq!((before.x0, before.x1), (6.0, 9.0), "the range stays");
    // Fix ROI Position: the range does not move; untick it and the same drag moves x0.
    gadget_menu(&mut h, graph, "Fix ROI Position");
    let c = range_center(&h, graph);
    drag(&mut h, c, c + egui::vec2(30.0, 0.0));
    assert_eq!((gadget(&h, graph).x0, gadget(&h, graph).x1), (before.x0, before.x1), "a fixed range does not move");
    gadget_menu(&mut h, graph, "\u{2713} Fix ROI Position");
    let c = range_center(&h, graph);
    drag(&mut h, c, c + egui::vec2(30.0, 0.0));
    assert!(gadget(&h, graph).x0 > before.x0, "a free range moves");
    // Expand takes in every row of the plot.
    gadget_menu(&mut h, graph, "Expand to Full Plot(s) Range");
    let g = gadget(&h, graph);
    assert!(g.x0 < 0.0 && g.x1 > 12.0, "{g:?}");
    (h, graph)
}

#[test]
fn fft_change_data_fix_roi_and_expand_work() {
    check_range_menus(GadgetKind::Fft, |graph| Action::StartFft { graph }, "fft-range");
}

#[test]
fn quick_peaks_change_data_fix_roi_and_expand_work() {
    check_range_menus(GadgetKind::QuickPeaks, |graph| Action::StartQuickPeaks { graph }, "peaks-range");
}

#[test]
fn differentiate_change_data_and_fix_roi_work() {
    check_range_menus(GadgetKind::Differentiate, |graph| Action::StartDifferentiate { graph }, "diff-range");
}

#[test]
fn interpolate_change_data_and_fix_roi_work() {
    check_range_menus(GadgetKind::Interpolate, |graph| Action::StartInterpolate { graph }, "interp-range");
}

#[test]
fn sigmoid_change_data_keeps_the_function_and_expand_takes_every_row() {
    let (mut h, graph) = two_curves("sigmoid-range");
    open_gadget(&mut h, graph, |graph| Action::StartSigmoid { graph });
    assert_eq!(gadget(&h, graph).kind, GadgetKind::Sigmoid);
    gadget_menu(&mut h, graph, "Change Function \u{23f5}");
    click(&mut h, "Hill");
    assert_eq!(gadget(&h, graph).sigmoid_function(), "Hill");
    change_data_to_second_plot(&mut h, graph);
    assert_eq!(gadget(&h, graph).sigmoid_function(), "Hill", "the function is kept on the new curve");
    gadget_menu(&mut h, graph, "Fix ROI Position");
    let before = gadget(&h, graph);
    let c = range_center(&h, graph);
    drag(&mut h, c, c + egui::vec2(30.0, 0.0));
    assert_eq!((gadget(&h, graph).x0, gadget(&h, graph).x1), (before.x0, before.x1));
    // Expand also moves a fixed range.
    gadget_menu(&mut h, graph, "Expand to Full Plot(s) Range");
    let g = gadget(&h, graph);
    assert!(g.x0 < 0.0 && g.x1 > 12.0, "{g:?}");
}

/// Change Data lists only the plots whose Y column holds numbers: "w" turned to text is not offered, and the
/// command for it (given anyway) leaves the measured plot as it is and keeps the gadget on the page.
#[test]
fn change_data_does_not_offer_or_switch_to_a_plot_without_numbers() {
    let (mut h, graph) = two_curves("text-range");
    h.state_mut().doc.apply("Test edit", move |p| {
        let id = p.graph(graph).unwrap().layers[0].plots[1].y;
        let texts = (0..121).map(|i| format!("cell {i}")).collect();
        p.column_mut(id).unwrap().data = argos_core::ColumnData::Text(std::sync::Arc::new(texts));
    });
    settle(&mut h);
    open_gadget(&mut h, graph, |graph| Action::StartFft { graph });
    h.state_mut().focus(graph);
    settle(&mut h);
    pause(&mut h);
    let c = range_center(&h, graph);
    right_click_at(&mut h, c);
    click(&mut h, "Change Data \u{23f5}");
    assert!(!not_toolbar(&h, "Plot(1)").is_empty(), "the numeric plot is offered");
    assert!(not_toolbar(&h, "Plot(2)").is_empty(), "a plot without numbers is not offered");
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Gadget { graph, op: GadgetOp::ChangeData(1) }, &ctx);
    settle(&mut h);
    assert_eq!(gadget(&h, graph).plot, 0, "the measured plot is kept");
}

/// Expand on a logarithmic X axis (x = 1 ... 1000): the ends stay positive and beyond the data, where a linear
/// 4 % pad would take x0 below zero and the range would collapse on the axis.
#[test]
fn expand_on_a_log_x_axis_keeps_both_ends_on_the_axis() {
    let mut text = String::from("x,y\n");
    for i in 1..=1000 {
        let x = f64::from(i);
        text.push_str(&format!("{x},{}\n", 10.0 + 90.0 * x / (x + 30.0)));
    }
    let mut h = start(vec![csv_file("range-log", "dose", &text)]);
    show_window(&mut h, "Graph1 - dose");
    let graph = graph(&h).id;
    edit_graph(&mut h, |g| g.layers[0].x_axis.scale = ScaleKind::Log10);
    open_gadget(&mut h, graph, |graph| Action::StartSigmoid { graph });
    gadget_menu(&mut h, graph, "Expand to Full Plot(s) Range");
    let g = gadget(&h, graph);
    assert!(g.x0 > 0.0 && g.x0 < 1.0, "the start is a positive value below the first X: {g:?}");
    assert!(g.x1 > 1000.0 && g.x1.is_finite(), "the end is above the last X: {g:?}");
}

/// Expand on X axes that end at 0 or at 0 and 100 (reciprocal, percent scales): an end that the 4 % pad takes off the
/// axis stays at the data, the other keeps its pad, rows without a place on the axis do not count, and the range is
/// drawn over the whole curve.
#[test]
fn expand_on_reciprocal_and_percent_x_axes_keeps_both_ends_on_the_axis() {
    // 0 and 1 to 99: neither 0 nor the ends 1 - 3.92 and 99 + 3.92 have a place on a percent axis.
    let mut text = String::from("x,y\n");
    for i in 0..=99 {
        let x = f64::from(i);
        text.push_str(&format!("{x},{}\n", 10.0 + 90.0 * x / (x + 30.0)));
    }
    let mut h = start(vec![csv_file("range-limits", "dose", &text)]);
    show_window(&mut h, "Graph1 - dose");
    let graph = graph(&h).id;
    open_gadget(&mut h, graph, |graph| Action::StartSigmoid { graph });
    let ctx = h.ctx.clone();
    for (scale, x0, x1) in [
        (ScaleKind::Reciprocal, 1.0, 102.92),
        (ScaleKind::Probability, 1.0, 99.0),
        (ScaleKind::Probit, 1.0, 99.0),
        (ScaleKind::Logit, 1.0, 99.0),
        (ScaleKind::Weibull, 1.0, 99.0),
        // Ends at -273.14, far below the data: both ends keep their pad.
        (ScaleKind::OffsetReciprocal, -3.96, 102.96),
        (ScaleKind::Linear, -3.96, 102.96),
    ] {
        edit_graph(&mut h, move |g| {
            let axis = &mut g.layers[0].x_axis;
            (axis.scale, axis.min, axis.max) = (scale, Some(0.5), Some(99.5));
        });
        set_range(&mut h, graph, 20.0, 60.0);
        let before = h.state().graphs[&graph].gadget_rect.expect("the gadget is drawn").width();
        h.state_mut().apply(Action::Gadget { graph, op: GadgetOp::ExpandRange }, &ctx);
        settle(&mut h);
        let g = gadget(&h, graph);
        assert!((g.x0 - x0).abs() < 1e-9 && (g.x1 - x1).abs() < 1e-9, "{scale:?}: {g:?}");
        let after = h.state().graphs[&graph].gadget_rect.expect("the gadget is drawn").width();
        assert!(after > before + 1.0, "{scale:?}: the range is drawn wider: {before} to {after}");
    }
}

//! Plot Details > Box and > Distribution (T746).

use super::*;
use argos_core::distribution_look::{BoxLook, DistributionCurve};
use argos_core::graph::{FillUnderMode, PlotKind};

/// The usual window with the plots of its graph turned into `kind`, and Plot Details open.
fn details(tag: &str, kind: PlotKind) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    let (_, id) = window_ids(&h);
    h.state_mut().doc.apply("Plot type", |p| {
        for plot in &mut p.graph_mut(id).unwrap().layers[0].plots {
            plot.kind = kind;
        }
    });
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    h
}

#[test]
fn the_parts_of_a_box_chart_are_chosen_on_its_tab_with_undo() {
    let mut h = details("box-look", PlotKind::Box);
    click(&mut h, "Box");
    assert!(has_label(&h, "Mean Symbol") && has_label(&h, "Data Point Size"));
    click(&mut h, "Data Points");
    click(&mut h, "Box and Whiskers");
    click(&mut h, "Filled");
    click(&mut h, "OK");
    let look = graph(&h).layers[0].plots[0].decor.boxes.clone();
    assert!(look.show_points && !look.show_box && look.mean_filled);
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert_eq!(graph(&h).layers[0].plots[0].decor.boxes, BoxLook::default());
}

#[test]
fn a_histogram_gets_a_curve_on_its_distribution_tab() {
    let mut h = details("histogram-curve", PlotKind::Histogram);
    click(&mut h, "Distribution");
    assert!(!has_label(&h, "Curve Width"), "no curve yet");
    click(&mut h, "Curve Type");
    click(&mut h, "Lognormal");
    assert!(has_label(&h, "Curve Width"));
    click(&mut h, "OK");
    let curve = graph(&h).layers[0].plots[0].decor.distribution_curve.clone();
    assert_eq!(curve.map(|c| c.curve), Some(DistributionCurve::Lognormal));
}

#[test]
fn a_line_can_be_filled_to_the_next_plot() {
    let mut h = details("fill-next", PlotKind::Line);
    click(&mut h, "Line");
    click(&mut h, "Fill Area Under Curve");
    click(&mut h, "Fill mode");
    click(&mut h, "Fill to next data plot");
    assert!(has_label(&h, "Fill color"));
    click(&mut h, "OK");
    assert_eq!(graph(&h).layers[0].plots[0].decor.fill_under_mode, FillUnderMode::ToNextPlot);
}

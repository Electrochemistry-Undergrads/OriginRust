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

#[test]
fn the_ranges_and_the_shape_of_every_box_are_chosen_on_the_box_tab() {
    use argos_core::box_form::{BoxForm, BoxStyle, RangeKind};
    let mut h = details("box-form", PlotKind::Box);
    h.state_mut().doc.apply("Second box", |p| {
        let id = p.graphs().last().unwrap().id;
        let layer = &mut p.graph_mut(id).unwrap().layers[0];
        let copy = layer.plots[0].clone();
        layer.plots.push(copy);
    });
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Box");
    click(&mut h, "Style");
    click(&mut h, "Diamond Box");
    click(&mut h, "Box Range");
    click(&mut h, "SD");
    assert!(has_label(&h, "Box Coef") && !has_label(&h, "Box P"));
    click(&mut h, "Whisker Range");
    click(&mut h, "Confidence Interval");
    assert!(has_label(&h, "Whisker Probability (%)") && !has_label(&h, "Whisker Coef"));
    click(&mut h, "Width by Sample Size");
    click(&mut h, "Percentile");
    click(&mut h, "Max");
    click(&mut h, "Outliers");
    click(&mut h, "Own Shape");
    click(&mut h, "Connect Lines");
    click(&mut h, "Connect Median");
    click(&mut h, "OK");
    let forms: Vec<BoxForm> = graph(&h).layers[0].plots.iter().map(|p| p.decor.boxes.form.clone()).collect();
    assert!(forms.len() > 1 && forms.iter().all(|f| *f == forms[0]), "every box of the layer");
    let f = &forms[0];
    assert_eq!((f.style, f.range.kind, f.whisker.kind), (BoxStyle::Diamond, RangeKind::Sd, RangeKind::Confidence));
    assert!(f.width_by_size.is_some() && f.marks.max.is_some() && f.connect.median.is_some());
    assert!(f.outliers.extreme_shape.is_some());
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(graph(&h).layers[0].plots.iter().all(|p| p.decor.boxes.form.is_default()), "one step");
}

#[test]
fn bars_take_the_place_of_the_boxes() {
    use argos_core::box_form::{BarValue, RangeKind};
    let mut h = details("box-bars", PlotKind::Box);
    click(&mut h, "Box");
    assert!(has_label(&h, "Whisker Range"));
    click(&mut h, "Type");
    click(&mut h, "Bar");
    assert!(has_label(&h, "Error Bar Range") && !has_label(&h, "Whisker Range"));
    click(&mut h, "Represent");
    click(&mut h, "Median");
    click(&mut h, "Error Bar Range");
    click(&mut h, "Min-Max");
    click(&mut h, "OK");
    let bar = graph(&h).layers[0].plots[0].decor.boxes.form.bar.expect("bars");
    assert_eq!((bar.value, bar.error.kind), (BarValue::Median, RangeKind::MinMax));
    // a count starts without an error bar and can have one that is a distance
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Box");
    click(&mut h, "Represent");
    click(&mut h, "N");
    assert!(!has_label(&h, "Error Bar Coef"));
    click(&mut h, "Error Bar Range");
    assert!(!has_label(&h, "Geometric SD"));
    click(&mut h, "SE");
    click(&mut h, "OK");
    let bar = graph(&h).layers[0].plots[0].decor.boxes.form.bar.expect("bars");
    assert_eq!((bar.value, bar.error.kind), (BarValue::Count, RangeKind::Se));
}

#[test]
fn a_histogram_is_binned_and_scaled_on_its_data_tab() {
    use argos_core::distribution_look::{HistHeight, HistScale};
    use argos_core::graph::ScaleKind;
    let mut h = details("histogram-data", PlotKind::Histogram);
    // the tab, after the menu of the same name
    h.get_all_by_label("Data").last().expect("tab").click();
    settle(&mut h);
    click(&mut h, "Data Height");
    click(&mut h, "Density");
    click(&mut h, "Binning Scale Type");
    click(&mut h, "Log10");
    click(&mut h, "Binning");
    click(&mut h, "Number of Bins");
    assert!(has_label(&h, "Bins"));
    click(&mut h, "Auto Begin");
    click(&mut h, "OK");
    let layer = graph(&h).layers[0].clone();
    let hist = layer.plots[0].hist;
    assert_eq!((hist.height, hist.scale), (HistHeight::Density, HistScale::Log10));
    assert!(hist.bins.is_some() && hist.bin_size.is_none());
    assert!(hist.begin.is_some_and(|b| b > 0.0) && hist.end.is_none());
    assert_eq!(layer.x_axis.scale, ScaleKind::Log10);
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(graph(&h).layers[0].plots[0].hist.is_default(), "one step");
    assert_eq!(graph(&h).layers[0].x_axis.scale, ScaleKind::Linear);
}

#[test]
fn a_curve_takes_typed_parameters_and_a_table() {
    let mut h = details("histogram-params", PlotKind::Histogram);
    click(&mut h, "Distribution");
    click(&mut h, "Curve Type");
    click(&mut h, "Laplace");
    click(&mut h, "Auto Location mu");
    click(&mut h, "Show Parameter Table");
    click(&mut h, "Fill to Base");
    click(&mut h, "OK");
    let curve = graph(&h).layers[0].plots[0].decor.distribution_curve.clone().expect("curve");
    assert_eq!(curve.curve, DistributionCurve::Laplace);
    assert!(curve.p1.is_some() && curve.p2.is_none() && curve.show_table && curve.fill_to_base);
    // another distribution starts from its own estimates
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Distribution");
    click(&mut h, "Curve Type");
    click(&mut h, "Kernel Smooth");
    assert!(has_label(&h, "Extend (% bandwidth)"));
    click(&mut h, "OK");
    let curve = graph(&h).layers[0].plots[0].decor.distribution_curve.clone().expect("curve");
    assert!(curve.p1.is_none() && curve.show_table);
}

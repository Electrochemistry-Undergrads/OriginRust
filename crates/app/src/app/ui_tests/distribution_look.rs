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

/// The number boxes on screen, from the top.
fn boxes<'a>(h: &'a Harness<'static, ArgosApp>) -> Vec<egui_kittest::Node<'a>> {
    let mut all: Vec<_> = h.get_all_by_role(egui::accesskit::Role::SpinButton).collect();
    all.sort_by(|a, b| a.rect().min.y.total_cmp(&b.rect().min.y));
    all
}

/// Types into the `n`th number box, one key at a time.
fn type_into(h: &mut Harness<'static, ArgosApp>, n: usize, text: &str) {
    boxes(h)[n].click();
    settle(h);
    ctrl(h, egui::Key::A);
    for key in text.chars() {
        h.event(egui::Event::Text(key.to_string()));
        settle(h);
    }
    h.key_press(egui::Key::Enter);
    settle(h);
}

/// Replaces the values of the first histogram's column.
fn set_values(h: &mut Harness<'static, ArgosApp>, values: &[f64]) {
    let (_, id) = window_ids(h);
    let y = graph(h).layers[0].plots[0].y;
    h.state_mut().doc.apply("Values", |p| {
        p.column_mut(y).unwrap().data = argos_core::column::ColumnData::numeric(values.to_vec());
        assert!(p.graph(id).is_some());
    });
    settle(h);
}

fn data_tab(h: &mut Harness<'static, ArgosApp>) {
    h.get_all_by_label("Data").last().expect("tab").click();
    settle(h);
}

#[test]
fn a_bin_size_that_starts_with_a_zero_can_be_typed() {
    let mut h = details("histogram-type-size", PlotKind::Histogram);
    data_tab(&mut h);
    click(&mut h, "Binning");
    click(&mut h, "Bin Size");
    type_into(&mut h, 0, "0.5");
    click(&mut h, "OK");
    assert_eq!(graph(&h).layers[0].plots[0].hist.bin_size, Some(0.5));
}

#[test]
fn an_estimate_that_does_not_exist_is_not_stored() {
    let mut h = details("histogram-no-estimate", PlotKind::Histogram);
    set_values(&mut h, &[-1.0, 2.0, 4.0, 8.0]);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    for name in ["Lognormal", "Binomial"] {
        click(&mut h, "Distribution");
        click(&mut h, "Curve Type");
        click(&mut h, name);
        click(&mut h, "OK");
        let curve = graph(&h).layers[0].plots[0].decor.distribution_curve.clone().expect("curve");
        assert_eq!((curve.p1, curve.p2), (None, None), "{name}");
        open_props(&mut h, 0, PropsTab::Plots, Some(0));
    }
    // Without bins there is no first or last edge either: a typed Begin past the values, then back.
    data_tab(&mut h);
    click(&mut h, "Auto Begin");
    type_into(&mut h, 0, "20");
    assert!(has_label(&h, "No bins: check the size, the range and the values."));
    type_into(&mut h, 0, "0");
    click(&mut h, "OK");
    let hist = graph(&h).layers[0].plots[0].hist;
    assert_eq!((hist.begin, hist.end), (Some(0.0), None));
}

#[test]
fn small_numbers_show_their_digits() {
    let mut h = details("histogram-small", PlotKind::Histogram);
    set_values(&mut h, &[2.5e-10, 4.5e-10, 6.5e-10, 8.5e-10]);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    data_tab(&mut h);
    click(&mut h, "Binning");
    click(&mut h, "Bin Size");
    for n in [0, 2] {
        let shown = boxes(&h)[n].accesskit_node().value().expect("a text");
        assert!(shown.contains('E'), "{n}: {shown}");
    }
    type_into(&mut h, 0, "2.5e-10");
    click(&mut h, "OK");
    assert_eq!(graph(&h).layers[0].plots[0].hist.bin_size, Some(2.5e-10));
}

#[test]
fn a_box_left_without_typing_keeps_the_digits_of_numbers_far_from_zero() {
    let mut h = details("histogram-far", PlotKind::Histogram);
    set_values(&mut h, &[1000000.01, 1000000.02, 1000000.025, 1000000.03, 1000000.035, 1000000.04]);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    data_tab(&mut h);
    click(&mut h, "Auto End");
    let shown = boxes(&h)[1].accesskit_node().value().expect("a text");
    assert_eq!(shown, "1000000.05");
    boxes(&h)[1].click();
    settle(&mut h);
    h.key_press(egui::Key::Tab);
    settle(&mut h);
    click(&mut h, "OK");
    let end = graph(&h).layers[0].plots[0].hist.end.expect("typed");
    assert!((end - 1000000.05).abs() < 1e-6, "{end}");
}

#[test]
fn another_curve_keeps_the_rule_of_an_imported_one() {
    let mut h = details("histogram-switch", PlotKind::Histogram);
    let (_, id) = window_ids(&h);
    h.state_mut().doc.apply("Imported curve", |p| {
        let mut curve: argos_core::distribution_look::HistogramCurve = DistributionCurve::Normal.into();
        curve.automatic_bin_size = true;
        p.graph_mut(id).unwrap().layers[0].plots[0].decor.distribution_curve = Some(curve);
    });
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Distribution");
    click(&mut h, "Curve Type");
    click(&mut h, "Lognormal");
    click(&mut h, "OK");
    let curve = graph(&h).layers[0].plots[0].decor.distribution_curve.clone().expect("curve");
    assert!(curve.curve == DistributionCurve::Lognormal && curve.automatic_bin_size);
}

#[test]
fn the_data_tab_starts_from_the_rows_of_the_plot() {
    let mut h = details("histogram-rows", PlotKind::Histogram);
    set_values(&mut h, &[1.0, 2.0, 3.0, 1000.0]);
    let (_, id) = window_ids(&h);
    h.state_mut().doc.apply("Rows", |p| p.graph_mut(id).unwrap().layers[0].plots[0].rows = Some((0, 3)));
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    data_tab(&mut h);
    click(&mut h, "Auto End");
    click(&mut h, "OK");
    let end = graph(&h).layers[0].plots[0].hist.end.expect("typed");
    assert!(end < 10.0, "{end}");
}

#[test]
fn the_tabs_of_a_sliced_histogram_start_from_the_rows_shown() {
    use argos_core::column::{ColumnData, Designation};
    let mut h = details("histogram-sliced", PlotKind::Histogram);
    set_values(&mut h, &[1.0, 2.0, 3.0, 4.0, 100.0]);
    let (book, id) = window_ids(&h);
    h.state_mut().doc.apply("Slicer", |p| {
        let groups = ["a", "b", "a", "c", "b"].map(String::from).to_vec();
        let group = p.add_column(book, 0, Designation::Y, ColumnData::text(groups)).unwrap();
        p.graph_mut(id).unwrap().layers[0].plots.truncate(1);
        p.set_graph_slicer(id, group, vec!["a".into(), "c".into()]).unwrap();
    });
    let drawn = |h: &Harness<'static, ArgosApp>| argos_plot::render_svg(project(h), id).expect("a picture");
    let before = drawn(&h);
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    data_tab(&mut h);
    click(&mut h, "Binning");
    click(&mut h, "Bin Size");
    click(&mut h, "OK");
    assert!(graph(&h).layers[0].plots[0].hist.bin_size.is_some_and(|w| w < 4.0));
    assert!(drawn(&h) == before, "the same bars");
    // The mean of 1, 3 and 4, not the 22 of all rows.
    open_props(&mut h, 0, PropsTab::Plots, Some(0));
    click(&mut h, "Distribution");
    click(&mut h, "Curve Type");
    click(&mut h, "Normal");
    let mean: f64 = boxes(&h)[0].accesskit_node().value().expect("a text").parse().expect("a number");
    assert!((mean - 8.0 / 3.0).abs() < 1e-9, "{mean}");
}

#[test]
fn a_log_scale_goes_to_every_panel_of_a_grouped_histogram() {
    use argos_core::distribution_look::HistScale;
    use argos_core::graph::ScaleKind;
    let mut h = start(vec![data_file("histogram-panels")]);
    h.state_mut().doc.apply("Grouped", |p| {
        use argos_core::column::{ColumnData, Designation};
        let book = p.add_workbook("g");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric((1..40).map(f64::from).collect())).unwrap();
        let group = (0..39).map(|i| ["a", "b"][i % 2].to_string()).collect::<Vec<_>>();
        let g = p.add_column(book, 0, Designation::X, ColumnData::Text(std::sync::Arc::new(group))).unwrap();
        p.plot_grouped_histogram(y, g, true).unwrap();
    });
    settle(&mut h);
    let id = project(&h).graphs().last().unwrap().id;
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::GraphProperties { graph: id, layer: 0, tab: PropsTab::Plots, plot: Some(0) }, &ctx);
    settle(&mut h);
    data_tab(&mut h);
    click(&mut h, "Binning Scale Type");
    click(&mut h, "Log10");
    click(&mut h, "OK");
    let layers = &project(&h).graph(id).unwrap().layers;
    assert_eq!(layers.len(), 2);
    for layer in layers {
        assert_eq!((layer.plots[0].hist.scale, layer.x_axis.scale), (HistScale::Log10, ScaleKind::Log10));
    }
}

#[test]
fn hide_bins_and_the_curve_dash_are_chosen_on_the_distribution_tab_with_undo() {
    use argos_core::graph::Dash;
    let mut h = details("histogram-hide", PlotKind::Histogram);
    click(&mut h, "Distribution");
    click(&mut h, "Curve Type");
    click(&mut h, "Normal");
    click(&mut h, "Hide Bins");
    click(&mut h, "Curve Dash");
    click(&mut h, "Dash");
    click(&mut h, "OK");
    let curve = graph(&h).layers[0].plots[0].decor.distribution_curve.clone().expect("curve");
    assert!(curve.hide_bins && curve.dash == Dash::Dash, "{curve:?}");
    menu(&mut h, "Edit", "Undo Change graph settings");
    assert!(graph(&h).layers[0].plots[0].decor.distribution_curve.is_none());
}

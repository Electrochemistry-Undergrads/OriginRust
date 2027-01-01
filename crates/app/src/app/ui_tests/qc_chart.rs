//! Plot > Statistics > QC (X bar R) Chart (T111, graphing spec "QC (X bar R) chart").

use super::*;
use argos_core::graph::PlotKind;
use argos_core::template::Template;

#[test]
fn the_qc_chart_asks_for_the_subgroup_size_then_makes_the_workbook_and_graph() {
    let mut h = start(vec![data_file("qc-chart")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    let graphs = project(&h).graphs().count();
    h.state_mut().apply(Action::PlotColumns { book, columns: vec![cols[1]], template: Template::QcXbarR }, &ctx);
    settle(&mut h);
    // Origin's prompt, 3 by default; nothing is made before OK.
    assert!(h.query_by_label_contains("Please specify subgroup size for Book1_B").is_some());
    assert_eq!(project(&h).graphs().count(), graphs);
    h.state_mut().qc_chart.as_mut().unwrap().size = 2;
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().qc_chart.is_none());
    let g = project(&h).graphs().last().unwrap();
    assert_eq!(g.layers.len(), 2);
    assert_eq!(g.layers[1].plots[0].kind, PlotKind::QcMeans);
    // Four values in subgroups of 2: two means.
    let qc = project(&h).workbooks().find(|b| b.name == "QC1").unwrap();
    assert_eq!(qc.sheet().columns[0].data.len(), 2);
}

#[test]
fn num_sigma_of_the_qc_chart_sets_its_limits() {
    let mut h = start(vec![data_file("qc-chart")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    h.state_mut().apply(Action::PlotColumns { book, columns: vec![cols[1]], template: Template::QcXbarR }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().qc_chart.as_ref().unwrap().sigma_text, "3");
    h.state_mut().qc_chart.as_mut().unwrap().size = 2;
    h.state_mut().qc_chart.as_mut().unwrap().sigma_text = "2".into();
    h.get_by_label("OK").click();
    settle(&mut h);
    let g = project(&h).graphs().last().unwrap().clone();
    // The same chart as the core makes with Num Sigma 2.
    let mut p = argos_core::Project::new();
    let b = p.add_workbook("");
    let values: Vec<f64> = project(&h).workbook(book).unwrap().sheet().columns[1].numeric().unwrap().to_vec();
    let y = p
        .add_column(b, 0, argos_core::column::Designation::Y, argos_core::column::ColumnData::numeric(values))
        .unwrap();
    let (_, want) = p.plot_qc_xbar_r_sigma(y, 2, 2.0).unwrap();
    let want = p.graph(want).unwrap();
    assert_eq!(g.layers[1].straight_lines[0].value, want.layers[1].straight_lines[0].value);
    assert_eq!(g.layers[1].labels[0].text, want.layers[1].labels[0].text);
}

/// Num Sigma is not clamped by the widget: 0, a negative number and text are refused on OK with the core's
/// message, the window stays open and nothing is made.
#[test]
fn num_sigma_refuses_zero_negative_text_and_overflow_and_keeps_the_window_open() {
    let mut h = start(vec![data_file("qc-chart")]);
    show_window(&mut h, "Book1 - sample.csv");
    let book = h.state().books.keys().next().copied().unwrap();
    let ctx = h.ctx.clone();
    let cols: Vec<_> = project(&h).workbook(book).unwrap().sheet().columns.iter().map(|c| c.id).collect();
    h.state_mut().apply(Action::PlotColumns { book, columns: vec![cols[1]], template: Template::QcXbarR }, &ctx);
    settle(&mut h);
    let graphs = project(&h).graphs().count();
    for typed in ["0", "-2", "abc"] {
        h.state_mut().qc_chart.as_mut().unwrap().sigma_text = typed.into();
        h.get_by_label("OK").click();
        settle(&mut h);
        assert!(h.state().qc_chart.is_some(), "{typed}: the window stays open");
        assert!(h.query_by_label_contains("the number of sigmas must be greater than 0").is_some(), "{typed}");
        assert_eq!(project(&h).graphs().count(), graphs, "{typed}: no chart is made");
    }
    // A number so large that the limits overflow is refused by the core, in the same way.
    h.state_mut().qc_chart.as_mut().unwrap().sigma_text = "1e308".into();
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().qc_chart.is_some(), "1e308: the window stays open");
    assert!(h.query_by_label_contains("the control limits are too large to draw").is_some());
    assert_eq!(project(&h).graphs().count(), graphs, "1e308: no chart is made");
    h.state_mut().qc_chart.as_mut().unwrap().sigma_text = "2.5".into();
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().qc_chart.is_none());
    assert_eq!(project(&h).graphs().count(), graphs + 1);
}

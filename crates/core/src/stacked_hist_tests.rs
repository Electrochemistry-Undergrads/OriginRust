//! Native2016 Stacked Histograms layout; Grouped Histogram keeps its separate contract.
use crate::graph::{LegendPosition, PlotKind, ScaleLink};
use crate::graph_style::FillPattern;
use crate::template::Template;
use crate::{Color, ColumnData, ColumnId, Designation, Project};

fn project() -> (Project, Vec<ColumnId>) {
    let mut project = Project::new();
    let book = project.add_workbook("histogram panels");
    let ys = [vec![1.0, 2.0, 3.0], vec![100.0, 110.0, 120.0], vec![1000.0, 1100.0, 1200.0]]
        .into_iter()
        .map(|values| project.add_column(book, 0, Designation::Y, ColumnData::numeric(values)).unwrap())
        .collect();
    (project, ys)
}

#[test]
fn native_stacked_histogram_frames_match_the_measured_three_panel_page() {
    let (mut project, ys) = project();
    let id = project.plot_columns(Template::StackedHistograms, &ys).unwrap();
    let graph = project.graph(id).unwrap();
    assert!(graph.page.width_pt < graph.page.height_pt, "portrait page");
    for (k, top) in [2.0 / 3.0, 23.0 / 60.0, 0.1].into_iter().enumerate() {
        let frame = graph.page_frame(k);
        for (actual, expected) in [(frame.left, 0.25), (frame.top, top), (frame.width, 0.7), (frame.height, 7.0 / 30.0)]
        {
            assert!((actual - expected).abs() < 1e-10, "panel {k}: {frame:?}");
        }
        let layer = &graph.layers[k];
        assert_eq!(layer.plots[0].y, ys[k], "first selected column remains layer 1, at the bottom");
        assert!(layer.link.is_none(), "each histogram has independent axes");
        assert!(layer.x_axis.show_tick_labels);
        assert_eq!(layer.x_axis.show_title, k == 0);
        assert!(layer.x_axis.show_opposite && layer.y_axis.show_opposite, "closed frame");
        assert!(!layer.x_axis.opposite_ticks && !layer.y_axis.opposite_ticks);
    }
}

#[test]
fn native_stacked_histogram_bins_cover_only_each_columns_values_without_changing_the_book() {
    let (mut project, ys) = project();
    let book = project.workbooks().next().unwrap().clone();
    let id = project.plot_stacked_histograms(&ys).unwrap();
    for (layer, (lo, hi)) in project.graph(id).unwrap().layers.iter().zip([(0.0, 10.0), (90.0, 130.0), (900.0, 1300.0)])
    {
        let hist = layer.plots[0].hist;
        assert!(hist.begin.unwrap() >= lo && hist.end.unwrap() <= hi, "{hist:?} must stay within {lo}..{hi}");
        assert!(hist.bin_size.unwrap() > 0.0);
    }
    assert_eq!(project.workbook(book.id), Some(&book));
}

#[test]
fn native_stacked_histogram_panels_keep_the_histogram_templates_red() {
    let (mut project, ys) = project();
    let id = project.plot_stacked_histograms(&ys).unwrap();
    for layer in &project.graph(id).unwrap().layers {
        assert_eq!(layer.plots[0].kind, PlotKind::Histogram);
        assert_eq!(layer.plots[0].line.color, Color::RED);
        assert_eq!(layer.plots[0].symbol.color, Color::WHITE);
        assert_eq!(layer.plots[0].decor.fill.pattern, FillPattern::BackwardDiagonal);
        assert_eq!(layer.plots[0].decor.fill.pattern_color, Color::RED);
        assert!(!layer.plots[0].auto_color, "palette refresh must not replace the white hatch background");
        assert!(layer.legend.visible);
        assert_eq!(layer.legend.position, LegendPosition::Automatic);
        assert_eq!(layer.legend.background, Some(Color::WHITE));
        assert_eq!(layer.palette.colors[0], Color::RED);
    }
}

#[test]
fn stacked_histograms_preserve_large_panel_capacity_and_reject_invalid_counts_without_mutation() {
    let (mut project, ys) = project();
    let columns = vec![ys[0]; crate::panels::MAX_PANELS];
    let id = project.plot_stacked_histograms(&columns).unwrap();
    let graph = project.graph(id).unwrap();
    assert_eq!(graph.layers.len(), crate::panels::MAX_PANELS);
    assert!(graph.page_frame(0).top > graph.page_frame(graph.layers.len() - 1).top);
    assert!(graph.layers.iter().all(|layer| layer.frame.height > 0.0 && layer.link.is_none()));
    let before = project.clone();
    let too_many = vec![ys[0]; crate::panels::MAX_PANELS + 1];
    assert!(project.plot_stacked_histograms(&too_many).is_err());
    assert_eq!(project, before);
}

#[test]
fn grouped_histogram_separate_layers_keep_shared_bins_and_linked_top_down_panels() {
    let mut project = Project::new();
    let book = project.add_workbook("groups");
    let y = project
        .add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 10.0, 11.0, 100.0, 101.0]))
        .unwrap();
    let group = project
        .add_column(
            book,
            0,
            Designation::X,
            ColumnData::text(["a", "a", "b", "b", "c", "c"].map(String::from).to_vec()),
        )
        .unwrap();
    let (_, id) = project.plot_grouped_histogram(y, group, true).unwrap();
    let graph = project.graph(id).unwrap();
    assert_eq!(graph.layers.len(), 3);
    let hist = graph.layers[0].plots[0].hist;
    assert!(hist.bin_size.is_some());
    assert!(graph.layers.iter().all(|layer| layer.plots[0].hist == hist));
    assert!(
        graph.layers[1..]
            .iter()
            .all(|layer| layer.link.as_ref().is_some_and(|link| link.parent == 0 && link.x == ScaleLink::Straight))
    );
    assert!(graph.page_frame(0).top < graph.page_frame(1).top && graph.page_frame(1).top < graph.page_frame(2).top);
}

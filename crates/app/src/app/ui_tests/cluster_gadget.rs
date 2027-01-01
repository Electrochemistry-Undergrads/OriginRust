//! Gadgets > Cluster (T146, graphing "Cluster gadget", measured against Origin 2026-12-11).

use super::*;
use crate::gadget::GadgetKind;
use crate::gadget_cluster as cl;

/// X = 1 to 20 of Y = (X - 10)^2 / 5 + sin(2 X): the data Origin's gadget was measured on.
fn open_parabola(name: &str) -> (Harness<'static, ArgosApp>, WindowId, std::path::PathBuf) {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-cluster-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("parabola.csv");
    let mut text = String::from("X,Y\n");
    for i in 1..=20 {
        let x = f64::from(i);
        text.push_str(&format!("{x},{}\n", (x - 10.0).powi(2) / 5.0 + (2.0 * x).sin()));
    }
    std::fs::write(&path, text).unwrap();
    let mut h = start(vec![path]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartCluster { graph }, &ctx);
    settle(&mut h);
    (h, graph, dir)
}

fn set_rect(h: &mut Harness<'static, ArgosApp>, graph: WindowId, rect: [f64; 4]) {
    let state = h.state_mut().graphs.get_mut(&graph).unwrap();
    let g = state.gadget.as_mut().unwrap();
    [g.x0, g.x1, g.y0, g.y1] = rect;
    settle(h);
}

#[test]
fn the_cluster_gadget_opens_over_20_to_80_percent_of_both_axes() {
    // Measured in Origin: axis X -1 to 22 and Y -3 to 23 gave X 3.6 to 17.4 and Y 2.2 to 17.8.
    let (h, graph, dir) = open_parabola("open");
    let g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::Cluster);
    let geom = argos_plot::layout_geometry(project(&h), graph).unwrap().remove(0);
    let place = argos_plot::stack_places(project(&h), graph, 0).unwrap()[g.plot];
    for (v, u) in [(g.x0, 0.2), (g.x1, 0.8)] {
        assert!((place.x(v) - geom.x.from_unit(u)).abs() < 1e-9 * geom.x.from_unit(u).abs().max(1.0), "{v} at {u}");
    }
    for (v, u) in [(g.y0, 0.2), (g.y1, 0.8)] {
        assert!((place.y(v) - geom.y.from_unit(u)).abs() < 1e-9 * geom.y.from_unit(u).abs().max(1.0), "{v} at {u}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_table_matches_the_numbers_origin_showed_for_the_points_inside() {
    // Origin's rectangle X 6.1297901459854 to 19.9276916058394, Y 2.19852941176471 to 17.8014705882353 held the
    // rows 7 and 13 to 19 (N = 8, Sum 59.22114, Mean 7.40264, Median 5.8817, SD 5.10522, Minimum 2.56256,
    // Maximum 16.49637), listed for the plot "Y" and again for All Plots.
    let (mut h, graph, dir) = open_parabola("table");
    set_rect(&mut h, graph, [6.1297901459854, 19.9276916058394, 2.19852941176471, 17.8014705882353]);
    let g = h.state().graphs[&graph].gadget.unwrap();
    let found = g.cluster_hits(project(&h), graph, false, false);
    let rows = cl::table(&found);
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].0.as_str(), rows[1].0.as_str()), ("Y", "All Plots"));
    let s = rows[0].1;
    assert_eq!(s.n, 8);
    assert!((s.sum - 59.22113906301746).abs() < 1e-9 && (s.sd - 5.105224021084504).abs() < 1e-9);
    assert!((s.median - 5.881697528574414).abs() < 1e-9 && (s.max - 16.496368578709383).abs() < 1e-9);
    assert_eq!(rows[1].1, s, "one plot: All Plots is the same numbers");
    let rows_hit: Vec<usize> = found[0].hits.iter().map(|p| p.row + 1).collect();
    assert_eq!(rows_hit, [7, 13, 14, 15, 16, 17, 18, 19]);
    // The Outer Points tab is the other 12 rows.
    let outer = g.cluster_hits(project(&h), graph, true, false);
    let rows_out: Vec<usize> = outer[0].hits.iter().map(|p| p.row + 1).collect();
    assert_eq!(rows_out, [1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 20]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn copy_data_gives_the_row_and_the_value_of_each_point() {
    // Origin's clipboard after Copy Data: "7<tab>2.7906073556949", one line per point, the sheet's row first.
    let (mut h, graph, dir) = open_parabola("copy");
    set_rect(&mut h, graph, [6.1297901459854, 19.9276916058394, 2.19852941176471, 17.8014705882353]);
    let g = h.state().graphs[&graph].gadget.unwrap();
    let text = cl::copy_text(&g.cluster_hits(project(&h), graph, false, false));
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 8);
    assert!(lines[0].starts_with("7\t2.79060735569"), "{}", lines[0]);
    assert!(lines[7].starts_with("19\t16.4963685787"), "{}", lines[7]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn masking_the_points_inside_empties_the_table_and_unmask_brings_them_back() {
    // Origin: after Mask Data Points the table showed N = 0 and "--"; the points were drawn red.
    let (mut h, graph, dir) = open_parabola("mask");
    let ctx = h.ctx.clone();
    set_rect(&mut h, graph, [6.1297901459854, 19.9276916058394, 2.19852941176471, 17.8014705882353]);
    let g = h.state().graphs[&graph].gadget.unwrap();
    let cells = cl::cells(&g.cluster_hits(project(&h), graph, false, false));
    assert_eq!(cells.len(), 8);
    h.state_mut().apply(Action::DataEdit(crate::actions::DataEdit::Mask { cells: cells.clone(), masked: true }), &ctx);
    settle(&mut h);
    let rows = cl::table(&g.cluster_hits(project(&h), graph, false, false));
    assert_eq!(rows[0].1.n, 0);
    assert!(rows[0].1.sum.is_nan());
    // Unmask works on the masked rows, which the table does not count.
    let masked = g.cluster_hits(project(&h), graph, false, true);
    assert_eq!(cl::cells(&masked), cells);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_report_is_appended_to_the_cluster_region_stats_sheet() {
    // Origin's [Cluster]RegionStats: Region, Data, N, Sum (Y), Mean (Y), Median (Y), SD (Y), Minimum (Y), Maximum
    // (Y); a row for the plot and one for All Plots each time, "Inner Points" in the first column.
    let (mut h, graph, dir) = open_parabola("report");
    let ctx = h.ctx.clone();
    set_rect(&mut h, graph, [6.1297901459854, 19.9276916058394, 2.19852941176471, 17.8014705882353]);
    for _ in 0..2 {
        h.state_mut().apply(Action::Gadget { graph, op: crate::gadget::GadgetOp::NewOutput }, &ctx);
        settle(&mut h);
    }
    let book = project(&h).workbooks().find(|b| b.long_name == cl::CLUSTER_BOOK).expect("the report workbook");
    let sheet = &book.sheets[0];
    assert_eq!(sheet.name, cl::CLUSTER_SHEET);
    let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, cl::CLUSTER_COLUMNS);
    assert_eq!(sheet.columns[0].text().unwrap(), ["Inner Points"; 4]);
    assert_eq!(sheet.columns[1].text().unwrap(), ["Y", "All Plots", "Y", "All Plots"]);
    assert_eq!(sheet.columns[2].numeric().unwrap(), [8.0; 4]);
    assert!((sheet.columns[4].numeric().unwrap()[0] - 7.402642382877183).abs() < 1e-9);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_data_range_leaves_out_the_points_outside_it() {
    // T87: a point outside Set As Begin / Set As End is not drawn, so the gadget neither counts nor copies it.
    let (mut h, graph, dir) = open_parabola("range");
    set_rect(&mut h, graph, [6.1297901459854, 19.9276916058394, 2.19852941176471, 17.8014705882353]);
    let y = project(&h).graph(graph).unwrap().layers[0].plots[0].y;
    let g = h.state().graphs[&graph].gadget.unwrap();
    let before: Vec<usize> = g.cluster_hits(project(&h), graph, false, false)[0].hits.iter().map(|h| h.row).collect();
    let expected: Vec<usize> = before.iter().copied().filter(|r| (9..=15).contains(r)).collect();
    assert!(!expected.is_empty() && expected.len() < before.len(), "{before:?}");
    h.state_mut().doc.apply("Set As Begin and End", |p| {
        p.set_data_range_end(&[y], argos_core::data_range::RangeEnd::Begin, 9).unwrap();
        p.set_data_range_end(&[y], argos_core::data_range::RangeEnd::End, 15).unwrap();
    });
    let g = h.state().graphs[&graph].gadget.unwrap();
    let inside: Vec<usize> = g.cluster_hits(project(&h), graph, false, false)[0].hits.iter().map(|h| h.row).collect();
    assert_eq!(inside, expected);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The rectangle of Origin's measurement: it holds rows 7 and 13 to 19.
const HOLDS_8: [f64; 4] = [6.1297901459854, 19.9276916058394, 2.19852941176471, 17.8014705882353];

/// Edit > entry of the Cluster Gadget window; the main menu bar has an Edit too, listed first.
fn cluster_edit(h: &mut Harness<'static, ArgosApp>, entry: &str) {
    h.get_all_by_label("Edit").last().unwrap().click();
    settle(h);
    menu_entry(h, entry).click();
    settle(h);
}

/// The rows (1-based) whose Y cell is missing.
fn missing_y(h: &Harness<'static, ArgosApp>) -> Vec<usize> {
    column(h, "B").iter().enumerate().filter(|(_, v)| v.is_nan()).map(|(i, _)| i + 1).collect()
}

#[test]
fn clear_data_empties_the_y_cells_of_the_points_inside_in_one_undo_step() {
    let (mut h, graph, dir) = open_parabola("clear");
    set_rect(&mut h, graph, HOLDS_8);
    cluster_edit(&mut h, "Clear Data");
    assert_eq!(missing_y(&h), [7, 13, 14, 15, 16, 17, 18, 19]);
    assert_eq!(column(&h, "A"), (1..=20).map(f64::from).collect::<Vec<_>>(), "X is unchanged");
    assert_eq!(h.state().doc.undo_label(), Some("Clear Data"));
    let g = h.state().graphs[&graph].gadget.unwrap();
    assert_eq!(cl::table(&g.cluster_hits(project(&h), graph, false, false))[0].1.n, 0);
    h.state_mut().doc.undo();
    settle(&mut h);
    assert!(missing_y(&h).is_empty(), "one undo brings the values back");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn delete_worksheet_rows_removes_the_rows_of_the_points_inside() {
    let (mut h, graph, dir) = open_parabola("delete");
    set_rect(&mut h, graph, HOLDS_8);
    cluster_edit(&mut h, "Delete Worksheet Rows");
    assert_eq!(column(&h, "A"), [1., 2., 3., 4., 5., 6., 8., 9., 10., 11., 12., 20.]);
    let y = column(&h, "B");
    assert_eq!(y.len(), 12);
    assert!((y[11] - 20.74511316047935).abs() < 1e-9, "{}", y[11]);
    assert_eq!(h.state().doc.undo_label(), Some("Delete Worksheet Rows"));
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(column(&h, "A").len(), 20);
    assert_eq!(column(&h, "B").len(), 20);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clear_data_on_the_outer_points_leaves_the_twelve_other_rows_empty() {
    let (mut h, graph, dir) = open_parabola("outer");
    set_rect(&mut h, graph, HOLDS_8);
    h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap().absolute = true;
    cluster_edit(&mut h, "Clear Data");
    assert_eq!(missing_y(&h), [1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 20]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn both_entries_are_disabled_when_the_rectangle_holds_no_point() {
    let (mut h, graph, dir) = open_parabola("none");
    set_rect(&mut h, graph, [0.5, 0.6, 50.0, 51.0]);
    h.get_all_by_label("Edit").last().unwrap().click();
    settle(&mut h);
    assert!(menu_entry(&h, "Clear Data").accesskit_node().is_disabled());
    assert!(menu_entry(&h, "Delete Worksheet Rows").accesskit_node().is_disabled());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hidden_plot_and_a_point_beyond_a_fixed_axis_limit_are_not_seen() {
    let (mut h, graph, dir) = open_parabola("unseen");
    set_rect(&mut h, graph, HOLDS_8);
    // Axis X up to 12: the points of X 13 to 19 are not drawn, so the rectangle holds only row 7.
    edit_graph(&mut h, |g| g.layers[0].x_axis.max = Some(12.0));
    let g = h.state().graphs[&graph].gadget.unwrap();
    let rows: Vec<usize> = g.cluster_hits(project(&h), graph, false, false)[0].hits.iter().map(|p| p.row + 1).collect();
    assert_eq!(rows, [7]);
    // A hidden plot is neither counted nor changed.
    edit_graph(&mut h, |g| g.layers[0].plots[0].visible = false);
    let g = h.state().graphs[&graph].gadget.unwrap();
    assert!(g.cluster_hits(project(&h), graph, false, false).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

/// The 1-based rows and Y values the gadget's first plot takes, inside the rectangle or outside it (`outer`).
fn hits_of(h: &Harness<'static, ArgosApp>, graph: WindowId, outer: bool) -> Vec<(usize, f64)> {
    let g = h.state().graphs[&graph].gadget.unwrap();
    g.cluster_hits(project(h), graph, outer, false).into_iter().flat_map(|p| p.hits).map(|h| (h.row + 1, h.y)).collect()
}

#[test]
fn a_reversed_x_axis_counts_its_points_as_the_window_draws_them() {
    // X from 20 down to 0 (min above max) draws every point: the rectangle takes the same rows as on the normal axis.
    let (mut h, graph, dir) = open_parabola("reversed");
    set_rect(&mut h, graph, HOLDS_8);
    let rows: Vec<usize> = hits_of(&h, graph, false).iter().map(|p| p.0).collect();
    assert_eq!(rows, [7, 13, 14, 15, 16, 17, 18, 19]);
    edit_graph(&mut h, |g| {
        g.layers[0].x_axis.min = Some(20.0);
        g.layers[0].x_axis.max = Some(0.0);
    });
    assert_eq!(hits_of(&h, graph, false).iter().map(|p| p.0).collect::<Vec<_>>(), rows);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn outer_points_on_a_log_axis_leave_out_the_values_the_axis_does_not_draw() {
    // Y = -0.55 at X = 9 and the other negative values are not drawn on a log axis, so Outer Points must not take them.
    let (mut h, graph, dir) = open_parabola("log");
    set_rect(&mut h, graph, HOLDS_8);
    let before = hits_of(&h, graph, true);
    assert!(before.iter().any(|p| p.1 <= 0.0), "a value the log axis rejects: {before:?}");
    edit_graph(&mut h, |g| g.layers[0].y_axis.scale = argos_core::graph::ScaleKind::Log10);
    let after = hits_of(&h, graph, true);
    let expect: Vec<(usize, f64)> = before.iter().copied().filter(|p| p.1 > 0.0).collect();
    assert_eq!(after, expect);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_linked_panel_counts_the_limits_its_parent_draws() {
    // Two panels with a straight X link: the parent's X is fixed to 12, so X 13 to 19 is not drawn in the child
    // either, and the rectangle takes only row 7 there.
    let (mut h, graph, dir) = open_parabola("linked");
    set_rect(&mut h, graph, HOLDS_8);
    h.state_mut().doc.apply("Link a panel", |p| {
        let g = p.graph_mut(graph).unwrap();
        let base = g.layers[0].clone();
        g.layers.push(base);
        assert!(g.set_link(1, Some(0)));
        g.layers[1].link.as_mut().unwrap().x = argos_core::graph::ScaleLink::Straight;
        g.layers[0].x_axis.max = Some(12.0);
    });
    settle(&mut h);
    h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap().layer = 1;
    settle(&mut h);
    assert_eq!(hits_of(&h, graph, false).iter().map(|p| p.0).collect::<Vec<_>>(), [7]);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Whether Clear Data and Delete Worksheet Rows are both grey in the window's Edit menu.
fn removal_is_grey(h: &mut Harness<'static, ArgosApp>) -> bool {
    h.get_all_by_label("Edit").last().unwrap().click();
    settle(h);
    let grey = |name: &str| menu_entry(h, name).accesskit_node().is_disabled();
    let (clear, delete) = (grey("Clear Data"), grey("Delete Worksheet Rows"));
    assert_eq!(clear, delete);
    clear
}

/// Draws the first plot moved up by `y` axis units (individual offsets).
fn offset_plot(h: &mut Harness<'static, ArgosApp>, y: f64) {
    edit_graph(h, move |g| {
        let l = &mut g.layers[0];
        l.stack = argos_core::graph::Stack::Individual;
        let mut offset = argos_core::graph::PlotOffset::new(l.plots[0].y);
        offset.y = y;
        l.plot_offsets = vec![offset];
    });
}

#[test]
fn clear_data_takes_a_sampled_column_at_the_x_it_is_drawn_at() {
    // The sampling interval 0, 10, 20, ... draws rows 1 to 6 at X 0 to 50; the X column says 1 to 20.
    let (mut h, graph, dir) = open_parabola("sampled");
    let y = project(&h).graph(graph).unwrap().layers[0].plots[0].y;
    h.state_mut().doc.apply("Sampling", move |p| {
        p.column_mut(y).unwrap().sampling = Some(argos_core::sampling::SamplingInterval {
            x0: 0.0,
            inc: 10.0,
            long_name: String::new(),
            units: String::new(),
        });
    });
    set_rect(&mut h, graph, [-1.0, 51.0, -5.0, 30.0]);
    cluster_edit(&mut h, "Clear Data");
    assert_eq!(missing_y(&h), [1, 2, 3, 4, 5, 6]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clear_and_delete_are_refused_on_a_stacked_layer() {
    let (mut h, graph, dir) = open_parabola("stacked");
    set_rect(&mut h, graph, HOLDS_8);
    offset_plot(&mut h, 1.0);
    assert_eq!(hits_of(&h, graph, false).len(), 8, "the table still counts the points");
    assert!(removal_is_grey(&mut h));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clear_and_delete_are_refused_on_a_histogram_and_a_statistic() {
    let (mut h, graph, dir) = open_parabola("histogram");
    set_rect(&mut h, graph, HOLDS_8);
    let g = h.state().graphs[&graph].gadget.unwrap();
    let found = g.cluster_hits(project(&h), graph, false, false);
    let mut layer = project(&h).graph(graph).unwrap().layers[0].clone();
    assert_eq!(cl::removal_refusal(&layer, &found), None, "a scatter plot draws the worksheet's values");
    layer.plots[0].stat = Some(argos_core::graph::StatPlot::ParetoCumulative);
    assert!(cl::removal_refusal(&layer, &found).is_some(), "a statistic");
    // In the window: all raw values of the histogram lie in this rectangle and its frame.
    edit_graph(&mut h, |g| {
        let l = &mut g.layers[0];
        l.plots[0].kind = argos_core::graph::PlotKind::Histogram;
        (l.x_axis.min, l.x_axis.max, l.y_axis.min, l.y_axis.max) = (Some(-5.0), Some(30.0), Some(-5.0), Some(30.0));
    });
    assert!(!hits_of(&h, graph, false).is_empty());
    assert!(removal_is_grey(&mut h));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_plot_with_an_offset_is_seen_where_it_is_drawn() {
    // One plot drawn 100 higher: the axis shows about 100 to 120 and every point is on the screen.
    let (mut h, graph, dir) = open_parabola("offset");
    set_rect(&mut h, graph, HOLDS_8);
    offset_plot(&mut h, 100.0);
    assert_eq!(hits_of(&h, graph, false).iter().map(|p| p.0).collect::<Vec<_>>(), [7, 13, 14, 15, 16, 17, 18, 19]);
    assert_eq!(hits_of(&h, graph, true).len(), 12);
    // With the axis fixed to 0 to 50 the curve is above the frame, though its worksheet values are not.
    edit_graph(&mut h, |g| (g.layers[0].y_axis.min, g.layers[0].y_axis.max) = (Some(0.0), Some(50.0)));
    assert!(hits_of(&h, graph, false).is_empty());
    assert!(hits_of(&h, graph, true).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_later_curve_of_a_waterfall_is_seen_outside_the_front_frame() {
    // The same curve twice, the second one moved right and up on the page, with axis X up to 18. Rows 19 and 20 of the
    // first curve are right of the front frame but inside the layer; those of the second one are moved out of it.
    let (mut h, graph, dir) = open_parabola("waterfall");
    set_rect(&mut h, graph, HOLDS_8);
    edit_graph(&mut h, |g| {
        let l = &mut g.layers[0];
        l.plots.push(l.plots[0].clone());
        l.stack = argos_core::graph::Stack::Waterfall { dx_percent: 20.0, dy_percent: 20.0 };
        l.x_axis.max = Some(18.0);
    });
    let g = h.state().graphs[&graph].gadget.unwrap();
    let rows = |outer: bool, plot: usize| -> Vec<usize> {
        g.cluster_hits(project(&h), graph, outer, false)[plot].hits.iter().map(|p| p.row + 1).collect()
    };
    assert_eq!(rows(false, 0), [7, 13, 14, 15, 16, 17, 18, 19]);
    assert_eq!(rows(false, 1), [7, 13, 14, 15, 16, 17, 18]);
    assert_eq!(rows(true, 0), [1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12, 20]);
    assert_eq!(rows(true, 1), [1, 2, 3, 4, 5, 6, 8, 9, 10, 11, 12]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rows_the_slicer_of_the_graph_hides_are_not_seen() {
    // The slicer shows X = 7 and 20 only: row 7 is inside the rectangle, row 20 outside.
    let (mut h, graph, dir) = open_parabola("slicer");
    set_rect(&mut h, graph, HOLDS_8);
    let x = project(&h).graph(graph).unwrap().layers[0].plots[0].x.unwrap();
    h.state_mut().doc.apply("Slicer", move |p| {
        p.set_graph_slicer_columns(graph, vec![(x, vec!["7".to_string(), "20".to_string()])]).unwrap();
    });
    assert_eq!(hits_of(&h, graph, false).iter().map(|p| p.0).collect::<Vec<_>>(), [7]);
    assert_eq!(hits_of(&h, graph, true).iter().map(|p| p.0).collect::<Vec<_>>(), [20]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn clear_data_takes_repeated_text_at_its_categories() {
    // X is a, b, a, b, ... with the tick labels Categories: every second row is drawn at 2.
    let (mut h, graph, dir) = open_parabola("categories");
    let x = project(&h).graph(graph).unwrap().layers[0].plots[0].x.unwrap();
    h.state_mut().doc.apply("Text X", move |p| {
        let text = (0..20).map(|r| if r % 2 == 0 { "a" } else { "b" }.to_string()).collect();
        p.column_mut(x).unwrap().data = argos_core::ColumnData::text(text);
        let l = &mut p.graph_mut(graph).unwrap().layers[0];
        l.x_axis.tick_label_source = argos_core::graph::TickLabelSource::Categories;
    });
    set_rect(&mut h, graph, [1.5, 2.5, -5.0, 30.0]);
    cluster_edit(&mut h, "Clear Data");
    assert_eq!(missing_y(&h), (1..=10).map(|k| 2 * k).collect::<Vec<_>>());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Opens the gadget over the 8 points, changes the layer's display and checks that no point is seen or can be removed.
fn check_nothing_is_seen(name: &str, change: fn(&mut argos_core::graph::LayerDisplay)) {
    let (mut h, graph, dir) = open_parabola(name);
    set_rect(&mut h, graph, HOLDS_8);
    assert!(!hits_of(&h, graph, false).is_empty() && !hits_of(&h, graph, true).is_empty());
    edit_graph(&mut h, move |g| change(&mut g.layers[0].display));
    assert_eq!(hits_of(&h, graph, false), []);
    assert_eq!(hits_of(&h, graph, true), []);
    assert!(removal_is_grey(&mut h));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_hidden_layer_has_no_points() {
    check_nothing_is_seen("hidden-layer", |d| d.hidden = true);
}

#[test]
fn a_layer_with_show_data_off_has_no_points() {
    check_nothing_is_seen("show-data-off", |d| d.show_data = false);
}

#[test]
fn without_the_clip_points_beyond_an_axis_limit_are_seen() {
    // Axis X up to 18: row 19 is drawn right of the frame only with Clip Data to Frame off.
    let (mut h, graph, dir) = open_parabola("no-clip");
    set_rect(&mut h, graph, HOLDS_8);
    edit_graph(&mut h, |g| g.layers[0].x_axis.max = Some(18.0));
    assert_eq!(hits_of(&h, graph, false).last().unwrap().0, 18);
    edit_graph(&mut h, |g| g.layers[0].display.clip_data = false);
    assert_eq!(hits_of(&h, graph, false).last().unwrap().0, 19);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_polar_graph_has_no_points_below_its_radius_range() {
    // Radius 5 to 25: the smaller values would lie across the centre, inside the frame, and are not drawn.
    let (mut h, graph, dir) = open_parabola("polar");
    set_rect(&mut h, graph, [-1.0, 21.0, -5.0, 30.0]);
    let all = hits_of(&h, graph, false);
    edit_graph(&mut h, |g| {
        let l = &mut g.layers[0];
        l.coords = argos_core::graph::Coords::Polar(Default::default());
        (l.y_axis.min, l.y_axis.max) = (Some(5.0), Some(25.0));
    });
    let expect: Vec<(usize, f64)> = all.iter().copied().filter(|p| p.1 >= 5.0).collect();
    assert!(!expect.is_empty() && expect.len() < all.len());
    assert_eq!(hits_of(&h, graph, false), expect);
    let _ = std::fs::remove_dir_all(&dir);
}

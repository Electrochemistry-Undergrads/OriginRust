//! Delete Data in Region (T422, T355): the points inside a drawn rectangle or ellipse lose their Y cells; the rows
//! and the X cells stay, and one undo step brings the values back.

use super::*;
use argos_core::graph::{PlotKind, Stack, StatPlot};
use argos_core::shape::{Shape, ShapeKind};
use argos_core::{ColumnData, Designation, RecalcMode};

/// y = x for 0 to 10 on axes 0 to 10, a rectangle over data 2.5 to 6.5 by 2 to 7 (the points 3, 4, 5 and 6) and,
/// with `two`, an ellipse over data 7.5 to 9.5 (the points 8 and 9 only).
fn region_graph(tag: &str, two: bool) -> Harness<'static, ArgosApp> {
    let mut text = String::from("x,y\n");
    for k in 0..=10 {
        text.push_str(&format!("{k},{k}\n"));
    }
    // A folder of its own: the tests run in parallel, and csv_file clears the folder it is given.
    let data = csv_file(&format!("region-delete-{tag}"), tag, &text);
    let mut h = start(vec![data]);
    show_window(&mut h, &format!("Graph1 - {tag}"));
    let gid = graph(&h).id;
    h.state_mut().doc.apply("Region", |p| {
        let l = &mut p.graph_mut(gid).unwrap().layers[0];
        (l.x_axis.min, l.x_axis.max, l.y_axis.min, l.y_axis.max) = (Some(0.0), Some(10.0), Some(0.0), Some(10.0));
        l.legend.visible = false;
        l.shapes.push(Shape::new(ShapeKind::Rectangle, (0.25, 0.3), (0.65, 0.8)));
        if two {
            l.shapes.push(Shape::new(ShapeKind::Ellipse, (0.75, 0.05), (0.95, 0.25)));
        }
    });
    settle(&mut h);
    h
}

/// The values of column `i` of the data sheet (0 is X, 1 is Y); a missing value reads as NaN.
fn values(h: &Harness<'static, ArgosApp>, i: usize) -> Vec<f64> {
    project(h).workbooks().next().unwrap().sheet().columns[i].numeric().unwrap().to_vec()
}

/// Right-clicks the drawn object `shape` and picks the menu item `item`.
fn pick_on_shape(h: &mut Harness<'static, ArgosApp>, shape: usize, item: &str) {
    let at = on(h, 0, ObjectKind::Shape(shape));
    right_click_at(h, at);
    click(h, item);
}

/// The rows of `values` that are missing, as 0-based rows.
fn missing(values: &[f64]) -> Vec<usize> {
    (0..values.len()).filter(|&r| values[r].is_nan()).collect()
}

#[test]
fn delete_data_in_region_makes_the_points_inside_missing_with_one_undo() {
    let mut h = region_graph("delete", false);
    let (x, y) = (values(&h, 0), values(&h, 1));
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    let after = values(&h, 1);
    assert_eq!(after.len(), 11, "the rows stay");
    assert_eq!(missing(&after), [3, 4, 5, 6]);
    assert!((0..11).filter(|r| ![3, 4, 5, 6].contains(r)).all(|r| after[r] == y[r]));
    assert_eq!(values(&h, 0), x, "the X cells stay");
    assert_eq!(h.state().doc.undo_label(), Some("Delete data in region"));
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(values(&h, 1), y, "one Undo brings all the values back");
}

#[test]
fn delete_data_in_region_skips_the_rows_a_filter_hides() {
    let mut h = region_graph("filter", false);
    let book = project(&h).workbooks().next().unwrap().id;
    // Row 4 (X = 4) is hidden by the filter, so it is not a point of the plot and stays.
    h.state_mut().doc.apply("Filter rows", |p| {
        p.set_row_filter(book, 0, "col(A) != 4").unwrap();
    });
    settle(&mut h);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    let after = values(&h, 1);
    assert_eq!(missing(&after), [3, 5, 6]);
    assert_eq!(after[4], 4.0);
}

#[test]
fn delete_data_in_region_leaves_a_formula_column_alone_and_makes_no_step() {
    let mut h = region_graph("formula", false);
    let c = project(&h).workbooks().next().unwrap().sheet().columns[1].id;
    h.state_mut().doc.edit("Formula", |p| p.set_column_values_with(c, "col(A)", None, RecalcMode::Auto)).unwrap();
    settle(&mut h);
    let y = values(&h, 1);
    let before = h.state().doc.undo_label().map(str::to_string);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(values(&h, 1), y, "a formula keeps its values");
    assert!(h.state().status.contains("calculated from a formula"), "{}", h.state().status);
    assert_eq!(h.state().doc.undo_label().map(str::to_string), before, "no undo step");
}

#[test]
fn delete_data_in_all_regions_removes_the_points_of_every_region() {
    let mut h = region_graph("all", true);
    let y = values(&h, 1);
    pick_on_shape(&mut h, 0, "Delete Data in All Regions");
    settle(&mut h);
    assert_eq!(missing(&values(&h, 1)), [3, 4, 5, 6, 8, 9]);
    assert!((0..11).filter(|r| ![3, 4, 5, 6, 8, 9].contains(r)).all(|r| values(&h, 1)[r] == y[r]));
    assert_eq!(h.state().doc.undo_label(), Some("Delete data in region"));
}

#[test]
fn delete_data_in_all_regions_is_only_offered_with_two_or_more_regions() {
    let mut h = region_graph("one", false);
    let at = on(&h, 0, ObjectKind::Shape(0));
    right_click_at(&mut h, at);
    assert!(h.query_by_label("Delete Data in Region").is_some());
    assert!(h.query_by_label("Delete Data in All Regions").is_none());
    h.key_press(egui::Key::Escape);
    settle(&mut h);
}

/// The status bar's text.
fn status_text(h: &Harness<'static, ArgosApp>) -> String {
    h.state().status.clone()
}

/// The reason a plot of another kind is left alone, as the status bar says it.
const KIND_NOTE: &str = "only points of line, scatter and line-and-symbol plots can be deleted";

#[test]
fn delete_data_in_region_refuses_a_column_plot_with_the_reason() {
    // A column plot has points inside the region, but it draws bars: its values are not deleted, and no step is made.
    let mut h = region_graph("column", false);
    let (y, gid) = (values(&h, 1), graph(&h).id);
    h.state_mut().doc.apply("Column", |p| p.graph_mut(gid).unwrap().layers[0].plots[0].kind = PlotKind::Column);
    settle(&mut h);
    let before = h.state().doc.undo_label().map(str::to_string);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(values(&h, 1), y, "the values stay");
    assert!(status_text(&h).contains(KIND_NOTE), "{}", status_text(&h));
    assert_eq!(h.state().doc.undo_label().map(str::to_string), before, "no undo step");
}

#[test]
fn delete_data_in_region_refuses_a_statistic_with_the_reason() {
    // A histogram's cumulative curve is a line plot too, but its points are counts, not the raw values at their rows.
    let mut h = region_graph("statistic", false);
    let (y, gid) = (values(&h, 1), graph(&h).id);
    let statistic = StatPlot::HistogramCumulative;
    h.state_mut().doc.apply("Statistic", |p| p.graph_mut(gid).unwrap().layers[0].plots[0].stat = Some(statistic));
    settle(&mut h);
    let before = h.state().doc.undo_label().map(str::to_string);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(values(&h, 1), y, "the values stay");
    assert!(status_text(&h).contains(KIND_NOTE), "{}", status_text(&h));
    assert_eq!(h.state().doc.undo_label().map(str::to_string), before, "no undo step");
}

#[test]
fn delete_data_in_region_is_refused_on_a_stacked_layer() {
    // A stacked layer draws its points at offset places, which the search does not read: nothing is deleted.
    let mut h = region_graph("stacked", false);
    let (y, gid) = (values(&h, 1), graph(&h).id);
    h.state_mut().doc.apply("Stack", |p| p.graph_mut(gid).unwrap().layers[0].stack = Stack::Cumulative);
    settle(&mut h);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(values(&h, 1), y, "the values stay");
    assert!(status_text(&h).contains("stacked layer"), "{}", status_text(&h));
}

#[test]
fn delete_data_in_region_deletes_a_masked_point_once_the_mask_is_disabled() {
    // Row 4 is masked, Hide Masked Points is on, then Disable Masking: the point is drawn as an ordinary point and is
    // deleted with the others (the mask in force decides, as the graph draws it).
    let mut h = region_graph("mask", false);
    let c = project(&h).workbooks().next().unwrap().sheet().columns[1].id;
    h.state_mut().doc.apply("Mask", |p| {
        p.hide_masked = true;
        p.column_mut(c).unwrap().mask.insert(4);
        p.set_masking_disabled(true);
    });
    settle(&mut h);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(missing(&values(&h, 1)), [3, 4, 5, 6]);
}

#[test]
fn delete_data_in_region_keeps_a_hidden_masked_point() {
    // Row 4 is masked and Hide Masked Points is on: the graph does not draw the point, so its value stays.
    let mut h = region_graph("hidden-mask", false);
    let c = project(&h).workbooks().next().unwrap().sheet().columns[1].id;
    h.state_mut().doc.apply("Mask", |p| {
        p.hide_masked = true;
        p.column_mut(c).unwrap().mask.insert(4);
    });
    settle(&mut h);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    let after = values(&h, 1);
    assert_eq!(missing(&after), [3, 5, 6]);
    assert_eq!(after[4], 4.0);
}

#[test]
fn delete_data_in_region_keeps_the_points_outside_the_frame() {
    // X axis 0 to 5 and a box from the middle of the frame to right of it: the points 6 and 7 are in the box, but
    // clipped at the frame and not drawn.
    let mut h = region_graph("clip", false);
    let gid = graph(&h).id;
    h.state_mut().doc.apply("Wide box", |p| {
        let l = &mut p.graph_mut(gid).unwrap().layers[0];
        l.x_axis.max = Some(5.0);
        l.shapes[0] = Shape::new(ShapeKind::Rectangle, (0.5, 0.0), (1.4, 1.0));
    });
    settle(&mut h);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(missing(&values(&h, 1)), [3, 4, 5]);
}

#[test]
fn delete_data_in_region_says_what_it_deleted_and_what_it_left_alone() {
    // A second curve of the same points is calculated by a formula: its cells stay, and one status line reports the
    // four points deleted beside the column left alone.
    let mut h = region_graph("both", false);
    let (book, a, gid) = {
        let p = project(&h);
        let w = p.workbooks().next().unwrap();
        (w.id, w.sheet().columns[0].id, graph(&h).id)
    };
    let mut z = None;
    h.state_mut().doc.apply("Second curve", |p| {
        let id = p.add_column(book, 0, Designation::Y, ColumnData::numeric((0..=10).map(f64::from).collect())).unwrap();
        p.add_plot(gid, 0, id).unwrap();
        p.graph_mut(gid).unwrap().layers[0].plots[1].x = Some(a);
        z = Some(id);
    });
    let z = z.unwrap();
    h.state_mut().doc.edit("Formula", |p| p.set_column_values_with(z, "col(A)", None, RecalcMode::Auto)).unwrap();
    settle(&mut h);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(missing(&values(&h, 1)), [3, 4, 5, 6]);
    assert_eq!(
        status_text(&h),
        "Deleted 4 data point(s) in the region; 1 column(s) calculated from a formula were left alone"
    );
}

#[test]
fn delete_data_in_region_refuses_an_interval_plot_with_the_reason() {
    // An interval plot draws the mean of its column with an interval: the raw values are not the points drawn.
    let mut h = region_graph("interval", false);
    let (y, gid) = (values(&h, 1), graph(&h).id);
    let interval = StatPlot::Interval { error: argos_core::graph::IntervalError::Ci, level: 0.95 };
    h.state_mut().doc.apply("Interval", |p| p.graph_mut(gid).unwrap().layers[0].plots[0].stat = Some(interval));
    settle(&mut h);
    let before = h.state().doc.undo_label().map(str::to_string);
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(values(&h, 1), y, "the values stay");
    assert!(status_text(&h).contains(KIND_NOTE), "{}", status_text(&h));
    assert_eq!(h.state().doc.undo_label().map(str::to_string), before, "no undo step");
}

#[test]
fn a_region_reads_a_sampled_column_at_its_own_x() {
    // The Y column stands at X = -3.4, -1.4, ..., not at the X column beside it: the points in the box (X 2.5 to 6.5)
    // are those of rows 3 and 4, at 2.6 and 4.6.
    let mut h = region_graph("sampled", false);
    h.state_mut().doc.apply("Sampling", |p| {
        let y = p.workbooks().next().unwrap().sheet().columns[1].id;
        p.column_mut(y).unwrap().sampling = Some(argos_core::sampling::SamplingInterval {
            x0: -3.4,
            inc: 2.0,
            long_name: "Time".into(),
            units: "s".into(),
        });
    });
    settle(&mut h);
    pick_on_shape(&mut h, 0, "Extract Data in Region");
    settle(&mut h);
    {
        let x = &project(&h).workbooks().last().unwrap().sheet().columns[0];
        assert_eq!((x.long_name.as_str(), x.units.as_str()), ("Time", "s"));
        let xs = x.numeric().unwrap();
        assert!(xs.len() == 2 && (xs[0] - 2.6).abs() < 1e-9 && (xs[1] - 4.6).abs() < 1e-9, "{xs:?}");
    }
    h.state_mut().doc.undo();
    show_window(&mut h, "Graph1 - sampled");
    pick_on_shape(&mut h, 0, "Delete Data in Region");
    settle(&mut h);
    assert_eq!(missing(&values(&h, 1)), [3, 4]);
}

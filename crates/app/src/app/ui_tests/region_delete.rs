//! Delete Data in Region (T422, T355): the points inside a drawn rectangle or ellipse lose their Y cells; the rows
//! and the X cells stay, and one undo step brings the values back.

use super::*;
use argos_core::RecalcMode;
use argos_core::shape::{Shape, ShapeKind};

/// y = x for 0 to 10 on axes 0 to 10, a rectangle over data 2.5 to 6.5 by 2 to 7 (the points 3, 4, 5 and 6) and,
/// with `two`, an ellipse over data 7.5 to 9.5 (the points 8 and 9 only).
fn region_graph(tag: &str, two: bool) -> Harness<'static, ArgosApp> {
    let mut text = String::from("x,y\n");
    for k in 0..=10 {
        text.push_str(&format!("{k},{k}\n"));
    }
    let data = csv_file("region-delete", tag, &text);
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

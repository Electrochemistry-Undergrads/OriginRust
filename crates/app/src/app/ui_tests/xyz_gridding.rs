//! Worksheet > Convert to Matrix > XYZ Gridding (T789).

use super::*;
use egui::accesskit::Role;

const MENU: [&str; 3] = ["Worksheet", "Convert to Matrix", "XYZ Gridding..."];

/// A workbook with scattered points of the plane z = 1 + 2x + 3y.
fn scattered() -> Harness<'static, ArgosApp> {
    let mut h = start(Vec::new());
    h.state_mut().doc.apply("Data", |p| {
        let book = p.add_workbook("scatter");
        let at = [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0), (0.3, 0.6), (0.7, 0.2), (0.5, 0.45), (0.8, 0.9)];
        let xs: Vec<f64> = at.iter().map(|p| p.0).collect();
        let ys: Vec<f64> = at.iter().map(|p| p.1).collect();
        let zs: Vec<f64> = at.iter().map(|p| 1.0 + 2.0 * p.0 + 3.0 * p.1).collect();
        for (d, v) in [(Designation::X, xs), (Designation::Y, ys), (Designation::Z, zs)] {
            p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap();
        }
    });
    settle(&mut h);
    show_data(&mut h);
    h
}

fn show_data(h: &mut Harness<'static, ArgosApp>) {
    let name = {
        let b = project(h).workbooks().next().unwrap();
        if b.long_name.is_empty() { b.name.clone() } else { format!("{} - {}", b.name, b.long_name) }
    };
    show_window(h, &name);
}

fn type_into(h: &mut Harness<'static, ArgosApp>, name: &str, text: &str) {
    h.get_by_role_and_label(Role::TextInput, name).click();
    settle(h);
    key_with(h, egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text(text.to_string()));
    settle(h);
}

fn choose_method(h: &mut Harness<'static, ArgosApp>, name: &str) {
    h.get_by_role_and_label(Role::ComboBox, "Gridding Method").click();
    settle(h);
    click(h, name);
}

fn has_box(h: &Harness<'static, ArgosApp>, name: &str) -> bool {
    h.query_by_role_and_label(Role::TextInput, name).is_some()
}

fn shows(h: &Harness<'static, ArgosApp>, text: &str) -> bool {
    h.query_all_by_role(Role::Label).any(|n| n.accesskit_node().value().is_some_and(|v| v.contains(text)))
}

fn matrices(h: &Harness<'static, ArgosApp>) -> Vec<argos_core::MatrixSheet> {
    project(h).matrix_books().map(|b| b.sheets[0].clone()).collect()
}

#[test]
fn scattered_points_make_a_matrix_from_the_window() {
    let mut h = scattered();
    let before = project(&h).clone();
    menu_path(&mut h, &MENU);
    assert!(shows(&h, "not a regular grid: they are gridded by Renka-Cline"));
    type_into(&mut h, "Columns", "5");
    type_into(&mut h, "Rows", "3");
    click(&mut h, "OK");
    assert!(h.state().xyz_gridding.is_none(), "OK closes the window: {}", h.state().status);
    assert!(h.state().status.contains("Renka-Cline"), "{}", h.state().status);
    let m = matrices(&h).pop().expect("a matrix book");
    assert_eq!((m.rows, m.cols, m.x_from, m.x_to), (3, 5, 0.0, 1.0));
    assert!((m.value(1, 2) - 3.5).abs() < 1e-9, "{}", m.value(1, 2));
    h.state_mut().doc.undo();
    assert_eq!(project(&h), &before, "one undo step");
}

#[test]
fn each_method_shows_its_parameters_and_a_refusal_keeps_the_window() {
    let mut h = scattered();
    let before = project(&h).clone();
    menu_path(&mut h, &MENU);
    assert!(!has_box(&h, "Smoothing") && !has_box(&h, "Search Radius"));
    choose_method(&mut h, "Shepard");
    assert!(has_box(&h, "Quadratic Interpolant Locality Factor (q)"));
    choose_method(&mut h, "Regular");
    assert!(!has_box(&h, "Columns"));
    click(&mut h, "OK");
    assert!(h.state().xyz_gridding.is_some() && shows(&h, "not on a regular grid"));
    choose_method(&mut h, "Kriging Correlation");
    assert!(has_box(&h, "Smoothing") && has_box(&h, "Search Radius") && has_box(&h, "Minimum Points"));
    type_into(&mut h, "Smoothing", "3");
    click(&mut h, "OK");
    assert!(shows(&h, "between 0 and 2") && project(&h) == &before);
    type_into(&mut h, "Smoothing", "1.5");
    type_into(&mut h, "X Minimum", "-1");
    h.get_by_label("No Extrapolation outside Boundary").click();
    settle(&mut h);
    click(&mut h, "OK");
    assert!(h.state().xyz_gridding.is_none(), "{}", h.state().status);
    let m = matrices(&h).pop().expect("a matrix book");
    assert_eq!((m.rows, m.cols, m.x_from, m.x_to), (20, 20, -1.0, 1.0));
    assert!(m.value(0, 0).is_nan() && m.value(10, 15).is_finite());

    // The new matrix window is the active one now.
    show_data(&mut h);
    menu_path(&mut h, &MENU);
    click(&mut h, "Cancel");
    assert!(h.state().xyz_gridding.is_none() && matrices(&h).len() == 1);
}

#[test]
fn the_thin_plate_spline_smoothing_box_and_an_empty_result() {
    let mut h = scattered();
    menu_path(&mut h, &MENU);
    choose_method(&mut h, "Thin Plate Spline");
    assert!(has_box(&h, "Smoothing"));
    assert!(h.query_by_role_and_label(Role::ComboBox, "Replace Duplicates With").is_none());
    type_into(&mut h, "Smoothing", "0");
    assert!(h.query_by_role_and_label(Role::ComboBox, "Replace Duplicates With").is_some());
    type_into(&mut h, "Columns", "3");
    type_into(&mut h, "Rows", "3");
    click(&mut h, "OK");
    let m = matrices(&h).pop().expect("a matrix book");
    // Without smoothing the spline through points of a plane is the plane.
    assert!((m.value(1, 1) - 3.5).abs() < 1e-9, "{}", m.value(1, 1));

    show_data(&mut h);
    menu_path(&mut h, &MENU);
    choose_method(&mut h, "Sparse");
    type_into(&mut h, "Columns", "4");
    type_into(&mut h, "Rows", "4");
    type_into(&mut h, "X Minimum", "-0.17");
    type_into(&mut h, "Y Minimum", "-0.17");
    click(&mut h, "OK");
    assert!(h.state().status.contains("Every cell of it is empty"), "{}", h.state().status);
}

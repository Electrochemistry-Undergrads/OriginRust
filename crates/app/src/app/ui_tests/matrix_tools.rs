//! Analysis > Mathematics > 2D Volume Integrate and 2D Interpolate/Extrapolate, Edit > Replace (in the
//! Matrix menu) and File > Export > Matrix as ASCII on a matrix window (T835).

use super::*;
use argos_core::matrix::MatrixSheet;

fn combo<'a>(h: &'a Harness<'static, ArgosApp>, value: &'a str) -> egui_kittest::Node<'a> {
    h.get(egui_kittest::kittest::By::new().role(egui::accesskit::Role::ComboBox).value(value))
}

fn choose(h: &mut Harness<'static, ArgosApp>, from: &str, to: &str) {
    combo(h, from).click();
    settle(h);
    h.get_all_by_label(to).last().unwrap().click();
    settle(h);
}

/// Types `text` into the text field of the Replace window that stands beside the label `label`: the
/// fields share a column just right of the widest label, so a click there is in the field.
fn type_into(h: &mut Harness<'static, ArgosApp>, label: &str, text: &str) {
    let widest = h.get_by_label("Find What (-- for Missing Value)").rect().right();
    let y = h.get_by_label(label).rect().center().y;
    click_at(h, egui::pos2(widest + 40.0, y));
    h.event(egui::Event::Text(text.to_string()));
    settle(h);
}

/// A new matrix window whose sheet holds `values` (row by row) on the given ranges.
fn matrix_with(
    h: &mut Harness<'static, ArgosApp>,
    rows: usize,
    cols: usize,
    values: Vec<f64>,
    x: (f64, f64),
    y: (f64, f64),
) -> WindowId {
    menu_path(h, &["File", "New", "Matrix..."]);
    let id = project(h).matrix_books().next().unwrap().id;
    h.state_mut().doc.apply("Values", |p| {
        let old = p.matrix_sheet(id, 0).unwrap().clone();
        let s = MatrixSheet::from_values(old.name, old.data_id, rows, cols, values, x, y).unwrap();
        *p.matrix_sheet_mut(id, 0).unwrap() = s;
    });
    settle(h);
    id
}

#[test]
fn volume_is_reported_in_the_status_bar_and_changes_nothing() {
    let mut h = start(Vec::new());
    let id = matrix_with(
        &mut h,
        3,
        4,
        vec![1.0, 2.0, 4.0, 7.0, 2.0, 3.0, 5.0, 8.0, 5.0, 6.0, 8.0, 11.0],
        (0.0, 3.0),
        (0.0, 2.0),
    );
    let before = project(&h).clone();
    menu_path(&mut h, &["Analysis", "Mathematics", "2D Volume Integrate"]);
    // the brief's example: 29 exactly
    assert_eq!(h.state().status, "Volume under MBook1: 29");
    assert_eq!(project(&h), &before, "no change of the matrix");
    assert_eq!(project(&h).matrix_sheet(id, 0).unwrap().rows, 3);
}

#[test]
fn volume_says_how_many_cells_have_a_missing_corner() {
    let mut h = start(Vec::new());
    // the corner value is missing: only the cell at the top left is left out. The other three cells
    // have means 4, 6 and 7 with spacing 1, so the volume is 17.
    matrix_with(&mut h, 3, 3, vec![f64::NAN, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0], (0.0, 2.0), (0.0, 2.0));
    menu_path(&mut h, &["Analysis", "Mathematics", "2D Volume Integrate"]);
    assert_eq!(h.state().status, "Volume under MBook1: 17 (1 cells with a missing corner left out)");
}

#[test]
fn replace_changes_the_cells_in_one_undo_step() {
    let mut h = start(Vec::new());
    let id = matrix_with(&mut h, 2, 3, vec![-3.0, -1.0, 0.0, 1.0, 2.005, f64::NAN], (1.0, 3.0), (1.0, 2.0));
    let before = project(&h).clone();
    menu_path(&mut h, &["Matrix", "Replace..."]);
    type_into(&mut h, "Find What (-- for Missing Value)", "2");
    type_into(&mut h, "Replace With", "9");
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_none(), "OK closes the window");
    assert_eq!(h.state().doc.undo_label(), Some("Replace Values"));
    let s = project(&h).matrix_sheet(id, 0).unwrap();
    // the brief's case C: only 2.005 is within 0.01 of 2
    assert_eq!(s.value(1, 1), 9.0);
    assert_eq!(s.value(0, 0), -3.0);
    assert!(s.value(1, 2).is_nan());
    assert!(h.state().status.contains("1 cells found"), "{}", h.state().status);
    h.state_mut().doc.undo();
    assert_eq!(project(&h), &before, "one undo step");
}

#[test]
fn interpolate_refuses_missing_values_then_makes_a_new_book() {
    let mut h = start(Vec::new());
    let id = matrix_with(&mut h, 2, 2, vec![1.0, 2.0, 3.0, f64::NAN], (0.0, 1.0), (0.0, 1.0));
    menu_path(&mut h, &["Analysis", "Mathematics", "2D Interpolate/Extrapolate..."]);
    // Spline is the default and refuses the missing value: the window stays open with the reason
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_some(), "the window stays open");
    assert_eq!(project(&h).matrix_books().count(), 1, "no new book");
    // Nearest takes the value as it is
    choose(&mut h, "Spline", "Nearest");
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("2D Interpolate/Extrapolate"));
    let new = project(&h).matrix_books().nth(1).expect("a new matrix book");
    assert_eq!(new.long_name, "Interpolation of MBook1");
    assert_eq!(project(&h).matrix_sheet(id, 0).unwrap().rows, 2, "the input is unchanged");
}

#[test]
fn matrix_as_ascii_is_in_the_export_menu_of_a_matrix_window() {
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "New", "Matrix..."]);
    menu_path(&mut h, &["File", "Export"]);
    h.get_by_label("Matrix as ASCII...");
}

#[test]
fn set_dimensions_refuses_a_range_that_is_not_finite() {
    // A number box takes "nan" and "inf"; the project file cannot hold them.
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "New", "Matrix..."]);
    let before = project(&h).clone();
    for (row, text) in [("X from / to", "nan"), ("Y from / to", "inf")] {
        menu_path(&mut h, &["Matrix", "Set Dimensions/Labels..."]);
        let line = h.get_by_label(row).rect();
        let first = h
            .query_all_by_role(egui::accesskit::Role::SpinButton)
            .map(|n| n.rect())
            .filter(|r| r.left() > line.right() && (r.center().y - line.center().y).abs() < 6.0)
            .min_by(|a, b| a.left().total_cmp(&b.left()))
            .expect("the box of the first end");
        double_click_at(&mut h, first.center());
        ctrl(&mut h, egui::Key::A);
        h.event(egui::Event::Text(text.to_string()));
        settle(&mut h);
        h.key_press(egui::Key::Tab);
        settle(&mut h);
        click(&mut h, "OK");
        assert!(h.state().matrix_dialog.is_some(), "{row} {text}: the window stays open");
        assert!(has_label(&h, "the X and Y ranges must be finite numbers"), "{row} {text}: it says why");
        assert!(project(&h) == &before, "{row} {text}: the matrix is as it was");
        click(&mut h, "Cancel");
    }
}

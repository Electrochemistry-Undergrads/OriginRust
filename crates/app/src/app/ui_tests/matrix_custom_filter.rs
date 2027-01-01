//! Analysis > Mathematics > Custom Filter on a matrix window (T755).

use super::*;
use argos_core::MatrixSheet;
use argos_core::matrix_project::MatrixOp;

fn combo<'a>(h: &'a Harness<'static, ArgosApp>, value: &'a str) -> egui_kittest::Node<'a> {
    h.get(egui_kittest::kittest::By::new().role(egui::accesskit::Role::ComboBox).value(value))
}

/// The radio button `label` of the dialog: the menu bar has a button of the same name ("Matrix"), drawn first.
fn radio(h: &mut Harness<'static, ArgosApp>, label: &str) {
    h.get_all_by_label(label).last().unwrap().click();
    settle(h);
}

/// A 3 x 4 matrix holding 10 (r + 1) + (c + 1) in a new matrix window, which is the active one.
fn new_input(h: &mut Harness<'static, ArgosApp>) -> WindowId {
    menu_path(h, &["File", "New", "Matrix..."]);
    let id = project(h).matrix_books().last().unwrap().id;
    h.state_mut().doc.apply("Values", |p| {
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 3, cols: 4, ranges: Some((10.0, 40.0, 1.0, 3.0)) })
            .unwrap();
        // Rows 11..14, 21..24, 31..34.
        p.apply_matrix_op(id, 0, &MatrixOp::SetValues("i*10+j".into())).unwrap();
    });
    settle(h);
    id
}

/// A matrix book of `rows` x `cols` cells with `values`, added to the project as a kernel.
fn add_kernel(h: &mut Harness<'static, ArgosApp>, rows: usize, cols: usize, values: Vec<f64>) {
    let sheet = MatrixSheet::from_values("MSheet1", 9001, rows, cols, values, (10.0, 40.0), (1.0, 3.0)).unwrap();
    h.state_mut().doc.apply("Kernel", |p| {
        p.adopt_matrix_book("Kernel", vec![sheet]);
    });
    settle(h);
}

#[test]
fn custom_filter_opens_from_the_menu_and_writes_a_new_book_or_the_input() {
    let mut h = start(Vec::new());
    let _ = new_input(&mut h);
    let before = project(&h).clone();
    menu_path(&mut h, &["Analysis", "Mathematics", "Custom Filter..."]);
    // The settings it opens with: the kernel 1 2 1 / 2 4 2 / 1 2 1 typed in, divided by its sum, Zero Padding,
    // and no other matrix to take a kernel from.
    combo(&h, "Zero Padding");
    assert!(h.get_all_by_label("Matrix").last().unwrap().accesskit_node().is_disabled(), "no other matrix to take");
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_none(), "OK closes the window");
    assert_eq!(h.state().doc.undo_label(), Some("Custom Filter"));
    let book = project(&h).matrix_books().nth(1).expect("a new matrix book").clone();
    assert_eq!((book.long_name.as_str(), book.sheets[0].name.as_str()), ("Custom Filter of MBook1", "Custom Filter"));
    let f = &book.sheets[0];
    assert_eq!((f.x_from, f.x_to, f.y_from, f.y_to), (10.0, 40.0, 1.0, 3.0));
    // Inside: 1 * 11 + 2 * 12 + 13, 2 * 21 + 4 * 22 + 2 * 23 and 31 + 2 * 32 + 33 make 352, over 16: a plane's
    // mean is its middle. At the corner, zeros pad: (4 * 11 + 2 * 12 + 2 * 21 + 22) / 16 = 132 / 16.
    assert_eq!((f.value(1, 1), f.value(0, 0)), (22.0, 132.0 / 16.0));
    h.state_mut().doc.undo();
    assert_eq!(project(&h), &before, "one undo step");
    settle(&mut h);
}

#[test]
fn custom_filter_takes_the_kernel_from_another_matrix_and_writes_over_the_input() {
    let mut h = start(Vec::new());
    // A 3 x 3 kernel of ones, as another matrix book: the mean of the 3 x 3 cells around each cell.
    add_kernel(&mut h, 3, 3, vec![1.0; 9]);
    let id = new_input(&mut h);
    assert_eq!(project(&h).matrix_books().count(), 2);
    menu_path(&mut h, &["Analysis", "Mathematics", "Custom Filter..."]);
    radio(&mut h, "Matrix");
    radio(&mut h, "Input matrix");
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_none(), "OK closes the window");
    assert_eq!(project(&h).matrix_books().count(), 2, "no new book");
    assert_eq!(h.state().doc.undo_label(), Some("Custom Filter"));
    let f = project(&h).matrix_sheet(id, 0).unwrap();
    // The corner: (11 + 12 + 21 + 22) / 9 with zeros padding. The inner cell: 198 / 9 = 22.
    assert!((f.value(0, 0) - 66.0 / 9.0).abs() < 1e-12 && (f.value(1, 1) - 22.0).abs() < 1e-12);
    assert_eq!(f.name, "MSheet1");
}

#[test]
fn a_kernel_that_is_refused_keeps_the_window_open_and_changes_nothing() {
    let mut h = start(Vec::new());
    // A 2 x 2 matrix has no middle element: the window says so and stays open.
    add_kernel(&mut h, 2, 2, vec![1.0; 4]);
    let _ = new_input(&mut h);
    let before = project(&h).clone();
    let label_before = h.state().doc.undo_label().map(str::to_string);
    menu_path(&mut h, &["Analysis", "Mathematics", "Custom Filter..."]);
    radio(&mut h, "Matrix");
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_some(), "the window stays open");
    assert!(h.query_all_by_label_contains("needs an odd number").next().is_some(), "the reason is shown");
    assert_eq!(project(&h).matrix_books().count(), before.matrix_books().count(), "no new book");
    assert_eq!(project(&h), &before, "nothing changed");
    assert_eq!(h.state().doc.undo_label().map(str::to_string), label_before);
}

#[test]
fn a_workbook_has_no_custom_filter_item() {
    let mut h = start(vec![data_file("custom-filter")]);
    show_window(&mut h, "Book1 - sample.csv");
    let refused = menus::resolve(&menus::Cmd::Matrix(menus::MatrixCmd::CustomFilter), &h.state().menu_context());
    assert_eq!(refused.err(), Some("Activate a matrix window first"));
}

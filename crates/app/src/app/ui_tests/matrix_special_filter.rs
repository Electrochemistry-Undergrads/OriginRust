//! Analysis > Mathematics > Special Filter on a matrix window (T755).

use super::*;
use argos_core::matrix_project::MatrixOp;

fn combo<'a>(h: &'a Harness<'static, ArgosApp>, value: &'a str) -> egui_kittest::Node<'a> {
    h.get(egui_kittest::kittest::By::new().role(egui::accesskit::Role::ComboBox).value(value))
}

fn choose(h: &mut Harness<'static, ArgosApp>, from: &str, to: &str) {
    combo(h, from).click();
    settle(h);
    h.get_all_by_label(to).last().unwrap().click();
    settle(h);
}

#[test]
fn special_filter_opens_from_the_menu_and_writes_a_new_book_or_the_input() {
    let mut h = start(Vec::new());
    menu_path(&mut h, &["File", "New", "Matrix..."]);
    let id = project(&h).matrix_books().next().unwrap().id;
    h.state_mut().doc.apply("Values", |p| {
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows: 3, cols: 4, ranges: Some((10.0, 40.0, 1.0, 3.0)) })
            .unwrap();
        // Rows 11..14, 21..24, 31..34.
        p.apply_matrix_op(id, 0, &MatrixOp::SetValues("i*10+j".into())).unwrap();
    });
    settle(&mut h);
    let before = project(&h).clone();
    menu_path(&mut h, &["Analysis", "Mathematics", "Special Filter..."]);
    // The settings it opens with: Average, Zero Padding.
    combo(&h, "Zero Padding");
    choose(&mut h, "Average", "Vertical Sobel");
    choose(&mut h, "Zero Padding", "Map Padding");
    click(&mut h, "OK");
    assert!(h.state().matrix_dialog.is_none(), "OK closes the window");
    assert_eq!(h.state().doc.undo_label(), Some("Special Filter"));
    let book = project(&h).matrix_books().nth(1).expect("a new matrix book").clone();
    assert_eq!((book.long_name.as_str(), book.sheets[0].name.as_str()), ("Special Filter of MBook1", "Vertical Sobel"));
    let f = &book.sheets[0];
    assert_eq!((f.x_from, f.x_to, f.y_from, f.y_to), (10.0, 40.0, 1.0, 3.0));
    // Inside, a step of -1 per column over two columns with weights 1, 2, 1: -8. In the first column the
    // cell itself stands on its left: -4.
    assert_eq!((f.value(1, 1), f.value(1, 0)), (-8.0, -4.0));
    h.state_mut().doc.undo();
    assert_eq!(project(&h), &before, "one undo step");
    settle(&mut h);

    // Over the input, with the settings it opens with: the corner is (11 + 12 + 21 + 22) / 9.
    menu_path(&mut h, &["Analysis", "Mathematics", "Special Filter..."]);
    h.get_by_label("[MBook1]MSheet1");
    // Escape closes the open list only.
    combo(&h, "Average").click();
    settle(&mut h);
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().matrix_dialog.is_some(), "the window stays");
    click(&mut h, "Input matrix");
    click(&mut h, "OK");
    assert_eq!(project(&h).matrix_books().count(), 1, "no new book");
    let f = project(&h).matrix_sheet(id, 0).unwrap();
    assert!((f.value(0, 0) - 66.0 / 9.0).abs() < 1e-12 && (f.value(1, 1) - 22.0).abs() < 1e-12);
    assert_eq!(f.name, "MSheet1");
    h.state_mut().doc.undo();
    assert_eq!(project(&h), &before, "one undo step");
}

#[test]
fn a_workbook_has_the_item_disabled() {
    let mut h = start(vec![data_file("special-filter")]);
    show_window(&mut h, "Book1 - sample.csv");
    let refused = menus::resolve(&menus::Cmd::Matrix(menus::MatrixCmd::SpecialFilter), &h.state().menu_context());
    assert_eq!(refused.err(), Some("Activate a matrix window first"));
    menu_path(&mut h, &["Analysis", "Mathematics"]);
    assert!(is_disabled(&h, "Special Filter..."));
}

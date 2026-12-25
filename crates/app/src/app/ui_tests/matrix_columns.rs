//! The matrix window with many columns (T824): only what is in view is laid out.

use super::*;
use argos_core::matrix_project::MatrixOp;
use egui::accesskit::Role;

/// An empty project with one matrix window of `rows` x `cols`.
fn wide(rows: usize, cols: usize) -> (Harness<'static, ArgosApp>, argos_core::WindowId) {
    let mut h = start(Vec::new());
    let mut id = argos_core::WindowId(0);
    h.state_mut().doc.apply("Matrix", |p| {
        id = p.add_matrix_book("");
        p.apply_matrix_op(id, 0, &MatrixOp::SetDimensions { rows, cols, ranges: None }).unwrap();
    });
    settle(&mut h);
    (h, id)
}

/// The empty cells laid out.
fn cells(h: &Harness<'static, ArgosApp>) -> usize {
    h.query_all_by_label("--").count()
}

/// Where the column or row number `n` is drawn (the first such label).
fn number(h: &Harness<'static, ArgosApp>, n: usize) -> Option<egui::Rect> {
    let text = n.to_string();
    h.query_all(By::new().role(Role::Label).predicate(move |node| node.value().as_deref() == Some(&text)))
        .next()
        .map(|node| node.rect())
}

/// Turns the wheel over the grid far enough to reach either end.
fn wheel(h: &mut Harness<'static, ArgosApp>, x: f32, y: f32) {
    let over = h.get_all_by_label("--").next().expect("a cell").rect().center();
    h.event(egui::Event::PointerMoved(over));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(x, y),
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(60);
}

#[test]
fn only_the_columns_and_rows_in_view_are_laid_out() {
    let (mut h, _) = wide(2000, 5000);
    let first = cells(&h);
    assert!(first > 10 && first < 600, "{first} cells for 2000 x 5000");
    assert!(number(&h, 1).is_some() && number(&h, 5000).is_none());
    wheel(&mut h, -1e7, 0.0);
    assert!(number(&h, 5000).is_some(), "the scroll reaches the last column");
    assert!(cells(&h) < 600, "{}", cells(&h));
    wheel(&mut h, 0.0, -1e7);
    assert!(number(&h, 2000).is_some() && number(&h, 5000).is_some(), "the headers stay at the edges");
    assert!(cells(&h) < 600, "{}", cells(&h));
}

#[test]
fn the_last_column_is_edited_and_the_number_lands_in_it() {
    let (mut h, id) = wide(4, 5000);
    wheel(&mut h, -1e7, 0.0);
    let last = number(&h, 5000).expect("the last column's number");
    // The second row, under the column numbers.
    let at = egui::pos2(last.center().x, h.get_all_by_label("--").next().unwrap().rect().center().y + 20.0);
    double_click_at(&mut h, at);
    assert_eq!(h.state().matrices[&id].editing_cell(), Some((0, 1, 4999)));
    h.event(egui::Event::Text("8.25".into()));
    // Scrolled out of sight and back, the editor keeps its text and the keyboard.
    wheel(&mut h, 1e7, 0.0);
    wheel(&mut h, -1e7, 0.0);
    h.event(egui::Event::Text("5".into()));
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    let sheet = project(&h).matrix_sheet(id, 0).unwrap();
    assert_eq!(sheet.value(1, 4999), 8.255);
    assert_eq!(sheet.values().iter().filter(|v| !v.is_nan()).count(), 1);
    assert_eq!(h.state().doc.undo_label(), Some("Edit matrix cell"));
}

#[test]
fn a_dragged_column_keeps_its_width_and_a_double_click_fits_it() {
    let (mut h, id) = wide(3, 200);
    let centre = |h: &Harness<'static, ArgosApp>, n: usize| number(h, n).expect("a column number").center();
    let (one, two) = (centre(&h, 2), centre(&h, 3));
    let width = two.x - one.x;
    assert!((width - 72.0).abs() < 1.0, "{width}");
    // The line at the right of column 2 (the row numbers also read 2: take the column's).
    let line = egui::pos2(one.x + width / 2.0, one.y);
    drag(&mut h, line, line + egui::vec2(100.0, 0.0));
    let moved = centre(&h, 3).x - two.x;
    assert!((moved - 100.0).abs() < 2.0, "the columns after it move: {moved}");
    double_click_at(&mut h, line + egui::vec2(100.0, 0.0));
    settle(&mut h);
    assert!(centre(&h, 3).x < two.x, "fitted to what it shows, which is narrow");
    assert!(project(&h).matrix_sheet(id, 0).unwrap().values().iter().all(|v| v.is_nan()));
}

/// Prints the frame time (`--ignored --nocapture`); the brief has the numbers.
#[test]
#[ignore = "a measurement, not a check"]
fn timing_of_a_wide_matrix_window() {
    for (rows, cols) in [(4, 100), (4, 2000), (4, 10000), (200, 100), (200, 2000), (200, 10000)] {
        let (mut h, _) = wide(rows, cols);
        h.run_steps(4);
        let t = std::time::Instant::now();
        h.run_steps(10);
        println!("{rows} x {cols}: {:?} per frame, {} cells", t.elapsed() / 10, cells(&h));
    }
}

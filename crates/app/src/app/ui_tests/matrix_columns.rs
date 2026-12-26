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

#[test]
fn a_column_narrowed_at_the_right_end_stops_where_the_pointer_does() {
    let (mut h, _) = wide(5, 30);
    wheel(&mut h, -1e7, 0.0);
    let centre = |h: &Harness<'static, ArgosApp>, n: usize| number(h, n).expect("a column number").center();
    // The header is centred in its column, so this is half of the two widths together.
    let width = |h: &Harness<'static, ArgosApp>| 2.0 * (centre(h, 29).x - centre(h, 28).x) - 72.0;
    let line = egui::pos2(centre(&h, 28).x + 36.0, centre(&h, 28).y);
    let button = |pos, pressed| egui::Event::PointerButton {
        pos,
        button: egui::PointerButton::Primary,
        pressed,
        modifiers: egui::Modifiers::NONE,
    };
    h.event(egui::Event::PointerMoved(line));
    h.step();
    h.event(button(line, true));
    h.step();
    let to = line - egui::vec2(20.0, 0.0);
    h.event(egui::Event::PointerMoved(to));
    h.run_steps(20);
    assert!((width(&h) - 52.0).abs() < 2.0, "{}", width(&h));
    // Wider again, past where the line was: the drag is still held.
    let to = line + egui::vec2(20.0, 0.0);
    h.event(egui::Event::PointerMoved(to));
    h.run_steps(20);
    assert!((width(&h) - 92.0).abs() < 2.0, "{}", width(&h));
    h.event(button(to, false));
    settle(&mut h);
}

/// Where the editor holding `text` is.
fn editor(h: &Harness<'static, ArgosApp>, text: &str) -> egui::Rect {
    h.get(By::new().role(Role::TextInput).predicate(|node| node.value().as_deref() == Some(text))).rect()
}

#[test]
fn typing_brings_the_cell_clear_of_the_row_and_column_numbers() {
    let (mut h, id) = wide(100, 3);
    let first = h.get_all_by_label("--").next().expect("a cell").rect();
    // Half of the first row is under the column numbers.
    wheel(&mut h, 0.0, -10.0);
    let header = number(&h, 1).expect("the column numbers").center().y + 10.0;
    double_click_at(&mut h, egui::pos2(first.center().x, header + 4.0));
    assert_eq!(h.state().matrices[&id].editing_cell(), Some((0, 0, 0)));
    h.event(egui::Event::Text("7".into()));
    h.run_steps(60);
    assert!(editor(&h, "7").top() >= header - 1.0, "{:?} below {header}", editor(&h, "7"));
    // Scrolled out of sight, typing brings it back.
    let over = egui::pos2(first.center().x, header + 100.0);
    h.event(egui::Event::PointerMoved(over));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -600.0),
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(60);
    h.event(egui::Event::Text("5".into()));
    h.run_steps(60);
    let at = editor(&h, "75");
    assert!(at.top() >= header - 1.0 && at.bottom() < header + 100.0, "{at:?}");
}

/// T825: the editor's cell is wider than the window; typing shows its right end, where the text is.
#[test]
fn typing_in_a_column_wider_than_the_window_shows_where_the_text_is() {
    let (mut h, id) = wide(3, 3);
    let one = number(&h, 2).expect("a column number").center();
    let line = egui::pos2(one.x - 36.0, one.y);
    drag(&mut h, line, line + egui::vec2(3000.0, 0.0));
    settle(&mut h);
    let window = h.query_all(By::new().role(Role::Window)).next().expect("the matrix window").rect().right();
    // The first row, under the column numbers.
    double_click_at(&mut h, egui::pos2(one.x - 72.0, one.y + 20.0));
    assert_eq!(h.state().matrices[&id].editing_cell(), Some((0, 0, 0)));
    h.event(egui::Event::Text("7".into()));
    h.run_steps(60);
    let at = editor(&h, "7");
    assert!(at.width() > 2000.0 && at.right() <= window, "{at:?}, window to {window}");
}

/// T825: the scroll bars lie over the content; the last row and column scroll clear of them.
#[test]
fn the_last_row_and_column_take_a_click_clear_of_the_scroll_bars() {
    for (x, y) in [(0.0, 7.0), (29.0, 0.0)] {
        let (mut h, id) = wide(100, 30);
        wheel(&mut h, -1e7, -1e7);
        let at = egui::pos2(number(&h, 30).unwrap().center().x, number(&h, 100).unwrap().center().y);
        double_click_at(&mut h, at + egui::vec2(x, y));
        assert_eq!(h.state().matrices[&id].editing_cell(), Some((0, 99, 29)), "{x} {y}");
    }
}

#[test]
fn the_rows_at_the_end_of_millions_stay_apart_and_the_last_one_is_edited() {
    let rows = 4_000_000;
    let (mut h, id) = wide(rows, 1);
    let header = number(&h, 1).expect("the column number").center().y;
    wheel(&mut h, 0.0, -1e9);
    // T825: the column number stays where it was.
    let now = number(&h, 1).expect("the column number at the end").center().y;
    assert!((now - header).abs() < 0.5, "{now} {header}");
    let ys: Vec<f32> =
        (rows - 9..=rows).map(|n| number(&h, n).unwrap_or_else(|| panic!("row {n}")).center().y).collect();
    assert!(ys.windows(2).all(|y| (y[1] - y[0] - 20.0).abs() < 0.5), "{ys:?}");
    let x = h.get_all_by_label("--").next().expect("a cell").rect().center().x;
    double_click_at(&mut h, egui::pos2(x, ys[9]));
    assert_eq!(h.state().matrices[&id].editing_cell(), Some((0, rows - 1, 0)));
}

#[test]
fn the_matrix_of_the_next_project_starts_at_its_first_cell() {
    let (mut h, _) = wide(300, 300);
    let other = data_file("matrix-scroll").with_file_name("other.argos");
    argos_io::save::save_project(project(&h), &other).unwrap();
    wheel(&mut h, -1e7, -1e7);
    assert!(number(&h, 300).is_some() && number(&h, 1).is_none());
    assert!(h.state_mut().load_project(other), "the other project opens");
    settle(&mut h);
    assert!(number(&h, 1).is_some() && number(&h, 300).is_none());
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

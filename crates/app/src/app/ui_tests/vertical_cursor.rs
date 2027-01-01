//! Gadgets > Vertical Cursor (T144, graphing "Vertical Cursor gadget").

use super::*;
use crate::gadget::{GadgetKind, GadgetOp};

#[test]
fn the_vertical_cursor_reads_every_plot_at_its_x() {
    // The sample: up = 2t + 0.5 and down = -10t + 40.5 at t = 1..4.
    let mut h = start(vec![data_file("vertical-cursor")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartVerticalCursor { graph }, &ctx);
    settle(&mut h);
    let mut g = h.state().graphs[&graph].gadget.expect("the gadget is open");
    assert_eq!(g.kind, GadgetKind::VerticalCursor);
    assert_eq!(g.x0, g.x1, "a line, not a band");
    assert!(g.snap, "Snap Cursor to Nearest X is on");
    let on_data = [1.0, 2.0, 3.0, 4.0].contains(&g.x0);
    assert!(on_data, "it opens on a data X: {}", g.x0);
    // Between two points, without snapping, the Y values are interpolated.
    g.snap = false;
    (g.x0, g.x1) = (2.5, 2.5);
    let rows = g.cursor_rows(project(&h), graph);
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!((rows[0].y - 5.5).abs() < 1e-9 && (rows[1].y - 15.5).abs() < 1e-9, "{rows:?}");
    assert!(rows.iter().all(|r| r.layer == 0 && r.x == 2.5) && !rows[0].name.is_empty());
    // Snapping takes the nearest X of the data (a tie goes to the first), and typing outside is refused.
    assert_eq!(g.snapped(project(&h), graph, 2.4), 2.0);
    assert_eq!(g.snapped(project(&h), graph, 2.6), 3.0);
    assert_eq!(g.x_extent(project(&h), graph), Some((1.0, 4.0)));
    (g.x0, g.x1) = (9.0, 9.0);
    assert!(g.cursor_rows(project(&h), graph).is_empty(), "beyond the data");
    assert_eq!(crate::gadget::y_at(&[0.0, 2.0], &[0.0, 4.0], 0.5), Some(1.0));
}

/// The Vertical Cursor on the sample, its line at `x`, Snap Cursor off.
fn cursor_at(x: f64) -> (Harness<'static, ArgosApp>, WindowId) {
    let mut h = start(vec![data_file("cursor-report")]);
    let ctx = h.ctx.clone();
    let graph = project(&h).graphs().next().unwrap().id;
    h.state_mut().apply(Action::StartVerticalCursor { graph }, &ctx);
    settle(&mut h);
    set_cursor(&mut h, graph, x);
    (h, graph)
}

fn set_cursor(h: &mut Harness<'static, ArgosApp>, graph: WindowId, x: f64) {
    let g = h.state_mut().graphs.get_mut(&graph).unwrap().gadget.as_mut().unwrap();
    g.snap = false;
    (g.x0, g.x1) = (x, x);
    settle(h);
}

fn output(h: &mut Harness<'static, ArgosApp>, graph: WindowId) {
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Gadget { graph, op: GadgetOp::NewOutput }, &ctx);
    settle(h);
}

/// The sheet of the report for the graph, in the workbook Cursor.
fn report_sheet(h: &Harness<'static, ArgosApp>, graph: WindowId) -> Option<argos_core::Worksheet> {
    let name = project(h).graph(graph)?.name.clone();
    let book = project(h).workbooks().find(|b| b.long_name == "Cursor")?;
    book.sheets.iter().find(|s| s.name == name).cloned()
}

#[test]
fn output_report_adds_a_row_of_readings_and_each_click_is_one_undo_step() {
    // up = 2t + 0.5 and down = -10t + 40.5: at 2.5 the readings are 5.5 and 15.5, at 3 they are 6.5 and 10.5.
    let (mut h, graph) = cursor_at(2.5);
    output(&mut h, graph);
    let name = project(&h).graph(graph).unwrap().name.clone();
    let sheet = report_sheet(&h, graph).expect("the sheet named as the graph");
    let names: Vec<&str> = sheet.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names, ["Cursor Location", "B", "C"]);
    assert_eq!(sheet.columns[0].numeric().unwrap(), [2.5]);
    assert_eq!(sheet.columns[1].numeric().unwrap(), [5.5]);
    assert_eq!(sheet.columns[2].numeric().unwrap(), [15.5]);
    assert_eq!(sheet.columns[2].params.get("Graph"), Some(&name));
    assert_eq!(h.state().doc.undo_label(), Some("Vertical Cursor"));
    set_cursor(&mut h, graph, 3.0);
    output(&mut h, graph);
    let sheet = report_sheet(&h, graph).unwrap();
    assert_eq!(sheet.columns.len(), 3, "the same columns again");
    assert_eq!(sheet.columns[0].numeric().unwrap(), [2.5, 3.0]);
    assert_eq!(sheet.columns[1].numeric().unwrap(), [5.5, 6.5]);
    assert_eq!(sheet.columns[2].numeric().unwrap(), [15.5, 10.5]);
    // One undo takes away the second row only; a second one takes the workbook away.
    h.state_mut().doc.undo();
    settle(&mut h);
    assert_eq!(report_sheet(&h, graph).unwrap().columns[0].numeric().unwrap(), [2.5]);
    h.state_mut().doc.undo();
    settle(&mut h);
    assert!(project(&h).workbooks().all(|b| b.long_name != "Cursor"), "the workbook is gone");
}

#[test]
fn output_report_with_no_value_at_the_cursor_warns_and_changes_nothing() {
    let (mut h, graph) = cursor_at(9.0);
    let label = h.state().doc.undo_label().map(str::to_string);
    output(&mut h, graph);
    assert!(project(&h).workbooks().all(|b| b.long_name != "Cursor"));
    assert_eq!(h.state().doc.undo_label().map(str::to_string), label);
}

#[test]
fn a_hidden_plot_leaves_its_cell_empty_and_the_other_column_its_own_value() {
    let (mut h, graph) = cursor_at(2.5);
    output(&mut h, graph);
    edit_graph(&mut h, |g| g.layers[0].plots[0].visible = false);
    set_cursor(&mut h, graph, 3.0);
    output(&mut h, graph);
    let sheet = report_sheet(&h, graph).unwrap();
    assert!(sheet.columns[1].numeric().unwrap()[1].is_nan(), "up is hidden: its cell is empty");
    assert_eq!(sheet.columns[2].numeric().unwrap(), [15.5, 10.5]);
}

#[test]
fn the_output_report_button_and_go_to_report_worksheet_work_from_the_window() {
    let (mut h, graph) = cursor_at(2.5);
    assert!(is_disabled(&h, "Go to Report Worksheet"), "no report yet");
    click(&mut h, "Output Report");
    assert!(report_sheet(&h, graph).is_some(), "the button makes the reading");
    assert!(!is_disabled(&h, "Go to Report Worksheet"));
    let book = project(&h).workbooks().find(|b| b.long_name == "Cursor").unwrap().id;
    // The user is back at the graph's window; the button brings the report forward.
    h.state_mut().workspace.activate(graph);
    settle(&mut h);
    assert_ne!(h.state().workspace.active(), Some(book));
    click(&mut h, "Go to Report Worksheet");
    settle(&mut h);
    assert_eq!(h.state().workspace.active(), Some(book), "the report comes forward");
}

/// The column of the report sheet with this long name.
fn report_column(h: &Harness<'static, ArgosApp>, graph: WindowId, long: &str) -> argos_core::Column {
    let sheet = report_sheet(h, graph).expect("the report sheet");
    sheet.columns.iter().find(|c| c.long_name == long).cloned().expect("the column")
}

#[test]
fn a_text_cell_of_the_report_sheet_survives_the_next_reading() {
    let (mut h, graph) = cursor_at(2.5);
    output(&mut h, graph);
    // The user turns the reading column "B" into Text & Numeric and types a note in row 2, the next row's place.
    let id = report_column(&h, graph, "B").id;
    h.state_mut().doc.apply("Test note", move |p| {
        let c = p.column_mut(id).unwrap();
        let numbers = c.numeric().unwrap().to_vec();
        c.data = argos_core::ColumnData::mixed(numbers, [(1, "peak".to_string())].into_iter().collect());
    });
    settle(&mut h);
    set_cursor(&mut h, graph, 3.0);
    output(&mut h, graph);
    let col = report_column(&h, graph, "B");
    assert_eq!(col.data.text_cell(1), Some("peak"), "the note is still there");
    assert!(matches!(col.data, argos_core::ColumnData::Mixed { .. }), "the column keeps its type");
    assert_eq!(col.numeric().unwrap()[2], 6.5, "the new reading");
    assert_eq!(col.numeric().unwrap()[0], 5.5, "the first reading");
}

#[test]
fn two_plots_of_one_y_against_different_x_each_keep_their_own_reading() {
    let (mut h, graph) = cursor_at(2.5);
    // A second X column, 2, 4, 6, 8: plotting up (B) against it gives 3 at the cursor, not 5.5.
    let book = project(&h).workbooks().find(|b| b.long_name != "Cursor").unwrap().id;
    h.state_mut().doc.apply("Test X", move |p| {
        p.add_column(book, 0, argos_core::Designation::X, argos_core::ColumnData::numeric(vec![2.0, 4.0, 6.0, 8.0]))
            .unwrap();
    });
    settle(&mut h);
    let x2 = project(&h).workbooks().find(|b| b.long_name != "Cursor").unwrap().sheets[0].columns.last().unwrap().id;
    edit_graph(&mut h, move |g| {
        let mut plot = g.layers[0].plots[0].clone();
        plot.x = Some(x2);
        g.layers[0].plots.push(plot);
    });
    set_cursor(&mut h, graph, 2.5);
    output(&mut h, graph);
    let sheet = report_sheet(&h, graph).unwrap();
    // up against A (5.5), down (15.5), up against the new X (3): the two "B" columns are different.
    assert_eq!(sheet.columns.len(), 4, "{:?}", sheet.columns.iter().map(|c| &c.comments).collect::<Vec<_>>());
    assert_eq!(sheet.columns[1].numeric().unwrap(), [5.5]);
    assert_eq!(sheet.columns[3].numeric().unwrap(), [3.0]);
    assert_ne!(sheet.columns[1].comments, sheet.columns[3].comments);
}

#[test]
fn the_comment_names_the_source_columns_by_their_short_names() {
    let (mut h, graph) = cursor_at(2.5);
    let up = project(&h).graphs().next().unwrap().layers[0].plots[0].y;
    h.state_mut().doc.apply("Test short name", move |p| p.column_mut(up).unwrap().short_name = "Q".to_string());
    settle(&mut h);
    output(&mut h, graph);
    let book = project(&h).workbooks().find(|b| b.long_name != "Cursor").unwrap();
    let (b, s) = (book.name.clone(), book.sheets[0].name.clone());
    let expect = format!("[{b}]{s}!Q, Layer 1, X [{b}]{s}!A");
    assert_eq!(report_column(&h, graph, "Q").comments, expect);
}

#[test]
fn two_row_ranges_of_one_curve_are_two_readings() {
    // up = 2t + 0.5 at t = 1, 2, 3, 4, then the sheet's own rows 1-2 and 3-4 as two plots over the same X range:
    // X is made 1, 4, 1, 4, so at 2.5 the first branch (2.5, 4.5) reads 3.5 and the second (6.5, 8.5) 7.5.
    let (mut h, graph) = cursor_at(2.5);
    let x = project(&h).graph(graph).unwrap().layers[0].plots[0].x.unwrap();
    h.state_mut().doc.apply("Test loop", move |p| {
        *p.column_mut(x).unwrap().numeric_mut().unwrap() = vec![1.0, 4.0, 1.0, 4.0];
    });
    edit_graph(&mut h, |g| {
        let plots = &mut g.layers[0].plots;
        plots.truncate(1);
        plots.push(plots[0].clone());
        (plots[0].rows, plots[1].rows) = (Some((0, 2)), Some((2, 4)));
    });
    set_cursor(&mut h, graph, 2.5);
    output(&mut h, graph);
    output(&mut h, graph);
    let sheet = report_sheet(&h, graph).unwrap();
    assert_eq!(sheet.columns.len(), 3);
    assert_eq!(sheet.columns[1].numeric().unwrap(), [3.5, 3.5]);
    assert_eq!(sheet.columns[2].numeric().unwrap(), [7.5, 7.5]);
    assert!(sheet.columns[2].comments.ends_with(", rows 3-4"), "{}", sheet.columns[2].comments);
}

#[test]
fn a_report_column_turned_into_text_is_left_alone_and_the_reading_gets_a_new_column() {
    let (mut h, graph) = cursor_at(2.5);
    output(&mut h, graph);
    let text = |s: &str| argos_core::ColumnData::text(vec![s.to_string()]);
    let (location, b) = (report_column(&h, graph, "Cursor Location").id, report_column(&h, graph, "B").id);
    h.state_mut().doc.apply("Test text", move |p| {
        p.column_mut(location).unwrap().data = text("start");
        p.column_mut(b).unwrap().data = text("note");
    });
    set_cursor(&mut h, graph, 3.0);
    output(&mut h, graph);
    let sheet = report_sheet(&h, graph).unwrap();
    let of = |long: &str| sheet.columns.iter().filter(|c| c.long_name == long).collect::<Vec<_>>();
    for (long, old, new) in [("Cursor Location", "start", 3.0), ("B", "note", 6.5)] {
        let columns = of(long);
        assert_eq!(columns.len(), 2, "{long}");
        assert_eq!(columns[0].text().unwrap(), [old]);
        let numbers = columns[1].numeric().unwrap();
        assert!(numbers[0].is_nan() && numbers[1] == new, "{long}: {numbers:?}");
    }
}

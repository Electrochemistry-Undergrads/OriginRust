//! T843: the Column and Mask toolbars, on a worksheet and on a graph. They click the buttons like a
//! user and check the project and the undo steps.

use super::*;
use crate::actions::{DataTool, GraphTool};
use crate::menus::{self, Cmd};
use crate::toolbar::Bar;
use argos_core::Designation;

/// The masked rows of a worksheet column.
fn masked(h: &Harness<'static, ArgosApp>, short: &str) -> Vec<usize> {
    let book = project(h).workbooks().next().unwrap();
    book.sheet().column_by_name(short).unwrap().mask.iter().copied().collect()
}

/// The column of the worksheet by its name, as its id.
fn id_of(h: &Harness<'static, ArgosApp>, short: &str) -> argos_core::ColumnId {
    project(h).workbooks().next().unwrap().sheet().column_by_name(short).unwrap().id
}

fn designation(h: &Harness<'static, ArgosApp>, short: &str) -> Designation {
    project(h).workbooks().next().unwrap().sheet().column_by_name(short).unwrap().designation
}

/// Undoes the last step by its name in Edit > Undo.
fn undo_last(h: &mut Harness<'static, ArgosApp>) {
    let what = h.state().doc.undo_label().expect("a step to undo").to_string();
    menu(h, "Edit", &format!("Undo {what}"));
}

/// A worksheet of the sample (t, up, down) with the columns of the Y data selected by header.
fn sheet_with_columns_selected(tag: &str, headers: &[&str]) -> Harness<'static, ArgosApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    click_text(&mut h, headers[0]);
    for header in &headers[1..] {
        click_text_with(&mut h, header, egui::Modifiers::COMMAND);
    }
    h
}

#[test]
fn the_column_bar_sets_a_designation_and_moves_columns_and_undo_brings_them_back() {
    let mut h = sheet_with_columns_selected("cmb-set", &["B(Y1)"]);
    assert!(!h.get_by_label(&format!("{} toolbar: {}", "Column", "Set as Z")).accesskit_node().is_disabled());
    h.get_by_label(&format!("{} toolbar: {}", "Column", "Set as Z")).click();
    settle(&mut h);
    assert_eq!(designation(&h, "up"), Designation::Z, "Set as Z changes the selected column");
    assert!(h.state().doc.undo_label().is_some(), "the change is one undo step");
    undo_last(&mut h);
    assert_eq!(designation(&h, "up"), Designation::Y);

    let down = id_of(&h, "down");
    click_text(&mut h, "C(Y1)");
    h.get_by_label(&format!("{} toolbar: {}", "Column", "Move to First")).click();
    settle(&mut h);
    assert_eq!(project(&h).workbooks().next().unwrap().sheet().columns[0].id, down, "moved to the first place");
    undo_last(&mut h);
    assert_ne!(project(&h).workbooks().next().unwrap().sheet().columns[0].id, down, "undo puts it back");
}

#[test]
fn swap_columns_needs_exactly_two_selected_columns() {
    let mut h = start(vec![data_file("cmb-swap")]);
    show_window(&mut h, "Book1 - sample.csv");
    assert!(
        h.get_by_label(&format!("{} toolbar: {}", "Column", "Swap Columns")).accesskit_node().is_disabled(),
        "no selection: greyed"
    );
    click_text(&mut h, "B(Y1)");
    assert!(
        h.get_by_label(&format!("{} toolbar: {}", "Column", "Swap Columns")).accesskit_node().is_disabled(),
        "one column: greyed"
    );
    click_text_with(&mut h, "C(Y1)", egui::Modifiers::COMMAND);
    assert!(!h.get_by_label(&format!("{} toolbar: {}", "Column", "Swap Columns")).accesskit_node().is_disabled());
    let first = id_of(&h, "up");
    h.get_by_label(&format!("{} toolbar: {}", "Column", "Swap Columns")).click();
    settle(&mut h);
    let sheet = project(&h).workbooks().next().unwrap().sheet();
    assert_ne!(sheet.columns.iter().position(|c| c.id == first), Some(1), "the two columns changed places");
    undo_last(&mut h);
}

#[test]
fn mask_range_unmask_range_swap_and_colour_work_on_the_selected_cells() {
    let mut h = sheet_with_columns_selected("cmb-mask", &["B(Y1)"]);
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Mask Range")).click();
    settle(&mut h);
    assert_eq!(masked(&h, "up"), vec![0, 1, 2, 3], "every cell of the selected column");
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Unmask Range")).click();
    settle(&mut h);
    assert!(masked(&h, "up").is_empty(), "Unmask Range removes the masks");
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Swap Mask")).click();
    settle(&mut h);
    assert_eq!(masked(&h, "up"), vec![0, 1, 2, 3], "Swap Mask masks the unmasked cells");
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Swap Mask")).click();
    settle(&mut h);
    assert!(masked(&h, "up").is_empty());
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Change Mask Color")).click();
    settle(&mut h);
    assert_eq!(h.state().doc.undo_label(), Some("Change mask color"), "the colour changes in one step");
}

#[test]
fn the_mask_bar_on_a_worksheet_is_greyed_without_cells() {
    let mut h = start(vec![data_file("cmb-grey")]);
    show_window(&mut h, "Book1 - sample.csv");
    assert!(h.get_by_label(&format!("{} toolbar: {}", "Mask", "Mask Range")).accesskit_node().is_disabled());
    assert!(h.get_by_label(&format!("{} toolbar: {}", "Mask", "Swap Mask")).accesskit_node().is_disabled());
    assert!(!h.get_by_label(&format!("{} toolbar: {}", "Mask", "Change Mask Color")).accesskit_node().is_disabled());
}

#[test]
fn mask_range_on_a_graph_starts_the_tool_and_a_drag_masks_points() {
    let mut h = start(vec![data_file("cmb-graph")]);
    edit_graph(&mut h, |g| g.layers[0].plots.iter_mut().for_each(|p| p.kind = PlotKind::Scatter));
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Mask Range")).click();
    settle(&mut h);
    assert_eq!(graph_ui(&h).tool(), GraphTool::Data(DataTool::Mask));
    assert!(!graph_ui(&h).mask_unmasking(), "Mask Range masks");
    let (a, b) = (point_pos_of(&h, 1), point_pos_of(&h, 2));
    let pad = egui::vec2(8.0, 8.0);
    drag(&mut h, a.min(b) - pad, a.max(b) + pad);
    assert_eq!(graph_mask(&h, 0), vec![1, 2]);
    // Unmask Range switches the same tool to unmasking; a drag over the same points unmasks them.
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Unmask Range")).click();
    settle(&mut h);
    assert!(graph_ui(&h).mask_unmasking());
    drag(&mut h, a.min(b) - pad, a.max(b) + pad);
    assert!(graph_mask(&h, 0).is_empty(), "the points are unmasked");
    // A second click on the lit button ends the tool.
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Unmask Range")).click();
    settle(&mut h);
    assert_eq!(graph_ui(&h).tool(), GraphTool::Pointer);
}

#[test]
fn swap_mask_on_a_graph_masks_exactly_the_unmasked_points_and_one_undo_brings_them_back() {
    let mut h = start(vec![data_file("cmb-swapgraph")]);
    edit_graph(&mut h, |g| g.layers[0].plots.iter_mut().for_each(|p| p.kind = PlotKind::Scatter));
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Mask Range")).click();
    settle(&mut h);
    let (a, b) = (point_pos_of(&h, 1), point_pos_of(&h, 2));
    let pad = egui::vec2(8.0, 8.0);
    drag(&mut h, a.min(b) - pad, a.max(b) + pad);
    h.get_by_label(&format!("{} toolbar: {}", "Tools", "Pointer")).click();
    settle(&mut h);
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Swap Mask")).click();
    settle(&mut h);
    assert_eq!(graph_mask(&h, 0), vec![0, 3], "the unmasked points are masked");
    assert_eq!(h.state().doc.undo_label(), Some("Swap mask"));
    undo_last(&mut h);
    assert_eq!(graph_mask(&h, 0), vec![1, 2]);
}

#[test]
fn hide_masked_points_is_pressed_while_hidden_and_a_second_click_shows_them() {
    let mut h = start(vec![data_file("cmb-hide")]);
    edit_graph(&mut h, |g| g.layers[0].plots.iter_mut().for_each(|p| p.kind = PlotKind::Scatter));
    h.get_by_label(&format!("{} toolbar: {}", "Mask", "Hide Masked Points")).click();
    settle(&mut h);
    assert!(h.state().doc.project().hide_masked, "the masked points are hidden");
    assert!(h.query_by_label("Mask toolbar: Show Masked Points").is_some(), "the tooltip says what the click does now");
    h.get_by_label("Mask toolbar: Show Masked Points").click();
    settle(&mut h);
    assert!(!h.state().doc.project().hide_masked, "a second click shows them again");
    assert!(h.query_by_label("Mask toolbar: Hide Masked Points").is_some());
}

#[test]
fn hiding_the_column_and_mask_bars_removes_their_buttons() {
    let mut h = start(vec![data_file("cmb-bars")]);
    assert!(bar_button_shown(&h, "Column", "Set as X"));
    assert!(bar_button_shown(&h, "Mask", "Mask Range"));
    h.state_mut().toolbars.set(Bar::Column, false);
    h.state_mut().toolbars.set(Bar::Mask, false);
    settle(&mut h);
    assert!(!bar_button_shown(&h, "Column", "Set as X"));
    assert!(!bar_button_shown(&h, "Mask", "Mask Range"));
}

/// The screen position of a row of the first plot of the first layer.
fn point_pos_of(h: &Harness<'static, ArgosApp>, row: usize) -> egui::Pos2 {
    let (_, g) = window_ids(h);
    let geometry = argos_plot::layout_geometry(project(h), g).unwrap();
    let place = crate::reader::placement(project(h), g, 0, 0);
    let (x, y) = crate::gadget::plot_xy(project(h), g, 0, 0).unwrap();
    let (px, py) = geometry[0].data_to_page(place.x(x[row]), place.y(y[row]));
    graph_ui(h).page_point(px, py).expect("the graph was drawn")
}

fn graph_mask(h: &Harness<'static, ArgosApp>, plot: usize) -> Vec<usize> {
    let y = graph(h).layers[0].plots[plot].y;
    project(h).column(y).unwrap().mask.iter().copied().collect()
}

#[test]
fn a_tool_that_ended_leaves_no_unmask_choice_for_the_next_mask_tool() {
    let mut h = start(vec![data_file("cmb-reset")]);
    edit_graph(&mut h, |g| g.layers[0].plots.iter_mut().for_each(|p| p.kind = PlotKind::Scatter));
    h.get_by_label("Mask toolbar: Unmask Range").click();
    settle(&mut h);
    assert!(graph_ui(&h).mask_unmasking());
    // The second click on the lit button ends the tool; the next Mask tool must mask again.
    h.get_by_label("Mask toolbar: Unmask Range").click();
    settle(&mut h);
    assert_eq!(graph_ui(&h).tool(), GraphTool::Pointer);
    menu(&mut h, "Data", "Mask Data Points");
    assert!(!graph_ui(&h).mask_unmasking(), "Data > Mask Data Points masks");
    let (a, b) = (point_pos_of(&h, 1), point_pos_of(&h, 2));
    let pad = egui::vec2(8.0, 8.0);
    drag(&mut h, a.min(b) - pad, a.max(b) + pad);
    assert_eq!(graph_mask(&h, 0), vec![1, 2]);
}

#[test]
fn disable_masking_switches_masking_off_and_on_with_its_label() {
    let mut h = start(vec![data_file("cmb-disable")]);
    assert!(!h.state().doc.project().masking_disabled());
    h.get_by_label("Mask toolbar: Disable Masking").click();
    settle(&mut h);
    assert!(h.state().doc.project().masking_disabled(), "masking is disabled");
    h.get_by_label("Mask toolbar: Enable Masking").click();
    settle(&mut h);
    assert!(!h.state().doc.project().masking_disabled(), "a second click enables it again");
}

#[test]
fn swap_mask_on_a_graph_changes_only_the_column_of_the_selected_plot() {
    let mut h = start(vec![data_file("cmb-plot2")]);
    edit_graph(&mut h, |g| g.layers[0].plots.iter_mut().for_each(|p| p.kind = PlotKind::Scatter));
    let (_, g) = window_ids(&h);
    // The second plot (down) is the active data plot: Swap Mask works on its Y column only.
    h.state_mut().graphs.get_mut(&g).unwrap().selected = Some((0, ObjectKind::Plot(1)));
    h.get_by_label("Mask toolbar: Swap Mask").click();
    settle(&mut h);
    assert!(graph_mask(&h, 0).is_empty(), "the first plot's column is not changed");
    assert_eq!(graph_mask(&h, 1), vec![0, 1, 2, 3], "every cell of the selected plot's column swaps");
}

#[test]
fn swap_mask_on_a_graph_without_a_data_plot_says_why() {
    let h = start(vec![data_file("cmb-noplot")]);
    let mut c = h.state().menu_context();
    c.curve = None;
    assert_eq!(menus::resolve(&Cmd::SwapMask, &c).err(), Some(menus::ANALYSIS_ON_BOOK));
}

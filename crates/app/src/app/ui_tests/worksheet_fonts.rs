use super::*;
use sheaf_core::cellformat::{CellFormat, FormatTarget, LabelKind};

fn start_sheet(tag: &str) -> Harness<'static, SheafApp> {
    let mut h = start(vec![data_file(tag)]);
    show_window(&mut h, "Book1 - sample.csv");
    h
}

fn open(h: &mut Harness<'static, SheafApp>) {
    h.key_press(egui::Key::F4);
    settle(h);
    assert!(h.state().worksheet_fonts.is_some());
    assert!(h.state().cell_format.is_none(), "worksheet scope has a separate dialog");
}

fn size(h: &mut Harness<'static, SheafApp>, pt: &str) {
    let at = h.get_by_label("Worksheet font size").rect().center();
    double_click_at(h, at);
    ctrl(h, egui::Key::A);
    h.event(egui::Event::Text(pt.into()));
    h.run();
    h.key_press(egui::Key::Enter);
    settle(h);
}

fn painted_size(h: &Harness<'static, SheafApp>, text: &str) -> Vec<f32> {
    fn walk(shape: &egui::Shape, text: &str, out: &mut Vec<f32>) {
        match shape {
            egui::Shape::Vec(v) => v.iter().for_each(|s| walk(s, text, out)),
            egui::Shape::Text(t) if t.galley.job.text == text => {
                out.extend(t.galley.job.sections.iter().map(|s| s.format.font_id.size));
            }
            _ => {}
        }
    }
    let mut sizes = vec![];
    for shape in &h.output().shapes {
        walk(&shape.shape, text, &mut sizes);
    }
    sizes
}

fn properties_tab(h: &mut Harness<'static, SheafApp>, tab: &str) {
    h.get(By::new().role(egui::accesskit::Role::Window).label("Worksheet Properties")).get_by_label(tab).click();
    settle(h);
}

fn size_count(h: &mut Harness<'static, SheafApp>, field: &str, value: usize) {
    let at = h.get(By::new().role(egui::accesskit::Role::SpinButton).label(field)).rect().center();
    double_click_at(h, at);
    ctrl(h, egui::Key::A);
    h.event(egui::Event::Text(value.to_string()));
    h.run();
    h.key_press(egui::Key::Enter);
    settle(h);
}

#[test]
fn f4_size_header_measurements_resize_the_grid_and_undo() {
    let mut h = start_sheet("worksheet-header-measurements");
    let before = project(&h).clone();
    let heading = sheaf_core::sheet_print::head_name(sheet(&h), 0);
    let center = h.get_by_label(&heading).rect().center();

    open(&mut h);
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Column Header Height", 300);
    size_count(&mut h, "Row Header Width", 200);
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");

    let measurements = sheet(&h).view.header_measurements;
    assert_eq!(measurements.column_height, Some(300));
    assert_eq!(measurements.row_width, Some(200));
    assert_eq!(sheet(&h).view.allocated_rows, None);
    let delta = h.get_by_label(&heading).rect().center() - center;
    assert!((delta.x - 50.0).abs() < 1.0, "{delta:?}");
    assert!((delta.y - 16.0).abs() < 1.0, "{delta:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet size"));

    size_count(&mut h, "Column Header Height", 0);
    size_count(&mut h, "Row Header Width", 0);
    click(&mut h, "Cancel");
    assert_eq!(sheet(&h).view.header_measurements, measurements);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_size_zero_hides_headings_and_explicit_sizes_apply_after_font_scaling() {
    let mut h = start_sheet("worksheet-header-measurements-font");
    let heading = sheaf_core::sheet_print::head_name(sheet(&h), 0);
    open(&mut h);
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Column Header Height", 0);
    size_count(&mut h, "Row Header Width", 160);
    click(&mut h, "Apply");
    assert!(h.query_by_label(&heading).is_none());
    assert!(sheet(&h).view.column_header);

    properties_tab(&mut h, "Format");
    category(&mut h, "Data", "Standard");
    size(&mut h, "18");
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Column Header Height", 200);
    click(&mut h, "Apply");
    let measurements = sheet(&h).view.header_measurements;
    assert_eq!(measurements.column_height, Some(200));
    assert_eq!(measurements.row_width, Some(320));
    assert!(h.query_by_label(&heading).is_some());

    size_count(&mut h, "Row Header Width", 0);
    click(&mut h, "OK");
    assert_eq!(sheet(&h).view.header_measurements.row_width, Some(0));
    assert!(sheet(&h).view.row_header);
    assert!(h.query_by_label("Long Name").is_none());
}

#[test]
fn f4_bulk_measurements_resize_data_and_clear_individual_widths() {
    let mut h = start_sheet("worksheet-cell-measurements");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed column width", |p| {
        p.workbook_mut(book).unwrap().sheet_mut().columns[1].width = Some(12);
    });
    settle(&mut h);
    let before = project(&h).clone();
    let row_spacing =
        |h: &Harness<'static, SheafApp>| grid_text(h, "4.5").rect().center().y - grid_text(h, "2.5").rect().center().y;
    let before_spacing = row_spacing(&h);

    open(&mut h);
    properties_tab(&mut h, "Size");
    size_count(&mut h, "All Rows Height", 200);
    size_count(&mut h, "All Columns Width", 120);
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");

    let set = sheet(&h);
    assert_eq!(set.view.cell_measurements.row_height, Some(200));
    assert_eq!(set.view.cell_measurements.column_width, Some(120));
    assert_eq!(set.columns[1].width, None);
    assert_eq!(set.row_count(), 4);
    assert!((row_spacing(&h) - 2.0 * before_spacing).abs() < 1.0);
    let first = sheaf_core::sheet_print::head_name(set, 0);
    let second = sheaf_core::sheet_print::head_name(set, 1);
    let spacing = h.get_by_label(&second).rect().center().x - h.get_by_label(&first).rect().center().x;
    assert!((spacing - 80.0).abs() < 1.0, "{spacing}");
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet size"));
    click(&mut h, "OK");

    let column = open_column_props(&mut h, "B");
    let width = usize::from(sheaf_core::column::DEFAULT_WIDTH);
    size_count(&mut h, "Column Width", width);
    click(&mut h, "OK");
    assert_eq!(project(&h).column(column).unwrap().width, Some(width as u16));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h).column(column).unwrap().width, None);

    open(&mut h);
    properties_tab(&mut h, "Format");
    category(&mut h, "Data", "Standard");
    size(&mut h, "18");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).view.cell_measurements, Default::default());
    menu(&mut h, "Edit", "Undo");
    assert_eq!(sheet(&h).view.cell_measurements.column_width, Some(120));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_top_gap_moves_the_grid_and_survives_a_standard_font_edit() {
    let mut h = start_sheet("worksheet-top-gap");
    let before = project(&h).clone();
    let heading = sheaf_core::sheet_print::head_name(sheet(&h), 0);
    let heading_center = h.get_by_label(&heading).rect().center();
    let data_center = grid_text(&h, "2.5").rect().center();

    open(&mut h);
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Gap From Top", 20);
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");

    assert_eq!(sheet(&h).view.header_measurements.top_gap_pt, 20);
    let heading_shift = h.get_by_label(&heading).rect().center() - heading_center;
    let data_shift = grid_text(&h, "2.5").rect().center() - data_center;
    assert!((heading_shift - egui::vec2(0.0, 30.0)).length() < 1.0, "{heading_shift:?}");
    assert!((data_shift - heading_shift).length() < 1.0, "{data_shift:?}");
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet size"));

    properties_tab(&mut h, "Format");
    category(&mut h, "Data", "Standard");
    size(&mut h, "18");
    click(&mut h, "Apply");
    assert_eq!(sheet(&h).view.header_measurements.top_gap_pt, 20);
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Gap From Top", 0);
    click(&mut h, "Cancel");
    assert_eq!(sheet(&h).view.header_measurements.top_gap_pt, 20);
    menu(&mut h, "Edit", "Undo");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_auto_add_rows_keeps_the_viewport_floor_and_retains_growth() {
    let mut h = start_sheet("worksheet-auto-add-rows");
    let book = project(&h).workbooks().next().unwrap().id;
    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    click(&mut h, "Auto Add Rows");
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Row Number", 3);
    click(&mut h, "OK");
    assert_eq!(sheet(&h).view.auto_add_rows, Some(false));
    assert_eq!(sheet(&h).view.allocated_rows, Some(3));

    h.state_mut().workspace.toggle_maximise(book);
    settle(&mut h);
    assert_eq!(sheet(&h).view.allocated_rows, Some(3));
    h.state_mut().workspace.toggle_maximise(book);
    settle(&mut h);

    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    click(&mut h, "Auto Add Rows");
    click(&mut h, "OK");
    assert!(sheet(&h).view.automatic_rows());
    let enabled = sheet(&h).view.allocated_rows.unwrap();
    assert!(enabled > 3);
    assert_eq!(sheet(&h).row_count(), 3);
    h.state_mut().doc.mark_saved();
    h.state_mut().workspace.toggle_maximise(book);
    settle(&mut h);
    let grown = sheet(&h).view.allocated_rows.unwrap();
    assert!(grown > enabled);
    assert_eq!(sheet(&h).row_count(), 3);
    assert!(!h.state().doc.dirty);

    h.state_mut().workspace.toggle_maximise(book);
    settle(&mut h);
    assert_eq!(sheet(&h).view.allocated_rows, Some(grown));
    open(&mut h);
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Row Number", 2);
    click(&mut h, "Apply");
    assert_eq!(sheet(&h).row_count(), 2);
    assert!(sheet(&h).view.allocated_rows.unwrap() > 2);
    assert!(h.state().worksheet_fonts.is_some());
    click(&mut h, "OK");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(sheet(&h).row_count(), 3);
    assert_eq!(sheet(&h).view.allocated_rows, Some(grown));
}

#[test]
fn f4_fit_sheet_to_window_saves_the_last_size_and_keeps_the_data() {
    let mut h = start_sheet("worksheet-fit-to-window");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Prepare fixed worksheet", |project| {
        let sheet = project.workbook_mut(book).unwrap().sheet_mut();
        sheet.view.allocated_rows = Some(80);
        for (column, width) in sheet.columns.iter_mut().zip([16, 6]) {
            column.width = Some(width);
        }
    });
    settle(&mut h);
    let before = project(&h).clone();
    let original = before.workbook(book).unwrap().sheet();

    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    click(&mut h, "Fit Sheet to Window");
    assert_eq!(project(&h), &before);
    click(&mut h, "OK");
    let fitted = sheet(&h).view.fitted_cells;
    assert!(sheet(&h).view.fit_sheet_to_window);
    assert!(fitted.row_height().unwrap() < 16.0);
    assert!(sheet(&h).columns.iter().all(|column| column.width.is_none()));
    assert_eq!(sheet(&h).view.allocated_rows, Some(80));
    assert_eq!(sheet(&h).row_count(), original.row_count());

    h.state_mut().doc.mark_saved();
    h.state_mut().workspace.toggle_maximise(book);
    settle(&mut h);
    let larger = sheet(&h).view.fitted_cells;
    assert!(larger.row_height().unwrap() > fitted.row_height().unwrap());
    assert!(larger.column_width().unwrap() > fitted.column_width().unwrap());
    assert_eq!(sheet(&h).row_count(), original.row_count());
    assert!(!h.state().doc.dirty);

    h.state_mut().workspace.toggle_maximise(book);
    settle(&mut h);
    assert_eq!(sheet(&h).view.fitted_cells, fitted);
    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    click(&mut h, "Fit Sheet to Window");
    click(&mut h, "OK");
    assert!(!sheet(&h).view.fit_sheet_to_window);
    h.state_mut().workspace.toggle_maximise(book);
    settle(&mut h);
    assert_eq!(sheet(&h).view.fitted_cells, fitted);
    assert_eq!(sheet(&h).view.allocated_rows, Some(80));
    for (column, original) in sheet(&h).columns.iter().zip(&original.columns) {
        assert_eq!(column.data, original.data);
    }
}

#[test]
fn f4_ignore_hidden_rows_changes_data_use_without_revealing_rows() {
    let mut h = start_sheet("worksheet-ignore-hidden-rows");
    let book = project(&h).workbooks().next().unwrap().id;
    let column = sheet(&h).columns[0].id;
    h.state_mut().doc.apply("Filter rows", |project| project.set_row_filter(book, 0, "i > 1").unwrap());
    settle(&mut h);
    let original = project(&h).clone();
    let all = sheet(&h).columns[0].numeric().unwrap().to_vec();
    let shown: Vec<_> = (1..all.len()).collect();
    let label = "Ignore Hidden Rows on Plotting and Analysis";
    assert_eq!(project(&h).shown_values(column), all[1..]);

    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    click(&mut h, label);
    assert_eq!(project(&h), &original);
    click(&mut h, "Apply");
    assert!(!sheet(&h).view.ignore_hidden_rows);
    assert_eq!(sheet(&h).shown_rows(all.len()).unwrap(), shown);
    assert_eq!(project(&h).shown_values(column), all);
    assert_eq!(sheet(&h).values_of(&sheet(&h).columns[0]).unwrap().as_ref(), all);

    click(&mut h, label);
    click(&mut h, "Cancel");
    assert!(!sheet(&h).view.ignore_hidden_rows);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &original);
}

#[test]
fn f4_resize_cells_fits_content_and_limits_the_selection() {
    use sheaf_core::sheet_print::{RowHeights, SheetTable};

    let mut h = start_sheet("worksheet-resize-cells");
    let book = project(&h).workbooks().next().unwrap().id;
    let text = "A long data value that needs a wider column";
    h.state_mut().doc.apply("Prepare worksheet contents", |project| {
        let sheet = project.workbook_mut(book).unwrap().sheet_mut();
        sheet.columns[0].data = sheaf_core::column::ColumnData::text(vec![text.into(), "a".into()]);
        sheet.columns[0].width = Some(10);
        sheet.columns[1].width = Some(20);
        let column = sheet.columns[0].id;
        sheet.apply_cell_format(
            FormatTarget::cells(vec![column], 0, Some(0)),
            CellFormat { size_pt: Some(24.0), ..Default::default() },
        );
    });
    settle(&mut h);
    let before = project(&h).clone();
    let before_print = SheetTable::new(sheet(&h), Default::default()).column_widths();
    grid_text(&h, "a").click();
    settle(&mut h);
    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    click(&mut h, "Resize Cells");
    click(&mut h, "Resize Selection only");
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Min Height").click();
    settle(&mut h);
    size_count(&mut h, "Min Height", 3);
    let minimum = h.get_by_role_and_label(egui::accesskit::Role::SpinButton, "Min Height");
    assert_eq!(minimum.accesskit_node().numeric_value(), Some(3.0));
    click(&mut h, "Resize Cells to Fit Content");
    assert!(h.state().worksheet_fonts.is_some());
    click(&mut h, "Cancel");
    let selected = sheet(&h);
    assert!(selected.columns[0].width.unwrap() < 10);
    assert_eq!(selected.columns[1].width, Some(20));
    let rows = RowHeights::constant(16.0).with_sizes(&selected.row_sizes, 1.0);
    assert_eq!(rows.height(0), 16.0);
    assert_eq!(rows.height(1), 48.0, "{:?}", selected.row_sizes);
    assert_eq!(rows.height(2), 16.0);
    let printed = SheetTable::new(selected, Default::default()).column_widths();
    assert!(printed[0] < before_print[0]);
    assert_eq!(printed[1], before_print[1]);
    assert_eq!(h.state().doc.undo_label(), Some("Resize Cells to Fit Content"));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);

    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    if h.query_by_label("Resize Cells to Fit Content").is_none() {
        click(&mut h, "Resize Cells");
    }
    click(&mut h, "Resize Cells to Fit Content");
    let resized = sheet(&h);
    assert!(resized.columns[0].width.unwrap() > 10);
    assert_eq!(resized.columns[0].shown_text(0), text);
    let rows = RowHeights::constant(16.0).with_sizes(&resized.row_sizes, 1.0);
    assert!(rows.height(0) > rows.height(1));
    let wide = project(&h).clone();

    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Max Width").click();
    settle(&mut h);
    size_count(&mut h, "Max Width", 8);
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Max Height").click();
    settle(&mut h);
    size_count(&mut h, "Max Height", 1);
    click(&mut h, "Resize Cells to Fit Content");
    click(&mut h, "OK");
    let capped = sheet(&h);
    assert_eq!(capped.columns[0].width, Some(8));
    assert_eq!(RowHeights::constant(16.0).with_sizes(&capped.row_sizes, 1.0).height(0), 16.0);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &wide);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_size_grows_sparse_rows_and_appends_empty_columns() {
    let mut h = start_sheet("worksheet-size-grow");
    let before = project(&h).clone();
    let used_rows = sheet(&h).row_count();
    let old_columns = sheet(&h).columns.clone();
    open(&mut h);
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Row Number", 1_000_000);
    size_count(&mut h, "Column Number", old_columns.len() + 2);
    assert_eq!(project(&h), &before);
    click(&mut h, "OK");

    let sheet = sheet(&h);
    assert_eq!(sheet.view.allocated_rows, Some(1_000_000));
    assert_eq!(crate::grid::shown_rows(sheet), 1_000_000);
    assert_eq!(sheet.row_count(), used_rows);
    assert_eq!(sheet.columns.len(), old_columns.len() + 2);
    assert_eq!(&sheet.columns[..old_columns.len()], old_columns);
    assert!(sheet.columns[old_columns.len()..].iter().all(|c| c.is_empty()));
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet size"));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_size_shrinks_trailing_cells_and_regrowth_is_blank() {
    let mut h = start_sheet("worksheet-size-shrink");
    let before = project(&h).clone();
    let deleted = sheet(&h).columns[1].id;
    let first = sheet(&h).columns[0].numeric().unwrap()[0];
    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    click(&mut h, "Auto Add Rows");
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Row Number", 1);
    size_count(&mut h, "Column Number", 1);
    click(&mut h, "Apply");

    let trimmed = sheet(&h);
    assert_eq!(crate::grid::shown_rows(trimmed), 1);
    assert_eq!(trimmed.columns.len(), 1);
    assert_eq!(trimmed.columns[0].numeric().unwrap(), &[first]);
    assert!(project(&h).column(deleted).is_none());
    size_count(&mut h, "Row Number", 4);
    size_count(&mut h, "Column Number", 2);
    click(&mut h, "OK");

    let grown = sheet(&h);
    assert_eq!(crate::grid::shown_rows(grown), 4);
    assert_eq!(grown.row_count(), 1);
    assert_eq!(grown.columns.len(), 2);
    assert_ne!(grown.columns[1].id, deleted);
    assert!(grown.columns[1].is_empty());
    menu(&mut h, "Edit", "Undo");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_column_reduction_keeps_the_row_count() {
    use sheaf_core::ColumnData;

    let mut h = start_sheet("worksheet-size-column-reduction");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed a longer column", |p| {
        let sheet = p.workbook_mut(book).unwrap().sheet_mut();
        sheet.columns[1].data = ColumnData::numeric(vec![1.0; 20]);
    });
    settle(&mut h);
    let rows = crate::grid::shown_rows(sheet(&h));
    open(&mut h);
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Column Number", 1);
    click(&mut h, "OK");
    let sheet = sheet(&h);
    assert_eq!(sheet.columns.len(), 1);
    assert!(sheet.row_count() < 20);
    assert_eq!(crate::grid::shown_rows(sheet), rows);
}

#[test]
fn f4_size_respects_locked_rows_and_supports_zero_counts() {
    use sheaf_core::column::RecalcMode;

    let mut h = start_sheet("worksheet-size-empty");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Lock a formula", |p| {
        let column = &mut p.workbook_mut(book).unwrap().sheet_mut().columns[0];
        column.formula = Some("i".into());
        column.recalc = RecalcMode::Manual;
    });
    settle(&mut h);
    let before = project(&h).clone();
    open(&mut h);
    properties_tab(&mut h, "Miscellaneous");
    click(&mut h, "Auto Add Rows");
    properties_tab(&mut h, "Size");
    size_count(&mut h, "Row Number", 0);
    click(&mut h, "OK");
    assert!(h.state().worksheet_fonts.is_some());
    assert_eq!(project(&h), &before);
    size_count(&mut h, "Column Number", 0);
    click(&mut h, "OK");
    let empty = sheet(&h);
    assert_eq!(empty.columns.len(), 0);
    assert_eq!(empty.row_count(), 0);
    assert_eq!(crate::grid::shown_rows(empty), 2);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_view_switches_share_the_corner_settings_and_apply_with_format() {
    let mut h = start_sheet("worksheet-properties-view");
    let before = project(&h).clone();
    let heading = sheaf_core::sheet_print::head_name(sheet(&h), 0);

    open(&mut h);
    size(&mut h, "14");
    properties_tab(&mut h, "View");
    for control in ["Row Labels for Column Label Rows", "Column Header", "Column Grid", "Page Break Preview Lines"] {
        click(&mut h, control);
    }
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");

    let sheet = sheet(&h);
    assert!(!sheet.view.row_labels && !sheet.view.column_header && !sheet.view.column_grid);
    assert!(sheet.view.row_header && sheet.view.row_grid && sheet.view.page_breaks);
    assert_eq!(sheet.font_defaults.data.as_ref().unwrap().size_pt, Some(14.0));
    assert!(h.query_by_label("Long Name").is_none());
    assert!(h.query_by_label(&heading).is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet formatting"));
    let revision = h.state().doc.revision();
    click(&mut h, "OK");
    assert_eq!(h.state().doc.revision(), revision);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_view_cancel_preserves_independent_heading_and_grid_choices() {
    let mut h = start_sheet("worksheet-properties-view-cancel");
    let before = project(&h).clone();
    open(&mut h);
    properties_tab(&mut h, "View");
    click(&mut h, "Row Header");
    click(&mut h, "Row Grid");
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &before);

    open(&mut h);
    properties_tab(&mut h, "View");
    click(&mut h, "Row Header");
    click(&mut h, "Row Grid");
    click(&mut h, "OK");
    let view = sheet(&h).view;
    assert!(view.row_labels && view.column_header && view.column_grid);
    assert!(!view.row_header && !view.row_grid && !view.page_breaks);
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet view"));
}

#[test]
fn f4_applies_to_data_without_a_selection_and_rebuilds_the_grid_cache() {
    let mut h = start_sheet("worksheet-fonts-f4");
    let id = project(&h).workbooks().next().unwrap().id;
    h.state_mut().books.get_mut(&id).unwrap().sel = Sel::None;
    h.state_mut().books.get_mut(&id).unwrap().selected.clear();
    settle(&mut h);
    let before = project(&h).clone();
    open(&mut h);
    size(&mut h, "18");
    click(&mut h, "Apply");
    assert!(h.state().worksheet_fonts.is_some());
    assert!(sheet(&h).cell_formats.is_empty(), "one sparse default, no per-cell records");
    assert_eq!(sheet(&h).columns, before.workbook(id).unwrap().sheet().columns);
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet font"));
    assert_eq!(painted_size(&h, "4.5"), [24.0], "pt to screen px, including initially empty format cache");
    let b = sheet(&h).column_by_name("B").unwrap().id;
    assert!(sheet(&h).format_index().resolve_label(sheet(&h), b, &LabelKind::LongName).is_default());
    let rev = h.state().doc.revision();
    click(&mut h, "OK");
    assert!(h.state().worksheet_fonts.is_none());
    assert_eq!(h.state().doc.revision(), rev, "unchanged OK has no undo");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(painted_size(&h, "4.5"), [12.0]);
    menu(&mut h, "Edit", "Redo");
    assert_eq!(painted_size(&h, "4.5"), [24.0]);
    h.state_mut().doc.apply("Add future column", |p| {
        p.add_column(id, 0, sheaf_core::Designation::Y, sheaf_core::ColumnData::numeric(vec![101.0])).unwrap();
    });
    settle(&mut h);
    let c = sheet(&h).columns.last().unwrap().id;
    assert_eq!(sheet(&h).cell_format_at(c, 999_999).size_pt, Some(18.0));
    assert_eq!(painted_size(&h, "101"), [24.0]);
}

#[test]
fn manual_cell_size_wins_and_apply_cancel_are_separate_undo_steps() {
    let mut h = start_sheet("worksheet-fonts-manual");
    let id = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).column_by_name("B").unwrap().id;
    h.state_mut().doc.apply("Manual font", |p| {
        p.workbook_mut(id).unwrap().sheet_mut().apply_cell_format(
            FormatTarget::cells(vec![b], 1, Some(1)),
            CellFormat { size_pt: Some(12.0), bold: Some(true), ..Default::default() },
        );
    });
    settle(&mut h);
    let original = project(&h).clone();
    menu_path(&mut h, &["Format", "Worksheet..."]);
    assert!(h.state().worksheet_fonts.is_some());
    size(&mut h, "20");
    click(&mut h, "Apply");
    let applied = project(&h).clone();
    let manual = sheet(&h).cell_format_at(b, 1);
    assert_eq!(manual.size_pt, Some(12.0));
    assert!(manual.bold);
    assert_eq!(sheet(&h).cell_format_at(b, 2).size_pt, Some(20.0));
    assert!(painted_size(&h, "4.5").iter().all(|s| *s == 16.0));
    assert_eq!(painted_size(&h, "6.5"), [20.0 * 4.0 / 3.0]);
    size(&mut h, "24");
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &applied);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &original);
    menu(&mut h, "Edit", "Redo");
    assert_eq!(project(&h), &applied);
}

#[test]
fn cancel_escape_unchanged_ok_and_stale_targets_do_not_change_the_document() {
    let mut h = start_sheet("worksheet-fonts-stale");
    let original = project(&h).clone();
    let rev = h.state().doc.revision();
    open(&mut h);
    size(&mut h, "18");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().worksheet_fonts.is_none());
    assert_eq!(project(&h), &original);
    open(&mut h);
    click(&mut h, "OK");
    assert_eq!(h.state().doc.revision(), rev);
    open(&mut h);
    size(&mut h, "18");
    h.state_mut().doc.apply("Other change", |p| p.root.name = "Changed elsewhere".into());
    let changed = project(&h).clone();
    settle(&mut h);
    assert!(h.state().worksheet_fonts.is_none(), "a stale draft closes before it can write");
    assert_eq!(project(&h), &changed);
    open(&mut h);
    size(&mut h, "18");
    h.state_mut().doc.replace(changed.clone());
    settle(&mut h);
    assert!(h.state().worksheet_fonts.is_none(), "replacement of an identical project still invalidates the draft");
    assert_eq!(project(&h), &changed);
}

#[test]
fn worksheet_fonts_survive_native_project_and_opj_companion_reopen() {
    let mut h = start_sheet("worksheet-fonts-save");
    let file = data_file("worksheet-fonts-output");
    let names: Vec<_> = sheaf_plot::SystemFonts::shared()
        .database()
        .faces()
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .collect();
    let chosen = names
        .iter()
        .find(|n| n.as_str() == "Times New Roman")
        .unwrap_or_else(|| names.first().expect("installed fixture font"))
        .clone();
    open(&mut h);
    size(&mut h, "18");
    h.get_by_value("Automatic").click();
    settle(&mut h);
    click(&mut h, "Worksheet font search");
    h.event(egui::Event::Text(chosen.clone()));
    settle(&mut h);
    click(&mut h, &chosen);
    assert!(h.query_by_label("Worksheet font search").is_none(), "choosing a family closes the popup");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).font_defaults.data.as_ref().unwrap().family, chosen);
    let svg = sheaf_plot::sheet_image_svg(sheet(&h)).unwrap();
    assert!(svg.contains(&chosen), "worksheet image uses the resolved default face");
    let opj = sheaf_io::opj::write(project(&h)).unwrap();
    assert!(
        opj.warnings.iter().any(|w| w.contains("cell formatting")),
        "default fonts alone are reported as unsupported OPJ formatting"
    );
    for extension in ["sheaf", "opj"] {
        let path = file.with_extension(extension);
        h.state_mut().save_to(path.clone());
        if extension == "opj" {
            assert!(sheaf_io::save::companion_path(&path).exists(), "defaults alone require a companion");
        }
        let back = start(vec![path]);
        let s = sheet(&back);
        assert_eq!(s.font_defaults, sheet(&h).font_defaults);
        assert!(s.cell_formats.is_empty());
        assert_eq!(s.cell_format_at(s.columns[0].id, 999_999).size_pt, Some(18.0));
        assert_eq!(column(&back, "B"), [2.5, 4.5, 6.5, 8.5]);
    }
}

fn category(h: &mut Harness<'static, SheafApp>, current: &str, next: &str) {
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(current)).click();
    settle(h);
    h.get_by_role_and_label(egui::accesskit::Role::Button, next).click();
    settle(h);
}

#[test]
fn worksheet_header_fonts_reach_titles_and_row_numbers_with_one_undo() {
    let mut h = start_sheet("worksheet-header-fonts");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed label", |p| {
        p.workbook_mut(book).unwrap().sheet_mut().columns[0].long_name = "Alpha".into();
    });
    settle(&mut h);
    let before = project(&h).clone();
    let heading = sheaf_core::sheet_print::head_name(sheet(&h), 0);
    let before_heading = painted_size(&h, &heading);
    let before_caption = painted_size(&h, "Long Name");
    let before_row = painted_size(&h, "2");
    let before_data = painted_size(&h, "4.5");

    open(&mut h);
    category(&mut h, "Data", "Column Header");
    size(&mut h, "18");
    category(&mut h, "Column Header", "Row Header");
    size(&mut h, "12");
    assert_eq!(project(&h), &before);
    click(&mut h, "OK");

    assert_eq!(painted_size(&h, &heading), [24.0]);
    // Project Explorer also paints a column called Long Name.
    assert!(painted_size(&h, "Long Name").contains(&16.0));
    assert!(painted_size(&h, "2").contains(&16.0));
    assert_eq!(painted_size(&h, "4.5"), before_data);
    assert!(sheet(&h).format_index().is_empty());
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet font"));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(painted_size(&h, &heading), before_heading);
    assert_eq!(painted_size(&h, "Long Name"), before_caption);
    assert_eq!(painted_size(&h, "2"), before_row);
}

#[test]
fn f4_heading_colors_keep_separate_drafts_and_paint_the_corner_and_captions() {
    use sheaf_core::color::Color;

    let mut h = start_sheet("worksheet-heading-colors");
    let id = project(&h).workbooks().next().unwrap().id;
    let blue = Color::rgb(22, 33, 44);
    h.state_mut().doc.apply("Seed row header color", |p| {
        let worksheet = p.workbook_mut(id).unwrap().sheet_mut();
        worksheet.columns[0].long_name = "Alpha".into();
        worksheet.label_colors.row_header.fill = Some(blue);
    });
    let before = project(&h).clone();
    open(&mut h);
    category(&mut h, "Data", "Column Header");
    click(&mut h, "Use fill");
    category(&mut h, "Column Header", "Row Header");
    click(&mut h, "Use color");
    assert_eq!(project(&h), &before);
    click(&mut h, "OK");

    let s = sheet(&h);
    assert_eq!(s.column_header_style().fill, Some(Color::rgb(255, 255, 153)));
    assert_eq!(s.row_header_style().fill, Some(blue));
    assert_eq!(s.row_header_style().text_color, Some(Color::BLACK));
    let fills = |color| {
        h.output()
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Rect(rect) if rect.fill == color => Some(rect.rect),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let columns = fills(egui::Color32::from_rgb(255, 255, 153));
    let rows = fills(egui::Color32::from_rgb(22, 33, 44));
    assert!(columns.len() > s.columns.len(), "the corner has the column header color");
    let top = columns.iter().map(|r| r.bottom()).fold(f32::NEG_INFINITY, f32::max);
    assert!(rows.into_iter().any(|r| (r.top() - top).abs() < 1.0), "the first caption uses the row header color");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn standard_font_scales_the_grid_and_data_can_reset_to_it() {
    let mut h = start_sheet("worksheet-standard-font");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed label", |p| {
        p.workbook_mut(book).unwrap().sheet_mut().columns[0].long_name = "Alpha".into();
    });
    settle(&mut h);
    let before = project(&h).clone();
    let heading = sheaf_core::sheet_print::head_name(sheet(&h), 0);

    let heading_center = |h: &Harness<'static, SheafApp>| h.get_by_label(&heading).rect().center().x;
    let before_x = heading_center(&h);
    open(&mut h);
    size(&mut h, "12");
    category(&mut h, "Data", "Standard");
    size(&mut h, "18");
    click(&mut h, "OK");
    assert_eq!(painted_size(&h, &heading), [24.0]);
    assert_eq!(painted_size(&h, "Alpha"), [24.0]);
    assert_eq!(painted_size(&h, "4.5"), [16.0]);
    assert!(heading_center(&h) > before_x + 80.0);

    open(&mut h);
    size(&mut h, "0");
    click(&mut h, "OK");
    assert!(sheet(&h).font_defaults.data.is_none());
    assert_eq!(painted_size(&h, "4.5"), [24.0]);

    menu(&mut h, "Edit", "Undo");
    assert_eq!(painted_size(&h, "4.5"), [16.0]);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert!((heading_center(&h) - before_x).abs() < 0.5);
}

#[test]
fn f4_data_colors_keep_drafts_across_categories_and_restore_with_undo() {
    use sheaf_core::cellformat::DataColors;
    use sheaf_core::color::Color;

    let mut h = start_sheet("worksheet-data-colors");
    let before = project(&h).clone();
    open(&mut h);
    click(&mut h, "Use color");
    click(&mut h, "Use fill");
    category(&mut h, "Data", "Standard");
    assert!(h.query_by_label("Use fill").is_some());
    assert_eq!(project(&h), &before);
    click(&mut h, "OK");

    let s = sheet(&h);
    let yellow = Color::rgb(255, 255, 153);
    assert_eq!(s.data_colors, DataColors { text_color: Some(Color::BLACK), fill: Some(yellow) });
    assert!(s.cell_formats.is_empty());
    assert_eq!(s.cell_format_at(s.columns[0].id, 999_999).fill, Some(yellow));
    assert_eq!(h.state().doc.undo_label(), Some("Worksheet colors"));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_data_missing_display_controls_numeric_markers_and_can_be_undone() {
    use sheaf_core::ColumnData;

    let mut h = start_sheet("worksheet-missing-display");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed cells", |p| {
        let sheet = p.workbook_mut(book).unwrap().sheet_mut();
        sheet.columns[0].data = ColumnData::numeric(vec![42.0, f64::NAN, 0.0]);
        sheet.columns[1].data = ColumnData::text(vec!["--".into()]);
    });
    settle(&mut h);
    assert_eq!(painted_size(&h, "--").len(), 1);

    open(&mut h);
    category(&mut h, "Data", "Standard");
    assert!(h.query_by_label("Show Missing as Blank").is_none());
    category(&mut h, "Standard", "Data");
    click(&mut h, "Show Missing as Blank");
    click(&mut h, "Show Missing as Blank");
    assert_eq!(sheet(&h).view.show_missing_as_blank, None);
    click(&mut h, "Apply");
    assert_eq!(sheet(&h).view.show_missing_as_blank, Some(false));
    assert_eq!(painted_size(&h, "--").len(), 2);

    click(&mut h, "Show Missing as Blank");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).view.show_missing_as_blank, Some(true));
    assert_eq!(painted_size(&h, "--").len(), 1);
    assert!(sheet(&h).columns[0].numeric().unwrap()[1].is_nan());
    menu(&mut h, "Edit", "Undo");
    assert_eq!(painted_size(&h, "--").len(), 2);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(sheet(&h).view.show_missing_as_blank, None);
    assert_eq!(painted_size(&h, "--").len(), 1);
}

#[test]
fn f4_standard_colors_keep_their_draft_and_clear_independently() {
    use sheaf_core::cellformat::CategoryColors;
    use sheaf_core::color::Color;

    let mut h = start_sheet("worksheet-standard-colors");
    let before = project(&h).clone();
    open(&mut h);
    category(&mut h, "Data", "Standard");
    click(&mut h, "Use fill");
    click(&mut h, "Use color");
    category(&mut h, "Standard", "Data");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");
    let yellow = Color::rgb(255, 255, 153);
    let s = sheet(&h);
    assert_eq!(s.standard_colors, CategoryColors { text_color: Some(Color::BLACK), fill: Some(yellow) });
    assert!(s.data_colors.is_empty());
    assert_eq!(s.cell_format_at(s.columns[0].id, 0).fill, Some(yellow));
    assert_eq!(s.label_color_defaults(&LabelKind::LongName).fill, None);
    assert!(h.output().shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == egui::Color32::from_rgb(255, 255, 153))
    }));

    category(&mut h, "Data", "Standard");
    click(&mut h, "Use fill");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).standard_colors, CategoryColors { text_color: Some(Color::BLACK), fill: None });
    menu(&mut h, "Edit", "Undo");
    assert_eq!(sheet(&h).standard_colors.fill, Some(yellow));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_column_label_colors_keep_a_separate_draft_and_repaint_the_grid() {
    use sheaf_core::color::Color;

    let mut h = start_sheet("worksheet-column-label-colors");
    let before = project(&h).clone();
    open(&mut h);
    click(&mut h, "Use color");
    category(&mut h, "Data", "Column Labels");
    click(&mut h, "Use fill");
    category(&mut h, "Column Labels", "Standard");
    assert!(h.query_by_label("Use fill").is_some());
    assert_eq!(project(&h), &before);
    click(&mut h, "OK");

    let s = sheet(&h);
    let yellow = Color::rgb(255, 255, 153);
    assert_eq!(s.data_colors.text_color, Some(Color::BLACK));
    assert_eq!(s.data_colors.fill, None);
    assert_eq!(s.column_label_colors.fill, Some(yellow));
    assert_eq!(s.column_label_colors.text_color, None);
    assert!(h.output().shapes.iter().any(|shape| {
        matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == egui::Color32::from_rgb(255, 255, 153))
    }));
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_individual_label_colors_keep_independent_drafts_and_clear_to_inherited_colors() {
    use sheaf_core::cellformat::CategoryColors;
    use sheaf_core::color::Color;

    let mut h = start_sheet("worksheet-individual-label-colors");
    let id = project(&h).workbooks().next().unwrap().id;
    let bulk = CategoryColors { text_color: Some(Color::RED), fill: Some(Color::BLUE) };
    h.state_mut().doc.apply("Seed column label colors", |p| {
        p.workbook_mut(id).unwrap().sheet_mut().column_label_colors = bulk;
    });
    let before = project(&h).clone();
    open(&mut h);
    category(&mut h, "Data", "Long Name");
    click(&mut h, "Use fill");
    category(&mut h, "Long Name", "Units");
    click(&mut h, "Use color");
    category(&mut h, "Units", "F(x)=");
    click(&mut h, "Use fill");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");

    let s = sheet(&h);
    let yellow = Color::rgb(255, 255, 153);
    assert_eq!(s.column_label_colors, bulk);
    assert_eq!(s.label_color_defaults(&LabelKind::LongName), CategoryColors { fill: Some(yellow), ..bulk });
    assert_eq!(s.label_color_defaults(&LabelKind::Units), CategoryColors { text_color: Some(Color::BLACK), ..bulk });
    assert_eq!(s.label_color_defaults(&LabelKind::Formula), CategoryColors { fill: Some(yellow), ..bulk });
    assert_eq!(s.label_color_defaults(&LabelKind::Comments), bulk);
    click(&mut h, "Use fill");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).label_color_defaults(&LabelKind::Formula), bulk);
    menu(&mut h, "Edit", "Undo");
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn f4_formula_font_overrides_label_defaults_and_undo_restores_the_sheet() {
    let mut h = start_sheet("worksheet-formula-label-font");
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed formula", |p| {
        let sheet = p.workbook_mut(book).unwrap().sheet_mut();
        sheet.columns[0].long_name = "Alpha".into();
        sheet.columns[1].formula = Some("i+1".into());
        sheet.view.formula = true;
    });
    settle(&mut h);
    let before = project(&h).clone();
    assert_eq!(painted_size(&h, "i+1"), [12.0]);

    open(&mut h);
    category(&mut h, "Data", "Column Labels");
    size(&mut h, "12");
    category(&mut h, "Column Labels", "F(x)=");
    size(&mut h, "18");
    click(&mut h, "OK");
    assert_eq!(painted_size(&h, "Alpha"), [16.0]);
    assert_eq!(painted_size(&h, "i+1"), [24.0]);
    assert_eq!(painted_size(&h, "4.5"), [12.0]);
    assert_eq!(sheet(&h).columns, before.workbook(book).unwrap().sheet().columns);
    assert!(sheet(&h).cell_formats.is_empty());

    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    assert_eq!(painted_size(&h, "i+1"), [12.0]);
}

fn label_family_fixture() -> String {
    let names: Vec<_> = sheaf_plot::SystemFonts::shared()
        .database()
        .faces()
        .filter_map(|face| face.families.first().map(|(name, _)| name.clone()))
        .collect();
    names
        .iter()
        .find(|name| ["Times New Roman", "DejaVu Serif", "Liberation Serif"].contains(&name.as_str()))
        .or_else(|| names.first())
        .expect("installed font fixture")
        .clone()
}

fn family(h: &mut Harness<'static, SheafApp>, current: &str, next: &str) {
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value(current)).click();
    settle(h);
    if next != "Automatic" {
        click(h, "Worksheet font search");
        ctrl(h, egui::Key::A);
        h.event(egui::Event::Text(next.into()));
        settle(h);
    }
    h.get_by_role_and_label(egui::accesskit::Role::Button, next).click();
    settle(h);
}

#[test]
fn label_family_drafts_keep_sizes_sparse_and_apply_undo_cancel_and_automatic() {
    let mut h = start_sheet("worksheet-label-family-drafts");
    let chosen = label_family_fixture();
    let id = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed label", |p| {
        p.workbook_mut(id).unwrap().sheet_mut().columns[0].long_name = "Alpha".into();
    });
    settle(&mut h);
    let before = project(&h).clone();
    open(&mut h);
    category(&mut h, "Data", "Long Name");
    family(&mut h, "Automatic", &chosen);
    category(&mut h, "Long Name", "Units");
    family(&mut h, "Automatic", &chosen);
    category(&mut h, "Units", "Comments");
    family(&mut h, "Automatic", &chosen);
    click(&mut h, "Apply");
    let s = sheet(&h);
    for kind in [LabelKind::LongName, LabelKind::Units, LabelKind::Comments] {
        assert_eq!(s.font_defaults.label_family(&kind), Some(chosen.as_str()));
        assert!(s.font_defaults.label_size(&kind).is_none(), "family edits must not create point-size overrides");
    }
    assert!(s.cell_formats.is_empty());
    assert!(s.font_defaults.data.is_none());
    assert_eq!(painted_size(&h, "4.5"), [12.0]);
    let svg = sheaf_plot::sheet_image_svg(s).unwrap();
    assert!(svg.contains(&chosen) && svg.contains("Alpha"));
    let applied = project(&h).clone();
    let rev = h.state().doc.revision();
    click(&mut h, "OK");
    assert_eq!(h.state().doc.revision(), rev);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    menu(&mut h, "Edit", "Redo");
    assert_eq!(project(&h), &applied);
    open(&mut h);
    category(&mut h, "Data", "Long Name");
    family(&mut h, &chosen, "Automatic");
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &applied);
    open(&mut h);
    category(&mut h, "Data", "Long Name");
    family(&mut h, &chosen, "Automatic");
    click(&mut h, "OK");
    assert!(sheet(&h).font_defaults.long_name_family.is_none());
    assert_eq!(sheet(&h).font_defaults.units_family.as_deref(), Some(chosen.as_str()));
    assert!(sheet(&h).font_defaults.long_name_size_pt.is_none());
}

#[test]
fn label_family_only_defaults_save_reopen_and_reach_new_columns_without_data_fonts() {
    let mut h = start_sheet("worksheet-label-family-save");
    let chosen = label_family_fixture();
    let id = project(&h).workbooks().next().unwrap().id;
    open(&mut h);
    category(&mut h, "Data", "Long Name");
    family(&mut h, "Automatic", &chosen);
    size(&mut h, "18");
    category(&mut h, "Long Name", "Units");
    family(&mut h, "Automatic", &chosen);
    click(&mut h, "OK");
    h.state_mut().doc.apply("Future label", |p| {
        let col =
            p.add_column(id, 0, sheaf_core::Designation::Y, sheaf_core::ColumnData::numeric(vec![101.0])).unwrap();
        let c = p.workbook_mut(id).unwrap().sheet_mut().column_mut(col).unwrap();
        c.long_name = "Gamma".into();
        c.width = Some(20);
    });
    settle(&mut h);
    assert_eq!(painted_size(&h, "Gamma"), [24.0]);
    assert_eq!(painted_size(&h, "101"), [12.0]);
    let c = sheet(&h).columns.last().unwrap().id;
    assert_eq!(sheet(&h).format_index().resolve_label(sheet(&h), c, &LabelKind::LongName).font, Some(chosen.as_str()));
    assert!(sheaf_io::opj::write(project(&h)).unwrap().warnings.iter().any(|w| w.contains("cell formatting")));
    for extension in ["sheaf", "opj"] {
        let path = data_file("worksheet-label-family-output").with_extension(extension);
        h.state_mut().save_to(path.clone());
        if extension == "opj" {
            assert!(sheaf_io::save::companion_path(&path).exists());
        }
        let back = start(vec![path]);
        assert_eq!(sheet(&back).font_defaults, sheet(&h).font_defaults);
        assert!(sheet(&back).cell_formats.is_empty());
        assert!(sheet(&back).font_defaults.data.is_none());
        assert!(sheet(&back).font_defaults.units_size_pt.is_none());
        assert_eq!(column(&back, "B"), [2.5, 4.5, 6.5, 8.5]);
    }
}

#[test]
fn bulk_label_font_drafts_keep_specific_sizes_and_can_restore_inheritance() {
    let mut h = start_sheet("worksheet-label-bulk");
    let chosen = label_family_fixture();
    let book = project(&h).workbooks().next().unwrap().id;
    h.state_mut().doc.apply("Seed labels", |p| {
        let sheet = p.workbook_mut(book).unwrap().sheet_mut();
        sheet.columns[0].long_name = "Alpha".into();
        sheet.columns[0].units = "mV".into();
    });
    settle(&mut h);
    let before = project(&h).clone();
    open(&mut h);
    category(&mut h, "Data", "Column Labels");
    family(&mut h, "Automatic", &chosen);
    size(&mut h, "20");
    category(&mut h, "Column Labels", "Long Name");
    size(&mut h, "9");
    assert_eq!(project(&h), &before);
    click(&mut h, "Apply");
    assert_eq!(painted_size(&h, "Alpha"), [12.0]);
    assert_eq!(painted_size(&h, "mV"), [20.0 * 4.0 / 3.0]);
    assert_eq!(painted_size(&h, "4.5"), [12.0]);
    assert_eq!(sheet(&h).font_defaults.column_labels.family, chosen);
    assert_eq!(sheet(&h).font_defaults.long_name_size_pt, Some(9.0));
    assert!(sheet(&h).cell_formats.is_empty());

    let applied = project(&h).clone();
    size(&mut h, "0");
    click(&mut h, "OK");
    assert_eq!(sheet(&h).font_defaults.long_name_size_pt, None);
    assert_eq!(painted_size(&h, "Alpha"), [20.0 * 4.0 / 3.0]);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &applied);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
}

#[test]
fn label_category_drafts_apply_together_with_manual_priority_and_one_undo() {
    let mut h = start_sheet("worksheet-label-font-drafts");
    let id = project(&h).workbooks().next().unwrap().id;
    let b = sheet(&h).columns[1].id;
    h.state_mut().doc.apply("Seed label styles", |p| {
        let sheet = p.workbook_mut(id).unwrap().sheet_mut();
        sheet.columns[0].long_name = "Alpha".into();
        sheet.columns[1].long_name = "Beta".into();
        sheet.columns[0].units = "mV".into();
        sheet.columns[0].comments = "Note".into();
        sheet.apply_cell_format(
            FormatTarget::label_rows(vec![b], vec![LabelKind::LongName]),
            CellFormat { size_pt: Some(12.0), bold: Some(true), ..Default::default() },
        );
    });
    settle(&mut h);
    let before = project(&h).clone();
    open(&mut h);
    category(&mut h, "Data", "Long Name");
    size(&mut h, "18");
    category(&mut h, "Long Name", "Units");
    size(&mut h, "20");
    category(&mut h, "Units", "Comments");
    size(&mut h, "24");
    category(&mut h, "Comments", "Long Name");
    click(&mut h, "Apply");
    assert_eq!(painted_size(&h, "Alpha"), [24.0]);
    assert_eq!(painted_size(&h, "Beta"), [16.0]);
    assert_eq!(painted_size(&h, "mV"), [20.0 * 4.0 / 3.0]);
    assert_eq!(painted_size(&h, "Note"), [32.0]);
    assert_eq!(painted_size(&h, "4.5"), [12.0]);
    assert!(sheet(&h).font_defaults.data.is_none());
    assert_eq!(sheet(&h).cell_formats.len(), 1);
    let applied = project(&h).clone();
    let rev = h.state().doc.revision();
    click(&mut h, "OK");
    assert_eq!(h.state().doc.revision(), rev);
    menu(&mut h, "Edit", "Undo");
    assert_eq!(project(&h), &before);
    menu(&mut h, "Edit", "Redo");
    assert_eq!(project(&h), &applied);
    open(&mut h);
    category(&mut h, "Data", "Comments");
    size(&mut h, "30");
    category(&mut h, "Comments", "Units");
    size(&mut h, "40");
    click(&mut h, "Cancel");
    assert_eq!(project(&h), &applied);
}

#[test]
fn label_only_defaults_reopen_in_both_project_formats_and_style_future_columns() {
    let mut h = start_sheet("worksheet-label-font-save");
    let id = project(&h).workbooks().next().unwrap().id;
    open(&mut h);
    category(&mut h, "Data", "Long Name");
    size(&mut h, "18");
    category(&mut h, "Long Name", "Units");
    size(&mut h, "12");
    category(&mut h, "Units", "Comments");
    size(&mut h, "24");
    click(&mut h, "OK");
    h.state_mut().doc.apply("New column", |p| {
        let col =
            p.add_column(id, 0, sheaf_core::Designation::Y, sheaf_core::ColumnData::numeric(vec![101.0])).unwrap();
        let column = p.workbook_mut(id).unwrap().sheet_mut().column_mut(col).unwrap();
        column.long_name = "Gamma".into();
        column.width = Some(20);
    });
    settle(&mut h);
    assert_eq!(painted_size(&h, "Gamma"), [24.0]);
    assert_eq!(painted_size(&h, "101"), [12.0]);
    let out = sheaf_io::opj::write(project(&h)).unwrap();
    assert!(out.warnings.iter().any(|w| w.contains("cell formatting")));
    let svg = sheaf_plot::sheet_image_svg(sheet(&h)).unwrap();
    assert!(svg.contains("Gamma"));
    for extension in ["sheaf", "opj"] {
        let path = data_file("worksheet-label-font-output").with_extension(extension);
        h.state_mut().save_to(path.clone());
        if extension == "opj" {
            assert!(sheaf_io::save::companion_path(&path).exists());
        }
        let back = start(vec![path]);
        assert_eq!(sheet(&back).font_defaults, sheet(&h).font_defaults);
        assert!(sheet(&back).cell_formats.is_empty());
        let s = sheet(&back);
        for c in &s.columns {
            assert_eq!(s.format_index().resolve_label(s, c.id, &LabelKind::LongName).size_pt, Some(18.0));
            assert!(s.cell_format_at(c.id, 999_999).is_default());
        }
        assert_eq!(column(&back, "B"), [2.5, 4.5, 6.5, 8.5]);
    }
}

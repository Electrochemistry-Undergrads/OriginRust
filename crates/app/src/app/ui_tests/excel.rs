//! The Excel import and export windows, and the routes that lead to them (menus, dropped files,
//! files given on the command line).

use super::*;
use crate::actions::ImportPick;
use argos_core::{Column, ColumnData, ColumnId, Designation, Worksheet};
use argos_io::excel::{ExcelExportOptions, ExcelOptions, read_workbook, write_xlsx};

fn column_with(id: u64, short: &str, designation: Designation, data: ColumnData, labels: [&str; 3]) -> Column {
    let mut c = Column::new(ColumnId(id), short, designation, data);
    c.long_name = labels[0].into();
    c.units = labels[1].into();
    c.comments = labels[2].into();
    c
}

fn sheet_of(name: &str, columns: Vec<Column>) -> Worksheet {
    Worksheet { columns, ..Worksheet::new(name) }
}

/// A workbook of three sheets written by the exporter: two with data and header rows, one holding
/// text only.
pub(super) fn excel_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-excel-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scans.xlsx");
    let cv = sheet_of(
        "Scan 1",
        vec![
            column_with(
                1,
                "A",
                Designation::X,
                ColumnData::numeric(vec![-0.2, -0.1, 0.0, 0.1]),
                ["Potential", "V", "vs Ag/AgCl"],
            ),
            column_with(
                2,
                "B",
                Designation::Y,
                ColumnData::numeric(vec![1.5e-6, 3.25e-6, 4.5e-6, 6.0e-6]),
                ["Current", "A", ""],
            ),
        ],
    );
    let cv2 = sheet_of(
        "Scan 2",
        vec![
            column_with(3, "A", Designation::X, ColumnData::numeric(vec![0.0, 1.0]), ["Time", "s", ""]),
            column_with(4, "B", Designation::Y, ColumnData::numeric(vec![10.0, 20.0]), ["Signal", "", ""]),
        ],
    );
    let notes = sheet_of(
        "Notes",
        vec![
            column_with(5, "A", Designation::X, ColumnData::numeric(vec![1.0, 2.0]), ["Run", "", ""]),
            column_with(
                6,
                "B",
                Designation::Y,
                ColumnData::text(vec!["first".into(), "second".into()]),
                ["Remark", "", ""],
            ),
        ],
    );
    write_xlsx(&[&cv, &cv2, &notes], &path, &ExcelExportOptions::default()).unwrap();
    path
}

fn hidden_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../io/tests/fixtures/excel/hidden.xlsx")
}

fn sheet_names(h: &Harness<'static, ArgosApp>, book: usize) -> Vec<String> {
    project(h).workbooks().nth(book).unwrap().sheets.iter().map(|s| s.name.clone()).collect()
}

#[test]
fn the_import_and_export_items_are_on_and_open_excel_stays_grey() {
    let mut h = start(vec![data_file("excel-menu")]);
    click(&mut h, "Title Book1 - sample.csv");
    menu_entry(&h, "File").click();
    settle(&mut h);
    assert!(!entry_enabled(&h, "Open Excel..."), "Open Excel needs Excel itself and stays grey");
    menu_entry(&h, "New").click();
    settle(&mut h);
    assert!(!entry_enabled(&h, "Excel"), "New > Excel stays grey");
    close_menus(&mut h);
    assert_reachable(&mut h, &["File", "Import", "Excel (XLS, XLSX, XLSM)..."]);
    assert_reachable(&mut h, &["File", "Export", "Worksheet as Excel..."]);
}

#[test]
fn a_workbook_given_on_the_command_line_imports_as_one_book_with_a_sheet_per_sheet() {
    let file = excel_file("startup");
    let mut h = start(vec![file]);
    assert_eq!(project(&h).workbooks().count(), 1);
    assert_eq!(sheet_names(&h, 0), ["Scan 1", "Scan 2", "Notes"]);
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.long_name, "scans.xlsx");
    let first = &book.sheets[0];
    assert_eq!(first.columns[0].long_name, "Potential");
    assert_eq!(first.columns[0].units, "V");
    assert_eq!(first.columns[0].comments, "vs Ag/AgCl");
    assert_eq!(first.columns[1].numeric().unwrap(), [1.5e-6, 3.25e-6, 4.5e-6, 6.0e-6]);
    assert_eq!(book.sheets[2].columns[1].text().unwrap(), ["first", "second"]);
    assert_eq!(project(&h).graphs().count(), 0, "a workbook is not graphed on its own");
    assert_eq!(h.state().doc.undo_label(), Some("Import data"));
    assert!(h.state().status.starts_with("Imported 1 file(s), 3 Excel sheet(s)"), "{}", h.state().status);
    // One undo step takes the whole import back.
    menu(&mut h, "Edit", "Undo Import data");
    assert_eq!(project(&h).workbooks().count(), 0);
}

#[test]
fn a_dropped_workbook_opens_the_excel_window_with_every_visible_sheet_ticked() {
    let file = excel_file("drop");
    let mut h = start(vec![data_file("excel-drop")]);
    h.state_mut().open_paths(vec![file], true);
    settle(&mut h);
    assert!(h.state().import.is_none(), "the ASCII window is not used for a workbook");
    assert!(h.state().import_excel.is_some());
    for label in ["Scan 1", "Scan 2", "Notes", "Select all", "Clear", "Import Options", "Header Rows"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    assert_eq!(h.state_mut().import_excel.as_mut().unwrap().selected_sheets(0), ["Scan 1", "Scan 2", "Notes"]);
    click(&mut h, "OK");
    assert!(h.state().import_excel.is_none());
    assert_eq!(project(&h).workbooks().count(), 2, "the sample and the Excel book");
    assert_eq!(sheet_names(&h, 1), ["Scan 1", "Scan 2", "Notes"]);
}

#[test]
fn ticking_sheets_limits_what_is_imported() {
    let file = excel_file("limit");
    let mut h = start(Vec::new());
    h.state_mut().start_import(Some(vec![file]), ImportPick::Excel);
    settle(&mut h);
    h.get_by_label("Scan 2").click();
    settle(&mut h);
    h.get_by_label("Notes").click();
    settle(&mut h);
    assert_eq!(h.state_mut().import_excel.as_mut().unwrap().selected_sheets(0), ["Scan 1"]);
    click(&mut h, "OK");
    assert_eq!(sheet_names(&h, 0), ["Scan 1"]);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets[0].columns[0].long_name, "Potential");
}

#[test]
fn hidden_sheets_are_marked_and_ticked_as_origin_imports_them() {
    let mut h = start(Vec::new());
    h.state_mut().start_import(Some(vec![hidden_fixture()]), ImportPick::Excel);
    settle(&mut h);
    assert!(has_label(&h, "Visible"));
    assert!(has_label(&h, "Hidden (hidden)"));
    assert_eq!(h.state_mut().import_excel.as_mut().unwrap().selected_sheets(0), ["Visible", "Hidden", "Secret"]);
    click(&mut h, "Secret (hidden)");
    assert_eq!(h.state_mut().import_excel.as_mut().unwrap().selected_sheets(0), ["Visible", "Hidden"]);
    click(&mut h, "OK");
    assert_eq!(sheet_names(&h, 0), ["Visible", "Hidden"]);
    assert_eq!(project(&h).workbooks().next().unwrap().sheets[1].columns[0].numeric().unwrap(), [10.0, 20.0, 30.0]);
}

#[test]
fn clearing_every_sheet_reports_the_file_instead_of_importing() {
    let file = excel_file("clear");
    let mut h = start(Vec::new());
    h.state_mut().start_import(Some(vec![file]), ImportPick::Excel);
    settle(&mut h);
    click(&mut h, "Clear");
    click(&mut h, "OK");
    assert_eq!(project(&h).workbooks().count(), 0);
    let (_, text) = h.state().message.clone().expect("a message names the file");
    assert!(text.contains("scans.xlsx") && text.contains("no sheet is ticked"), "{text}");
}

#[test]
fn the_header_rows_page_shows_what_was_found_and_the_preview_names_each_row() {
    let file = excel_file("header");
    let mut h = start(Vec::new());
    h.state_mut().start_import(Some(vec![file]), ImportPick::Excel);
    settle(&mut h);
    click(&mut h, "Header Rows");
    for label in ["Lines before the data", "Line with the names", "Line with the units", "Line with comments"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    // The preview tags Excel rows 1 to 3 as the label rows and shows the column letters.
    assert!(has_label_containing(&h, "1 Name") && has_label_containing(&h, "2 Units"));
    assert!(has_label_containing(&h, "3 Comment"));
    let runs = h.state().import_excel.as_ref().unwrap().preview_runs();
    h.run_steps(10);
    assert_eq!(h.state().import_excel.as_ref().unwrap().preview_runs(), runs, "frames reuse the preview");
    // No row with names: the first row is data and the columns keep their letters.
    h.state_mut().import_excel.as_mut().unwrap().opts.long_name_line = Some(0);
    h.state_mut().import_excel.as_mut().unwrap().opts.units_line = Some(0);
    h.state_mut().import_excel.as_mut().unwrap().opts.comments_line = Some(0);
    h.state_mut().import_excel.as_mut().unwrap().opts.header_lines = Some(0);
    settle(&mut h);
    assert!(h.state().import_excel.as_ref().unwrap().preview_runs() > runs);
    click(&mut h, "OK");
    let book = project(&h).workbooks().next().unwrap();
    assert!(book.sheets[0].columns.iter().all(|c| c.long_name.is_empty()));
    assert_eq!(book.sheets[0].row_count(), 7, "the three label rows are now data rows");
}

#[test]
fn new_sheets_mode_adds_the_workbook_sheets_to_the_active_book() {
    let file = excel_file("newsheets");
    let mut h = start(vec![data_file("excel-newsheets")]);
    click(&mut h, "Title Book1 - sample.csv");
    h.state_mut().start_import(Some(vec![file]), ImportPick::Excel);
    settle(&mut h);
    click(&mut h, "Import Mode");
    h.state_mut().import_excel.as_mut().unwrap().set_mode(argos_io::batch::ImportMode::NewSheet);
    settle(&mut h);
    click(&mut h, "OK");
    assert_eq!(project(&h).workbooks().count(), 1);
    assert_eq!(sheet_names(&h, 0), ["sample", "Scan 1", "Scan 2", "Notes"]);
}

#[test]
fn a_workbook_chosen_with_an_ascii_item_still_goes_to_the_excel_window() {
    let file = excel_file("ascii-item");
    let mut h = start(Vec::new());
    h.state_mut().start_import(Some(vec![file, data_file("excel-mixed")]), ImportPick::Multiple);
    assert!(h.state().import.is_some() && h.state().import_excel.is_some());
}

#[test]
fn warnings_of_the_reader_reach_the_messages_log() {
    let charts = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io/tests/fixtures/excel/charts.xlsx");
    let h = start(vec![charts]);
    assert_eq!(sheet_names(&h, 0), ["Data"]);
    let logged = h.state().logs.messages.iter().any(|m| m.text.contains("sheet 'ChartSheet' is a chart"));
    assert!(logged, "the skipped sheet is in the log");
    assert!(h.state().message.is_some());
}

#[test]
fn exporting_writes_the_ticked_sheets_and_reads_back_equal() {
    let source = excel_file("export-src");
    let mut h = start(vec![source.clone()]);
    let book = project(&h).workbooks().next().unwrap().id;
    let out = std::env::temp_dir().join(format!("argos-app-excel-export-{}", std::process::id())).join("out.xlsx");
    std::fs::create_dir_all(out.parent().unwrap()).unwrap();
    let _ = std::fs::remove_file(&out);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::ExportExcel(book), &ctx);
    settle(&mut h);
    for label in ["Scan 1", "Scan 2", "Notes", "Short name", "Long name", "Units", "Comments", "Save as...", "Close"] {
        assert!(has_label(&h, label), "{label} is missing");
    }
    h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Notes").click();
    settle(&mut h);
    h.state_mut().export_excel.as_mut().unwrap().chosen = Some(out.clone());
    click(&mut h, "Save as...");
    assert!(h.state().export_excel.is_none(), "the window closes after saving");
    assert!(h.state().status.starts_with("Wrote "), "{}", h.state().status);

    let back = read_workbook(&out, &ExcelOptions::default()).unwrap().workbook;
    let names: Vec<&str> = back.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Scan 1", "Scan 2"], "the unticked sheet is left out");
    let original = project(&h).workbooks().next().unwrap();
    for (a, b) in original.sheets.iter().zip(&back.sheets) {
        assert_eq!(a.columns.len(), b.columns.len());
        for (x, y) in a.columns.iter().zip(&b.columns) {
            assert_eq!((&x.long_name, &x.units, &x.comments), (&y.long_name, &y.units, &y.comments));
            assert_eq!(x.numeric().unwrap(), y.numeric().unwrap());
        }
    }
}

#[test]
fn exporting_over_a_file_that_is_not_a_workbook_fails_and_leaves_it() {
    let source = excel_file("export-guard");
    let mut h = start(vec![source]);
    let book = project(&h).workbooks().next().unwrap().id;
    let out = std::env::temp_dir().join(format!("argos-app-excel-guard-{}.xlsx", std::process::id()));
    std::fs::write(&out, "precious notes").unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::ExportExcel(book), &ctx);
    settle(&mut h);
    h.state_mut().export_excel.as_mut().unwrap().chosen = Some(out.clone());
    click(&mut h, "Save as...");
    assert_eq!(std::fs::read_to_string(&out).unwrap(), "precious notes");
    assert!(h.state().message.as_ref().is_some_and(|(title, _)| title == "Could not export to Excel"));
    assert!(h.state().export_excel.is_some(), "the window stays so that another name can be chosen");
}

#[test]
fn the_data_connector_changes_the_sheets_of_an_excel_book() {
    // T626: a workbook imported with Scan 1 only; Change Subset... ticks Scan 1, and choosing Scan 2 instead
    // replaces the same book's data in one Re-import step.
    let path = excel_file("connector");
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let opts = ExcelOptions { sheets: vec![argos_io::excel::SheetRef::Name("Scan 1".into())], ..Default::default() };
    let imported = argos_io::import_file_with_excel(
        &path,
        argos_io::ImportKind::Auto,
        &Default::default(),
        &Default::default(),
        &opts,
    )
    .unwrap();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| book = p.adopt_workbook(imported.workbook.clone()));
    let books = project(&h).workbooks().count();
    h.state_mut().apply(Action::DataConnector(book), &ctx);
    settle(&mut h);
    h.get_by_label("Sheets Scan 1");
    h.get_by_label("Change Subset...").click();
    settle(&mut h);
    let d = h.state_mut().import_excel.as_mut().expect("the Excel window");
    assert_eq!(d.reimport_into, Some(book));
    assert!(d.is_ticked("Scan 1") && !d.is_ticked("Scan 2"), "the saved sheet is ticked");
    d.start_from_saved(
        ExcelOptions { sheets: vec![argos_io::excel::SheetRef::Name("Scan 2".into())], ..Default::default() },
        book,
    );
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().import_excel.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Re-import"));
    assert_eq!(project(&h).workbooks().count(), books, "no new workbook");
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets[0].columns[1].numeric().unwrap(), [10.0, 20.0], "Scan 2's data");
}

#[test]
fn re_import_of_an_excel_book_reads_the_sheets_of_the_import_and_opens_the_excel_window() {
    // T98, measured in Origin: a wider file adds its columns, a lost sheet is emptied, a new sheet is not added,
    // and Re-Import... opens the Excel window on the recorded file.
    let path = excel_file("reimport");
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let imported =
        argos_io::import_file(&path, argos_io::ImportKind::Auto, &Default::default(), &Default::default()).unwrap();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| book = p.adopt_workbook(imported.workbook.clone()));
    let numbers = |v: &[f64]| ColumnData::numeric(v.to_vec());
    let sheet = |name: &str, columns: &[&[f64]]| {
        let columns = columns
            .iter()
            .enumerate()
            .map(|(k, v)| {
                let d = if k == 0 { Designation::X } else { Designation::Y };
                column_with(k as u64 + 1, &argos_core::column::default_short_name(k), d, numbers(v), ["", "", ""])
            })
            .collect();
        sheet_of(name, columns)
    };
    // Scan 2 is gone, a new sheet appears and Scan 1 is a column wider.
    let one = sheet("Scan 1", &[&[1.0], &[2.0], &[3.0]]);
    let other = sheet("New", &[&[9.0]]);
    write_xlsx(&[&one, &other], &path, &ExcelExportOptions::default()).unwrap();
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets.len(), 3, "the new sheet is not added");
    assert_eq!(b.sheets[0].columns.len(), 3, "the third column is added");
    assert_eq!(b.sheets[0].columns[2].numeric().unwrap(), [3.0]);
    assert!(b.sheets[1].columns.iter().all(|c| c.data.is_empty()), "the lost sheet is emptied");
    assert!(b.sheets[2].columns.iter().all(|c| c.data.is_empty()), "and those after it");
    assert!(h.state().status.contains("now empty"), "{}", h.state().status);

    h.state_mut().apply(Action::Reimport { book, choose: true }, &ctx);
    settle(&mut h);
    let d = h.state_mut().import_excel.as_mut().expect("the Excel window, without a file dialog first");
    assert_eq!(d.reimport_into, Some(book));
    assert!(d.is_ticked("Scan 1") && !d.is_ticked("New"), "the sheets of the import stay ticked");
    click(&mut h, "OK");
    assert!(h.state().import_excel.is_none());
    assert_eq!(h.state().doc.undo_label(), Some("Re-import"));
    assert_eq!(project(&h).workbooks().count(), 1);
}

#[test]
fn re_import_ticks_sheets_saved_by_number_by_their_names() {
    let path = excel_file("renamed-first");
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let opts = ExcelOptions { sheets: [1, 2].map(argos_io::excel::SheetRef::Index).to_vec(), ..Default::default() };
    let imported = argos_io::import_file_with_excel(
        &path,
        argos_io::ImportKind::Auto,
        &Default::default(),
        &Default::default(),
        &opts,
    )
    .unwrap();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| book = p.adopt_workbook(imported.workbook.clone()));
    // The first sheet is renamed in the file: what now has its number is not ticked.
    let mut sheets = imported.workbook.sheets.clone();
    sheets[0].name = "Renamed".into();
    write_xlsx(&sheets.iter().collect::<Vec<_>>(), &path, &ExcelExportOptions::default()).unwrap();
    h.state_mut().apply(Action::Reimport { book, choose: true }, &ctx);
    settle(&mut h);
    let d = h.state_mut().import_excel.as_mut().expect("the Excel window");
    assert!(!d.is_ticked("Renamed") && d.is_ticked("Scan 2"));
}

#[test]
fn re_import_keeps_an_unticked_sheet_and_refuses_a_book_that_lost_one() {
    let path = excel_file("unticked");
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let opts = ExcelOptions {
        sheets: ["Scan 1", "Scan 2"].map(|s| argos_io::excel::SheetRef::Name(s.into())).to_vec(),
        ..Default::default()
    };
    let imported = argos_io::import_file_with_excel(
        &path,
        argos_io::ImportKind::Auto,
        &Default::default(),
        &Default::default(),
        &opts,
    )
    .unwrap();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| book = p.adopt_workbook(imported.workbook.clone()));
    h.state_mut().apply(Action::Reimport { book, choose: true }, &ctx);
    settle(&mut h);
    let only = vec![argos_io::excel::SheetRef::Name("Scan 2".into())];
    let d = h.state_mut().import_excel.as_mut().expect("the Excel window");
    d.start_from_saved(ExcelOptions { sheets: only, ..Default::default() }, book);
    settle(&mut h);
    click(&mut h, "OK");
    let b = project(&h).workbook(book).unwrap();
    let names: Vec<&str> = b.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Scan 1", "Scan 2"]);
    assert_eq!(b.sheets[0].columns[1].numeric().unwrap().len(), 4, "the unticked sheet keeps its data");
    assert_eq!(b.sheets[1].columns[1].numeric().unwrap(), [10.0, 20.0]);
    assert!(h.state().status.contains("Scan 1 not ticked"), "{}", h.state().status);

    // Re-Import Directly reads the ticked sheet only, and the window comes back with it ticked.
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    assert!(!h.state().status.contains("now empty"), "{}", h.state().status);
    assert_eq!(project(&h).workbook(book).unwrap().sheets[0].columns[1].numeric().unwrap().len(), 4);

    // Origin: with a sheet of the import deleted, nothing is read.
    h.state_mut().doc.apply("delete sheet", |p| {
        p.workbook_mut(book).unwrap().sheets.remove(1);
    });
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    let (title, why) = h.state().message.clone().expect("refused");
    assert_eq!(title, "Could not re-import");
    assert!(why.contains("Scan 2"), "{why}");
    let b = project(&h).workbook(book).unwrap();
    assert_eq!((b.sheets.len(), b.sheets[0].name.as_str()), (1, "Scan 1"));
}

#[test]
fn re_import_keeps_the_excluded_columns_with_their_sheet_when_an_earlier_one_is_lost() {
    let path = excel_file("lost-first");
    let mut h = start(Vec::new());
    let ctx = h.ctx.clone();
    let opts = ExcelOptions {
        sheets: ["Scan 1", "Scan 2"].map(|s| argos_io::excel::SheetRef::Name(s.into())).to_vec(),
        ..Default::default()
    };
    let mut imported = argos_io::import_file_with_excel(
        &path,
        argos_io::ImportKind::Auto,
        &Default::default(),
        &Default::default(),
        &opts,
    )
    .unwrap();
    let written = imported.workbook.sheets.clone();
    // Column B of Scan 1, the first sheet, is unchecked.
    argos_io::apply_import_column_selection(&mut imported, &[(0, vec![1])].into()).unwrap();
    let mut book = argos_core::WindowId(0);
    h.state_mut().doc.apply("data", |p| book = p.adopt_workbook(imported.workbook.clone()));
    let mut renamed = written;
    renamed[0].name = "Renamed".into();
    write_xlsx(&renamed.iter().collect::<Vec<_>>(), &path, &ExcelExportOptions::default()).unwrap();
    h.state_mut().apply(Action::Reimport { book, choose: true }, &ctx);
    settle(&mut h);
    click(&mut h, "OK");
    let b = project(&h).workbook(book).unwrap();
    assert_eq!(b.sheets[1].columns.len(), 2, "Scan 2 keeps both of its columns");
    assert_eq!(b.sheets[1].columns[1].numeric().unwrap(), [10.0, 20.0]);
    assert!(b.source.as_ref().unwrap().excluded_columns.is_empty(), "and nothing is saved under it");
}

//! Import Cell Formats (T826) in the Excel import window and on a file opened from the command line.

use super::*;
use crate::actions::ImportPick;
use argos_core::cellformat::{CellFormat, FormatTarget};
use argos_core::{Column, ColumnData, ColumnId, Designation, Worksheet};
use argos_io::excel::{ExcelExportOptions, write_xlsx};

const BOX: &str = "Import Cell Formats";

/// A workbook whose second column is bold, struck out and 20 characters wide.
fn styled_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-xlsx-formats-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("styled.xlsx");
    let mut sheet = Worksheet::new("Styled");
    for (id, short, designation) in [(1, "A", Designation::X), (2, "B", Designation::Y)] {
        sheet.columns.push(Column::new(ColumnId(id), short, designation, ColumnData::numeric(vec![1.5, 2.5])));
    }
    sheet.columns[1].width = Some(20);
    let format = CellFormat { bold: Some(true), strikeout: Some(true), ..Default::default() };
    sheet.apply_cell_format(FormatTarget::whole_columns(vec![ColumnId(2)]), format);
    write_xlsx(&[&sheet], &path, &ExcelExportOptions::default()).unwrap();
    path
}

/// Bold, struck out and the width of the imported second column.
fn look(h: &Harness<'static, ArgosApp>) -> (bool, bool, Option<u16>) {
    let sheet = &project(h).workbooks().next().unwrap().sheets[0];
    let column = &sheet.columns[1];
    let style = sheet.cell_format_at(column.id, 1);
    (style.bold, style.strikeout, column.width)
}

fn open_window(h: &mut Harness<'static, ArgosApp>, file: PathBuf) {
    h.state_mut().start_import(Some(vec![file]), ImportPick::Excel);
    settle(h);
    click(h, "Miscellaneous");
}

#[test]
fn the_box_is_on_and_the_formats_come_in_the_import_s_one_undo_step() {
    let mut h = start(Vec::new());
    open_window(&mut h, styled_file("on"));
    assert!(!is_disabled(&h, BOX));
    assert!(h.state().import_excel.as_ref().unwrap().opts.cell_formats);
    click(&mut h, "OK");
    assert_eq!(look(&h), (true, true, Some(20)));
    menu(&mut h, "Edit", "Undo Import data");
    assert_eq!(project(&h).workbooks().count(), 0);
}

#[test]
fn unticking_the_box_imports_the_values_only() {
    let mut h = start(Vec::new());
    open_window(&mut h, styled_file("off"));
    click(&mut h, BOX);
    assert!(!h.state().import_excel.as_ref().unwrap().opts.cell_formats);
    click(&mut h, "OK");
    assert_eq!(look(&h), (false, false, None));
    let sheet = &project(&h).workbooks().next().unwrap().sheets[0];
    assert!(sheet.cell_formats.is_empty());
}

#[test]
fn an_xls_file_greys_the_box() {
    let mut h = start(Vec::new());
    let xls = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io/tests/fixtures/excel/legacy.xls");
    open_window(&mut h, xls);
    assert!(is_disabled(&h, BOX));
}

#[test]
fn a_styled_workbook_given_on_the_command_line_shows_its_formats() {
    let h = start(vec![styled_file("startup")]);
    assert_eq!(look(&h), (true, true, Some(20)));
}

//! `argos analyze append` (T846): several sheets of a project become one new sheet.

use argos_core::worksheet::Worksheet;
use argos_core::{ColumnData, Designation, Project};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-append-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Sheet1: A = 1, 2, 3 and B = 10, 20. Sheet2: A = 4, 5, B = 40, 50 and C = x, y.
fn project(dir: &Path) -> PathBuf {
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
    p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![10.0, 20.0])).unwrap();
    p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("Sheet2"));
    p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![4.0, 5.0])).unwrap();
    p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![40.0, 50.0])).unwrap();
    p.add_column(b, 1, Designation::Y, ColumnData::text(vec!["x".into(), "y".into()])).unwrap();
    let path = dir.join("in.argos");
    argos_io::project_file::save(&p, &path).unwrap();
    path
}

fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

#[test]
fn append_by_row_exports_the_table_with_the_source_column() {
    let dir = scratch("row");
    let input = project(&dir);
    let out = dir.join("table.csv");
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "append",
        input.to_str().unwrap(),
        "--by",
        "row",
        "--book",
        "Book1",
        "--export",
        out.to_str().unwrap(),
    ]);
    assert!(ok, "stderr: {stderr}");
    assert!(stdout.contains("appended into sheet Append1: 5 rows, 4 columns"), "{stdout}");
    let text = std::fs::read_to_string(&out).unwrap();
    // Reference by hand: A = 1..5; B = 10, 20, --, 40, 50; C = --, --, --, x, y; Source = Sheet1 x3, Sheet2 x2.
    let rows: Vec<&str> = text.lines().skip(1).collect();
    assert_eq!(
        rows,
        ["1,10,--,Sheet1", "2,20,--,Sheet1", "3,--,--,Sheet1", "4,40,x,Sheet2", "5,50,y,Sheet2"],
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn append_with_one_sheet_is_refused_and_writes_nothing() {
    let dir = scratch("one");
    let input = project(&dir);
    let out = dir.join("never.argos");
    let (ok, _, stderr) =
        argos(&["analyze", "append", input.to_str().unwrap(), "--sheets", "Sheet1", "--save", out.to_str().unwrap()]);
    assert!(!ok);
    assert!(stderr.contains("Append needs at least two sheets."), "{stderr}");
    assert!(!out.exists());
    let (ok, _, stderr) = argos(&["analyze", "append", input.to_str().unwrap(), "--sheets", "Sheet1,Missing"]);
    assert!(!ok);
    assert!(stderr.contains("there is no sheet named Missing"), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn append_end_of_column_with_an_identifier_is_refused_with_the_window_text() {
    let dir = scratch("eoc");
    let input = project(&dir);
    let (ok, _, stderr) = argos(&[
        "analyze",
        "append",
        input.to_str().unwrap(),
        "--by",
        "row",
        "--end-of-column",
        "--identifier",
        "sheet",
    ]);
    assert!(!ok);
    assert!(stderr.contains("End of each column allows no identifier; choose Identifier None."), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_data_file_with_one_sheet_is_read_and_refused() {
    let dir = scratch("data");
    let csv = dir.join("data.csv");
    std::fs::write(&csv, "t,y\ns,A\n1,2\n").unwrap();
    let (ok, _, stderr) = argos(&["analyze", "append", csv.to_str().unwrap()]);
    assert!(!ok && stderr.contains("Append needs at least two sheets."), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_excel_file_with_several_sheets_is_appended() {
    let dir = scratch("xlsx");
    let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("../io/tests/fixtures/excel/hidden.xlsx");
    let out = dir.join("saved.argos");
    let (ok, stdout, stderr) =
        argos(&["analyze", "append", input.to_str().unwrap(), "--by", "row", "--save", out.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("appended into sheet Append1"), "{stdout}");
    // The three sheets of the file (hidden ones too) are named in the Source column, by row.
    let p = argos_io::project_file::load(&out).unwrap();
    let sheets = &p.workbooks().next().unwrap().sheets;
    let source = sheets.last().unwrap().columns.last().unwrap();
    let names: BTreeSet<String> = (0..source.len()).map(|r| source.data.text_cell(r).unwrap().to_string()).collect();
    assert_eq!(names, BTreeSet::from(["Visible".to_string(), "Hidden".into(), "Secret".into()]));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn end_of_column_alone_needs_no_identifier() {
    let dir = scratch("eocalone");
    let input = project(&dir);
    let (ok, stdout, stderr) = argos(&["analyze", "append", input.to_str().unwrap(), "--by", "row", "--end-of-column"]);
    assert!(ok, "{stderr}");
    // Reference by hand: A = 3 + 2 rows, B = 2 + 2, C = 2 (Sheet2 only): 5 rows, 3 columns, no Source.
    assert!(stdout.contains("appended into sheet Append1: 5 rows, 3 columns"), "{stdout}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_index_is_read_only_for_the_index_identifier() {
    let dir = scratch("index");
    let input = project(&dir);
    let (ok, _, stderr) = argos(&["analyze", "append", input.to_str().unwrap(), "--index", "0-1"]);
    assert!(ok, "a bad index is not read unless the identifier is index: {stderr}");
    let (ok, _, stderr) =
        argos(&["analyze", "append", input.to_str().unwrap(), "--identifier", "index", "--index", "0-1"]);
    assert!(!ok);
    assert!(stderr.contains("The index must be two numbers as start:increment, for example 0:0.5."), "{stderr}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_sheet_name_with_a_comma_is_found_whole_and_repeated_values_add_up() {
    let dir = scratch("comma");
    let mut p = Project::new();
    let b = p.add_workbook("");
    p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0])).unwrap();
    p.workbook_mut(b).unwrap().sheets[0].name = "Run,1".into();
    p.workbook_mut(b).unwrap().sheets.push(Worksheet::new("Sheet2"));
    p.add_column(b, 1, Designation::Y, ColumnData::numeric(vec![2.0, 3.0])).unwrap();
    let input = dir.join("comma.argos");
    argos_io::project_file::save(&p, &input).unwrap();
    let (ok, stdout, stderr) = argos(&[
        "analyze",
        "append",
        input.to_str().unwrap(),
        "--sheets",
        "Run,1",
        "--sheets",
        "Sheet2",
        "--by",
        "row",
    ]);
    assert!(ok, "{stderr}");
    assert!(stdout.contains("appended into sheet Append1: 3 rows"), "{stdout}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn save_writes_a_project_that_reopens_with_the_new_sheet() {
    let dir = scratch("save");
    let input = project(&dir);
    let out = dir.join("saved.argos");
    let (ok, _, stderr) =
        argos(&["analyze", "append", input.to_str().unwrap(), "--by", "row", "--save", out.to_str().unwrap()]);
    assert!(ok, "{stderr}");
    let p = argos_io::project_file::load(&out).unwrap();
    let sheets = &p.workbooks().next().unwrap().sheets;
    assert_eq!(sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Sheet1", "Sheet2", "Append1"]);
    let made = sheets.last().unwrap();
    assert_eq!(made.row_count(), 5);
    assert_eq!(made.columns.len(), 4);
    assert_eq!(made.columns[0].numeric().unwrap(), [1.0, 2.0, 3.0, 4.0, 5.0]);
    let _ = std::fs::remove_dir_all(&dir);
}

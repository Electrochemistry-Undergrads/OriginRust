//! Checks of `argos batch` (T235): File > Batch Processing... without a window.

use argos_core::analysis::{Boundary, OutputTarget, Request, RowRange, SmoothMethod, SmoothOptions, Tool};
use argos_core::column::{ColumnData, Designation, RecalcMode};
use argos_core::{BookTemplate, Project};
use std::path::{Path, PathBuf};
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-batch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn s(p: &Path) -> &str {
    p.to_str().unwrap()
}

/// An analysis template "Assay" (sheet Data: X, Y and an Auto smoothing of Y) and two data files.
fn setup(dir: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let mut p = Project::new();
    let b = p.add_workbook("Assay");
    p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
    let y = p.add_column(b, 0, Designation::Y, ColumnData::numeric(vec![1.0, 0.0, 1.0])).unwrap();
    let o = SmoothOptions {
        method: SmoothMethod::AdjacentAveraging { weighted: false },
        npts: 3,
        boundary: Boundary::None,
    };
    let request = Request { columns: vec![y], rows: RowRange::All, tool: Tool::Smooth(o) };
    p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
    p.workbook_mut(b).unwrap().sheets[0].name = "Data".into();
    let t = BookTemplate::analysis_from_workbook("Assay", &p, b).unwrap();
    let saved = argos_io::user_templates::save_book(dir, &t).unwrap();
    let run1 = dir.join("run1.csv");
    let run2 = dir.join("run2.csv");
    std::fs::write(&run1, "t,v\n1,0\n2,3\n3,0\n4,3\n5,0\n").unwrap();
    std::fs::write(&run2, "t,v\n1,1\n2,1\n3,1\n").unwrap();
    (saved.path, run1, run2)
}

#[test]
fn batch_makes_one_book_per_file_and_saves_the_project() {
    let dir = scratch("books");
    let (template, run1, run2) = setup(&dir);
    let missing = dir.join("missing.csv");
    let out = dir.join("runs.argos");
    let (ok, stdout, stderr) = argos(&["batch", s(&run1), s(&run2), s(&missing), "-t", s(&template), "-o", s(&out)]);
    assert!(ok, "{stdout}{stderr}");
    assert!(stderr.contains("skipped") && stderr.contains("missing.csv"), "{stderr}");
    let p = argos_io::project_file::load(&out).unwrap();
    let books: Vec<_> = p.workbooks().collect();
    assert_eq!(books.len(), 2);
    assert_eq!(books[0].long_name, "run1.csv");
    let cols = &books[0].sheets[0].columns;
    assert_eq!(cols[1].numeric().unwrap(), [0.0, 3.0, 0.0, 3.0, 0.0]);
    assert_eq!(cols[2].len(), 5, "the smoothing ran on the file's data");
    assert_eq!(p.analysis_links.len(), 2, "each book keeps its recalculating run");
}

#[test]
fn batch_writes_a_summary_and_can_delete_the_books() {
    let dir = scratch("summary");
    let (template, run1, run2) = setup(&dir);
    let out = dir.join("summary.argos");
    let csv = dir.join("summary.csv");
    let args = [
        "batch",
        s(&run1),
        s(&run2),
        "-t",
        s(&template),
        "--summary",
        "data",
        "--identifier",
        "File",
        "--delete-books",
        "--summary-csv",
        s(&csv),
        "-o",
        s(&out),
    ];
    let (ok, stdout, stderr) = argos(&args);
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("8 row(s)") && stdout.contains("the books were deleted"), "{stdout}");
    let p = argos_io::project_file::load(&out).unwrap();
    let books: Vec<_> = p.workbooks().collect();
    assert_eq!(books.len(), 1, "only the summary is left");
    assert_eq!(books[0].long_name, "Batch Summary");
    assert!(p.analysis_links.is_empty(), "the deleted books' runs are gone");
    let text = std::fs::read_to_string(&csv).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("File"), "{text}");
    assert!(lines.iter().filter(|l| l.contains("run1.csv")).count() == 5, "{text}");
    assert!(lines.iter().filter(|l| l.contains("run2.csv")).count() == 3, "{text}");

    // A sheet the template does not have is refused before anything is written.
    let other = dir.join("other.argos");
    let (ok, _, stderr) = argos(&["batch", s(&run1), "-t", s(&template), "--summary", "Stats", "-o", s(&other)]);
    assert!(!ok && stderr.contains("no sheet 'Stats'") && stderr.contains("Data"), "{stderr}");
    assert!(!other.exists());
    // Nowhere to put the result.
    let (ok, _, stderr) = argos(&["batch", s(&run1), "-t", s(&template)]);
    assert!(!ok && stderr.contains("--output"), "{stderr}");
}

#[test]
fn batch_takes_a_saved_template_by_name() {
    let dir = scratch("by-name");
    let (_, run1, run2) = setup(&dir);
    let out = dir.join("named.argos");
    let (ok, stdout, stderr) =
        argos(&["batch", s(&run1), s(&run2), "-t", "Assay", "--templates-dir", s(&dir), "-o", s(&out)]);
    assert!(ok, "{stdout}{stderr}");
    let p = argos_io::project_file::load(&out).unwrap();
    assert_eq!(p.workbooks().count(), 2, "one book per file");
}

#[test]
fn a_folder_named_like_the_template_does_not_hide_the_saved_one() {
    let dir = scratch("folder-named");
    let (_, run1, _) = setup(&dir);
    std::fs::create_dir_all(dir.join("Assay")).unwrap();
    let out = dir.join("folder.argos");
    let output = Command::new(env!("CARGO_BIN_EXE_argos"))
        .current_dir(&dir)
        .args(["batch", s(&run1), "-t", "Assay", "--templates-dir", s(&dir), "-o", s(&out)])
        .output()
        .expect("the program starts");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{stderr}");
    let p = argos_io::project_file::load(&out).unwrap();
    assert_eq!(p.workbooks().count(), 1, "the saved template made the book");
}

#[test]
fn batch_refuses_an_unknown_template_name_and_lists_the_saved_ones() {
    let dir = scratch("unknown-name");
    let (_, run1, _) = setup(&dir);
    let out = dir.join("unknown.argos");
    let (ok, _, stderr) = argos(&["batch", s(&run1), "-t", "Nope", "--templates-dir", s(&dir), "-o", s(&out)]);
    assert!(!ok && stderr.contains("unknown template 'Nope'") && stderr.contains("Assay"), "{stderr}");
    assert!(!out.exists(), "nothing is written");
}

/// A project with the Notes window Notes1 at `dir/runs.argos`; its report averages column B of the book Assay.
fn project_with_report(dir: &Path) -> PathBuf {
    let mut p = Project::made_now();
    let id = p.add_notes();
    let notes = p.notes_mut(id).unwrap();
    notes.name = "Notes1".into();
    notes.text = "# Run\nmean $(mean([Assay]Data!col(B)))".into();
    let out = dir.join("runs.argos");
    argos_io::project_file::save(&p, &out).unwrap();
    out
}

#[test]
fn batch_writes_a_linked_report_for_each_file() {
    let dir = scratch("report");
    let (template, run1, run2) = setup(&dir);
    let out = project_with_report(&dir);
    let before = std::fs::read(&out).unwrap();
    let folder = dir.join("reports");
    let args = [
        "batch",
        s(&run1),
        s(&run2),
        "-t",
        s(&template),
        "-o",
        s(&out),
        "--append",
        "--report",
        "Notes1",
        "--report-folder",
        s(&folder),
    ];
    let (ok, stdout, stderr) = argos(&args);
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("2 report(s)"), "{stdout}");
    let first = std::fs::read_to_string(folder.join("run1.html")).unwrap();
    let second = std::fs::read_to_string(folder.join("run2.html")).unwrap();
    assert!(first.contains("1.2"), "run1's mean: {first}");
    assert!(second.contains(">1<") || second.contains(" 1<") || second.contains(">1 "), "run2's mean: {second}");
    assert_ne!(first, second, "each report has its own book's figures");
    let p = argos_io::project_file::load(&out).unwrap();
    let notes = p.notes().next().unwrap();
    assert_eq!(notes.text, "# Run\nmean $(mean([Assay]Data!col(B)))", "the window's report is unchanged");
    assert_ne!(std::fs::read(&out).unwrap(), before, "the books were added to the project");
}

#[test]
fn batch_report_format_md_writes_markdown() {
    let dir = scratch("report-md");
    let (template, run1, _) = setup(&dir);
    let out = project_with_report(&dir);
    let folder = dir.join("md");
    let args = [
        "batch",
        s(&run1),
        "-t",
        s(&template),
        "-o",
        s(&out),
        "--append",
        "--report",
        "Notes1",
        "--report-folder",
        s(&folder),
        "--report-format",
        "md",
    ];
    let (ok, stdout, stderr) = argos(&args);
    assert!(ok, "{stdout}{stderr}");
    assert!(folder.join("run1.md").exists(), "{stdout}");
    assert!(!folder.join("run1.html").exists());
}

#[test]
fn batch_report_refuses_an_unknown_window_and_writes_nothing() {
    let dir = scratch("report-unknown");
    let (template, run1, _) = setup(&dir);
    let out = project_with_report(&dir);
    let before = std::fs::read(&out).unwrap();
    let folder = dir.join("reports");
    let args = [
        "batch",
        s(&run1),
        "-t",
        s(&template),
        "-o",
        s(&out),
        "--append",
        "--report",
        "Nope",
        "--report-folder",
        s(&folder),
    ];
    let (ok, _, stderr) = argos(&args);
    assert!(!ok && stderr.contains("Notes1"), "{stderr}");
    assert!(!folder.exists(), "no folder is made");
    assert_eq!(std::fs::read(&out).unwrap(), before, "the project is not saved");
}

#[test]
fn batch_report_needs_append_and_is_not_combined_with_delete_books() {
    let dir = scratch("report-refused");
    let (template, run1, _) = setup(&dir);
    let out = project_with_report(&dir);
    let folder = dir.join("reports");
    let without_append =
        ["batch", s(&run1), "-t", s(&template), "-o", s(&out), "--report", "Notes1", "--report-folder", s(&folder)];
    let (ok, _, stderr) = argos(&without_append);
    assert!(!ok, "a report needs --append, so that its window is in the project");
    assert!(stderr.contains("--append"), "clap names the missing option: {stderr}");
    let with_delete = [
        "batch",
        s(&run1),
        "-t",
        s(&template),
        "-o",
        s(&out),
        "--append",
        "--summary",
        "data",
        "--delete-books",
        "--report",
        "Notes1",
        "--report-folder",
        s(&folder),
    ];
    let (ok, _, _) = argos(&with_delete);
    assert!(!ok, "the report's books must stay");
    assert!(!folder.exists());
}

#[test]
fn batch_report_does_not_overwrite_a_report_of_a_file_with_the_same_name() {
    let dir = scratch("report-same-name");
    let (template, run1, _) = setup(&dir);
    let out = project_with_report(&dir);
    // A second run1.csv in another folder: its report would have the name of the first one's.
    std::fs::create_dir_all(dir.join("other")).unwrap();
    let other = dir.join("other").join("run1.csv");
    std::fs::write(&other, "t,v\n1,9\n2,9\n").unwrap();
    let folder = dir.join("reports");
    let args = [
        "batch",
        s(&run1),
        s(&other),
        "-t",
        s(&template),
        "-o",
        s(&out),
        "--append",
        "--report",
        "Notes1",
        "--report-folder",
        s(&folder),
    ];
    let (ok, stdout, stderr) = argos(&args);
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("1 report(s)"), "{stdout}");
    assert!(stderr.contains("run1.html") && stderr.contains("not written"), "{stderr}");
    let first = std::fs::read_to_string(folder.join("run1.html")).unwrap();
    assert!(first.contains("1.2"), "the first file's report is kept: {first}");
}

#[test]
fn batch_report_book_must_be_linked_by_the_report_letter_case_ignored() {
    let dir = scratch("report-book");
    let (template, run1, _) = setup(&dir);
    let out = project_with_report(&dir);
    let folder = dir.join("reports");
    let typo = [
        "batch",
        s(&run1),
        "-t",
        s(&template),
        "-o",
        s(&out),
        "--append",
        "--report",
        "Notes1",
        "--report-book",
        "Asay",
        "--report-folder",
        s(&folder),
    ];
    let (ok, stdout, stderr) = argos(&typo);
    assert!(!ok, "{stdout}{stderr}");
    assert!(stderr.contains("[Assay]"), "the report's own book is named: {stderr}");
    assert!(!folder.exists(), "nothing is written before the check");
    let right = [
        "batch",
        s(&run1),
        "-t",
        s(&template),
        "-o",
        s(&out),
        "--append",
        "--report",
        "Notes1",
        "--report-book",
        "assay",
        "--report-folder",
        s(&folder),
    ];
    let (ok, stdout, stderr) = argos(&right);
    assert!(ok, "{stdout}{stderr}");
    assert!(folder.join("run1.html").exists());
}

#[test]
fn batch_report_names_that_differ_only_in_letter_case_are_one_file() {
    let dir = scratch("report-case");
    let (template, run1, _) = setup(&dir);
    let out = project_with_report(&dir);
    // Run1.html and run1.html are one file on Windows and macOS: the second report is not written.
    std::fs::create_dir_all(dir.join("other")).unwrap();
    let other = dir.join("other").join("Run1.csv");
    std::fs::write(&other, "t,v\n1,9\n2,9\n").unwrap();
    let folder = dir.join("reports");
    let args = [
        "batch",
        s(&run1),
        s(&other),
        "-t",
        s(&template),
        "-o",
        s(&out),
        "--append",
        "--report",
        "Notes1",
        "--report-folder",
        s(&folder),
    ];
    let (ok, stdout, stderr) = argos(&args);
    assert!(ok, "{stdout}{stderr}");
    assert!(stdout.contains("1 report(s)"), "{stdout}");
    assert!(stderr.contains("not written"), "{stderr}");
    let first = std::fs::read_to_string(folder.join("run1.html")).unwrap();
    assert!(first.contains("1.2"), "the first file's report is kept: {first}");
}

#[test]
fn batch_report_reads_the_calculated_columns_and_cell_formulas_of_the_new_data() {
    let dir = scratch("report-formulas");
    let (_, run1, _) = setup(&dir);
    // Sheet Data: A, B from the file, C = B*2 (Auto), D1 = mean(B1:B5) as a cell formula.
    let mut t = Project::new();
    let b = t.add_workbook("Assay");
    let mut add = |v: Vec<f64>| t.add_column(b, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
    let (_, _, c, d) = (add(vec![1.0]), add(vec![100.0]), add(vec![]), add(vec![]));
    t.workbook_mut(b).unwrap().sheets[0].name = "Data".into();
    t.set_column_values_with(c, "col(B)*2", None, RecalcMode::Auto).unwrap();
    t.set_cell_formula(d, 0, "mean(B1:B5)").unwrap();
    let template = BookTemplate::analysis_from_workbook("Formulas", &t, b).unwrap();
    let template = argos_io::user_templates::save_book(&dir, &template).unwrap().path;

    let mut p = Project::made_now();
    let id = p.add_notes();
    let notes = p.notes_mut(id).unwrap();
    notes.name = "Notes1".into();
    notes.text = "total $(total([Assay]Data!col(C)))\n\ncell $([Assay]Data!col(D)[1])".into();
    let out = dir.join("runs.argos");
    argos_io::project_file::save(&p, &out).unwrap();
    let folder = dir.join("reports");
    let mut args = vec!["batch", s(&run1), "-t", s(&template), "-o", s(&out), "--append"];
    args.extend(["--report", "Notes1", "--report-folder", s(&folder)]);
    let (ok, stdout, stderr) = argos(&args);
    assert!(ok, "{stdout}{stderr}");
    // B of run1.csv is 0, 3, 0, 3, 0.
    let report = std::fs::read_to_string(folder.join("run1.html")).unwrap();
    assert!(report.contains("total 12<") && report.contains("cell 1.2<"), "{report}");
    let saved = argos_io::project_file::load(&out).unwrap();
    let columns = &saved.workbooks().next().unwrap().sheets[0].columns;
    assert_eq!(columns[2].numeric().unwrap(), [0.0, 6.0, 0.0, 6.0, 0.0]);
}

/// An analysis template: sheet Data with A (X) and B for data, C = B*2 (Auto), D1 = mean(B1:B5) and the linked
/// integral of C. Also the short name of the integral.
fn integral_template(dir: &Path) -> (PathBuf, String) {
    let mut p = Project::new();
    let b = p.add_workbook("Assay");
    let mut add = |d, v: Vec<f64>| p.add_column(b, 0, d, ColumnData::numeric(v)).unwrap();
    let _ = (add(Designation::X, vec![1.0, 2.0]), add(Designation::Y, vec![100.0, 100.0]));
    let (c, d) = (add(Designation::Y, vec![]), add(Designation::Y, vec![]));
    p.workbook_mut(b).unwrap().sheets[0].name = "Data".into();
    p.set_column_values_with(c, "col(B)*2", None, RecalcMode::Auto).unwrap();
    p.set_cell_formula(d, 0, "mean(B1:B5)").unwrap();
    let request = Request { columns: vec![c], rows: RowRange::All, tool: Tool::Integrate(Default::default()) };
    p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
    let integral = p.column(p.analysis_links[0].outputs[0]).unwrap().short_name.clone();
    let t = BookTemplate::analysis_from_workbook("Integral", &p, b).unwrap();
    (argos_io::user_templates::save_book(dir, &t).unwrap().path, integral)
}

#[test]
fn batch_report_reads_a_linked_analysis_of_a_calculated_column() {
    let dir = scratch("report-analysis");
    let (_, run1, _) = setup(&dir);
    let (template, integral) = integral_template(&dir);
    let mut p = Project::made_now();
    let id = p.add_notes();
    let notes = p.notes_mut(id).unwrap();
    notes.name = "Notes1".into();
    notes.text = format!("area $(max([Assay]Data!col({integral})))");
    let out = dir.join("runs.argos");
    argos_io::project_file::save(&p, &out).unwrap();
    let folder = dir.join("reports");
    let mut args = vec!["batch", s(&run1), "-t", s(&template), "-o", s(&out), "--append"];
    args.extend(["--report", "Notes1", "--report-folder", s(&folder)]);
    let (ok, stdout, stderr) = argos(&args);
    assert!(ok && !stderr.contains("warning"), "{stdout}{stderr}");
    // C is 0, 6, 0, 6, 0 over A = 1 to 5.
    let report = std::fs::read_to_string(folder.join("run1.html")).unwrap();
    assert!(report.contains("area 12<"), "{report}");
}

#[test]
fn batch_summary_has_the_results_of_cell_formulas() {
    let dir = scratch("summary-formulas");
    let (_, run1, run2) = setup(&dir);
    let (template, _) = integral_template(&dir);
    let csv = dir.join("summary.csv");
    let args = ["batch", s(&run1), s(&run2), "-t", s(&template), "--summary", "Data", "--summary-csv", s(&csv)];
    let (ok, stdout, stderr) = argos(&args);
    assert!(ok, "{stdout}{stderr}");
    let text = std::fs::read_to_string(&csv).unwrap();
    for row in ["run1.csv,1,0,0,0,1.2", "run2.csv,1,1,2,0,1"] {
        assert!(text.lines().any(|line| line == row), "{text}");
    }
}

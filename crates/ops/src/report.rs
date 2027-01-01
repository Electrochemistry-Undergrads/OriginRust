//! Linked reports written to files: the Notes window's File > Export Report, and the report of each file of
//! a batch (T583). The window and `argos batch --report` share these functions.

use argos_core::{Project, WindowId};
use std::path::{Path, PathBuf};

/// Writes a report `text` titled `title` to `path`: Markdown for a `.md` or `.markdown` name, else HTML.
/// Each figure's graph goes beside it as `<name>_<graph>.png` (150 dpi). Returns how many pictures were written.
pub fn export_report_text(project: &Project, title: &str, text: &str, path: &Path) -> Result<usize, String> {
    use argos_core::report::{ReportPart, to_html, to_markdown};
    let parts = project.report_parts(text);
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("report").to_string();
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    let picture = |name: &str| format!("{stem}_{name}.png");
    let mut written = 0;
    for p in &parts {
        if let ReportPart::Figure { name, graph: Some(g), .. } = p {
            let png = argos_plot::render_png(project, *g, 150.0).map_err(|e| e.to_string())?;
            std::fs::write(dir.join(picture(name)), png).map_err(|e| e.to_string())?;
            written += 1;
        }
    }
    let markdown = path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("md") || e.eq_ignore_ascii_case("markdown"));
    let text = if markdown { to_markdown(&parts, &picture) } else { to_html(title, &parts, &picture) };
    std::fs::write(path, text).map_err(|e| e.to_string())?;
    Ok(written)
}

/// The linked report of a batch (T583): the text of a Notes window, re-pointed at each book made.
pub struct FileReports<'a> {
    /// The text of the report's Notes window.
    pub text: &'a str,
    /// The book the report's links name first; each book made takes its place.
    pub book: &'a str,
    /// The folder the reports are written to (created when missing).
    pub folder: &'a Path,
    /// Markdown (`.md`, with its figures) instead of HTML.
    pub markdown: bool,
}

/// Writes the report for each book a batch made. `made` holds, for each data file in order, the book made
/// and the file's name; the report is written as `<file stem>.html` (or `.md`). Returns how many reports
/// were written and the problems met (nothing is written for a book that is gone). Two files of one name
/// in a batch would write one report name: the second is not written and the problem says so (T583).
pub fn write_file_reports(project: &Project, r: &FileReports, made: &[(WindowId, String)]) -> (usize, Vec<String>) {
    let mut problems = Vec::new();
    let mut written = 0;
    // Names compare without letter case: Run1.html and run1.html are one file on Windows and macOS (T583).
    let mut written_names: Vec<String> = Vec::new();
    if let Err(e) = std::fs::create_dir_all(r.folder) {
        problems.push(format!("{}: {e}", r.folder.display()));
    }
    for (book_id, title) in made {
        let Some(book) = project.workbook(*book_id) else { continue };
        let stem = Path::new(title).file_stem().map_or_else(|| title.clone(), |s| s.to_string_lossy().into_owned());
        let path: PathBuf = r.folder.join(format!("{stem}.{}", if r.markdown { "md" } else { "html" }));
        let key = path.to_string_lossy().to_lowercase();
        if written_names.contains(&key) {
            problems.push(format!(
                "{}: another file of the batch has this name; its report is not written",
                path.display()
            ));
            continue;
        }
        written_names.push(key);
        let text_for = argos_core::report::rebind_book(r.text, r.book, &book.name);
        match export_report_text(project, title, &text_for, &path) {
            Ok(_) => written += 1,
            Err(e) => problems.push(format!("{}: {e}", path.display())),
        }
    }
    (written, problems)
}

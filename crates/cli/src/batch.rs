//! `argos batch`: File > Batch Processing... without a window (T235; workbook-model 13p). The run is
//! `Project::batch_process`, the same as the window's.

use crate::commands::{load_project, read_data_file, read_settings, save_project, write_sheet};
use anyhow::{Context, Result, bail};
use argos_core::{BatchSummaryRequest, Project, WindowId};
use argos_ops::args::BatchArgs;
use argos_ops::report::{FileReports, write_file_reports};

pub(crate) fn batch(mut a: BatchArgs) -> Result<()> {
    if a.output.is_none() && a.summary_csv.is_none() {
        bail!("say where the result goes: --output for the project, --summary-csv for the summary, or both");
    }
    if let Some(out) = &a.output {
        let out = argos_io::save::default_extension(out);
        if a.files.iter().any(|f| f == &out) {
            bail!("the output '{}' is also one of the inputs", out.display());
        }
        a.output = Some(out);
    }
    let template = batch_template(&a)?;
    if let Some(sheet) = &a.summary
        && !template.book.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(sheet))
    {
        let names: Vec<&str> = template.book.sheets.iter().map(|s| s.name.as_str()).collect();
        bail!("the template {} has no sheet '{sheet}' (its sheets: {})", template.name, names.join(", "));
    }
    let settings = read_settings(&a.read)?;
    let mut data = Vec::new();
    let mut failed = 0;
    for path in &a.files {
        match read_data_file(path, &settings) {
            Ok(imported) => {
                let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                data.push((name, imported.workbook));
            }
            Err(e) => {
                eprintln!("warning: skipped '{}': {e:#}", path.display());
                failed += 1;
            }
        }
    }
    if data.is_empty() {
        bail!("no data file could be read");
    }
    let mut project = match &a.output {
        Some(out) if a.append && out.exists() => load_project(out)?,
        _ => Project::made_now(),
    };
    let identifier =
        if a.identifier.trim().is_empty() { "Dataset".to_string() } else { a.identifier.trim().to_string() };
    // T583: the report's Notes window and book are read before anything is made, so a wrong name writes nothing.
    let report = match &a.report {
        Some(name) => Some(report_source(&project, name, a.report_book.as_deref())?),
        None => None,
    };
    let request = a.summary.as_ref().map(|sheet| BatchSummaryRequest {
        sheet: sheet.clone(),
        identifier,
        delete_books: a.delete_books,
    });
    let before = project.clone();
    let run = project.batch_process(&template, &data, request.as_ref());
    // Calculated columns, cell formulas and linked analyses follow the new data, as after the window's command (T583).
    project.follow_edit(&before);
    for (made, (name, _)) in run.books.iter().zip(&data) {
        let book = project.workbook(made.book).map(|b| b.name.clone());
        match book {
            Some(book) => println!("{book}: {name} ({} column(s) filled)", made.filled),
            None => println!("{name}: {} column(s) filled", made.filled),
        }
        if made.ignored > 0 {
            eprintln!("note: {name}: {} column(s) beyond the template's data columns were left out", made.ignored);
        }
        for p in &made.problems {
            eprintln!("warning: {name}: {p}");
        }
    }
    if let Some(id) = run.summary {
        let b = project.workbook(id).context("the summary book")?;
        let rows = b.sheets[0].columns.first().map_or(0, |c| c.len());
        println!("summary {}: {rows} row(s){}", b.name, if run.deleted { "; the books were deleted" } else { "" });
        if let Some(csv) = &a.summary_csv {
            write_sheet(&b.sheets[0], csv)?;
        }
    }
    if let (Some((text, book)), Some(folder)) = (&report, &a.report_folder) {
        let made: Vec<(WindowId, String)> =
            run.books.iter().zip(&data).map(|(m, (n, _))| (m.book, n.clone())).collect();
        let file_reports = FileReports { text, book, folder, markdown: a.report_format == "md" };
        let (written, problems) = write_file_reports(&project, &file_reports, &made);
        println!("{written} report(s) in {}", folder.display());
        for p in &problems {
            eprintln!("warning: {p}");
        }
    }
    if let Some(out) = &a.output {
        save_project(&project, out)?;
    }
    if failed > 0 {
        eprintln!("note: {failed} file(s) could not be read");
    }
    Ok(())
}

/// The text of the Notes window named `name` and the book its report is re-pointed from (T583): `--report-book`,
/// else the first book the report's links name.
fn report_source(project: &Project, name: &str, book: Option<&str>) -> Result<(String, String)> {
    let Some(notes) = project.notes().find(|n| n.name.eq_ignore_ascii_case(name) || n.long_name == name) else {
        let have: Vec<&str> = project.notes().map(|n| n.name.as_str()).collect();
        let have = if have.is_empty() { "none".to_string() } else { have.join(", ") };
        bail!("no Notes window named '{name}' in the project (its Notes windows: {have})");
    };
    let used = argos_core::report::first_book(&notes.text);
    let book = match book {
        Some(b) => {
            // The report's links must name the book, letter case ignored, or nothing would be re-pointed (T583).
            if !notes.text.to_lowercase().contains(&format!("[{}]", b.to_lowercase())) {
                let links = used.map_or_else(|| "no book".to_string(), |u| format!("[{u}]"));
                bail!("the report has no link to [{b}]: its links name {links} (check --report-book)");
            }
            b.to_string()
        }
        None => used.context("the report names no book; give --report-book")?,
    };
    Ok((notes.text.clone(), book))
}

/// The workbook template of `--template`: a file (a path, or a name that is a file in the current
/// folder), else the saved template of that name in the template folder, as `argos plot -t` finds it.
fn batch_template(a: &BatchArgs) -> Result<argos_core::BookTemplate> {
    use argos_io::user_templates::{self, TemplateError};
    // A file of that name wins; a folder of that name does not hide the saved template (T238).
    if a.template.is_file() || a.template.components().count() > 1 {
        return user_templates::load_book_file(&a.template)
            .with_context(|| format!("could not read the workbook template '{}'", a.template.display()));
    }
    let name = a.template.to_string_lossy().into_owned();
    let dir = argos_ops::plot::templates_dir(a.templates_dir.as_deref())
        .context("there is no folder of saved templates; give --templates-dir")?;
    match user_templates::load_book(&dir, &name) {
        Ok(t) => Ok(t),
        Err(TemplateError::Unknown { available, .. }) => {
            let saved = if available.is_empty() { "none".to_string() } else { available.join(", ") };
            bail!("unknown template '{name}'; saved workbook templates: {saved} (or a template file path)")
        }
        Err(e) => Err(e.into()),
    }
}

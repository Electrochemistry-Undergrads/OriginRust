//! `argos analyze`: run an analysis tool on worksheet columns without a window.

use crate::args::*;
use crate::commands::{is_project, load_project, read_data_file, save_project, write_sheet};
use anyhow::Result;
use argos_core::Project;
use argos_core::analysis;
use argos_ops::analyze::{Outcome, Target};
use argos_ops::cli_analyze::{estimation_spec, job_from, power_spec};

/// A number with six significant digits, without trailing zeros.
pub(crate) fn short_number(v: f64) -> String {
    if v.is_nan() {
        return "--".to_string();
    }
    if v == 0.0 || !v.is_finite() {
        return format!("{v}");
    }
    let magnitude = v.abs().log10().floor() as i32;
    if !(-5..=8).contains(&magnitude) {
        return format!("{v:.5e}");
    }
    let text = format!("{:.*}", (5 - magnitude).max(0) as usize, v);
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text }
}

fn print_table(t: &analysis::ResultTable) {
    let headers: Vec<String> = t
        .headers
        .iter()
        .enumerate()
        .map(|(i, h)| match t.units.get(i).map(String::as_str) {
            Some(u) if !u.is_empty() => format!("{h} ({u})"),
            _ => h.clone(),
        })
        .collect();
    // Where the rows have different units (A and mA columns), each number carries its own unit.
    let mixed: Vec<bool> = (0..t.headers.len()).map(|c| t.mixed_units(c)).collect();
    let cells: Vec<Vec<String>> = t
        .rows
        .iter()
        .enumerate()
        .map(|(r, (_, v))| {
            v.iter()
                .enumerate()
                .map(|(c, x)| match t.unit(r, c) {
                    u if mixed[c] && !u.is_empty() => format!("{} {u}", short_number(*x)),
                    _ => t.date_text(c, *x).unwrap_or_else(|| short_number(*x)),
                })
                .collect()
        })
        .collect();
    let label_width = t.rows.iter().map(|(l, _)| l.chars().count()).max().unwrap_or(0).max(4);
    let widths: Vec<usize> = headers
        .iter()
        .enumerate()
        .map(|(i, h)| cells.iter().map(|r| r[i].chars().count()).max().unwrap_or(0).max(h.chars().count()))
        .collect();
    let mut line = format!("{:<label_width$}", "Data");
    for (h, w) in headers.iter().zip(&widths) {
        line.push_str(&format!("  {h:>w$}"));
    }
    println!("{line}");
    for ((label, _), row) in t.rows.iter().zip(&cells) {
        let mut line = format!("{label:<label_width$}");
        for (c, w) in row.iter().zip(&widths) {
            line.push_str(&format!("  {c:>w$}"));
        }
        println!("{line}");
    }
}

/// The fitted parameters of a multi-peak fit: input, peak, function, parameter, value and standard error (T800).
fn print_parameters(ws: &argos_core::Worksheet) {
    let rows = ws.columns.iter().map(|c| c.data.len()).max().unwrap_or(0);
    let cell = |c: &argos_core::Column, row: usize| match c.numeric() {
        Some(v) => v.get(row).filter(|v| v.is_finite()).map_or(String::new(), |v| short_number(*v)),
        None => c.shown_text(row),
    };
    println!();
    for row in 0..=rows {
        let line: Vec<String> = ws
            .columns
            .iter()
            .map(|c| {
                let width = (0..rows).map(|r| cell(c, r).len()).max().unwrap_or(0).max(c.long_name.len());
                let text = if row == 0 { c.long_name.clone() } else { cell(c, row - 1) };
                if c.numeric().is_some() { format!("{text:>width$}") } else { format!("{text:<width$}") }
            })
            .collect();
        println!("{}", line.join("  ").trim_end());
    }
    println!();
}

/// `analyze power` and `analyze estimation-size`: no data file, the table goes to the terminal (and `--export`).
fn planning(a: AnalyzeTool) -> Result<()> {
    let mut project = Project::new();
    let (report, export, save) = match &a {
        AnalyzeTool::Power(tool::Power { export, save, .. }) => {
            let (export, save) = (export.clone(), save.clone());
            (project.power_analysis(&power_spec(a)?)?, export, save)
        }
        AnalyzeTool::EstimationSize(tool::EstimationSize { export, save, .. }) => {
            let (export, save) = (export.clone(), save.clone());
            (project.sample_size_estimation(&estimation_spec(a)?)?, export, save)
        }
        _ => unreachable!("called for the planning tools only"),
    };
    let ws = &project.workbook(report.book).expect("just added").sheets[0];
    let titles: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
    let line = |cells: Vec<String>| {
        let cells: Vec<String> =
            cells.iter().zip(&titles).map(|(c, t)| format!("{c:>w$}", w = t.len().max(12))).collect();
        println!("{}", cells.join("  "));
    };
    line(titles.iter().map(|t| t.to_string()).collect());
    let columns: Vec<&[f64]> = ws.columns.iter().map(|c| c.numeric().unwrap_or(&[])).collect();
    for row in 0..columns[0].len() {
        line(columns.iter().map(|c| c.get(row).map_or(String::new(), |v| short_number(*v))).collect());
    }
    for note in &report.notes {
        println!("{note}");
    }
    if let Some(path) = export {
        write_sheet(ws, &path)?;
    }
    if let Some(path) = save {
        save_project(&project, &path)?;
    }
    Ok(())
}

/// `analyze acceptance`: no data file; the plan and its numbers go to the terminal (T369).
fn acceptance(a: AnalyzeTool) -> Result<()> {
    let AnalyzeTool::Acceptance(tool::Acceptance { aql, ltpd, alpha, beta, n, c, lot, exact, export, save }) = a else {
        unreachable!("called for the acceptance tool only");
    };
    let spec = argos_core::analysis::AcceptanceSpec { aql, ltpd, alpha, beta, plan: n.zip(c), lot, exact_lot: exact };
    let mut project = Project::made_now();
    let report = project.acceptance_sampling(&spec)?;
    let book = project.workbook(report.book).expect("just added");
    let plan = &book.sheets[0];
    let values = plan.columns[1].numeric().unwrap_or(&[]);
    for (i, v) in values.iter().enumerate() {
        println!("{:<28}  {}", plan.columns[0].shown_text(i), short_number(*v));
    }
    // The plan and AOQL lines are in the window's notes too; the terminal adds only the exact note, with --exact.
    for note in report.notes.iter().filter(|n| exact && n.starts_with("Exact")) {
        println!("{note}");
    }
    if let Some(path) = export {
        write_sheet(&book.sheets[1], &path)?;
    }
    if let Some(path) = save {
        save_project(&project, &path)?;
    }
    Ok(())
}

pub fn analyze(a: AnalyzeArgs) -> Result<()> {
    if matches!(a.tool, AnalyzeTool::Power(_) | AnalyzeTool::EstimationSize(_)) {
        return planning(a.tool);
    }
    if matches!(a.tool, AnalyzeTool::Acceptance(_)) {
        return acceptance(a.tool);
    }
    if let AnalyzeTool::Append(append) = &a.tool {
        return append_sheets(append);
    }
    let plot = argos_ops::cli_analyze::comparison_plot_request(&a.tool)?;
    let (target, job) = job_from(a.tool)?;
    let mut project = if is_project(&target.input) {
        load_project(&target.input)?
    } else {
        let mut p = Project::made_now();
        p.adopt_workbook(read_data_file(&target.input, &crate::commands::read_settings(&target.read)?)?.workbook);
        p
    };
    let spec = Target {
        y: target.y.clone(),
        book: target.book.clone(),
        sheet: target.sheet.clone(),
        rows: target.rows.clone(),
        x_range: target.x_range.clone(),
        read: crate::commands::read_settings(&target.read)?,
    };
    let before = project.clone();
    let run = argos_ops::analyze::run_job(&mut project, &spec, job)?;
    // Mirrors, calculated columns, linked cells and cell formulas follow, as after an edit in the window.
    project.follow_edit(&before);
    for w in &run.load_warnings {
        eprintln!("note: {w}");
    }
    crate::commands::remember_foreign(&run.foreign_inputs);
    match &run.outcome {
        Outcome::Report(report) => {
            if let Some(t) = &report.table {
                print_table(t);
            }
            let sheets = &project.workbook(report.book).expect("picked above").sheets;
            let parameters = |i: &&usize| sheets[**i].name.starts_with("Peak_Parameters");
            for i in report.more_sheets.iter().filter(parameters) {
                print_parameters(&sheets[*i]);
            }
            for note in &report.notes {
                println!("{note}");
            }
            println!("{}", report.message);
        }
        Outcome::Sorted { by } => println!("sorted by column {by}"),
        Outcome::Pivoted { sheet_name, rows, columns } => {
            println!("pivot table in sheet {sheet_name}: {rows} rows, {columns} columns")
        }
        Outcome::Filtered { kept, before, sheet_name } => {
            println!("kept {kept} of {before} rows in sheet {sheet_name}")
        }
        Outcome::Appended { sheet_name, rows, columns, notes } => {
            for note in notes {
                println!("note: {note}");
            }
            println!("appended into sheet {sheet_name}: {rows} rows, {columns} columns")
        }
    }
    if let Some(request) = &plot {
        let graph = argos_ops::analyze::write_comparison_plot(&mut project, &run, request)?;
        let (name, what) =
            project.graph(graph).map_or_else(Default::default, |g| (g.name.clone(), g.long_name.to_lowercase()));
        println!("{what} {name} written to {}", request.path.display());
    }
    if let Some(path) = &target.export {
        write_sheet(&project.workbook(run.book).expect("picked above").sheets[run.result_sheet], path)?;
    }
    if let Some(path) = &target.save {
        save_project(&project, path)?;
    }
    Ok(())
}

/// `analyze append` (T846): several sheets of a project become one new sheet. The sheets are the project's,
/// so a data file is refused.
fn append_sheets(a: &argos_ops::args::tool::Append) -> Result<()> {
    let (book, job) = argos_ops::cli_analyze::append_job(a)?;
    let mut project = if is_project(&a.input) {
        load_project(&a.input)?
    } else {
        let mut p = Project::made_now();
        p.adopt_workbook(read_data_file(&a.input, &argos_ops::read::ReadSettings::default())?.workbook);
        p
    };
    let before = project.clone();
    let target = Target { book, ..Target::default() };
    let run = argos_ops::analyze::run_job(&mut project, &target, job)?;
    project.follow_edit(&before);
    let Outcome::Appended { sheet_name, rows, columns, notes } = &run.outcome else {
        anyhow::bail!("append gave no result");
    };
    for note in notes {
        println!("note: {note}");
    }
    println!("appended into sheet {sheet_name}: {rows} rows, {columns} columns");
    if let Some(path) = &a.export {
        write_sheet(&project.workbook(run.book).expect("picked above").sheets[run.result_sheet], path)?;
    }
    if let Some(path) = &a.save {
        save_project(&project, path)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_print_with_six_significant_digits() {
        assert_eq!(short_number(20.0), "20");
        assert_eq!(short_number(0.000123456789), "0.000123457");
        assert_eq!(short_number(-1234.5678), "-1234.57");
        assert_eq!(short_number(1.5e-9), "1.50000e-9");
        assert_eq!(short_number(2.5e12), "2.50000e12");
        assert_eq!(short_number(0.0), "0");
        assert_eq!(short_number(f64::NAN), "--");
        assert_eq!(short_number(123456789.0), "123456789");
    }
}

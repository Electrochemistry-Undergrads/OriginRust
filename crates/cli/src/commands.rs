//! What each subcommand does: read the flags, call `argos-ops` and print what it reports.

use crate::args::*;
use anyhow::{Result, bail};
use argos_core::template::Template;
use argos_core::{Project, WindowId};
use argos_io::Imported;
use argos_ops::cli_plot::{plot_spec, style_spec};
use argos_ops::import::{ImportLayout as OpsLayout, ImportRequest};
use argos_ops::render::{ExportSettings, MarginSettings};
use argos_ops::{DataFormat, ReadSettings, ThousandsSetting};
use std::path::{Path, PathBuf};

pub use argos_ops::pick::{pick_book, pick_sheet, require_positive};

pub fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Command::Info(a) => info(a),
        Command::Import(a) => import(a),
        Command::Plot(a) => plot(*a),
        Command::Export(a) => export(*a),
        Command::Print(a) => print(a),
        Command::ExportData(a) => export_data(a),
        Command::Analyze(a) => crate::analyze::analyze(a),
        Command::Fit(a) => crate::fit::fit(*a),
        Command::Simulate(a) => crate::simulate::simulate(a),
        Command::SimulateSurface(a) => crate::simulate_surface::simulate_surface(a),
        Command::FitImplicit(a) => crate::fit_datasets::fit_implicit(a),
        Command::CompareDatasets(a) => crate::fit_datasets::compare_datasets(a),
        Command::MergeGraphs(a) => crate::merge::merge_graphs(a),
        Command::Matrix(a) => crate::matrix::matrix(a),
        Command::Batch(a) => crate::batch::batch(a),
    }
}

pub(crate) fn is_project(path: &Path) -> bool {
    argos_ops::session::is_project(path)
}

/// Origin files this run read as a project (Argos reads only part of them).
static FOREIGN_INPUTS: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(Vec::new());

pub(crate) fn remember_foreign(paths: &[PathBuf]) {
    FOREIGN_INPUTS.lock().unwrap_or_else(|e| e.into_inner()).extend(paths.iter().cloned());
}

/// Opens a `.argos` project or imports an Origin `.opj` project.
pub(crate) fn load_project(path: &Path) -> Result<Project> {
    let opened = argos_ops::session::load_project(path)?;
    for w in &opened.warnings {
        eprintln!("note: {w}");
    }
    if opened.foreign {
        remember_foreign(&[path.to_path_buf()]);
    }
    Ok(opened.project)
}

/// The ids of the options given on the command line (not filled from a default), set once by `main`.
static EXPLICIT: std::sync::OnceLock<std::collections::HashSet<String>> = std::sync::OnceLock::new();

pub(crate) fn set_explicit(ids: std::collections::HashSet<String>) {
    let _ = EXPLICIT.set(ids);
}

fn is_explicit(id: &str) -> bool {
    EXPLICIT.get().is_some_and(|ids| ids.contains(id))
}

/// The import options of the command line as the library takes them. With `--theme` or
/// `--last-used` the saved settings come first and the options given on the command line win.
pub(crate) fn read_settings(r: &ReadOptions) -> Result<ReadSettings> {
    themed_read_settings(r).map(|(settings, _)| settings)
}

/// [`read_settings`] and whether the theme ticks "partial import except the first file".
pub(crate) fn themed_read_settings(r: &ReadOptions) -> Result<(ReadSettings, bool)> {
    let flags = flag_settings(r);
    let Some(entry) = argos_ops::themes::entry(r.theme.as_deref(), r.last_used) else {
        return Ok((flags, false));
    };
    let dir = argos_ops::themes::themes_dir(r.themes_dir.as_deref())?;
    let themed = argos_ops::themes::load(&dir, &entry)?;
    Ok((argos_ops::themes::merge(&themed.read, &flags, &is_explicit), themed.partial_except_first))
}

/// The options as the flags alone give them.
fn flag_settings(r: &ReadOptions) -> ReadSettings {
    ReadSettings {
        format: match r.format {
            Format::Auto => DataFormat::Auto,
            Format::Chi => DataFormat::Chi,
            Format::Ascii => DataFormat::Ascii,
        },
        no_split_scans: r.no_split_scans,
        no_milliamp: r.no_milliamp,
        no_charge: r.no_charge,
        invert_current: r.invert_current,
        no_split_segments: r.no_split_segments,
        keep_file_times: r.keep_file_times,
        delimiter: r.delimiter.clone(),
        delimiter_chars: r.delimiter_chars.clone(),
        combine_delimiters: r.combine_delimiters,
        fixed_width: r.fixed_width.clone(),
        header_lines: r.header_lines,
        first_row: r.first_row,
        last_row: r.last_row,
        read_rows: r.read_rows,
        skip_rows: r.skip_rows,
        first_column: r.first_column,
        last_column: r.last_column,
        read_columns: r.read_columns,
        skip_columns: r.skip_columns,
        decimal_comma: r.decimal_comma,
        dates_as_text: r.dates_as_text,
        day_first: r.day_first,
        thousands: match r.thousands {
            ThousandsArg::Auto => ThousandsSetting::Auto,
            ThousandsArg::None => ThousandsSetting::None,
            ThousandsArg::Comma => ThousandsSetting::Comma,
            ThousandsArg::Dot => ThousandsSetting::Dot,
            ThousandsArg::Space => ThousandsSetting::Space,
            ThousandsArg::Apostrophe => ThousandsSetting::Apostrophe,
        },
        long_name_line: r.long_name_line,
        units_line: r.units_line,
        comments_line: r.comments_line,
        comments_to: r.comments_to,
        param_lines: r.param_lines.clone(),
        short_name_line: r.short_name_line,
        no_rename_columns: r.no_rename_columns,
        no_rename_sheet: r.no_rename_sheet,
        no_rename_book: r.no_rename_book,
        sheet_name_range: r.sheet_name_range.unwrap_or((1, 0)),
        book_name_range: r.book_name_range.unwrap_or((1, 0)),
        blocks_as_sheets: r.blocks_as_sheets,
        keep_leading_zeros: r.keep_leading_zeros,
        non_numeric: match r.non_numeric {
            NonNumericArg::Text => argos_io::ascii::NonNumeric::ReadAsText,
            NonNumericArg::Stop => argos_io::ascii::NonNumeric::Stop,
            NonNumericArg::NewSheet => argos_io::ascii::NonNumeric::NewSheet,
            NonNumericArg::NewColumns => argos_io::ascii::NonNumeric::NewColumns,
        },
        sparklines: match r.sparklines {
            SparklinesArg::No => argos_io::ascii::AddSparklines::No,
            SparklinesArg::Yes => argos_io::ascii::AddSparklines::Yes,
            SparklinesArg::Auto => argos_io::ascii::AddSparklines::Auto,
        },
        sheets: r.sheets.clone(),
        hidden_sheets: r.hidden_sheets,
        skip_hidden_sheets: r.skip_hidden_sheets,
        no_cell_formats: r.no_cell_formats,
        pages: r.pages.clone().unwrap_or_default(),
        ..ReadSettings::default()
    }
}

pub(crate) fn read_data_file(path: &Path, r: &ReadSettings) -> Result<Imported> {
    let imported = argos_ops::read::read_data_file(path, r)?;
    for w in &imported.warnings {
        eprintln!("warning: {w}");
    }
    Ok(imported)
}

fn describe(project: &Project) {
    let summary = argos_ops::info::summarize(project);
    for &(is_book, i) in &summary.order {
        if is_book {
            let b = &summary.workbooks[i];
            println!("workbook {}", b.title);
            for s in &b.sheets {
                println!("  sheet {} ({} columns, {} rows)", s.name, s.columns.len(), s.rows);
                for c in &s.columns {
                    let kind = if c.kind.is_empty() { String::new() } else { format!(" {}", c.kind) };
                    println!("    {:<4} {:<5} {:>8} rows{}  {}", c.short_name, c.designation, c.rows, kind, c.label);
                }
            }
        } else {
            let g = &summary.graphs[i];
            println!(
                "graph {} ({} layer(s), {} plot(s), {:.2} x {:.2} in)",
                g.title, g.layers, g.plots, g.width_in, g.height_in
            );
        }
    }
    for m in &summary.matrices {
        println!("matrix book {}", m.title);
        for s in &m.sheets {
            println!(
                "  sheet {} ({} columns x {} rows, x {} to {}, y {} to {})",
                s.name, s.cols, s.rows, s.x_from, s.x_to, s.y_from, s.y_to
            );
        }
    }
}

fn info(a: InfoArgs) -> Result<()> {
    if is_project(&a.path) {
        describe(&load_project(&a.path)?);
        return Ok(());
    }
    let imported = read_data_file(&a.path, &read_settings(&a.read)?)?;
    println!("format: {}", imported.format);
    println!("suggested template: {}", imported.suggested_template.name());
    for (k, v) in &imported.meta {
        println!("  {k} = {v}");
    }
    let mut project = Project::made_now();
    project.adopt_workbook(imported.workbook);
    describe(&project);
    Ok(())
}

fn import(mut a: ImportArgs) -> Result<()> {
    a.output = argos_io::save::default_extension(&a.output);
    if a.files.iter().any(|f| f == &a.output) {
        bail!("the output '{}' is also one of the inputs", a.output.display());
    }
    let mut project = if a.append && a.output.exists() { load_project(&a.output)? } else { Project::made_now() };
    let (read, theme_partial) = themed_read_settings(&a.read)?;
    let request = ImportRequest {
        files: a.files.clone(),
        layout: match a.mode {
            ImportLayout::Books => OpsLayout::Books,
            ImportLayout::Sheets => OpsLayout::Sheets,
            ImportLayout::Columns => OpsLayout::Columns,
            ImportLayout::Rows => OpsLayout::Rows,
        },
        read,
        book_name: a.book_name.clone(),
        file_name_comments: a.file_name_comments,
        partial_except_first: a.partial_except_first || theme_partial,
        plot: a.plot,
    };
    let result = argos_ops::import::import_files(&mut project, &request)?;
    for w in &result.project_warnings {
        eprintln!("note: {w}");
    }
    remember_foreign(&result.foreign_inputs);
    for note in &result.notes {
        println!("{note}");
    }
    for item in &result.items {
        for w in &item.warnings {
            eprintln!("warning: {}: {w}", item.file.display());
        }
        println!("imported {} into {}", item.file.display(), item.book);
    }
    for e in &result.errors {
        eprintln!("error: {e}");
    }
    if result.items.is_empty() && result.data_files > 0 {
        bail!("none of the {} file(s) could be imported", result.data_files);
    }
    save_project(&project, &a.output)?;
    if !result.errors.is_empty() {
        bail!("{} file(s) could not be imported (the others were saved)", result.errors.len());
    }
    Ok(())
}

/// Saves the project (see [`argos_ops::session::save_project`]) and says what was written. When the
/// Origin writer refuses the project only the companion is written, and that is an error because
/// the file asked for does not exist.
pub(crate) fn save_project(project: &Project, path: &Path) -> Result<()> {
    // Saving over the Origin file this run read would replace it with a partial rewrite: keep a copy.
    let target = argos_io::save::default_extension(path);
    let over_input = {
        let inputs = FOREIGN_INPUTS.lock().unwrap_or_else(|e| e.into_inner());
        inputs.iter().any(|i| argos_ops::session::same_file(i, &target))
    };
    let report = argos_ops::session::save_project(project, path, over_input)?;
    if let Some(b) = &report.backup {
        println!("kept the original Origin file as {}", b.display());
    }
    report_save(&report)
}

fn report_save(report: &argos_ops::SaveReport) -> Result<()> {
    if let Some(reason) = &report.refusal {
        let companion = report.companion.as_ref().map(|c| c.display().to_string()).unwrap_or_default();
        println!("saved {companion} (the whole project)");
        bail!(
            "'{}' was not written because Origin cannot store the project: {reason}. Rename as it says and save again; the project is safe in '{companion}'",
            report.path.display()
        );
    }
    println!("saved {}", report.path.display());
    if let Some(c) = &report.companion {
        println!("saved {} (the whole project; the .opj cannot hold everything)", c.display());
        for w in &report.warnings {
            eprintln!("warning: only {} holds: {w}", c.display());
        }
    }
    if let Some(c) = &report.companion_removed {
        println!("removed {} (nothing is lost in the .opj any more)", c.display());
    }
    Ok(())
}

fn export_settings(dpi: f64, width: &Option<String>, height: &Option<String>, m: &MarginArgs) -> ExportSettings {
    ExportSettings {
        dpi,
        image_width: width.clone(),
        image_height: height.clone(),
        margin: MarginSettings { margin: m.margin.clone(), border_width: m.border_width },
    }
}

fn plot(a: PlotArgs) -> Result<()> {
    require_positive("--dpi", Some(a.dpi))?;
    let first = &a.inputs[0];
    if a.inputs.len() > 1 && a.inputs.iter().any(|p| is_project(p)) {
        bail!("a project cannot be combined with other inputs; give one project, or one or more data files");
    }
    let spec = plot_spec(&a);
    spec.validate()?;
    let read = read_settings(&a.read)?;
    let (mut project, suggested) = if is_project(first) {
        (load_project(first)?, Template::Line)
    } else {
        let mut p = Project::made_now();
        let mut template = Template::Line;
        for (i, input) in a.inputs.iter().enumerate() {
            let imported = read_data_file(input, &read)?;
            if i == 0 {
                template = imported.suggested_template;
            }
            p.adopt_workbook(imported.workbook);
        }
        (p, template)
    };
    let graph = argos_ops::plot::build_graph(&mut project, &spec, suggested)?;
    let settings = export_settings(a.dpi, &a.image_width, &a.image_height, &a.margin);
    argos_ops::render::write_graph(&project, graph, &a.output, &settings)?;
    println!("wrote {}", a.output.display());
    if let Some(path) = &a.save {
        save_project(&project, path)?;
    }
    Ok(())
}

fn is_opj(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("opj"))
}

/// Writes the whole project (or the data file as a one-workbook project) as an Origin project.
fn export_opj(a: &ExportArgs) -> Result<()> {
    if !a.graph.is_empty() || a.all_graphs {
        bail!("--graph and --all-graphs are for figures; an .opj output holds the whole project");
    }
    if let (Ok(input), Ok(output)) = (std::fs::canonicalize(&a.project), std::fs::canonicalize(&a.output))
        && input == output
    {
        bail!("the output '{}' is also the input", a.output.display());
    }
    let project = if is_project(&a.project) {
        load_project(&a.project)?
    } else {
        let mut p = Project::made_now();
        p.adopt_workbook(read_data_file(&a.project, &read_settings(&a.read)?)?.workbook);
        p
    };
    save_project(&project, &a.output)
}

fn xlsx_request(x: &XlsxArgs) -> argos_ops::tabular::XlsxRequest {
    argos_ops::tabular::XlsxRequest {
        all_sheets: x.all_sheets,
        no_long_names: x.no_long_names,
        no_units: x.no_units,
        no_comments: x.no_comments,
        short_names: x.short_names,
    }
}

/// Writes a workbook of the project as an Excel file and says so.
fn write_xlsx(project: &Project, book: Option<&str>, sheet: Option<&str>, x: &XlsxArgs, output: &Path) -> Result<()> {
    let book = pick_book(project, book)?;
    let outcome = argos_ops::tabular::write_xlsx(project, book, sheet, &xlsx_request(x), output)?;
    for w in &outcome.warnings {
        eprintln!("warning: {w}");
    }
    println!(
        "wrote {} ({} sheet(s): {})",
        outcome.path.display(),
        outcome.sheet_names.len(),
        outcome.sheet_names.join(", ")
    );
    Ok(())
}

/// Writes one workbook of the project (or the data file as a one-workbook project) as `.xlsx`.
fn export_xlsx(a: &ExportArgs) -> Result<()> {
    if !a.graph.is_empty() || a.all_graphs {
        bail!("--graph and --all-graphs are for figures; an .xlsx output holds a workbook (see --book and --sheet)");
    }
    if let (Ok(input), Ok(output)) = (std::fs::canonicalize(&a.project), std::fs::canonicalize(&a.output))
        && input == output
    {
        bail!("the output '{}' is also the input", a.output.display());
    }
    let project = if is_project(&a.project) {
        load_project(&a.project)?
    } else {
        let mut p = Project::made_now();
        p.adopt_workbook(read_data_file(&a.project, &read_settings(&a.read)?)?.workbook);
        p
    };
    write_xlsx(&project, a.book.as_deref(), a.sheet.as_deref(), &a.xlsx, &a.output)
}

fn print(a: PrintArgs) -> Result<()> {
    if !is_project(&a.project) {
        bail!("'{}' is not a project; print needs a .argos, .opj or .opju project with a graph", a.project.display());
    }
    let project = load_project(&a.project)?;
    let graphs = pick_graphs(&project, &a.graph, a.all_graphs)?;
    if let Some(path) = &a.output {
        use std::io::Write;
        if !is_pdf(path) {
            bail!("the print output must have a .pdf extension");
        }
        // One graph keeps the one-page writer; several give one sheet each, in order.
        let pdf = match graphs.as_slice() {
            [graph] => argos_plot::render_print_pdf(&project, *graph)?,
            _ => argos_plot::render_print_multipage_pdf(&project, &graphs)?,
        };
        if argos_ops::session::same_file(&a.project, path) {
            bail!("the PDF output cannot overwrite the input project");
        }
        let directory = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or_else(|| Path::new("."));
        let mut temp = tempfile::Builder::new()
            .prefix(".argos-print-")
            .tempfile_in(directory)
            .map_err(|e| anyhow::anyhow!("cannot create PDF in '{}': {e}", directory.display()))?;
        temp.write_all(&pdf)?;
        temp.persist(path).map_err(|e| anyhow::anyhow!("cannot write '{}': {}", path.display(), e.error))?;
        println!("wrote {}", path.display());
    } else {
        // One print job per graph, each with its own paper orientation (Argos's choice). Every
        // graph is rendered first so a render error submits nothing.
        let pdfs = graphs.iter().map(|&g| argos_plot::render_print_pdf(&project, g)).collect::<Result<Vec<_>, _>>()?;
        for (pdf, &graph) in pdfs.iter().zip(&graphs) {
            submit_print(pdf, &project, graph, a.printer.as_deref())?;
        }
    }
    Ok(())
}

fn is_pdf(path: &Path) -> bool {
    path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

/// The graphs named by `--graph` (repeatable, in the order given, repeats kept) or every graph
/// in project order with `--all-graphs`; with neither, the only graph of the project.
fn pick_graphs(project: &Project, names: &[String], all: bool) -> Result<Vec<WindowId>> {
    if all {
        let graphs: Vec<WindowId> = project.graphs().map(|g| g.id).collect();
        if graphs.is_empty() {
            bail!("the project has no graph");
        }
        return Ok(graphs);
    }
    if names.is_empty() {
        return Ok(vec![argos_ops::pick::pick_graph(project, None)?]);
    }
    names.iter().map(|n| argos_ops::pick::pick_graph(project, Some(n))).collect()
}

#[cfg(not(windows))]
fn submit_print(pdf: &[u8], project: &Project, graph: WindowId, printer: Option<&str>) -> Result<()> {
    use argos_core::page_setup::{Orientation, Paper};
    use std::io::Write;
    let page = &project.graph(graph).expect("picked above").page;
    let setup = project.page_setup;
    let media = match setup.paper {
        Paper::Letter => "Letter",
        Paper::Legal => "Legal",
        Paper::Tabloid => "Tabloid",
        Paper::A3 => "A3",
        Paper::A4 => "A4",
        Paper::A5 => "A5",
    };
    let orientation = if setup.orientation_for(page.width_pt, page.height_pt) == Orientation::Landscape {
        "landscape"
    } else {
        "portrait"
    };
    let mut tmp = tempfile::Builder::new().prefix("argos-print-").suffix(".pdf").tempfile()?;
    tmp.write_all(pdf)?;
    tmp.flush()?;
    let mut cmd = std::process::Command::new("lp");
    if let Some(printer) = printer {
        cmd.arg("-d").arg(printer);
    }
    cmd.arg("-t").arg(&project.graph(graph).expect("picked above").name);
    let output = cmd
        .args([
            "-o",
            &format!("media={media}"),
            "-o",
            orientation,
            "-o",
            "print-scaling=none",
            "-o",
            "fit-to-page=Off",
            "--",
        ])
        .arg(tmp.path())
        .output()
        .map_err(|e| anyhow::anyhow!("could not start lp: {e}"))?;
    if !output.status.success() {
        let detail = String::from_utf8_lossy(&output.stderr);
        bail!("lp failed ({}): {}", output.status, detail.trim());
    }
    print!("{}", String::from_utf8_lossy(&output.stdout));
    Ok(())
}

#[cfg(windows)]
fn submit_print(_pdf: &[u8], _project: &Project, _graph: WindowId, _printer: Option<&str>) -> Result<()> {
    bail!("printer submission is not available on Windows; use --output to write a PDF")
}

fn export(a: ExportArgs) -> Result<()> {
    if is_opj(&a.output) {
        return export_opj(&a);
    }
    if argos_ops::tabular::is_xlsx_path(&a.output) {
        return export_xlsx(&a);
    }
    require_positive("--dpi", Some(a.dpi))?;
    if !is_project(&a.project) {
        bail!(
            "'{}' is not a project; figures are exported from a .argos or .opj project (use `argos plot` for a data file)",
            a.project.display()
        );
    }
    let pptx = argos_ops::render::is_pptx(&a.output);
    let docx = argos_ops::render::is_docx(&a.output);
    // A presentation or a Word document takes several graphs, as a PDF does.
    let pptx = pptx || docx;
    if a.graph.len() > 1 && !is_pdf(&a.output) && !pptx {
        bail!(multipage_needs_pdf(a.graph.len(), &a.output));
    }
    let mut project = load_project(&a.project)?;
    let graphs = pick_graphs(&project, &a.graph, a.all_graphs)?;
    if graphs.len() > 1 && !is_pdf(&a.output) && !pptx {
        bail!(multipage_needs_pdf(graphs.len(), &a.output));
    }
    let style = style_spec(&a.style);
    let mut styled: Vec<WindowId> = Vec::new();
    for &graph in &graphs {
        // A graph named twice is styled once, so --label and --draw are not added twice.
        if !styled.contains(&graph) {
            argos_ops::plot_windrose::refuse_for_export(&style)?;
            argos_ops::plot_kde2d::restyle_for_export(&mut project, graph, &style)?;
            argos_ops::plot::apply_style(&mut project, graph, &style, false)?;
            styled.push(graph);
        }
    }
    let settings = export_settings(a.dpi, &a.image_width, &a.image_height, &a.margin);
    if docx {
        // Send Graphs to Word (T242): one graph per page.
        argos_ops::render::write_graphs_docx(&project, &graphs, &a.output, &settings)?;
        println!("wrote {} ({} pages)", a.output.display(), graphs.len());
        return Ok(());
    }
    if pptx {
        // Send Graphs to PowerPoint (T232): one slide per graph.
        argos_ops::render::write_graphs_pptx(&project, &graphs, &a.output, &settings)?;
        println!("wrote {} ({} slides)", a.output.display(), graphs.len());
        return Ok(());
    }
    match graphs.as_slice() {
        [graph] => {
            argos_ops::render::write_graph(&project, *graph, &a.output, &settings)?;
            println!("wrote {}", a.output.display());
        }
        _ => {
            argos_ops::render::write_graphs_pdf(&project, &graphs, &a.output, &settings)?;
            println!("wrote {} ({} pages)", a.output.display(), graphs.len());
        }
    }
    Ok(())
}

/// The refusal for several graphs with an output that cannot hold pages.
fn multipage_needs_pdf(count: usize, output: &Path) -> String {
    format!(
        "{count} graphs go into one multi-page PDF, but '{}' is not a .pdf file; use a .pdf output (for example out.pdf) or export one --graph at a time",
        output.display()
    )
}

fn export_data(a: ExportDataArgs) -> Result<()> {
    let project = load_project(&a.project)?;
    let book = pick_book(&project, a.book.as_deref())?;
    if argos_ops::tabular::is_xlsx_path(&a.output) {
        return write_xlsx(&project, a.book.as_deref(), a.sheet.as_deref(), &a.xlsx, &a.output);
    }
    let sheet = pick_sheet(&project, book, a.sheet.as_deref())?;
    let ws = &project.workbook(book).expect("picked above").sheets[sheet];
    write_sheet(ws, &a.output)
}

/// Writes a sheet as delimited text and says so.
pub(crate) fn write_sheet(ws: &argos_core::Worksheet, path: &Path) -> Result<()> {
    argos_ops::tabular::write_sheet(ws, path)?;
    println!("wrote {}", path.display());
    Ok(())
}

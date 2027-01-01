//! File input and output of the application: instrument files (CH
//! Instruments text and binary, delimited text), text export, and the project file.
//!
//! Importers return plain [`argos_core::Workbook`] values with placeholder
//! identifiers; hand them to `Project::adopt_workbook` to give them real ones.

pub mod abf;
pub mod ascii;
pub mod batch;
pub mod bin2d;
pub mod cdf;
pub mod cfb;
pub mod chi;
pub mod chi_bin;
mod column_selection;
pub mod docx;
pub mod edf;
mod error;
pub mod excel;
pub mod export;
pub mod famos;
pub mod graph_themes;
pub mod hdf5;
pub mod heka;
pub mod igor;
pub mod image_import;
pub mod import_filters;
pub mod import_menu;
pub mod isf;
pub mod ivium;
pub mod jcamp;
pub mod jnb;
pub mod kgraph;
pub mod matlab;
pub mod mdf;
pub mod mzxml;
pub mod netcdf;
mod netcdf4;
pub mod opj;
pub mod opju;
pub mod opus;
pub mod pdf_tables;
pub mod peak_themes;
pub mod pptx;
pub mod project_file;
pub mod pzfx;
pub mod recent;
pub mod recovery;
pub mod rpc3;
pub mod safety_copies;
pub mod sas;
pub mod sav;
pub mod save;
pub mod sie;
pub mod spc;
pub mod spe;
pub mod tdms;
mod text;
pub mod themes;
pub mod user_templates;
pub mod vamas;
pub mod wav;
pub mod window_file;

pub use column_selection::apply_import_column_selection;
pub use error::IoError;
pub use excel::{is_excel_file, is_excel_workbook};
pub use text::{decode_text, read_text_file};

use argos_core::Workbook;
use argos_core::template::Template;
use argos_core::worksheet::ImportSource;
use std::path::{Path, PathBuf};

/// A project read by [`open_project`].
#[derive(Clone, Debug)]
pub struct OpenedProject {
    pub project: argos_core::Project,
    /// True when the file is in another program's format (an Origin `.opj`
    /// project) and no companion was used. Such a project is not saved back to
    /// that file by itself; the user saves it under a name of their choice.
    pub foreign: bool,
    /// The file a plain Save should write: the file itself for a `.argos` project, the `.opj` for
    /// a companion, `None` for a foreign project.
    pub save_path: Option<std::path::PathBuf>,
    /// True when the companion `x.opj.argos` was opened instead of `x.opj`.
    pub companion_used: bool,
    /// Things that were skipped or need a look.
    pub warnings: Vec<String>,
}

/// True for files that [`open_project`] reads: `.argos`, `.opj` and `.opju`.
/// A `.argos` file that is a window file (File > Save Window As) or a user template is not a project: see
/// [`window_file::is_window_file`] and [`user_templates::is_template_file`].
pub fn is_project_file(path: &Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
    if ext.eq_ignore_ascii_case(project_file::EXTENSION) {
        return !window_file::is_window_file(path) && !user_templates::is_template_file(path);
    }
    ext.eq_ignore_ascii_case("opj") || ext.eq_ignore_ascii_case("opju")
}

fn modified(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// Opens an Argos project (`.argos`) or imports an Origin project (`.opj`, `.opju`).
///
/// For `x.opj` with a companion `x.opj.argos` that Argos wrote beside it: the companion (the whole
/// project) is opened when it is at least as new as the `.opj`; when the `.opj` is newer, it was
/// changed in Origin, so the `.opj` is read and a warning says the companion was not used.
pub fn open_project(path: &Path) -> Result<OpenedProject, IoError> {
    if path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("opju")) {
        return Ok(foreign_project(opju::read_opju(path)?, "Unicode project", Vec::new()));
    }
    let is_opj = path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("opj"));
    if is_opj {
        let companion = save::companion_path(path);
        let mut extra = Vec::new();
        if companion.exists() && project_file::is_companion(&companion) {
            let newer_or_same = match (modified(&companion), modified(path)) {
                (Some(c), Some(o)) => c >= o,
                _ => false,
            };
            if newer_or_same {
                match project_file::load(&companion) {
                    Ok(project) => {
                        return Ok(OpenedProject {
                            project,
                            foreign: false,
                            save_path: Some(path.to_path_buf()),
                            companion_used: true,
                            warnings: vec![format!(
                                "Opened {} (the whole project, with graphs) instead of {}, because it is at least as new.",
                                companion.display(),
                                path.display()
                            )],
                        });
                    }
                    Err(e) => extra.push(format!(
                        "The companion {} could not be read ({e}); the .opj was opened instead.",
                        companion.display()
                    )),
                }
            } else {
                extra.push(format!(
                    "{} is older than {} (which was changed after Argos saved it, for example in Origin), so it was not used. Graphs that only the companion held are not in this project.",
                    companion.display(),
                    path.display()
                ));
            }
        }
        Ok(foreign_project(opj::read_opj(path)?, "project", extra))
    } else {
        // A companion opened by name still saves to the .opj it belongs to.
        let save_path = if project_file::is_companion(path) { save::companion_target(path) } else { None };
        let save_path = save_path.or_else(|| Some(path.to_path_buf()));
        let mut project = project_file::load(path)?;
        let mut warnings = Vec::new();
        read_skipped_books(&mut project, &mut warnings);
        // T639: a mirror of a book read again just now takes its values too.
        project.refill_mirrors();
        Ok(OpenedProject { project, foreign: false, save_path, companion_used: false, warnings })
    }
}

/// The project of an Origin file, with what the reader noted and, behind the first line, `extra`.
fn foreign_project(mut import: opj::OpjImport, kind: &str, extra: Vec<String>) -> OpenedProject {
    let mut warnings = vec![format!(
        "Imported from an Origin {} {kind}. Workbooks, matrices, Notes windows and basic graphs are read.",
        import.version
    )];
    warnings.extend(extra);
    warnings.append(&mut import.warnings);
    OpenedProject { project: import.into_project(), foreign: true, save_path: None, companion_used: false, warnings }
}

/// The importer that reads a book's source again (as Re-Import Directly does); `None` for one that cannot.
pub fn reimport_kind_of(source: &ImportSource) -> Option<ImportKind> {
    match source.importer.as_str() {
        "ascii" => Some(ImportKind::Ascii),
        "chi" => Some(ImportKind::Chi),
        "excel" | "pdf" | "vamas" => Some(ImportKind::Auto),
        _ => None,
    }
}

/// Books that keep their data out of the project file (T534) read their source again; a source that cannot be
/// read leaves the book empty, with a warning, and so is what the source no longer has.
pub fn read_skipped_books(project: &mut argos_core::Project, warnings: &mut Vec<String>) {
    let books: Vec<(argos_core::WindowId, String, ImportSource)> = project
        .workbooks()
        .filter(|b| b.skip_saving_data)
        .filter_map(|b| Some((b.id, b.name.clone(), b.source.clone()?)))
        .collect();
    let mut filled = Vec::new();
    for (book, name, source) in books {
        let path = std::path::PathBuf::from(&source.path);
        let read = reimport_kind_of(&source)
            .ok_or_else(|| format!("its importer \"{}\" cannot read it again", source.importer))
            .and_then(|kind| import_file_again(&path, kind, &source).map_err(|e| e.to_string()));
        match read.and_then(|fresh| project.fill_book_data(book, &fresh.workbook).map_err(|e| e.to_string())) {
            Ok(report) => {
                filled.push(book);
                // A sheet left unticked in the Re-Import window is not read, and its data was not saved either.
                if !report.kept_sheets.is_empty() {
                    warnings.push(format!(
                        "{name} keeps its data out of the project file, and sheet(s) {} are not ticked for Re-Import; they are empty",
                        report.kept_sheets.join(", ")
                    ));
                }
                // The count of empty columns takes in those of the lost sheets.
                let lost = if !report.missing_sheets.is_empty() {
                    let sheets = report.missing_sheets.join(", ");
                    format!("sheet(s) {sheets}; {} column(s) are empty", report.emptied)
                } else if report.emptied > 0 {
                    format!("{} column(s); they are empty", report.emptied)
                } else {
                    continue;
                };
                warnings.push(format!(
                    "{name} keeps its data out of the project file, and its source {} no longer has {lost}",
                    path.display()
                ));
            }
            Err(e) => warnings.push(format!(
                "{name} keeps its data out of the project file, and its source {} could not be read ({e}); it is empty",
                path.display()
            )),
        }
    }
    if !filled.is_empty() {
        // T639, T821: what the project calculates from the values just read, and beside them, is not in the file either.
        project.refill_mirrors();
        project.settle_read_books(&filled);
    }
}

/// Which importer to use.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum ImportKind {
    /// Detect supported instrument and workbook formats by content or extension,
    /// including VAMAS XPS (.vms, .vamas); otherwise read delimited text.
    #[default]
    Auto,
    Chi,
    Ascii,
}

/// A file read by [`import_file`].
#[derive(Clone, Debug)]
pub struct Imported {
    /// The file that was read, as it was given (`workbook.source.path` is its text for display and
    /// loses bytes that are not valid text).
    pub path: PathBuf,
    /// The data; `workbook.source` records the file and importer.
    pub workbook: Workbook,
    /// `"chi"`, `"ascii"`, `"excel"`, `"prism"` (T447), `"rpc3"` (T517), `"jcamp"` (T646), `"wav"` (T647), `"spc"` (T648), `"netcdf"` (T649), `"edf"` (T650), `"isf"` (T651), `"igor"` (T652), `"matlab"` (T653), `"spe"` (T654), `"mzxml"` (T655), `"tdms"` (T656), `"opus"` (T657), `"spss"` (T659), `"famos"` (T660), `"kgraph"` (T661), `"mdf"` (T662), `"abf"` (T663), `"heka"` (T664), `"hdf5"` (T665), `"jnb"` (T668), `"sas"` (T669), `"cdf"` (T670), `"sie"` (T671), `"ivium"` (T741) or `"vamas"` (XPS).
    pub format: &'static str,
    /// The graph template that suits the data: cyclic voltammetry for a CHI
    /// CV file, a plain line plot otherwise.
    pub suggested_template: Template,
    /// Header facts of the file (CHI: technique, date, parameters).
    pub meta: Vec<(String, String)>,
    /// Things the user should look at.
    pub warnings: Vec<String>,
}

/// Reads a file with the chosen importer and options. An Excel workbook (`.xls`, `.xlsx`,
/// `.xlsm`, recognised by its first bytes as well as its name) is read with the default
/// [`excel::ExcelOptions`] when the kind is `Auto`; use [`import_file_with_excel`] to choose its
/// sheets and header rows.
pub fn import_file(
    path: &Path,
    kind: ImportKind,
    chi_opts: &chi::ChiOptions,
    ascii_opts: &ascii::AsciiOptions,
) -> Result<Imported, IoError> {
    import_file_with_excel(path, kind, chi_opts, ascii_opts, &excel::ExcelOptions::default())
}

/// Reads a replacement file with the settings saved by the workbook's importer.
/// Old sources without settings use the reader defaults.
pub fn import_file_again(path: &Path, kind: ImportKind, source: &ImportSource) -> Result<Imported, IoError> {
    // The pages chosen (T601), followed by the shared checkbox selection for every reader.
    let mut imported = if source.importer == "pdf"
        && let Some(options) = source.options.as_deref()
    {
        let saved: pdf_tables::PdfOptions = serde_json::from_str(options)
            .map_err(|e| IoError::InvalidOption(format!("saved pdf settings for '{}': {e}", source.path)))?;
        import_pdf(path, &saved)?
    } else if source.importer == "excel" && !source.imported.is_empty() && excel::is_excel_workbook(path) {
        import_excel_sheets_again(path, source)?
    } else {
        let (chi, ascii, excel) = saved_options(source)?;
        import_file_with_excel(path, kind, &chi, &ascii, &excel)?
    };
    let excluded = source.exclusions_for(&imported.workbook.sheets);
    apply_import_column_selection(&mut imported, &excluded)?;
    Ok(imported)
}

/// An Excel book read again (T98, Origin): the sheets of the last import, found by name, and no others. The
/// first one the file no longer has ends the list, so it and the ones after it are emptied by the re-import.
/// When that is the first of them nothing is read: the saved selection is never followed by position.
fn import_excel_sheets_again(path: &Path, source: &ImportSource) -> Result<Imported, IoError> {
    let (chi, ascii, mut options) = saved_options(source)?;
    let listed = excel::list_sheets(path)?;
    let recorded = || source.imported.iter().filter(|s| !s.skipped).map(|s| s.name.as_str());
    let wanted: Vec<&str> =
        recorded().take_while(|name| listed.iter().any(|l| l.name.eq_ignore_ascii_case(name))).collect();
    if wanted.is_empty() && recorded().next().is_some() {
        let mut workbook = argos_core::Workbook::new(argos_core::WindowId(0), "Book1");
        workbook.sheets.clear();
        workbook.source = Some(ImportSource { path: path.display().to_string(), ..source.clone() });
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook,
            format: "excel",
            suggested_template: Template::Line,
            meta: Vec::new(),
            warnings: Vec::new(),
        });
    }
    if !wanted.is_empty() {
        options.sheets = wanted.iter().map(|name| excel::SheetRef::Name((*name).to_string())).collect();
    }
    let mut imported = import_file_with_excel(path, ImportKind::Auto, &chi, &ascii, &options)?;
    // A sheet that is now empty was skipped by the reader: keep its place.
    let mut read = std::mem::take(&mut imported.workbook.sheets);
    for name in &wanted {
        let at = read.iter().position(|s| s.name.eq_ignore_ascii_case(name));
        let sheet = match at {
            Some(k) => read.remove(k),
            None => argos_core::Worksheet::new(*name),
        };
        imported.workbook.sheets.push(sheet);
    }
    imported.workbook.sheets.append(&mut read);
    // The saved settings stay as they were, not narrowed to this read's names.
    if let Some(s) = imported.workbook.source.as_mut() {
        s.options.clone_from(&source.options);
    }
    Ok(imported)
}

/// An Excel file read with the sheets ticked in the Re-Import window (T98): the reader leaves out a sheet that
/// is empty now, so a ticked sheet of the book (`recorded`) is given back empty, for the re-import to empty it.
pub fn keep_empty_ticked_sheets(
    fresh: &mut argos_core::Workbook,
    recorded: &[argos_core::worksheet::ImportedSheet],
) -> Result<(), IoError> {
    let Some(source) = &fresh.source else { return Ok(()) };
    let (_, _, options) = saved_options(source)?;
    let listed = excel::list_sheets(Path::new(&source.path))?;
    for entry in recorded {
        let ticked = listed.iter().any(|l| {
            l.name.eq_ignore_ascii_case(&entry.name)
                && (options.sheets.contains(&excel::SheetRef::Index(l.index))
                    || options.sheets.contains(&excel::SheetRef::Name(l.name.clone())))
        });
        if ticked && !fresh.sheets.iter().any(|s| s.name.eq_ignore_ascii_case(&entry.name)) {
            fresh.sheets.push(argos_core::Worksheet::new(entry.name.clone()));
        }
    }
    Ok(())
}

/// The reader settings saved with an imported book's source (T98): those of its importer, the defaults for the
/// others and for a source saved without settings.
pub fn saved_options(
    source: &ImportSource,
) -> Result<(chi::ChiOptions, ascii::AsciiOptions, excel::ExcelOptions), IoError> {
    let (mut chi, mut ascii, mut excel) =
        (chi::ChiOptions::default(), ascii::AsciiOptions::default(), excel::ExcelOptions::default());
    if let Some(options) = source.options.as_deref() {
        match source.importer.as_str() {
            "chi" => serde_json::from_str(options).map(|saved| chi = saved),
            "ascii" => serde_json::from_str(options).map(|saved| ascii = saved),
            "excel" => serde_json::from_str(options).map(|saved| excel = saved),
            // A PDF's pages (T601) are read in `import_file_again`.
            _ => Ok(()),
        }
        .map_err(|e| {
            IoError::InvalidOption(format!("saved {} settings for '{}': {e}", source.importer, source.path))
        })?;
    }
    Ok((chi, ascii, excel))
}

/// The data subset a book's source reads, in words, for File > Import > Data Connector... (T625): the rows and
/// columns of a text file, the sheets (and rows and columns) of an Excel workbook, the pages of a PDF; "The whole
/// file" when nothing narrows it. Saved settings that cannot be read say so.
pub fn describe_subset(source: &ImportSource) -> Vec<String> {
    fn selection(what: &str, s: &ascii::ImportSelection) -> Option<String> {
        if *s == ascii::ImportSelection::default() {
            return None;
        }
        let range = match (s.first, s.last) {
            (f, 0) => format!("{what} {f} to the end"),
            (f, l) => format!("{what} {f} to {l}"),
        };
        Some(if s.skip > 0 { format!("{range}, {} read then {} skipped", s.read, s.skip) } else { range })
    }
    let mut out = Vec::new();
    match source.importer.as_str() {
        "pdf" => {
            let pages = source
                .options
                .as_deref()
                .and_then(|o| serde_json::from_str::<pdf_tables::PdfOptions>(o).ok())
                .map(|o| o.pages.trim().to_string())
                .unwrap_or_default();
            out.push(if pages.is_empty() { "Every page".to_string() } else { format!("Pages {pages}") });
        }
        "ascii" | "excel" | "chi" => match saved_options(source) {
            Err(e) => out.push(format!("The saved settings cannot be read: {e}")),
            Ok((_, ascii, excel)) => {
                if source.importer == "excel" {
                    if excel.sheets.is_empty() {
                        out.push(if excel.include_hidden {
                            "Every sheet, hidden ones too".to_string()
                        } else {
                            "Every visible sheet".to_string()
                        });
                    } else {
                        let names: Vec<String> = excel
                            .sheets
                            .iter()
                            .map(|s| match s {
                                excel::SheetRef::Name(n) | excel::SheetRef::NameOrIndex(n) => n.clone(),
                                excel::SheetRef::Index(i) => format!("sheet {i}"),
                            })
                            .collect();
                        out.push(format!("Sheets {}", names.join(", ")));
                    }
                    out.extend(selection("Rows", &excel.rows));
                    out.extend(selection("Columns", &excel.columns));
                } else if source.importer == "ascii" {
                    out.extend(selection("Rows", &ascii.rows));
                    out.extend(selection("Columns", &ascii.columns));
                }
            }
        },
        _ => {}
    }
    for (sheet, columns) in &source.excluded_columns {
        if !columns.is_empty() {
            let labels =
                columns.iter().map(|&column| argos_core::column::default_short_name(column)).collect::<Vec<_>>();
            out.push(format!("Unchecked columns in sheet {}: {}", sheet.saturating_add(1), labels.join(", ")));
        }
    }
    if out.is_empty() {
        out.push("The whole file".to_string());
    }
    out
}

/// File > Import > PDF Tables with a choice of pages (T601): the tables of the pages `options` names. The
/// pages are kept with the book's source, so Re-Import reads the same ones.
pub fn import_pdf(path: &Path, options: &pdf_tables::PdfOptions) -> Result<Imported, IoError> {
    let bytes = std::fs::read(path).map_err(|e| IoError::io(path, e))?;
    pdf_from_bytes(path, &bytes, options)
}

fn pdf_from_bytes(path: &Path, bytes: &[u8], options: &pdf_tables::PdfOptions) -> Result<Imported, IoError> {
    let shown = path.display().to_string();
    let file_name = path.file_name().map_or_else(|| shown.clone(), |s| s.to_string_lossy().into_owned());
    let r = pdf_tables::read_pdf_with(bytes, &file_name, options).map_err(|e| name_file(e, &shown))?;
    let mut workbook = r.workbook;
    workbook.source = Some(if options.pages.trim().is_empty() {
        ImportSource::new(shown, "pdf")
    } else {
        source_with_options(shown, "pdf", options)?
    });
    let mut meta = vec![("Pages".to_string(), format!("{} read, {} with text", r.pages.0, r.pages.1))];
    if !options.pages.trim().is_empty() {
        meta.push(("Pages chosen".to_string(), options.pages.trim().to_string()));
    }
    Ok(Imported {
        path: path.to_path_buf(),
        workbook,
        format: "pdf",
        suggested_template: Template::Line,
        meta,
        warnings: r.warnings,
    })
}

fn source_with_options<T: serde::Serialize>(
    path: String,
    importer: &str,
    options: &T,
) -> Result<ImportSource, IoError> {
    let mut source = ImportSource::new(path, importer);
    source.options =
        Some(serde_json::to_string(options).map_err(|e| {
            IoError::InvalidOption(format!("cannot save {importer} settings for '{}': {e}", source.path))
        })?);
    Ok(source)
}

/// [`import_file`] with the options for Excel workbooks.
pub fn import_file_with_excel(
    path: &Path,
    kind: ImportKind,
    chi_opts: &chi::ChiOptions,
    ascii_opts: &ascii::AsciiOptions,
    excel_opts: &excel::ExcelOptions,
) -> Result<Imported, IoError> {
    if kind == ImportKind::Auto && excel::is_excel_workbook(path) {
        let r = excel::read_workbook(path, excel_opts)?;
        let names: Vec<&str> = r.workbook.sheets.iter().map(|s| s.name.as_str()).collect();
        return Ok(Imported {
            path: path.to_path_buf(),
            meta: vec![("Sheets".to_string(), names.join(", "))],
            workbook: r.workbook,
            format: "excel",
            suggested_template: Template::Line,
            warnings: r.warnings,
        });
    }
    let bytes = std::fs::read(path).map_err(|e| IoError::io(path, e))?;
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let shown = path.display().to_string();
    // VAMAS surface-analysis spectra, commonly exported as .vms by XPS instruments.
    // Route named files here too, so a malformed VAMAS file cannot become an ASCII table.
    let vamas_name = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("vms") || e.eq_ignore_ascii_case("vamas"));
    if kind == ImportKind::Auto && (vamas_name || vamas::looks_like_vamas(&bytes)) {
        let r = vamas::read_vamas(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        let mut workbook = r.workbook;
        workbook.source = Some(ImportSource::new(shown, "vamas"));
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook,
            format: "vamas",
            suggested_template: Template::Line,
            meta: r.header,
            warnings: r.warnings,
        });
    }
    // A CH Instruments binary file is recognised by its first bytes, whatever its extension.
    if kind != ImportKind::Ascii && chi_bin::looks_like_chi_bin(&bytes) {
        let r = chi_bin::parse_chi_bin(&bytes, &stem, chi_opts).map_err(|e| name_file(e, &shown))?;
        return finish_chi(r, shown, path, chi_opts);
    }
    // A PDF: the tables of its pages (T463).
    if kind == ImportKind::Auto && pdf_tables::looks_like_pdf(&bytes) {
        return pdf_from_bytes(path, &bytes, &pdf_tables::PdfOptions::default());
    }
    // An MTS RPC III time-history file (T517), recognised by its first record.
    if kind == ImportKind::Auto && rpc3::looks_like_rpc3(&bytes) {
        let file_name = path.file_name().map_or_else(|| stem.clone(), |s| s.to_string_lossy().into_owned());
        let r = rpc3::read_rpc3(&bytes, &file_name).map_err(|e| name_file(e, &shown))?;
        let mut workbook = r.workbook;
        workbook.source = Some(ImportSource::new(shown, "rpc3"));
        let channels = workbook.sheets[0].columns.len() - 1;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook,
            format: "rpc3",
            suggested_template: Template::Line,
            meta: vec![("Channels".to_string(), channels.to_string())],
            warnings: r.warnings,
        });
    }
    // A WAV sound file (T647), recognised by its RIFF WAVE header.
    if kind == ImportKind::Auto && wav::looks_like_wav(&bytes) {
        let r = wav::read_wav(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        let kind = if r.float { "float" } else { "PCM" };
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "wav",
            suggested_template: Template::Line,
            meta: vec![
                ("Channels".to_string(), r.channels.to_string()),
                ("Sample rate".to_string(), format!("{} Hz", r.rate)),
                ("Samples".to_string(), format!("{}-bit {kind}", r.bits)),
            ],
            warnings: r.warnings,
        });
    }
    // A Thermo Galactic SPC spectrum (T648), tried on the extensions Origin's filter lists.
    let spc_name = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("spc") || e.eq_ignore_ascii_case("cgm"));
    if kind == ImportKind::Auto && spc_name {
        let r = spc::read_spc(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        let mut meta = vec![
            ("Subfiles".to_string(), r.subfiles.to_string()),
            ("X type".to_string(), r.x_type),
            ("Y type".to_string(), r.y_type),
        ];
        if !r.comment.is_empty() {
            meta.push(("Comment".to_string(), r.comment));
        }
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "spc",
            suggested_template: Template::Line,
            meta,
            warnings: r.warnings,
        });
    }
    // A classic NetCDF file (T649) by its CDF header; a NetCDF-4 (HDF5) file named .nc is refused with the reason.
    let nc_name = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("nc"));
    if kind == ImportKind::Auto && (netcdf::looks_like_netcdf(&bytes) || (nc_name && netcdf::looks_like_hdf5(&bytes))) {
        let r = netcdf::read_netcdf(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        let mut meta = r.attributes;
        if !r.skipped.is_empty() {
            meta.push(("Not imported".to_string(), r.skipped.join("; ")));
        }
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "netcdf",
            suggested_template: Template::Line,
            meta,
            warnings: r.warnings,
        });
    }
    // An EDF or BDF biosignal recording (T650), recognised by its version field and header size.
    if kind == ImportKind::Auto && edf::looks_like_edf(&bytes) {
        let r = edf::read_edf(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "edf",
            suggested_template: Template::Line,
            meta: r.header,
            warnings: r.warnings,
        });
    }
    // A Tektronix oscilloscope waveform (T651), recognised by its preamble and CURVE.
    if kind == ImportKind::Auto && isf::looks_like_isf(&bytes) {
        let r = isf::read_isf(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "isf",
            suggested_template: Template::Line,
            meta: r.preamble,
            warnings: r.warnings,
        });
    }
    // A NASA CDF file (T670), recognised by its magic number.
    if kind == ImportKind::Auto && cdf::looks_like_cdf(&bytes) {
        let r = cdf::read_cdf(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "cdf",
            suggested_template: Template::Line,
            meta: r.header,
            warnings: r.warnings,
        });
    }
    // A National Instruments TDMS file (T656), recognised by its first segment.
    if kind == ImportKind::Auto && tdms::looks_like_tdms(&bytes) {
        let r = tdms::read_tdms(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "tdms",
            suggested_template: Template::Line,
            meta: r.header,
            warnings: r.warnings,
        });
    }
    // An Igor Pro binary wave or packed experiment (T652), tried on the extensions Origin's filter lists.
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if kind == ImportKind::Auto && matches!(ext.as_str(), "ibw" | "bwav" | "pxp") {
        let r = igor::read_igor(&bytes, &shown, ext == "pxp").map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "igor",
            suggested_template: Template::Line,
            meta: vec![("Waves".to_string(), r.waves.join(", "))],
            warnings: r.warnings,
        });
    }
    // An Ivium potentiostat file (T741): .idf or .ids with a primary_data line; other .idf files fall through.
    if kind == ImportKind::Auto && matches!(ext.as_str(), "idf" | "ids") && ivium::looks_like_ivium(&bytes) {
        let r = ivium::read_ivium(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "ivium",
            suggested_template: Template::Line,
            meta: r.meta,
            warnings: r.warnings,
        });
    }
    // A MATLAB MAT-file (T653), tried on .mat files (and any file with the level 5 header).
    // An SPSS system file (T659), recognised by its header.
    if kind == ImportKind::Auto
        && (sav::looks_like_sav(&bytes) || (matches!(ext.as_str(), "sav" | "zsav") && bytes.starts_with(b"$FL3")))
    {
        let r = sav::read_sav(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "spss",
            suggested_template: Template::Line,
            meta: r.header,
            warnings: r.warnings,
        });
    }
    if kind == ImportKind::Auto && (ext == "mat" || matlab::looks_like_mat(&bytes)) {
        let r = matlab::read_matlab(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "matlab",
            suggested_template: Template::Line,
            meta: vec![("Header".to_string(), r.header), ("Variables".to_string(), r.variables.join(", "))],
            warnings: r.warnings,
        });
    }
    // A Princeton Instruments / WinView spectrum or image (T654), tried on the extension Origin's filter lists.
    if kind == ImportKind::Auto && ext == "spe" {
        let r = spe::read_spe(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "spe",
            suggested_template: Template::Line,
            meta: r.header,
            warnings: r.warnings,
        });
    }
    // Mass spectra in mzXML, mzML or mzData (T655), tried on their extensions and on files that start with their root.
    if kind == ImportKind::Auto
        && (matches!(ext.as_str(), "mzxml" | "mzml" | "mzdata" | "imzml") || mzxml::looks_like_mzxml(&bytes))
    {
        let r = mzxml::read_mzxml(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "mzxml",
            suggested_template: Template::Line,
            meta: vec![("Format".to_string(), r.kind.to_string()), ("Scans".to_string(), r.scans.to_string())],
            warnings: r.warnings,
        });
    }
    // A Bruker OPUS spectrum (T657), recognised by its first four bytes (OPUS files end in .0, .1 ...).
    if kind == ImportKind::Auto && opus::looks_like_opus(&bytes) {
        let r = opus::read_opus(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "opus",
            suggested_template: Template::Line,
            meta: vec![("Spectra".to_string(), r.spectra.join(", "))],
            warnings: r.warnings,
        });
    }
    // An imc FAMOS file (T660), recognised by its first key (FAMOS files end in .dat or .raw).
    if kind == ImportKind::Auto && famos::looks_like_famos(&bytes) {
        let r = famos::read_famos(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "famos",
            suggested_template: Template::Line,
            meta: vec![("Channels".to_string(), r.channels.join(", "))],
            warnings: r.warnings,
        });
    }
    // A KaleidaGraph data file (T661), tried on its extensions (the file has no signature).
    if kind == ImportKind::Auto && matches!(ext.as_str(), "qda" | "qpc") {
        let r = kgraph::read_kgraph(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "kgraph",
            suggested_template: Template::Line,
            meta: vec![("Version".to_string(), r.version.to_string())],
            warnings: r.warnings,
        });
    }
    // An ETAS INCA / ASAM MDF 3.x measurement file (T662), recognised by its ID block (MDF files end in .dat or .mdf).
    if kind == ImportKind::Auto && mdf::looks_like_mdf(&bytes) {
        let r = mdf::read_mdf(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "mdf",
            suggested_template: Template::Line,
            meta: vec![("Version".to_string(), r.version), ("Channels".to_string(), r.channels.to_string())],
            warnings: r.warnings,
        });
    }
    // An Axon Binary Format file from pCLAMP (T663), recognised by "ABF " or "ABF2" (.abf, or .dat from older pCLAMP).
    if kind == ImportKind::Auto && abf::looks_like_abf(&bytes) {
        let r = abf::read_abf(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "abf",
            suggested_template: Template::Line,
            meta: vec![("Version".to_string(), r.version), ("Mode".to_string(), r.mode.to_string())],
            warnings: r.warnings,
        });
    }
    // A HEKA PatchMaster bundle (T664), recognised by "DAT2".
    if kind == ImportKind::Auto && heka::looks_like_heka(&bytes) {
        let r = heka::read_heka(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "heka",
            suggested_template: Template::Line,
            meta: vec![("Pulse tree version".to_string(), r.version.to_string())],
            warnings: r.warnings,
        });
    }
    // An HDF5 file (T665), recognised by its signature (also after a user block); NetCDF-4 (.nc) stays with netcdf.
    if kind == ImportKind::Auto && hdf5::looks_like_hdf5(&bytes) {
        let r = hdf5::read_hdf5(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "hdf5",
            suggested_template: Template::Line,
            meta: vec![("Datasets".to_string(), r.datasets.join(", "))],
            warnings: r.warnings,
        });
    }
    // A SigmaPlot notebook (T668): a compound file holding JNBContents worksheet streams.
    if kind == ImportKind::Auto && (ext == "jnb" || jnb::looks_like_jnb(&bytes)) {
        let r = jnb::read_jnb(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "jnb",
            suggested_template: Template::Line,
            meta: Vec::new(),
            warnings: r.warnings,
        });
    }
    // A SAS data set (T669), recognised by "SAS FILE" at 84.
    if kind == ImportKind::Auto && sas::looks_like_sas(&bytes) {
        let r = sas::read_sas(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "sas",
            suggested_template: Template::Line,
            meta: vec![("Rows".to_string(), r.rows.to_string())],
            warnings: r.warnings,
        });
    }
    // An nCode / Somat SIE file (T671), recognised by its block magic.
    if kind == ImportKind::Auto && sie::looks_like_sie(&bytes) {
        let r = sie::read_sie(&bytes, &shown).map_err(|e| name_file(e, &shown))?;
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook: r.workbook,
            format: "sie",
            suggested_template: Template::Line,
            meta: Vec::new(),
            warnings: r.warnings,
        });
    }
    let text = decode_text(&bytes, path)?;
    // A GraphPad Prism XML file (T447).
    if kind == ImportKind::Auto && pzfx::looks_like_pzfx(&text) {
        let file_name = path.file_name().map_or_else(|| stem.clone(), |s| s.to_string_lossy().into_owned());
        let r = pzfx::read_pzfx(&text, &file_name).map_err(|e| name_file(e, &shown))?;
        let mut workbook = r.workbook;
        workbook.source = Some(ImportSource::new(shown, "prism"));
        let tables: Vec<String> = r.tables.iter().map(|(kind, name)| format!("{name} ({kind})")).collect();
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook,
            format: "prism",
            suggested_template: Template::Line,
            meta: vec![("Tables".to_string(), tables.join(", "))],
            warnings: r.warnings,
        });
    }
    if kind == ImportKind::Auto && jcamp::looks_like_jcamp(&text) {
        // T646: a JCAMP-DX spectrum, one sheet per data block.
        let file_name = path.file_name().map_or_else(|| stem.clone(), |s| s.to_string_lossy().into_owned());
        let r = jcamp::read_jcamp(&text, &file_name).map_err(|e| name_file(e, &shown))?;
        let mut workbook = r.workbook;
        let layout = workbook.source.take().map(|s| s.layout).unwrap_or_default();
        workbook.source = Some(ImportSource { layout, ..ImportSource::new(shown, "jcamp") });
        return Ok(Imported {
            path: path.to_path_buf(),
            workbook,
            format: "jcamp",
            suggested_template: Template::Line,
            meta: r.header,
            warnings: r.warnings,
        });
    }
    let use_chi = match kind {
        ImportKind::Auto => chi::looks_like_chi(&text),
        ImportKind::Chi => true,
        ImportKind::Ascii => false,
    };
    if use_chi {
        let r = chi::parse_chi(&text, &stem, chi_opts).map_err(|e| name_file(e, &shown))?;
        return finish_chi(r, shown, path, chi_opts);
    }
    let file_name = path.file_name().map_or_else(|| stem.clone(), |s| s.to_string_lossy().into_owned());
    let r = ascii::parse_ascii_named(&text, &file_name, ascii_opts).map_err(|e| name_file(e, &shown))?;
    let mut workbook = r.workbook;
    workbook.source = Some(source_with_options(shown, "ascii", ascii_opts)?);
    let mut warnings = r.warnings;
    if excel::is_excel_file(path) {
        warnings
            .push("the file is named like an Excel workbook but holds text; it was read as a text file".to_string());
    }
    Ok(Imported {
        path: path.to_path_buf(),
        workbook,
        format: "ascii",
        suggested_template: Template::Line,
        meta: Vec::new(),
        warnings,
    })
}

/// Wraps the result of either CH Instruments reader (text or binary).
fn finish_chi(r: chi::ChiImport, shown: String, path: &Path, opts: &chi::ChiOptions) -> Result<Imported, IoError> {
    let cv = r.scans > 0 || r.technique.to_ascii_lowercase().contains("cyclic voltammetry");
    let mut workbook = r.workbook;
    // Origin reads these text files with its ASCII import, which keeps the extension in the book's
    // long name (an imported run1.txt is titled run1.txt).
    if let Some(name) = path.file_name() {
        workbook.long_name = name.to_string_lossy().into_owned();
    }
    workbook.source = Some(source_with_options(shown, "chi", opts)?);
    Ok(Imported {
        path: path.to_path_buf(),
        workbook,
        format: "chi",
        suggested_template: if cv { Template::CyclicVoltammetry } else { Template::Line },
        meta: r.meta,
        warnings: r.warnings,
    })
}

/// Parsers only know the file stem; messages shown to the user carry the full path.
fn name_file(e: IoError, shown: &str) -> IoError {
    match e {
        IoError::NoData { detail, .. } => IoError::NoData { source_name: shown.to_string(), detail },
        IoError::NotChi { .. } => IoError::NotChi { source_name: shown.to_string() },
        IoError::ChiBinary { detail, .. } => IoError::ChiBinary { source_name: shown.to_string(), detail },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("argos-io-import-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_zlib_compressed_sav_file_imports_as_spss() {
        // A $FL3 (.zsav) file with one numeric variable and one case, its bytecode in one zlib block (T659).
        use std::io::Write;
        let dir = temp("zsav");
        let mut f = b"$FL3".to_vec();
        f.extend(format!("{:<60}", "@(#) SPSS DATA FILE test").as_bytes());
        for x in [2i32, 1, 2, 0, 1] {
            f.extend(x.to_le_bytes());
        }
        f.extend(100f64.to_le_bytes());
        f.extend(b"07 Dec 2612:00:00");
        f.extend(format!("{:<64}", "zsav").as_bytes());
        f.extend([0u8; 3]);
        assert_eq!(f.len(), 176);
        for x in [2i32, 0, 0, 0] {
            f.extend(x.to_le_bytes());
        }
        f.extend(b"        ");
        f.extend(b"X       ");
        f.extend([999i32.to_le_bytes(), 0i32.to_le_bytes()].concat());
        let mut plain = vec![253u8, 252, 0, 0, 0, 0, 0, 0];
        plain.extend(7.5f64.to_le_bytes());
        let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        z.write_all(&plain).unwrap();
        let packed = z.finish().unwrap();
        let header_at = f.len();
        let block_at = header_at + 24;
        let trailer_at = block_at + packed.len();
        for x in [header_at, trailer_at, 24 + 24] {
            f.extend((x as i64).to_le_bytes());
        }
        f.extend(&packed);
        f.extend(100i64.to_le_bytes());
        f.extend(0i64.to_le_bytes());
        f.extend(0i32.to_le_bytes());
        f.extend(1i32.to_le_bytes());
        f.extend(0i64.to_le_bytes());
        f.extend((block_at as i64).to_le_bytes());
        f.extend((plain.len() as i32).to_le_bytes());
        f.extend((packed.len() as i32).to_le_bytes());
        let path = dir.join("x.zsav");
        std::fs::write(&path, &f).unwrap();
        let (chi, ascii) = (chi::ChiOptions::default(), ascii::AsciiOptions::default());
        let r = import_file(&path, ImportKind::Auto, &chi, &ascii).unwrap();
        assert_eq!(r.format, "spss");
        let col = &r.workbook.sheets[0].columns[0];
        assert_eq!(col.numeric().unwrap(), [7.5]);
    }

    #[test]
    fn a_cut_off_zsav_is_an_spss_error_not_text() {
        // Cut inside the header, where only '$FL3' and the product text are left: the SPSS reader says why, as for .sav.
        let dir = temp("zsav-cut");
        let mut f = b"$FL3".to_vec();
        f.extend(b"@(#) SPSS DATA FILE");
        f.resize(60, b' ');
        for name in ["cut.zsav", "cut.sav"] {
            std::fs::write(dir.join(name), &f).unwrap();
            let (chi, ascii) = (chi::ChiOptions::default(), ascii::AsciiOptions::default());
            let e = import_file(&dir.join(name), ImportKind::Auto, &chi, &ascii).unwrap_err();
            assert!(e.to_string().contains("SPSS"), "{name}: {e}");
        }
    }

    #[test]
    fn auto_picks_the_importer_and_records_the_source() {
        let dir = temp("auto");
        let mut cv = String::from("Sept. 12, 2026\r\nCyclic Voltammetry\r\n\r\nPotential/V, Current/A\r\n\r\n");
        for e in [0.0, 0.5, 1.0, 0.5, 0.0, 0.5, 1.0] {
            cv.push_str(&format!("{e}, {:e}\r\n", e * 1e-5));
        }
        std::fs::write(dir.join("run1.txt"), &cv).unwrap();
        std::fs::write(dir.join("table.csv"), "x,y\n1,2\n3,4\n5,6\n").unwrap();
        std::fs::write(dir.join("empty.txt"), "").unwrap();
        let (chi, ascii) = (chi::ChiOptions::default(), ascii::AsciiOptions::default());

        let a = import_file(&dir.join("run1.txt"), ImportKind::Auto, &chi, &ascii).unwrap();
        assert_eq!((a.format, a.suggested_template), ("chi", Template::CyclicVoltammetry));
        assert_eq!(a.workbook.source.as_ref().unwrap().importer, "chi");
        assert_eq!(a.workbook.long_name, "run1.txt", "the title keeps the extension, as in Origin");

        let b = import_file(&dir.join("table.csv"), ImportKind::Auto, &chi, &ascii).unwrap();
        assert_eq!((b.format, b.suggested_template), ("ascii", Template::Line));
        assert!(b.workbook.source.unwrap().path.ends_with("table.csv"));

        let e = import_file(&dir.join("table.csv"), ImportKind::Chi, &chi, &ascii).unwrap_err();
        assert!(e.to_string().contains("table.csv"), "{e}");
        let e = import_file(&dir.join("empty.txt"), ImportKind::Auto, &chi, &ascii).unwrap_err();
        assert!(e.to_string().contains("empty.txt"), "{e}");
        let e = import_file(&dir.join("nope.txt"), ImportKind::Auto, &chi, &ascii).unwrap_err();
        assert!(matches!(e, IoError::Io { .. }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repeated_chi_import_uses_the_saved_current_and_column_options() {
        let dir = temp("chi-reimport");
        let path = dir.join("current.txt");
        std::fs::write(&path, "Cyclic Voltammetry\n\nPotential/V, Current/A\n\n0, 1e-5\n0.5, 2e-5\n1, 3e-5\n").unwrap();
        let opts = chi::ChiOptions { invert_current: true, add_milliamp: false, ..Default::default() };
        let original = import_file(&path, ImportKind::Chi, &opts, &Default::default()).unwrap();
        std::fs::write(&path, "Cyclic Voltammetry\n\nPotential/V, Current/A\n\n0, 4e-5\n0.5, 5e-5\n1, 6e-5\n").unwrap();
        let again = import_file_again(&path, ImportKind::Chi, original.workbook.source.as_ref().unwrap()).unwrap();
        let columns = &again.workbook.sheet().columns;
        assert_eq!(columns.len(), 2);
        assert_eq!(columns[1].numeric().unwrap(), [-4e-5, -5e-5, -6e-5]);
    }

    #[test]
    fn a_first_sheet_the_excel_file_lost_is_never_made_up_by_position() {
        // Origin: the first sheet of the import renamed or removed in the file empties every sheet, names kept.
        use argos_core::{Column, ColumnData, ColumnId, Designation, Project, Worksheet};
        let dir = temp("first-sheet-lost");
        let path = dir.join("book.xlsx");
        let write = |sheets: &[(&str, usize)], from: f64| {
            let sheets: Vec<Worksheet> = sheets
                .iter()
                .map(|&(name, columns)| {
                    let mut s = Worksheet::new(name);
                    for k in 0..columns {
                        let short = argos_core::column::default_short_name(k);
                        let data = ColumnData::numeric(vec![from + k as f64]);
                        s.columns.push(Column::new(ColumnId(k as u64), short, Designation::Y, data));
                    }
                    s
                })
                .collect();
            excel::write_xlsx(&sheets.iter().collect::<Vec<_>>(), &path, &Default::default()).unwrap();
        };
        let by_index = excel::ExcelOptions {
            sheets: vec![excel::SheetRef::Index(1), excel::SheetRef::Index(2)],
            ..Default::default()
        };
        for options in [excel::ExcelOptions::default(), by_index] {
            write(&[("P", 2), ("Q", 3)], 1.0);
            let first = excel::read_workbook(&path, &options).unwrap().workbook;
            let mut project = Project::new();
            let book = project.adopt_workbook(first);
            let shape = |p: &Project| {
                let sheets = &p.workbook(book).unwrap().sheets;
                let filled = |s: &Worksheet| s.columns.iter().filter(|c| !c.data.is_empty()).count();
                sheets.iter().map(|s| (s.name.clone(), s.columns.len(), filled(s))).collect::<Vec<_>>()
            };
            let before = shape(&project);
            for lost in [&[("Z", 3), ("Q", 3)][..], &[("Q", 3)], &[("New", 4)]] {
                write(lost, 100.0);
                let source = project.workbook(book).unwrap().source.clone().unwrap();
                let again = import_file_again(&path, ImportKind::Auto, &source).unwrap();
                assert!(again.workbook.sheets.is_empty());
                let report = project.replace_book_data(book, &again.workbook).unwrap();
                assert_eq!(report.missing_sheets, ["P", "Q"]);
                assert_eq!(shape(&project), [("P".into(), 2, 0), ("Q".into(), 3, 0)]);
            }
            write(&[("P", 2), ("Q", 3)], 1.0);
            let source = project.workbook(book).unwrap().source.clone().unwrap();
            let again = import_file_again(&path, ImportKind::Auto, &source).unwrap();
            project.replace_book_data(book, &again.workbook).unwrap();
            assert_eq!(shape(&project), before, "the sheets are found again");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_book_that_keeps_its_data_out_of_the_project_warns_of_what_its_source_lost() {
        use argos_core::{Column, ColumnData, ColumnId, Designation, Project, Worksheet};
        let dir = temp("skipped-lost");
        let path = dir.join("book.xlsx");
        let write = |sheets: &[(&str, usize)]| {
            let sheets: Vec<Worksheet> = sheets
                .iter()
                .map(|&(name, columns)| {
                    let mut s = Worksheet::new(name);
                    for k in 0..columns {
                        let short = argos_core::column::default_short_name(k);
                        let data = ColumnData::numeric(vec![k as f64]);
                        s.columns.push(Column::new(ColumnId(k as u64), short, Designation::Y, data));
                    }
                    s
                })
                .collect();
            excel::write_xlsx(&sheets.iter().collect::<Vec<_>>(), &path, &Default::default()).unwrap();
        };
        write(&[("P", 2), ("Q", 3)]);
        let first = excel::read_workbook(&path, &Default::default()).unwrap().workbook;
        let warnings = |file: &[(&str, usize)]| {
            let mut project = Project::new();
            let book = project.adopt_workbook(first.clone());
            project.workbook_mut(book).unwrap().skip_saving_data = true;
            write(file);
            let mut warnings = Vec::new();
            read_skipped_books(&mut project, &mut warnings);
            warnings
        };
        assert!(warnings(&[("P", 2), ("Q", 3)]).is_empty());
        for (file, lost) in [
            (&[("Z", 2), ("Q", 3)][..], "no longer has sheet(s) P, Q; 5 column(s) are empty"),
            (&[("P", 2)], "no longer has sheet(s) Q; 3 column(s) are empty"),
            (&[("P", 2), ("Q", 1)], "no longer has 2 column(s); they are empty"),
        ] {
            let got = warnings(file);
            assert!(got.len() == 1 && got[0].ends_with(lost), "{file:?}: {got:?}");
        }
        // A sheet left unticked in the Re-Import window is not read on opening either.
        write(&[("P", 2), ("Q", 3)]);
        let mut project = Project::new();
        let book = project.adopt_workbook(first.clone());
        let q = excel::ExcelOptions { sheets: vec![excel::SheetRef::Name("Q".into())], ..Default::default() };
        let only = excel::read_workbook(&path, &q).unwrap().workbook;
        project.replace_book_sheets(book, &only).unwrap();
        project.workbook_mut(book).unwrap().skip_saving_data = true;
        let mut got = Vec::new();
        read_skipped_books(&mut project, &mut got);
        assert!(
            got.len() == 1 && got[0].ends_with("sheet(s) P are not ticked for Re-Import; they are empty"),
            "{got:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn repeated_excel_import_uses_the_saved_sheet_and_row_options() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/excel/basic.xlsx");
        let opts =
            excel::ExcelOptions { sheets: vec![excel::SheetRef::Index(2)], max_rows: Some(1), ..Default::default() };
        let original = excel::read_workbook(&path, &opts).unwrap();
        let again = import_file_again(&path, ImportKind::Auto, original.workbook.source.as_ref().unwrap()).unwrap();
        assert_eq!(again.format, "excel");
        assert_eq!(again.workbook.sheets.len(), 1);
        assert_eq!(again.workbook.sheet().name, original.workbook.sheet().name);
        assert_eq!(again.workbook.sheet().row_count(), 1);
    }

    #[test]
    fn a_chi_binary_file_is_recognised_by_its_first_bytes_not_its_name() {
        let dir = temp("bin");
        let bytes = chi_bin::tests::cv_file(1.2, 1.2, 0.2, 0.001, false, 4000, |i| i as f32 * 1e-7);
        // The extension says nothing: the bytes decide.
        for name in ["run.bin", "run.dat", "run"] {
            std::fs::write(dir.join(name), &bytes).unwrap();
        }
        let (chi, ascii) = (chi::ChiOptions::default(), ascii::AsciiOptions::default());
        for name in ["run.bin", "run.dat", "run"] {
            for kind in [ImportKind::Auto, ImportKind::Chi] {
                let a = import_file(&dir.join(name), kind, &chi, &ascii).unwrap();
                assert_eq!((a.format, a.suggested_template), ("chi", Template::CyclicVoltammetry), "{name}");
                assert_eq!(a.workbook.source.as_ref().unwrap().importer, "chi");
                assert_eq!(a.workbook.long_name, name, "the title is the whole file name");
                assert!(a.meta.iter().any(|(k, v)| k == "Technique" && v == "Cyclic Voltammetry"));
            }
        }
        // Reading it as delimited text is refused with the usual message about binary data.
        let e = import_file(&dir.join("run.bin"), ImportKind::Ascii, &chi, &ascii).unwrap_err();
        assert!(matches!(e, IoError::NotText { .. }), "{e}");
        // A damaged file names the file in full.
        std::fs::write(dir.join("cut.bin"), &bytes[..40]).unwrap();
        let e = import_file(&dir.join("cut.bin"), ImportKind::Auto, &chi, &ascii).unwrap_err();
        assert!(matches!(e, IoError::ChiBinary { .. }) && e.to_string().contains("cut.bin"), "{e}");
        // Other bytes that merely end in .bin are not taken for CHI files.
        std::fs::write(
            dir.join("table.bin"),
            "x,y
1,2
3,4
5,6
",
        )
        .unwrap();
        assert_eq!(import_file(&dir.join("table.bin"), ImportKind::Auto, &chi, &ascii).unwrap().format, "ascii");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod subset_tests {
    use super::*;

    #[test]
    fn a_source_describes_its_data_subset_in_words() {
        // T625: text rows and columns, Excel sheets, PDF pages, and the whole file.
        let ascii_opts = ascii::AsciiOptions {
            rows: ascii::ImportSelection { first: 2, last: 50, read: 1, skip: 1 },
            ..Default::default()
        };
        let mut s = ImportSource::new("a.csv", "ascii");
        s.options = Some(serde_json::to_string(&ascii_opts).unwrap());
        assert_eq!(describe_subset(&s), ["Rows 2 to 50, 1 read then 1 skipped"]);
        let x = excel::ExcelOptions {
            sheets: vec![excel::SheetRef::Name("Results".into()), excel::SheetRef::Index(3)],
            columns: ascii::ImportSelection { first: 2, ..Default::default() },
            ..Default::default()
        };
        let mut s = ImportSource::new("b.xlsx", "excel");
        s.options = Some(serde_json::to_string(&x).unwrap());
        assert_eq!(describe_subset(&s), ["Sheets Results, sheet 3", "Columns 2 to the end"]);
        let mut s = ImportSource::new("c.pdf", "pdf");
        assert_eq!(describe_subset(&s), ["Every page"]);
        s.options = Some(serde_json::to_string(&pdf_tables::PdfOptions { pages: "2-4".into() }).unwrap());
        assert_eq!(describe_subset(&s), ["Pages 2-4"]);
        assert_eq!(describe_subset(&ImportSource::new("d.csv", "ascii")), ["The whole file"]);
        let mut bad = ImportSource::new("e.csv", "ascii");
        bad.options = Some("{".into());
        assert!(describe_subset(&bad)[0].starts_with("The saved settings cannot be read"));
    }
}

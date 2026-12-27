//! Worksheets as delimited text and Excel workbooks.

use anyhow::{Context, Result};
use argos_core::ids::ColumnId;
use argos_core::matrix_convert::{LabelSource, M2wMethod, XyLayout, matrix_to_worksheet};
use argos_core::{Project, WindowId, Worksheet};
use argos_io::excel::{ExcelExportOptions, ExportOutcome};
use argos_io::export::{AsciiExportOptions, Separator};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The delimiter of an exported sheet.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SheetFormat {
    Csv,
    Tsv,
}

impl SheetFormat {
    /// Tabs for `.tsv` and `.txt`, commas otherwise.
    pub fn from_path(path: &Path) -> Self {
        let tabs = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("tsv") || e.eq_ignore_ascii_case("txt"));
        if tabs { SheetFormat::Tsv } else { SheetFormat::Csv }
    }
}

/// A sheet as delimited text.
pub fn sheet_to_bytes(ws: &Worksheet, format: SheetFormat) -> Result<Vec<u8>> {
    let opts = match format {
        SheetFormat::Tsv => argos_io::export::AsciiExportOptions::default(),
        SheetFormat::Csv => argos_io::export::AsciiExportOptions::csv(),
    };
    let mut out = Vec::new();
    argos_io::export::write_delimited(ws, &mut out, &opts).context("could not write the sheet")?;
    Ok(out)
}

/// Writes a sheet as delimited text: tabs for .tsv and .txt, commas otherwise.
pub fn write_sheet(ws: &Worksheet, path: &Path) -> Result<()> {
    let opts = match SheetFormat::from_path(path) {
        SheetFormat::Tsv => argos_io::export::AsciiExportOptions::default(),
        SheetFormat::Csv => argos_io::export::AsciiExportOptions::csv(),
    };
    let file = std::fs::File::create(path).with_context(|| format!("could not create '{}'", path.display()))?;
    let mut out = std::io::BufWriter::new(file);
    argos_io::export::write_delimited(ws, &mut out, &opts)
        .with_context(|| format!("could not write '{}'", path.display()))?;
    Ok(())
}

/// How a matrix is written as ASCII text (File > Export > ASCII of a matrix window, T835).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MatrixAsciiOptions {
    pub separator: Separator,
    /// Write the X and Y coordinates too: the first line holds the X values (after a missing value
    /// in its first field) and every other line starts with its Y value.
    pub xy: bool,
    /// Origin's "csv" file type: with a semicolon separator the numbers use a decimal comma.
    pub csv: bool,
}

/// The worksheet that a matrix sheet is exported as. It is not added to any project; with `xy` the
/// coordinates are in the first row and column, as `matrix_to_sheet` in the command line writes them.
pub fn matrix_export_sheet(project: &Project, book: WindowId, sheet: usize, xy: bool) -> Result<Worksheet> {
    let m = project.matrix_sheet(book, sheet).context("matrix sheet not found")?;
    let method = if xy {
        M2wMethod::Direct {
            layout: XyLayout::XAcrossColumns,
            labels: LabelSource::FirstRow,
            coords_in_first_column: true,
        }
    } else {
        M2wMethod::Direct { layout: XyLayout::None, labels: LabelSource::None, coords_in_first_column: false }
    };
    // the identifiers only need to be unique within this worksheet
    let mut next = 0u64;
    let ws = matrix_to_worksheet(m, &method, "Sheet1", || {
        next += 1;
        ColumnId(next)
    });
    Ok(ws)
}

/// Writes a matrix sheet as ASCII text (T835): one line per matrix row, the first row first, with
/// full precision and `--` for a missing value. Refuses a `csv` file with a separator other than
/// comma or semicolon.
pub fn write_matrix_ascii(
    project: &Project,
    book: WindowId,
    sheet: usize,
    opts: &MatrixAsciiOptions,
    path: &Path,
) -> Result<()> {
    if opts.csv && !matches!(opts.separator, Separator::Comma | Separator::Semicolon) {
        anyhow::bail!("a csv file takes a comma or a semicolon as separator");
    }
    let ws = matrix_export_sheet(project, book, sheet, opts.xy)?;
    let export = AsciiExportOptions {
        separator: opts.separator,
        csv: opts.csv,
        long_names: false,
        units: false,
        comments: false,
        ..AsciiExportOptions::default()
    };
    let file = std::fs::File::create(path).with_context(|| format!("could not create '{}'", path.display()))?;
    let mut out = std::io::BufWriter::new(file);
    argos_io::export::write_delimited_full(&ws, &mut out, &export)
        .with_context(|| format!("could not write '{}'", path.display()))?;
    Ok(())
}

/// True when the path asks for an Excel workbook (`.xlsx`).
pub fn is_xlsx_path(path: &Path) -> bool {
    path.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("xlsx"))
}

/// What goes into an `.xlsx` file.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct XlsxRequest {
    /// Every sheet of the workbook, one Excel sheet each. Otherwise one sheet.
    pub all_sheets: bool,
    pub no_long_names: bool,
    pub no_units: bool,
    pub no_comments: bool,
    /// A first row of short names.
    pub short_names: bool,
}

impl XlsxRequest {
    pub fn options(&self) -> ExcelExportOptions {
        ExcelExportOptions {
            long_names: !self.no_long_names,
            units: !self.no_units,
            comments: !self.no_comments,
            short_names: self.short_names,
        }
    }
}

/// Writes a sheet of a workbook, or all its sheets, as an `.xlsx` file. `sheet` is a sheet name;
/// without it the workbook's active sheet is written, and with `all_sheets` every sheet.
pub fn write_xlsx(
    project: &Project,
    book: WindowId,
    sheet: Option<&str>,
    request: &XlsxRequest,
    path: &Path,
) -> Result<ExportOutcome> {
    let b = project.workbook(book).context("workbook not found")?;
    let outcome = if request.all_sheets && sheet.is_none() {
        argos_io::excel::write_workbook_xlsx(b, path, &request.options())
    } else {
        let picked = crate::pick::pick_sheet(project, book, sheet)?;
        let ws = b.sheets.get(picked).with_context(|| format!("workbook '{}' has no sheet", b.name))?;
        argos_io::excel::write_xlsx(&[ws], path, &request.options())
    };
    outcome.with_context(|| format!("could not write '{}'", path.display()))
}

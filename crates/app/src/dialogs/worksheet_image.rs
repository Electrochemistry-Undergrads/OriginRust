//! File > Export > Worksheet as Image (T97).

use super::export::ExportOutcome;
use crate::grid::BookUi;
use eframe::egui;
use sheaf_core::sheet_print::SheetImageSelection;
use sheaf_core::{Document, WindowId, Workbook, Worksheet};
use std::path::{Path, PathBuf};

pub struct WorksheetImageDialog {
    book: WindowId,
    sheet: usize,
    sheet_name: String,
    folder: Option<PathBuf>,
    selection: Option<SheetImageSelection>,
    selected_only: bool,
}

impl WorksheetImageDialog {
    pub fn new(book: &Workbook, grid: Option<&BookUi>, folder: Option<PathBuf>) -> Self {
        let sheet = book.sheet();
        let selection = grid.and_then(|grid| {
            let target = grid.target(sheet)?;
            let columns: std::collections::HashSet<_> = target
                .columns
                .iter()
                .filter_map(|&index| sheet.columns.get(index))
                .filter(|column| !column.hidden)
                .map(|column| column.id)
                .collect();
            let rows = target.rows.start..target.rows.end.min(sheet.row_count());
            (!columns.is_empty() && rows.clone().any(|row| sheet.row_shown(row)))
                .then_some(SheetImageSelection { columns, rows })
        });
        Self {
            book: book.id,
            sheet: book.active_sheet,
            sheet_name: sheet.name.clone(),
            folder,
            selection,
            selected_only: false,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &Document) -> ExportOutcome {
        let Some(book) = doc.project().workbook(self.book) else { return ExportOutcome::Closed };
        let sheet = book
            .sheets
            .get(self.sheet)
            .filter(|sheet| sheet.name == self.sheet_name)
            .or_else(|| book.sheets.iter().find(|sheet| sheet.name == self.sheet_name));
        let Some(sheet) = sheet else { return ExportOutcome::Closed };
        let mut open = true;
        let mut outcome = ExportOutcome::Open;
        egui::Window::new("Export Worksheet as Image")
            .id(egui::Id::new("worksheet_image_export"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.label(format!("Sheet: {}", sheet.name));
                ui.horizontal(|ui| {
                    ui.label("Export Area");
                    ui.radio_value(&mut self.selected_only, false, "Whole");
                    ui.add_enabled_ui(self.selection.is_some(), |ui| {
                        ui.radio_value(&mut self.selected_only, true, "Selection")
                            .on_disabled_hover_text("Select cells, rows or columns in the sheet first");
                    });
                });
                ui.horizontal(|ui| {
                    if ui.button("Save as...").clicked()
                        && let Some(path) = self.save_path(book, sheet)
                    {
                        outcome = match self.write(sheet, &path) {
                            Ok(path) => ExportOutcome::Saved(path),
                            Err(error) => ExportOutcome::Failed(error),
                        };
                    }
                    if ui.button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = ExportOutcome::Closed;
                    }
                });
            });
        if open { outcome } else { ExportOutcome::Closed }
    }

    fn save_path(&self, book: &Workbook, sheet: &Worksheet) -> Option<PathBuf> {
        let stem = if book.long_name.is_empty() { &book.name } else { &book.long_name };
        let mut chooser = rfd::FileDialog::new()
            .set_title("Export worksheet as image")
            .add_filter("PNG image", &["png"])
            .add_filter("JPEG image", &["jpg", "jpeg"])
            .add_filter("TIFF image", &["tif", "tiff"])
            .add_filter("Windows bitmap", &["bmp"])
            .add_filter("GIF image", &["gif"])
            .add_filter("Targa image", &["tga"])
            .add_filter("PCX image", &["pcx"])
            .add_filter("Photoshop document", &["psd"])
            .add_filter("PDF", &["pdf"])
            .add_filter("SVG", &["svg"])
            .add_filter("Encapsulated PostScript", &["eps"])
            .add_filter("Enhanced Metafile", &["emf"])
            .set_file_name(format!("{stem}_{}.png", sheet.name));
        if let Some(dir) = &self.folder {
            chooser = chooser.set_directory(dir);
        }
        chooser.save_file()
    }

    pub(crate) fn write(&self, sheet: &Worksheet, path: &Path) -> Result<PathBuf, String> {
        let selection = self.selection.as_ref().filter(|_| self.selected_only);
        write_worksheet_image(sheet, path, selection)
    }
}

/// Writes the worksheet picture by extension and returns the actual output path.
pub(crate) fn write_worksheet_image(
    sheet: &Worksheet,
    path: &Path,
    selection: Option<&SheetImageSelection>,
) -> Result<PathBuf, String> {
    let mut path = path.to_path_buf();
    let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    if ext.is_none() {
        path.set_extension("png");
    }
    let ext = ext.as_deref().unwrap_or("png");
    let bytes = match selection {
        Some(area) => sheaf_plot::sheet_selection_image_bytes(sheet, area, ext, 300.0),
        None => sheaf_plot::sheet_image_bytes(sheet, ext, 300.0),
    }
    .map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

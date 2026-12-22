//! File > Export > Worksheet as Image (T97). Select Sheet(s) and Overwrite Existing follow Origin 2016's `expWks`
//! (measured 2026-12-08, `docs/spec/workbook-model.md` 13k.4): every sheet of the book is written under the one file
//! name, and a name already taken is renamed (`pic1.png`, `pic2.png`, ...), replaced or skipped.

use super::export::ExportOutcome;
use crate::buttons::PushButton as _;
use crate::grid::BookUi;
use argos_core::sheet_print::SheetImageSelection;
use argos_core::{Document, WindowId, Workbook, Worksheet};
use eframe::egui;
use std::path::{Path, PathBuf};

pub struct WorksheetImageDialog {
    book: WindowId,
    sheet: usize,
    sheet_name: String,
    folder: Option<PathBuf>,
    selection: Option<SheetImageSelection>,
    selected_only: bool,
    /// Select Sheet(s): every sheet of the book instead of the current one.
    pub(crate) all_sheets: bool,
    /// Overwrite Existing for a file name that is already taken.
    pub(crate) overwrite: Overwrite,
}

/// Origin's Overwrite Existing choices that need no question (its Ask is the save window's own question).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Overwrite {
    /// The first free name with a number after the stem: `pic1.png`, `pic2.png`, ...
    Rename,
    Replace,
    Skip,
}

/// Where a picture goes when `path` may be taken: the path itself while it is free, else by `overwrite`; `None` is
/// skipped.
pub(crate) fn export_target(path: &Path, overwrite: Overwrite) -> Option<PathBuf> {
    if !path.exists() {
        return Some(path.to_path_buf());
    }
    match overwrite {
        Overwrite::Replace => Some(path.to_path_buf()),
        Overwrite::Skip => None,
        Overwrite::Rename => {
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            (1..).map(|n| path.with_file_name(format!("{stem}{n}{ext}"))).find(|p| !p.exists())
        }
    }
}

/// Writes every sheet of `book` in order under `path` as Origin's Sheets in Book does: each sheet, the first too, to
/// [`export_target`]. Returns the files written.
pub(crate) fn write_book_images(book: &Workbook, path: &Path, overwrite: Overwrite) -> Result<Vec<PathBuf>, String> {
    let mut path = path.to_path_buf();
    if path.extension().is_none() {
        path.set_extension("png");
    }
    let mut written = Vec::new();
    for sheet in &book.sheets {
        if let Some(target) = export_target(&path, overwrite) {
            written.push(write_worksheet_image(sheet, &target, None)?);
        }
    }
    Ok(written)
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
            all_sheets: false,
            overwrite: Overwrite::Rename,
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
                ui.horizontal(|ui| {
                    ui.label("Select Sheet(s)");
                    ui.radio_value(&mut self.all_sheets, false, format!("Current Sheet ({})", sheet.name));
                    ui.radio_value(&mut self.all_sheets, true, format!("Sheets in Book ({})", book.sheets.len()));
                });
                ui.add_enabled_ui(!self.all_sheets, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Export Area");
                        ui.radio_value(&mut self.selected_only, false, "Whole");
                        ui.add_enabled_ui(self.selection.is_some(), |ui| {
                            ui.radio_value(&mut self.selected_only, true, "Selection")
                                .on_disabled_hover_text("Select cells, rows or columns in the sheet first");
                        });
                    });
                });
                ui.add_enabled_ui(self.all_sheets, |ui| {
                    ui.horizontal(|ui| {
                        ui.label("Overwrite Existing");
                        ui.radio_value(&mut self.overwrite, Overwrite::Rename, "Auto Rename");
                        ui.radio_value(&mut self.overwrite, Overwrite::Replace, "Replace");
                        ui.radio_value(&mut self.overwrite, Overwrite::Skip, "Skip");
                    });
                });
                ui.horizontal(|ui| {
                    if ui.push_button("Save as...").clicked()
                        && let Some(path) = self.save_path(book, sheet)
                    {
                        let written = if self.all_sheets {
                            write_book_images(book, &path, self.overwrite)
                                .map(|files| (files.len(), files.into_iter().next().unwrap_or(path)))
                        } else {
                            self.write(sheet, &path).map(|p| (1, p))
                        };
                        outcome = match written {
                            Ok((1, path)) => ExportOutcome::Saved(path),
                            Ok((n, path)) => ExportOutcome::SavedWithNotes(path, vec![format!("{n} sheets")]),
                            Err(error) => ExportOutcome::Failed(error),
                        };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = ExportOutcome::Closed;
                    }
                });
            });
        if open { outcome } else { ExportOutcome::Closed }
    }

    fn save_path(&self, book: &Workbook, sheet: &Worksheet) -> Option<PathBuf> {
        let stem = if book.long_name.is_empty() { &book.name } else { &book.long_name };
        let mut chooser = crate::file_dialog::FileDialog::new()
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
        Some(area) => argos_plot::sheet_selection_image_bytes(sheet, area, ext, 300.0),
        None => argos_plot::sheet_image_bytes(sheet, ext, 300.0),
    }
    .map_err(|e| e.to_string())?;
    std::fs::write(&path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("argos-wks-image-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn book() -> Workbook {
        let mut p = argos_core::Project::new();
        let id = p.add_workbook("Assay");
        for (k, v) in [(0, 1.0), (1, 4.0)] {
            if k > 0 {
                p.workbook_mut(id).unwrap().sheets.push(Worksheet::new("Second"));
            }
            let c = argos_core::ColumnData::numeric(vec![v, v + 1.0, v + 2.0]);
            p.add_column(id, k, argos_core::Designation::Y, c).unwrap();
        }
        p.workbook(id).unwrap().clone()
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> =
            std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn sheets_in_book_rename_replace_and_skip_as_origin() {
        // Origin 2016 expWks export:=book filename:="pic": pic.png and pic1.png, again pic2.png and pic3.png;
        // replace leaves the last sheet's picture, skip the first's.
        let b = book();
        let dir = scratch("rename");
        let pic = dir.join("pic.png");
        assert_eq!(write_book_images(&b, &pic, Overwrite::Rename).unwrap().len(), 2);
        assert_eq!(names(&dir), ["pic.png", "pic1.png"]);
        write_book_images(&b, &pic, Overwrite::Rename).unwrap();
        assert_eq!(names(&dir), ["pic.png", "pic1.png", "pic2.png", "pic3.png"], "a second run as Origin's");
        let dir = scratch("replace");
        let r = dir.join("r.png");
        assert_eq!(write_book_images(&b, &r, Overwrite::Replace).unwrap(), [r.clone(), r.clone()]);
        assert_eq!(names(&dir), ["r.png"]);
        let dir = scratch("skip");
        let s = dir.join("s.png");
        assert_eq!(write_book_images(&b, &s, Overwrite::Skip).unwrap(), std::slice::from_ref(&s));
        assert!(
            write_book_images(&b, &s, Overwrite::Skip).unwrap().is_empty(),
            "an existing first file is skipped too"
        );
        // A name without an extension is a PNG before the collision checks: noext.png, noext1.png.
        let dir = scratch("noext");
        write_book_images(&b, &dir.join("noext"), Overwrite::Rename).unwrap();
        assert_eq!(names(&dir), ["noext.png", "noext1.png"]);
        assert!(write_book_images(&b, &dir.join("noext"), Overwrite::Skip).unwrap().is_empty());
        assert_eq!(export_target(&dir.join("free.png"), Overwrite::Skip), Some(dir.join("free.png")));
    }
}

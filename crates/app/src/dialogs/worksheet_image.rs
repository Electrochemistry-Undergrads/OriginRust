//! File > Export > Worksheet as Image (T97), laid out as Origin's `expWks` window and following what it was measured
//! to do (`docs/spec/workbook-model.md` 13k.4 and 13k.5): Select Sheet(s), File Name(s), Path, Overwrite Existing
//! with Auto Rename's numbering and Ask's question, Export Area, Image Size and Image Settings.

use super::export::{ExportFormat, ExportOutcome, Overwrite, depth_label};
use super::merge_graphs::folders::FolderScope;
use crate::buttons::{PushButton as _, push};
use crate::grid::BookUi;
use argos_core::sheet_print::SheetImageSelection;
use argos_core::{Document, Project, WindowId, Workbook, Worksheet};
use argos_plot::{ColorDepth, RasterOptions, SheetImageSettings, SheetImageSize, SizeUnit, TiffCompression};
use eframe::egui;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// Origin's Image Type list in its order, then Argos's SVG: (extension, label, the format that writes it).
pub(crate) const TYPES: [(&str, &str, Option<ExportFormat>); 16] = [
    ("ai", "Adobe Illustrator (*.ai)", None),
    ("bmp", "Bitmap (*.bmp)", Some(ExportFormat::Bmp)),
    ("cgm", "Computer Graphics Metafile (*.cgm)", None),
    ("dxf", "AutoCAD Drawing Interchange (*.dxf)", None),
    ("emf", "Enhanced MetaFile (*.emf)", Some(ExportFormat::Emf)),
    ("eps", "Encapsulated Postscript (*.eps)", Some(ExportFormat::Eps)),
    ("gif", "Graphics Interchange Format (*.gif)", Some(ExportFormat::Gif)),
    ("jpg", "Joint Photographic Experts Group (*.jpg,*.jpe,*.jpeg)", Some(ExportFormat::Jpeg)),
    ("pcx", "Zsoft PC Paintbrush Bitmap (*.pcx)", Some(ExportFormat::Pcx)),
    ("pdf", "Portable Document Format (*.pdf)", Some(ExportFormat::Pdf)),
    ("png", "Portable Network Graphics (*.png)", Some(ExportFormat::Png)),
    ("psd", "Adobe Photoshop (*.psd)", Some(ExportFormat::Psd)),
    ("tga", "Truevision Targa (*.tga)", Some(ExportFormat::Tga)),
    ("tif", "Tag Image File (*.tif,*.tiff)", Some(ExportFormat::Tiff)),
    ("wmf", "Windows MetaFile (*.wmf)", None),
    ("svg", "Scalable Vector Graphics (*.svg)", Some(ExportFormat::Svg)),
];

/// Origin's File Name(s) list.
const NAME_PRESETS: [&str; 5] = ["<long name>", "<short name>", "<sheet name>", "Wks##", "Wks<pound>#"];

/// Origin's Select Sheet(s).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Sheets {
    Current,
    Book,
    Folder,
    FolderRecursive,
    Project,
    Specified,
}

impl Sheets {
    const ALL: [Sheets; 6] =
        [Sheets::Current, Sheets::Book, Sheets::Folder, Sheets::FolderRecursive, Sheets::Project, Sheets::Specified];

    fn label(self) -> &'static str {
        match self {
            Sheets::Current => "Current Sheet",
            Sheets::Book => "Sheets in Book",
            Sheets::Folder => "Sheets in Folder",
            Sheets::FolderRecursive => "Sheets in Folder(Recursive)",
            Sheets::Project => "Sheets in Project",
            Sheets::Specified => "Specified",
        }
    }
}

/// Origin's Export Area.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Area {
    Visible,
    Whole,
    Selection,
}

impl Area {
    fn label(self) -> &'static str {
        match self {
            Area::Visible => "Visible",
            Area::Whole => "Whole",
            Area::Selection => "Selection",
        }
    }
}

/// The name Auto Rename tries after `stem`: the number the stem ends in (at most its last five digits) plus one, with
/// at least as many digits; a stem that ends in no digit gets "1". Reproduces every `expWks` case measured
/// (workbook-model 13k.5).
pub(crate) fn next_stem(stem: &str) -> String {
    let stem = stem.trim_end();
    let digits = stem.len() - stem.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    let width = digits.min(5);
    if width == 0 {
        return format!("{stem}1");
    }
    let (head, tail) = stem.split_at(stem.len() - width);
    let number: u32 = tail.parse().unwrap_or(0);
    format!("{head}{:0width$}", number + 1)
}

/// Where a picture goes when `path` may be taken: the path itself while it is free, else by `overwrite`; `None` is
/// skipped. Ask is answered before this is called and counts as Skip.
pub(crate) fn export_target(path: &Path, overwrite: Overwrite) -> Option<PathBuf> {
    if !path.exists() {
        return Some(path.to_path_buf());
    }
    match overwrite {
        Overwrite::Replace => Some(path.to_path_buf()),
        Overwrite::Skip | Overwrite::Ask => None,
        Overwrite::Rename => {
            let mut stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
            loop {
                stem = next_stem(&stem);
                let candidate = path.with_file_name(format!("{stem}{ext}"));
                if !candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
}

/// The file name (without extension) of picture number `index` (from 1): `<long name>` is "[book's long name, else its
/// name]sheet", `<short name>` "[book]sheet", `<sheet name>` the sheet; a run of `#` is the number with that many
/// digits and `<pound>` a "#". Characters a file name cannot hold become `_`.
pub(crate) fn picture_name(template: &str, book: &Workbook, sheet: &Worksheet, index: usize) -> String {
    let mut numbered = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '#' {
            let mut width = 1;
            while chars.next_if_eq(&'#').is_some() {
                width += 1;
            }
            numbered.push_str(&format!("{index:0width$}"));
        } else {
            numbered.push(c);
        }
    }
    let long = if book.long_name.is_empty() { &book.name } else { &book.long_name };
    numbered
        .replace("<long name>", &format!("[{long}]{}", sheet.name))
        .replace("<short name>", &format!("[{}]{}", book.name, sheet.name))
        .replace("<sheet name>", &sheet.name)
        .replace("<pound>", "#")
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}

/// What a measured picture size belongs to.
type Measured = (Sheets, (WindowId, usize), Area);

pub struct WorksheetImageDialog {
    book: WindowId,
    sheet: usize,
    sheet_name: String,
    scope: Option<FolderScope>,
    selection: Option<SheetImageSelection>,
    visible: Option<SheetImageSelection>,
    pub(crate) area: Area,
    /// Select Sheet(s).
    pub(crate) sheets: Sheets,
    /// The sheets ticked for Specified.
    pub(crate) specified: BTreeSet<(WindowId, usize)>,
    /// The extension of the chosen Image Type.
    pub(crate) ext: &'static str,
    pub(crate) file_name: String,
    pub(crate) path: String,
    pub(crate) overwrite: Overwrite,
    pub(crate) size: SheetImageSize,
    pub(crate) dpi: f64,
    /// The Color Depth; `None` is the type's own default.
    pub(crate) depth: Option<ColorDepth>,
    pub(crate) tiff: TiffCompression,
    /// The file Ask is asking about.
    asking: Option<PathBuf>,
    /// The picture's size in points, for the sheet and area it was measured for.
    natural: Option<(Measured, Option<(f64, f64)>)>,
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
            (!columns.is_empty() && rows.clone().any(|row| sheet.row_shown(row))).then_some(SheetImageSelection {
                columns,
                rows,
                only_rows: None,
                label_rows: false,
            })
        });
        let visible =
            grid.and_then(|grid| grid.visible_cells(book.active_sheet)).map(|(rows, columns)| SheetImageSelection {
                columns: columns.clone(),
                rows: 0..sheet.row_count(),
                only_rows: Some(rows.clone()),
                label_rows: true,
            });
        let folder = folder.or_else(|| std::env::current_dir().ok()).unwrap_or_default();
        Self {
            book: book.id,
            sheet: book.active_sheet,
            sheet_name: sheet.name.clone(),
            scope: None,
            selection,
            visible,
            area: Area::Whole,
            sheets: Sheets::Current,
            specified: [(book.id, book.active_sheet)].into(),
            // Origin's factory default is EPS, and File Name(s) starts as <long name>.
            ext: "eps",
            file_name: "<long name>".into(),
            path: folder.display().to_string(),
            overwrite: Overwrite::Ask,
            size: SheetImageSize::default(),
            dpi: 300.0,
            depth: None,
            tiff: TiffCompression::Lzw,
            asking: None,
            natural: None,
        }
    }

    /// The Project Explorer folder open when the window opened, for Sheets in Folder.
    pub fn with_explorer_folder(mut self, project: &Project, path: &[usize]) -> Self {
        self.scope = Some(FolderScope::new(project, path));
        self
    }

    fn format(&self) -> Option<ExportFormat> {
        TYPES.iter().find(|t| t.0 == self.ext).and_then(|t| t.2)
    }

    fn is_raster(&self) -> bool {
        self.format().is_some_and(|f| !f.depths().is_empty())
    }

    /// Origin's default Color Depth: 256 Colors, 24-bit Color for JPEG.
    fn depth(&self) -> ColorDepth {
        let depths = self.format().map_or(&[][..], ExportFormat::depths);
        match self.depth {
            Some(d) if depths.contains(&d) => d,
            _ if depths.contains(&ColorDepth::Colors256) => ColorDepth::Colors256,
            _ => ColorDepth::Bit24,
        }
    }

    fn settings(&self) -> SheetImageSettings {
        SheetImageSettings {
            dpi: self.dpi,
            size: self.size,
            raster: RasterOptions { depth: self.depth(), tiff_compression: self.tiff, ..Default::default() },
        }
    }

    fn current_sheet<'a>(&self, book: &'a Workbook) -> Option<(usize, &'a Worksheet)> {
        book.sheets
            .get(self.sheet)
            .filter(|sheet| sheet.name == self.sheet_name)
            .map(|sheet| (self.sheet, sheet))
            .or_else(|| book.sheets.iter().enumerate().find(|(_, sheet)| sheet.name == self.sheet_name))
    }

    /// The sheets Select Sheet(s) names, in the order they are written.
    pub(crate) fn chosen(&self, project: &Project) -> Vec<(WindowId, usize)> {
        let all_of = |books: Vec<WindowId>| -> Vec<(WindowId, usize)> {
            books
                .into_iter()
                .filter_map(|id| project.workbook(id))
                .flat_map(|book| (0..book.sheets.len()).map(|i| (book.id, i)))
                .collect()
        };
        match self.sheets {
            Sheets::Current => project
                .workbook(self.book)
                .and_then(|book| self.current_sheet(book))
                .map(|(i, _)| (self.book, i))
                .into_iter()
                .collect(),
            Sheets::Book => all_of(vec![self.book]),
            Sheets::Folder | Sheets::FolderRecursive => all_of(
                self.scope
                    .as_ref()
                    .map(|s| s.books(project, self.sheets == Sheets::FolderRecursive))
                    .unwrap_or_default(),
            ),
            Sheets::Project => all_of(FolderScope::new(project, &[]).books(project, true)),
            Sheets::Specified => all_of(FolderScope::new(project, &[]).books(project, true))
                .into_iter()
                .filter(|key| self.specified.contains(key))
                .collect(),
        }
    }

    /// The pictures to write: each chosen sheet with the file it is named to go to.
    fn plan(&self, project: &Project) -> Vec<((WindowId, usize), PathBuf)> {
        let folder = Path::new(self.path.trim());
        let typed = self.file_name.trim();
        // A typed extension of the chosen type is not doubled.
        let suffix = format!(".{}", self.ext);
        let typed = match typed.len().checked_sub(suffix.len()) {
            Some(at) if typed.is_char_boundary(at) && typed[at..].eq_ignore_ascii_case(&suffix) => &typed[..at],
            _ => typed,
        };
        self.chosen(project)
            .into_iter()
            .enumerate()
            .filter_map(|(k, key)| {
                let book = project.workbook(key.0)?;
                let sheet = book.sheets.get(key.1)?;
                let name = picture_name(typed, book, sheet, k + 1);
                Some((key, folder.join(format!("{name}.{}", self.ext))))
            })
            .collect()
    }

    /// The first file of the plan that Ask has to ask about: one that exists, or a name two sheets share.
    fn clash(plan: &[((WindowId, usize), PathBuf)]) -> Option<PathBuf> {
        let mut seen = BTreeSet::new();
        plan.iter().map(|p| &p.1).find(|path| path.exists() || !seen.insert(path.as_path())).cloned()
    }

    /// The part of the current sheet Export Area leaves; `None` is the whole sheet.
    fn area_selection(&self) -> Option<&SheetImageSelection> {
        if self.sheets != Sheets::Current {
            return None;
        }
        match self.area {
            Area::Visible => self.visible.as_ref(),
            Area::Whole => None,
            Area::Selection => self.selection.as_ref(),
        }
    }

    /// Writes the pictures; a taken name is handled by `overwrite`. Returns the files written.
    pub(crate) fn write_all(&self, project: &Project, overwrite: Overwrite) -> Result<Vec<PathBuf>, String> {
        if self.path.trim().is_empty() {
            return Err("choose the folder the pictures go to (Path)".into());
        }
        if self.file_name.trim().is_empty() {
            return Err("type a file name (File Name(s))".into());
        }
        if self.format().is_none() {
            return Err(format!("Argos does not write .{} files", self.ext));
        }
        let plan = self.plan(project);
        if plan.is_empty() {
            return Err("no sheet is chosen".into());
        }
        std::fs::create_dir_all(self.path.trim())
            .map_err(|e| format!("cannot use the folder '{}': {e}", self.path.trim()))?;
        let mut written = Vec::new();
        for ((book, index), path) in plan {
            let Some(sheet) = project.workbook(book).and_then(|b| b.sheets.get(index)) else { continue };
            let Some(target) = export_target(&path, overwrite) else { continue };
            let bytes = argos_plot::sheet_image_bytes_with(sheet, self.area_selection(), self.ext, &self.settings())
                .map_err(|e| format!("{}: {e}", sheet.name))?;
            std::fs::write(&target, bytes).map_err(|e| format!("{}: {e}", target.display()))?;
            written.push(target);
        }
        Ok(written)
    }

    fn finish(&self, project: &Project, overwrite: Overwrite) -> ExportOutcome {
        match self.write_all(project, overwrite) {
            Ok(files) if files.len() == 1 => ExportOutcome::Saved(files[0].clone()),
            Ok(files) => {
                let first = files.first().cloned().unwrap_or_else(|| Path::new(self.path.trim()).join("."));
                ExportOutcome::SavedWithNotes(first, vec![format!("{} sheets", files.len())])
            }
            Err(error) => ExportOutcome::Failed(error),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &Document) -> ExportOutcome {
        let project = doc.project();
        let Some(book) = project.workbook(self.book) else { return ExportOutcome::Closed };
        if self.current_sheet(book).is_none() {
            return ExportOutcome::Closed;
        }
        let mut open = true;
        let mut outcome = ExportOutcome::Open;
        let max_height = (ctx.content_rect().height() - 140.0).max(200.0);
        egui::Window::new("Export Worksheet as Image")
            .id(egui::Id::new("worksheet_image_export"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(max_height).show(ui, |ui| {
                    ui.set_width(470.0);
                    self.main_rows(ui, project);
                    egui::CollapsingHeader::new("Export Settings").show(ui, |ui| self.export_settings(ui));
                    egui::CollapsingHeader::new("Image Size").show(ui, |ui| self.image_size(ui, project));
                    egui::CollapsingHeader::new("Image Settings").show(ui, |ui| self.image_settings(ui));
                });
                ui.separator();
                if let Some(existing) = self.asking.clone() {
                    // Origin's "File Exists!" question, its words.
                    ui.strong("File Exists!");
                    ui.label(format!("Destination file already exists:\n{}", existing.display()));
                    ui.label("Would you like to replace the file?\nYes: Replace to All\nNo: Auto Rename to All");
                    ui.horizontal(|ui| {
                        if ui.push_button("Yes").clicked() {
                            outcome = self.finish(project, Overwrite::Replace);
                        }
                        if ui.push_button("No").clicked() {
                            outcome = self.finish(project, Overwrite::Rename);
                        }
                        if ui.push_button("Cancel").clicked() {
                            self.asking = None;
                        }
                    });
                    return;
                }
                ui.horizontal(|ui| {
                    let ready = self.format().is_some() && !self.path.trim().is_empty();
                    if ui.add_enabled(ready, push(egui::Button::new("OK"))).clicked() {
                        let clash =
                            (self.overwrite == Overwrite::Ask).then(|| Self::clash(&self.plan(project))).flatten();
                        match clash {
                            Some(existing) => self.asking = Some(existing),
                            None => outcome = self.finish(project, self.overwrite),
                        }
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = ExportOutcome::Closed;
                    }
                });
            });
        if open { outcome } else { ExportOutcome::Closed }
    }

    fn main_rows(&mut self, ui: &mut egui::Ui, project: &Project) {
        egui::Grid::new("wks_image_main").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("Image Type");
            let label = TYPES.iter().find(|t| t.0 == self.ext).map_or(self.ext, |t| t.1);
            egui::ComboBox::from_id_salt("wks_image_type").selected_text(label).width(320.0).show_ui(ui, |ui| {
                for (ext, label, format) in TYPES {
                    ui.add_enabled_ui(format.is_some(), |ui| {
                        ui.selectable_value(&mut self.ext, ext, label)
                            .on_disabled_hover_text("Argos does not write this type");
                    });
                }
            });
            ui.end_row();
            ui.label("Select Sheet(s)");
            egui::ComboBox::from_id_salt("wks_image_sheets").selected_text(self.sheets.label()).width(320.0).show_ui(
                ui,
                |ui| {
                    for s in Sheets::ALL {
                        ui.selectable_value(&mut self.sheets, s, s.label());
                    }
                },
            );
            ui.end_row();
            ui.label("Worksheets");
            self.worksheet_list(ui, project);
            ui.end_row();
            ui.label("File Name(s)");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.file_name).desired_width(260.0));
                egui::ComboBox::from_id_salt("wks_image_names").selected_text("").width(20.0).show_ui(ui, |ui| {
                    for preset in NAME_PRESETS {
                        if ui.selectable_label(self.file_name == preset, preset).clicked() {
                            self.file_name = preset.into();
                        }
                    }
                });
            });
            ui.end_row();
            ui.label("Path");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.path).desired_width(280.0));
                if ui.push_button("...").on_hover_text("Choose the folder").clicked()
                    && let Some(dir) = crate::file_dialog::FileDialog::new().set_title("Export folder").pick_folder()
                {
                    self.path = dir.display().to_string();
                }
            });
            ui.end_row();
            ui.label("Overwrite Existing");
            egui::ComboBox::from_id_salt("wks_image_overwrite")
                .selected_text(overwrite_label(self.overwrite))
                .width(120.0)
                .show_ui(ui, |ui| {
                    for o in [Overwrite::Rename, Overwrite::Replace, Overwrite::Skip, Overwrite::Ask] {
                        ui.selectable_value(&mut self.overwrite, o, overwrite_label(o));
                    }
                });
            ui.end_row();
        });
    }

    fn worksheet_list(&mut self, ui: &mut egui::Ui, project: &Project) {
        let name = |key: (WindowId, usize)| {
            let book = project.workbook(key.0)?;
            Some(format!("[{}]{}", book.name, book.sheets.get(key.1)?.name))
        };
        egui::ScrollArea::vertical().id_salt("wks_image_list").max_height(64.0).show(ui, |ui| {
            ui.vertical(|ui| {
                if self.sheets != Sheets::Specified {
                    for key in self.chosen(project) {
                        ui.label(name(key).unwrap_or_default());
                    }
                    return;
                }
                for book in project.workbooks() {
                    for index in 0..book.sheets.len() {
                        let key = (book.id, index);
                        let mut on = self.specified.contains(&key);
                        if ui.checkbox(&mut on, name(key).unwrap_or_default()).changed() {
                            if on {
                                self.specified.insert(key);
                            } else {
                                self.specified.remove(&key);
                            }
                        }
                    }
                }
            });
        });
    }

    fn export_settings(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("wks_image_export").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("Clip Border Width");
            ui.add_enabled(false, egui::Button::new("5"))
                .on_disabled_hover_text("Argos's pictures have no border around the sheet");
            ui.end_row();
            ui.label("Export Area");
            let current = self.sheets == Sheets::Current;
            ui.add_enabled_ui(current, |ui| {
                egui::ComboBox::from_id_salt("wks_image_area").selected_text(self.area.label()).show_ui(ui, |ui| {
                    for area in [Area::Visible, Area::Whole, Area::Selection] {
                        let can = match area {
                            Area::Visible => self.visible.is_some(),
                            Area::Whole => true,
                            Area::Selection => self.selection.is_some(),
                        };
                        ui.add_enabled_ui(can, |ui| {
                            ui.selectable_value(&mut self.area, area, area.label())
                                .on_disabled_hover_text("Select cells, rows or columns in the sheet first");
                        });
                    }
                });
            })
            .response
            .on_disabled_hover_text("More than one sheet is written whole");
            ui.end_row();
        });
    }

    fn natural_size(&mut self, project: &Project) -> Option<(f64, f64)> {
        let key = self.chosen(project).first().copied()?;
        let cache = (self.sheets, key, self.area);
        if self.natural.as_ref().is_none_or(|c| c.0 != cache) {
            let sheet = project.workbook(key.0)?.sheets.get(key.1)?;
            let size = argos_plot::sheet_selection_image_size(sheet, self.area_selection()).ok();
            self.natural = Some((cache, size));
        }
        self.natural.as_ref().and_then(|c| c.1)
    }

    fn image_size(&mut self, ui: &mut egui::Ui, project: &Project) {
        let Some(natural) = self.natural_size(project) else {
            ui.label("There is nothing to measure");
            return;
        };
        let (w0, h0) = (natural.0 / 72.0, natural.1 / 72.0);
        let (dpi, raster) = (self.dpi, self.is_raster());
        if !raster && self.size.unit == SizeUnit::Pixel {
            self.size = SheetImageSize::default();
        }
        egui::Grid::new("wks_image_size").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("Clipped Page Size");
            ui.label(format!("Width {w0:.2} inch x Height {h0:.2} inch"));
            ui.end_row();
            ui.label("Specify Size in:");
            let before = self.size.unit;
            egui::ComboBox::from_id_salt("wks_image_unit").selected_text(unit_label(self.size.unit)).show_ui(
                ui,
                |ui| {
                    for unit in [SizeUnit::Inch, SizeUnit::Cm, SizeUnit::Pixel, SizeUnit::PageRatio] {
                        ui.add_enabled_ui(raster || unit != SizeUnit::Pixel, |ui| {
                            ui.selectable_value(&mut self.size.unit, unit, unit_label(unit));
                        });
                    }
                },
            );
            let side = |by_height: bool| if by_height { h0 } else { w0 };
            if before != self.size.unit
                && let Some(v) = self.size.value
            {
                let full = side(self.size.by_height);
                self.size.value = Some(self.size.unit.from_inches(before.to_inches(v, dpi, full), dpi, full));
            }
            ui.end_row();
            ui.label("Rescaling");
            let was = self.size.by_height;
            egui::ComboBox::from_id_salt("wks_image_rescaling")
                .selected_text(if self.size.by_height { "Height" } else { "Width" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.size.by_height, false, "Width");
                    ui.selectable_value(&mut self.size.by_height, true, "Height");
                });
            if was != self.size.by_height {
                self.size.value = None;
            }
            ui.end_row();
            for by_height in [false, true] {
                ui.label(if by_height { "Fit Height" } else { "Fit Width" });
                let full = side(by_height);
                let original = self.size.unit.from_inches(full, dpi, full);
                ui.horizontal(|ui| {
                    if by_height != self.size.by_height {
                        // The other side follows the proportions.
                        let scale = self
                            .size
                            .value
                            .map_or(1.0, |v| self.size.unit.to_inches(v, dpi, side(!by_height)) / side(!by_height));
                        let v = self.size.unit.from_inches(full * scale, dpi, full);
                        ui.add_enabled(false, egui::Label::new(format!("{v:.2}")));
                        let mut auto = self.size.value.is_none();
                        ui.add_enabled(false, egui::Checkbox::new(&mut auto, "Auto"));
                        return;
                    }
                    let mut v = self.size.value.unwrap_or(original);
                    if ui
                        .add(egui::DragValue::new(&mut v).range(0.01..=100_000.0).speed(0.05).max_decimals(3))
                        .changed()
                    {
                        self.size.value = Some(v);
                    }
                    let mut auto = self.size.value.is_none();
                    if ui.checkbox(&mut auto, "Auto").changed() {
                        self.size.value = (!auto).then_some(original);
                    }
                });
                ui.end_row();
            }
            if raster {
                let (w, h) = argos_plot::sheet_picture_size(natural, self.size, dpi);
                ui.label("Pixel Size");
                ui.label(format!("Width {w} x Height {h}"));
                ui.end_row();
            }
        });
    }

    fn image_settings(&mut self, ui: &mut egui::Ui) {
        let Some(format) = self.format().filter(|_| self.is_raster()) else {
            ui.label("Argos has no options for this type");
            return;
        };
        let name = self.ext.to_ascii_uppercase();
        ui.label(format!("{name} Options"));
        egui::Grid::new("wks_image_settings").num_columns(2).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("DPI Resolution");
            let list: &[f64] = match format {
                ExportFormat::Jpeg | ExportFormat::Tiff | ExportFormat::Bmp | ExportFormat::Gif => {
                    &[72.0, 96.0, 100.0, 150.0, 300.0, 600.0, 1200.0]
                }
                _ => &[72.0, 100.0, 150.0, 300.0, 600.0, 1200.0],
            };
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut self.dpi).range(10.0..=4800.0).max_decimals(0));
                egui::ComboBox::from_id_salt("wks_image_dpi").selected_text("").width(20.0).show_ui(ui, |ui| {
                    for &d in list {
                        ui.selectable_value(&mut self.dpi, d, format!("{d}"));
                    }
                });
            });
            ui.end_row();
            if format == ExportFormat::Tiff {
                ui.label("Color Space");
                egui::ComboBox::from_id_salt("wks_image_space").selected_text("RGB").show_ui(ui, |ui| {
                    let _ = ui.selectable_label(true, "RGB");
                    for other in ["CMYK", "YCbCr"] {
                        ui.add_enabled(false, egui::Button::selectable(false, other));
                    }
                });
                ui.end_row();
            }
            ui.label("Color Depth");
            let mut depth = self.depth();
            egui::ComboBox::from_id_salt("wks_image_depth").selected_text(depth_label(depth)).show_ui(ui, |ui| {
                for &d in format.depths() {
                    if ui.selectable_value(&mut depth, d, depth_label(d)).clicked() {
                        self.depth = Some(d);
                    }
                }
            });
            ui.end_row();
            if format == ExportFormat::Tiff {
                ui.label("Compression");
                let label = |c| match c {
                    TiffCompression::None => "None",
                    TiffCompression::PackBits => "PackBits",
                    TiffCompression::Lzw => "LZW",
                };
                egui::ComboBox::from_id_salt("wks_image_tiff").selected_text(label(self.tiff)).show_ui(ui, |ui| {
                    for c in [TiffCompression::None, TiffCompression::PackBits, TiffCompression::Lzw] {
                        ui.selectable_value(&mut self.tiff, c, label(c));
                    }
                });
                ui.end_row();
            }
            if format == ExportFormat::Jpeg {
                ui.label("Compression");
                ui.add_enabled(false, egui::Button::new("0")).on_disabled_hover_text(
                    "Origin's 0 to 255 compression factor has no counterpart in Argos's encoder",
                );
                ui.end_row();
            }
        });
    }
}

fn overwrite_label(o: Overwrite) -> &'static str {
    match o {
        Overwrite::Rename => "Auto Rename",
        Overwrite::Replace => "Replace",
        Overwrite::Skip => "Skip",
        Overwrite::Ask => "Ask",
    }
}

fn unit_label(u: SizeUnit) -> &'static str {
    match u {
        SizeUnit::Inch => "inch",
        SizeUnit::Cm => "cm",
        SizeUnit::Pixel => "pixel",
        SizeUnit::PageRatio => "page ratio",
    }
}

/// Writes the worksheet picture by extension at 300 dpi and returns the actual output path.
#[cfg(test)]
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

    #[test]
    fn auto_rename_counts_on_as_expwks_does() {
        // Every stem measured with export:=book overwrite:=rename: (stem, the next two names).
        for (stem, a, b) in [
            ("pic", "pic1", "pic2"),
            ("Sheet1", "Sheet2", "Sheet3"),
            ("pic9", "pic10", "pic11"),
            ("a01", "a02", "a03"),
            ("a09", "a10", "a11"),
            ("a99", "a100", "a101"),
            ("x0", "x1", "x2"),
            ("v2.5", "v2.6", "v2.7"),
            ("run_7", "run_8", "run_9"),
            ("n 3", "n 4", "n 5"),
            ("12", "13", "14"),
            ("007", "008", "009"),
            ("b1c", "b1c1", "b1c2"),
            ("c1 ", "c2", "c3"),
            ("d-1", "d-2", "d-3"),
            ("e(1)", "e(1)1", "e(1)2"),
            ("g1000000000", "g1000000001", "g1000000002"),
            ("h999999999999", "h9999999100000", "h9999999100001"),
            ("run_0009", "run_0010", "run_0011"),
            ("x1y", "x1y1", "x1y2"),
            ("0", "1", "2"),
            ("w00099", "w00100", "w00101"),
            ("Q19999", "Q20000", "Q20001"),
            ("Q199999", "Q1100000", "Q1100001"),
            ("zz000000", "zz000001", "zz000002"),
            ("v10_", "v10_1", "v10_2"),
            ("99999", "100000", "100001"),
            ("2024-12-31", "2024-12-32", "2024-12-33"),
            ("u1234567", "u1234568", "u1234569"),
            ("abc099999", "abc0100000", "abc0100001"),
            ("x.9", "x.10", "x.11"),
            ("a b 1 2", "a b 1 3", "a b 1 4"),
            ("3.5e2", "3.5e3", "3.5e4"),
            ("ab", "ab1", "ab2"),
            ("100000", "100001", "100002"),
            ("x00", "x01", "x02"),
            ("100009", "100010", "100011"),
            ("a100000", "a100001", "a100002"),
            ("k99999", "k100000", "k100001"),
            ("99", "100", "101"),
            ("00", "01", "02"),
            ("Data_2024", "Data_2025", "Data_2026"),
            ("r 09", "r 10", "r 11"),
        ] {
            assert_eq!(next_stem(stem), a, "after {stem}");
            assert_eq!(next_stem(&next_stem(stem)), b, "after {a}");
        }
    }

    #[test]
    fn a_taken_name_is_renamed_replaced_or_skipped() {
        let dir = scratch("taken");
        let pic = dir.join("m.png");
        assert_eq!(export_target(&pic, Overwrite::Skip), Some(pic.clone()));
        std::fs::write(&pic, b"x").unwrap();
        std::fs::write(dir.join("m2.png"), b"x").unwrap();
        assert_eq!(export_target(&pic, Overwrite::Rename), Some(dir.join("m1.png")));
        std::fs::write(dir.join("m1.png"), b"x").unwrap();
        assert_eq!(export_target(&pic, Overwrite::Rename), Some(dir.join("m3.png")), "m2 is taken");
        assert_eq!(export_target(&pic, Overwrite::Replace), Some(pic.clone()));
        assert_eq!(export_target(&pic, Overwrite::Skip), None);
    }

    #[test]
    fn file_name_templates_are_filled_as_expwks_fills_them() {
        let mut b = book();
        let name = |t: &str, b: &Workbook, k| picture_name(t, b, &b.sheets[1], k);
        b.long_name.clear();
        assert_eq!(name("<long name>", &b, 1), "[Book1]Second", "no long name: the short one");
        b.long_name = "Long B".into();
        assert_eq!(name("<long name>", &b, 1), "[Long B]Second");
        assert_eq!(name("<short name>", &b, 1), "[Book1]Second");
        assert_eq!(name("<sheet name>", &b, 1), "Second");
        assert_eq!(name("Wks##", &b, 3), "Wks03");
        assert_eq!(name("Wks<pound>#", &b, 3), "Wks#3");
        assert_eq!(name("#1", &b, 2), "21");
        assert_eq!(name("a/b", &b, 1), "a_b");
    }
}

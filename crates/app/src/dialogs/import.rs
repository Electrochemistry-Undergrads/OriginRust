//! The import window: choose how files are read, see a preview of the
//! result, then import all chosen files with the same settings.

use super::import_columns::ImportColumns;
use super::import_theme::{ThemeRow, Themed};
use crate::buttons::{PushButton as _, push};
use argos_core::template::Template;
use argos_io::ascii::{AsciiOptions, Delimiter, Thousands, parse_widths};
use argos_io::batch::{ImportMode, PlaceOptions};
use argos_io::chi::ChiOptions;
use argos_io::themes::{self, AsciiSettings, ChiSettings};
use argos_io::{ImportKind, Imported, IoError};
use eframe::egui::{self, Color32, DragValue, RichText};
use egui_extras::{Column as TableColumn, TableBuilder};
use std::io::Read;
use std::path::{Path, PathBuf};

/// How much of the start of a file is looked at to detect the separator and header lines.
const DETECT_BYTES: u64 = 256 * 1024;

/// Rows of the preview table.
const PREVIEW_ROWS: usize = 40;

pub struct ImportDialog {
    pub(super) files: Vec<PathBuf>,
    /// The file shown in the preview.
    pub(super) current: usize,
    pub(super) kind: ImportKind,
    pub(super) chi: ChiOptions,
    pub(super) ascii: AsciiOptions,
    pub(super) partial_except_first: bool,
    pub(super) other_delimiter: String,
    /// Remember this choice while switching between a delimiter set and a whole string.
    pub(super) combine_delimiters: bool,
    /// The column widths typed for the Fixed Width delimiter.
    pub(super) fixed_widths: String,
    /// Make a graph of every imported file.
    pub(super) plot: bool,
    /// The graph template; `None` uses what the importer suggests for each file.
    pub(super) template: Option<Template>,
    /// Where the data goes: a new book, or into the sheet that is active in the project.
    pub(super) mode: ImportMode,
    /// Name of the active sheet (book and sheet), when there is one to put data into.
    pub(super) target: Option<String>,
    pub(super) preview: Option<Result<Imported, String>>,
    /// What detection found for the file and options it was computed for, so that it is not
    /// repeated every frame.
    detection: Option<DetectionCache>,
    pub(super) columns: ImportColumns,
    pub(super) preview_sheet: usize,
    /// How many times detection has run (for tests).
    detect_runs: usize,
    /// The node of the tree at the left that is shown.
    pub(super) page: ImportPage,
    /// The Dialog Theme row (T46).
    pub themes: ThemeRow,
    /// A failure to record `<last used>` at OK, for the application to log.
    theme_warning: Option<String>,
    /// Re-Import... by changing options (T98): OK replaces the data of this book with the first file's instead of
    /// importing.
    pub reimport_into: Option<argos_core::WindowId>,
}

/// The nodes of the tree at the left: "Import Options" and its groups.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ImportPage {
    Options,
    ImportMode,
    HeaderLines,
    ColumnDesignation,
    PartialImport,
    Miscellaneous,
    DataImportOptions,
    FileInfo,
}

impl ImportPage {
    const ALL: [ImportPage; 8] = [
        ImportPage::Options,
        ImportPage::ImportMode,
        ImportPage::HeaderLines,
        ImportPage::ColumnDesignation,
        ImportPage::PartialImport,
        ImportPage::Miscellaneous,
        ImportPage::DataImportOptions,
        ImportPage::FileInfo,
    ];

    fn label(self) -> &'static str {
        match self {
            ImportPage::Options => "Import Options",
            ImportPage::ImportMode => "Import Mode",
            ImportPage::HeaderLines => "Header Lines",
            ImportPage::ColumnDesignation => "Column Designation",
            ImportPage::PartialImport => "Partial Import",
            ImportPage::Miscellaneous => "Miscellaneous",
            ImportPage::DataImportOptions => "(Re)Naming Worksheet and Workbook",
            ImportPage::FileInfo => "File Info and Parameters",
        }
    }
}

struct DetectionCache {
    file: PathBuf,
    options: AsciiOptions,
    detected: Option<argos_io::ascii::Detected>,
}

/// Runs detection on the first part of a file only, cut at a line end.
fn detect_in_prefix(path: &Path, options: &AsciiOptions) -> Option<argos_io::ascii::Detected> {
    let mut bytes = Vec::new();
    std::fs::File::open(path).ok()?.take(DETECT_BYTES).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64 == DETECT_BYTES {
        if bytes.starts_with(&[0xFF, 0xFE]) || bytes.starts_with(&[0xFE, 0xFF]) {
            bytes.truncate(bytes.len() & !1);
        } else if let Some(end) = bytes.iter().rposition(|b| *b == b'\n') {
            bytes.truncate(end + 1);
        } else if let Err(e) = std::str::from_utf8(&bytes)
            && e.error_len().is_none()
        {
            // One very long line: only drop a character that the cut left incomplete.
            bytes.truncate(e.valid_up_to());
        }
    }
    let text = argos_io::decode_text(&bytes, path).ok()?;
    Some(argos_io::ascii::detect(&text, options))
}

/// The files that were read, and how they go into the project. Files that could not be read are
/// in `errors`.
pub struct ImportRequest {
    pub items: Vec<Imported>,
    pub errors: Vec<String>,
    pub plot: bool,
    pub template: Option<Template>,
    pub mode: ImportMode,
    pub place: PlaceOptions,
}

/// What the dialog wants the application to do after a frame.
pub enum ImportOutcome {
    /// Keep showing the dialog.
    Open,
    Cancelled,
    /// The user pressed OK: import and close.
    Done(ImportRequest),
}

impl ImportDialog {
    pub fn new(files: Vec<PathBuf>) -> Self {
        ImportDialog {
            files,
            current: 0,
            kind: ImportKind::Auto,
            chi: ChiOptions::default(),
            ascii: AsciiOptions::default(),
            partial_except_first: false,
            other_delimiter: "|".to_string(),
            combine_delimiters: false,
            fixed_widths: "10".to_string(),
            plot: true,
            mode: ImportMode::NewBook,
            target: None,
            template: None,
            preview: None,
            detection: None,
            columns: ImportColumns::default(),
            preview_sheet: 0,
            detect_runs: 0,
            page: ImportPage::Options,
            themes: ThemeRow::new("import_dialog"),
            theme_warning: None,
            reimport_into: None,
        }
    }

    /// The text controls and options as a theme stores them (the file list and the target are not
    /// part of it).
    fn ascii_settings(&self) -> AsciiSettings {
        AsciiSettings {
            data_type: self.kind,
            ascii: self.ascii.clone(),
            partial_except_first: self.partial_except_first,
            other_delimiter: self.other_delimiter.clone(),
            combine_delimiters: self.combine_delimiters,
            fixed_widths: self.fixed_widths.clone(),
            mode: self.mode,
            plot: self.plot,
        }
    }

    fn chi_settings(&self) -> ChiSettings {
        ChiSettings { chi: self.chi.clone(), mode: self.mode, plot: self.plot }
    }

    /// The failure of the last OK to record `<last used>`, once.
    pub fn take_theme_warning(&mut self) -> Option<String> {
        self.theme_warning.take()
    }

    /// The entry shown in the Dialog Theme list (for tests).
    #[cfg(test)]
    pub fn theme_entry(&self) -> &str {
        self.themes.selected()
    }

    /// The id of the Save As window (for tests).
    #[cfg(test)]
    pub fn theme_prompt_id(&self) -> egui::Id {
        self.themes.prompt_id()
    }

    /// Whether the Save As window is open (for tests).
    #[cfg(test)]
    pub fn theme_prompt_open(&self) -> bool {
        self.themes.prompt_open()
    }

    /// The saved names in the Dialog Theme list (for tests).
    #[cfg(test)]
    pub fn theme_names(&self) -> &[String] {
        self.themes.names()
    }

    /// The message under the Dialog Theme row (for tests).
    #[cfg(test)]
    pub fn theme_message(&self) -> Option<&str> {
        self.themes.message()
    }

    /// Everything a theme stores, and the files and target it must not (for tests).
    #[cfg(test)]
    pub fn theme_state(&self) -> (AsciiSettings, ChiSettings) {
        (self.ascii_settings(), self.chi_settings())
    }

    /// Starts the window from a book's saved reader settings (T98, Re-Import...) instead of `<last used>`.
    pub fn start_from(&mut self, kind: ImportKind, ascii: AsciiOptions, chi: ChiOptions) {
        (self.kind, self.ascii, self.chi) = (kind, ascii, chi);
        self.columns.clear();
        self.preview = None;
    }

    /// Changes the options as the controls would (for tests).
    #[cfg(test)]
    pub fn edit_options(&mut self, change: impl FnOnce(&mut ImportKind, &mut AsciiOptions, &mut ChiOptions)) {
        change(&mut self.kind, &mut self.ascii, &mut self.chi);
        self.columns.clear();
        self.preview = None;
    }

    /// The files in the list (for tests).
    #[cfg(test)]
    pub fn file_list(&self) -> &[PathBuf] {
        &self.files
    }

    /// File > Import > Comma Delimited (CSV): the delimiter starts as comma instead of detected.
    pub fn preset_comma(&mut self) {
        self.ascii.delimiter = Delimiter::Comma;
    }

    /// Starts on the Data Import Options node of the tree (`--show import-data-options:FILE`).
    pub fn show_data_import_options(&mut self) {
        self.page = ImportPage::DataImportOptions;
    }

    /// The delimiter the text import starts with.
    #[cfg(test)]
    pub fn delimiter(&self) -> Delimiter {
        self.ascii.delimiter.clone()
    }

    pub(super) fn read_unfiltered(&self, index: usize) -> Result<Imported, String> {
        argos_io::import_file(&self.files[index], self.kind, &self.chi, &self.ascii_for_file(index))
            .map_err(|e| e.to_string())
    }

    pub(super) fn read(&self, index: usize) -> Result<Imported, String> {
        let mut imported = self.read_unfiltered(index)?;
        let selection = self.columns.selection_for_sheets(&self.files[index], 0..imported.workbook.sheets.len());
        argos_io::apply_import_column_selection(&mut imported, &selection).map_err(|e| e.to_string())?;
        Ok(imported)
    }

    /// Restore this source's choices when its reader settings are reopened.
    pub fn restore_columns(&mut self, selection: std::collections::BTreeMap<usize, Vec<usize>>) {
        if let Some(path) = self.files.first() {
            self.columns.restore(path, selection);
        }
    }

    fn ascii_for_file(&self, index: usize) -> AsciiOptions {
        if index == 0 && self.partial_except_first { self.ascii.without_partial_import() } else { self.ascii.clone() }
    }

    pub fn show(&mut self, ctx: &egui::Context, target: Option<&str>) -> ImportOutcome {
        self.target = target.map(str::to_string);
        if self.files.is_empty() {
            return ImportOutcome::Cancelled;
        }
        self.current = self.current.min(self.files.len() - 1);
        if self.preview.is_none() {
            self.preview = Some(self.read_unfiltered(self.current));
        }
        if let Some(Ok(imported)) = &self.preview {
            for (sheet, data) in imported.workbook.sheets.iter().enumerate() {
                self.columns.remember(&self.files[self.current], sheet, data.columns.len());
            }
        }
        let before = (self.current, self.kind, self.chi.clone(), self.ascii.clone(), self.partial_except_first);

        let mut open = true;
        let mut outcome = ImportOutcome::Open;
        egui::Window::new("Import ASCII: impASC")
            .id(egui::Id::new("import_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([760.0, 640.0])
            .max_size((ctx.content_rect().size() - egui::vec2(24.0, 48.0)).max(egui::vec2(320.0, 260.0)))
            .constrain_to(ctx.content_rect().shrink(8.0))
            .show(ctx, |ui| {
                // Windows order at the bottom right: OK, Cancel.
                egui::TopBottomPanel::bottom("import_buttons").show_inside(ui, |ui| {
                    ui.add_space(6.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        // Origin's impASC window has OK and Cancel only (no Apply); the layout runs right to left.
                        if ui.push_button("Cancel").clicked() {
                            outcome = ImportOutcome::Cancelled;
                        }
                        if ui.add_enabled(self.columns.can_import(&self.files), push(egui::Button::new("OK"))).clicked()
                        {
                            outcome = self.confirm();
                        }
                        if self.files.len() > 1 {
                            ui.weak(format!("{} files are imported with these options", self.files.len()));
                        }
                    });
                });
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    if let Some(command) = self.themes.ui(ui) {
                        self.run_theme_command(command);
                    }
                    self.files_ui(ui);
                    ui.separator();
                    // The tree of option groups at the left, the controls of the chosen group at
                    // the right.
                    let options_height = (ui.available_height() - 190.0).clamp(85.0, 235.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), options_height),
                        egui::Layout::left_to_right(egui::Align::Min),
                        |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(170.0);
                                ui.set_max_width(170.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("import_tree")
                                    .max_height(options_height)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| self.tree_ui(ui));
                            });
                            ui.separator();
                            ui.vertical(|ui| {
                                egui::ScrollArea::both()
                                    .id_salt("import_page")
                                    .max_height(options_height)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| self.page_ui(ui));
                            });
                        },
                    );
                    ui.separator();
                    self.preview_ui(ui);
                });
            });

        if before != (self.current, self.kind, self.chi.clone(), self.ascii.clone(), self.partial_except_first) {
            if (before.1, &before.2, &before.3, before.4)
                != (self.kind, &self.chi, &self.ascii, self.partial_except_first)
            {
                self.columns.clear();
            }
            if before.0 != self.current {
                self.preview_sheet = 0;
            }
            self.preview = None;
            ctx.request_repaint();
        }
        if !open {
            outcome = ImportOutcome::Cancelled;
        }
        outcome
    }

    /// OK: imports the files and remembers the settings as `<last used>`.
    pub(super) fn confirm(&mut self) -> ImportOutcome {
        self.confirm_themes();
        self.run()
    }

    /// Remembers the settings as `<last used>` (OK, and Finish in the wizard).
    pub(super) fn confirm_themes(&mut self) {
        self.theme_warning = self.record_last_used();
    }

    pub(super) fn run(&self) -> ImportOutcome {
        let mut items = Vec::new();
        let mut errors = Vec::new();
        for i in 0..self.files.len() {
            match self.read(i) {
                Ok(imported) => items.push(imported),
                Err(e) => errors.push(e),
            }
        }
        ImportOutcome::Done(self.request(items, errors))
    }

    pub(super) fn request(&self, items: Vec<Imported>, errors: Vec<String>) -> ImportRequest {
        ImportRequest {
            items,
            errors,
            plot: self.plot,
            template: self.template,
            mode: usable_mode(self.mode, self.target.is_some()),
            place: PlaceOptions {
                // The sheet names of other formats (CH Instruments) are not the file name's business.
                rename_sheet: self.ascii.rename_sheet || self.shown_format() != "ascii",
            },
        }
    }

    fn files_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Files:");
            let mut remove = None;
            for (i, f) in self.files.iter().enumerate() {
                let name = f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let response = ui.selectable_label(i == self.current, name).on_hover_text(f.display().to_string());
                if response.clicked() {
                    self.current = i;
                }
                response.context_menu(|ui| {
                    if ui.push_button("Remove from the list").clicked() {
                        remove = Some(i);
                        ui.close();
                    }
                });
            }
            if let Some(i) = remove {
                self.files.remove(i);
                self.preview = None;
            }
            if ui.small_push_button("Add files...").clicked()
                && let Some(more) = crate::file_dialog::FileDialog::new().set_title("Add data files").pick_files()
            {
                self.files.extend(more);
            }
        });
    }

    /// The detected settings of the current file, recomputed only when the file or the options
    /// have changed since the last call.
    pub(super) fn detected(&mut self) -> Option<argos_io::ascii::Detected> {
        let options = self.ascii_for_file(self.current);
        let file = self.files.get(self.current)?;
        let fresh = matches!(&self.detection, Some(c) if c.file == *file && c.options == options);
        if !fresh {
            self.detect_runs += 1;
            self.detection =
                Some(DetectionCache { file: file.clone(), detected: detect_in_prefix(file, &options), options });
        }
        self.detection.as_ref().and_then(|c| c.detected.clone())
    }

    /// What the format drop-down and the detection say about the files: "chi", "ascii" or "".
    pub(super) fn shown_format(&self) -> &'static str {
        match (&self.preview, self.kind) {
            (_, ImportKind::Chi) => "chi",
            (_, ImportKind::Ascii) => "ascii",
            (Some(Ok(p)), ImportKind::Auto) => p.format,
            _ => "",
        }
    }

    /// The tree at the left: "Import Options" with its groups below it.
    fn tree_ui(&mut self, ui: &mut egui::Ui) {
        for page in ImportPage::ALL {
            let indent = if page == ImportPage::Options { 0.0 } else { 16.0 };
            ui.horizontal(|ui| {
                ui.add_space(indent);
                let text = if page == ImportPage::Options {
                    RichText::new(page.label()).strong()
                } else {
                    RichText::new(page.label())
                };
                if ui
                    .add(egui::Button::selectable(self.page == page, text).truncate())
                    .on_hover_text(page.label())
                    .clicked()
                {
                    self.page = page;
                }
            });
        }
    }

    fn page_ui(&mut self, ui: &mut egui::Ui) {
        match self.page {
            ImportPage::Options => self.options_page(ui),
            ImportPage::ImportMode => self.import_mode_page(ui),
            ImportPage::FileInfo => self.file_info_page(ui),
            ImportPage::DataImportOptions => self.data_import_page(ui),
            ImportPage::Miscellaneous => {
                self.ascii_page(ui);
                self.chi_group(ui);
            }
            _ => self.ascii_page(ui),
        }
    }

    /// Import Options: how to read the files, and the separator between the columns.
    fn options_page(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.label("Read the files as");
            ui.selectable_value(&mut self.kind, ImportKind::Auto, "Detect");
            ui.selectable_value(&mut self.kind, ImportKind::Chi, "CH Instruments");
            ui.selectable_value(&mut self.kind, ImportKind::Ascii, "Delimited text");
        });
        ui.add_space(4.0);
        if self.shown_format() == "ascii" {
            // Origin's Import Options > Add Sparklines (T231).
            ui.horizontal(|ui| {
                ui.label("Add Sparklines");
                egui::ComboBox::from_id_salt("import-add-sparklines")
                    .selected_text(self.ascii.sparklines.label())
                    .show_ui(ui, |ui| {
                        use argos_io::ascii::AddSparklines;
                        for s in [AddSparklines::No, AddSparklines::Yes, AddSparklines::Auto] {
                            ui.selectable_value(&mut self.ascii.sparklines, s, s.label());
                        }
                    });
            });
            self.ascii_page(ui);
        } else {
            ui.add_enabled_ui(false, |ui| ui.label("The separator applies to delimited text files."));
        }
    }

    /// Import Mode: where the data goes, and the graph made after the import.
    fn import_mode_page(&mut self, ui: &mut egui::Ui) {
        let suggested = match &self.preview {
            Some(Ok(p)) => format!("Suggested ({})", p.suggested_template.label()),
            _ => "Suggested".to_string(),
        };
        mode_and_graph_controls(
            ui,
            ModeControls {
                mode: &mut self.mode,
                target: self.target.as_deref(),
                plot: &mut self.plot,
                template: &mut self.template,
                suggested,
                replaces: self.reimport_into.is_some(),
            },
        );
    }

    /// (Re)Naming Worksheet and Workbook: whether the imported sheet and book are named from the
    /// file name (both on in Origin).
    fn data_import_page(&mut self, ui: &mut egui::Ui) {
        let ascii = self.shown_format() == "ascii";
        ui.add_enabled_ui(ascii, |ui| {
            let o = &mut self.ascii;
            // Trim Filename From/To (Origin's rule, import-ascii.md): 1-based characters, negative
            // from the end, To 0 to the end; the sheet uses the name without extension, the book
            // title the name with it.
            let trim = |ui: &mut egui::Ui, on: bool, range: &mut (i32, i32), id: &str| {
                ui.add_enabled_ui(on, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_space(18.0);
                        ui.label("Trim Filename From");
                        ui.add(egui::DragValue::new(&mut range.0).range(-260..=260)).on_hover_text(id);
                        ui.label("To");
                        ui.add(egui::DragValue::new(&mut range.1).range(-260..=260))
                            .on_hover_text("0 keeps the name to its end; negative numbers count from the end");
                    });
                });
            };
            ui.checkbox(&mut o.rename_sheet, "Rename Sheet with (Partial) Filename");
            trim(
                ui,
                o.rename_sheet,
                &mut o.sheet_name_range,
                "first character of the file name (without extension) kept for the sheet",
            );
            ui.checkbox(&mut o.rename_book, "Rename Book with (Partial) Filename");
            trim(
                ui,
                o.rename_book,
                &mut o.book_name_range,
                "first character of the file name (with extension) kept for the book title",
            );
        });
        if !ascii {
            ui.weak("The naming options apply to delimited text files.");
        }
    }

    /// File Info and Parameters: the header entries the importer found in the current file.
    fn file_info_page(&mut self, ui: &mut egui::Ui) {
        match &self.preview {
            Some(Ok(p)) if !p.meta.is_empty() => {
                ui.weak(format!("{} entries in the header of the file shown in the preview", p.meta.len()));
                for (k, v) in &p.meta {
                    ui.horizontal(|ui| {
                        ui.weak(k);
                        ui.label(v);
                    });
                }
            }
            _ => {
                ui.weak("The file has no header entries.");
            }
        }
    }

    /// The CH Instruments options (Miscellaneous), when the files are read as CH Instruments.
    pub(super) fn chi_group(&mut self, ui: &mut egui::Ui) {
        ui.add_space(6.0);
        ui.strong("CH Instruments");
        if self.shown_format() != "chi" {
            ui.add_enabled_ui(false, |ui| ui.label("These options apply to CH Instruments files."));
            return;
        }
        ui.checkbox(&mut self.chi.split_scans, "Split cyclic voltammetry into scans");
        ui.checkbox(
            &mut self.chi.split_segments,
            "Add a sheet with each charge and discharge segment (chronopotentiometry)",
        );
        ui.checkbox(&mut self.chi.add_milliamp, "Add the current in mA");
        ui.checkbox(&mut self.chi.add_charge, "Add the charge to current-vs-time files");
        ui.checkbox(&mut self.chi.invert_current, "Invert the sign of the current");
        ui.checkbox(&mut self.chi.exact_time, "Recompute rounded times from the sampling interval").on_hover_text(
            "The file prints times with 4 significant digits (whole seconds above 1000 s). \
             When every time fits the sampling interval in the file header, the exact times are used.",
        );
    }

    /// The groups of delimited-text options: the separator (Import Options), Header Lines,
    /// Column Designation, Partial Import and the number and date options (Miscellaneous).
    pub(super) fn ascii_page(&mut self, ui: &mut egui::Ui) {
        let page = self.page;
        if self.shown_format() != "ascii" {
            if page != ImportPage::Miscellaneous {
                ui.add_enabled_ui(false, |ui| ui.label("These options apply to delimited text files."));
            }
            return;
        }
        let detected = if matches!(self.preview, Some(Ok(_))) { self.detected() } else { None };
        let o = &mut self.ascii;
        egui::Grid::new(("ascii_options", page as u8)).num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
            if matches!(page, ImportPage::Options) {
                if let Delimiter::AnyOf { combine, .. } = &o.delimiter {
                    self.combine_delimiters = *combine;
                }
                ui.label("Delimiter");
                ui.horizontal(|ui| {
                    let name = |d: &Delimiter| match d {
                        Delimiter::Auto => "Detect",
                        Delimiter::Comma => "Comma",
                        Delimiter::Tab => "Tab",
                        Delimiter::Semicolon => "Semicolon",
                        Delimiter::Whitespace => "Tab/Space",
                        Delimiter::Space => "Space",
                        Delimiter::Other(_) | Delimiter::AnyOf { .. } => "Other",
                        Delimiter::Multi(_) => "Multiple Characters",
                        Delimiter::Fixed(_) => "Fixed Width",
                    };
                    egui::ComboBox::from_id_salt("ascii_delimiter").selected_text(name(&o.delimiter)).show_ui(
                        ui,
                        |ui| {
                            for d in [
                                Delimiter::Auto,
                                Delimiter::Comma,
                                Delimiter::Tab,
                                Delimiter::Semicolon,
                                Delimiter::Whitespace,
                                Delimiter::Space,
                            ] {
                                let label = name(&d);
                                ui.selectable_value(&mut o.delimiter, d, label);
                            }
                            let is_other = matches!(o.delimiter, Delimiter::Other(_) | Delimiter::AnyOf { .. });
                            if ui.selectable_label(is_other, "Other").clicked() && !is_other {
                                o.delimiter = Delimiter::AnyOf {
                                    chars: if self.other_delimiter.is_empty() { "|".into() } else { self.other_delimiter.clone() },
                                    combine: self.combine_delimiters,
                                };
                            }
                            if ui.selectable_label(matches!(o.delimiter, Delimiter::Multi(_)), "Multiple Characters").clicked() {
                                o.delimiter = Delimiter::Multi(if self.other_delimiter.is_empty() { "|".into() } else { self.other_delimiter.clone() });
                            }
                            let is_fixed = matches!(o.delimiter, Delimiter::Fixed(_));
                            if ui.selectable_label(is_fixed, "Fixed Width").clicked() && !is_fixed {
                                o.delimiter = Delimiter::Fixed(parse_widths(&self.fixed_widths).unwrap_or(vec![10]));
                            }
                        },
                    );
                    match &o.delimiter {
                        Delimiter::Other(_) | Delimiter::AnyOf { .. } => {
                            ui.add(egui::TextEdit::singleline(&mut self.other_delimiter).desired_width(48.0))
                                .on_hover_text("Each character is a separate delimiter");
                            // An empty field keeps the last delimiter that was typed.
                            if !self.other_delimiter.is_empty() {
                                o.delimiter = Delimiter::AnyOf { chars: self.other_delimiter.clone(), combine: self.combine_delimiters };
                            }
                        }
                        Delimiter::Multi(_) => {
                            ui.add(egui::TextEdit::singleline(&mut self.other_delimiter).desired_width(64.0))
                                .on_hover_text("The exact sequence that separates fields");
                            if !self.other_delimiter.is_empty() {
                                o.delimiter = Delimiter::Multi(self.other_delimiter.clone());
                            }
                        }
                        Delimiter::Fixed(_) => {
                            ui.label("Widths");
                            ui.add(egui::TextEdit::singleline(&mut self.fixed_widths).desired_width(110.0))
                                .on_hover_text(
                                    "The width of each column in characters, separated by commas; the last width repeats",
                                );
                            // Text that is not a list of widths keeps the last list that was valid.
                            if let Some(widths) = parse_widths(&self.fixed_widths) {
                                o.delimiter = Delimiter::Fixed(widths);
                            }
                        }
                        Delimiter::Auto => {
                            if let Some(d) = &detected {
                                ui.weak(format!("found: {}", name(&d.delimiter).to_lowercase()));
                            }
                        }
                        _ => {}
                    }
                });
                ui.end_row();
                if let Delimiter::AnyOf { combine, .. } = &mut o.delimiter {
                    ui.label("");
                    ui.checkbox(&mut self.combine_delimiters, "Treat Consecutive Delimiters as One");
                    *combine = self.combine_delimiters;
                    ui.end_row();
                }
            }
            if page == ImportPage::HeaderLines {
                header_line_rows(
                    ui,
                    HeaderLines {
                        header_lines: &mut o.header_lines,
                        long_name_line: &mut o.long_name_line,
                        units_line: &mut o.units_line,
                        comments_line: &mut o.comments_line,
                        comments_to: Some((&mut o.comments_to, detected.as_ref().map(|d| d.comments_to))),
                        short_name_line: &mut o.short_name_line,
                    },
                    detected.as_ref().map(|d| [d.header_lines, d.long_name_line, d.units_line, d.comments_line]),
                );
            }
            if page == ImportPage::ColumnDesignation {
                ui.label("Columns");
                ui.checkbox(&mut o.first_column_x, "The first column is X");
                ui.end_row();
            }
            if page == ImportPage::PartialImport {
                ui.label("Apply selection");
                ui.checkbox(&mut self.partial_except_first, "All files except first");
                ui.end_row();
                selection_rows(ui, &mut o.skip_rows, &mut o.rows, &mut o.columns);
            }
            if page == ImportPage::Miscellaneous {
                ui.label("Numbers");
                ui.checkbox(&mut o.decimal_comma, "Comma as decimal separator");
                ui.end_row();
                ui.label("Thousands separator");
                ui.horizontal(|ui| {
                    let name = |t: Thousands| match t {
                        Thousands::Auto => "Detect",
                        Thousands::Off => "None",
                        Thousands::Comma => "Comma (1,234.5)",
                        Thousands::Dot => "Dot (1.234,5)",
                        Thousands::Space => "Space (1 234,5)",
                        Thousands::Apostrophe => "Apostrophe (1'234.5)",
                    };
                    egui::ComboBox::from_id_salt("ascii_thousands").selected_text(name(o.thousands)).show_ui(
                        ui,
                        |ui| {
                            for t in [
                                Thousands::Auto,
                                Thousands::Off,
                                Thousands::Comma,
                                Thousands::Dot,
                                Thousands::Space,
                                Thousands::Apostrophe,
                            ] {
                                ui.selectable_value(&mut o.thousands, t, name(t));
                            }
                        },
                    );
                    if let (Thousands::Auto, Some(d)) = (o.thousands, &detected)
                        && d.thousands != Thousands::Off
                    {
                        ui.weak(format!("found: {}", name(d.thousands).to_lowercase()));
                    }
                });
                ui.end_row();
                // Origin's Miscellaneous > Non-numeric (NonNum, T312).
                ui.label("Text in a numeric column");
                egui::ComboBox::from_id_salt("ascii_non_numeric").selected_text(o.non_numeric.label()).show_ui(
                    ui,
                    |ui| {
                        for n in argos_io::ascii::NonNumeric::ALL {
                            ui.selectable_value(&mut o.non_numeric, n, n.label());
                        }
                    },
                );
                ui.end_row();
                // Origin's Miscellaneous > Remove Leading Zeros (LeadingZeros, on by default, T688).
                ui.label("");
                ui.checkbox(&mut o.remove_leading_zeros, "Remove leading zeros (007 is read as 7)");
                ui.end_row();
                ui.label("Dates and times");
                let mut as_text = o.dates == argos_io::ascii::DateImport::AsText;
                if ui.checkbox(&mut as_text, "Keep as text").changed() {
                    o.dates =
                        if as_text { argos_io::ascii::DateImport::AsText } else { argos_io::ascii::DateImport::Detect };
                }
                ui.end_row();
            }
        });
    }

    pub(super) fn preview_ui(&mut self, ui: &mut egui::Ui) {
        let imported = match &self.preview {
            Some(Ok(p)) => p,
            Some(Err(e)) => {
                ui.colored_label(Color32::from_rgb(170, 30, 30), format!("This file cannot be read: {e}"));
                return;
            }
            None => return,
        };
        for w in &imported.warnings {
            ui.colored_label(Color32::from_rgb(170, 100, 0), format!("Note: {w}"));
        }
        let book = &imported.workbook;
        if book.sheets.is_empty() {
            ui.label("The file has no data.");
            return;
        }
        self.preview_sheet = self.preview_sheet.min(book.sheets.len() - 1);
        if book.sheets.len() > 1 {
            ui.horizontal(|ui| {
                ui.label("Preview sheet");
                egui::ComboBox::from_id_salt("import_preview_sheet")
                    .selected_text(&book.sheets[self.preview_sheet].name)
                    .show_ui(ui, |ui| {
                        for (index, sheet) in book.sheets.iter().enumerate() {
                            ui.selectable_value(&mut self.preview_sheet, index, &sheet.name);
                        }
                    });
            });
        }
        let sheet = &book.sheets[self.preview_sheet];
        let path = &self.files[self.current];
        self.columns.batch_controls(ui, path, self.preview_sheet, self.files.len());
        self.columns.controls(ui, path, self.preview_sheet, sheet.columns.len());
        let more_sheets = if book.sheets.len() > 1 { format!(", {} sheets", book.sheets.len()) } else { String::new() };
        ui.weak(format!(
            "Preview of sheet '{}': {} columns, {} rows{more_sheets}",
            sheet.name,
            sheet.columns.len(),
            sheet.row_count()
        ));
        let rows = sheet.row_count().min(PREVIEW_ROWS);
        egui::ScrollArea::horizontal().id_salt("import_preview_scroll").auto_shrink([false, false]).show(ui, |ui| {
            let mut table =
                TableBuilder::new(ui).id_salt("import_preview").striped(true).resizable(true).min_scrolled_height(0.0);
            for _ in &sheet.columns {
                table = table.column(TableColumn::initial(160.0).range(110.0..=360.0).clip(true));
            }
            table
                .header(76.0, |mut header| {
                    for (column, c) in sheet.columns.iter().enumerate() {
                        header.col(|ui| {
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let tag = c.designation.tag();
                                let head = if tag.is_empty() {
                                    c.short_name.clone()
                                } else {
                                    format!("{}({tag})", c.short_name)
                                };
                                self.columns.checkbox(ui, path, self.preview_sheet, column, &format!("Import {head}"));
                                ui.add(egui::Label::new(&c.long_name).truncate()).on_hover_text(&c.long_name);
                                ui.add(egui::Label::new(&c.units).truncate()).on_hover_text(&c.units);
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(c.comments.lines().next().unwrap_or_default()).weak(),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&c.comments);
                            });
                        });
                    }
                })
                .body(|body| {
                    body.rows(18.0, rows, |mut row| {
                        let r = row.index();
                        for c in &sheet.columns {
                            row.col(|ui| {
                                let text = if r < c.len() { c.cell_text(r) } else { String::new() };
                                ui.add(egui::Label::new(&text).truncate()).on_hover_text(&text);
                            });
                        }
                    });
                });
        });
    }
}

/// The header-line options that the ASCII and the Excel import share.
pub(super) struct HeaderLines<'a> {
    pub header_lines: &'a mut Option<usize>,
    pub long_name_line: &'a mut Option<usize>,
    pub units_line: &'a mut Option<usize>,
    pub comments_line: &'a mut Option<usize>,
    /// The last comments line and what detection found (T299; the text import only).
    pub comments_to: Option<(&'a mut Option<usize>, Option<usize>)>,
    pub short_name_line: &'a mut usize,
}

/// The rows of the Header Lines page (inside a two-column grid): header lines, then the lines with
/// the names, units, comments and short names. `detected` is what detection found for these
/// four, in that order.
pub(super) fn header_line_rows(ui: &mut egui::Ui, o: HeaderLines<'_>, detected: Option<[usize; 4]>) {
    let found = |i: usize| detected.map(|d| d[i]);
    ui.label("Lines before the data");
    optional_line(ui, o.header_lines, found(0), "none");
    ui.end_row();
    ui.label("Line with the names");
    optional_line(ui, o.long_name_line, found(1), "none");
    ui.end_row();
    ui.label("Line with the units");
    optional_line(ui, o.units_line, found(2), "none");
    ui.end_row();
    ui.label("Line with comments");
    optional_line(ui, o.comments_line, found(3), "none");
    ui.end_row();
    if let Some((to, found_to)) = o.comments_to {
        ui.label("Last line of comments");
        optional_line(ui, to, found_to, "none");
        ui.end_row();
    }
    ui.label("Line with the short names");
    let mut line = *o.short_name_line;
    if ui
        .add(
            DragValue::new(&mut line)
                .range(0..=100_000)
                .custom_formatter(|v, _| if v == 0.0 { "none".to_string() } else { format!("{v}") }),
        )
        .changed()
    {
        *o.short_name_line = line;
    }
    ui.end_row();
}

/// The rows of the Partial Import page that both imports have (inside a two-column grid): rows to
/// skip, and the row and column selections.
pub(super) fn selection_rows(
    ui: &mut egui::Ui,
    skip_rows: &mut usize,
    rows: &mut argos_io::ascii::ImportSelection,
    columns: &mut argos_io::ascii::ImportSelection,
) {
    ui.label("Skip data rows");
    ui.add(DragValue::new(skip_rows).range(0..=usize::MAX));
    ui.end_row();
    for (axis, selection) in [("row", rows), ("column", columns)] {
        for (label, value, min) in [
            (format!("First {axis}"), &mut selection.first, 1),
            (format!("Last {axis} (0 = end)"), &mut selection.last, 0),
            (format!("Read {axis}s"), &mut selection.read, 1),
            (format!("Skip {axis}s in pattern"), &mut selection.skip, 0),
        ] {
            let name = ui.label(label);
            ui.add(DragValue::new(value).range(min..=usize::MAX)).labelled_by(name.id);
            ui.end_row();
        }
    }
}

/// The mode an import uses: with no target sheet every mode but a new book falls back to a new
/// book. The window keeps the mode that was chosen (or that a theme brought), so that Save and OK
/// store it and a later window with a target gets it back.
pub(super) fn usable_mode(mode: ImportMode, has_target: bool) -> ImportMode {
    if has_target { mode } else { ImportMode::NewBook }
}

/// What the Import Mode page changes.
pub(super) struct ModeControls<'a> {
    pub mode: &'a mut ImportMode,
    /// Name of the active sheet, when there is one to put data into.
    pub target: Option<&'a str>,
    pub plot: &'a mut bool,
    pub template: &'a mut Option<Template>,
    /// The text of the "use what the importer suggests" entry of the template list.
    pub suggested: String,
    /// Re-Import... (T98): OK replaces the book's data, so the mode and the graph are greyed.
    pub replaces: bool,
}

/// The Import Mode page: where the data goes, and the graph made after the import.
pub(super) fn mode_and_graph_controls(ui: &mut egui::Ui, c: ModeControls<'_>) {
    let ModeControls { mode, target, plot, template, suggested, replaces } = c;
    if replaces {
        // Origin's impASC shows Import Mode greyed at Replace Existing Data at re-import. Its impExcel leaves
        // "1st File Import Mode" enabled; Argos greys it there too, because the re-import always replaces.
        ui.add_enabled_ui(false, |ui| {
            ui.horizontal(|ui| {
                ui.label("Import Mode");
                egui::ComboBox::from_id_salt("import_mode")
                    .selected_text(ImportMode::ReplaceSheet.label())
                    .show_ui(ui, |_| {});
            });
            ui.add_space(6.0);
            ui.checkbox(&mut false, "Make a graph of each file");
        });
        return;
    }
    ui.horizontal(|ui| {
        ui.label("Import Mode");
        egui::ComboBox::from_id_salt("import_mode")
            .selected_text(usable_mode(*mode, target.is_some()).label())
            .show_ui(ui, |ui| {
                for m in ImportMode::ALL {
                    let usable = m == ImportMode::NewBook || target.is_some();
                    ui.add_enabled_ui(usable, |ui| {
                        ui.selectable_value(mode, m, m.label());
                    });
                }
            });
    });
    match (target, *mode) {
        (Some(t), m) if m != ImportMode::NewBook => {
            ui.weak(format!("Active sheet: {t}"));
        }
        (None, _) => {
            ui.weak("Open or select a workbook to add to its sheets.");
        }
        _ => {}
    }
    ui.add_space(6.0);
    ui.checkbox(plot, "Make a graph of each file");
    ui.add_enabled_ui(*plot, |ui| {
        ui.horizontal(|ui| {
            ui.label("Template");
            let text = template.map(|t| t.label().to_string()).unwrap_or_else(|| suggested.clone());
            egui::ComboBox::from_id_salt("import_template").selected_text(text).show_ui(ui, |ui| {
                ui.selectable_value(template, None, suggested);
                for t in Template::ALL {
                    ui.selectable_value(template, Some(t), t.label());
                }
            });
        });
    });
}

/// A line number that is either detected or typed; 0 means "there is none".
pub(super) fn optional_line(ui: &mut egui::Ui, value: &mut Option<usize>, detected: Option<usize>, zero_text: &str) {
    ui.horizontal(|ui| {
        let mut auto = value.is_none();
        if ui.checkbox(&mut auto, "Detect").changed() {
            *value = if auto { None } else { Some(detected.unwrap_or(0)) };
        }
        match value {
            Some(v) => {
                ui.add(DragValue::new(v).range(0..=100_000));
            }
            None => {
                let shown = match detected {
                    Some(0) => zero_text.to_string(),
                    Some(n) => n.to_string(),
                    None => String::new(),
                };
                ui.weak(shown);
            }
        }
    });
}

impl Themed for ImportDialog {
    fn theme_row(&mut self) -> &mut ThemeRow {
        &mut self.themes
    }

    fn theme_row_ref(&self) -> &ThemeRow {
        &self.themes
    }

    fn list_names(&self, dir: &Path) -> Vec<String> {
        themes::names::<AsciiSettings>(dir)
    }

    /// The `ascii` store gives everything but the CH Instruments options; those come from the
    /// `chi` store under the same entry (the defaults when it has none).
    fn apply_entry(&mut self, dir: &Path, entry: &str) -> Result<(), themes::ThemeError> {
        let s = themes::resolve::<AsciiSettings>(dir, entry)?;
        let chi = themes::resolve::<ChiSettings>(dir, entry).unwrap_or_default();
        self.kind = s.data_type;
        self.ascii = s.ascii;
        self.partial_except_first = s.partial_except_first;
        self.other_delimiter = s.other_delimiter;
        self.combine_delimiters = s.combine_delimiters;
        self.fixed_widths = s.fixed_widths;
        self.mode = s.mode;
        self.plot = s.plot;
        self.chi = chi.chi;
        self.columns.clear();
        self.preview = None;
        Ok(())
    }

    fn store_as(&self, dir: &Path, name: &str) -> Result<String, themes::ThemeError> {
        let stored = themes::save_theme(dir, name, &self.ascii_settings())?;
        themes::save_theme(dir, &stored, &self.chi_settings())?;
        Ok(stored)
    }

    fn remove_theme(&self, dir: &Path, name: &str) -> Result<(), IoError> {
        themes::delete_theme::<AsciiSettings>(dir, name)?;
        themes::delete_theme::<ChiSettings>(dir, name)?;
        Ok(())
    }

    fn record_theme(&self, dir: &Path) -> Result<(), IoError> {
        themes::record_last_used(dir, &self.ascii_settings())?;
        themes::record_last_used(dir, &self.chi_settings())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn except_first_preview_detection_and_import_use_the_same_options() {
        use argos_io::ascii::ImportSelection;
        let dir = std::env::temp_dir().join(format!("argos-import-except-first-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files: Vec<_> = ["first.csv", "second.csv"].iter().map(|n| dir.join(n)).collect();
        for file in &files {
            std::fs::write(file, "t,i\n1,11\n2,12\n3,13\n4,14\n").unwrap();
        }
        let mut dlg = ImportDialog::new(files);
        dlg.ascii.rows = ImportSelection { first: 2, last: 4, read: 1, skip: 1 };
        dlg.ascii.columns.first = 2;
        assert_eq!(dlg.detected().unwrap().columns, 1);
        assert_eq!(dlg.read(0).unwrap().workbook.sheet().columns[0].numeric().unwrap(), [12.0, 14.0]);
        dlg.partial_except_first = true;
        assert_eq!(dlg.detected().unwrap().columns, 2, "scope invalidates the detection cache");
        assert_eq!(dlg.read(0).unwrap().workbook.sheet().row_count(), 4);
        dlg.current = 1;
        assert_eq!(dlg.detected().unwrap().columns, 1);
        assert_eq!(dlg.read(1).unwrap().workbook.sheet().columns[0].numeric().unwrap(), [12.0, 14.0]);
    }

    #[test]
    fn detection_reads_a_bounded_prefix_once_per_file_and_options() {
        let dir = std::env::temp_dir().join(format!("argos-import-detect-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("big.csv");
        let mut text = String::from(
            "x,y
",
        );
        for i in 0..200_000 {
            text.push_str(&format!(
                "{i},{}
",
                i * 2
            ));
        }
        std::fs::write(&path, &text).unwrap();
        assert!(text.len() as u64 > 4 * DETECT_BYTES, "the file is much larger than the prefix");

        let mut d = ImportDialog::new(vec![path.clone()]);
        let found = d.detected().expect("detected");
        assert_eq!(found.delimiter, Delimiter::Comma);
        assert_eq!(found.columns, 2);
        for _ in 0..50 {
            d.detected();
        }
        assert_eq!(d.detect_runs, 1, "repeated frames reuse the cached result");
        d.ascii.delimiter = Delimiter::Tab;
        d.detected();
        assert_eq!(d.detect_runs, 2, "changed options recompute");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detection_works_when_the_prefix_has_no_line_end() {
        let dir = std::env::temp_dir().join(format!("argos-import-oneline-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("oneline.csv");
        // Seven-byte pieces, so the cut at the prefix size lands inside the first character.
        let mut text = String::new();
        while text.len() < 2 * DETECT_BYTES as usize {
            text.push_str("\u{e9}1,2,3");
        }
        std::fs::write(&path, &text).unwrap();
        let mut bytes = Vec::new();
        std::fs::File::open(&path).unwrap().take(DETECT_BYTES).read_to_end(&mut bytes).unwrap();
        assert!(std::str::from_utf8(&bytes).is_err(), "the cut splits a character");
        let found = detect_in_prefix(&path, &AsciiOptions::default()).expect("detected");
        assert_eq!(found.delimiter, Delimiter::Comma);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

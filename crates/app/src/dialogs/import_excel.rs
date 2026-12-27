//! The Excel import window (File > Import > Excel): which sheets of a workbook to read, the header
//! rows, where the data goes, and a preview of the cells of one sheet. The header-row, partial
//! import and import-mode controls are the ones of the ASCII import window (`import.rs`); the
//! sheet list and the preview are specific to Excel. Origin's own window is not measured
//! (`docs/spec/import-excel.md`), so the layout follows the ASCII window.

use super::import::{
    HeaderLines, ImportOutcome, ImportRequest, ModeControls, header_line_rows, mode_and_graph_controls, selection_rows,
    usable_mode,
};
use super::import_columns::ImportColumns;
use super::import_theme::{ThemeRow, Themed};
use crate::buttons::{PushButton as _, push};
use argos_core::template::Template;
use argos_io::batch::{ImportMode, PlaceOptions};
use argos_io::chi::ChiOptions;
use argos_io::excel::{ExcelOptions, SheetInfo, SheetKind, SheetPreview, SheetRef};
use argos_io::themes::{self, ExcelSettings};
use argos_io::{ImportKind, Imported, IoError};
use eframe::egui::{self, Color32, RichText};
use egui_extras::{Column as TableColumn, TableBuilder};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Rows of the cell preview.
const PREVIEW_ROWS: usize = 40;
/// Columns of the cell preview (a sheet can have thousands).
const PREVIEW_COLUMNS: usize = 40;

/// The nodes of the tree at the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ExcelPage {
    Sheets,
    ImportMode,
    HeaderLines,
    ColumnDesignation,
    PartialImport,
    Miscellaneous,
}

impl ExcelPage {
    const ALL: [ExcelPage; 6] = [
        ExcelPage::Sheets,
        ExcelPage::ImportMode,
        ExcelPage::HeaderLines,
        ExcelPage::ColumnDesignation,
        ExcelPage::PartialImport,
        ExcelPage::Miscellaneous,
    ];

    fn label(self) -> &'static str {
        match self {
            ExcelPage::Sheets => "Sheets",
            ExcelPage::ImportMode => "Import Mode",
            ExcelPage::HeaderLines => "Header Rows",
            ExcelPage::ColumnDesignation => "Column Designation",
            ExcelPage::PartialImport => "Partial Import",
            ExcelPage::Miscellaneous => "Miscellaneous",
        }
    }
}

/// One sheet of a file and whether it is imported.
struct Choice {
    info: SheetInfo,
    selected: bool,
}

impl Choice {
    fn is_worksheet(&self) -> bool {
        self.info.kind == SheetKind::Worksheet
    }
}

/// A file of the list; its sheets are read when it first needs them.
struct FileEntry {
    path: PathBuf,
    sheets: Option<Result<Vec<Choice>, String>>,
    /// The sheet shown in the preview (an index into `sheets`).
    shown: usize,
    /// A zip workbook (`.xlsx`, `.xlsm`), whose cell formats can be read; an `.xls` has none that are.
    styled: bool,
}

impl FileEntry {
    fn new(path: PathBuf) -> Self {
        let mut magic = [0u8; 2];
        let styled = std::fs::File::open(&path).and_then(|mut f| std::io::Read::read_exact(&mut f, &mut magic)).is_ok()
            && &magic == b"PK";
        FileEntry { path, sheets: None, shown: 0, styled }
    }

    /// Lists the sheets once. Every worksheet is chosen, hidden ones too (Origin's `impExcel`
    /// imports hidden sheets, import-excel.md 2); chart sheets are not.
    fn load(&mut self) -> &mut Result<Vec<Choice>, String> {
        let path = &self.path;
        let shown = &mut self.shown;
        self.sheets.get_or_insert_with(|| {
            let list = argos_io::excel::list_sheets(path).map_err(|e| e.to_string())?;
            let choices: Vec<Choice> = list
                .into_iter()
                .map(|info| {
                    let selected = info.kind == SheetKind::Worksheet;
                    Choice { info, selected }
                })
                .collect();
            *shown = choices
                .iter()
                .position(|c| c.selected)
                .or_else(|| choices.iter().position(Choice::is_worksheet))
                .unwrap_or(0);
            Ok(choices)
        })
    }
}

/// The preview of one sheet, and what it was computed for so that it is not repeated every frame.
struct PreviewCache {
    key: (PathBuf, usize, ExcelOptions),
    result: Result<SheetPreview, String>,
    /// Parsed eligible columns, independently of the raw preview's display limit.
    columns: Result<Vec<String>, String>,
}

pub struct ExcelImportDialog {
    files: Vec<FileEntry>,
    /// The file shown in the preview.
    current: usize,
    pub opts: ExcelOptions,
    partial_except_first: bool,
    /// Make a graph of the first sheet of each file.
    plot: bool,
    template: Option<Template>,
    mode: ImportMode,
    /// Name of the active sheet (book and sheet), when there is one to put data into.
    target: Option<String>,
    page: ExcelPage,
    preview: Option<PreviewCache>,
    columns: ImportColumns,
    column_options: Option<(ExcelOptions, bool)>,
    /// The Dialog Theme row (T46).
    themes: ThemeRow,
    /// A failure to record `<last used>` at OK, for the application to log.
    theme_warning: Option<String>,
    /// The workbook whose data OK replaces (Data Connector > Change Subset..., T626); `None` imports new books.
    pub reimport_into: Option<argos_core::WindowId>,
    #[cfg(test)]
    preview_runs: usize,
}

impl ExcelImportDialog {
    pub fn new(files: Vec<PathBuf>) -> Self {
        ExcelImportDialog {
            files: files.into_iter().map(FileEntry::new).collect(),
            current: 0,
            opts: ExcelOptions::default(),
            partial_except_first: false,
            // Origin's Excel import does not graph (not measured); Argos leaves the choice to the user.
            plot: false,
            template: None,
            mode: ImportMode::NewBook,
            target: None,
            page: ExcelPage::Sheets,
            preview: None,
            columns: ImportColumns::default(),
            column_options: None,
            themes: ThemeRow::new("import_excel"),
            theme_warning: None,
            reimport_into: None,
            #[cfg(test)]
            preview_runs: 0,
        }
    }

    /// Data Connector > Change Subset... for an Excel book (T626): the window starts from the book's saved settings,
    /// with the saved sheets ticked (every worksheet when none were named), and its OK replaces `book`'s data.
    pub fn start_from_saved(&mut self, saved: ExcelOptions, book: argos_core::WindowId) {
        let wanted = saved.sheets.clone();
        self.opts = ExcelOptions { sheets: Vec::new(), ..saved };
        self.reimport_into = Some(book);
        if wanted.is_empty() {
            return;
        }
        if let Some(Ok(list)) = self.files.first_mut().map(FileEntry::load) {
            for c in list.iter_mut() {
                c.selected = wanted.iter().any(|w| match w {
                    SheetRef::Name(n) => c.info.name.eq_ignore_ascii_case(n),
                    SheetRef::Index(i) => c.info.index == *i,
                    SheetRef::NameOrIndex(t) => {
                        c.info.name.eq_ignore_ascii_case(t) || t.trim().parse::<usize>() == Ok(c.info.index)
                    }
                });
            }
        }
    }

    /// Restore saved output-sheet exclusions onto the source sheet identities chosen above.
    /// Empty or otherwise skipped Excel sheets do not consume an output-sheet position.
    pub fn restore_columns(&mut self, exclusions: BTreeMap<usize, Vec<usize>>) {
        self.sync_columns();
        if self.files.is_empty() {
            return;
        }
        let Ok(opts) = self.options_for(0) else { return };
        let path = self.files[0].path.clone();
        let Ok(imported) = argos_io::excel::read_workbook(&path, &opts) else { return };
        let restored = imported
            .sheets
            .iter()
            .filter(|s| s.imported)
            .enumerate()
            .filter_map(|(output, sheet)| exclusions.get(&output).map(|cols| (sheet.index, cols.clone())))
            .collect();
        self.columns.restore(&path, restored);
    }

    /// Restore saved exclusions onto the sheets of the first file that have these names (Re-Import..., T98).
    pub fn restore_columns_by_sheet<'a>(&mut self, exclusions: impl IntoIterator<Item = (&'a str, Vec<usize>)>) {
        self.sync_columns();
        let Some(file) = self.files.first_mut() else { return };
        let path = file.path.clone();
        let Ok(list) = file.load() else { return };
        let restored = exclusions
            .into_iter()
            .filter_map(|(name, columns)| {
                let sheet = list.iter().find(|c| c.info.name.eq_ignore_ascii_case(name))?;
                Some((sheet.info.index, columns))
            })
            .collect();
        self.columns.restore(&path, restored);
    }

    /// Reader options change which parsed positions a checkbox refers to. File and sheet
    /// navigation keep their choices; changing the reader starts every column checked again.
    fn sync_columns(&mut self) {
        // Cell formats do not change which columns there are.
        let options = (ExcelOptions { cell_formats: true, ..self.opts.clone() }, self.partial_except_first);
        if self.column_options.as_ref().is_some_and(|old| old != &options) {
            self.columns.clear();
        }
        self.column_options = Some(options);
    }

    /// Whether the sheet named `name` of the first file is ticked (for tests).
    #[cfg(test)]
    pub fn is_ticked(&mut self, name: &str) -> bool {
        matches!(self.files.first_mut().map(FileEntry::load), Some(Ok(list)) if list.iter().any(|c| c.info.name == name && c.selected))
    }

    /// The controls as a theme stores them (the ticked sheets, the file list and the target are not
    /// part of it).
    fn settings(&self) -> ExcelSettings {
        ExcelSettings {
            options: self.opts.clone(),
            partial_except_first: self.partial_except_first,
            mode: self.mode,
            plot: self.plot,
        }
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

    /// The saved names in the Dialog Theme list (for tests).
    #[cfg(test)]
    pub fn theme_names(&self) -> &[String] {
        self.themes.names()
    }

    /// Changes the options as the controls would (for tests).
    #[cfg(test)]
    pub fn edit_options(&mut self, change: impl FnOnce(&mut ExcelOptions)) {
        change(&mut self.opts);
    }

    /// The options and choices that a theme holds (for tests).
    #[cfg(test)]
    pub fn theme_settings(&self) -> ExcelSettings {
        self.settings()
    }

    /// OK: imports the files and remembers the settings as `<last used>`.
    fn confirm(&mut self) -> ImportOutcome {
        self.theme_warning = self.record_last_used();
        self.run()
    }

    /// Starts on a node of the tree (`--show import-excel-page:header`).
    pub fn show_page(&mut self, name: &str) {
        self.page = match name {
            "mode" => ExcelPage::ImportMode,
            "header" => ExcelPage::HeaderLines,
            "columns" => ExcelPage::ColumnDesignation,
            "partial" => ExcelPage::PartialImport,
            "misc" => ExcelPage::Miscellaneous,
            _ => ExcelPage::Sheets,
        };
    }

    /// How many times a preview was read (for tests).
    #[cfg(test)]
    pub fn preview_runs(&self) -> usize {
        self.preview_runs
    }

    /// Chooses the import mode (for tests; the window has a list).
    #[cfg(test)]
    pub fn set_mode(&mut self, mode: ImportMode) {
        self.mode = mode;
    }

    /// The names of the sheets chosen for a file (for tests).
    #[cfg(test)]
    pub fn selected_sheets(&mut self, file: usize) -> Vec<String> {
        match self.files[file].load() {
            Ok(list) => list.iter().filter(|c| c.selected).map(|c| c.info.name.clone()).collect(),
            Err(_) => Vec::new(),
        }
    }

    /// The options of the file at `index` without the sheet choice: the partial import is
    /// switched off for the first file when "All files except first" is on.
    fn scoped(&self, index: usize) -> ExcelOptions {
        if index == 0 && self.partial_except_first { self.opts.without_partial_import() } else { self.opts.clone() }
    }

    /// The options for one file: the sheets that are ticked, and the partial import unless it
    /// is switched off for the first file.
    fn options_for(&mut self, index: usize) -> Result<ExcelOptions, String> {
        let scoped = self.scoped(index);
        let file = &mut self.files[index];
        let name = file.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let chosen = match file.load() {
            Ok(list) => list.iter().filter(|c| c.selected).map(|c| SheetRef::Index(c.info.index)).collect::<Vec<_>>(),
            Err(e) => return Err(format!("{name}: {e}")),
        };
        if chosen.is_empty() {
            return Err(format!("{name}: no sheet is ticked"));
        }
        Ok(ExcelOptions { sheets: chosen, ..scoped })
    }

    fn read(&mut self, index: usize) -> Result<Imported, String> {
        self.sync_columns();
        let opts = self.options_for(index)?;
        let path = self.files[index].path.clone();
        let mut imported = argos_io::import_file_with_excel(
            &path,
            ImportKind::Auto,
            &ChiOptions::default(),
            &argos_io::ascii::AsciiOptions::default(),
            &opts,
        )
        .map_err(|e| e.to_string())?;
        let source_sheets: Vec<_> = match self.files[index].load() {
            Ok(list) => list.iter().map(|c| (c.info.name.clone(), c.info.index)).collect(),
            Err(e) => return Err(e.clone()),
        };
        let source_selection = self.columns.selection_for_sheets(&path, source_sheets.iter().map(|(_, index)| *index));
        let selection = imported
            .workbook
            .sheets
            .iter()
            .enumerate()
            .filter_map(|(output, sheet)| {
                let source = source_sheets.iter().find(|(name, _)| name == &sheet.name)?.1;
                source_selection.get(&source).map(|cols| (output, cols.clone()))
            })
            .collect();
        argos_io::apply_import_column_selection(&mut imported, &selection).map_err(|e| e.to_string())?;
        Ok(imported)
    }

    /// Only the worksheets currently chosen for import can block confirmation. Known
    /// counts for a sheet that was unticked, or a file removed from the dialog, are ignored.
    fn can_import_columns(&self) -> bool {
        self.files.iter().all(|file| match &file.sheets {
            Some(Ok(sheets)) => sheets
                .iter()
                .filter(|c| c.selected && c.is_worksheet())
                .all(|c| self.columns.can_import_sheet(&file.path, c.info.index)),
            _ => true,
        })
    }

    pub fn show(&mut self, ctx: &egui::Context, target: Option<&str>) -> ImportOutcome {
        self.target = target.map(str::to_string);
        if self.files.is_empty() {
            return ImportOutcome::Cancelled;
        }
        self.current = self.current.min(self.files.len() - 1);
        self.refresh_preview();

        let mut open = true;
        let mut outcome = ImportOutcome::Open;
        egui::Window::new("Import Excel")
            .id(egui::Id::new("import_excel_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([780.0, 640.0])
            .max_size((ctx.content_rect().size() - egui::vec2(24.0, 48.0)).max(egui::vec2(320.0, 260.0)))
            .constrain_to(ctx.content_rect().shrink(8.0))
            .show(ctx, |ui| {
                egui::TopBottomPanel::bottom("import_excel_buttons").show_inside(ui, |ui| {
                    ui.add_space(6.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.push_button("Cancel").clicked() {
                            outcome = ImportOutcome::Cancelled;
                        }
                        if ui.add_enabled(self.can_import_columns(), push(egui::Button::new("OK"))).clicked() {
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
                    let options_height = (ui.available_height() - 250.0).clamp(85.0, 215.0);
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), options_height),
                        egui::Layout::left_to_right(egui::Align::Min),
                        |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(150.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("import_excel_tree")
                                    .max_height(options_height)
                                    .auto_shrink([false, false])
                                    .show(ui, |ui| self.tree_ui(ui));
                            });
                            ui.separator();
                            ui.vertical(|ui| {
                                egui::ScrollArea::both()
                                    .id_salt("import_excel_page")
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
        if !open {
            outcome = ImportOutcome::Cancelled;
        }
        outcome
    }

    fn run(&mut self) -> ImportOutcome {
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
            // The sheets keep the names they have in Excel.
            place: PlaceOptions { rename_sheet: true },
        }
    }

    /// Reads the cells of the shown sheet again when the file, the sheet or the options changed.
    fn refresh_preview(&mut self) {
        self.sync_columns();
        let opts = self.scoped(self.current);
        let file = &mut self.files[self.current];
        if file.load().is_err() {
            self.preview = None;
            return;
        }
        let Some(Ok(list)) = &file.sheets else { return };
        let Some(choice) = list.get(file.shown).filter(|c| c.is_worksheet()) else {
            self.preview = None;
            return;
        };
        let key = (file.path.clone(), choice.info.index, opts);
        if let Some(cached) = &self.preview
            && cached.key == key
        {
            if let Ok(columns) = &cached.columns {
                self.columns.remember(&key.0, key.1, columns.len());
            }
            return;
        }
        #[cfg(test)]
        {
            self.preview_runs += 1;
        }
        let result = argos_io::excel::preview_sheet(&key.0, &SheetRef::Index(key.1), &key.2, PREVIEW_ROWS)
            .map_err(|e| e.to_string());
        let columns = result.as_ref().map_err(Clone::clone).and_then(|preview| {
            if preview.layout.is_none() {
                return Ok(Vec::new());
            }
            let opts = ExcelOptions { sheets: vec![SheetRef::Index(key.1)], ..key.2.clone() };
            let imported = argos_io::excel::read_workbook(&key.0, &opts).map_err(|e| e.to_string())?;
            let first = preview.layout.as_ref().map_or(1, |layout| layout.first_column);
            let read = key.2.columns.read.max(1);
            let period = read.saturating_add(key.2.columns.skip);
            Ok(imported
                .workbook
                .sheets
                .first()
                .into_iter()
                .flat_map(|sheet| &sheet.columns)
                .enumerate()
                .map(|(index, column)| {
                    // Excel's existing partial range uses contiguous read/skip groups. The
                    // parsed output columns retain this order, even when their short names change.
                    let source =
                        first.saturating_add((index / read).saturating_mul(period)).saturating_add(index % read);
                    let letters = column_letters(source);
                    if column.long_name.is_empty() { letters } else { format!("{letters}: {}", column.long_name) }
                })
                .collect::<Vec<_>>())
        });
        if let Ok(columns) = &columns {
            self.columns.remember(&key.0, key.1, columns.len());
        }
        self.preview = Some(PreviewCache { key, result, columns });
    }

    fn files_ui(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Files:");
            let mut remove = None;
            for (i, f) in self.files.iter().enumerate() {
                let name = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let response = ui.selectable_label(i == self.current, name).on_hover_text(f.path.display().to_string());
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
                && let Some(more) = crate::file_dialog::FileDialog::new()
                    .set_title("Add Excel workbooks")
                    .add_filter("Excel workbooks", &argos_io::excel::EXTENSIONS)
                    .pick_files()
            {
                self.files.extend(more.into_iter().map(FileEntry::new));
            }
        });
    }

    fn tree_ui(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Import Options").strong());
        for page in ExcelPage::ALL {
            ui.horizontal(|ui| {
                ui.add_space(16.0);
                if ui.selectable_label(self.page == page, page.label()).clicked() {
                    self.page = page;
                }
            });
        }
    }

    fn page_ui(&mut self, ui: &mut egui::Ui) {
        match self.page {
            ExcelPage::Sheets => self.sheets_page(ui),
            ExcelPage::ImportMode => {
                mode_and_graph_controls(
                    ui,
                    ModeControls {
                        mode: &mut self.mode,
                        target: self.target.as_deref(),
                        plot: &mut self.plot,
                        template: &mut self.template,
                        suggested: format!("Suggested ({})", Template::Line.label()),
                        replaces: self.reimport_into.is_some(),
                    },
                );
            }
            ExcelPage::HeaderLines => self.header_page(ui),
            ExcelPage::ColumnDesignation => {
                egui::Grid::new("excel_designation").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                    ui.label("Columns");
                    ui.checkbox(&mut self.opts.first_column_x, "The first column is X");
                    ui.end_row();
                });
            }
            ExcelPage::PartialImport => {
                egui::Grid::new("excel_partial").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                    if self.files.len() > 1 {
                        ui.label("Apply selection");
                        ui.checkbox(&mut self.partial_except_first, "All files except first");
                        ui.end_row();
                    }
                    let o = &mut self.opts;
                    selection_rows(ui, &mut o.skip_rows, &mut o.rows, &mut o.columns);
                });
            }
            ExcelPage::Miscellaneous => {
                let styled = self.files.iter().any(|f| f.styled);
                egui::Grid::new("excel_misc").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
                    ui.label("Dates and times");
                    let mut as_text = self.opts.dates == argos_io::ascii::DateImport::AsText;
                    if ui.checkbox(&mut as_text, "Keep as text").changed() {
                        self.opts.dates = if as_text {
                            argos_io::ascii::DateImport::AsText
                        } else {
                            argos_io::ascii::DateImport::Detect
                        };
                    }
                    ui.end_row();
                    ui.label("Formats");
                    ui.add_enabled(styled, egui::Checkbox::new(&mut self.opts.cell_formats, "Import Cell Formats"))
                        .on_hover_text(
                            "Fonts, fill colours, alignment, wrap text, simple number formats, column widths and row \
                             heights",
                        )
                        .on_disabled_hover_text("Only .xlsx and .xlsm files carry formats that are read");
                    ui.end_row();
                    ui.label("Naming");
                    ui.checkbox(&mut self.opts.rename_book, "Rename Book with the file name");
                    ui.end_row();
                });
                ui.add_space(6.0);
                ui.weak("Booleans are read as 1 and 0, error cells as missing values, formulas as their stored value.");
                ui.weak("Cell formats are read from .xlsx and .xlsm files only; an .xls file gives its values.");
            }
        }
    }

    /// The sheets of the current file, each with a check box. Hidden sheets are marked and off.
    fn sheets_page(&mut self, ui: &mut egui::Ui) {
        let file = &mut self.files[self.current];
        match file.load() {
            Err(e) => {
                ui.colored_label(Color32::from_rgb(170, 30, 30), format!("This file cannot be read: {e}"));
            }
            Ok(list) => {
                ui.horizontal(|ui| {
                    if ui.small_push_button("Select all").clicked() {
                        for c in list.iter_mut().filter(|c| c.is_worksheet()) {
                            c.selected = true;
                        }
                    }
                    if ui.small_push_button("Clear").clicked() {
                        for c in list.iter_mut() {
                            c.selected = false;
                        }
                    }
                    let ticked = list.iter().filter(|c| c.selected).count();
                    ui.weak(format!("{ticked} of {} sheets", list.len()));
                });
                for c in list.iter_mut() {
                    let mut text = c.info.name.clone();
                    if c.info.hidden {
                        text.push_str(" (hidden)");
                    }
                    match c.info.kind {
                        SheetKind::Worksheet => {}
                        SheetKind::Chart => text.push_str(" (chart sheet, no cells)"),
                        SheetKind::Other => text.push_str(" (not a worksheet)"),
                    }
                    let usable = c.is_worksheet();
                    ui.add_enabled(usable, egui::Checkbox::new(&mut c.selected, text));
                }
            }
        }
    }

    fn header_page(&mut self, ui: &mut egui::Ui) {
        let detected = match &self.preview {
            Some(PreviewCache { result: Ok(p), .. }) => {
                p.layout.as_ref().map(|l| [l.header_lines, l.long_name_line, l.units_line, l.comments_line])
            }
            _ => None,
        };
        let o = &mut self.opts;
        egui::Grid::new("excel_header_lines").num_columns(2).spacing([12.0, 5.0]).show(ui, |ui| {
            header_line_rows(
                ui,
                HeaderLines {
                    header_lines: &mut o.header_lines,
                    long_name_line: &mut o.long_name_line,
                    units_line: &mut o.units_line,
                    comments_line: &mut o.comments_line,
                    comments_to: None,
                    short_name_line: &mut o.short_name_line,
                },
                detected,
            );
        });
        ui.add_space(4.0);
        ui.weak("Line numbers are the row numbers of the sheet in Excel.");
    }

    /// The cells of one sheet as Excel has them, with what each row becomes.
    fn preview_ui(&mut self, ui: &mut egui::Ui) {
        if let Some(Err(e)) = &self.files[self.current].sheets {
            ui.colored_label(Color32::from_rgb(170, 30, 30), format!("This file cannot be read: {e}"));
            return;
        }
        // The sheet to look at.
        let file = &mut self.files[self.current];
        if let Some(Ok(list)) = &file.sheets {
            let current = list.get(file.shown).map(|c| c.info.name.clone()).unwrap_or_default();
            let names: Vec<(usize, String)> = list
                .iter()
                .enumerate()
                .filter(|(_, c)| c.is_worksheet())
                .map(|(i, c)| (i, c.info.name.clone()))
                .collect();
            let shown = &mut file.shown;
            ui.horizontal(|ui| {
                ui.label("Preview of sheet");
                egui::ComboBox::from_id_salt("excel_preview_sheet").selected_text(current).show_ui(ui, |ui| {
                    for (i, name) in names {
                        ui.selectable_value(shown, i, name);
                    }
                });
            });
        }
        self.refresh_preview();
        let preview = match &self.preview {
            Some(PreviewCache { result: Ok(p), .. }) => p,
            Some(PreviewCache { result: Err(e), .. }) => {
                ui.colored_label(Color32::from_rgb(170, 30, 30), e);
                return;
            }
            None => return,
        };
        let Some(layout) = &preview.layout else {
            ui.label("The sheet has no data.");
            return;
        };
        ui.weak(format!(
            "Imports {} columns and {} rows from column {}; rows are numbered as in Excel",
            layout.columns,
            layout.rows,
            column_letters(layout.first_column)
        ));
        if let Some(cache) = &self.preview {
            match &cache.columns {
                Ok(columns) if !columns.is_empty() => {
                    self.columns.batch_controls(ui, &cache.key.0, cache.key.1, self.files.len());
                    self.columns.controls(ui, &cache.key.0, cache.key.1, columns.len());
                    egui::ScrollArea::vertical().id_salt("excel_import_columns").max_height(110.0).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            for (index, label) in columns.iter().enumerate() {
                                self.columns.checkbox(ui, &cache.key.0, cache.key.1, index, label);
                            }
                        });
                    });
                }
                Err(error) => {
                    ui.colored_label(Color32::from_rgb(170, 30, 30), error);
                }
                _ => {}
            }
        }
        let shown_columns = preview.rows.iter().map(Vec::len).max().unwrap_or(0).min(PREVIEW_COLUMNS);
        egui::ScrollArea::horizontal().id_salt("import_excel_preview_scroll").auto_shrink([false, false]).show(
            ui,
            |ui| {
                let mut table =
                    TableBuilder::new(ui).id_salt("import_excel_preview").striped(true).min_scrolled_height(0.0);
                table = table.column(TableColumn::auto().at_least(70.0));
                for _ in 0..shown_columns {
                    table = table.column(TableColumn::initial(96.0).at_least(50.0).clip(true));
                }
                table
                    .header(20.0, |mut header| {
                        header.col(|ui| {
                            ui.weak("Row");
                        });
                        for j in 0..shown_columns {
                            header.col(|ui| {
                                ui.label(RichText::new(column_letters(preview.first_column + j)).strong());
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(18.0, preview.rows.len(), |mut row| {
                            let i = row.index();
                            let number = preview.first_row + i;
                            let tag = row_tag(layout, number);
                            let label_row = !tag.is_empty() && tag != "Data";
                            row.col(|ui| {
                                ui.label(RichText::new(format!("{number} {tag}")).weak());
                            });
                            for j in 0..shown_columns {
                                let text = preview.rows[i].get(j).cloned().unwrap_or_default();
                                row.col(|ui| {
                                    let text =
                                        if label_row { RichText::new(text).strong() } else { RichText::new(text) };
                                    ui.add(egui::Label::new(text).truncate());
                                });
                            }
                        });
                    });
            },
        );
    }
}

/// What the importer makes of the row `number` (an Excel row number).
fn row_tag(layout: &argos_io::excel::SheetLayout, number: usize) -> &'static str {
    if number == layout.long_name_line {
        "Name"
    } else if number == layout.units_line {
        "Units"
    } else if number == layout.comments_line {
        "Comment"
    } else if number <= layout.header_lines {
        "Header"
    } else {
        ""
    }
}

/// Excel's column letters: 1 is A, 27 is AA.
pub(super) fn column_letters(mut n: usize) -> String {
    let mut out = Vec::new();
    while n > 0 {
        n -= 1;
        out.push(b'A' + (n % 26) as u8);
        n /= 26;
    }
    out.reverse();
    String::from_utf8(out).unwrap_or_default()
}

/// The workbooks among `paths` (by name and first bytes: a text file named `.xls` is not one), and
/// the other files.
pub fn split_excel(paths: Vec<PathBuf>) -> (Vec<PathBuf>, Vec<PathBuf>) {
    paths.into_iter().partition(|p| argos_io::is_excel_workbook(Path::new(p)))
}

impl Themed for ExcelImportDialog {
    fn theme_row(&mut self) -> &mut ThemeRow {
        &mut self.themes
    }

    fn theme_row_ref(&self) -> &ThemeRow {
        &self.themes
    }

    fn list_names(&self, dir: &Path) -> Vec<String> {
        themes::names::<ExcelSettings>(dir)
    }

    fn apply_entry(&mut self, dir: &Path, entry: &str) -> Result<(), themes::ThemeError> {
        let s = themes::resolve::<ExcelSettings>(dir, entry)?;
        // The ticked sheets belong to the files, not to the theme.
        let sheets = std::mem::take(&mut self.opts.sheets);
        self.opts = ExcelOptions { sheets, ..s.options };
        self.partial_except_first = s.partial_except_first;
        self.mode = s.mode;
        self.plot = s.plot;
        self.columns.clear();
        self.column_options = Some((self.opts.clone(), self.partial_except_first));
        Ok(())
    }

    fn store_as(&self, dir: &Path, name: &str) -> Result<String, themes::ThemeError> {
        themes::save_theme(dir, name, &self.settings())
    }

    fn remove_theme(&self, dir: &Path, name: &str) -> Result<(), IoError> {
        themes::delete_theme::<ExcelSettings>(dir, name).map(|_| ())
    }

    fn record_theme(&self, dir: &Path) -> Result<(), IoError> {
        themes::record_last_used(dir, &self.settings())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn selection_file(tag: &str, wide: usize) -> PathBuf {
        use argos_core::{Column, ColumnData, ColumnId, Designation, Worksheet};
        let dir = std::env::temp_dir().join(format!("argos-excel-columns-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("selection.xlsx");
        let make = |name: &str, count| {
            let mut sheet = Worksheet::new(name);
            for i in 0..count {
                let mut column = Column::new(
                    ColumnId(i as u64),
                    column_letters(i + 1),
                    Designation::Y,
                    ColumnData::numeric(vec![i as f64, i as f64 + 1.0]),
                );
                column.long_name = format!("Signal {i}");
                sheet.columns.push(column);
            }
            sheet
        };
        let empty = Worksheet::new("Empty");
        let first = make("Wide", wide);
        let second = make("Second", 3);
        argos_io::excel::write_xlsx(&[&empty, &first, &second], &path, &Default::default()).unwrap();
        path
    }

    #[test]
    fn excel_column_choices_include_columns_past_preview_limit_and_only_filter_final_read() {
        let path = selection_file("wide", 45);
        let mut dialog = ExcelImportDialog::new(vec![path.clone()]);
        dialog.files[0].load().as_ref().unwrap();
        dialog.files[0].shown = 1;
        dialog.refresh_preview();
        let preview = dialog.preview.as_ref().unwrap();
        assert_eq!(preview.columns.as_ref().unwrap().len(), 45);
        let rows = preview.result.as_ref().unwrap().rows.clone();
        let runs = dialog.preview_runs();
        dialog.columns.restore(&path, BTreeMap::from([(2, vec![41])]));
        dialog.refresh_preview();
        assert_eq!(dialog.preview_runs(), runs, "checkbox changes reuse the original preview");
        assert_eq!(dialog.preview.as_ref().unwrap().result.as_ref().unwrap().rows, rows);
        let imported = dialog.read(0).unwrap();
        assert_eq!(imported.workbook.sheets[0].columns.len(), 44);
        assert_eq!(imported.workbook.sheets[0].columns[41].numeric().unwrap(), [42.0, 43.0]);
        assert_eq!(imported.workbook.source.unwrap().excluded_columns, BTreeMap::from([(0, vec![41])]));
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn sheet_navigation_preserves_choices_and_reader_changes_reset_them() {
        let path = selection_file("options", 8);
        let mut dialog = ExcelImportDialog::new(vec![path.clone()]);
        dialog.files[0].load().as_ref().unwrap();
        dialog.files[0].shown = 1;
        dialog.refresh_preview();
        dialog.columns.restore(&path, BTreeMap::from([(2, vec![1])]));
        dialog.files[0].shown = 2;
        dialog.refresh_preview();
        assert_eq!(dialog.columns.selection(&path), BTreeMap::from([(2, vec![1])]));
        dialog.files[0].shown = 1;
        dialog.opts.columns = argos_io::ascii::ImportSelection { first: 2, last: 0, read: 2, skip: 1 };
        dialog.refresh_preview();
        assert!(dialog.columns.selection(&path).is_empty());
        assert_eq!(
            dialog.preview.as_ref().unwrap().columns.as_ref().unwrap(),
            &["B: Signal 1", "C: Signal 2", "E: Signal 4", "F: Signal 5", "H: Signal 7"]
        );
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn saved_column_choices_restore_across_skipped_empty_excel_sheets() {
        let path = selection_file("restore", 4);
        let mut dialog = ExcelImportDialog::new(vec![path.clone()]);
        dialog.start_from_saved(ExcelOptions::default(), argos_core::WindowId(1));
        dialog.restore_columns(BTreeMap::from([(0, vec![2]), (1, vec![0])]));
        assert_eq!(dialog.columns.selection(&path), BTreeMap::from([(2, vec![2]), (3, vec![0])]));
        let imported = dialog.read(0).unwrap();
        assert_eq!(imported.workbook.sheets[0].columns.len(), 3);
        assert_eq!(imported.workbook.sheets[1].columns.len(), 2);
        assert_eq!(imported.workbook.sheets[1].columns[0].numeric().unwrap(), [1.0, 2.0]);
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn excel_ok_requires_a_column_only_in_currently_selected_worksheets() {
        let path = selection_file("confirmation", 3);
        let mut dialog = ExcelImportDialog::new(vec![path.clone()]);
        dialog.files[0].load().as_ref().unwrap();
        dialog.files[0].shown = 1;
        dialog.refresh_preview();
        assert!(dialog.can_import_columns());
        dialog.columns.restore(&path, BTreeMap::from([(2, vec![0, 1, 2])]));
        assert!(!dialog.can_import_columns());
        if let Some(Ok(sheets)) = &mut dialog.files[0].sheets {
            sheets[1].selected = false;
        }
        assert!(dialog.can_import_columns(), "an unchecked sheet must not block another sheet");
        if let Some(Ok(sheets)) = &mut dialog.files[0].sheets {
            sheets[1].selected = true;
        }
        dialog.files.clear();
        assert!(dialog.can_import_columns(), "removed files must not block confirmation");
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn excel_checkbox_ui_disables_ok_without_collapsing_the_preview() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::{NodeT, Queryable};
        let path = selection_file("checkbox-ui", 3);
        let mut dialog = ExcelImportDialog::new(vec![path.clone()]);
        dialog.files[0].load().as_ref().unwrap();
        dialog.files[0].shown = 1;
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 850.0)).build_state(
            |ctx, dialog: &mut ExcelImportDialog| {
                let _ = dialog.show(ctx, None);
            },
            dialog,
        );
        h.run_steps(6);
        assert!(!h.get_by_label("OK").accesskit_node().is_disabled());
        let rows = h.state().preview.as_ref().unwrap().result.as_ref().unwrap().rows.clone();
        let runs = h.state().preview_runs();
        h.get_by_label("Deselect all").click();
        h.run_steps(6);
        assert!(h.get_by_label("OK").accesskit_node().is_disabled());
        assert_eq!(h.state().preview.as_ref().unwrap().result.as_ref().unwrap().rows, rows);
        assert_eq!(h.state().preview_runs(), runs);
        for label in ["A: Signal 0", "B: Signal 1", "C: Signal 2"] {
            assert!(h.query_by_label(label).is_some(), "unchecked column {label} stays in place");
        }
        h.get_by_label("B: Signal 1").click();
        h.run_steps(6);
        assert!(!h.get_by_label("OK").accesskit_node().is_disabled());
        assert_eq!(h.state().preview_runs(), runs);
        for size in [egui::vec2(800.0, 600.0), egui::vec2(640.0, 480.0)] {
            h.set_size(size);
            h.run_steps(6);
            for label in ["OK", "Cancel"] {
                let rect = h.get_by_label(label).rect();
                assert!(
                    rect.left() >= 0.0 && rect.right() <= size.x && rect.bottom() <= size.y,
                    "{label} must remain visible after resizing: {rect:?}"
                );
            }
        }
        let _ = std::fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn column_letters_follow_excel() {
        assert_eq!(column_letters(1), "A");
        assert_eq!(column_letters(26), "Z");
        assert_eq!(column_letters(27), "AA");
        assert_eq!(column_letters(702), "ZZ");
        assert_eq!(column_letters(703), "AAA");
        assert_eq!(column_letters(16384), "XFD");
    }

    #[test]
    fn shared_excel_column_selection_reaches_unvisited_files_and_sheets() {
        use egui_kittest::Harness;
        use egui_kittest::kittest::Queryable;
        let first = selection_file("shared-first", 4);
        let second = selection_file("shared-second", 3);
        let mut dialog = ExcelImportDialog::new(vec![first.clone(), second.clone()]);
        dialog.files[0].load().as_ref().unwrap();
        dialog.files[0].shown = 1;
        let mut h = Harness::builder().with_size(egui::vec2(1100.0, 850.0)).build_state(
            |ctx, dialog: &mut ExcelImportDialog| {
                let _ = dialog.show(ctx, None);
            },
            dialog,
        );
        h.run_steps(6);
        h.get_by_label("B: Signal 1").click();
        h.run_steps(6);
        h.get_by_label("Apply the same column selection to all files").click();
        h.run_steps(6);
        for index in 0..2 {
            let imported = h.state_mut().read(index).unwrap();
            assert_eq!(imported.workbook.sheets[0].columns.len(), if index == 0 { 3 } else { 2 });
            assert_eq!(imported.workbook.sheets[1].columns.len(), 2);
            assert_eq!(imported.workbook.sheets[0].columns[1].numeric().unwrap(), [2.0, 3.0]);
            assert_eq!(
                imported.workbook.source.unwrap().excluded_columns,
                BTreeMap::from([(0, vec![1]), (1, vec![1])])
            );
        }
        let _ = std::fs::remove_dir_all(first.parent().unwrap());
        let _ = std::fs::remove_dir_all(second.parent().unwrap());
    }

    #[test]
    fn excel_files_are_told_apart_from_data_files_and_from_text_named_like_them() {
        let dir = std::env::temp_dir().join(format!("argos-split-excel-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let p = dir.join(name);
            std::fs::write(&p, bytes).unwrap();
            p
        };
        let zip = file("a.xlsx", b"PK\x03\x04rest");
        let ole = file("c.XLS", &[0xD0, 0xCF, 0x11, 0xE0, 1, 2]);
        let macro_book = file("d.xlsm", b"PK\x03\x04");
        let csv = file("b.csv", b"x,y\n1,2\n");
        let text = file("e.xls", b"x\ty\n1\t2\n3\t4\n");
        let (excel, other) = split_excel(vec![zip.clone(), csv.clone(), ole.clone(), macro_book.clone(), text.clone()]);
        assert_eq!(excel, vec![zip, ole, macro_book]);
        assert_eq!(other, vec![csv, text]);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

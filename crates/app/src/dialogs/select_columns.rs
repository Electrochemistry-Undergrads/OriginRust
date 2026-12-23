//! Edit > Select... in a workbook (T756): picks columns of the active sheet by one of their labels, or
//! every N columns with M left out between, and selects or hides them. Rules: `docs/spec/workbook-model.md`
//! 13e-1. The window stays open, so that another condition can be tried.

use crate::actions::LabelRow;
use crate::buttons::PushButton as _;
use crate::grid;
use argos_core::column_select::{Compare, take_and_skip};
use argos_core::{ColumnId, Project, WindowId, Worksheet};
use eframe::egui::{self, DragValue};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Label,
    TakeAndSkip,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::Label => "By Column Label",
            Mode::TakeAndSkip => "By Select N columns and Skip M columns",
        }
    }
}

pub struct SelectColumnsDialog {
    pub book: WindowId,
    mode: Mode,
    row: LabelRow,
    compare: Compare,
    text: String,
    take: usize,
    skip: usize,
    start: usize,
    /// The sheet that the last Select or Hide looked at, and how many columns it found there.
    found: Option<(usize, usize)>,
    first_frame: bool,
}

/// What the window did in a frame.
#[derive(Clone, Debug, PartialEq)]
pub enum SelectColumnsOutcome {
    Open,
    Closed,
    /// The columns to select, or to hide with `hide`; none when no column fits.
    Found {
        columns: Vec<ColumnId>,
        hide: bool,
    },
}

/// The label rows a condition can read: those that hold text, shown in the sheet or not.
fn rows(sheet: &Worksheet) -> Vec<LabelRow> {
    let fixed =
        [LabelRow::LongName, LabelRow::Units, LabelRow::Comments, LabelRow::Formula, LabelRow::SamplingInterval];
    fixed.into_iter().chain(sheet.parameter_names().into_iter().map(LabelRow::Param)).collect()
}

impl SelectColumnsDialog {
    pub fn new(book: WindowId) -> Self {
        SelectColumnsDialog {
            book,
            mode: Mode::Label,
            row: LabelRow::LongName,
            compare: Compare::Equal,
            text: String::new(),
            take: 1,
            skip: 1,
            start: 1,
            found: None,
            first_frame: true,
        }
    }

    /// The columns the settings pick. A hidden column counts as a place in N and M but is not picked: it
    /// is not on screen to be selected.
    fn columns(&self, sheet: &Worksheet) -> Vec<ColumnId> {
        let picked: Vec<usize> = match self.mode {
            Mode::Label => (0..sheet.columns.len())
                .filter(|i| self.compare.matches(&grid::label_text_full(&sheet.columns[*i], &self.row), &self.text))
                .collect(),
            Mode::TakeAndSkip => take_and_skip(sheet.columns.len(), self.take, self.skip, self.start),
        };
        picked.into_iter().map(|i| &sheet.columns[i]).filter(|c| !c.hidden).map(|c| c.id).collect()
    }

    pub fn show(&mut self, ctx: &egui::Context, project: &Project) -> SelectColumnsOutcome {
        let Some(book) = project.workbook(self.book) else { return SelectColumnsOutcome::Closed };
        let Some(sheet) = book.sheets.get(book.active_sheet) else { return SelectColumnsOutcome::Closed };
        let mut outcome = SelectColumnsOutcome::Open;
        let mut open = true;
        let popup_was_open = egui::Popup::is_any_open(ctx);
        // The window stays with its workbook while another one is active.
        egui::Window::new(format!("Select - [{}]{}", book.name, sheet.name))
            .id(egui::Id::new("select_columns"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                egui::Grid::new("select_columns_grid").num_columns(2).show(ui, |ui| {
                    ui.label("Mode");
                    egui::ComboBox::from_id_salt("select_columns_mode")
                        .selected_text(self.mode.name())
                        .width(270.0)
                        .show_ui(ui, |ui| {
                            for mode in [Mode::Label, Mode::TakeAndSkip] {
                                ui.selectable_value(&mut self.mode, mode, mode.name());
                            }
                        });
                    ui.end_row();
                    match self.mode {
                        Mode::Label => self.label_rows(ui, sheet),
                        Mode::TakeAndSkip => {
                            let most = sheet.columns.len().max(1);
                            for (name, value, least, tip) in [
                                ("N", &mut self.take, 1, "How many columns to select"),
                                ("M", &mut self.skip, 0, "How many columns to leave out after them"),
                                ("Start", &mut self.start, 1, "The number of the first column to select"),
                            ] {
                                let label = ui.label(name).on_hover_text(tip);
                                ui.add(DragValue::new(value).range(least..=most)).labelled_by(label.id);
                                ui.end_row();
                            }
                        }
                    }
                });
                let found = self.found.filter(|(sheet, _)| *sheet == book.active_sheet);
                ui.label(format!("Columns Found: {}", found.map(|(_, n)| n.to_string()).unwrap_or_default()));
                ui.separator();
                ui.horizontal(|ui| {
                    let select = ui.push_button("Select").on_hover_text("Select the columns that fit");
                    let hide = ui.push_button("Hide").on_hover_text(
                        "Hide the columns that fit (Unhide in the column's right-click menu shows them again)",
                    );
                    if select.clicked() || hide.clicked() {
                        let columns = self.columns(sheet);
                        self.found = Some((book.active_sheet, columns.len()));
                        outcome = SelectColumnsOutcome::Found { columns, hide: hide.clicked() };
                    }
                    if ui.push_button("Close").clicked() {
                        outcome = SelectColumnsOutcome::Closed;
                    }
                });
            });
        if !open || (!popup_was_open && ctx.input(|i| i.key_pressed(egui::Key::Escape))) {
            return SelectColumnsOutcome::Closed;
        }
        outcome
    }

    fn label_rows(&mut self, ui: &mut egui::Ui, sheet: &Worksheet) {
        let rows = rows(sheet);
        // Another sheet may lack the parameter row.
        if !rows.contains(&self.row) {
            self.row = LabelRow::LongName;
        }
        ui.label("Label");
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("select_columns_label")
                .selected_text(grid::row_title(&self.row))
                .width(180.0)
                .show_ui(ui, |ui| {
                    for row in rows {
                        let title = grid::row_title(&row);
                        ui.selectable_value(&mut self.row, row, title);
                    }
                });
            egui::ComboBox::from_id_salt("select_columns_compare")
                .selected_text(self.compare.symbol())
                .width(50.0)
                .show_ui(ui, |ui| {
                    for compare in Compare::ALL {
                        ui.selectable_value(&mut self.compare, compare, compare.symbol());
                    }
                });
        });
        ui.end_row();
        let label = ui.label("String");
        let field = ui
            .add(egui::TextEdit::singleline(&mut self.text).desired_width(270.0))
            .labelled_by(label.id)
            .on_hover_text("For = and !=: * stands for any text, ? for one character");
        if std::mem::take(&mut self.first_frame) {
            field.request_focus();
        }
        ui.end_row();
    }
}

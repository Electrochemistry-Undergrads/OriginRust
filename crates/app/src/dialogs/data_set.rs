//! Worksheet > Data Sets > Group Selected Columns... (T533): the name of the data set the selected columns become,
//! their replicates in order. Rules in `argos_core::structured`.

use crate::buttons::{PushButton as _, push};
use argos_core::ColumnId;
use eframe::egui;

pub enum DataSetOutcome {
    Open,
    Closed,
    Group { columns: Vec<ColumnId>, name: String, survival: bool },
}

pub struct DataSetDialog {
    pub columns: Vec<ColumnId>,
    pub name: String,
    /// Survival data (1 = event, 0 = censored) rather than replicates (T589).
    pub survival: bool,
}

impl DataSetDialog {
    pub fn show(&mut self, ctx: &egui::Context) -> DataSetOutcome {
        let mut open = true;
        let mut outcome = DataSetOutcome::Open;
        egui::Window::new("Group Columns as Data Set")
            .id(egui::Id::new("data_set"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("{} column(s) become the replicates of one data set.", self.columns.len()));
                ui.horizontal(|ui| {
                    ui.label("Data set name");
                    ui.text_edit_singleline(&mut self.name);
                });
                ui.checkbox(&mut self.survival, "Survival data (1 = event, 0 = censored)");
                ui.separator();
                ui.horizontal(|ui| {
                    let ok = !self.name.trim().is_empty();
                    if ui.add_enabled(ok, push(egui::Button::new("OK"))).clicked() {
                        outcome = DataSetOutcome::Group {
                            columns: self.columns.clone(),
                            name: self.name.trim().to_string(),
                            survival: self.survival,
                        };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = DataSetOutcome::Closed;
                    }
                });
            });
        if !open { DataSetOutcome::Closed } else { outcome }
    }
}

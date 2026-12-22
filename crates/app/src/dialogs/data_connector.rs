//! File > Import > Data Connector... (T625; Origin 2019b's data connectors, Argos's own window): the link of an
//! imported workbook to its source file. It shows the file, the importer, the data subset the link reads (rows and
//! columns, sheets, pages; `argos_io::describe_subset`) and its Auto Refresh, and offers Change Subset..., Refresh
//! Now, Auto Refresh... and Disconnect (the book keeps its data and forgets the file).

use crate::buttons::{PushButton as _, push};
use argos_core::{Project, WindowId};
use eframe::egui;

pub enum ConnectorOutcome {
    Open,
    Closed,
    ChangeSubset,
    RefreshNow,
    AutoRefresh,
    Disconnect,
}

pub struct DataConnectorDialog {
    pub book: WindowId,
}

impl DataConnectorDialog {
    /// Whether Change Subset... can reopen the book's reader settings: text, CH Instruments, Excel (T626) and PDF
    /// books.
    pub fn subset_changeable(importer: &str) -> bool {
        matches!(importer, "ascii" | "chi" | "excel" | "pdf")
    }

    pub fn show(&self, ctx: &egui::Context, project: &Project) -> ConnectorOutcome {
        let Some(book) = project.workbook(self.book) else { return ConnectorOutcome::Closed };
        let Some(source) = book.source.clone() else { return ConnectorOutcome::Closed };
        let mut open = true;
        let mut outcome = ConnectorOutcome::Open;
        egui::Window::new("Data Connector")
            .id(egui::Id::new("data_connector"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("data_connector_grid").num_columns(2).spacing([12.0, 4.0]).show(ui, |ui| {
                    ui.label("Workbook");
                    ui.label(&book.name);
                    ui.end_row();
                    ui.label("Source");
                    ui.label(&source.path);
                    ui.end_row();
                    ui.label("Importer");
                    ui.label(&source.importer);
                    ui.end_row();
                    ui.label("Data subset");
                    ui.vertical(|ui| {
                        for line in argos_io::describe_subset(&source) {
                            ui.label(line);
                        }
                    });
                    ui.end_row();
                    ui.label("Auto Refresh");
                    ui.label(match &book.refresh {
                        None => "Off".to_string(),
                        Some(r) if r.paused => format!("Every {} s, paused", r.every_seconds),
                        Some(r) => format!("Every {} s", r.every_seconds),
                    });
                    ui.end_row();
                    ui.label("Project file");
                    ui.label(if book.skip_saving_data {
                        "The data is kept out of it and read again on open"
                    } else {
                        "The data is saved with the project"
                    });
                    ui.end_row();
                });
                ui.separator();
                ui.horizontal(|ui| {
                    let changeable = Self::subset_changeable(&source.importer);
                    let change =
                        ui.add_enabled(changeable, push(egui::Button::new("Change Subset..."))).on_disabled_hover_text(
                            "Only text, CH Instruments, Excel and PDF sources reopen their settings",
                        );
                    if change.clicked() {
                        outcome = ConnectorOutcome::ChangeSubset;
                    }
                    if ui.push_button("Refresh Now").clicked() {
                        outcome = ConnectorOutcome::RefreshNow;
                    }
                    if ui.push_button("Auto Refresh...").clicked() {
                        outcome = ConnectorOutcome::AutoRefresh;
                    }
                    if ui.push_button("Disconnect").on_hover_text("Keep the data and forget the source file").clicked()
                    {
                        outcome = ConnectorOutcome::Disconnect;
                    }
                    if ui.push_button("Close").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = ConnectorOutcome::Closed;
                    }
                });
            });
        if !open { ConnectorOutcome::Closed } else { outcome }
    }
}

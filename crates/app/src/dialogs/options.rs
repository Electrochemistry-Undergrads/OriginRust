//! Tools > Options... (T134): the home of Argos's application settings, in tabs as Origin's Options
//! window (which has ten). Open/Close holds the three safety nets for projects: the backup
//! before saving, the autosave switch and interval (the same settings as Tools > Autosave...) and the copy of
//! unsaved projects (T787); File Locations lists the folders Argos keeps its files in. Built from Origin's
//! documented behaviour, not measured; rules in `docs/spec/gui-look.md`, "Options".

use crate::buttons::PushButton as _;
use argos_io::recovery::{AutosaveSettings, MAX_MINUTES, MIN_MINUTES};
use eframe::egui;
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OptionsTab {
    OpenClose,
    FileLocations,
}

pub enum OptionsOutcome {
    Open,
    Cancelled,
    /// OK: use these settings (and keep them), and the check at start when this run can update (`None` otherwise).
    Done(AutosaveSettings, Option<bool>),
}

pub struct OptionsDialog {
    pub tab: OptionsTab,
    pub autosave: AutosaveSettings,
    /// False when this run has no recovery folder, so autosave writes nothing.
    available: bool,
    /// False when this run has no folders for backups and unsaved copies.
    copies: bool,
    /// (what, folder): `None` when this run has no such folder.
    locations: Vec<(&'static str, Option<PathBuf>)>,
    /// The check at start (Open/Close); `None` hides the tick box, as this run cannot update itself.
    update_check: Option<bool>,
}

impl OptionsDialog {
    pub fn new(
        autosave: AutosaveSettings,
        available: bool,
        copies: bool,
        locations: Vec<(&'static str, Option<PathBuf>)>,
        update_check: Option<bool>,
    ) -> Self {
        OptionsDialog { tab: OptionsTab::OpenClose, autosave, available, copies, locations, update_check }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> OptionsOutcome {
        let mut open = true;
        let mut outcome = OptionsOutcome::Open;
        egui::Window::new("Options")
            .id(egui::Id::new("options_window"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.selectable_value(&mut self.tab, OptionsTab::OpenClose, "Open/Close");
                    ui.selectable_value(&mut self.tab, OptionsTab::FileLocations, "File Locations");
                });
                ui.separator();
                match self.tab {
                    OptionsTab::OpenClose => {
                        ui.checkbox(&mut self.autosave.backup, "Backup project before saving")
                            .on_hover_text("The version on disk is copied to the Project Backup folder first.");
                        ui.horizontal(|ui| {
                            ui.checkbox(&mut self.autosave.enabled, "Autosave project every");
                            ui.add_enabled(
                                self.autosave.enabled,
                                egui::DragValue::new(&mut self.autosave.minutes).range(MIN_MINUTES..=MAX_MINUTES),
                            );
                            ui.label("minute(s)");
                        });
                        ui.checkbox(&mut self.autosave.unsaved, "Autosave Unsaved Project").on_hover_text(
                            "After \"Don't save\" the changes are kept for 7 days in the Unsaved Files folder, \
                             when the project is under 20 MB.",
                        );
                        if let Some(on) = self.update_check.as_mut() {
                            ui.checkbox(on, "Check for updates when Argos starts");
                        }
                        let missing = match (self.available, self.copies) {
                            (true, true) => None,
                            (true, false) => Some("This run keeps no backups and no unsaved projects."),
                            (false, true) => Some("The recovery folder cannot be used, so autosave writes nothing."),
                            (false, false) => Some("There is no recovery folder in this run, so nothing is written."),
                        };
                        if let Some(text) = missing {
                            ui.colored_label(ui.visuals().warn_fg_color, text);
                        }
                    }
                    OptionsTab::FileLocations => {
                        egui::Grid::new("options_locations").num_columns(2).striped(true).show(ui, |ui| {
                            for (what, dir) in &self.locations {
                                ui.label(*what);
                                match dir {
                                    Some(d) => ui.label(d.display().to_string()),
                                    None => ui.weak("(none in this run)"),
                                };
                                ui.end_row();
                            }
                        });
                    }
                }
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        outcome = OptionsOutcome::Done(self.autosave.clamped(), self.update_check);
                    }
                    if ui.push_button("Cancel").clicked() {
                        outcome = OptionsOutcome::Cancelled;
                    }
                });
            });
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return OptionsOutcome::Cancelled;
        }
        outcome
    }
}

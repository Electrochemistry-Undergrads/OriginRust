//! File > Import > Auto Refresh... (T442): how often an imported workbook re-imports its source file, whether only
//! when the file changed, and whether the timer is paused; Stop Refreshing removes it. The timer itself runs in
//! `ArgosApp::run_auto_refresh`. Rules in `argos_core::auto_refresh`.

use crate::buttons::{PushButton as _, push};
use argos_core::WindowId;
use argos_core::auto_refresh::{AutoRefresh, MAX_SECONDS, MIN_SECONDS};
use eframe::egui;

pub enum RefreshOutcome {
    Open,
    Closed,
    /// Set the refresh (`None` stops it).
    Set {
        book: WindowId,
        refresh: Option<AutoRefresh>,
        /// Keep the book's data out of the project file (T534).
        skip_data: bool,
    },
}

pub struct AutoRefreshDialog {
    pub book: WindowId,
    /// The source file, shown.
    pub path: String,
    pub refresh: AutoRefresh,
    /// The book refreshes already (Stop Refreshing is offered).
    pub active: bool,
    /// Keep the book's data out of the project file (T534).
    pub skip_data: bool,
}

impl AutoRefreshDialog {
    pub fn new(book: &argos_core::Workbook) -> Option<Self> {
        let path = book.source.as_ref()?.path.clone();
        Some(AutoRefreshDialog {
            book: book.id,
            path,
            refresh: book.refresh.unwrap_or_default(),
            active: book.refresh.is_some(),
            skip_data: book.skip_saving_data,
        })
    }

    pub fn show(&mut self, ctx: &egui::Context) -> RefreshOutcome {
        let mut open = true;
        let mut outcome = RefreshOutcome::Open;
        egui::Window::new("Auto Refresh")
            .id(egui::Id::new("auto_refresh"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("Source: {}", self.path));
                ui.horizontal(|ui| {
                    ui.label("Check every");
                    ui.add(egui::DragValue::new(&mut self.refresh.every_seconds).range(MIN_SECONDS..=MAX_SECONDS));
                    ui.label("seconds");
                });
                ui.checkbox(&mut self.refresh.only_when_changed, "Only when the file has changed");
                ui.checkbox(&mut self.refresh.paused, "Paused");
                ui.separator();
                ui.checkbox(&mut self.skip_data, "Keep the data out of the project file")
                    .on_hover_text("The project file keeps only the link; opening the project reads the source again");
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        outcome = RefreshOutcome::Set {
                            book: self.book,
                            refresh: Some(self.refresh),
                            skip_data: self.skip_data,
                        };
                    }
                    if ui.add_enabled(self.active, push(egui::Button::new("Stop Refreshing"))).clicked() {
                        outcome = RefreshOutcome::Set { book: self.book, refresh: None, skip_data: self.skip_data };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = RefreshOutcome::Closed;
                    }
                });
            });
        if !open { RefreshOutcome::Closed } else { outcome }
    }
}

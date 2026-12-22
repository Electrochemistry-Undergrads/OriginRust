//! File > Import > PDF Tables... (T601): the pages of the chosen PDFs to read, as a list such as `1-3, 5, 8-`;
//! empty reads every page. Rules in `argos_io::pdf_tables`.

use crate::buttons::{PushButton as _, push};
use eframe::egui;
use std::path::PathBuf;

pub enum PdfPagesOutcome {
    Open,
    Closed,
    Import { files: Vec<PathBuf>, pages: String },
}

pub struct PdfPagesDialog {
    pub files: Vec<PathBuf>,
    pub pages: String,
    /// The workbook whose data the chosen pages replace (Data Connector > Change Subset..., T625); `None` imports
    /// new workbooks.
    pub reimport_into: Option<argos_core::WindowId>,
}

impl PdfPagesDialog {
    pub fn show(&mut self, ctx: &egui::Context) -> PdfPagesOutcome {
        let mut open = true;
        let mut outcome = PdfPagesOutcome::Open;
        let error = argos_io::pdf_tables::parse_pages(&self.pages).err();
        egui::Window::new("PDF Tables")
            .id(egui::Id::new("pdf_pages"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("{} PDF file(s); each page's tables become sheets.", self.files.len()));
                ui.horizontal(|ui| {
                    ui.label("Pages");
                    ui.add(egui::TextEdit::singleline(&mut self.pages).hint_text("all").desired_width(140.0));
                });
                ui.label(
                    egui::RichText::new("For example 1-3, 5, 8- (8- runs to the last page); empty reads all.").small(),
                );
                if let Some(e) = &error {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.add_enabled(error.is_none(), push(egui::Button::new("OK"))).clicked() {
                        outcome =
                            PdfPagesOutcome::Import { files: self.files.clone(), pages: self.pages.trim().to_string() };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = PdfPagesOutcome::Closed;
                    }
                });
            });
        if !open { PdfPagesOutcome::Closed } else { outcome }
    }
}

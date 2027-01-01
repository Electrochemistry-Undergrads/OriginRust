//! Plot > Statistics > QC (X bar R) Chart (T111): Origin 2016's "X bar R chart" prompt ("Please specify
//! subgroup size for Book1_B", 3 by default; measured 2026-11-16). OK makes the QC workbook and the chart
//! (`Project::plot_qc_xbar_r_sigma`); rules in `docs/spec/graphing.md`, "QC (X bar R) chart".

use crate::buttons::PushButton as _;
use argos_core::{ColumnId, Project};
use eframe::egui;

pub enum QcOutcome {
    Open,
    Closed,
    Make { column: ColumnId, size: usize, sigma: f64 },
}

pub struct QcDialog {
    pub column: ColumnId,
    /// `Book1_B`: the book and the column's short name.
    pub name: String,
    pub size: usize,
    /// Num Sigma (T111) as typed: the control limits at this many sigma, 3 by default. A text field, so that
    /// 0, a negative number or text is refused with a message on OK instead of being clamped by a widget.
    pub sigma_text: String,
    /// The message of a refused Num Sigma; the window stays open.
    pub error: Option<String>,
}

impl QcDialog {
    pub fn new(project: &Project, column: ColumnId) -> Option<Self> {
        let (book, _, col) = project.locate(column)?;
        Some(QcDialog {
            column,
            name: format!("{}_{}", book.name, col.short_name),
            size: 3,
            sigma_text: format!("{}", argos_core::qc::NUM_SIGMA),
            error: None,
        })
    }

    pub fn show(&mut self, ctx: &egui::Context) -> QcOutcome {
        let mut open = true;
        let mut outcome = QcOutcome::Open;
        egui::Window::new("X bar R chart")
            .id(egui::Id::new("qc_chart"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("Please specify subgroup size for {}", self.name));
                ui.add(
                    egui::DragValue::new(&mut self.size)
                        .range(argos_calc::qc::MIN_GROUP..=argos_calc::qc::MAX_GROUP)
                        .speed(0.1),
                );
                ui.horizontal(|ui| {
                    ui.label("Num Sigma");
                    ui.add(egui::TextEdit::singleline(&mut self.sigma_text).desired_width(60.0));
                });
                if let Some(message) = &self.error {
                    ui.colored_label(egui::Color32::RED, message);
                }
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        // The same check as the core's (`ProjectError::QcSigma`); the window stays open on a refusal.
                        match self.sigma_text.trim().parse::<f64>() {
                            Ok(sigma) if sigma.is_finite() && sigma > 0.0 => {
                                self.error = None;
                                outcome = QcOutcome::Make { column: self.column, size: self.size, sigma };
                            }
                            _ => self.error = Some(argos_core::project::ProjectError::QcSigma.to_string()),
                        }
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = QcOutcome::Closed;
                    }
                });
            });
        if !open { QcOutcome::Closed } else { outcome }
    }
}

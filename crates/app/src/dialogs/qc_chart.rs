//! Plot > Statistics > QC (X bar R) Chart (T111): Origin 2016's "X bar R chart" prompt ("Please specify
//! subgroup size for Book1_B", 3 by default; measured 2026-11-16). OK makes the QC workbook and the chart
//! (`Project::plot_qc_xbar_r`); rules in `docs/spec/graphing.md`, "QC (X bar R) chart".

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
    /// Num Sigma (T111): the control limits at this many sigma, 3 by default.
    pub sigma: f64,
}

impl QcDialog {
    pub fn new(project: &Project, column: ColumnId) -> Option<Self> {
        let (book, _, col) = project.locate(column)?;
        Some(QcDialog {
            column,
            name: format!("{}_{}", book.name, col.short_name),
            size: 3,
            sigma: argos_core::qc::NUM_SIGMA,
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
                    ui.add(egui::DragValue::new(&mut self.sigma).range(0.1..=10.0).speed(0.05).max_decimals(2));
                });
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        outcome = QcOutcome::Make { column: self.column, size: self.size, sigma: self.sigma };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = QcOutcome::Closed;
                    }
                });
            });
        if !open { QcOutcome::Closed } else { outcome }
    }
}

//! Plot > Statistics > Scatter Matrix (T114): the options of Origin's `plot_matrix` dialog that Argos builds
//! (Matrix Display, Show in Diagonal Cells, Variables in Diagonal Cells, Gap, Linear Fit with Pearson's r and
//! Adj. R-Square, Confidence Ellipse with its level), with the ones it does not build (listwise missing values)
//! shown disabled. OK makes the graph (`Project::plot_scatter_matrix`); rules in `docs/spec/graphing.md`, "Scatter matrix".

use crate::buttons::PushButton as _;
use argos_core::scatter_matrix::{MAX_GAP_PCT, MatrixDiagonal, MatrixDisplay, ScatterMatrixOptions};
use argos_core::{ColumnId, Project};
use eframe::egui;

pub enum ScatterMatrixOutcome {
    Open,
    Closed,
    Make { columns: Vec<ColumnId>, options: ScatterMatrixOptions },
}

pub struct ScatterMatrixDialog {
    pub columns: Vec<ColumnId>,
    /// The input range as shown: the columns' short names.
    pub range: String,
    pub options: ScatterMatrixOptions,
}

impl ScatterMatrixDialog {
    pub fn new(project: &Project, columns: Vec<ColumnId>) -> Self {
        let names: Vec<String> = columns
            .iter()
            .filter_map(|c| project.locate(*c).map(|(book, _, col)| format!("[{}]{}", book.name, col.short_name)))
            .collect();
        ScatterMatrixDialog { columns, range: names.join(", "), options: ScatterMatrixOptions::default() }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> ScatterMatrixOutcome {
        let mut open = true;
        let mut outcome = ScatterMatrixOutcome::Open;
        let o = &mut self.options;
        egui::Window::new("Plotting: plot_matrix")
            .id(egui::Id::new("scatter_matrix"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("scatter_matrix_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Input Data");
                    ui.label(&self.range);
                    ui.end_row();
                    ui.label("Matrix Display");
                    egui::ComboBox::from_id_salt("scatter_matrix_display").selected_text(o.display.label()).show_ui(
                        ui,
                        |ui| {
                            for d in MatrixDisplay::ALL {
                                ui.selectable_value(&mut o.display, d, d.label());
                            }
                        },
                    );
                    ui.end_row();
                    ui.label("Show in Diagonal Cells");
                    egui::ComboBox::from_id_salt("scatter_matrix_diagonal").selected_text(o.diagonal.label()).show_ui(
                        ui,
                        |ui| {
                            for d in MatrixDiagonal::ALL {
                                ui.selectable_value(&mut o.diagonal, d, d.label());
                            }
                        },
                    );
                    ui.end_row();
                    ui.label("Variables in Diagonal Cells");
                    ui.checkbox(&mut o.names, "");
                    ui.end_row();
                    ui.label("Gap (% of page)");
                    ui.add(egui::DragValue::new(&mut o.gap_pct).range(0.0..=MAX_GAP_PCT).speed(0.1));
                    ui.end_row();
                    // Each switch carries its name as the checkbox's own text, so it is named for screen readers too.
                    ui.checkbox(&mut o.linear_fit, "Linear Fit");
                    ui.end_row();
                    ui.horizontal(|ui| {
                        ui.add_space(18.0);
                        ui.add_enabled(o.linear_fit, egui::Checkbox::new(&mut o.pearson_r, "Pearson's r"));
                    });
                    ui.end_row();
                    ui.horizontal(|ui| {
                        ui.add_space(18.0);
                        ui.add_enabled(o.linear_fit, egui::Checkbox::new(&mut o.adj_r2, "Adj. R-Square"));
                    });
                    ui.end_row();
                    // The prediction ellipse of every cell (T114): ticked, the level is set below (95 % by default).
                    let mut ellipse_on = o.ellipse.is_some();
                    let mut level = o.ellipse.unwrap_or(95.0);
                    ui.checkbox(&mut ellipse_on, "Confidence Ellipse");
                    ui.end_row();
                    ui.horizontal(|ui| {
                        ui.add_space(18.0);
                        ui.label("Confidence Level (%)");
                        ui.add_enabled(
                            ellipse_on,
                            egui::DragValue::new(&mut level).range(0.1..=99.9).speed(0.5).max_decimals(1),
                        );
                    });
                    ui.end_row();
                    o.ellipse = ellipse_on.then_some(level);
                    // Origin's further option, not in Argos yet.
                    ui.add_enabled_ui(false, |ui| ui.label("Exclude Missing Values Listwise"))
                        .response
                        .on_disabled_hover_text(crate::menus::NOT_YET);
                    ui.add_enabled(false, egui::Checkbox::new(&mut false, ""));
                    ui.end_row();
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() || ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        outcome = ScatterMatrixOutcome::Make { columns: self.columns.clone(), options: *o };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = ScatterMatrixOutcome::Closed;
                    }
                });
            });
        if !open { ScatterMatrixOutcome::Closed } else { outcome }
    }
}

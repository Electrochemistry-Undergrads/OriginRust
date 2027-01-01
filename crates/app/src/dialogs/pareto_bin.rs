//! Plot > Statistics > Pareto Chart - Binned Data (T319): the category and count columns, and Origin's Combine
//! Smaller Values (off at first): By Percent or By Count, with the threshold. OK makes the ParetoBin sheet and its
//! chart, one undo step (`Project::plot_pareto_binned_with`); rules in `docs/spec/graphing.md`.

use crate::buttons::PushButton as _;
use argos_core::{ColumnId, ParetoCombine};
use eframe::egui;

pub enum ParetoBinOutcome {
    Open,
    Closed,
    Make { data: ColumnId, counts: ColumnId, combine: Option<ParetoCombine> },
}

pub struct ParetoBinDialog {
    pub data: ColumnId,
    pub counts: ColumnId,
    /// The names of the category and count columns, for the window.
    pub names: (String, String),
    pub combine: bool,
    pub by_percent: bool,
    /// The threshold: a percent of the total when `by_percent`, else a count. Argos's start values: 5 % and 5.
    pub percent: f64,
    pub count: f64,
}

impl ParetoBinDialog {
    pub fn new(data: ColumnId, counts: ColumnId, names: (String, String)) -> Self {
        ParetoBinDialog { data, counts, names, combine: false, by_percent: true, percent: 5.0, count: 5.0 }
    }

    fn combine_mode(&self) -> Option<ParetoCombine> {
        match (self.combine, self.by_percent) {
            (false, _) => None,
            (true, true) => Some(ParetoCombine::Percent(self.percent)),
            (true, false) => Some(ParetoCombine::Count(self.count)),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> ParetoBinOutcome {
        let mut open = true;
        let mut outcome = ParetoBinOutcome::Open;
        egui::Window::new("Pareto Chart - Binned Data")
            .id(egui::Id::new("pareto_bin"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("Category: {}", self.names.0));
                ui.label(format!("Count: {}", self.names.1));
                ui.checkbox(&mut self.combine, "Combine Smaller Values");
                ui.add_enabled_ui(self.combine, |ui| {
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.by_percent, true, "By Percent");
                        ui.radio_value(&mut self.by_percent, false, "By Count");
                    });
                    ui.horizontal(|ui| {
                        if self.by_percent {
                            ui.add(egui::DragValue::new(&mut self.percent).speed(0.1).suffix(" %"));
                        } else {
                            ui.add(egui::DragValue::new(&mut self.count).speed(0.1));
                        }
                        ui.label("Smaller categories are combined into Other");
                    });
                });
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        outcome = ParetoBinOutcome::Make {
                            data: self.data,
                            counts: self.counts,
                            combine: self.combine_mode(),
                        };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = ParetoBinOutcome::Closed;
                    }
                });
            });
        if !open { ParetoBinOutcome::Closed } else { outcome }
    }
}

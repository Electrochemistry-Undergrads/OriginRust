//! Column > Set Sampling Interval... and Show X Column... (T84): the fields of Origin's `colint`
//! (Initial X Value, X Increment, Units, Long Name) and `colshowx` (Clear Sampling Interval). The
//! work is `Project::set_sampling_interval` and `Project::show_x_column`; rules in
//! `docs/spec/workbook-model.md`, "Sampling interval".

use crate::buttons::PushButton as _;
use argos_core::ColumnId;
use argos_core::sampling::SamplingInterval;
use eframe::egui::{self, DragValue, RichText};

pub enum SamplingOutcome {
    Open,
    Closed,
    Set { columns: Vec<ColumnId>, x0: f64, inc: f64, long_name: String, units: String },
}

/// What the "From X Column" button of Set Sampling Interval offers (T228): the start, step, units and
/// long name of the selected column's evenly spaced X column, or why there is none.
pub type FromX = Result<(f64, f64, String, String), String>;

pub struct SamplingDialog {
    /// The selected column's X column checked for even spacing (T228); `None` without an X column.
    pub from_x: Option<FromX>,
    columns: Vec<ColumnId>,
    x0: f64,
    inc: f64,
    units: String,
    long_name: String,
    problem: Option<String>,
}

impl SamplingDialog {
    /// A window for `columns`, filled with the first one's interval or Origin's 1 and 1.
    pub fn new(columns: Vec<ColumnId>, current: Option<&SamplingInterval>) -> Self {
        let (x0, inc, units, long_name) = match current {
            Some(s) => (s.x0, s.inc, s.units.clone(), s.long_name.clone()),
            None => (1.0, 1.0, String::new(), String::new()),
        };
        SamplingDialog { from_x: None, columns, x0, inc, units, long_name, problem: None }
    }

    pub fn set_problem(&mut self, p: String) {
        self.problem = Some(p);
    }

    pub fn show(&mut self, ctx: &egui::Context) -> SamplingOutcome {
        let mut outcome = SamplingOutcome::Open;
        let mut open = true;
        egui::Window::new("Set Sampling Interval")
            .id(egui::Id::new("set_sampling_interval"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("sampling_grid").num_columns(2).show(ui, |ui| {
                    ui.label("Initial X Value");
                    ui.add(DragValue::new(&mut self.x0).speed(0.1));
                    ui.end_row();
                    ui.label("X Increment");
                    ui.add(DragValue::new(&mut self.inc).speed(0.1));
                    ui.end_row();
                    ui.label("Units");
                    ui.add(egui::TextEdit::singleline(&mut self.units).desired_width(160.0));
                    ui.end_row();
                    ui.label("Long Name");
                    ui.add(egui::TextEdit::singleline(&mut self.long_name).desired_width(160.0));
                    ui.end_row();
                });
                if let Some(from) = &self.from_x {
                    // Origin's vinc check (T228): take the start and step of the column's evenly spaced X.
                    if ui.push_button("From X Column").clicked() {
                        match from {
                            Ok((x0, inc, units, long_name)) => {
                                self.x0 = *x0;
                                self.inc = *inc;
                                if !units.is_empty() {
                                    self.units.clone_from(units);
                                }
                                if !long_name.is_empty() {
                                    self.long_name.clone_from(long_name);
                                }
                                self.problem = None;
                            }
                            Err(why) => self.problem = Some(why.clone()),
                        }
                    }
                }
                ui.weak("To clear the sampling interval, set both Initial X Value and X Increment to 1.");
                if let Some(p) = &self.problem {
                    ui.label(RichText::new(p).color(egui::Color32::from_rgb(190, 30, 30)));
                }
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        outcome = SamplingOutcome::Set {
                            columns: self.columns.clone(),
                            x0: self.x0,
                            inc: self.inc,
                            long_name: self.long_name.clone(),
                            units: self.units.clone(),
                        };
                    }
                    if ui.push_button("Cancel").clicked() {
                        outcome = SamplingOutcome::Closed;
                    }
                });
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    outcome = SamplingOutcome::Closed;
                }
            });
        if !open { SamplingOutcome::Closed } else { outcome }
    }
}

pub enum ShowXOutcome {
    Open,
    Closed,
    Show { columns: Vec<ColumnId>, clear: bool },
}

pub struct ShowXDialog {
    columns: Vec<ColumnId>,
    clear: bool,
    problem: Option<String>,
}

impl ShowXDialog {
    /// Origin's default leaves the interval in place.
    pub fn new(columns: Vec<ColumnId>) -> Self {
        ShowXDialog { columns, clear: false, problem: None }
    }

    pub fn set_problem(&mut self, p: String) {
        self.problem = Some(p);
    }

    pub fn show(&mut self, ctx: &egui::Context) -> ShowXOutcome {
        let mut outcome = ShowXOutcome::Open;
        let mut open = true;
        egui::Window::new("Show X Column")
            .id(egui::Id::new("show_x_column"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.checkbox(&mut self.clear, "Clear Sampling Interval");
                ui.weak(if self.clear {
                    "The new column becomes the X column and the interval is cleared."
                } else {
                    "The new column is a Disregard column; the interval stays."
                });
                if let Some(p) = &self.problem {
                    ui.label(RichText::new(p).color(egui::Color32::from_rgb(190, 30, 30)));
                }
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        outcome = ShowXOutcome::Show { columns: self.columns.clone(), clear: self.clear };
                    }
                    if ui.push_button("Cancel").clicked() {
                        outcome = ShowXOutcome::Closed;
                    }
                });
                if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    outcome = ShowXOutcome::Closed;
                }
            });
        if !open { ShowXOutcome::Closed } else { outcome }
    }
}

//! The Peak Analyzer's Baseline Mode controls for Straight Line and XPS (T781, analysis-tools.md 11.9),
//! for the window in `analysis.rs`: each value has an Auto box, and a ticked one shows the number
//! taken from the first input column.

use argos_calc::xps::{XpsAuto, xps_auto};
use argos_core::Project;
use argos_core::analysis::{ChainBaseline, RowRange, XpsMethod, XpsOptions, XpsRange, XpsStart};
use argos_core::ids::ColumnId;
use eframe::egui::{self, DragValue};

/// The first input's X and Y (missing outside the window's row range), read when the input changes.
#[derive(Debug, Clone)]
struct InputData {
    of: (ColumnId, RowRange),
    x: Vec<f64>,
    y: Vec<f64>,
}

/// The settings; a `None` value is a ticked Auto box.
#[derive(Debug, Clone)]
pub struct PeakBaselineOptions {
    /// Straight Line's A (Intercept) and B (Slope).
    pub intercept: Option<f64>,
    pub slope: Option<f64>,
    tougaard: bool,
    /// Tougaard's Option: Adjustable Parameter instead of Final Height.
    adjustable: bool,
    final_height: Option<f64>,
    parameter: Option<f64>,
    by_energy: bool,
    rows: (Option<usize>, Option<usize>),
    energies: (Option<f64>, Option<f64>),
    start: XpsStart,
    /// Add the Final Height to the baseline: on for the peak goals, off for the baseline goals.
    pub snap: bool,
    data: Option<InputData>,
}

impl Default for PeakBaselineOptions {
    fn default() -> Self {
        PeakBaselineOptions {
            intercept: None,
            slope: None,
            tougaard: false,
            adjustable: false,
            final_height: None,
            parameter: None,
            by_energy: false,
            rows: (None, None),
            energies: (None, None),
            start: XpsStart::Auto,
            snap: true,
            data: None,
        }
    }
}

impl PeakBaselineOptions {
    /// Reads the first input's points when it or the row range changed.
    pub fn load(&mut self, project: &Project, column: Option<&ColumnId>, range: RowRange) {
        let Some(&id) = column else {
            self.data = None;
            return;
        };
        if self.data.as_ref().is_some_and(|d| d.of == (id, range)) {
            return;
        }
        self.data = project.locate(id).and_then(|(_, sheet, col)| {
            let mut y = col.numeric()?.to_vec();
            let index = sheet.columns.iter().position(|c| c.id == id)?;
            let x: Vec<f64> = match sheet.x_for(index).and_then(|c| c.numeric()) {
                Some(x) => (0..y.len()).map(|i| x.get(i).copied().unwrap_or(f64::NAN)).collect(),
                None => (1..=y.len()).map(|i| i as f64).collect(),
            };
            for (i, v) in y.iter_mut().enumerate() {
                let inside = match range {
                    RowRange::All => true,
                    RowRange::Rows(a, b) => (a..=b).contains(&(i + 1)),
                    RowRange::XBetween(a, b) => (a.min(b)..=a.max(b)).contains(&x[i]),
                };
                if !inside {
                    *v = f64::NAN;
                }
            }
            Some(InputData { of: (id, range), x, y })
        });
    }

    pub fn line(&self) -> ChainBaseline {
        match (self.intercept, self.slope) {
            (None, None) => ChainBaseline::EndPoints,
            (intercept, slope) => ChainBaseline::Line { intercept, slope },
        }
    }

    pub fn xps(&self) -> XpsOptions {
        let final_height = self.final_height;
        XpsOptions {
            method: match (self.tougaard, self.adjustable) {
                (false, _) => XpsMethod::Shirley { final_height },
                (true, false) => XpsMethod::TougaardHeight { final_height },
                (true, true) => XpsMethod::TougaardParameter { parameter: self.parameter },
            },
            range: if self.by_energy {
                XpsRange::Energy(self.energies.0, self.energies.1)
            } else {
                XpsRange::Rows(self.rows.0, self.rows.1)
            },
            start: self.start,
            snap: self.snap,
        }
    }

    /// The inverse of [`PeakBaselineOptions::line`] (T169): a theme's straight line.
    pub fn set_line(&mut self, intercept: Option<f64>, slope: Option<f64>) {
        self.intercept = intercept;
        self.slope = slope;
    }

    /// The inverse of [`PeakBaselineOptions::xps`] (T169): the window shows what a theme holds.
    pub fn set_xps(&mut self, options: XpsOptions) {
        let (tougaard, adjustable) = match options.method {
            XpsMethod::Shirley { final_height } => {
                self.final_height = final_height;
                (false, false)
            }
            XpsMethod::TougaardHeight { final_height } => {
                self.final_height = final_height;
                (true, false)
            }
            XpsMethod::TougaardParameter { parameter } => {
                self.parameter = parameter;
                (true, true)
            }
        };
        self.tougaard = tougaard;
        self.adjustable = adjustable;
        match options.range {
            XpsRange::Rows(a, b) => {
                self.by_energy = false;
                self.rows = (a, b);
            }
            XpsRange::Energy(a, b) => {
                self.by_energy = true;
                self.energies = (a, b);
            }
        }
        self.start = options.start;
        self.snap = options.snap;
    }

    /// Straight Line: Origin's A (Intercept) and B (Slope).
    pub fn line_controls(&mut self, ui: &mut egui::Ui) {
        let auto = self.data.as_ref().and_then(|d| argos_calc::straight_line(&d.x, &d.y, None, None));
        egui::Grid::new("pa_line").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
            auto_number(ui, "A (Intercept)", &mut self.intercept, auto.map(|a| a.0));
            auto_number(ui, "B (Slope)", &mut self.slope, auto.map(|a| a.1));
        });
        ui.weak("Auto: the line through the first and the last point.");
    }

    /// Origin's XPS Baseline page (pa_xpsbase).
    pub fn xps_controls(&mut self, ui: &mut egui::Ui) {
        let auto = self.data.as_ref().map(|d| xps_auto(&d.x, &d.y, &self.xps()));
        let (values, problem): (Option<XpsAuto>, Option<&str>) = match auto {
            Some(Ok(a)) => (Some(a), None),
            Some(Err(why)) => (None, Some(why)),
            None => (None, None),
        };
        egui::Grid::new("pa_xps").num_columns(3).spacing([14.0, 6.0]).show(ui, |ui| {
            ui.label("Computation Range");
            egui::ComboBox::from_id_salt("pa_xps_range")
                .selected_text(if self.by_energy { "Energy" } else { "Row" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.by_energy, false, "Row");
                    ui.selectable_value(&mut self.by_energy, true, "Energy");
                });
            ui.end_row();
            if self.by_energy {
                auto_number(ui, "Energy(X) 1", &mut self.energies.0, values.map(|v| v.energies.0));
                auto_number(ui, "Energy(X) 2", &mut self.energies.1, values.map(|v| v.energies.1));
            } else {
                auto_row(ui, "Row 1", &mut self.rows.0, values.map(|v| v.rows.0));
                auto_row(ui, "Row 2", &mut self.rows.1, values.map(|v| v.rows.1));
            }
            ui.label("Method");
            egui::ComboBox::from_id_salt("pa_xps_method")
                .selected_text(if self.tougaard { "Tougaard" } else { "Shirley" })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.tougaard, false, "Shirley");
                    ui.selectable_value(&mut self.tougaard, true, "Tougaard");
                });
            ui.end_row();
            if self.tougaard {
                ui.label("Option");
                egui::ComboBox::from_id_salt("pa_xps_option")
                    .selected_text(if self.adjustable { "Adjustable Parameter" } else { "Final Height" })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.adjustable, false, "Final Height");
                        ui.selectable_value(&mut self.adjustable, true, "Adjustable Parameter");
                    });
                ui.end_row();
            }
            if self.tougaard && self.adjustable {
                auto_number(ui, "Adjustable Parameter", &mut self.parameter, values.and_then(|v| v.parameter));
            } else {
                auto_number(ui, "Final Height", &mut self.final_height, values.map(|v| v.final_height));
            }
            // Origin has no control for this; its help draws the baseline from the low end.
            ui.label("Starts at").on_hover_text("The end where the baseline is 0; Argos's own setting");
            const STARTS: [(XpsStart, &str); 3] = [
                (XpsStart::Auto, "the lower end"),
                (XpsStart::LowX, "low X (binding energy)"),
                (XpsStart::HighX, "high X (kinetic energy)"),
            ];
            egui::ComboBox::from_id_salt("pa_xps_start")
                .selected_text(STARTS.iter().find(|s| s.0 == self.start).map_or("", |s| s.1))
                .show_ui(ui, |ui| {
                    for (start, name) in STARTS {
                        ui.selectable_value(&mut self.start, start, name);
                    }
                });
            ui.end_row();
        });
        ui.checkbox(&mut self.snap, "Baseline under the data (add the Final Height)").on_hover_text(
            "Off: the baseline starts at 0, as Origin writes it, and the data less the baseline stand on the Final Height",
        );
        if let Some(why) = problem {
            ui.colored_label(egui::Color32::from_rgb(170, 30, 30), why);
        }
    }
}

/// Where the Auto box is ticked the automatic value is shown; unticking it starts from that value.
fn auto_box<T: Copy>(ui: &mut egui::Ui, name: &str, value: &mut Option<T>, auto: T) {
    let mut ticked = value.is_none();
    if ui.checkbox(&mut ticked, "Auto").on_hover_text(name).changed() {
        *value = (!ticked).then_some(auto);
    }
    ui.end_row();
}

fn auto_number(ui: &mut egui::Ui, name: &str, value: &mut Option<f64>, auto: Option<f64>) {
    ui.label(name);
    match value {
        Some(v) => {
            let speed = (v.abs() * 0.005).clamp(1e-12, 1e12);
            ui.add(DragValue::new(v).speed(speed).max_decimals(15));
        }
        None => {
            ui.weak(auto.map_or("--".into(), |a| argos_core::format::format_general(a, 7)));
        }
    }
    auto_box(ui, name, value, auto.unwrap_or(0.0));
}

fn auto_row(ui: &mut egui::Ui, name: &str, value: &mut Option<usize>, auto: Option<usize>) {
    ui.label(name);
    match value {
        Some(v) => {
            ui.add(DragValue::new(v).range(1..=10_000_000));
        }
        None => {
            ui.weak(auto.map_or("--".into(), |a| a.to_string()));
        }
    }
    auto_box(ui, name, value, auto.unwrap_or(1));
}

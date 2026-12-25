//! Plot > Specialized > Wind Rose - Raw Data... (T807; `docs/spec/graphing.md`, section 36): the settings of
//! Origin's `plot_windrose` dialog.

use crate::buttons::PushButton as _;
use argos_core::project::ProjectError;
use argos_core::windrose::{MAX_SECTORS, WindBins, WindRoseOptions, WindRoseTable, table};
use argos_core::{ColumnId, Project, WindowId};
use eframe::egui::{self, DragValue};

pub enum WindRoseOutcome {
    Open,
    Closed,
    Make,
}

/// The window that Plot > Specialized > Wind Rose - Raw Data... opens.
pub struct WindRoseDialog {
    pub y: ColumnId,
    /// The input as shown: the short names of the direction and the speed column.
    range: String,
    directions: Vec<f64>,
    speeds: Vec<f64>,
    pub options: WindRoseOptions,
    /// The Bin Ends box.
    pub ends: String,
    /// Bins: Bin Ends instead of Increment.
    pub by_ends: bool,
    /// Increment, when not automatic.
    pub increment: Option<f64>,
}

fn labels_name(n: u8) -> &'static str {
    match n {
        4 => "N-E-S-W",
        8 => "N-NE-E...",
        _ => "N-NNE-NE...",
    }
}

/// A speed and its Auto box, as in Origin's dialog. `auto` is shown while it is on.
fn speed_row(ui: &mut egui::Ui, name: &str, v: &mut Option<f64>, auto: f64, enabled: bool) {
    let label = ui.label(name);
    ui.horizontal(|ui| {
        let mut shown = v.unwrap_or(auto);
        let field = ui
            .add_enabled(enabled && v.is_some(), DragValue::new(&mut shown).speed(0.05).max_decimals(10))
            .labelled_by(label.id);
        if field.changed() {
            *v = Some(shown);
        }
        let mut on = v.is_none();
        if ui.add_enabled(enabled, egui::Checkbox::new(&mut on, "Auto")).changed() {
            *v = (!on).then_some(auto);
        }
    });
    ui.end_row();
}

/// A drop-down list of a few values with their names.
fn choice<T: PartialEq + Copy>(ui: &mut egui::Ui, name: &str, value: &mut T, all: &[(T, &str)]) {
    let label = ui.label(name);
    let shown = all.iter().find(|(v, _)| v == value).map_or("", |(_, n)| *n);
    egui::ComboBox::from_id_salt(("wind_rose", name))
        .width(230.0)
        .selected_text(shown)
        .show_ui(ui, |ui| {
            for (v, n) in all {
                ui.selectable_value(value, *v, *n);
            }
        })
        .response
        .labelled_by(label.id);
    ui.end_row();
}

impl WindRoseDialog {
    /// The window for the speed column of `ys`; the error says why there is no wind rose.
    pub fn new(project: &Project, ys: &[ColumnId]) -> Result<Self, ProjectError> {
        let &[y] = ys else {
            return Err(ProjectError::WindRoseColumns(
                "Wind Rose - Raw Data takes one speed column with its X column of directions",
            ));
        };
        let (x, directions, speeds) = project.wind_rose_columns(y)?;
        let name = |id| project.locate(id).map_or_else(String::new, |(_, _, c)| c.short_name.clone());
        let book = project.locate(y).map_or_else(String::new, |(b, _, _)| b.name.clone());
        Ok(WindRoseDialog {
            y,
            range: format!("[{book}]({},{})", name(x), name(y)),
            directions,
            speeds,
            options: WindRoseOptions::default(),
            ends: String::new(),
            by_ends: false,
            increment: None,
        })
    }

    /// The options as the boxes have them; an error for bin ends that are not numbers.
    fn chosen(&self) -> Result<WindRoseOptions, String> {
        let mut o = self.options.clone();
        o.bins = if self.by_ends {
            o.maximum = None;
            let ends = self
                .ends
                .split([' ', ',', ';'])
                .filter(|t| !t.is_empty())
                .map(|t| t.parse().map_err(|_| format!("{t} is not a number")))
                .collect::<Result<_, _>>()?;
            WindBins::Ends(ends)
        } else {
            WindBins::Increment(self.increment)
        };
        Ok(o)
    }

    fn binned(&self) -> Result<WindRoseTable, String> {
        table(&self.directions, &self.speeds, &self.chosen()?)
    }

    fn settings(&mut self, ui: &mut egui::Ui, binned: &Result<WindRoseTable, String>) {
        egui::Grid::new("wind_rose_settings").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            let o = &mut self.options;
            let label = ui.label("Number of Direction Sectors");
            ui.horizontal(|ui| {
                ui.add(DragValue::new(&mut o.sectors).range(2..=MAX_SECTORS).speed(0.1)).labelled_by(label.id);
                for n in [4, 8, 12, 16, 18, 24, 32, 36] {
                    ui.selectable_value(&mut o.sectors, n, n.to_string());
                }
            });
            ui.end_row();
            let labels = [4, 8, 16].map(|n| (n, labels_name(n)));
            choice(ui, "Direction Labels", &mut o.labels, &labels);
            choice(ui, "Spoke Style", &mut o.paddle, &[(false, "Sector"), (true, "Paddle")]);
        });
        ui.strong("Wind Speed");
        egui::Grid::new("wind_rose_speed").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            let bands = binned.as_ref().ok().map(|t| &t.bands);
            // The open band starts at the maximum speed.
            let top = bands.and_then(|b| b.last()).map_or(0.0, |b| b.0);
            let step = bands.and_then(|b| b.first()).map_or(1.0, |b| b.1 - b.0);
            speed_row(ui, "Minimum Speed (Calm)", &mut self.options.minimum, 0.0, true);
            speed_row(ui, "Maximum Speed", &mut self.options.maximum, top, !self.by_ends);
            choice(ui, "Bins", &mut self.by_ends, &[(false, "Increment"), (true, "Bin Ends")]);
            if self.by_ends {
                let label = ui.label("Bin Ends");
                ui.add(egui::TextEdit::singleline(&mut self.ends).desired_width(230.0))
                    .labelled_by(label.id)
                    .on_hover_text("The upper end of each speed interval, separated by spaces.");
                ui.end_row();
            } else {
                speed_row(ui, "Increment", &mut self.increment, step, true);
            }
            ui.label("Number of Intervals");
            ui.label(bands.map_or_else(String::new, |b| (b.len() - 1).to_string()));
            ui.end_row();
        });
        let o = &mut self.options;
        ui.checkbox(&mut o.calm_circle, "Show Calm Circle");
        egui::Grid::new("wind_rose_output").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
            choice(
                ui,
                "Orientation",
                &mut o.blowing_to,
                &[(false, "Direction (Blowing From)"), (true, "Flow Vector (Blowing To)")],
            );
            choice(ui, "Quantity to Compute", &mut o.percent, &[(false, "Count"), (true, "Percent Frequency")]);
        });
        ui.checkbox(&mut o.subtotal, "Subtotal Count for Each Speed Interval");
    }

    pub fn show(&mut self, ctx: &egui::Context) -> WindRoseOutcome {
        let mut open = true;
        let mut outcome = WindRoseOutcome::Open;
        egui::Window::new("Plotting: plot_windrose")
            .id(egui::Id::new("wind_rose"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Input");
                    ui.label(&self.range);
                });
                ui.separator();
                let binned = self.binned();
                self.settings(ui, &binned);
                let binned = self.binned();
                match &binned {
                    Ok(t) if t.below > 0 => {
                        ui.weak(format!(
                            "{} row(s) with a speed above 0 and below the minimum are in no interval.",
                            t.below
                        ));
                    }
                    Ok(_) => {}
                    Err(e) => {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                    }
                }
                ui.weak("The binned numbers go to a WindRose sheet of the workbook.");
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add_enabled_ui(binned.is_ok(), |ui| {
                        if ui.push_button("OK").clicked()
                            || (binned.is_ok() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        {
                            outcome = WindRoseOutcome::Make;
                        }
                    });
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = WindRoseOutcome::Closed;
                    }
                });
            });
        if open { outcome } else { WindRoseOutcome::Closed }
    }

    /// Makes the graph and the sheet.
    pub fn make(&self, project: &mut Project) -> Result<WindowId, ProjectError> {
        let options = self.chosen().map_err(ProjectError::WindRose)?;
        project.plot_wind_rose_raw(&[self.y], &options)
    }
}

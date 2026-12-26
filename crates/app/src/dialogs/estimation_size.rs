//! Statistics > Power and Sample Size > Sample Size for Estimation... (T770): the sample size whose confidence interval has
//! a wanted margin of error, or the margin of error of given sample sizes. It needs no worksheet data; the result goes to a
//! new workbook. Rules: `docs/spec/statistics.md` section 12.2.

use super::power::parse_list;
use crate::buttons::PushButton as _;
use argos_core::Document;
use argos_core::analysis::{EstimatedParameter, EstimationGoal, EstimationPlan, EstimationSpec, IntervalSide, Report};
use eframe::egui;
use egui::DragValue;

/// The Sample Size for Estimation window.
pub struct EstimationSizeDialog {
    parameter: EstimatedParameter,
    sd_known: bool,
    value: f64,
    /// True: the margins of error of sample sizes; false: the sample sizes for margins of error.
    find_margin: bool,
    margins_text: String,
    sizes_text: String,
    /// In percent.
    level: f64,
    side: IntervalSide,
    exposure: f64,
    problem: Option<String>,
    undo_token: u64,
}

/// What the window did in a frame.
pub enum EstimationSizeOutcome {
    Open,
    Closed,
    Done(Box<Report>),
}

impl Default for EstimationSizeDialog {
    fn default() -> Self {
        EstimationSizeDialog {
            parameter: EstimatedParameter::Mean { sd_known: false },
            sd_known: false,
            value: 1.0,
            find_margin: false,
            margins_text: "0.5".into(),
            sizes_text: "50 100 200".into(),
            level: 95.0,
            side: IntervalSide::TwoSided,
            exposure: 1.0,
            problem: None,
            undo_token: crate::dialogs::analysis::next_undo_token(),
        }
    }
}

/// The parameters with their names and the name of the value typed for them.
const PARAMETERS: [(EstimatedParameter, &str, &str); 6] = [
    (EstimatedParameter::Mean { sd_known: false }, "Mean (Normal)", "Standard Deviation"),
    (EstimatedParameter::StandardDeviation, "Standard Deviation (Normal)", "Standard Deviation"),
    (EstimatedParameter::Variance, "Variance (Normal)", "Variance"),
    (EstimatedParameter::Proportion, "Proportion (Binomial)", "Proportion"),
    (EstimatedParameter::PoissonRate, "Rate (Poisson)", "Rate"),
    (EstimatedParameter::PoissonMean, "Mean (Poisson)", "Mean"),
];

const SIDES: [(IntervalSide, &str); 3] = [
    (IntervalSide::TwoSided, "Two-sided"),
    (IntervalSide::LowerBound, "Lower Bound"),
    (IntervalSide::UpperBound, "Upper Bound"),
];

impl EstimationSizeDialog {
    /// The request as the fields say.
    pub fn spec(&self) -> Result<EstimationSpec, String> {
        let mean = matches!(self.parameter, EstimatedParameter::Mean { .. });
        let rate = self.parameter == EstimatedParameter::PoissonRate;
        Ok(EstimationSpec {
            plan: EstimationPlan {
                parameter: if mean { EstimatedParameter::Mean { sd_known: self.sd_known } } else { self.parameter },
                value: self.value,
                level: self.level / 100.0,
                side: self.side,
                exposure: if rate { self.exposure } else { 1.0 },
            },
            goal: if self.find_margin {
                EstimationGoal::Margins(parse_list(&self.sizes_text)?)
            } else {
                EstimationGoal::SampleSizes(parse_list(&self.margins_text)?)
            },
        })
    }

    fn run(&mut self, doc: &mut Document) -> Result<Report, String> {
        let spec = self.spec()?;
        doc.apply_merging("Sample size for estimation", self.undo_token, |p| p.sample_size_estimation(&spec))
            .map_err(|e| e.to_string())
    }

    fn fields(&mut self, ui: &mut egui::Ui) {
        let (_, name, value_name) = *PARAMETERS.iter().find(|p| p.0 == self.parameter).expect("a listed parameter");
        let label = ui.label("Parameter").id;
        egui::ComboBox::from_id_salt("estimation_parameter")
            .selected_text(name)
            .width(200.0)
            .show_ui(ui, |ui| {
                for (parameter, name, _) in PARAMETERS {
                    if ui.selectable_label(self.parameter == parameter, name).clicked() {
                        self.parameter = parameter;
                        // A proportion lies below 1; the value of another parameter may not fit.
                        if parameter == EstimatedParameter::Proportion && self.value >= 1.0 {
                            self.value = 0.5;
                        }
                    }
                }
            })
            .response
            .labelled_by(label);
        ui.end_row();
        let label = ui.label(value_name).id;
        ui.add(DragValue::new(&mut self.value).speed(0.01).range(1e-12..=1e12)).labelled_by(label);
        ui.end_row();
        ui.label("Calculate");
        ui.horizontal(|ui| {
            ui.radio_value(&mut self.find_margin, false, "Sample Sizes");
            ui.radio_value(&mut self.find_margin, true, "Margins of Error");
        });
        ui.end_row();
        let (what, text) = if self.find_margin {
            ("Sample sizes", &mut self.sizes_text)
        } else {
            ("Margins of error", &mut self.margins_text)
        };
        let label = ui.label(what).id;
        ui.add(egui::TextEdit::singleline(text).desired_width(160.0)).labelled_by(label);
        ui.end_row();
        let label = ui.label("Confidence Level (%)").id;
        ui.add(DragValue::new(&mut self.level).speed(0.1).range(0.01..=99.999)).labelled_by(label);
        ui.end_row();
        let label = ui.label("Confidence Interval").id;
        let side = SIDES.iter().find(|s| s.0 == self.side).expect("a listed side").1;
        egui::ComboBox::from_id_salt("estimation_side")
            .selected_text(side)
            .show_ui(ui, |ui| {
                for (side, name) in SIDES {
                    ui.selectable_value(&mut self.side, side, name);
                }
            })
            .response
            .labelled_by(label);
        ui.end_row();
        if matches!(self.parameter, EstimatedParameter::Mean { .. }) {
            ui.label("");
            ui.checkbox(&mut self.sd_known, "Assume population standard deviation is known");
            ui.end_row();
        }
        if self.parameter == EstimatedParameter::PoissonRate {
            let label = ui.label("Exposure").id;
            ui.add(DragValue::new(&mut self.exposure).speed(0.01).range(1e-12..=1e12)).labelled_by(label);
            ui.end_row();
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> EstimationSizeOutcome {
        let mut open = true;
        let mut outcome = EstimationSizeOutcome::Open;
        let window = egui::Window::new("Sample Size for Estimation").open(&mut open);
        window.collapsible(false).resizable(false).show(ctx, |ui| {
            egui::Grid::new("estimation_grid").num_columns(2).show(ui, |ui| self.fields(ui));
            ui.weak("Separate several values with spaces or commas.");
            if let Some(p) = &self.problem {
                ui.colored_label(ui.visuals().error_fg_color, p);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.push_button("OK").clicked() {
                    match self.run(doc) {
                        Ok(report) => outcome = EstimationSizeOutcome::Done(Box::new(report)),
                        Err(e) => self.problem = Some(e),
                    }
                }
                if ui.push_button("Cancel").clicked() {
                    outcome = EstimationSizeOutcome::Closed;
                }
            });
        });
        if !open && matches!(outcome, EstimationSizeOutcome::Open) {
            outcome = EstimationSizeOutcome::Closed;
        }
        outcome
    }
}

//! Statistics > Power and Sample Size: one window for the power of a t test, the one-way ANOVA or a proportion,
//! variance or Poisson rate test (T415, T770), or the sample size that reaches a wanted power. It needs no worksheet
//! data; the result goes to a new workbook.

use crate::buttons::PushButton as _;
use argos_core::Document;
use argos_core::analysis::Report;
use argos_core::analysis::{PowerGoal, PowerKind, PowerSide, PowerSpec};
use eframe::egui;
use egui::DragValue;

/// The window of one power analysis.
pub struct PowerDialog {
    kind: PowerKind,
    /// True: compute sample sizes for the wanted powers; false: the powers of the sample sizes.
    find_size: bool,
    alpha: f64,
    two_sided: bool,
    /// Proportion, variance and rate tests: the side of a one-sided test.
    side: PowerSide,
    /// The hypothesized value of a one-sample test, the first group's of a two-sample test.
    base: f64,
    /// The values compared with it, separated by spaces or commas.
    alternatives_text: String,
    sd: f64,
    levels: f64,
    css: f64,
    sizes_text: String,
    powers_text: String,
    /// T500: the second group's size over the first's, the pooled two-proportion test, the exact one-proportion test.
    ratio: f64,
    pooled: bool,
    exact: bool,
    /// T770: the methods of two variances, the exposures of Poisson rates, the power curve.
    levene: bool,
    f_test: bool,
    exposure: (f64, f64),
    curve: bool,
    problem: Option<String>,
    undo_token: u64,
}

/// What the window did in a frame.
pub enum PowerOutcome {
    Open,
    Closed,
    Done(Box<Report>),
}

/// Numbers separated by spaces, commas or semicolons.
pub(super) fn parse_list(text: &str) -> Result<Vec<f64>, String> {
    text.split([',', ' ', ';'])
        .filter(|s| !s.trim().is_empty())
        .map(|s| s.trim().parse::<f64>().map_err(|_| format!("'{}' is not a number", s.trim())))
        .collect()
}

/// The labels of the hypothesized or first value and of the alternative or second one; `None` where there is none.
fn value_labels(kind: PowerKind) -> (Option<&'static str>, Option<&'static str>) {
    match kind {
        PowerKind::OneSampleT => (Some("Null Mean"), Some("Alternative Mean(s)")),
        PowerKind::TwoSampleT => (Some("1st Group Mean"), Some("2nd Group Mean(s)")),
        PowerKind::PairedT => (None, Some("Mean Difference(s)")),
        PowerKind::Anova => (None, None),
        PowerKind::OneProportion => (Some("Null Proportion"), Some("Alternative Proportion(s)")),
        PowerKind::TwoProportions => (Some("1st Group Proportion"), Some("2nd Group Proportion(s)")),
        PowerKind::OneVariance => (Some("Null Variance"), Some("Alternative Variance(s)")),
        PowerKind::TwoVariances => (Some("1st Group Variance"), Some("2nd Group Variance(s)")),
        PowerKind::OnePoissonRate => (Some("Null Rate"), Some("Alternative Rate(s)")),
        PowerKind::TwoPoissonRates => (Some("1st Group Rate"), Some("2nd Group Rate(s)")),
    }
}

fn is_rate(kind: PowerKind) -> bool {
    matches!(kind, PowerKind::OnePoissonRate | PowerKind::TwoPoissonRates)
}

impl PowerDialog {
    pub fn new(kind: PowerKind) -> Self {
        let (base, alternative) = match kind {
            PowerKind::OneProportion => (0.5, "0.6"),
            PowerKind::TwoProportions => (0.6, "0.5"),
            PowerKind::OneVariance => (1.0, "2"),
            PowerKind::TwoVariances => (2.0, "1"),
            PowerKind::OnePoissonRate => (5.0, "6"),
            PowerKind::TwoPoissonRates => (6.0, "5"),
            _ => (0.0, "1"),
        };
        PowerDialog {
            kind,
            find_size: false,
            alpha: 0.05,
            two_sided: true,
            side: PowerSide::Greater,
            base,
            alternatives_text: alternative.to_string(),
            sd: 1.0,
            levels: 3.0,
            css: 1.0,
            sizes_text: "50 100 200".to_string(),
            powers_text: "0.9 0.95 0.99".to_string(),
            ratio: 1.0,
            pooled: true,
            exact: false,
            levene: true,
            f_test: true,
            exposure: (1.0, 1.0),
            curve: false,
            problem: None,
            undo_token: crate::dialogs::analysis::next_undo_token(),
        }
    }

    #[cfg(test)]
    pub fn kind(&self) -> PowerKind {
        self.kind
    }

    /// The inputs as typed, or what is wrong with them.
    pub fn spec(&self) -> Result<PowerSpec, String> {
        let goal = if self.find_size {
            PowerGoal::SampleSize(parse_list(&self.powers_text)?)
        } else {
            PowerGoal::Power(parse_list(&self.sizes_text)?)
        };
        // One alternative is a plain value of the request; several are a list.
        let (mut alternatives, mut single) = (Vec::new(), self.base);
        if let (_, Some(label)) = value_labels(self.kind) {
            alternatives = parse_list(&self.alternatives_text)?;
            single = *alternatives.first().ok_or_else(|| format!("give a value for {label}"))?;
            if alternatives.len() == 1 {
                alternatives.clear();
            }
        }
        let (mean1, mean2) = if self.kind.two_groups() { (self.base, single) } else { (single, self.base) };
        let rate_test = self.kind.rate_test().is_some();
        let only = |here: bool, v: f64| if here { v } else { 1.0 };
        Ok(PowerSpec {
            kind: self.kind,
            goal,
            alpha: self.alpha,
            two_sided: self.two_sided,
            mean1,
            mean2,
            sd: self.sd,
            levels: self.levels,
            css: self.css,
            ratio: only(matches!(self.kind, PowerKind::TwoProportions | PowerKind::TwoVariances), self.ratio),
            pooled: self.pooled,
            exact: self.exact && self.kind == PowerKind::OneProportion,
            alternatives,
            side: (rate_test && !self.two_sided).then_some(self.side),
            levene: self.levene,
            f_test: self.f_test,
            exposure: (
                only(is_rate(self.kind), self.exposure.0),
                only(self.kind == PowerKind::TwoPoissonRates, self.exposure.1),
            ),
            curve: self.curve && self.kind != PowerKind::Anova,
        })
    }

    fn run(&mut self, doc: &mut Document) -> Result<Report, String> {
        let spec = self.spec()?;
        doc.apply_merging("Power and sample size", self.undo_token, |p| p.power_analysis(&spec))
            .map_err(|e| e.to_string())
    }

    /// The Alternative Hypothesis list of the proportion, variance and rate tests.
    fn hypothesis(&mut self, ui: &mut egui::Ui) {
        let label = ui.label("Alternative Hypothesis").id;
        let now = match (self.two_sided, self.side) {
            (true, _) => "Not Equal",
            (false, PowerSide::Greater) => "Greater Than",
            (false, PowerSide::Less) => "Less Than",
        };
        egui::ComboBox::from_id_salt("power_hypothesis")
            .selected_text(now)
            .show_ui(ui, |ui| {
                for (text, two_sided, side) in [
                    ("Not Equal", true, self.side),
                    ("Greater Than", false, PowerSide::Greater),
                    ("Less Than", false, PowerSide::Less),
                ] {
                    if ui.selectable_label(now == text, text).clicked() {
                        (self.two_sided, self.side) = (two_sided, side);
                    }
                }
            })
            .response
            .labelled_by(label);
        ui.end_row();
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> PowerOutcome {
        let mut open = true;
        let mut outcome = PowerOutcome::Open;
        let title = format!("Power and Sample Size: {}", self.kind.label());
        egui::Window::new(title).open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Compute");
                ui.radio_value(&mut self.find_size, false, "Power");
                ui.radio_value(&mut self.find_size, true, "Sample Size");
            });
            egui::Grid::new("power_grid").num_columns(2).show(ui, |ui| {
                let (first, second) = value_labels(self.kind);
                let rate_test = self.kind.rate_test().is_some();
                if let Some(l) = first {
                    let l = ui.label(l).id;
                    ui.add(DragValue::new(&mut self.base).speed(0.01)).labelled_by(l);
                    ui.end_row();
                }
                if let Some(l) = second {
                    let l = ui.label(l).id;
                    ui.add(egui::TextEdit::singleline(&mut self.alternatives_text).desired_width(160.0)).labelled_by(l);
                    ui.end_row();
                }
                if self.kind == PowerKind::Anova {
                    ui.label("Number of groups");
                    ui.add(DragValue::new(&mut self.levels).speed(1.0).range(2.0..=100.0));
                    ui.end_row();
                    ui.label("Corrected sum of squares of the means");
                    ui.add(DragValue::new(&mut self.css).speed(0.01).range(0.0..=1e9));
                    ui.end_row();
                }
                if !rate_test {
                    ui.label(if self.kind == PowerKind::Anova {
                        "Standard deviation (root MSE)"
                    } else {
                        "Standard deviation"
                    });
                    ui.add(DragValue::new(&mut self.sd).speed(0.01).range(1e-12..=1e12));
                    ui.end_row();
                }
                ui.label("Significance level");
                ui.add(DragValue::new(&mut self.alpha).speed(0.001).range(0.0001..=0.5));
                ui.end_row();
                if rate_test {
                    self.hypothesis(ui);
                } else if self.kind != PowerKind::Anova {
                    ui.label("Test");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.two_sided, true, "2-sided");
                        ui.radio_value(&mut self.two_sided, false, "1-sided");
                    });
                    ui.end_row();
                }
                // T500: the test variants and unequal groups.
                if self.kind == PowerKind::OneProportion {
                    ui.label("Method");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.exact, false, "Normal approximation");
                        ui.radio_value(&mut self.exact, true, "Exact binomial");
                    });
                    ui.end_row();
                }
                if self.kind == PowerKind::TwoProportions {
                    ui.label("Standard error");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.pooled, true, "Pooled");
                        ui.radio_value(&mut self.pooled, false, "Unpooled");
                    });
                    ui.end_row();
                }
                if matches!(self.kind, PowerKind::TwoProportions | PowerKind::TwoVariances) {
                    ui.label("Group 2 size / group 1 size");
                    ui.add(DragValue::new(&mut self.ratio).speed(0.01).range(0.01..=100.0));
                    ui.end_row();
                }
                if self.kind == PowerKind::TwoVariances {
                    ui.label("Test Methods");
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.levene, "Levene's");
                        ui.checkbox(&mut self.f_test, "F Test");
                    });
                    ui.end_row();
                }
                if is_rate(self.kind) {
                    let exposure = |v| DragValue::new(v).speed(0.01).range(1e-12..=1e12);
                    let label = ui.label("Exposure").id;
                    ui.horizontal(|ui| {
                        ui.add(exposure(&mut self.exposure.0)).labelled_by(label);
                        if self.kind == PowerKind::TwoPoissonRates {
                            let label = ui.label("2nd group").id;
                            ui.add(exposure(&mut self.exposure.1)).labelled_by(label);
                        }
                    });
                    ui.end_row();
                }
                if self.find_size {
                    ui.label("Powers");
                    ui.add(egui::TextEdit::singleline(&mut self.powers_text).desired_width(160.0));
                } else {
                    ui.label(if self.kind.per_group() { "Sample sizes (per group)" } else { "Sample sizes" });
                    ui.add(egui::TextEdit::singleline(&mut self.sizes_text).desired_width(160.0));
                }
                ui.end_row();
                if self.kind != PowerKind::Anova {
                    ui.label("");
                    ui.checkbox(&mut self.curve, "Power Curve");
                    ui.end_row();
                }
            });
            ui.weak("Separate several values with spaces or commas.");
            if let Some(p) = &self.problem {
                ui.colored_label(ui.visuals().error_fg_color, p);
            }
            ui.separator();
            ui.horizontal(|ui| {
                if ui.push_button("OK").clicked() {
                    match self.run(doc) {
                        Ok(report) => outcome = PowerOutcome::Done(Box::new(report)),
                        Err(e) => self.problem = Some(e),
                    }
                }
                if ui.push_button("Cancel").clicked() {
                    outcome = PowerOutcome::Closed;
                }
            });
        });
        if !open && matches!(outcome, PowerOutcome::Open) {
            outcome = PowerOutcome::Closed;
        }
        outcome
    }
}

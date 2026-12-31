//! The window of Statistics > Statistical Process Control > Control Chart (T792): the chart, the subgroups, the
//! estimates and the tests for special causes. What is computed is in `argos_calc::controlchart`.

use crate::buttons::PushButton;
use argos_core::ColumnId;
use argos_core::analysis::{ChartType, ControlChartSpec, ControlSigma, Tool};
use eframe::egui;

const TEST_NAMES: [&str; 8] = [
    "1 Point More Than K Standard Deviations From Center Line",
    "K Points in a Row on Same Side of Center Line",
    "K Points in a Row, All Increasing or All Decreasing",
    "K Points in a Row, Alternating Up And Down",
    "K Out of K+1 Points More Than 2 Standard Deviations From Center Line (Same Side)",
    "K Out of K+1 Points More Than 1 Standard Deviation From Center Line (Same Side)",
    "K Points In a Row Within 1 Standard Deviation of Center Line (Either Side)",
    "K Points In a Row More Than 1 Standard Deviation From Center Line (Either Side)",
];

/// What the window holds.
#[derive(Clone)]
pub struct ControlChartState {
    spec: ControlChartSpec,
    /// The column of subgroup IDs (measurements) or sizes (counts); `None`: a fixed size.
    group: Option<ColumnId>,
}

impl Default for ControlChartState {
    fn default() -> Self {
        ControlChartState { spec: ControlChartSpec { subgroup: 5, ..Default::default() }, group: None }
    }
}

impl ControlChartState {
    /// Whether the chart reads its subgroups from a column.
    fn uses_column(&self) -> bool {
        let chart = self.spec.options.chart;
        self.group.is_some() && !chart.is_individual() && chart != ChartType::C
    }

    /// Whether the chart reads the length of a moving range: it plots them, or sigma can come from them.
    fn uses_range_length(&self) -> bool {
        use ChartType as C;
        let chart = self.spec.options.chart;
        if matches!(chart, C::Imr | C::MovingRange) {
            return true;
        }
        if chart.is_attribute() {
            return false;
        }
        match self.spec.options.method {
            ControlSigma::MovingRange | ControlSigma::MedianRange => true,
            // Automatic takes moving ranges for single values. A column of IDs may name each value once.
            ControlSigma::Auto => {
                !matches!(chart, C::XbarR | C::XbarS | C::R | C::S)
                    && (chart.is_individual() || self.group.is_some() || self.spec.subgroup == 1)
            }
            _ => false,
        }
    }

    pub fn tool(&self) -> Result<Tool, String> {
        let mut spec = self.spec;
        if spec.options.chart.is_individual() || spec.options.chart == ChartType::C {
            spec.subgroup = 1;
        }
        spec.last_column = self.uses_column();
        // What another chart was given in a box that this one does not show is not sent along.
        if spec.options.chart == ChartType::Cusum {
            spec.options.mean = None;
        }
        if spec.options.chart.is_attribute() {
            spec.options.sigma = None;
        }
        Ok(Tool::ControlChart(spec))
    }

    /// The data columns, then the column of subgroups.
    pub fn columns(&self, chosen: &[ColumnId]) -> Vec<ColumnId> {
        match self.group.filter(|_| self.uses_column()) {
            Some(group) => chosen.iter().copied().filter(|id| *id != group).chain([group]).collect(),
            None => chosen.to_vec(),
        }
    }

    /// The column of subgroups stays while it is one of the sheet's.
    pub fn keep_group(&mut self, sheet: &argos_core::Worksheet) {
        if self.group.is_some_and(|id| sheet.column(id).is_none()) {
            self.group = None;
        }
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, columns: &[(ColumnId, String)]) {
        let shows_range_length = self.uses_range_length();
        let o = &mut self.spec.options;
        ui.horizontal(|ui| {
            let label = ui.label("Chart");
            egui::ComboBox::from_id_salt("control_chart_type")
                .height(460.0)
                .width(180.0)
                .selected_text(o.chart.name())
                .show_ui(ui, |ui| {
                    for chart in ChartType::ALL {
                        ui.selectable_value(&mut o.chart, chart, chart.name());
                    }
                })
                .response
                .labelled_by(label.id);
        });
        let chart = o.chart;
        let attribute = chart.is_attribute();
        ui.label("Every chosen column is a chart of its own, in row order; missing values are left out.");
        if !chart.is_individual() && chart != ChartType::C {
            ui.horizontal(|ui| {
                let label = ui.label(if attribute { "Subgroup sizes" } else { "Subgroups" });
                let shown = columns
                    .iter()
                    .find(|(c, _)| Some(*c) == self.group)
                    .map_or("A fixed size", |(_, text)| text.as_str());
                egui::ComboBox::from_id_salt("control_chart_group")
                    .width(180.0)
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.group, None, "A fixed size");
                        for (id, text) in columns {
                            ui.selectable_value(&mut self.group, Some(*id), text);
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
            if self.group.is_none() {
                ui.horizontal(|ui| {
                    let label = ui.label("Subgroup size");
                    ui.add(egui::DragValue::new(&mut self.spec.subgroup).range(1..=1_000_000_000))
                        .labelled_by(label.id);
                });
            }
        }
        let optional = |ui: &mut egui::Ui, name: &str, value: &mut Option<f64>, start: f64| {
            ui.horizontal(|ui| {
                let mut on = value.is_some();
                if ui.checkbox(&mut on, name).changed() {
                    *value = on.then_some(start);
                }
                if let Some(v) = value {
                    ui.add(egui::DragValue::new(v).speed(0.01));
                }
            });
        };
        let mean_name = match chart {
            ChartType::P | ChartType::LaneyP | ChartType::Np => "Historical proportion",
            ChartType::U | ChartType::LaneyU => "Historical rate",
            ChartType::C => "Historical count",
            _ => "Historical mean",
        };
        if chart != ChartType::Cusum {
            optional(ui, mean_name, &mut o.mean, 0.0);
        }
        if !attribute {
            optional(ui, "Historical sigma", &mut o.sigma, 1.0);
            ui.horizontal(|ui| {
                let label = ui.label("Standard deviation");
                let methods = [
                    (ControlSigma::Auto, "Automatic"),
                    (ControlSigma::Rbar, "R bar"),
                    (ControlSigma::Sbar, "S bar"),
                    (ControlSigma::Pooled, "Pooled"),
                    (ControlSigma::MovingRange, "Mean moving range"),
                    (ControlSigma::MedianRange, "Median moving range"),
                    (ControlSigma::Mssd, "Mean squared successive difference"),
                ];
                let shown = methods.iter().find(|(m, _)| *m == o.method).map_or("", |(_, n)| n);
                egui::ComboBox::from_id_salt("control_chart_sigma")
                    .width(230.0)
                    .selected_text(shown)
                    .show_ui(ui, |ui| {
                        for (method, name) in methods {
                            ui.selectable_value(&mut o.method, method, name);
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
            ui.checkbox(&mut o.unbias, "Unbiasing constant");
        }
        let number = |ui: &mut egui::Ui, name: &str, value: &mut f64, speed: f64| {
            ui.horizontal(|ui| {
                let label = ui.label(name);
                ui.add(egui::DragValue::new(value).speed(speed)).labelled_by(label.id);
            });
        };
        let whole = |ui: &mut egui::Ui, name: &str, value: &mut usize| {
            ui.horizontal(|ui| {
                let label = ui.label(name);
                ui.add(egui::DragValue::new(value).range(1..=25)).labelled_by(label.id);
            });
        };
        if shows_range_length {
            whole(ui, "Length of moving range", &mut o.range_length);
        }
        match chart {
            ChartType::MovingAverage => whole(ui, "Length of moving average", &mut o.average_length),
            ChartType::Ewma => number(ui, "EWMA weight", &mut o.weight, 0.01),
            ChartType::Cusum => {
                optional(ui, "Target", &mut o.target, 0.0);
                number(ui, "Decision interval h", &mut o.h, 0.05);
                number(ui, "Slack k", &mut o.slack, 0.05);
                optional(ui, "Fast initial response", &mut o.fir, 2.0);
                ui.checkbox(&mut o.reset, "Reset after a signal");
            }
            _ => {}
        }

        ui.separator();
        // Which tests the chart has: all for means and individuals, 1 to 4 for ranges and counts.
        let tests = if chart.is_time_weighted() {
            1
        } else if attribute || matches!(chart, ChartType::R | ChartType::S | ChartType::MovingRange) {
            4
        } else {
            8
        };
        ui.horizontal(|ui| {
            ui.label("Tests for special causes");
            if tests > 1 && ui.push_button("Perform All Tests").clicked() {
                o.tests.on = [true; 8];
            }
        });
        for (i, name) in TEST_NAMES.iter().take(tests).enumerate() {
            ui.horizontal(|ui| {
                if chart == ChartType::Cusum {
                    ui.checkbox(&mut o.tests.on[i], "Point(s) beyond control limits");
                    return;
                }
                ui.checkbox(&mut o.tests.on[i], *name);
                if o.tests.on[i] || i == 0 {
                    let label = ui.label("K");
                    let drag = egui::DragValue::new(&mut o.tests.k[i]).speed(0.1).range(0.1..=1000.0);
                    ui.add(if i == 0 { drag } else { drag.fixed_decimals(0) }).labelled_by(label.id);
                }
            });
        }
        ui.checkbox(&mut self.spec.graph, "Control chart graph");
    }
}

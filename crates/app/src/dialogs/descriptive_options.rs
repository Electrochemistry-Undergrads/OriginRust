//! The options of Statistics on Columns and Statistics on Rows: the quantities by Origin's groups, the weights and the
//! divisor of the variance (T763).

use super::analysis::parse_percentiles;
use argos_core::ColumnId;
use argos_core::analysis::{
    QuantileMethod, RowStatsSpec, StatQuantities, StatQuantity, StatWeights, StatisticsSpec, VarianceDivisor,
};
use eframe::egui::{self, DragValue};

/// Origin's Weight Method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum WeightMethod {
    #[default]
    None,
    Direct,
    Instrumental,
    Statistical,
}

impl WeightMethod {
    const ALL: [WeightMethod; 4] = [Self::None, Self::Direct, Self::Instrumental, Self::Statistical];

    fn label(self) -> &'static str {
        match self {
            Self::None => "No weighting",
            Self::Direct => "Direct (the columns hold weights)",
            Self::Instrumental => "Instrumental (1/error\u{b2}, the columns hold errors)",
            Self::Statistical => "Statistical (1/value)",
        }
    }
}

/// The state of the Statistics on Columns page.
#[derive(Debug, Clone, Default)]
pub(super) struct DescriptiveState {
    spec: StatisticsSpec,
    /// The Percentiles (%) box, numbers separated by spaces or commas (T244).
    percentiles: String,
    method: WeightMethod,
    /// The weight columns in the order they were ticked (indexes into the sheet's columns).
    weights: Vec<usize>,
    /// The group columns in the order they were ticked (indexes into the sheet's columns, T839).
    groups: Vec<usize>,
}

/// Origin's Interpolation of Quantiles, in its order (T839).
const RULES: [QuantileMethod; 6] = [
    QuantileMethod::Averaging,
    QuantileMethod::NearestNeighbor,
    QuantileMethod::Empirical,
    QuantileMethod::WeightedRight,
    QuantileMethod::WeightedLeft,
    QuantileMethod::Tukey,
];

/// The Interpolation of Quantiles combo box, the same for both statistics.
fn rule_box(ui: &mut egui::Ui, id: &'static str, rule: &mut QuantileMethod) {
    ui.horizontal(|ui| {
        ui.label("Interpolation of quantiles");
        egui::ComboBox::from_id_salt(id).selected_text(rule.name()).width(300.0).show_ui(ui, |ui| {
            for m in RULES {
                ui.selectable_value(rule, m, m.name());
            }
        });
    });
}

fn quantity_boxes(ui: &mut egui::Ui, set: &mut StatQuantities, quantities: &[StatQuantity]) {
    for &q in quantities {
        let mut on = set.contains(q);
        if ui.checkbox(&mut on, q.label()).changed() {
            set.set(q, on);
        }
    }
}

/// The quantities after the first ones, as Origin's Moments and Quantiles branches list them.
const MOMENTS: [StatQuantity; 14] = [
    StatQuantity::Variance,
    StatQuantity::Skewness,
    StatQuantity::Kurtosis,
    StatQuantity::UncorrectedSs,
    StatQuantity::CorrectedSs,
    StatQuantity::Cv,
    StatQuantity::MeanAbsDev,
    StatQuantity::SdTimes2,
    StatQuantity::SdTimes3,
    StatQuantity::GeometricMean,
    StatQuantity::GeometricSd,
    StatQuantity::Mode,
    StatQuantity::HarmonicMean,
    StatQuantity::SumWeights,
];
const QUANTILES: [StatQuantity; 6] = [
    StatQuantity::Iqr,
    StatQuantity::Range,
    StatQuantity::IndexMin,
    StatQuantity::IndexMax,
    StatQuantity::MedianAbsDev,
    StatQuantity::RobustCv,
];

impl DescriptiveState {
    /// The chosen options, or what is wrong with them. The input columns are no weights.
    pub fn spec(&self, sheet: &[(ColumnId, String)], inputs: &[ColumnId]) -> Result<StatisticsSpec, String> {
        let mut spec = self.spec.clone();
        spec.percentiles = parse_percentiles(&self.percentiles)?;
        let columns: Vec<ColumnId> =
            self.weights.iter().filter_map(|&i| sheet.get(i)).map(|c| c.0).filter(|id| !inputs.contains(id)).collect();
        spec.groups =
            self.groups.iter().filter_map(|&i| sheet.get(i)).map(|c| c.0).filter(|id| !inputs.contains(id)).collect();
        spec.weights = match self.method {
            WeightMethod::None => StatWeights::None,
            WeightMethod::Statistical => StatWeights::Statistical,
            _ if columns.is_empty() => return Err("choose the weighting range".to_string()),
            WeightMethod::Direct => StatWeights::Direct(columns),
            WeightMethod::Instrumental => StatWeights::Instrumental(columns),
        };
        Ok(spec)
    }

    pub fn ui(&mut self, ui: &mut egui::Ui, sheet: &[(ColumnId, String)], inputs: &[ColumnId]) {
        let short = |name: &str| name.split("  ").next().unwrap_or("").to_string();
        // Input Data: the columns as separate data sets, or all of them as one (T839).
        self.groups.retain(|&i| sheet.get(i).is_some_and(|c| !inputs.contains(&c.0)));
        let d = &mut self.spec;
        ui.label("Input Data");
        ui.horizontal(|ui| {
            ui.label("Input data");
            let text = if d.combined { "Combined as Single Dataset" } else { "Independent Columns" };
            egui::ComboBox::from_id_salt("stats_input_data").selected_text(text).width(260.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut d.combined, false, "Independent Columns");
                ui.selectable_value(&mut d.combined, true, "Combined as Single Dataset");
            });
        });
        ui.horizontal(|ui| {
            ui.label("Group");
            let chosen: Vec<String> = self.groups.iter().map(|&i| short(&sheet[i].1)).collect();
            let text = if chosen.is_empty() { "(no group)".to_string() } else { chosen.join(", ") };
            // Stays open, so that several columns can be ticked.
            egui::ComboBox::from_id_salt("stats_groups")
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                .selected_text(text)
                .width(220.0)
                .show_ui(ui, |ui| {
                    for (j, (id, name)) in sheet.iter().enumerate().filter(|(_, c)| !inputs.contains(&c.0)) {
                        let mut on = self.groups.contains(&j);
                        if ui.checkbox(&mut on, name).changed() {
                            self.groups.retain(|&k| sheet[k].0 != *id);
                            if on {
                                self.groups.push(j);
                            }
                        }
                    }
                });
        });
        ui.label("Moments");
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut d.n, "N");
            ui.checkbox(&mut d.missing, "Missing");
            ui.checkbox(&mut d.mean, "Mean");
            ui.checkbox(&mut d.sd, "SD");
            ui.checkbox(&mut d.sem, "SEM");
            ui.checkbox(&mut d.sum, "Sum");
            quantity_boxes(ui, &mut d.more, &MOMENTS);
        });
        ui.horizontal(|ui| {
            ui.checkbox(&mut d.confidence_limits, "Confidence limits of the mean, level");
            ui.add_enabled(d.confidence_limits, DragValue::new(&mut d.level).speed(0.001).range(0.5..=0.9999));
        });
        ui.label("Quantiles");
        ui.horizontal_wrapped(|ui| {
            ui.checkbox(&mut d.min, "Minimum");
            ui.checkbox(&mut d.q1, "Q1");
            ui.checkbox(&mut d.median, "Median");
            ui.checkbox(&mut d.q3, "Q3");
            ui.checkbox(&mut d.max, "Maximum");
            quantity_boxes(ui, &mut d.more, &QUANTILES);
            ui.checkbox(&mut d.extremes, "Extreme values");
        });
        rule_box(ui, "stats_quantile", &mut d.quantile);
        // T244: any percentiles, one result column each.
        ui.horizontal(|ui| {
            let name = ui.label("Percentiles (%)");
            ui.add(egui::TextEdit::singleline(&mut self.percentiles).desired_width(160.0))
                .labelled_by(name.id)
                .on_hover_text("For example 5 95 or 2.5, 97.5; empty for none");
        });
        ui.label("Computation Control");
        ui.horizontal(|ui| {
            ui.label("Weight Method");
            egui::ComboBox::from_id_salt("stats_weight_method")
                .selected_text(self.method.label())
                .width(300.0)
                .show_ui(ui, |ui| {
                    for m in WeightMethod::ALL {
                        ui.selectable_value(&mut self.method, m, m.label());
                    }
                });
        });
        if matches!(self.method, WeightMethod::Direct | WeightMethod::Instrumental) {
            self.weights.retain(|&i| sheet.get(i).is_some_and(|c| !inputs.contains(&c.0)));
            ui.horizontal(|ui| {
                ui.label("Weighting Range");
                let chosen: Vec<String> = self.weights.iter().map(|&i| short(&sheet[i].1)).collect();
                let text = if chosen.is_empty() { "(none)".to_string() } else { chosen.join(", ") };
                // Stays open, so that several columns can be ticked.
                let list = egui::ComboBox::from_id_salt("stats_weights")
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
                list.selected_text(text).width(220.0).show_ui(ui, |ui| {
                    for (j, (id, name)) in sheet.iter().enumerate().filter(|(_, c)| !inputs.contains(&c.0)) {
                        let mut on = self.weights.contains(&j);
                        if ui.checkbox(&mut on, name).changed() {
                            self.weights.retain(|&k| sheet[k].0 != *id);
                            if on {
                                self.weights.push(j);
                            }
                        }
                    }
                });
            });
            let of = |id: &ColumnId| sheet.iter().find(|c| c.0 == *id).map_or(String::new(), |c| short(&c.1));
            let pairs = match self.weights.as_slice() {
                [one] => format!("Every input column by {}.", short(&sheet[*one].1)),
                w if !w.is_empty() && w.len() == inputs.len() => {
                    let pairs = inputs.iter().zip(w).map(|(id, &i)| format!("{} by {}", of(id), short(&sheet[i].1)));
                    pairs.collect::<Vec<_>>().join(", ")
                }
                _ => "One column for all inputs, or one for each input in the order they are ticked.".to_string(),
            };
            ui.weak(pairs);
        }
        ui.horizontal(|ui| {
            ui.label("Variance Divisor of Moment");
            let text = |v: VarianceDivisor| format!("{} ({})", v.name(), v.text());
            egui::ComboBox::from_id_salt("stats_divisor").selected_text(text(self.spec.divisor)).width(300.0).show_ui(
                ui,
                |ui| {
                    for v in VarianceDivisor::ALL {
                        ui.selectable_value(&mut self.spec.divisor, v, text(v));
                    }
                },
            );
        });
    }
}

/// The boxes of Statistics on Rows. `percentiles` is the Percentiles (%) box, as on the columns page (T839).
pub(super) fn row_quantities(ui: &mut egui::Ui, r: &mut RowStatsSpec, percentiles: &mut String) {
    ui.label("Statistics of each row across the chosen columns, added as new columns.");
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut r.mean, "Mean");
        ui.checkbox(&mut r.sd, "Standard deviation");
        ui.checkbox(&mut r.sem, "SE of mean");
        ui.checkbox(&mut r.min, "Minimum");
        ui.checkbox(&mut r.q1, "Q1");
        ui.checkbox(&mut r.median, "Median");
        ui.checkbox(&mut r.q3, "Q3");
        ui.checkbox(&mut r.max, "Maximum");
        ui.checkbox(&mut r.n, "Number of points");
        ui.checkbox(&mut r.sum, "Sum");
        ui.checkbox(&mut r.missing, "Number of missing values");
        // Without weights there is no sum of weights.
        quantity_boxes(ui, &mut r.more, &MOMENTS[..MOMENTS.len() - 1]);
        quantity_boxes(ui, &mut r.more, &QUANTILES);
    });
    ui.horizontal(|ui| {
        ui.checkbox(&mut r.confidence_limits, "Confidence limits of the mean, level");
        ui.add_enabled(r.confidence_limits, DragValue::new(&mut r.level).speed(0.001).range(0.5..=0.9999));
    });
    ui.horizontal(|ui| {
        let name = ui.label("Percentiles (%)");
        ui.add(egui::TextEdit::singleline(percentiles).desired_width(160.0))
            .labelled_by(name.id)
            .on_hover_text("For example 10 90 or 2.5, 97.5; empty for none");
    });
    rule_box(ui, "stats_row_quantile", &mut r.quantile);
}

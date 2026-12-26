//! The options of the two t-tests on rows (T790): the two data ranges, the test and the outputs. The layout
//! follows OriginLab's published dialog pages; the words are ours.

use argos_core::analysis::{RowTTestOutputs, RowTTestSpec, Tail};
use argos_core::ids::ColumnId;
use eframe::egui::{self, DragValue, Ui};

/// The state of the window of either test on rows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RowTTestState {
    /// Indexes into the sheet's columns: the 1st and the 2nd data range.
    pub first: Vec<usize>,
    pub second: Vec<usize>,
    pub difference: f64,
    pub tail: Option<Tail>,
    pub pooled: RowTTestOutputs,
    pub welch: RowTTestOutputs,
}

impl RowTTestState {
    /// Starts with the chosen columns split in two: the first half (the larger one of an odd number) is the
    /// first range.
    pub fn new(chosen: &[usize]) -> Self {
        let mut state = RowTTestState::default();
        state.choose(chosen);
        state
    }

    /// Puts the columns of the input picker into the two ranges.
    pub fn choose(&mut self, chosen: &[usize]) {
        let half = chosen.len().div_ceil(2);
        self.first = chosen[..half].to_vec();
        self.second = chosen[half..].to_vec();
    }

    /// The columns of the run, first range then second, with its settings.
    pub fn spec(&self, paired: bool) -> RowTTestSpec {
        RowTTestSpec {
            first: self.first.len(),
            paired,
            difference: self.difference,
            tail: self.tail.unwrap_or(Tail::Two),
            pooled: self.pooled,
            welch: self.welch,
        }
    }

    pub fn picked(&self, sheet_columns: &[(ColumnId, String)]) -> Result<Vec<ColumnId>, String> {
        if self.first.is_empty() || self.second.is_empty() {
            return Err("choose the columns of both data ranges".to_string());
        }
        let ids: Vec<ColumnId> =
            self.first.iter().chain(&self.second).filter_map(|&i| sheet_columns.get(i)).map(|c| c.0).collect();
        Ok(ids)
    }

    pub fn ui(&mut self, ui: &mut Ui, sheet_columns: &[(ColumnId, String)], paired: bool) {
        range_row(ui, "1st Data Range", "row_ttest_first", &mut self.first, sheet_columns);
        range_row(ui, "2nd Data Range", "row_ttest_second", &mut self.second, sheet_columns);
        ui.weak(if paired {
            "Each row is one test; the k-th column of one range is paired with the k-th column of the other."
        } else {
            "Each row is one test of its numbers in the first range against those in the second."
        });
        ui.horizontal(|ui| {
            ui.label("Test Mean");
            ui.add(DragValue::new(&mut self.difference).speed(0.01));
        });
        let tail = self.tail.get_or_insert(Tail::Two);
        ui.horizontal(|ui| {
            ui.label("Alternate Hypothesis");
            ui.radio_value(tail, Tail::Two, "Mean1 - Mean2 <> Test Mean");
        });
        ui.horizontal(|ui| {
            ui.radio_value(tail, Tail::Upper, "Mean1 - Mean2 > Test Mean");
            ui.radio_value(tail, Tail::Lower, "Mean1 - Mean2 < Test Mean");
        });
        if paired {
            ui.label("Outputs");
            output_boxes(ui, "", &mut self.pooled);
        } else {
            ui.label("Equal Variance Assumed");
            output_boxes(ui, "", &mut self.pooled);
            ui.label("Welch (Equal Variance not Assumed)");
            output_boxes(ui, "Welch ", &mut self.welch);
        }
        ui.weak("Significant is 1 where the p-value is below 0.05 and 0 elsewhere.");
    }
}

fn output_boxes(ui: &mut Ui, prefix: &str, o: &mut RowTTestOutputs) {
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut o.t, format!("{prefix}t-statistic"));
        ui.checkbox(&mut o.df, format!("{prefix}Degrees of Freedom"));
        ui.checkbox(&mut o.p, format!("{prefix}P-value"));
        ui.checkbox(&mut o.significant, format!("{prefix}Significant"));
    });
}

/// A range as a list with one tick per column of the sheet.
fn range_row(ui: &mut Ui, label: &str, salt: &str, chosen: &mut Vec<usize>, sheet_columns: &[(ColumnId, String)]) {
    ui.horizontal(|ui| {
        ui.label(label);
        let names: Vec<&str> = chosen
            .iter()
            .filter_map(|&i| sheet_columns.get(i))
            .map(|(_, n)| n.split("  ").next().unwrap_or(""))
            .collect();
        let text = if names.is_empty() { "(none)".to_string() } else { names.join(", ") };
        egui::ComboBox::from_id_salt(salt)
            .selected_text(text)
            .width(260.0)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show_ui(ui, |ui| {
                for (j, (_, name)) in sheet_columns.iter().enumerate() {
                    let mut on = chosen.contains(&j);
                    if ui.checkbox(&mut on, name).changed() {
                        if on {
                            chosen.push(j);
                            // The pairs follow the order of the sheet.
                            chosen.sort_unstable();
                        } else {
                            chosen.retain(|k| *k != j);
                        }
                    }
                }
            });
    });
}

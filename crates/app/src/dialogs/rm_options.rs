//! The options of Statistics > ANOVA > One-Way Repeated Measures ANOVA and Two-Way Repeated Measures ANOVA (T81),
//! laid out as Origin's dialogs (`docs/spec/statistics.md` 26): Input, [Descriptive Statistics (two-way)] and Means
//! Comparison tabs. The Raw data layout, the Plots and Output tabs are not built (the results go to a new sheet),
//! and the means comparisons of the two-way design are not built, so that tab only says so.

use argos_core::ColumnId;
use argos_core::analysis::{MeansComparison, RmAnovaSpec, RmTerm};
use eframe::egui::{self, DragValue, Ui};

/// The eight means comparison methods of the one-way dialog, in Origin's order, with its labels.
const METHODS: [(MeansComparison, &str); 8] = [
    (MeansComparison::Tukey, "Tukey"),
    (MeansComparison::Bonferroni, "Bonferroni"),
    (MeansComparison::Sidak, "Dunn-Sidak"),
    (MeansComparison::FisherLsd, "Fisher LSD"),
    (MeansComparison::Scheffe, "Scheffe'"),
    (MeansComparison::Dunnett, "Dunnett"),
    (MeansComparison::HolmBonferroni, "Holm-Bonferroni"),
    (MeansComparison::HolmSidak, "Holm-Sidak"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Input,
    Descriptive,
    Means,
}

/// The state of a repeated measures window.
#[derive(Debug, Clone, PartialEq)]
pub struct RmState {
    tab: Tab,
    pub two_way: bool,
    /// Indexes into the sheet's columns: factor (A), factor B (two-way only), data, subject.
    pub columns: [usize; 4],
    pub alpha: f64,
    /// The interaction of the two-way design (Origin's "Interactions" box, off by default).
    pub interaction: bool,
    /// Descriptive statistics of the levels of A, of B and of the A*B cells.
    pub descriptive: [bool; 3],
    pub methods: [bool; 8],
    pub comparison_alpha: f64,
    /// Dunnett's control level, counted from 0 in the order of `levels`.
    pub control: usize,
    /// The factor's levels in the order of the data, for the "Control Level" list (the window keeps them current).
    pub levels: Vec<String>,
    /// The name of the level picked in that list; until then the control is the first level.
    chosen: Option<String>,
}

impl RmState {
    /// Starts with the chosen columns in the order of the dialog (factor(s), data, subject).
    pub fn new(two_way: bool, chosen: &[usize], total: usize) -> Self {
        let need = if two_way { 4 } else { 3 };
        let last = total.saturating_sub(1);
        let mut columns = [0, 1.min(last), 2.min(last), 3.min(last)];
        if chosen.len() >= need {
            columns[..need].copy_from_slice(&chosen[..need]);
        }
        RmState {
            tab: Tab::Input,
            two_way,
            columns,
            alpha: 0.05,
            interaction: false,
            descriptive: [true, two_way, false],
            methods: [true, false, false, false, false, false, false, false],
            comparison_alpha: 0.05,
            control: 0,
            levels: Vec::new(),
            chosen: None,
        }
    }

    fn factors(&self) -> usize {
        if self.two_way { 2 } else { 1 }
    }

    /// Takes the factor's levels as the chosen columns and rows give them now. The control stays the level of the
    /// same name, wherever it is in the new list, and is the first level when that name is gone.
    pub fn set_levels(&mut self, levels: Vec<String>) {
        if levels == self.levels {
            return;
        }
        self.control = self.chosen.as_ref().and_then(|c| levels.iter().position(|l| l == c)).unwrap_or(0);
        self.levels = levels;
    }

    pub fn spec(&self) -> Result<RmAnovaSpec, String> {
        let mut spec = RmAnovaSpec::new(self.two_way);
        spec.interaction = self.two_way && self.interaction;
        spec.descriptive = [RmTerm::A, RmTerm::B, RmTerm::Ab]
            .into_iter()
            .zip(self.descriptive)
            .filter(|(t, on)| *on && (self.two_way || *t == RmTerm::A) && (*t != RmTerm::Ab || spec.interaction))
            .map(|(t, _)| t)
            .collect();
        spec.comparisons = if self.two_way {
            Vec::new()
        } else {
            METHODS.into_iter().zip(self.methods).filter_map(|((m, _), on)| on.then_some(m)).collect()
        };
        spec.comparison_alpha = self.comparison_alpha;
        spec.control = self.control.min(self.levels.len().saturating_sub(1));
        spec.alpha = self.alpha;
        Ok(spec)
    }

    /// The chosen columns: the factor(s), the data and the subject.
    pub fn picked(&self, sheet_columns: &[(ColumnId, String)]) -> Result<Vec<ColumnId>, String> {
        let need = self.factors() + 2;
        let ids: Vec<ColumnId> =
            self.columns[..need].iter().filter_map(|&i| sheet_columns.get(i)).map(|(id, _)| *id).collect();
        if ids.len() != need {
            return Err(format!("the sheet needs {need} columns for this ANOVA"));
        }
        for (i, a) in ids.iter().enumerate() {
            if ids[..i].contains(a) {
                return Err("choose different columns for the factors, the data and the subject".to_string());
            }
        }
        Ok(ids)
    }

    pub fn ui(&mut self, ui: &mut Ui, sheet_columns: &[(ColumnId, String)]) {
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, Tab::Input, "Input");
            if self.two_way {
                ui.selectable_value(&mut self.tab, Tab::Descriptive, "Descriptive Statistics");
            }
            ui.selectable_value(&mut self.tab, Tab::Means, "Means Comparison");
        });
        ui.separator();
        match self.tab {
            Tab::Input => {
                ui.label("Indexed data: one row of the sheet is one observation of one subject.");
                let labels: &[&str] = if self.two_way {
                    &["Factor A", "Factor B", "Data", "Subject"]
                } else {
                    &["Factor", "Data", "Subject"]
                };
                for (i, label) in labels.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(*label);
                        let current = sheet_columns.get(self.columns[i]).map_or("", |c| c.1.as_str());
                        egui::ComboBox::from_id_salt(("rm_column", i)).selected_text(current).width(220.0).show_ui(
                            ui,
                            |ui| {
                                for (j, (_, text)) in sheet_columns.iter().enumerate() {
                                    ui.selectable_value(&mut self.columns[i], j, text);
                                }
                            },
                        );
                    });
                }
                ui.weak(
                    "The factor and subject columns may hold text or numbers. Every subject needs one number in \
                     every cell. The Raw data layout of Origin is not built.",
                );
                if self.two_way {
                    ui.checkbox(&mut self.interaction, "Interactions");
                } else {
                    ui.checkbox(&mut self.descriptive[0], "Descriptive Statistics");
                }
                ui.horizontal(|ui| {
                    ui.label("Significance level");
                    ui.add(DragValue::new(&mut self.alpha).speed(0.001).range(0.0001..=0.5));
                });
            }
            Tab::Descriptive => {
                ui.checkbox(&mut self.descriptive[0], "FactorA");
                ui.checkbox(&mut self.descriptive[1], "FactorB");
                ui.add_enabled(self.interaction, egui::Checkbox::new(&mut self.descriptive[2], "Interaction"));
                if !self.interaction {
                    ui.weak("The interaction cells are listed when Interactions is ticked on the Input tab.");
                }
            }
            Tab::Means => {
                if self.two_way {
                    ui.weak(
                        "Origin's two-way dialog has means comparisons; they \
                         are not built.",
                    );
                } else {
                    ui.horizontal(|ui| {
                        ui.label("Significance level");
                        ui.add(DragValue::new(&mut self.comparison_alpha).speed(0.001).range(0.0001..=0.5));
                    });
                    for (on, (m, label)) in self.methods.iter_mut().zip(METHODS) {
                        ui.checkbox(on, label);
                        if m == MeansComparison::Dunnett && *on {
                            ui.indent("rm_dunnett", |ui| {
                                ui.horizontal(|ui| {
                                    ui.label("Control Level");
                                    self.control = self.control.min(self.levels.len().saturating_sub(1));
                                    egui::ComboBox::from_id_salt("rm_control")
                                        .selected_text(self.levels.get(self.control).map_or("", String::as_str))
                                        .show_ui(ui, |ui| {
                                            for (i, name) in self.levels.iter().enumerate() {
                                                if ui.selectable_value(&mut self.control, i, name).clicked() {
                                                    self.chosen = Some(name.clone());
                                                }
                                            }
                                        });
                                });
                            });
                        }
                    }
                    ui.weak("Pairs of the level means with the error mean square of the table.");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn columns(n: usize) -> Vec<(ColumnId, String)> {
        let mut p = argos_core::Project::new();
        let book = p.add_workbook("t");
        (0..n)
            .map(|i| {
                let id = p
                    .add_column(book, 0, argos_core::Designation::Y, argos_core::ColumnData::numeric(vec![1.0]))
                    .unwrap();
                (id, format!("C{i}"))
            })
            .collect()
    }

    #[test]
    fn the_windows_build_the_spec_from_their_tabs() {
        let cols = columns(4);
        let one = RmState::new(false, &[], 4);
        let spec = one.spec().unwrap();
        assert!(!spec.two_way && !spec.interaction);
        assert_eq!(spec.comparisons, vec![MeansComparison::Tukey]);
        assert_eq!(spec.descriptive, vec![RmTerm::A]);
        assert_eq!(one.picked(&cols).unwrap().len(), 3);
        // Dunnett with its control level, in Origin's place between Scheffe and the Holm methods.
        let mut dun = RmState::new(false, &[], 4);
        dun.levels = vec!["a".into(), "b".into(), "c".into()];
        dun.methods = [false; 8];
        dun.methods[5] = true;
        dun.control = 2;
        let spec = dun.spec().unwrap();
        assert_eq!((spec.comparisons, spec.control), (vec![MeansComparison::Dunnett], 2));
        dun.levels.truncate(2);
        assert_eq!(dun.spec().unwrap().control, 1);

        let mut two = RmState::new(true, &[3, 2, 1, 0], 4);
        assert_eq!(two.columns, [3, 2, 1, 0]);
        let spec = two.spec().unwrap();
        assert!(spec.two_way && !spec.interaction && spec.comparisons.is_empty());
        assert_eq!(spec.descriptive, vec![RmTerm::A, RmTerm::B]);
        two.interaction = true;
        two.descriptive[2] = true;
        let spec = two.spec().unwrap();
        assert!(spec.interaction && spec.descriptive.contains(&RmTerm::Ab));
        assert_eq!(two.picked(&cols).unwrap().len(), 4);
        two.columns = [0, 0, 1, 2];
        assert!(two.picked(&cols).is_err());
        assert!(RmState::new(true, &[], 2).picked(&columns(2)).is_err());
    }
}

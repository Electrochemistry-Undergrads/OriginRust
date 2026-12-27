//! The options of Statistics > ANOVA > One-Way Repeated Measures ANOVA and Two-Way Repeated Measures ANOVA (T81),
//! laid out as Origin's dialogs (`docs/spec/statistics.md` 26): Input, [Descriptive Statistics (two-way)] and Means
//! Comparison tabs, and (one-way only, T840) a Plots tab with the "Means Plot (SE as Error)" box; the Means
//! Comparison tabs have the Grouping Letters Table. The two-way window has a "Repeat" box per factor (one unticked gives
//! the mixed design). The Raw data layout and the Output tab are not built (the results go to a new sheet).

use argos_core::ColumnId;
use argos_core::analysis::{MeansComparison, MeansError, RmAnovaSpec, RmCellComparison, RmTerm};
use eframe::egui::{self, DragValue, Ui};

/// The eight means comparison methods of the dialogs (the two-way one leaves Dunnett out), in Origin's order, with its labels.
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

/// The choices of "Interaction Comparison Type", with Origin's wording.
const CELLS: [(RmCellComparison, &str); 3] = [
    (RmCellComparison::BWithinA, "Compare Factor B within Each Factor A"),
    (RmCellComparison::AWithinB, "Compare Factor A within Each Factor B"),
    (RmCellComparison::Both, "Compare Each Factor within the Other Factor"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Input,
    Descriptive,
    Means,
    Plots,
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
    /// The "Repeat" boxes of factor A and factor B; at least one is ticked.
    pub repeat: [bool; 2],
    pub cell_comparison: RmCellComparison,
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
    /// The grouping letters tables of the means comparisons (T840).
    pub letters: bool,
    /// The one-way window's "Means Plot (SE as Error)" box (T840); the SD is not offered for repeated measures.
    pub means_se: bool,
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
            repeat: [true, true],
            cell_comparison: RmCellComparison::Both,
            descriptive: [true, two_way, false],
            // The two-way window starts without comparisons, as before they were offered.
            methods: [!two_way, false, false, false, false, false, false, false],
            comparison_alpha: 0.05,
            control: 0,
            levels: Vec::new(),
            chosen: None,
            letters: false,
            means_se: false,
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
        spec.comparisons = METHODS
            .into_iter()
            .zip(self.methods)
            .filter(|((m, _), on)| *on && !(self.two_way && *m == MeansComparison::Dunnett))
            .map(|((m, _), _)| m)
            .collect();
        if self.two_way {
            spec.between = match self.repeat {
                [true, true] => None,
                [false, true] => Some(RmTerm::A),
                [true, false] => Some(RmTerm::B),
                [false, false] => return Err("tick Repeat for at least one factor".to_string()),
            };
            spec.cell_comparison = self.cell_comparison;
        }
        spec.comparison_alpha = self.comparison_alpha;
        spec.control = self.control.min(self.levels.len().saturating_sub(1));
        spec.alpha = self.alpha;
        spec.letters = self.letters && self.letters_possible();
        spec.means_plots = if !self.two_way && self.means_se { vec![MeansError::Se] } else { Vec::new() };
        Ok(spec)
    }

    /// The letters need a method of all pairs: a method other than Dunnett's is ticked (T840).
    fn letters_possible(&self) -> bool {
        METHODS.iter().zip(self.methods).any(|((m, _), on)| on && *m != MeansComparison::Dunnett)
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
            if !self.two_way {
                ui.selectable_value(&mut self.tab, Tab::Plots, "Plots");
            }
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
                     every cell of the repeated factors. The Raw data layout of Origin is not built.",
                );
                if self.two_way {
                    // The last ticked box stays ticked: a design needs a repeated factor.
                    for (i, label) in ["Factor A: Repeat", "Factor B: Repeat"].into_iter().enumerate() {
                        let other = self.repeat[1 - i];
                        ui.add_enabled(other, egui::Checkbox::new(&mut self.repeat[i], label));
                    }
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
                ui.horizontal(|ui| {
                    ui.label("Significance level");
                    ui.add(DragValue::new(&mut self.comparison_alpha).speed(0.001).range(0.0001..=0.5));
                });
                if self.two_way {
                    let shown = CELLS.iter().find(|c| c.0 == self.cell_comparison).map_or("", |c| c.1);
                    ui.horizontal(|ui| {
                        ui.label("Interaction Comparison Type");
                        ui.add_enabled_ui(self.interaction, |ui| {
                            egui::ComboBox::from_id_salt("rm_cells").selected_text(shown).width(300.0).show_ui(
                                ui,
                                |ui| {
                                    for (value, label) in CELLS {
                                        ui.selectable_value(&mut self.cell_comparison, value, label);
                                    }
                                },
                            );
                        });
                    });
                    if !self.interaction {
                        ui.weak("The cells are compared when Interactions is ticked on the Input tab.");
                    }
                }
                for (on, (m, label)) in self.methods.iter_mut().zip(METHODS) {
                    if self.two_way && m == MeansComparison::Dunnett {
                        continue;
                    }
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
                ui.weak(if self.two_way {
                    "Pairs of the level means of each factor and, with the interaction, of the cells."
                } else {
                    "Pairs of the level means with the error mean square of the table."
                });
                // Grey with no method, or with Dunnett's alone: the letters need all pairs (T840).
                let possible = self.letters_possible();
                ui.add_enabled(possible, egui::Checkbox::new(&mut self.letters, "Grouping Letters Table")).on_hover_text(
                    "The groups sorted by mean, each with letters: groups that share a letter do not differ significantly. Not with Dunnett alone.",
                );
            }
            Tab::Plots => {
                ui.checkbox(&mut self.means_se, "Means Plot (SE as Error)").on_hover_text(
                    "The graph of the level means with their standard errors. Its data go to the end of the report sheet.",
                );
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
        // Dunnett is not offered in two ways; the Repeat boxes pick the between-subjects factor.
        two.methods = [true; 8];
        assert_eq!(two.spec().unwrap().comparisons.len(), 7);
        two.repeat = [false, true];
        assert_eq!(two.spec().unwrap().between, Some(RmTerm::A));
        two.repeat = [true, false];
        assert_eq!(two.spec().unwrap().between, Some(RmTerm::B));
        two.repeat = [false, false];
        assert!(two.spec().is_err());
        two.repeat = [true, true];
        two.interaction = true;
        two.descriptive[2] = true;
        let spec = two.spec().unwrap();
        assert!(spec.interaction && spec.descriptive.contains(&RmTerm::Ab));
        assert_eq!(two.picked(&cols).unwrap().len(), 4);
        two.columns = [0, 0, 1, 2];
        assert!(two.picked(&cols).is_err());
        assert!(RmState::new(true, &[], 2).picked(&columns(2)).is_err());
    }

    #[test]
    fn the_letters_and_the_one_way_means_plot_reach_the_spec() {
        let mut one = RmState::new(false, &[], 3);
        one.letters = true;
        one.means_se = true;
        let spec = one.spec().unwrap();
        assert!(spec.letters && spec.means_plots == [MeansError::Se], "Tukey is the start method");
        // Dunnett alone gives no letters: they need all pairs.
        one.methods = [false, false, false, false, false, true, false, false];
        assert!(!one.spec().unwrap().letters);
        // The two-way design has no means plot.
        let mut two = RmState::new(true, &[], 4);
        two.means_se = true;
        assert!(two.spec().unwrap().means_plots.is_empty());
    }
}

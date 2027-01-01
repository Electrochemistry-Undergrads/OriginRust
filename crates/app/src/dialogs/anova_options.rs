//! What the windows Statistics > ANOVA > One-Way ANOVA and Two-Way ANOVA offer beside the table and the means comparison
//! (T773): Origin's tabs Tests for Equal Variance and Power Analysis, the Effect Size box, and of the one-way window the
//! Indexed input and "Equal Variance Assumed". See `docs/spec/statistics.md`, sections 2.1 to 2.4.

use super::stats3_options::parse_sizes;
use argos_core::analysis::{AnovaExtras, EqualVarianceTest, MeansComparison, MeansError, RowRange};
use argos_core::{ColumnId, Project, Worksheet};
use eframe::egui::{self, DragValue, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Input,
    Variance,
    Power,
    Plots,
}

/// What a list of levels was read for: the factor and data columns, the rows and the state of the document.
type LevelsKey = (ColumnId, ColumnId, RowRange, u64);

#[derive(Debug, Clone, PartialEq)]
pub struct AnovaState {
    tab: Tab,
    /// One-way: a factor and a data column instead of a column per group.
    pub indexed: bool,
    /// One-way, indexed: the factor and the data, as indexes into the sheet's columns.
    pub columns: [usize; 2],
    /// One-way; off gives Welch's test and the Games-Howell comparison.
    pub equal_variance: bool,
    effect_size: bool,
    /// In the order of [`EqualVarianceTest::ALL`].
    variance_tests: [bool; 3],
    variance_alpha: f64,
    power_actual: bool,
    power_hypothetical: bool,
    /// The hypothetical sample sizes as typed (Origin's default `50 100 200`).
    power_sizes: String,
    power_alpha: f64,
    /// The grouping letters table of the means comparison (T833).
    letters: bool,
    /// The means comparison plot: the difference of each pair's means with its interval (T840).
    pub comparison_plot: bool,
    /// The one-way window's two boxes "Means Plot (SD as Error)" and "(SE as Error)" (T840).
    means: [bool; 2],
    /// The two-way window's "Mean Plot" box and the error bars it draws, SE at first (T840).
    mean_plot: bool,
    mean_error: MeansError,
    /// The levels of the factor column, for Dunnett's control group.
    levels: Option<(LevelsKey, Vec<String>)>,
}

impl Default for AnovaState {
    fn default() -> Self {
        AnovaState {
            tab: Tab::Input,
            indexed: false,
            columns: [0, 1],
            equal_variance: true,
            effect_size: false,
            variance_tests: [false; 3],
            variance_alpha: 0.05,
            power_actual: false,
            power_hypothetical: false,
            power_sizes: "50 100 200".to_string(),
            power_alpha: 0.05,
            letters: false,
            comparison_plot: false,
            means: [false; 2],
            mean_plot: false,
            mean_error: MeansError::Se,
            levels: None,
        }
    }
}

/// Whether the grouping letters table can be made: it needs a means comparison of all pairs, so not Dunnett's (one
/// control group) and not none. Welch's test has the Games-Howell comparison, which has all pairs.
pub fn letters_possible(equal_variance: bool, comparison: Option<MeansComparison>) -> bool {
    comparison.is_some() && (!equal_variance || comparison != Some(MeansComparison::Dunnett))
}

/// Whether the means comparison plot can be made: it needs a means comparison with intervals, so not Holm's (which gives
/// none). Welch's test has the Games-Howell comparison, which has intervals, whatever the method chosen.
pub fn means_comparison_plot_possible(equal_variance: bool, comparison: Option<MeansComparison>) -> bool {
    comparison.is_some() && (!equal_variance || !comparison.is_some_and(MeansComparison::is_holm))
}

/// The factor and data column the one-way window starts with when its chosen columns can only be indexed data: a text
/// column and one of numbers, in either order, or a single column of numbers next to a text column of the sheet.
pub fn indexed_start(sheet: &Worksheet, chosen: &[ColumnId]) -> Option<[usize; 2]> {
    let text = |i: &usize| sheet.columns[*i].text().is_some_and(|t| t.iter().any(|s| !s.trim().is_empty()));
    let number = |i: &usize| sheet.columns[*i].data.is_numeric();
    let at: Vec<usize> = chosen.iter().filter_map(|id| sheet.column_index(*id)).collect();
    match at[..] {
        [factor, data] if text(&factor) && number(&data) => Some([factor, data]),
        [data, factor] if text(&factor) && number(&data) => Some([factor, data]),
        [data] if number(&data) => Some([(0..sheet.columns.len()).find(text)?, data]),
        _ => None,
    }
}

impl AnovaState {
    /// The state of a window that opens on the columns `chosen`.
    pub fn new(sheet: &Worksheet, chosen: &[ColumnId]) -> Self {
        let start = indexed_start(sheet, chosen);
        let first = |i: usize| chosen.get(i).and_then(|id| sheet.column_index(*id));
        let columns = start.unwrap_or_else(|| match (first(0), first(1)) {
            (Some(a), Some(b)) => [a, b],
            (Some(a), None) if a > 0 => [0, a],
            _ => [0, 1.min(sheet.columns.len().saturating_sub(1))],
        });
        AnovaState { indexed: start.is_some(), columns, ..Default::default() }
    }

    /// The two columns picked for the Input row. The picker lists them in the order of the sheet, so a text column is the
    /// factor wherever it stands; of two other columns the first one is.
    pub fn pick(&mut self, sheet: &Worksheet, chosen: &[ColumnId]) {
        if let ([a, b, ..], true) = (chosen, self.indexed) {
            let in_order = || Some([sheet.column_index(*a)?, sheet.column_index(*b)?]);
            self.columns = indexed_start(sheet, chosen).or_else(in_order).unwrap_or(self.columns);
        }
    }

    /// The added blocks. Welch's ANOVA has no power, so its boxes are left out there; the letters only when the
    /// comparison is one of all pairs. `two_way` picks the means plot the window offers.
    pub fn extras(
        &self,
        welch: bool,
        comparison: Option<MeansComparison>,
        two_way: bool,
    ) -> Result<AnovaExtras, String> {
        let hypothetical = self.power_hypothetical && !welch;
        let power_sizes = if hypothetical { parse_sizes(&self.power_sizes)? } else { Vec::new() };
        if hypothetical && power_sizes.is_empty() {
            return Err("give at least one hypothetical sample size, or switch the hypothetical power off".to_string());
        }
        Ok(AnovaExtras {
            variance_tests: EqualVarianceTest::ALL
                .into_iter()
                .zip(self.variance_tests)
                .filter_map(|(t, on)| on.then_some(t))
                .collect(),
            variance_alpha: self.variance_alpha,
            effect_size: self.effect_size,
            power_actual: self.power_actual && !welch,
            power_sizes,
            power_alpha: self.power_alpha,
            letters: self.letters && letters_possible(!welch, comparison),
            means_plots: self.means_plots(two_way),
            means_comparison_plot: self.comparison_plot && means_comparison_plot_possible(!welch, comparison),
        })
    }

    /// The means plots the boxes ask for: the one-way window's SD and SE, or the two-way window's one error kind.
    pub fn means_plots(&self, two_way: bool) -> Vec<MeansError> {
        if two_way {
            if self.mean_plot { vec![self.mean_error] } else { Vec::new() }
        } else {
            [(self.means[0], MeansError::Sd), (self.means[1], MeansError::Se)]
                .into_iter()
                .filter_map(|(on, e)| on.then_some(e))
                .collect()
        }
    }

    /// The factor and data column of the indexed one-way ANOVA.
    pub fn picked(&self, sheet_columns: &[(ColumnId, String)]) -> Result<Vec<ColumnId>, String> {
        let [factor, data] = self.columns.map(|i| sheet_columns.get(i).map(|(id, _)| *id));
        match (factor, data) {
            (Some(a), Some(b)) if a != b => Ok(vec![a, b]),
            (Some(_), Some(_)) => Err("choose two different columns for the factor and the data".to_string()),
            _ => Err("the sheet needs two columns: the factor and the data".to_string()),
        }
    }

    /// Reads the levels of the factor again when the columns, the rows or the document changed.
    pub fn load_levels(&mut self, project: &Project, columns: &[(ColumnId, String)], rows: RowRange, revision: u64) {
        let Ok([factor, data]) = self.picked(columns).map(|c| [c[0], c[1]]) else {
            self.levels = None;
            return;
        };
        let key = (factor, data, rows, revision);
        if self.levels.as_ref().is_none_or(|(k, _)| *k != key) {
            self.levels = Some((key, project.one_way_levels(factor, data, rows).unwrap_or_default()));
        }
    }

    pub fn levels(&self) -> &[String] {
        self.levels.as_ref().map_or(&[], |(_, l)| l)
    }

    /// The row of tabs and the tabs other than Input. True when Input is shown, which the caller draws.
    pub fn tabs(&mut self, ui: &mut Ui, two_way: bool, comparison: Option<MeansComparison>) -> bool {
        ui.horizontal(|ui| {
            for (tab, label) in [
                (Tab::Input, "Input"),
                (Tab::Variance, "Tests for Equal Variance"),
                (Tab::Power, "Power Analysis"),
                (Tab::Plots, "Plots"),
            ] {
                ui.selectable_value(&mut self.tab, tab, label);
            }
        });
        ui.separator();
        match self.tab {
            Tab::Input => return true,
            Tab::Variance => {
                level(ui, &mut self.variance_alpha);
                for (on, label) in self.variance_tests.iter_mut().zip(["Levene | |", "Levene ( )^2", "Brown-Forsythe"])
                {
                    ui.checkbox(on, label);
                }
                ui.weak(format!(
                    "Do the {} have the same variance? The ANOVA of the absolute or squared deviations from their \
                     means, or of the absolute deviations from their medians.",
                    if two_way { "cells of the design" } else { "groups" }
                ));
            }
            Tab::Power => {
                let welch = !two_way && !self.equal_variance;
                ui.add_enabled_ui(!welch, |ui| {
                    ui.checkbox(&mut self.power_actual, "Actual Power");
                    ui.checkbox(&mut self.power_hypothetical, "Hypothetical Power");
                    ui.add_enabled_ui(self.power_hypothetical, |ui| {
                        ui.horizontal(|ui| {
                            let label = ui.label("Hypothetical Sample Size(s)");
                            ui.add(egui::TextEdit::singleline(&mut self.power_sizes).desired_width(140.0))
                                .labelled_by(label.id);
                        });
                    });
                    level(ui, &mut self.power_alpha);
                });
                ui.weak(if welch {
                    "The power is that of the F test with equal variances; tick Equal Variance Assumed for it."
                } else {
                    "A sample size is the number of all observations together."
                });
            }
            Tab::Plots => {
                if two_way {
                    ui.checkbox(&mut self.mean_plot, "Mean Plot").on_hover_text(
                        "The means plot for the main effects and the interaction: lines of the group means with error bars.",
                    );
                    ui.add_enabled_ui(self.mean_plot, |ui| {
                        ui.horizontal(|ui| {
                            ui.label("Error bars");
                            let current = if self.mean_error == MeansError::Sd { "SD" } else { "SE" };
                            egui::ComboBox::from_id_salt("anova_mean_error").selected_text(current).show_ui(ui, |ui| {
                                ui.selectable_value(&mut self.mean_error, MeansError::Sd, "SD");
                                ui.selectable_value(&mut self.mean_error, MeansError::Se, "SE");
                            });
                        });
                    });
                } else {
                    ui.checkbox(&mut self.means[0], "Means Plot (SD as Error)");
                    ui.checkbox(&mut self.means[1], "Means Plot (SE as Error)");
                }
                ui.weak("The graph of the group means with error bars. Its data go to the end of the report sheet.");
                // Two-way designs have no Welch test: the comparison is the chosen one.
                let equal = self.equal_variance || two_way;
                ui.add_enabled(
                    means_comparison_plot_possible(equal, comparison),
                    egui::Checkbox::new(&mut self.comparison_plot, "Means Comparison Plot"),
                )
                .on_hover_text(
                    "One point per pair at the difference of its means, with the confidence interval as error bar and a line at zero; the significant pairs in red. Needs a means comparison with intervals, so not Holm's.",
                );
            }
        }
        false
    }

    /// Raw or Indexed, and the two columns of the indexed form.
    pub fn input_form(&mut self, ui: &mut Ui, sheet_columns: &[(ColumnId, String)]) {
        ui.horizontal(|ui| {
            ui.label("Input data");
            ui.radio_value(&mut self.indexed, true, "Indexed");
            ui.radio_value(&mut self.indexed, false, "Raw");
        });
        if !self.indexed {
            ui.label("Every chosen column is a group.");
            return;
        }
        for (i, label) in ["Factor", "Data"].into_iter().enumerate() {
            ui.horizontal(|ui| {
                ui.label(label);
                let current = sheet_columns.get(self.columns[i]).map_or("", |c| c.1.as_str());
                egui::ComboBox::from_id_salt(("anova_column", i)).selected_text(current).width(220.0).show_ui(
                    ui,
                    |ui| {
                        for (j, (_, text)) in sheet_columns.iter().enumerate() {
                            ui.selectable_value(&mut self.columns[i], j, text);
                        }
                    },
                );
            });
        }
        ui.weak("The factor column may hold text or numbers; one row of the sheet is one observation.");
    }

    /// The Grouping Letters Table box, placed after the means comparison (T833). Grey for none and for Dunnett.
    pub fn letters_box(&mut self, ui: &mut Ui, equal_variance: bool, comparison: Option<MeansComparison>) {
        ui.add_enabled(letters_possible(equal_variance, comparison), egui::Checkbox::new(&mut self.letters, "Grouping Letters Table"))
            .on_hover_text("The groups sorted by mean, each with letters: groups that share a letter do not differ significantly. Needs all pairs, so not with Dunnett.");
    }

    pub fn effect_size_box(&mut self, ui: &mut Ui, two_way: bool) {
        ui.checkbox(&mut self.effect_size, "Effect Size").on_hover_text(if two_way {
            "Eta-squared and omega-squared of each term, and their partial forms"
        } else {
            "Eta-squared, Cohen's f and omega-squared"
        });
    }
}

fn level(ui: &mut Ui, alpha: &mut f64) {
    ui.horizontal(|ui| {
        ui.label("Significance level");
        ui.add(DragValue::new(alpha).speed(0.001).range(0.0001..=0.5));
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use argos_core::{ColumnData, Designation};

    #[test]
    fn the_window_starts_on_indexed_data_only_when_nothing_else_fits() {
        let mut p = Project::new();
        let book = p.add_workbook("t");
        let mut add = |data| p.add_column(book, 0, Designation::Y, data).unwrap();
        let level = add(ColumnData::text(vec!["a".into(), "b".into()]));
        let y = add(ColumnData::numeric(vec![1.0, 2.0]));
        let z = add(ColumnData::numeric(vec![3.0, 4.0]));
        let sheet = &p.workbook(book).unwrap().sheets[0];
        let state = |chosen: &[ColumnId]| {
            let s = AnovaState::new(sheet, chosen);
            (s.indexed, s.columns)
        };
        assert_eq!(state(&[level, z]), (true, [0, 2]));
        assert_eq!(state(&[z, level]), (true, [0, 2]), "the data may stand before the factor");
        assert_eq!(state(&[y]), (true, [0, 1]));
        assert_eq!(state(&[y, z]), (false, [1, 2]));
        assert_eq!(state(&[level, y, z]), (false, [0, 1]));
        assert_eq!(state(&[level]), (false, [0, 1]));
        let mut picked = AnovaState::new(sheet, &[y]);
        picked.pick(sheet, &[z, level]);
        assert_eq!(picked.columns, [0, 2]);
        picked.pick(sheet, &[y, z]);
        assert_eq!(picked.columns, [1, 2], "of two columns of numbers the first is the factor");
    }

    #[test]
    fn the_boxes_make_the_blocks_and_welch_has_no_power() {
        let mut s = AnovaState::default();
        assert_eq!(s.extras(false, None, false).unwrap(), AnovaExtras::default());
        s.variance_tests = [true, false, true];
        s.power_actual = true;
        s.power_hypothetical = true;
        let e = s.extras(false, None, false).unwrap();
        assert_eq!(e.variance_tests, [EqualVarianceTest::LeveneAbsolute, EqualVarianceTest::BrownForsythe]);
        assert!(e.power_actual && e.power_sizes == [50.0, 100.0, 200.0]);
        let e = s.extras(true, None, false).unwrap();
        assert!(!e.power_actual && e.power_sizes.is_empty() && e.variance_tests.len() == 2);
        for bad in ["", "50 x", "0"] {
            s.power_sizes = bad.to_string();
            assert!(s.extras(false, None, false).is_err() && s.extras(true, None, false).is_ok(), "{bad}");
        }
    }

    #[test]
    fn the_letters_need_a_comparison_of_all_pairs() {
        assert!(letters_possible(true, Some(MeansComparison::Tukey)));
        assert!(!letters_possible(true, None) && !letters_possible(true, Some(MeansComparison::Dunnett)));
        assert!(letters_possible(false, Some(MeansComparison::Tukey)), "Welch's comparison is Games-Howell");
        assert!(!letters_possible(false, None));
        let mut s = AnovaState { letters: true, ..Default::default() };
        assert!(s.extras(false, Some(MeansComparison::Tukey), false).unwrap().letters);
        assert!(!s.extras(false, Some(MeansComparison::Dunnett), false).unwrap().letters);
        assert!(!s.extras(false, None, false).unwrap().letters);
        s.letters = false;
        assert_eq!(s.extras(false, Some(MeansComparison::Tukey), false).unwrap(), AnovaExtras::default());
    }

    #[test]
    fn the_means_plot_boxes_follow_the_window() {
        let mut s = AnovaState::default();
        assert!(s.extras(false, None, false).unwrap().means_plots.is_empty());
        s.means = [true, true];
        assert_eq!(s.extras(false, None, false).unwrap().means_plots, [MeansError::Sd, MeansError::Se]);
        // The two-way window has one "Mean Plot" box, with SE as the start error bars.
        assert!(s.extras(false, None, true).unwrap().means_plots.is_empty());
        s.mean_plot = true;
        assert_eq!(s.extras(false, None, true).unwrap().means_plots, [MeansError::Se]);
        s.mean_error = MeansError::Sd;
        assert_eq!(s.extras(false, None, true).unwrap().means_plots, [MeansError::Sd]);
    }
}

//! The options of Statistics > Descriptive Statistics > Cross Tabulation... (T14, T772): the two input layouts of
//! Origin's window, its layer variable, and the branch "Measures of Association", on Origin's tabs Input, Statistics and
//! Tests.

use argos_core::ColumnId;
use argos_core::analysis::{CrosstabMeasures, CrosstabSpec};
use eframe::egui::{self, DragValue, Ui};

type SheetColumns = [(ColumnId, String)];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Tab {
    #[default]
    Input,
    Statistics,
    Tests,
}

/// The state of the Cross Tabulation window. The columns are indexes into the sheet's columns.
#[derive(Debug, Clone, Default)]
pub struct CrosstabState {
    /// Row variable and column variable; the row variable is also the row factor of a contingency table.
    pub pair: [usize; 2],
    /// The optional frequency column (Origin's `freq`).
    freq: Option<usize>,
    /// The columns of counts of the contingency table layout, in the order of the sheet.
    counts: Vec<usize>,
    /// The optional layer variable.
    layer: Option<usize>,
    spec: CrosstabSpec,
    tab: Tab,
}

impl CrosstabState {
    /// Starts with the first two chosen columns, else with the first two of the sheet. A choice of more columns is what
    /// the contingency table layout starts with.
    pub fn new(chosen: &[usize], total: usize) -> Self {
        let last = total.saturating_sub(1);
        let mut state = CrosstabState { pair: [0, 1.min(last)], ..Default::default() };
        state.choose(chosen);
        state
    }

    /// The input picker sets the variables.
    pub fn choose(&mut self, chosen: &[usize]) {
        if chosen.len() >= 2 {
            self.pair = [chosen[0], chosen[1]];
            self.counts = chosen[1..].to_vec();
        }
    }

    /// What the tool does with these settings.
    pub fn spec(&self, alpha: f64) -> CrosstabSpec {
        CrosstabSpec { alpha, layer: self.layer.is_some(), ..self.spec }
    }

    /// The chosen columns in the order the tool takes them: the row variable, the column variable (or the columns of
    /// counts), the frequencies, the layer.
    pub fn picked(&self, sheet_columns: &SheetColumns) -> Result<Vec<ColumnId>, String> {
        let pick = |i: usize| sheet_columns.get(i).map(|(id, _)| *id);
        let mut columns = Vec::new();
        if self.spec.contingency {
            columns.push(pick(self.pair[0]).ok_or("the sheet has no column for the row factor")?);
            for c in self.counts.iter().filter_map(|&i| pick(i)) {
                if columns.contains(&c) {
                    return Err("the row factor must differ from the columns of counts".to_string());
                }
                columns.push(c);
            }
            if columns.len() < 3 {
                return Err("choose at least two columns of counts under Frequencies by Column".to_string());
            }
        } else {
            match (pick(self.pair[0]), pick(self.pair[1])) {
                (Some(a), Some(b)) if a != b => columns.extend([a, b]),
                (Some(_), Some(_)) => return Err("choose two different columns".to_string()),
                _ => return Err("the sheet needs two columns: the row variable and the column variable".to_string()),
            }
        }
        let freq = if self.spec.contingency { None } else { self.freq };
        for (extra, what) in [(freq, "frequency column"), (self.layer, "layer variable")] {
            if let Some(c) = extra.and_then(pick) {
                if columns.contains(&c) {
                    return Err(format!("the {what} must differ from the other columns"));
                }
                columns.push(c);
            }
        }
        Ok(columns)
    }

    pub fn ui(&mut self, ui: &mut Ui, sheet_columns: &SheetColumns, alpha: &mut f64) {
        ui.horizontal(|ui| {
            for (tab, label) in [(Tab::Input, "Input"), (Tab::Statistics, "Statistics"), (Tab::Tests, "Tests")] {
                ui.selectable_value(&mut self.tab, tab, label);
            }
        });
        ui.separator();
        match self.tab {
            Tab::Input => self.input(ui, sheet_columns),
            Tab::Statistics => self.statistics(ui, alpha),
            Tab::Tests => {
                ui.label("Measures of Association");
                ui.indent("crosstab_measures", |ui| measures(ui, &mut self.spec.measures));
                ui.weak(
                    "The chi-square tests are always made; so are Fisher's exact test, the odds ratio and the relative \
                     risks for a 2 x 2 table, and kappa and Bowker's test when both variables have the same levels.",
                );
            }
        }
    }

    fn input(&mut self, ui: &mut Ui, sheet_columns: &SheetColumns) {
        ui.horizontal(|ui| {
            ui.label("Input Data");
            ui.radio_value(&mut self.spec.contingency, false, "Cross-tab")
                .on_hover_text("One row for each case, or for each group of cases with its number under Frequencies.");
            ui.radio_value(&mut self.spec.contingency, true, "Contingency Table")
                .on_hover_text("A table of counts: one column for each level of the column variable, named after it.");
        });
        if self.spec.contingency {
            one_column(ui, "Row Factor", "crosstab_row", sheet_columns, &mut self.pair[0]);
            self.count_columns(ui, sheet_columns);
        } else {
            one_column(ui, "Row variable", "crosstab_row", sheet_columns, &mut self.pair[0]);
            one_column(ui, "Column variable", "crosstab_column", sheet_columns, &mut self.pair[1]);
            optional_column(ui, "Frequencies", "crosstab_freq", sheet_columns, &mut self.freq);
        }
        optional_column(ui, "Layer", "crosstab_layer", sheet_columns, &mut self.layer).on_hover_text(
            "The tables, tests and measures are made for each level of this column and for the total. A 2 x 2 table also \
             gets the Cochran-Mantel-Haenszel test, the common odds ratio and the tests of Breslow-Day and Tarone over \
             the levels (textbook formulas, not measured in Origin).",
        );
        ui.weak(if self.spec.contingency {
            "One row of the sheet is one level of the row factor (rows with the same level add up); each chosen column \
             holds its counts for one level of the column variable. The numbers are rounded."
        } else {
            "Each column holds the levels (text or numbers) of one variable; one row of the sheet is one case, or as many \
             cases as its number in the frequency column (rounded; negative numbers are kept, as in Origin)."
        });
    }

    fn statistics(&mut self, ui: &mut Ui, alpha: &mut f64) {
        let spec = &mut self.spec;
        ui.checkbox(&mut spec.row_percent, "Row percent");
        ui.checkbox(&mut spec.column_percent, "Column percent");
        ui.checkbox(&mut spec.total_percent, "Total percent");
        ui.checkbox(&mut spec.expected, "Expected counts");
        ui.checkbox(&mut spec.contribution, "Contribution to Chi-Square")
            .on_hover_text("What each cell adds to Pearson's chi-square: (count - expected)^2 / expected.");
        ui.horizontal(|ui| {
            ui.label("Significance level");
            ui.add(DragValue::new(alpha).speed(0.001).range(0.0001..=0.5));
        });
    }

    /// The list Frequencies by Column: any number of columns.
    fn count_columns(&mut self, ui: &mut Ui, sheet_columns: &SheetColumns) {
        ui.horizontal(|ui| {
            ui.label("Frequencies by Column");
            let names: Vec<&str> = self
                .counts
                .iter()
                .filter_map(|&i| sheet_columns.get(i))
                .map(|(_, name)| name.split("  ").next().unwrap_or(""))
                .collect();
            let text = if names.is_empty() { "(none)".to_string() } else { names.join(", ") };
            // The list stays open while columns are ticked.
            let list = egui::ComboBox::from_id_salt("crosstab_counts")
                .selected_text(text)
                .width(220.0)
                .truncate()
                .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside);
            list.show_ui(ui, |ui| {
                for (j, (_, name)) in sheet_columns.iter().enumerate() {
                    let mut on = self.counts.contains(&j);
                    if ui.checkbox(&mut on, name).changed() {
                        self.counts.retain(|k| *k != j);
                        if on {
                            self.counts.push(j);
                            self.counts.sort_unstable();
                        }
                    }
                }
            });
        });
    }
}

fn one_column(ui: &mut Ui, label: &str, id: &str, sheet_columns: &SheetColumns, value: &mut usize) {
    ui.horizontal(|ui| {
        ui.label(label);
        let current = sheet_columns.get(*value).map_or("", |c| c.1.as_str());
        egui::ComboBox::from_id_salt(id).selected_text(current).width(220.0).show_ui(ui, |ui| {
            for (j, (_, text)) in sheet_columns.iter().enumerate() {
                ui.selectable_value(value, j, text);
            }
        });
    });
}

fn optional_column(
    ui: &mut Ui,
    label: &str,
    id: &str,
    sheet_columns: &SheetColumns,
    value: &mut Option<usize>,
) -> egui::Response {
    ui.horizontal(|ui| {
        ui.label(label);
        let current = value.and_then(|i| sheet_columns.get(i)).map_or("(none)", |c| c.1.as_str());
        egui::ComboBox::from_id_salt(id).selected_text(current).width(220.0).show_ui(ui, |ui| {
            ui.selectable_value(value, None, "(none)");
            for (j, (_, text)) in sheet_columns.iter().enumerate() {
                ui.selectable_value(value, Some(j), text);
            }
        });
    })
    .response
}

/// Origin's branch, with its two groups. None is on at first.
fn measures(ui: &mut Ui, m: &mut CrosstabMeasures) {
    let mut all = *m == CrosstabMeasures::ALL;
    if ui.checkbox(&mut all, "All measures").changed() {
        *m = if all { CrosstabMeasures::ALL } else { CrosstabMeasures::default() };
    }
    ui.label("Nominal");
    ui.indent("crosstab_nominal", |ui| {
        ui.checkbox(&mut m.contingency, "Contingency Coefficient");
        ui.checkbox(&mut m.phi, "Phi");
        ui.checkbox(&mut m.cramer_v, "Cramer's V");
        ui.checkbox(&mut m.lambda, "Lambda");
        ui.checkbox(&mut m.uncertainty, "Uncertainty Coefficient");
    });
    ui.label("Ordinal")
        .on_hover_text("These take the levels in the order of the table: numbers by size, text by letters.");
    ui.indent("crosstab_ordinal", |ui| {
        ui.checkbox(&mut m.gamma, "Gamma");
        ui.checkbox(&mut m.kendall, "Kendall's tau-b, tau-c");
        ui.checkbox(&mut m.somers_d, "Somers' D");
    });
}

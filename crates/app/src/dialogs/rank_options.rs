//! The options of the nonparametric test windows that take groups (T791): Raw or Indexed input, and the pairwise
//! comparisons of Kruskal-Wallis, the median test and Friedman (Origin's "Multiple Comparisons" group).

use argos_core::analysis::{PAdjust, RankComparisons};
use argos_core::{ColumnId, Worksheet};
use eframe::egui::{self, DragValue, Ui};

use super::analysis::AnalysisKind;
use super::anova_options::indexed_start;

/// The factor, data and subject columns a Friedman window starts with when its data look indexed: the sheet has three
/// columns and the first text column among them repeats its levels (a factor, not the names of the blocks of a wide
/// table). The data is the first column of numbers, the subject the one left.
fn friedman_start(sheet: &Worksheet, chosen: &[ColumnId]) -> Option<[usize; 3]> {
    let count = sheet.columns.len();
    if count != 3 || chosen.is_empty() {
        return None;
    }
    let factor = (0..count).find(|&i| {
        sheet.columns[i].text().is_some_and(|t| {
            let levels: std::collections::HashSet<&str> =
                t.iter().map(|s| s.trim()).filter(|s| !s.is_empty()).collect();
            !levels.is_empty() && levels.len() < t.iter().filter(|s| !s.trim().is_empty()).count()
        })
    })?;
    let data = (0..count).find(|&i| i != factor && sheet.columns[i].data.is_numeric())?;
    Some([factor, data, 3 - factor - data])
}

#[derive(Debug, Clone, PartialEq)]
pub struct RankState {
    /// A factor and a data column (Friedman: and a subject column) instead of a column per group.
    pub indexed: bool,
    /// Indexed: the factor, the data and the subject, as indexes into the sheet's columns.
    columns: [usize; 3],
    comparisons: RankComparisons,
    nemenyi: bool,
}

/// How many columns indexed input has.
fn wanted(kind: AnalysisKind) -> usize {
    if kind == AnalysisKind::Friedman { 3 } else { 2 }
}

impl RankState {
    /// The state of a window that opens on the columns `chosen`: indexed when they can only be indexed data.
    pub fn new(kind: AnalysisKind, sheet: &Worksheet, chosen: &[ColumnId]) -> Self {
        let last = sheet.columns.len().saturating_sub(1);
        let mut columns = [0, 1.min(last), 2.min(last)];
        let at: Vec<usize> = chosen.iter().filter_map(|id| sheet.column_index(*id)).collect();
        for (slot, i) in columns.iter_mut().zip(&at) {
            *slot = *i;
        }
        let indexed = if kind == AnalysisKind::Friedman {
            match friedman_start(sheet, chosen) {
                Some(start) => {
                    columns = start;
                    true
                }
                None => false,
            }
        } else if let Some(start) = indexed_start(sheet, chosen) {
            columns[..2].copy_from_slice(&start);
            true
        } else {
            false
        };
        RankState { indexed, columns, comparisons: RankComparisons::default(), nemenyi: false }
    }

    /// Takes the columns picked for the Input row into the boxes of the indexed form.
    pub fn pick(&mut self, kind: AnalysisKind, sheet: &Worksheet, chosen: &[ColumnId]) {
        if !self.indexed || chosen.len() < wanted(kind) {
            return;
        }
        let start = (kind != AnalysisKind::Friedman).then(|| indexed_start(sheet, chosen)).flatten();
        if let Some(start) = start {
            self.columns[..2].copy_from_slice(&start);
        } else {
            for (slot, id) in self.columns.iter_mut().zip(chosen.iter().take(wanted(kind))) {
                if let Some(i) = sheet.column_index(*id) {
                    *slot = i;
                }
            }
        }
    }

    /// The columns of the indexed form, in the order the test takes them.
    pub fn picked(&self, kind: AnalysisKind, sheet_columns: &[(ColumnId, String)]) -> Result<Vec<ColumnId>, String> {
        let ids: Option<Vec<ColumnId>> =
            self.columns[..wanted(kind)].iter().map(|&i| sheet_columns.get(i).map(|c| c.0)).collect();
        let ids = ids.filter(|v| (0..v.len()).all(|i| !v[..i].contains(&v[i])));
        ids.ok_or_else(|| format!("choose {} different columns", wanted(kind)))
    }

    pub fn comparisons(&self) -> RankComparisons {
        self.comparisons
    }

    pub fn nemenyi(&self) -> bool {
        self.nemenyi
    }

    /// Raw or Indexed, and the columns of the indexed form.
    pub fn input_form(&mut self, ui: &mut Ui, kind: AnalysisKind, sheet_columns: &[(ColumnId, String)]) {
        ui.horizontal(|ui| {
            ui.label("Input data");
            ui.radio_value(&mut self.indexed, true, "Indexed");
            ui.radio_value(&mut self.indexed, false, "Raw");
        });
        let two = matches!(kind, AnalysisKind::MannWhitney | AnalysisKind::KsTwoSample);
        if !self.indexed {
            ui.label(match kind {
                AnalysisKind::Friedman => "Every chosen column is a treatment, every row a block.",
                _ if two => "Needs exactly two columns (two independent samples).",
                _ => "Every chosen column is a group.",
            });
            return;
        }
        for (i, label) in ["Factor", "Data", "Subject"].into_iter().take(wanted(kind)).enumerate() {
            ui.horizontal(|ui| {
                ui.label(label);
                let current = sheet_columns.get(self.columns[i]).map_or("", |c| c.1.as_str());
                egui::ComboBox::from_id_salt(("rank_column", i)).selected_text(current).width(220.0).show_ui(
                    ui,
                    |ui| {
                        for (j, (_, text)) in sheet_columns.iter().enumerate() {
                            ui.selectable_value(&mut self.columns[i], j, text);
                        }
                    },
                );
            });
        }
        ui.weak(match kind {
            AnalysisKind::Friedman => "One number for every treatment and subject (a balanced design).",
            _ if two => "The factor column names two groups; the first to appear is the first sample.",
            _ => "The factor column names the groups (text or numbers).",
        });
    }

    /// The "Multiple Comparisons" group.
    pub fn comparisons_box(&mut self, ui: &mut Ui, kind: AnalysisKind) {
        ui.separator();
        ui.label("Multiple Comparisons");
        ui.checkbox(&mut self.comparisons.dunn, "Dunn's Test");
        if self.comparisons.dunn {
            ui.horizontal(|ui| {
                ui.label("p-value adjustment");
                egui::ComboBox::from_id_salt("rank_adjust").selected_text(self.comparisons.adjust.label()).show_ui(
                    ui,
                    |ui| {
                        for a in PAdjust::ALL {
                            ui.selectable_value(&mut self.comparisons.adjust, a, a.label());
                        }
                    },
                );
            });
        }
        if kind == AnalysisKind::Friedman {
            ui.checkbox(&mut self.nemenyi, "Wilcoxon-Nemenyi-McDonald-Thompson Test");
        }
        let any = self.comparisons.dunn || (kind == AnalysisKind::Friedman && self.nemenyi);
        ui.add_enabled_ui(any, |ui| {
            ui.horizontal(|ui| {
                let label = ui.label("Significance level of the comparisons");
                ui.add(DragValue::new(&mut self.comparisons.alpha).speed(0.001).range(0.0001..=0.5))
                    .labelled_by(label.id);
            });
        });
    }
}

//! The options of the nonparametric test windows that take groups (T791): Raw or Indexed input, and the pairwise
//! comparisons of Kruskal-Wallis, the median test and Friedman (Origin's "Multiple Comparisons" group).

use std::collections::HashSet;

use argos_core::analysis::{PAdjust, RankComparisons};
use argos_core::{Column, ColumnId, Worksheet};
use eframe::egui::{self, DragValue, Ui};

use super::analysis::AnalysisKind;
use super::anova_options::indexed_start;

/// What a column holds row by row, to count its levels: `None` for an empty cell.
fn cells(column: &Column) -> Vec<Option<String>> {
    match (column.text(), column.numeric()) {
        (Some(t), _) => t.iter().map(|s| Some(s.trim().to_string()).filter(|s| !s.is_empty())).collect(),
        (None, Some(v)) => v.iter().map(|x| (!x.is_nan()).then(|| x.to_string())).collect(),
        (None, None) => Vec::new(),
    }
}

/// The number of levels of a column, when some level repeats (the names of the blocks of a wide table do not).
fn repeated_levels(cells: &[Option<String>]) -> Option<usize> {
    let levels: HashSet<&String> = cells.iter().flatten().collect();
    (levels.len() < cells.iter().flatten().count()).then_some(levels.len())
}

/// The levels of two columns that cross like a factor and a subject: both repeat, no pair of levels comes twice and more
/// than half of the pairs are there (all of them in a balanced design; a gap is left to the test's refusal).
fn crossing(a: &[Option<String>], b: &[Option<String>]) -> Option<[usize; 2]> {
    let levels = [repeated_levels(a)?, repeated_levels(b)?];
    let mut pairs = HashSet::new();
    for pair in a.iter().zip(b) {
        if let (Some(x), Some(y)) = pair
            && !pairs.insert((x, y))
        {
            return None;
        }
    }
    (pairs.len().saturating_mul(2) > levels[0].saturating_mul(levels[1])).then_some(levels)
}

/// The factor, data and subject columns a Friedman window starts with when its data look indexed: three columns were
/// chosen (or the sheet has three), and exactly one pair of them crosses like a factor and a subject, one of the two
/// being text and the third column numbers. The factor is the one of the pair with fewer levels. With as many levels in
/// both, or two such pairs, the roles are not clear and the window starts Raw: a swapped balanced design would run.
fn friedman_start(sheet: &Worksheet, chosen: &[ColumnId]) -> Option<[usize; 3]> {
    let at: Vec<usize> = chosen.iter().filter_map(|id| sheet.column_index(*id)).collect();
    let three: [usize; 3] = match at[..] {
        [a, b, c] => [a, b, c],
        [_, ..] if sheet.columns.len() == 3 => [0, 1, 2],
        _ => return None,
    };
    let held = three.map(|i| cells(&sheet.columns[i]));
    let text = |i: usize| sheet.columns[three[i]].text().is_some();
    let mut found = [[0, 1, 2], [0, 2, 1], [1, 2, 0]].into_iter().filter_map(|[a, b, data]| {
        let number = sheet.columns[three[data]].data.is_numeric();
        let levels = crossing(&held[a], &held[b]).filter(|_| number && (text(a) || text(b)))?;
        Some(([a, b, data], levels))
    });
    let ([a, b, data], [in_a, in_b]) = found.next()?;
    if found.next().is_some() || in_a == in_b {
        return None;
    }
    let (factor, subject) = if in_a < in_b { (a, b) } else { (b, a) };
    Some([three[factor], three[data], three[subject]])
}

/// Whether the text columns of a selection stay when a window opens on it: they are then the factor of the indexed
/// form (and, for Friedman, the subjects).
pub fn keeps_text(kind: AnalysisKind, sheet: &Worksheet, chosen: &[ColumnId]) -> bool {
    match kind {
        AnalysisKind::Friedman => {
            chosen.len() == 3
                && chosen
                    .iter()
                    .filter_map(|id| sheet.column_index(*id))
                    .map(|i| &sheet.columns[i])
                    .any(|c| c.text().is_some() && repeated_levels(&cells(c)).is_some())
        }
        AnalysisKind::MannWhitney
        | AnalysisKind::KsTwoSample
        | AnalysisKind::KruskalWallis
        | AnalysisKind::MedianTest => chosen.len() == 2 && indexed_start(sheet, chosen).is_some(),
        _ => false,
    }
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
        let at: Vec<usize> = chosen.iter().filter_map(|id| sheet.column_index(*id)).collect();
        // The boxes: the chosen columns, then others of the sheet, each once. With too few chosen and the first column
        // not among them (the X column, often the group codes), that one is the factor.
        let count = sheet.columns.len();
        let lead = (at.len() < wanted(kind) && !at.contains(&0)).then_some(0);
        let free = (0..count).filter(|i| !at.contains(i) && Some(*i) != lead);
        let order: Vec<usize> = lead.into_iter().chain(at.iter().copied()).chain(free).collect();
        let last = count.saturating_sub(1);
        let mut columns = [0, 1, 2].map(|k| order.get(k).copied().unwrap_or(last));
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
        if kind == AnalysisKind::Friedman {
            if let Some(start) = friedman_start(sheet, chosen) {
                self.columns = start;
                return;
            }
        } else if let Some(start) = indexed_start(sheet, chosen) {
            self.columns[..2].copy_from_slice(&start);
            return;
        }
        for (slot, id) in self.columns.iter_mut().zip(chosen.iter().take(wanted(kind))) {
            if let Some(i) = sheet.column_index(*id) {
                *slot = i;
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

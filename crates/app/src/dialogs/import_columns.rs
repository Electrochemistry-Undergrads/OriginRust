//! Column checkboxes belong to the current import, not to a saved dialog theme.
//! The preview stays unfiltered; only the final import applies these exclusions.

use crate::buttons::PushButton as _;
use eframe::egui;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Default)]
pub(super) struct ImportColumns {
    excluded: BTreeMap<PathBuf, BTreeMap<usize, Vec<usize>>>,
    counts: BTreeMap<PathBuf, BTreeMap<usize, usize>>,
    /// While enabled, one set of unchecked positions is used for every file and sheet.
    all_files: Option<Vec<usize>>,
}

impl ImportColumns {
    pub fn clear(&mut self) {
        self.excluded.clear();
        self.counts.clear();
        self.all_files = None;
    }

    pub fn selection(&self, path: &Path) -> BTreeMap<usize, Vec<usize>> {
        self.excluded
            .get(path)
            .into_iter()
            .flat_map(|m| m.iter())
            .filter(|(_, columns)| !columns.is_empty())
            .map(|(&sheet, columns)| (sheet, columns.clone()))
            .collect()
    }

    pub fn selection_for_sheets(
        &self,
        path: &Path,
        sheets: impl IntoIterator<Item = usize>,
    ) -> BTreeMap<usize, Vec<usize>> {
        match &self.all_files {
            Some(columns) if columns.is_empty() => BTreeMap::new(),
            Some(columns) => sheets.into_iter().map(|sheet| (sheet, columns.clone())).collect(),
            None => self.selection(path),
        }
    }

    fn exclusions_mut(&mut self, path: &Path, sheet: usize) -> &mut Vec<usize> {
        match &mut self.all_files {
            Some(columns) => columns,
            None => self.excluded.entry(path.to_path_buf()).or_default().entry(sheet).or_default(),
        }
    }

    pub fn batch_controls(&mut self, ui: &mut egui::Ui, path: &Path, sheet: usize, files: usize) {
        if files < 2 {
            return;
        }
        let mut enabled = self.all_files.is_some();
        if ui.checkbox(&mut enabled, "Apply the same column selection to all files").changed() {
            self.all_files =
                enabled.then(|| self.excluded.get(path).and_then(|s| s.get(&sheet)).cloned().unwrap_or_default());
        }
        if enabled {
            ui.weak("Uses these column positions in every file and sheet.");
        }
    }

    pub fn restore(&mut self, path: &Path, mut selection: BTreeMap<usize, Vec<usize>>) {
        for columns in selection.values_mut() {
            columns.sort_unstable();
            columns.dedup();
        }
        self.excluded.insert(path.to_path_buf(), selection);
    }

    pub fn remember(&mut self, path: &Path, sheet: usize, count: usize) {
        self.counts.entry(path.to_path_buf()).or_default().insert(sheet, count);
    }

    fn selected(&self, path: &Path, sheet: usize, col: usize) -> bool {
        let excluded = self.all_files.as_ref().or_else(|| self.excluded.get(path).and_then(|s| s.get(&sheet)));
        !excluded.is_some_and(|c| c.binary_search(&col).is_ok())
    }

    pub fn checkbox(
        &mut self,
        ui: &mut egui::Ui,
        path: &Path,
        sheet: usize,
        col: usize,
        label: &str,
    ) -> egui::Response {
        let mut selected = self.selected(path, sheet, col);
        let response = ui.push_id((path, sheet, col), |ui| ui.checkbox(&mut selected, label)).inner;
        if response.changed() {
            let excluded = self.exclusions_mut(path, sheet);
            match (selected, excluded.binary_search(&col)) {
                (true, Ok(at)) => {
                    excluded.remove(at);
                }
                (false, Err(at)) => excluded.insert(at, col),
                _ => {}
            }
        }
        response
    }

    pub fn controls(&mut self, ui: &mut egui::Ui, path: &Path, sheet: usize, count: usize) {
        self.remember(path, sheet, count);
        ui.horizontal_wrapped(|ui| {
            ui.label("Columns to import:");
            if ui.small_push_button("Select all").clicked() {
                self.exclusions_mut(path, sheet).clear();
            }
            if ui.small_push_button("Deselect all").clicked() {
                *self.exclusions_mut(path, sheet) = (0..count).collect();
            }
            let selected = (0..count).filter(|&col| self.selected(path, sheet, col)).count();
            ui.weak(format!("{selected} of {count} selected"));
            if count > 0 && selected == 0 {
                ui.colored_label(egui::Color32::from_rgb(170, 30, 30), "Select at least one column.");
            }
        });
    }

    pub fn can_import(&self, paths: &[PathBuf]) -> bool {
        paths.iter().all(|path| {
            self.counts
                .get(path)
                .into_iter()
                .flat_map(|s| s.iter())
                .all(|(&sheet, &count)| count == 0 || (0..count).any(|col| self.selected(path, sheet, col)))
        })
    }

    pub fn can_import_sheet(&self, path: &Path, sheet: usize) -> bool {
        self.counts
            .get(path)
            .and_then(|s| s.get(&sheet))
            .is_none_or(|&count| count == 0 || (0..count).any(|col| self.selected(path, sheet, col)))
    }
}

//! Tools > Import Filters Manager... (T106): Origin 2016's "Filter Manager" lists the import filters
//! (Filter, Folder, Supported, File Extensions, Drag&Drop Exclusion; Customize Menu..., Edit, Apply,
//! Cancel). Customize Menu opens `import_menu`; Edit opens a copy of Origin's "Import and Export:
//! iwFilter" window, greyed where Argos has no such setting. Argos also lists the saved settings of
//! each import window (Dialog Themes, `argos_io::themes`) with Delete. Rules in
//! `docs/spec/import-ascii.md`, "Import Filters Manager".

use crate::buttons::{PushButton as _, push};
use argos_io::import_filters::{DropFilter, DropSettings};
use argos_io::themes::{AsciiSettings, ChiSettings, ExcelSettings, Kind};
use eframe::egui::{self, RichText};
use std::path::{Path, PathBuf};

fn kind_name(kind: Kind) -> &'static str {
    match kind {
        Kind::Ascii => "Text import",
        Kind::Chi => "CHI import",
        Kind::Excel => "Excel import",
    }
}

/// The saved theme names of one import window.
pub fn theme_names(dir: &Path, kind: Kind) -> Vec<String> {
    match kind {
        Kind::Ascii => argos_io::themes::names::<AsciiSettings>(dir),
        Kind::Chi => argos_io::themes::names::<ChiSettings>(dir),
        Kind::Excel => argos_io::themes::names::<ExcelSettings>(dir),
    }
}

fn delete(dir: &Path, kind: Kind, name: &str) -> bool {
    let r = match kind {
        Kind::Ascii => argos_io::themes::delete_theme::<AsciiSettings>(dir, name),
        Kind::Chi => argos_io::themes::delete_theme::<ChiSettings>(dir, name),
        Kind::Excel => argos_io::themes::delete_theme::<ExcelSettings>(dir, name),
    };
    r.unwrap_or(false)
}

pub struct FilterManager {
    pub dir: Option<PathBuf>,
    pub themes: Vec<(Kind, Vec<String>)>,
    pub selected: Option<(Kind, String)>,
    draft: DropSettings,
    /// The selected row of the filter table; Edit is greyed without one.
    pub row: Option<DropFilter>,
    edit: Option<EditFilter>,
}

/// The Edit window of one filter.
struct EditFilter {
    filter: DropFilter,
    exclusions: String,
}

pub enum FilterManagerOutcome {
    Open,
    Close,
    Apply(DropSettings),
    CustomizeMenu,
}

impl FilterManager {
    pub fn new(dir: Option<PathBuf>, draft: DropSettings) -> Self {
        let mut m = FilterManager { dir, themes: Vec::new(), selected: None, draft, row: None, edit: None };
        m.reload();
        m
    }

    fn reload(&mut self) {
        self.themes = match &self.dir {
            Some(d) => Kind::ALL.iter().map(|k| (*k, theme_names(d, *k))).collect(),
            None => Vec::new(),
        };
    }

    /// Deletes the selected saved setting (the Delete button).
    pub fn delete_selected(&mut self) -> bool {
        let (Some(dir), Some((kind, name))) = (self.dir.clone(), self.selected.take()) else { return false };
        let done = delete(&dir, kind, &name);
        self.reload();
        done
    }

    /// `blocked`: a window above this one is open and this one only waits.
    pub fn show(&mut self, ctx: &egui::Context, applied: &DropSettings, blocked: bool) -> FilterManagerOutcome {
        if let Some(saved) = self.show_edit(ctx, applied) {
            return saved;
        }
        let blocked = blocked || self.edit.is_some();
        let mut open = true;
        let mut close = false;
        let mut apply = false;
        let mut customize = false;
        egui::Window::new("Filter Manager")
            .id(egui::Id::new("filter_manager"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                if blocked {
                    ui.disable();
                }
                egui::Grid::new("filter_manager_grid").striped(true).num_columns(5).show(ui, |ui| {
                    for head in ["Filter", "Folder", "Supported", "File Extensions", "Drag&Drop Exclusion"] {
                        ui.label(RichText::new(head).strong());
                    }
                    ui.end_row();
                    for filter in DropFilter::ALL {
                        let label = filter.label();
                        let rule = self.draft.rule_mut(filter);
                        if ui.selectable_label(self.row == Some(filter), label).clicked() {
                            self.row = Some(filter);
                        }
                        ui.label("System");
                        ui.checkbox(&mut rule.enabled, "").widget_info(|| {
                            egui::WidgetInfo::selected(
                                egui::WidgetType::Checkbox,
                                true,
                                rule.enabled,
                                format!("Support {label} drag and drop"),
                            )
                        });
                        let extensions = filter.extensions().iter().map(|ext| format!("*.{ext}")).collect::<Vec<_>>();
                        ui.label(extensions.join(";"));
                        let exclusions = ui
                            .add(egui::TextEdit::singleline(&mut rule.exclusions).desired_width(140.0))
                            .on_hover_text("Separate file names or wildcard patterns with semicolons.");
                        ui.ctx().accesskit_node_builder(exclusions.id, |node| {
                            node.set_label(format!("{label} exclusions"));
                        });
                        ui.end_row();
                    }
                    ui.label("Origin project");
                    ui.label("System");
                    ui.label("—");
                    ui.label("*.opj;*.opju");
                    ui.label("—");
                    ui.end_row();
                });
                ui.separator();
                ui.label(RichText::new("Saved import settings").strong());
                if self.dir.is_none() {
                    ui.weak("Argos has no settings folder for saved import settings.");
                }
                let mut pick = None;
                for (kind, names) in &self.themes {
                    ui.label(kind_name(*kind));
                    if names.is_empty() {
                        ui.weak("   (none)");
                    }
                    for n in names {
                        let on = self.selected.as_ref().is_some_and(|(k, s)| k == kind && s == n);
                        if ui.selectable_label(on, format!("   {n}")).clicked() {
                            pick = Some((*kind, n.clone()));
                        }
                    }
                }
                if pick.is_some() {
                    self.selected = pick;
                }
                if ui.add_enabled(self.selected.is_some(), push(egui::Button::new("Delete"))).clicked() {
                    self.delete_selected();
                }
                ui.separator();
                ui.horizontal(|ui| {
                    customize = ui.push_button("Customize Menu...").clicked();
                    if ui.add_enabled(self.row.is_some(), push(egui::Button::new("Edit"))).clicked()
                        && let Some(filter) = self.row
                    {
                        let exclusions = self.draft.rule_mut(filter).exclusions.clone();
                        self.edit = Some(EditFilter { filter, exclusions });
                    }
                    if ui.add_enabled(self.draft != *applied, push(egui::Button::new("Apply"))).clicked() {
                        apply = true;
                    }
                    if ui.push_button("Cancel").clicked() {
                        close = true;
                    }
                });
                if !blocked && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    close = true;
                }
            });
        if !open || close {
            FilterManagerOutcome::Close
        } else if apply {
            FilterManagerOutcome::Apply(self.draft.clone())
        } else if customize {
            FilterManagerOutcome::CustomizeMenu
        } else {
            FilterManagerOutcome::Open
        }
    }

    /// The Edit window. Save keeps the exclusions of this filter at once; the rest of the table's
    /// pending edits stay pending.
    fn show_edit(&mut self, ctx: &egui::Context, applied: &DropSettings) -> Option<FilterManagerOutcome> {
        let edit = self.edit.as_mut()?;
        let filter = edit.filter;
        let mut saved_rules = applied.clone();
        let changed = saved_rules.rule_mut(filter).exclusions != edit.exclusions;
        let mut open = true;
        let (mut save, mut close) = (false, false);
        egui::Window::new("Import and Export: iwFilter")
            .id(egui::Id::new("filter_edit"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                edit_form(ui, edit);
                ui.separator();
                ui.horizontal(|ui| {
                    ui.add_enabled(false, push(egui::Button::new("Load...")));
                    ui.add_enabled(false, push(egui::Button::new("Save As...")));
                    save = ui.add_enabled(changed, push(egui::Button::new("Save"))).clicked();
                    close = ui.push_button("Close").clicked();
                });
                if ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape)) {
                    close = true;
                }
            });
        if save {
            let exclusions = edit.exclusions.clone();
            saved_rules.rule_mut(filter).exclusions = exclusions.clone();
            self.draft.rule_mut(filter).exclusions = exclusions;
            return Some(FilterManagerOutcome::Apply(saved_rules));
        }
        if close || !open {
            self.edit = None;
        }
        None
    }
}

/// The controls of Origin's Edit window in their order. Argos's importers are built in: only the
/// drag-and-drop exclusion of a filter can be changed here.
fn edit_form(ui: &mut egui::Ui, edit: &mut EditFilter) {
    let label = edit.filter.label();
    let extensions = edit.filter.extensions().iter().map(|e| format!("*.{e}")).collect::<Vec<_>>().join(";");
    ui.label("Make an X-Function import filter");
    egui::Grid::new("filter_edit_head").num_columns(2).show(ui, |ui| {
        ui.label(RichText::new("Filter Name").strong());
        ui.label(format!("{label} (built in)"));
        ui.end_row();
        ui.label(RichText::new("Format Name").strong());
        ui.add_enabled_ui(false, |ui| {
            egui::ComboBox::from_id_salt("filter_edit_format").selected_text(label).show_ui(ui, |_| {})
        });
        ui.end_row();
    });
    egui::CollapsingHeader::new("General Import Setting").default_open(true).show(ui, |ui| {
        egui::Grid::new("filter_edit_general").num_columns(2).show(ui, |ui| {
            ui.label("File Name Filter (e.g. *.dat or *.dat; myfile??.*)");
            grey_text(ui, extensions);
            ui.label("Drag&Drop Exclusion (e.g. *.dat or *.dat; myfile??.*)");
            let response = ui.text_edit_singleline(&mut edit.exclusions);
            ui.ctx().accesskit_node_builder(response.id, |node| node.set_label("Edit exclusions"));
            ui.end_row();
            ui.label("Filter Description");
            grey_text(ui, String::new());
            ui.label("Page Type");
            grey_combo(ui, "filter_edit_page", "Worksheet");
            for check in ["Show Filter in File:Open List", "Open XF Dialog"] {
                ui.label(check);
                ui.add_enabled(false, egui::Checkbox::without_text(&mut false));
                ui.end_row();
            }
            for script in ["Script after Each File Imported", "Script after All Files Imported"] {
                ui.label(script);
                ui.add_enabled(false, egui::TextEdit::multiline(&mut String::new()).desired_rows(2));
                ui.end_row();
            }
        });
    });
    egui::CollapsingHeader::new("Special Import Setting").default_open(true).show(ui, |ui| {
        egui::Grid::new("filter_edit_special").num_columns(2).show(ui, |ui| {
            ui.label("Add Sparklines");
            grey_combo(ui, "filter_edit_sparklines", "");
            ui.label("Import Mode");
            grey_combo(ui, "filter_edit_mode", "");
            ui.label("Template Name");
            ui.horizontal(|ui| {
                ui.add_enabled(false, egui::TextEdit::singleline(&mut String::new()));
                ui.add_enabled(false, push(egui::Button::new("...")));
            });
            ui.end_row();
        });
        for group in [
            "File Structure",
            "Columns",
            "Header Lines",
            "(Re)Naming Worksheet and Workbook",
            "Partial Import",
            "Miscellaneous",
        ] {
            ui.add_enabled(false, egui::Label::new(group));
        }
        ui.weak("Set these in the import window and keep them with its Dialog Theme.");
    });
}

fn grey_text(ui: &mut egui::Ui, mut text: String) {
    ui.add_enabled(false, egui::TextEdit::singleline(&mut text));
    ui.end_row();
}

fn grey_combo(ui: &mut egui::Ui, id: &str, value: &str) {
    ui.add_enabled_ui(false, |ui| egui::ComboBox::from_id_salt(id).selected_text(value).show_ui(ui, |_| {}));
    ui.end_row();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_are_listed_by_window_and_deleted() {
        let dir = std::env::temp_dir().join(format!("argos-filter-manager-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        argos_io::themes::save_theme(&dir, "Tabbed runs", &AsciiSettings::default()).unwrap();
        let mut m = FilterManager::new(Some(dir.clone()), DropSettings::default());
        let ascii = m.themes.iter().find(|(k, _)| *k == Kind::Ascii).unwrap();
        assert_eq!(ascii.1, ["Tabbed runs"]);
        m.selected = Some((Kind::Ascii, "Tabbed runs".into()));
        assert!(m.delete_selected());
        assert!(theme_names(&dir, Kind::Ascii).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

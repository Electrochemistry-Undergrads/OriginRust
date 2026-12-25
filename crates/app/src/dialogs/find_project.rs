//! Edit > Find in Project (F3, T95): Origin 2016's "Find" window with Argos's search
//! (`crate::project_find`). Fields as Origin's: Find What, Case Sensitive, Match Whole Word, Allow
//! Wildcards, the types to include (Folder, Graph, Book, Sheet, Column, Notes; their metadata in the window
//! Select Metadata behind Select...), Data in Cells (1st Matched in Column) and Text Objects on Graphs.
//! Each hit shows its number, range, element, attribute and folder. As in Origin 2016 (measured 2026-12-02,
//! workbook-model 13j), a click selects a hit's row and a double-click goes to it; the window stays open.

use crate::buttons::{PushButton as _, push};
use crate::project_find::{Attr, FindHit, FindScope, FindSpec, FindTarget, Kind, find_in_project};
use argos_core::Project;
use eframe::egui::{self, RichText};
use std::collections::BTreeSet;

pub enum FindProjectOutcome {
    Open,
    Closed,
    Go(FindTarget),
}

pub struct FindProjectDialog {
    pub spec: FindSpec,
    pub hits: Option<Vec<FindHit>>,
    /// The result row a click selected.
    pub selected: Option<usize>,
    /// The open Select Metadata window: what was ticked when it opened, for its Cancel.
    select: Option<BTreeSet<(Kind, Attr)>>,
}

impl FindProjectDialog {
    /// A window with the settings of the last search (Origin keeps them).
    pub fn new(spec: FindSpec) -> Self {
        FindProjectDialog { spec, hits: None, selected: None, select: None }
    }

    pub fn search(&mut self, project: &Project, active_folder: &[usize]) {
        self.hits = Some(find_in_project(project, &self.spec, active_folder));
        self.selected = None;
    }

    pub fn show(&mut self, ctx: &egui::Context, project: &Project, active_folder: &[usize]) -> FindProjectOutcome {
        let mut folder = &project.root;
        let mut names = vec![folder.name.as_str()];
        for &index in active_folder {
            let Some(child) = folder.folders.get(index) else { break };
            folder = child;
            names.push(folder.name.as_str());
        }
        let active_folder = &active_folder[..names.len() - 1];
        let mut outcome = FindProjectOutcome::Open;
        let mut open = true;
        egui::Window::new("Find")
            .id(egui::Id::new("find_in_project"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                let mut go = false;
                ui.horizontal(|ui| {
                    ui.label("Current Path");
                    ui.label(format!("/{}/", names.join("/")));
                });
                ui.horizontal(|ui| {
                    ui.label("Find What");
                    let r = ui.add(egui::TextEdit::singleline(&mut self.spec.text).desired_width(260.0));
                    go |= r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    go |= ui.add_enabled(!self.spec.text.is_empty(), push(egui::Button::new("Find"))).clicked();
                    if ui.push_button("Cancel").clicked() {
                        outcome = FindProjectOutcome::Closed;
                    }
                });
                ui.horizontal(|ui| {
                    let label = ui.label("Within");
                    egui::ComboBox::from_id_salt("find_scope")
                        .selected_text(self.spec.within.name())
                        .show_ui(ui, |ui| {
                            for scope in FindScope::ALL {
                                ui.selectable_value(&mut self.spec.within, scope, scope.name());
                            }
                        })
                        .response
                        .labelled_by(label.id);
                });
                ui.horizontal(|ui| {
                    ui.checkbox(&mut self.spec.case_sensitive, "Case Sensitive");
                    ui.checkbox(&mut self.spec.whole_word, "Match Whole Word");
                    ui.checkbox(&mut self.spec.wildcards, "Allow Wildcards (* and ?)");
                });
                ui.group(|ui| {
                    ui.label("Types to be Included");
                    ui.horizontal(|ui| {
                        for kind in Kind::ALL {
                            group_box(ui, &mut self.spec, kind);
                        }
                        if ui.push_button("Select...").clicked() {
                            self.select = Some(self.spec.include.clone());
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.checkbox(&mut self.spec.data_cells, "Data in Cells (1st Matched in Column)");
                        ui.checkbox(&mut self.spec.graph_text, "Text Objects on Graphs");
                    });
                    ui.checkbox(&mut self.spec.notes_content, "Notes Content");
                });
                if go && !self.spec.text.is_empty() {
                    self.search(project, active_folder);
                }
                if let Some(hits) = &self.hits {
                    egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                        egui::Grid::new("find_project_hits").striped(true).num_columns(5).show(ui, |ui| {
                            for head in ["No.", "Range", "Element", "Attribute", "Folder"] {
                                ui.label(RichText::new(head).strong());
                            }
                            ui.end_row();
                            for (i, h) in hits.iter().enumerate() {
                                ui.label((i + 1).to_string());
                                let row = ui.selectable_label(self.selected == Some(i), &h.range);
                                if row.clicked() {
                                    self.selected = Some(i);
                                }
                                if row.double_clicked() {
                                    self.selected = Some(i);
                                    outcome = FindProjectOutcome::Go(h.target.clone());
                                }
                                ui.label(h.element);
                                ui.label(&*h.attribute);
                                ui.label(&h.folder);
                                ui.end_row();
                            }
                        });
                    });
                    ui.label(format!("Found: {}", hits.len()));
                }
                if self.select.is_none() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                    outcome = FindProjectOutcome::Closed;
                }
            });
        self.select_window(ctx);
        if !open { FindProjectOutcome::Closed } else { outcome }
    }

    /// Origin's Select Metadata window: a box per type with its pieces of metadata, what Argos cannot
    /// search greyed; Select All, Clear All, OK and Cancel.
    fn select_window(&mut self, ctx: &egui::Context) {
        if self.select.is_none() {
            return;
        }
        let (mut ok, mut cancel) = (false, false);
        let mut open = true;
        egui::Window::new("Select Metadata")
            .id(egui::Id::new("find_select_metadata"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal_top(|ui| {
                    for kind in Kind::ALL.into_iter().filter(|k| *k != Kind::Column) {
                        ui.group(|ui| {
                            ui.vertical(|ui| {
                                group_box(ui, &mut self.spec, kind);
                                for &attr in kind.attrs() {
                                    attr_box(ui, &mut self.spec, kind, attr);
                                }
                            });
                        });
                    }
                });
                ui.group(|ui| {
                    group_box(ui, &mut self.spec, Kind::Column);
                    egui::Grid::new("find_select_column").num_columns(6).show(ui, |ui| {
                        for row in Kind::Column.attrs().chunks(6) {
                            for &attr in row {
                                attr_box(ui, &mut self.spec, Kind::Column, attr);
                            }
                            ui.end_row();
                        }
                    });
                });
                ui.horizontal(|ui| {
                    if ui.push_button("Select All").clicked() {
                        for kind in Kind::ALL {
                            kind.attrs().iter().for_each(|&a| self.spec.set(kind, a, true));
                        }
                    }
                    if ui.push_button("Clear All").clicked() {
                        self.spec.include.clear();
                    }
                    ok = ui.push_button("OK").clicked();
                    cancel = ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape));
                });
            });
        if ok {
            self.select = None;
        } else if (cancel || !open)
            && let Some(before) = self.select.take()
        {
            self.spec.include = before;
        }
    }
}

/// A type's check box, mixed when some of its metadata is ticked.
fn group_box(ui: &mut egui::Ui, spec: &mut FindSpec, kind: Kind) {
    let state = spec.group(kind);
    let mut ticked = state == Some(true);
    if ui.add(egui::Checkbox::new(&mut ticked, kind.name()).indeterminate(state.is_none())).changed() {
        spec.toggle_group(kind);
    }
}

fn attr_box(ui: &mut egui::Ui, spec: &mut FindSpec, kind: Kind, attr: Attr) {
    let mut ticked = spec.has(kind, attr);
    // The id keeps apart the boxes of different types that have the same label.
    ui.push_id((kind.name(), attr.label()), |ui| {
        if ui.add_enabled(kind.offers(attr), egui::Checkbox::new(&mut ticked, attr.label())).changed() {
            spec.set(kind, attr, ticked);
        }
    });
}

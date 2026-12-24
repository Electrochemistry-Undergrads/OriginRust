//! A data cell's Insert Variables... (T820): a list of facts about the project and the cell's book, and the named
//! cells, of which one goes into the cell as a fixed text or number. The window only asks; the app writes. Rules:
//! `docs/spec/workbook-model.md`, "Insert Variables".

use crate::buttons::{PushButton as _, push};
use argos_core::insert_variable::Entry;
use argos_core::{ColumnId, Project};
use eframe::egui;
use std::path::Path;

/// What the window asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum InsertVariableOutcome {
    Open,
    Closed,
    /// The column of the cell is gone.
    Gone,
    Insert(Entry),
}

/// The Insert Variables window of one cell.
pub struct InsertVariableDialog {
    pub column: ColumnId,
    pub row: usize,
    /// The group and name of the chosen entry.
    pub chosen: Option<(&'static str, String)>,
}

/// The first line of a text, with an ellipsis when there is more.
pub fn first_line(text: &str) -> String {
    let text = text.trim();
    match text.lines().next() {
        Some(line) if line.len() < text.len() => format!("{line}\u{2026}"),
        _ => text.to_string(),
    }
}

impl InsertVariableDialog {
    pub fn new(column: ColumnId, row: usize) -> Self {
        InsertVariableDialog { column, row, chosen: None }
    }

    /// Lists the values as they are now; `path` is the project's file.
    pub fn show(&mut self, ctx: &egui::Context, project: &Project, path: Option<&Path>) -> InsertVariableOutcome {
        let Some((book, sheet, column)) = project.locate(self.column) else { return InsertVariableOutcome::Gone };
        let entries = project.insertable(path, self.column, self.row);
        let is = |e: &Entry, c: &Option<(&'static str, String)>| {
            c.as_ref().is_some_and(|(group, name)| *group == e.group && *name == e.name)
        };
        let mut outcome = InsertVariableOutcome::Open;
        let mut open = true;
        egui::Window::new(format!(
            "Insert Variables - [{}]{}!{}{}",
            book.name,
            sheet.name,
            column.short_name,
            self.row + 1
        ))
        .id(egui::Id::new("insert_variable"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(440.0);
            egui::ScrollArea::vertical().max_height(320.0).auto_shrink([false, true]).show(ui, |ui| {
                egui::Grid::new("insert_variable_list").num_columns(2).min_col_width(130.0).show(ui, |ui| {
                    ui.weak("Name");
                    ui.weak("Value");
                    ui.end_row();
                    let mut group = "";
                    for e in &entries {
                        if e.group != group {
                            group = e.group;
                            ui.strong(group);
                            ui.end_row();
                        }
                        let name = ui.selectable_label(is(e, &self.chosen), &e.name);
                        let value = ui.add(
                            egui::Label::new(first_line(&e.shown))
                                .truncate()
                                .selectable(false)
                                .sense(egui::Sense::click()),
                        );
                        let value = value.on_hover_text(&e.shown);
                        ui.end_row();
                        if name.clicked() || value.clicked() {
                            self.chosen = Some((e.group, e.name.clone()));
                        }
                        if name.double_clicked() || value.double_clicked() {
                            outcome = InsertVariableOutcome::Insert(e.clone());
                        }
                    }
                });
            });
            ui.separator();
            let chosen = entries.iter().find(|e| is(e, &self.chosen));
            ui.label("The cell gets this value as it is now. It does not change later.");
            let old = column.shown_text(self.row);
            if !column.is_blank_at(self.row) {
                ui.add(egui::Label::new(format!("Replaces: {}", first_line(&old))).truncate()).on_hover_text(&old);
            }
            if project.cell_formula(self.column, self.row).is_some() {
                ui.label("The cell's formula goes.");
            } else if sheet.cell_link(self.column, self.row).is_some() {
                ui.label("The cell's link goes.");
            }
            if chosen.is_some_and(|e| column.gets_text_from(&e.value)) {
                ui.label(format!(
                    "Column {} holds only numbers and will also hold text. Graphs that take point colours from it may \
                     change.",
                    column.short_name
                ));
            }
            ui.horizontal(|ui| {
                if ui.add_enabled(chosen.is_some(), push(egui::Button::new("Insert"))).clicked()
                    && let Some(e) = chosen
                {
                    outcome = InsertVariableOutcome::Insert(e.clone());
                }
                if ui.push_button("Cancel").clicked() {
                    outcome = InsertVariableOutcome::Closed;
                }
            });
        });
        if !open || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return InsertVariableOutcome::Closed;
        }
        outcome
    }
}

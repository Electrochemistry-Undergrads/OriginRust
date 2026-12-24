//! A data cell's Insert Variables... (T820): a list of facts about the project and the cell's book, and the named
//! cells, of which one goes into the cell as a fixed text or number. The window only asks; the app writes. Rules:
//! `docs/spec/workbook-model.md`, "Insert Variables".

use crate::buttons::{PushButton as _, push};
use crate::grid::popup_text;
use argos_core::insert_variable::{Entry, Inserted};
use argos_core::{Column, ColumnId, Project, Worksheet};
use argos_io::opj::{MAX_CELL_TEXT, cell_holds, text_drops_format};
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
    /// Whether something else would take Escape when the last frame was drawn. It has already ended when this window
    /// sees the key.
    escape_elsewhere: bool,
}

/// The first line of a text, with an ellipsis when there is more.
pub fn first_line(text: &str) -> String {
    let text = text.trim();
    match text.lines().next() {
        Some(line) if line.len() < text.len() => format!("{line}\u{2026}"),
        _ => text.to_string(),
    }
}

/// `text` with at most `most` characters, the last one an ellipsis when there is more.
fn shorten(text: &str, most: usize) -> String {
    if text.chars().count() <= most {
        return text.to_string();
    }
    text.chars().take(most - 1).chain(['\u{2026}']).collect()
}

/// What to know before the chosen entry goes into `column`, one line each.
fn remarks(column: &Column, gets_text: bool, too_long: bool, opj: bool) -> String {
    let mut lines = Vec::new();
    if gets_text {
        lines.push(format!(
            "Column {} holds only numbers and will also hold text. Graphs that take point colours from it may change.",
            column.short_name
        ));
        if opj && text_drops_format(column) {
            lines.push(
                "An .opj file does not keep the number format of a column with text: in Origin its numbers show \
                 without it, a date as a day number."
                    .to_string(),
            );
        }
    }
    if opj && too_long {
        lines.push(format!(
            "This text is too long for an .opj file, whose cells hold at most {MAX_CELL_TEXT} bytes. With it, saving \
             leaves the .opj as it is and writes the project to the .opj.argos file next to it."
        ));
    }
    lines.join("\n")
}

/// Why the grid does not show the value of a cell, if it does not.
fn hidden(sheet: &Worksheet, column: &Column, row: usize) -> Option<&'static str> {
    if column.data_range.is_some_and(|d| !d.contains(row)) {
        return Some("The cell is outside the column's data range (Set as Begin, Set as End) and shows blank.");
    }
    let sparkline =
        sheet.cell_sparkline(column.id, row).and_then(|c| sheet.column(c)).is_some_and(|c| c.data.is_numeric());
    (sparkline || sheet.cell_graph(column.id, row).is_some() || sheet.cell_image(column.id, row).is_some())
        .then_some("The graph, picture or sparkline in the cell covers its value.")
}

impl InsertVariableDialog {
    pub fn new(column: ColumnId, row: usize) -> Self {
        InsertVariableDialog { column, row, chosen: None, escape_elsewhere: false }
    }

    /// Lists the values as they are now; `path` is the project's file. With `escape_elsewhere` the Escape key belongs to
    /// something else than this window.
    pub fn show(
        &mut self,
        ctx: &egui::Context,
        project: &Project,
        path: Option<&Path>,
        escape_elsewhere: bool,
    ) -> InsertVariableOutcome {
        let escape_elsewhere = escape_elsewhere || egui::Popup::is_any_open(ctx);
        let escape_was_elsewhere = std::mem::replace(&mut self.escape_elsewhere, escape_elsewhere);
        let Some((book, sheet, column)) = project.locate(self.column) else { return InsertVariableOutcome::Gone };
        let entries = project.insertable(path, self.column, self.row);
        let is = |e: &Entry, c: &Option<(&'static str, String)>| {
            c.as_ref().is_some_and(|(group, name)| *group == e.group && *name == e.name)
        };
        let opj = argos_io::save::saves_as_opj(path);
        let calculated = column.calculated();
        let gets_text = |e: &Entry| column.gets_text_from(&e.value);
        let too_long = |e: &Entry| matches!(&e.value, Inserted::Text(t) if !cell_holds(t));
        // The room for the longest remark is always there. A window that grew with the first click of a double click
        // would be pushed up at the edge of the screen, and the second click would hit another entry.
        let longest = remarks(column, entries.iter().any(gets_text), entries.iter().any(too_long), opj);
        let mut outcome = InsertVariableOutcome::Open;
        let mut open = true;
        egui::Window::new(format!(
            "Insert Variables - {}!{}{}",
            shorten(&format!("[{}]{}", book.name, sheet.name), 24),
            shorten(&column.short_name, 8),
            self.row + 1
        ))
        .id(egui::Id::new("insert_variable"))
        .collapsible(false)
        .resizable(false)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(440.0);
            let room = if longest.is_empty() {
                0.0
            } else {
                let wrap = Some(egui::TextWrapMode::Wrap);
                egui::WidgetText::from(longest).into_galley(ui, wrap, 440.0, egui::TextStyle::Body).size().y
                    + ui.spacing().item_spacing.y
            };
            let list = (ctx.content_rect().height() - room - 200.0).clamp(80.0, 320.0);
            egui::ScrollArea::vertical().max_height(list).auto_shrink([false, true]).show(ui, |ui| {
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
                                .show_tooltip_when_elided(false)
                                .selectable(false)
                                .sense(egui::Sense::click()),
                        );
                        let value = value.on_hover_ui(|ui| {
                            ui.label(popup_text(&e.shown));
                        });
                        ui.end_row();
                        // Only the entry that the first click chose, whatever moved since.
                        if (name.double_clicked() || value.double_clicked())
                            && is(e, &self.chosen)
                            && calculated.is_none()
                        {
                            outcome = InsertVariableOutcome::Insert(e.clone());
                        }
                        if name.clicked() || value.clicked() {
                            self.chosen = Some((e.group, e.name.clone()));
                        }
                    }
                });
            });
            ui.separator();
            let chosen = entries.iter().find(|e| is(e, &self.chosen));
            ui.label("The cell gets this value as it is now. It does not change later.");
            let old = column.shown_text(self.row);
            if !column.is_blank_at(self.row) {
                let label = egui::Label::new(format!("Replaces: {}", first_line(&old)));
                ui.add(label.truncate().show_tooltip_when_elided(false)).on_hover_ui(|ui| {
                    ui.label(popup_text(&old));
                });
            }
            if project.cell_formula(self.column, self.row).is_some() {
                ui.label("The cell's formula goes.");
            } else if sheet.cell_link(self.column, self.row).is_some() {
                ui.label("The cell's link goes.");
            }
            if let Some(why) = hidden(sheet, column, self.row) {
                ui.label(why);
            }
            let remark = match (calculated, chosen) {
                (Some(reason), _) => reason.to_string(),
                (None, Some(e)) => remarks(column, gets_text(e), too_long(e), opj),
                (None, None) => String::new(),
            };
            let top = ui.cursor().top();
            if !remark.is_empty() {
                ui.label(remark);
            }
            let left = room - (ui.cursor().top() - top);
            if left > 0.0 {
                ui.add_space(left);
            }
            ui.horizontal(|ui| {
                let live = chosen.is_some() && calculated.is_none();
                if ui.add_enabled(live, push(egui::Button::new("Insert"))).clicked()
                    && let Some(e) = chosen
                {
                    outcome = InsertVariableOutcome::Insert(e.clone());
                }
                if ui.push_button("Cancel").clicked() {
                    outcome = InsertVariableOutcome::Closed;
                }
            });
        });
        let escape = !escape_elsewhere && !escape_was_elsewhere && ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if !open || escape {
            return InsertVariableOutcome::Closed;
        }
        outcome
    }
}

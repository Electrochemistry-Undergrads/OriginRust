//! A data cell's Insert Variables... (T820): opening its window and writing the chosen value.

use super::ArgosApp;
use crate::dialogs::insert_variable::{InsertVariableDialog, InsertVariableOutcome};
use argos_core::ColumnId;
use argos_core::insert_variable::Entry;
use eframe::egui;

impl ArgosApp {
    pub(super) fn open_insert_variable(&mut self, column: ColumnId, row: usize) {
        match self.doc.project().column(column).map(|c| c.calculated()) {
            Some(None) => self.insert_variable = Some(InsertVariableDialog::new(column, row)),
            Some(Some(reason)) => self.warn(reason),
            None => {}
        }
    }

    pub(super) fn show_insert_variable(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.insert_variable else { return };
        let (column, row) = (d.column, d.row);
        // Escape leaves a cell being edited, and nothing under a question.
        let elsewhere =
            self.pending.is_some() || self.books.values().any(|b| b.editing.is_some() || b.editing_label.is_some());
        match d.show(ctx, self.doc.project(), self.path.as_deref(), elsewhere) {
            InsertVariableOutcome::Open => {}
            InsertVariableOutcome::Closed => self.insert_variable = None,
            InsertVariableOutcome::Gone => {
                self.insert_variable = None;
                self.warn("The cell's column was deleted; Insert Variables was closed");
            }
            InsertVariableOutcome::Insert(entry) => self.insert_variable_into(column, row, &entry),
        }
    }

    /// Writes the entry as the window showed it, as one undo step, and closes the window.
    pub(super) fn insert_variable_into(&mut self, column: ColumnId, row: usize, entry: &Entry) {
        let Some(c) = self.doc.project().column(column) else { return };
        let name = c.short_name.clone();
        let gets_text = c.gets_text_from(&entry.value);
        match self.doc.edit("Insert Variable", |p| p.insert_cell_value(column, row, &entry.value)) {
            Ok(()) => {
                self.insert_variable = None;
                // Worked out from the column as it was.
                self.flash_hint = None;
                let mut said = format!("{} inserted into {name}{}", entry.name, row + 1);
                if gets_text {
                    said.push_str(&format!("; column {name} now also holds text"));
                }
                self.say(said);
            }
            Err(e) => self.warn(e),
        }
    }
}

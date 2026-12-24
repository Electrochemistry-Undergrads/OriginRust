//! Edit > Select... in a workbook (T756): what its window's Select and Hide do.

use super::ArgosApp;
use crate::actions::Action;
use crate::dialogs::select_columns::SelectColumnsOutcome;
use eframe::egui;

impl ArgosApp {
    pub(super) fn show_select_columns(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.select_columns else { return };
        let book = d.book;
        match d.show(ctx, self.doc.project()) {
            SelectColumnsOutcome::Open => {}
            SelectColumnsOutcome::Closed => self.select_columns = None,
            // Nothing found: the sheet and its selection stay as they are.
            SelectColumnsOutcome::Found { columns, .. } if columns.is_empty() => {
                self.warn("No column fits the condition");
            }
            SelectColumnsOutcome::Found { columns, hide: true } => {
                let n = columns.len();
                self.apply(Action::HideColumns(columns), ctx);
                self.say(format!("{n} column(s) hidden"));
            }
            SelectColumnsOutcome::Found { columns, hide: false } => {
                let sheet = self.doc.project().workbook(book).and_then(|b| b.sheets.get(b.active_sheet));
                if let Some(sheet) = sheet {
                    let n = columns.len();
                    self.books.entry(book).or_default().select_columns(sheet, columns);
                    self.say(format!("{n} column(s) selected"));
                }
            }
        }
    }
}

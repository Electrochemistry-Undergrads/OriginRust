//! Row heights set with the mouse (T819).

use super::ArgosApp;
use argos_core::WindowId;
use argos_core::worksheet_row_sizes::RowSizes;

impl ArgosApp {
    /// Stores the heights that a drag or a double click on the border of a row number gave, as one undo step.
    pub(super) fn set_row_sizes(
        &mut self,
        book: WindowId,
        sheet: usize,
        sizes: RowSizes,
        font_sizes: RowSizes,
        label: &str,
    ) {
        if self.doc.project().workbook(book).is_none_or(|b| b.sheets.get(sheet).is_none()) {
            return;
        }
        self.doc.apply(label, |p| {
            if let Some(ws) = p.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)) {
                ws.row_sizes = sizes;
                ws.font_row_sizes = font_sizes;
            }
        });
    }
}

//! The Formula Bar (T448; Origin 2021's Formula Bar): a strip above a workbook's grid naming the current cell and
//! showing its cell formula (`=B1*2`) or its value; Enter writes what was typed as if typed into the cell (a text
//! starting with `=` makes or changes the cell formula). Rules in `argos_core::cell_formula`.

use crate::actions::Action;
use crate::buttons::PushButton as _;
use crate::grid::{BookUi, Sel};
use argos_core::{ColumnId, Document, WindowId};
use eframe::egui;

/// What the bar is editing: the cell, and the text being typed.
#[derive(Default)]
pub struct FormulaBar {
    pub editing: Option<(ColumnId, usize, String)>,
}

/// The current cell of a workbook: the one cell selected, as (column, 0-based row).
pub fn current_cell(doc: &Document, book: WindowId, state: &BookUi) -> Option<(ColumnId, usize)> {
    let Sel::Cells { anchor, end } = &state.sel else { return None };
    if anchor != end {
        return None;
    }
    let b = doc.project().workbook(book)?;
    let column = b.sheet().columns.get(anchor.0)?;
    Some((column.id, anchor.1))
}

/// A block of cells selected (more than one) whose top-left cell holds a cell formula (T633): the top-left cell, the
/// block's last row and its last column.
pub fn formula_block(doc: &Document, book: WindowId, state: &BookUi) -> Option<((ColumnId, usize), usize, ColumnId)> {
    let Sel::Cells { anchor, end } = &state.sel else { return None };
    if anchor == end {
        return None;
    }
    let b = doc.project().workbook(book)?;
    let cols = &b.sheet().columns;
    let (c0, c1) = (anchor.0.min(end.0), anchor.0.max(end.0));
    let (r0, r1) = (anchor.1.min(end.1), anchor.1.max(end.1));
    let first = cols.get(c0)?.id;
    doc.project().cell_formula(first, r0)?;
    Some(((first, r0), r1, cols.get(c1)?.id))
}

/// The text the bar shows for a cell: `=` and its formula, else the cell as the sheet shows it.
pub fn cell_text(doc: &Document, column: ColumnId, row: usize) -> String {
    let p = doc.project();
    match p.cell_formula(column, row) {
        Some(f) => format!("={f}"),
        None => p.column(column).and_then(|c| argos_core::indexed::level_text(c, row)).unwrap_or_default(),
    }
}

pub fn show(
    ui: &mut egui::Ui,
    doc: &Document,
    book: WindowId,
    state: Option<&BookUi>,
    bar: &mut FormulaBar,
    actions: &mut Vec<Action>,
) {
    let cell = state.and_then(|s| current_cell(doc, book, s));
    // The bar follows the current cell; typing in it keeps it until Enter or Esc.
    if bar.editing.as_ref().is_some_and(|(c, r, _)| Some((*c, *r)) != cell) {
        bar.editing = None;
    }
    ui.horizontal(|ui| {
        let name = cell.and_then(|(c, r)| {
            let col = doc.project().column(c)?;
            Some(format!("{}{}", col.short_name, r + 1))
        });
        ui.add_sized([56.0, 18.0], egui::Label::new(name.clone().unwrap_or_default()));
        ui.label("fx");
        let Some((column, row)) = cell else {
            // Fill Block (T633): a block whose top-left cell holds a formula.
            if let Some(((column, row), last_row, last_column)) = state.and_then(|s| formula_block(doc, book, s))
                && ui
                    .push_button("Fill Block")
                    .on_hover_text("Copy the top-left cell's formula to every cell of the selected block")
                    .clicked()
            {
                actions.push(Action::FillFormulaBlock { column, row, last_row, last_column });
            }
            ui.add_enabled(false, egui::TextEdit::singleline(&mut String::new()).desired_width(f32::INFINITY));
            return;
        };
        // Fill Down (T455): the cell's formula copied to the rows below, its relative rows shifted.
        if doc.project().cell_formula(column, row).is_some()
            && ui
                .push_button("Fill Down")
                .on_hover_text("Copy this formula to the rows below, as far as the sheet has data")
                .clicked()
        {
            actions.push(Action::FillFormulaDown { column, row });
        }
        // Fill Right (T630): the cell's formula copied to the cells on its right, its relative columns moved.
        if doc.project().cell_formula(column, row).is_some()
            && ui
                .push_button("Fill Right")
                .on_hover_text("Copy this formula to the cells on its right in this row")
                .clicked()
        {
            actions.push(Action::FillFormulaRight { column, row });
        }
        let (_, _, text) = bar.editing.get_or_insert_with(|| (column, row, cell_text(doc, column, row)));
        let r = ui.add(
            egui::TextEdit::singleline(text)
                .id_salt(("formula_bar", book.0))
                .desired_width(f32::INFINITY)
                .hint_text("a value, or =formula such as =B1*2"),
        );
        if r.lost_focus() {
            if ui.input(|i| i.key_pressed(egui::Key::Enter)) && *text != cell_text(doc, column, row) {
                actions.push(Action::SetCell { column, row, text: text.clone() });
            }
            bar.editing = None;
        }
    });
}

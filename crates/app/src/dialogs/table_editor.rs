//! Graph > New Table (T136), a layout page's New Table... (T823) and a double-click on a table: the cells in a grid of text boxes, with buttons
//! to add or remove the last row or column. OK makes the table (in the active layer) or changes it, one
//! undo step. Rules in `docs/spec/graphing.md`, "Tables".

use crate::buttons::{PushButton as _, push};
use argos_core::WindowId;
use eframe::egui;

pub enum TableOutcome {
    Open,
    Closed,
    /// `opened` are the cells the window was opened with, to tell that `target` still is that table.
    Apply {
        target: TableTarget,
        cells: Vec<Vec<String>>,
        opened: Vec<Vec<String>>,
    },
}

/// The table that is made or changed.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum TableTarget {
    /// A text label of a graph layer; `label` is `None` for a new table.
    Graph { graph: WindowId, layer: usize, label: Option<usize> },
    /// An item of a layout page (T823); `index` is `None` for a new table, which goes to `at` (page
    /// fractions) or waits for a click on the page.
    Layout { layout: WindowId, index: Option<usize>, at: Option<(f64, f64)> },
}

impl TableTarget {
    pub fn is_new(self) -> bool {
        matches!(self, TableTarget::Graph { label: None, .. } | TableTarget::Layout { index: None, .. })
    }
}

pub struct TableEditor {
    pub target: TableTarget,
    pub cells: Vec<Vec<String>>,
    opened: Vec<Vec<String>>,
}

/// The rows and columns of a new table: Origin 2016's New Table defaults, Number of Rows 8 and Number of Columns
/// 5 (measured, T395).
pub const NEW_ROWS: usize = 8;
pub const NEW_COLS: usize = 5;
/// The most rows and columns Origin's New Table offers (its lists run 1 to 9).
pub const MAX_SIZE: usize = 9;

impl TableEditor {
    pub fn new_table(target: TableTarget) -> Self {
        TableEditor { target, cells: vec![vec![String::new(); NEW_COLS]; NEW_ROWS], opened: Vec::new() }
    }

    pub fn edit(target: TableTarget, mut cells: Vec<Vec<String>>) -> Self {
        let cols = cells.iter().map(Vec::len).max().unwrap_or(1).max(1);
        for row in &mut cells {
            row.resize(cols, String::new());
        }
        let opened = cells.clone();
        TableEditor { target, cells, opened }
    }

    fn cols(&self) -> usize {
        self.cells.first().map_or(0, Vec::len)
    }

    pub fn show(&mut self, ctx: &egui::Context) -> TableOutcome {
        let mut open = true;
        let mut outcome = TableOutcome::Open;
        let title = if self.target.is_new() { "New Table" } else { "Table" };
        egui::Window::new(title)
            .id(egui::Id::new("table_editor"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                // A large table scrolls, so that the buttons below stay on the screen.
                let screen = ui.ctx().content_rect().size();
                egui::ScrollArea::both()
                    .max_width((screen.x - 40.0).max(100.0))
                    .max_height((screen.y - 200.0).max(60.0))
                    .show(ui, |ui| {
                        egui::Grid::new("table_editor_grid").num_columns(self.cols()).show(ui, |ui| {
                            for (r, row) in self.cells.iter_mut().enumerate() {
                                for (c, cell) in row.iter_mut().enumerate() {
                                    ui.add(egui::TextEdit::singleline(cell).desired_width(70.0).id(egui::Id::new((
                                        "table_cell",
                                        r,
                                        c,
                                    ))));
                                }
                                ui.end_row();
                            }
                        });
                    });
                ui.horizontal(|ui| {
                    let cols = self.cols();
                    if ui.add_enabled(self.cells.len() < MAX_SIZE, push(egui::Button::new("Add Row"))).clicked() {
                        self.cells.push(vec![String::new(); cols]);
                    }
                    if ui.add_enabled(self.cells.len() > 1, push(egui::Button::new("Remove Row"))).clicked() {
                        self.cells.pop();
                    }
                    if ui.add_enabled(cols < MAX_SIZE, push(egui::Button::new("Add Column"))).clicked() {
                        self.cells.iter_mut().for_each(|r| r.push(String::new()));
                    }
                    if ui.add_enabled(cols > 1, push(egui::Button::new("Remove Column"))).clicked() {
                        self.cells.iter_mut().for_each(|r| {
                            r.pop();
                        });
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        let (cells, opened) = (self.cells.clone(), self.opened.clone());
                        outcome = TableOutcome::Apply { target: self.target, cells, opened };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = TableOutcome::Closed;
                    }
                });
            });
        if !open { TableOutcome::Closed } else { outcome }
    }
}

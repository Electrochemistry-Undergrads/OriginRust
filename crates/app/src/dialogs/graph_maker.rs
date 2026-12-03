//! Plot > Graph Maker... (T640): the active sheet's columns in a table with X, Y, Color and Size boxes, a plot type
//! and Create Graph. The graph is `Project::graph_maker`; rules in `docs/spec/graphing.md`, "Graph Maker".

use eframe::egui;
use sheaf_core::graph_maker::{GraphMakerSpec, KINDS};
use sheaf_core::{ColumnId, Designation, Project, WindowId};

pub enum GraphMakerOutcome {
    Open,
    Closed,
    Create(GraphMakerSpec),
}

pub struct GraphMakerDialog {
    /// The sheet's columns: id, `A(X): long name` and whether they hold numbers.
    columns: Vec<(ColumnId, String, bool)>,
    x: Option<ColumnId>,
    ys: Vec<ColumnId>,
    color: Option<ColumnId>,
    size: Option<ColumnId>,
    /// T641: one plot per category of this column.
    group: Option<ColumnId>,
    /// T642: one panel per category of this column.
    panel: Option<ColumnId>,
    kind: usize,
}

impl GraphMakerDialog {
    /// The window for the active sheet of `book`, its slots filled from the designations (the first X column as X,
    /// the Y columns as Y); `None` for a book without columns.
    pub fn new(project: &Project, book: WindowId) -> Option<Self> {
        let sheet = project.workbook(book)?.sheet();
        if sheet.columns.is_empty() {
            return None;
        }
        let columns: Vec<(ColumnId, String, bool)> = sheet
            .columns
            .iter()
            .map(|c| {
                let long = if c.long_name.is_empty() { String::new() } else { format!(": {}", c.long_name) };
                (c.id, format!("{}({:?}){long}", c.short_name, c.designation), project.numeric(c.id).is_some())
            })
            .collect();
        let x = sheet.columns.iter().find(|c| c.designation == Designation::X).map(|c| c.id);
        let ys = sheet.columns.iter().filter(|c| c.designation == Designation::Y).map(|c| c.id).collect();
        Some(GraphMakerDialog { columns, x, ys, color: None, size: None, group: None, panel: None, kind: 0 })
    }

    /// Sets the slots (tests).
    #[cfg(test)]
    pub fn set_slots(&mut self, x: Option<ColumnId>, ys: Vec<ColumnId>, color: Option<ColumnId>, kind: usize) {
        (self.x, self.ys, self.color, self.kind) = (x, ys, color, kind);
    }

    /// Sets the Group slot (tests).
    #[cfg(test)]
    pub fn set_group(&mut self, group: Option<ColumnId>) {
        self.group = group;
    }

    /// Sets the Panel slot (tests).
    #[cfg(test)]
    pub fn set_panel(&mut self, panel: Option<ColumnId>) {
        self.panel = panel;
    }

    fn spec(&self) -> GraphMakerSpec {
        GraphMakerSpec {
            kind: KINDS[self.kind].0,
            x: self.x,
            ys: self.ys.clone(),
            color: self.color,
            size: self.size,
            group: self.group,
            panel: self.panel,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context) -> GraphMakerOutcome {
        let mut outcome = GraphMakerOutcome::Open;
        let mut open = true;
        egui::Window::new("Graph Maker").open(&mut open).collapsible(false).resizable(false).show(ctx, |ui| {
            ui.label(
                "Put columns into the slots: one X (empty: each Y's own X), one or more Y, and numeric Color and Size.",
            );
            egui::Grid::new("graph_maker_slots").striped(true).show(ui, |ui| {
                for head in ["Column", "X", "Y", "Color", "Size", "Group", "Panel"] {
                    ui.strong(head);
                }
                ui.end_row();
                for (id, name, numeric) in &self.columns {
                    ui.label(name);
                    let mut is_x = self.x == Some(*id);
                    if ui.checkbox(&mut is_x, "").on_hover_text(format!("{name} as X")).changed() {
                        self.x = is_x.then_some(*id);
                    }
                    let mut is_y = self.ys.contains(id);
                    if ui.checkbox(&mut is_y, "").on_hover_text(format!("{name} as Y")).changed() {
                        if is_y {
                            self.ys.push(*id);
                        } else {
                            self.ys.retain(|y| y != id);
                        }
                    }
                    for (slot, what) in [(&mut self.color, "Color"), (&mut self.size, "Size")] {
                        let mut on = *slot == Some(*id);
                        let r = ui
                            .add_enabled(*numeric, egui::Checkbox::without_text(&mut on))
                            .on_hover_text(format!("{name} as {what}"));
                        if r.changed() {
                            *slot = on.then_some(*id);
                        }
                    }
                    // T641: any column (text or numbers) can be the group.
                    let mut is_group = self.group == Some(*id);
                    if ui.checkbox(&mut is_group, "").on_hover_text(format!("{name} as Group")).changed() {
                        self.group = is_group.then_some(*id);
                    }
                    // T642: any column can make the panels.
                    let mut is_panel = self.panel == Some(*id);
                    if ui.checkbox(&mut is_panel, "").on_hover_text(format!("{name} as Panel")).changed() {
                        self.panel = is_panel.then_some(*id);
                    }
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Plot type");
                egui::ComboBox::from_id_salt("graph_maker_kind").selected_text(KINDS[self.kind].1).show_ui(ui, |ui| {
                    for (i, (_, name)) in KINDS.iter().enumerate() {
                        ui.selectable_value(&mut self.kind, i, *name);
                    }
                });
            });
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.ys.is_empty(), egui::Button::new("Create Graph")).clicked() {
                    outcome = GraphMakerOutcome::Create(self.spec());
                }
                if ui.button("Cancel").clicked() {
                    outcome = GraphMakerOutcome::Closed;
                }
            });
        });
        if !open {
            outcome = GraphMakerOutcome::Closed;
        }
        outcome
    }
}

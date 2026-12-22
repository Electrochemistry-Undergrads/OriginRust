//! Plot > Graph Maker... (T640): the active sheet's columns in a table with X, Y, Color and Size boxes, a plot type
//! and Create Graph. The graph is `Project::graph_maker`; rules in `docs/spec/graphing.md`, "Graph Maker".
//!
//! **Preview** (T643): the window draws the graph the slots would make: `Project::graph_maker` on a copy of the
//! project, rendered small through the export path, again only when the slots or the document change.
//!
//! **Dragging** (T644): a row of column chips can be dragged onto the X, Y, Color, Size, Group and Panel drop zones;
//! a drop follows the same rule as the boxes ([`GraphMakerDialog::drop_into`]).

use crate::buttons::{PushButton as _, push};
use argos_core::graph_maker::{GraphMakerSpec, KINDS};
use argos_core::{ColumnId, Designation, Document, Project, WindowId};
use eframe::egui;

/// A slot of the Graph Maker (T644).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    X,
    Y,
    Color,
    Size,
    Group,
    Panel,
}

impl Slot {
    const ALL: [Slot; 6] = [Slot::X, Slot::Y, Slot::Color, Slot::Size, Slot::Group, Slot::Panel];

    fn name(self) -> &'static str {
        match self {
            Slot::X => "X",
            Slot::Y => "Y",
            Slot::Color => "Color",
            Slot::Size => "Size",
            Slot::Group => "Group",
            Slot::Panel => "Panel",
        }
    }
}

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
    /// T643: what the preview shows (slots, document generation and revision, pixels per point) and the picture or
    /// why there is none.
    preview_key: Option<(GraphMakerSpec, u64, u64, u32)>,
    preview: Option<egui::TextureHandle>,
    preview_problem: Option<String>,
    /// T644: why the last drop was refused.
    drop_problem: Option<String>,
}

/// The preview's room in points (T643).
const PREVIEW_W: f64 = 320.0;
const PREVIEW_H: f64 = 220.0;

/// The graph the slots would make, drawn small (T643): on a copy of the project, so nothing is added to it.
fn render_preview(
    project: &Project,
    spec: &GraphMakerSpec,
    pixels_per_point: f32,
) -> Result<argos_plot::Raster, String> {
    if spec.ys.is_empty() {
        return Err("Put a column into Y to see the graph.".to_string());
    }
    let mut copy = project.clone();
    let graph = copy.graph_maker(spec).map_err(|e| e.to_string())?;
    let dpi = 72.0 * f64::from(pixels_per_point);
    let layout = argos_plot::ExportLayout::default();
    let bounds = argos_plot::export_area(&copy, graph, layout, Some(dpi)).map_err(|e| e.to_string())?;
    let ppp = f64::from(pixels_per_point);
    let scale = (PREVIEW_W * ppp / bounds.w).min(PREVIEW_H * ppp / bounds.h).min(1.0);
    if !scale.is_finite() || scale <= 0.0 {
        return Err("The graph is too large for a preview.".to_string());
    }
    let size = argos_plot::ExportSize { ratio: Some(scale), ..argos_plot::ExportSize::default() };
    argos_plot::export_raster(&copy, graph, dpi, size, layout).map_err(|e| e.to_string())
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
        Some(GraphMakerDialog {
            columns,
            x,
            ys,
            color: None,
            size: None,
            group: None,
            panel: None,
            kind: 0,
            preview_key: None,
            preview: None,
            preview_problem: None,
            drop_problem: None,
        })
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

    /// A column dropped onto a slot (T644), as ticking its box: X, Group and Panel take it in place of their column,
    /// Y adds it (once), Color and Size take it when it holds numbers.
    pub fn drop_into(&mut self, slot: Slot, column: ColumnId) -> Result<(), String> {
        let Some((_, name, numeric)) = self.columns.iter().find(|c| c.0 == column) else {
            return Err("that column is not on this sheet".to_string());
        };
        match slot {
            Slot::X => self.x = Some(column),
            Slot::Y => {
                if !self.ys.contains(&column) {
                    self.ys.push(column);
                }
            }
            Slot::Color | Slot::Size if !numeric => {
                return Err(format!("{name} has no numbers for {}", slot.name()));
            }
            Slot::Color => self.color = Some(column),
            Slot::Size => self.size = Some(column),
            Slot::Group => self.group = Some(column),
            Slot::Panel => self.panel = Some(column),
        }
        Ok(())
    }

    /// The columns a slot holds, for its drop zone (T644).
    fn slot_text(&self, slot: Slot) -> String {
        let name = |c: &ColumnId| self.columns.iter().find(|x| x.0 == *c).map_or(String::new(), |x| x.1.clone());
        let names: Vec<String> = match slot {
            Slot::X => self.x.iter().map(name).collect(),
            Slot::Y => self.ys.iter().map(name).collect(),
            Slot::Color => self.color.iter().map(name).collect(),
            Slot::Size => self.size.iter().map(name).collect(),
            Slot::Group => self.group.iter().map(name).collect(),
            Slot::Panel => self.panel.iter().map(name).collect(),
        };
        if names.is_empty() { "(drop a column here)".to_string() } else { names.join(", ") }
    }

    /// The slots the boxes and drops have filled (tests).
    #[cfg(test)]
    pub fn current_spec(&self) -> GraphMakerSpec {
        self.spec()
    }

    /// The chips to drag and the drop zones (T644).
    fn show_drag_and_drop(&mut self, ui: &mut egui::Ui) {
        ui.label("Or drag a column onto a slot:");
        ui.horizontal_wrapped(|ui| {
            for (id, name, _) in &self.columns {
                let source = egui::Id::new(("graph_maker_chip", *id));
                ui.dnd_drag_source(source, *id, |ui| {
                    egui::Frame::group(ui.style()).show(ui, |ui| ui.label(name.as_str()));
                });
            }
        });
        let mut dropped = None;
        egui::Grid::new("graph_maker_zones").num_columns(2).show(ui, |ui| {
            for slot in Slot::ALL {
                ui.strong(slot.name());
                let text = self.slot_text(slot);
                let (_, payload) = ui.dnd_drop_zone::<ColumnId, ()>(egui::Frame::group(ui.style()), |ui| {
                    ui.set_min_width(260.0);
                    ui.label(text);
                });
                if let Some(column) = payload {
                    dropped = Some((slot, *column));
                }
                ui.end_row();
            }
        });
        if let Some((slot, column)) = dropped {
            self.drop_problem = self.drop_into(slot, column).err();
        }
        if let Some(problem) = &self.drop_problem {
            ui.colored_label(egui::Color32::from_rgb(170, 40, 40), problem);
        }
    }

    /// Whether the preview has a picture (tests).
    #[cfg(test)]
    pub fn has_preview(&self) -> bool {
        self.preview.is_some()
    }

    /// The preview's picture, drawn again when the slots or the document changed (T643).
    fn show_preview(&mut self, ui: &mut egui::Ui, doc: &Document) {
        let ppp = ui.ctx().pixels_per_point();
        let key = (self.spec(), doc.generation(), doc.revision(), ppp.to_bits());
        if self.preview_key.as_ref() != Some(&key) {
            self.preview = None;
            self.preview_problem = None;
            match render_preview(doc.project(), &key.0, ppp) {
                Ok(image) => {
                    let image = egui::ColorImage::from_rgba_unmultiplied(
                        [image.width as usize, image.height as usize],
                        &image.rgba,
                    );
                    self.preview =
                        Some(ui.ctx().load_texture("graph-maker-preview", image, egui::TextureOptions::LINEAR));
                }
                Err(e) => self.preview_problem = Some(e),
            }
            self.preview_key = Some(key);
        }
        ui.label("Preview");
        egui::Frame::group(ui.style()).fill(egui::Color32::WHITE).show(ui, |ui| {
            ui.set_min_size(egui::vec2(PREVIEW_W as f32, PREVIEW_H as f32));
            if let Some(texture) = &self.preview {
                let size = texture.size_vec2() / ppp;
                ui.add(egui::Image::new((texture.id(), size)).alt_text("Graph Maker preview"));
            } else if let Some(problem) = &self.preview_problem {
                ui.label(problem);
            }
        });
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &Document) -> GraphMakerOutcome {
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
            ui.separator();
            self.show_drag_and_drop(ui);
            ui.separator();
            self.show_preview(ui, doc);
            ui.horizontal(|ui| {
                if ui.add_enabled(!self.ys.is_empty(), push(egui::Button::new("Create Graph"))).clicked() {
                    outcome = GraphMakerOutcome::Create(self.spec());
                }
                if ui.push_button("Cancel").clicked() {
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

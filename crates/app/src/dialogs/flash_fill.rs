//! Column > Flash Fill... (T430): the rule Flash Fill found for the column from its typed examples, a preview of
//! the first rows, and Fill Values (static texts) or Keep Formula (a column formula that follows its sources).
//! With two or more source columns, a tick for each one says which of them the rule may read. Rules in
//! `argos_core::flash_fill`.

use crate::buttons::PushButton as _;
use argos_core::ColumnId;
use argos_core::flash_fill::FlashFill;
use eframe::egui;

/// Rows the preview shows.
const PREVIEW_ROWS: usize = 8;

pub enum FlashOutcome {
    Open,
    Closed,
    Fill { column: ColumnId, fill: Box<FlashFill> },
    Formula { column: ColumnId, formula: String },
}

pub struct FlashFillDialog {
    pub column: ColumnId,
    pub fill: FlashFill,
    /// The first rows: the source texts and the result.
    pub preview: Vec<(String, String)>,
    /// Every source Flash Fill may read, with its name and whether it is ticked (T430).
    sources: Vec<(ColumnId, String, bool)>,
    /// Why the chosen sources give no rule; the rule and the preview are then not shown.
    error: Option<String>,
}

/// The first rows of `fill`: the source texts beside the result.
fn preview_of(project: &argos_core::Project, fill: &FlashFill) -> Vec<(String, String)> {
    let text = |id: ColumnId, r: usize| {
        project.column(id).and_then(|c| argos_core::indexed::level_text(c, r)).unwrap_or_default()
    };
    fill.values
        .iter()
        .enumerate()
        .take(PREVIEW_ROWS)
        .map(|(r, v)| {
            let from: Vec<String> = fill.sources.iter().map(|&s| text(s, r)).filter(|t| !t.is_empty()).collect();
            (from.join(" | "), v.clone())
        })
        .collect()
}

/// A column's name as the window lists it: `A`, or `A: Long Name` when it has one.
fn column_name(project: &argos_core::Project, id: ColumnId) -> String {
    match project.column(id) {
        Some(c) if !c.long_name.is_empty() => format!("{}: {}", c.short_name, c.long_name),
        Some(c) => c.short_name.clone(),
        None => String::new(),
    }
}

impl FlashFillDialog {
    pub fn new(project: &argos_core::Project, column: ColumnId, fill: FlashFill) -> Self {
        let sources =
            project.flash_fill_sources(column).into_iter().map(|id| (id, column_name(project, id), true)).collect();
        let preview = preview_of(project, &fill);
        FlashFillDialog { column, fill, preview, sources, error: None }
    }

    /// Searches again on the ticked sources (T430). A search without a rule keeps the ticks and says why.
    fn research(&mut self, project: &argos_core::Project) {
        let ticked: Vec<ColumnId> = self.sources.iter().filter(|s| s.2).map(|s| s.0).collect();
        match project.flash_fill_from(self.column, Some(&ticked)) {
            Ok(fill) => {
                self.preview = preview_of(project, &fill);
                self.fill = fill;
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, project: &argos_core::Project) -> FlashOutcome {
        let mut open = true;
        let mut outcome = FlashOutcome::Open;
        egui::Window::new("Flash Fill")
            .id(egui::Id::new("flash_fill"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                if self.sources.len() >= 2 {
                    let mut changed = false;
                    // Many sources scroll in a short list, so the buttons below stay on the screen (T430).
                    egui::ScrollArea::vertical().id_salt("flash_fill_sources").max_height(120.0).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label("Read from");
                            for (_, name, on) in self.sources.iter_mut() {
                                changed |= ui.checkbox(on, name.as_str()).changed();
                            }
                        });
                    });
                    if changed {
                        self.research(project);
                    }
                    ui.separator();
                }
                if let Some(error) = &self.error {
                    ui.colored_label(egui::Color32::LIGHT_RED, error.as_str());
                } else {
                    ui.label(match &self.fill.formula {
                        Some(f) => format!("Rule: {f}"),
                        None => "The rule cannot be written as a formula; Fill Values only.".to_string(),
                    });
                    ui.separator();
                    egui::Grid::new("flash_fill_preview").striped(true).show(ui, |ui| {
                        ui.strong("From");
                        ui.strong("Gives");
                        ui.end_row();
                        for (r, (from, to)) in self.preview.iter().enumerate() {
                            ui.label(from);
                            let example = self.fill.examples.contains(&r);
                            ui.label(if example { format!("{to}  (example)") } else { to.clone() });
                            ui.end_row();
                        }
                    });
                }
                ui.separator();
                let ready = self.error.is_none();
                ui.horizontal(|ui| {
                    if ui.add_enabled_ui(ready, |ui| ui.push_button("Fill Values").clicked()).inner {
                        outcome = FlashOutcome::Fill { column: self.column, fill: Box::new(self.fill.clone()) };
                    }
                    if let Some(f) = &self.fill.formula
                        && ui.add_enabled_ui(ready, |ui| ui.push_button("Keep Formula").clicked()).inner
                    {
                        outcome = FlashOutcome::Formula { column: self.column, formula: f.clone() };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = FlashOutcome::Closed;
                    }
                });
            });
        if !open { FlashOutcome::Closed } else { outcome }
    }
}

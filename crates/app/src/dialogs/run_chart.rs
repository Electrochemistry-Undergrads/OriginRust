//! Plot > Statistics > Run Chart... (T270): the subgroups (a size, or the names of another column of the
//! sheet), the statistic to connect (Mean or Median) and whether the individual values show. OK makes the
//! RunChart workbook and graph (`Project::plot_run_chart`); rules in `docs/spec/graphing.md`, "Run chart".

use crate::buttons::PushButton as _;
use argos_core::runchart::{MAX_SIZE, RunGroups, RunStat};
use argos_core::{ColumnId, Project};
use eframe::egui;

pub enum RunChartOutcome {
    Open,
    Closed,
    Make { column: ColumnId, groups: RunGroups, stat: RunStat, points: bool },
}

pub struct RunChartDialog {
    pub column: ColumnId,
    /// `[Book1]Sheet1!B`-like name of the column for the window.
    pub name: String,
    pub size: usize,
    /// The subgroups are named by `group` (a column of the same sheet) rather than by `size`.
    pub by_column: bool,
    /// The other columns of the sheet, which may name the subgroups, with their names.
    pub others: Vec<(ColumnId, String)>,
    pub group: Option<ColumnId>,
    pub stat: RunStat,
    pub points: bool,
}

impl RunChartDialog {
    pub fn new(project: &Project, column: ColumnId) -> Option<Self> {
        let (book, sheet, col) = project.locate(column)?;
        let others =
            sheet.columns.iter().filter(|c| c.id != column).map(|c| (c.id, c.display_name().to_string())).collect();
        Some(RunChartDialog {
            column,
            name: format!("{}_{}", book.name, col.short_name),
            size: 1,
            by_column: false,
            others,
            group: None,
            stat: RunStat::Mean,
            points: true,
        })
    }

    /// The name of the column `id` in the dialog's list, for the message after OK.
    pub fn group_name(&self, id: ColumnId) -> String {
        self.others.iter().find(|(c, _)| *c == id).map_or_else(String::new, |(_, n)| n.clone())
    }

    pub fn show(&mut self, ctx: &egui::Context) -> RunChartOutcome {
        let mut open = true;
        let mut outcome = RunChartOutcome::Open;
        egui::Window::new("Run Chart")
            .id(egui::Id::new("run_chart"))
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(format!("Input: {}", self.name));
                egui::Grid::new("run_chart_grid").num_columns(2).show(ui, |ui| {
                    ui.radio_value(&mut self.by_column, false, "Subgroup Size");
                    ui.add_enabled_ui(!self.by_column, |ui| {
                        ui.add(egui::DragValue::new(&mut self.size).range(1..=MAX_SIZE).speed(0.1));
                    });
                    ui.end_row();
                    let has_others = !self.others.is_empty();
                    ui.add_enabled_ui(has_others, |ui| ui.radio_value(&mut self.by_column, true, "Subgroup Column"));
                    ui.add_enabled_ui(self.by_column, |ui| {
                        let chosen = self.group.map(|g| self.group_name(g)).unwrap_or_default();
                        egui::ComboBox::from_id_salt("run_chart_group").selected_text(chosen).show_ui(ui, |ui| {
                            for (id, name) in &self.others {
                                ui.selectable_value(&mut self.group, Some(*id), name);
                            }
                        });
                    });
                    ui.end_row();
                    ui.label("Connect");
                    ui.horizontal(|ui| {
                        ui.radio_value(&mut self.stat, RunStat::Mean, "Mean");
                        ui.radio_value(&mut self.stat, RunStat::Median, "Median");
                    });
                    ui.end_row();
                });
                ui.checkbox(&mut self.points, "Show Individual Data Points");
                ui.weak("Origin 2025b's chart; not measured (Origin 2016 has none).");
                ui.horizontal(|ui| {
                    // OK waits for a column when the subgroups are named by one.
                    let ready = !self.by_column || self.group.is_some();
                    if ui.add_enabled_ui(ready, |ui| ui.push_button("OK")).inner.clicked() {
                        let groups = match self.group {
                            Some(g) if self.by_column => RunGroups::Column(g),
                            _ => RunGroups::Size(self.size),
                        };
                        outcome =
                            RunChartOutcome::Make { column: self.column, groups, stat: self.stat, points: self.points };
                    }
                    if ui.push_button("Cancel").clicked() || ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                        outcome = RunChartOutcome::Closed;
                    }
                });
            });
        if !open { RunChartOutcome::Closed } else { outcome }
    }
}

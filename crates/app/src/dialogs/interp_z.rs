//! Analysis > Mathematics > Interpolate Z from XY (T789, Origin's `interp2`): the X, Y and Z columns of the points,
//! the X and Y columns of the places, the method and its settings. OK writes the Z of the surface at each place as a
//! column beside the places' Y, as one undo step; the window stays open with the problem shown when it is refused.
//! The settings are those of the XYZ Gridding window (`xyz_gridding.rs`, `docs/spec/matrices.md`, section 5b).

use super::xyz_gridding::{parsed, text_row};
use crate::buttons::PushButton as _;
use argos_core::analysis::{OutputTarget, Request, RowRange, Tool, xyz_default_columns};
use argos_core::matrix_grid::{Duplicates, GridMethod, GridOptions};
use argos_core::{ColumnId, Document, WindowId, Worksheet};
use eframe::egui;

pub enum Outcome {
    Open,
    Closed,
    /// The column was added.
    Done,
}

pub struct InterpZDialog {
    book: WindowId,
    /// X, Y and Z of the points, then X and Y of the places. The window stays open while the document changes, so
    /// they are known by id.
    columns: [ColumnId; 5],
    method: GridMethod,
    q: String,
    w: String,
    lambda: String,
    radius: String,
    min_points: String,
    duplicates: Duplicates,
    tps_smoothing: String,
    no_extrapolation: bool,
    problem: Option<String>,
}

const AXES: [&str; 5] = ["X of the Points", "Y of the Points", "Z of the Points", "X of the Places", "Y of the Places"];

/// The methods that have a value between the points (Automatic, Regular and Sparse have none).
const METHODS: [GridMethod; 6] = [
    GridMethod::RenkaCline,
    GridMethod::Shepard,
    GridMethod::ThinPlateSpline,
    GridMethod::Kriging,
    GridMethod::WeightedAverage,
    GridMethod::Nearest,
];

/// The five columns the window starts with: the five selected ones, else the sheet's own XYZ columns for the points
/// and its next two columns for the places.
fn starting_columns(sheet: &Worksheet, selected: &[ColumnId]) -> Option<[ColumnId; 5]> {
    if let Ok(five) = <[ColumnId; 5]>::try_from(selected) {
        return Some(five);
    }
    let ids: Vec<ColumnId> = sheet.columns.iter().map(|c| c.id).collect();
    let mut made = [*ids.first()?, *ids.get(1)?, *ids.get(2)?, *ids.get(3)?, *ids.get(4)?];
    if let Some(xyz) = xyz_default_columns(sheet) {
        made[..3].copy_from_slice(&xyz);
    }
    Some(made)
}

impl InterpZDialog {
    /// The window for the active sheet of `book`; `None` when the sheet has fewer than five columns.
    pub fn new(doc: &Document, book: WindowId, selected: &[ColumnId]) -> Option<Self> {
        let b = doc.project().workbook(book)?;
        let columns = starting_columns(b.sheets.get(b.active_sheet)?, selected)?;
        Some(InterpZDialog {
            book,
            columns,
            method: GridMethod::RenkaCline,
            q: String::new(),
            w: String::new(),
            lambda: String::new(),
            radius: String::new(),
            min_points: String::new(),
            duplicates: Duplicates::Mean,
            tps_smoothing: String::new(),
            no_extrapolation: false,
            problem: None,
        })
    }

    /// The settings as the window shows them: a box that is not on screen counts as empty.
    fn options(&self) -> Result<GridOptions, String> {
        let d = GridOptions::default();
        let mut opts = GridOptions { method: self.method, duplicates: self.duplicates, ..d };
        match self.method {
            GridMethod::Shepard => {
                opts.q = parsed(&self.q, "q")?.unwrap_or(d.q);
                opts.w = parsed(&self.w, "w")?.unwrap_or(d.w);
            }
            GridMethod::ThinPlateSpline => {
                opts.tps_smoothing = parsed(&self.tps_smoothing, "Smoothing")?.unwrap_or(d.tps_smoothing);
            }
            GridMethod::Kriging => {
                opts.lambda = parsed(&self.lambda, "Smoothing")?.unwrap_or(d.lambda);
                opts.radius = parsed(&self.radius, "Search Radius")?.unwrap_or(d.radius);
                opts.min_points = parsed(&self.min_points, "Minimum Points")?.unwrap_or(d.min_points);
            }
            GridMethod::WeightedAverage => {
                opts.radius = parsed(&self.radius, "Search Radius")?.unwrap_or(d.radius);
            }
            _ => {}
        }
        opts.no_extrapolation = self.no_extrapolation;
        Ok(opts)
    }

    /// Adds the column; one undo step.
    fn run(&self, doc: &mut Document) -> Result<(), String> {
        let opts = self.options()?;
        let [x, y, z, px, py] = self.columns;
        let request = Request { columns: vec![x, y, z, px, py], rows: RowRange::All, tool: Tool::InterpolateZ(opts) };
        doc.edit(Tool::InterpolateZ(opts).name(), |p| p.analyze_to(&request, &OutputTarget::NextToInput))
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> Outcome {
        // The sheet that holds the columns now.
        let Some((book_name, sheet)) = doc.project().workbook(self.book).and_then(|b| {
            let sheet =
                b.sheets.iter().find(|s| self.columns.iter().all(|id| s.columns.iter().any(|c| c.id == *id)))?;
            Some((b.name.clone(), sheet))
        }) else {
            return Outcome::Closed;
        };
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return Outcome::Closed;
        }
        let names: Vec<(ColumnId, String)> = sheet
            .columns
            .iter()
            .map(|c| match c.long_name.is_empty() {
                true => (c.id, c.short_name.clone()),
                false => (c.id, format!("{}: {}", c.short_name, c.long_name)),
            })
            .collect();
        let sheet_name = format!("{book_name}, {}", sheet.name);
        let (mut open, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("Interpolate Z from XY")
            .id(egui::Id::new("interp_z_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                let mut changed = false;
                egui::Grid::new("interp_z_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Worksheet");
                    ui.label(&sheet_name);
                    ui.end_row();
                    for (k, axis) in AXES.iter().enumerate() {
                        let label = ui.label(*axis);
                        let current = names.iter().find(|n| n.0 == self.columns[k]).map_or("", |n| n.1.as_str());
                        egui::ComboBox::from_id_salt(("interp_z_column", k))
                            .selected_text(current)
                            .show_ui(ui, |ui| {
                                for (id, name) in &names {
                                    changed |= ui.selectable_value(&mut self.columns[k], *id, name).changed();
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        ui.end_row();
                    }
                    let label = ui.label("Interpolation Method");
                    egui::ComboBox::from_id_salt("interp_z_method")
                        .selected_text(self.method.label())
                        .show_ui(ui, |ui| {
                            for m in METHODS {
                                changed |= ui.selectable_value(&mut self.method, m, m.label()).changed();
                            }
                        })
                        .response
                        .labelled_by(label.id);
                    ui.end_row();

                    let d = GridOptions::default();
                    match self.method {
                        GridMethod::Shepard => {
                            changed |= text_row(
                                ui,
                                "Quadratic Interpolant Locality Factor (q)",
                                &mut self.q,
                                &d.q.to_string(),
                            );
                            changed |=
                                text_row(ui, "Weight Function Locality Factor (w)", &mut self.w, &d.w.to_string());
                        }
                        GridMethod::ThinPlateSpline => {
                            changed |= text_row(ui, "Smoothing", &mut self.tps_smoothing, &d.tps_smoothing.to_string());
                        }
                        GridMethod::Kriging => {
                            changed |= text_row(ui, "Smoothing", &mut self.lambda, &d.lambda.to_string());
                            changed |= text_row(ui, "Search Radius", &mut self.radius, &d.radius.to_string());
                            changed |= text_row(ui, "Minimum Points", &mut self.min_points, &d.min_points.to_string());
                        }
                        GridMethod::WeightedAverage => {
                            changed |= text_row(ui, "Search Radius", &mut self.radius, &d.radius.to_string());
                        }
                        _ => {}
                    }
                    // The smoothing spline takes the points as they are.
                    let as_they_are = self.method == GridMethod::ThinPlateSpline
                        && self.tps_smoothing.trim().parse::<f64>() != Ok(0.0);
                    if !as_they_are {
                        let label = ui.label("Replace Duplicates With");
                        egui::ComboBox::from_id_salt("interp_z_duplicates")
                            .selected_text(self.duplicates.label())
                            .show_ui(ui, |ui| {
                                for v in Duplicates::ALL {
                                    changed |= ui.selectable_value(&mut self.duplicates, v, v.label()).changed();
                                }
                            })
                            .response
                            .labelled_by(label.id);
                        ui.end_row();
                    }
                    ui.label("");
                    changed |= ui.checkbox(&mut self.no_extrapolation, "No Extrapolation outside Boundary").changed();
                    ui.end_row();
                });
                if changed {
                    self.problem = None;
                }
                ui.weak(
                    "The Z of the surface through the points, at each place: a column beside the places' Y, one row \
                     per place. A place with a missing X or Y gives an empty cell.",
                );
                if let Some(e) = &self.problem {
                    ui.add(egui::Label::new(egui::RichText::new(e).color(egui::Color32::DARK_RED)).wrap());
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ok = ui.push_button("OK").clicked();
                    cancel = ui.push_button("Cancel").clicked();
                });
            });
        if !open || cancel {
            return Outcome::Closed;
        }
        if ok {
            match self.run(doc) {
                Ok(()) => return Outcome::Done,
                Err(e) => self.problem = Some(e),
            }
        }
        Outcome::Open
    }
}

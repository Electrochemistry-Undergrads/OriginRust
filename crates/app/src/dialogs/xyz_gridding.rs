//! Worksheet > Convert to Matrix > XYZ Gridding (T789, matrices spec 5b): the columns, the method and its
//! parameters. OK makes a new matrix book as one undo step; the window stays open with the problem shown when the
//! gridding is refused.

use crate::buttons::PushButton as _;
use argos_core::analysis::xyz_default_columns;
use argos_core::matrix_grid::{Duplicates, GridMethod, GridOptions, regular_grid_of};
use argos_core::{ColumnId, Designation, Document, WindowId, Worksheet};
use eframe::egui;

pub enum Outcome {
    Open,
    Closed,
    /// The matrix was made, by this method.
    Done(GridMethod),
}

pub struct XyzGriddingDialog {
    book: WindowId,
    /// The X, Y and Z columns. The window stays open while the document changes, so they are known by id.
    columns: [ColumnId; 3],
    method: GridMethod,
    cols: String,
    rows: String,
    q: String,
    w: String,
    lambda: String,
    radius: String,
    min_points: String,
    duplicates: Duplicates,
    /// X minimum, X maximum, Y minimum, Y maximum; empty takes the data's.
    range: [String; 4],
    no_extrapolation: bool,
    problem: Option<String>,
}

const AXES: [&str; 3] = ["X Column", "Y Column", "Z Column"];
const LIMITS: [&str; 4] = ["X Minimum", "X Maximum", "Y Minimum", "Y Maximum"];

/// The X, Y and Z columns the window starts with: the three selected ones (by their designations when they are
/// one each of X, Y and Z, else in the order given), otherwise the sheet's own XYZ columns or its first three,
/// with a single selected column as Z.
fn starting_columns(sheet: &Worksheet, selected: &[ColumnId]) -> Option<[ColumnId; 3]> {
    let kind = |id: ColumnId| sheet.columns.iter().find(|c| c.id == id).map(|c| c.designation);
    if let [a, b, c] = *selected {
        let of = |d: Designation| [a, b, c].into_iter().find(|&id| kind(id) == Some(d));
        return Some(match (of(Designation::X), of(Designation::Y), of(Designation::Z)) {
            (Some(x), Some(y), Some(z)) => [x, y, z],
            _ => [a, b, c],
        });
    }
    let ids: Vec<ColumnId> = sheet.columns.iter().map(|c| c.id).collect();
    let mut made = xyz_default_columns(sheet).or_else(|| Some([*ids.first()?, *ids.get(1)?, *ids.get(2)?]))?;
    if let [z] = *selected {
        made[2] = z;
        for k in 0..2 {
            if made[k] == z {
                made[k] = ids.iter().copied().find(|id| !made.contains(id))?;
            }
        }
    }
    Some(made)
}

/// A named text box in a row of the grid; whether it was typed in.
fn text_row(ui: &mut egui::Ui, name: &str, text: &mut String, hint: &str) -> bool {
    let label = ui.label(name);
    let edit = egui::TextEdit::singleline(text).desired_width(90.0).hint_text(hint);
    let changed = ui.add(edit).labelled_by(label.id).changed();
    ui.end_row();
    changed
}

/// A box that may be left empty.
fn parsed<T: std::str::FromStr>(text: &str, what: &str) -> Result<Option<T>, String> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(None);
    }
    text.parse().map(Some).map_err(|_| format!("{what}: \"{text}\" is not a suitable number"))
}

impl XyzGriddingDialog {
    /// The window for the active sheet of `book`; `None` when the sheet has fewer than three columns.
    pub fn new(doc: &Document, book: WindowId, selected: &[ColumnId]) -> Option<Self> {
        let b = doc.project().workbook(book)?;
        let columns = starting_columns(b.sheets.get(b.active_sheet)?, selected)?;
        Some(XyzGriddingDialog {
            book,
            columns,
            method: GridMethod::Auto,
            cols: String::new(),
            rows: String::new(),
            q: String::new(),
            w: String::new(),
            lambda: String::new(),
            radius: String::new(),
            min_points: String::new(),
            duplicates: Duplicates::Mean,
            range: Default::default(),
            no_extrapolation: false,
            problem: None,
        })
    }

    /// The numbers of the three columns, when they all still hold numbers.
    fn data(&self, doc: &Document) -> Option<[Vec<f64>; 3]> {
        let get = |k: usize| doc.project().numeric(self.columns[k]).map(|v| v.to_vec());
        Some([get(0)?, get(1)?, get(2)?])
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
        let data = self.data(doc);
        let grid = data.as_ref().and_then(|[x, y, z]| regular_grid_of(x, y, z));
        // Automatic lays a regular grid out as it is, so the settings of scattered points do not apply to it.
        let as_is = self.method == GridMethod::Regular || (self.method == GridMethod::Auto && grid.is_some());
        let sized = !as_is;
        let surface = sized && self.method != GridMethod::Sparse;
        let (mut open, mut ok, mut cancel) = (true, false, false);
        egui::Window::new("XYZ Gridding")
            .id(egui::Id::new("xyz_gridding_dialog"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.set_width(440.0);
                let mut changed = false;
                egui::Grid::new("xyz_gridding_grid").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                    ui.label("Worksheet");
                    ui.label(&sheet_name);
                    ui.end_row();
                    for (k, axis) in AXES.iter().enumerate() {
                        let label = ui.label(*axis);
                        let current = names.iter().find(|n| n.0 == self.columns[k]).map_or("", |n| n.1.as_str());
                        egui::ComboBox::from_id_salt(("xyz_gridding_column", k))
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
                    let label = ui.label("Gridding Method");
                    egui::ComboBox::from_id_salt("xyz_gridding_method")
                        .selected_text(self.method.label())
                        .show_ui(ui, |ui| {
                            for m in GridMethod::ALL {
                                changed |= ui.selectable_value(&mut self.method, m, m.label()).changed();
                            }
                        })
                        .response
                        .labelled_by(label.id);
                    ui.end_row();

                    let d = GridOptions::default();
                    if sized {
                        let size = match self.method.default_size() {
                            0 => "data".to_string(),
                            n => n.to_string(),
                        };
                        changed |= text_row(ui, "Columns", &mut self.cols, &size);
                        changed |= text_row(ui, "Rows", &mut self.rows, &size);
                    }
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
                    // The thin plate spline takes the points as they are.
                    if self.method != GridMethod::ThinPlateSpline {
                        let label = ui.label("Replace Duplicates With");
                        egui::ComboBox::from_id_salt("xyz_gridding_duplicates")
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
                    for (k, name) in LIMITS.iter().enumerate() {
                        changed |= text_row(ui, name, &mut self.range[k], "data");
                    }
                    if surface {
                        ui.label("");
                        changed |=
                            ui.checkbox(&mut self.no_extrapolation, "No Extrapolation outside Boundary").changed();
                        ui.end_row();
                    }
                });
                if changed {
                    self.problem = None;
                }
                ui.weak(match (grid, self.method) {
                    (Some((c, r)), GridMethod::Auto) => format!("The points form a regular grid of {c} x {r}."),
                    (None, GridMethod::Auto) => {
                        "The points are not a regular grid: they are gridded by Renka-Cline.".into()
                    }
                    (_, GridMethod::Regular) => "The points must lie on a regular grid.".into(),
                    (_, GridMethod::Sparse) => "A point fills a cell only when it lies exactly on its node.".into(),
                    _ => "The surface is read at the nodes of the matrix, over the range of X and Y.".into(),
                });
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
            match self.run(doc, sized, surface) {
                Ok(method) => return Outcome::Done(method),
                Err(e) => self.problem = Some(e),
            }
        }
        Outcome::Open
    }

    /// The settings as the window shows them: a box that is not on screen counts as empty.
    fn options(&self, data: &[Vec<f64>; 3], sized: bool, surface: bool) -> Result<GridOptions, String> {
        let d = GridOptions::default();
        let mut opts = GridOptions { method: self.method, duplicates: self.duplicates, ..d };
        if sized {
            let size = |text: &str, what: &str| match parsed::<usize>(text, what)? {
                Some(0) => Err(format!("{what} must be at least 1")),
                v => Ok(v.unwrap_or(0)),
            };
            opts.cols = size(&self.cols, "Columns")?;
            opts.rows = size(&self.rows, "Rows")?;
        }
        match self.method {
            GridMethod::Shepard => {
                opts.q = parsed(&self.q, "q")?.unwrap_or(d.q);
                opts.w = parsed(&self.w, "w")?.unwrap_or(d.w);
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
        for (axis, data) in data.iter().take(2).enumerate() {
            let limit = |k: usize| parsed::<f64>(&self.range[k], LIMITS[k]);
            let (from, to) = (limit(2 * axis)?, limit(2 * axis + 1)?);
            if from.is_none() && to.is_none() {
                continue;
            }
            // The limit left empty is the data's own.
            let values = data.iter().copied().filter(|v| v.is_finite());
            let low = values.clone().fold(f64::INFINITY, f64::min);
            let high = values.fold(f64::NEG_INFINITY, f64::max);
            let range = Some((from.unwrap_or(low), to.unwrap_or(high)));
            if axis == 0 {
                opts.x_range = range;
            } else {
                opts.y_range = range;
            }
        }
        opts.no_extrapolation = surface && self.no_extrapolation;
        Ok(opts)
    }

    fn run(&self, doc: &mut Document, sized: bool, surface: bool) -> Result<GridMethod, String> {
        let data = self.data(doc).ok_or("the X, Y and Z columns must hold numbers")?;
        let opts = self.options(&data, sized, surface)?;
        let [x, y, z] = self.columns;
        doc.edit("Convert to Matrix", |p| p.xyz_gridding(x, y, z, &opts))
            .map(|(_, method)| method)
            .map_err(|e| e.to_string())
    }
}

//! The 3D Axis window (T164): Format > Axes > Z Axis..., and X Axis... or Y Axis... on a 3D layer.
//! It sets the title (T164), From, To and Increment of the box's X, Y and Z axes (`Space3dCoords::scales`), each
//! automatic until set, and the view's Turn and Tilt (T172). Origin's 3D axis dialog was not
//! probed; this is Argos's smaller window.

use crate::buttons::PushButton as _;
use argos_core::graph::Space3dScale;
use argos_core::{Document, Project, WindowId};
use eframe::egui;

use super::graph_props::optional_number;

pub enum Outcome {
    Open,
    Closed,
    Done,
}

const NAMES: [&str; 3] = ["X", "Y", "Z"];

pub struct Axis3dDialog {
    graph: WindowId,
    layer: usize,
    /// The axis shown: 0 X, 1 Y, 2 Z.
    pub dim: usize,
    pub scales: [Space3dScale; 3],
    /// The view (T172): turn about Z (azimuth) and tilt towards the viewer (elevation), in degrees.
    pub azimuth: f64,
    pub elevation: f64,
    /// The titles of the axes (T164): `None` shows the column name (Auto), `Some` is the title, empty included.
    pub titles: [Option<String>; 3],
    /// The names the axes show when their title is Auto.
    automatic: [String; 3],
    /// What the box shows now on each axis (From, To, Increment), offered next to Auto.
    shown: [(f64, f64, f64); 3],
    /// An XYY layer's Y axis is its depth: one tick per plot, not set here.
    xyy: bool,
    /// The layer has its own camera (an imported graph): its X and Y titles are the axes' own.
    camera: bool,
    problem: Option<String>,
}

/// Whether the title of axis `dim` shows anywhere (T164): an XYY layer's Y axis names its plots, and with a
/// camera the X axis of an XYY layer takes no title from its axis.
fn title_applies(dim: usize, xyy: bool, camera: bool) -> bool {
    match dim {
        1 => !xyy,
        0 => !(xyy && camera),
        _ => true,
    }
}

/// Why `scales` cannot be used, if they cannot.
pub fn check(scales: &[Space3dScale; 3]) -> Result<(), String> {
    for (s, name) in scales.iter().zip(NAMES) {
        if let (Some(a), Some(b)) = (s.from, s.to)
            && a >= b
        {
            return Err(format!("{name}: From must be less than To"));
        }
        if s.step.is_some_and(|v| v <= 0.0 || !v.is_finite()) {
            return Err(format!("{name}: Increment must be more than 0"));
        }
    }
    Ok(())
}

/// Turn runs from -180 to 180 degrees, Tilt from 0 (seen from the side) to 90 (from above).
pub const AZIMUTH: std::ops::RangeInclusive<f64> = -180.0..=180.0;
pub const ELEVATION: std::ops::RangeInclusive<f64> = 0.0..=90.0;

/// Sets the titles, scales and the view angles of a 3D layer as one undo step.
pub fn set_axes(
    doc: &mut Document,
    graph: WindowId,
    layer: usize,
    titles: [Option<String>; 3],
    scales: [Space3dScale; 3],
    (azimuth, elevation): (f64, f64),
) -> Result<(), String> {
    check(&scales)?;
    if !AZIMUTH.contains(&azimuth) || !ELEVATION.contains(&elevation) {
        return Err("Turn must be from -180 to 180 and Tilt from 0 to 90 degrees".to_string());
    }
    doc.edit("3D Axis", |p| {
        let l = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).ok_or("the layer is gone")?;
        match &mut l.coords {
            argos_core::graph::Coords::Space3d(c) => {
                c.scales = scales;
                c.azimuth_deg = azimuth;
                c.elevation_deg = elevation;
                let [x, y, z] = titles;
                l.x_axis.title = x;
                l.y_axis.title = y;
                l.z_title = z;
                Ok(())
            }
            _ => Err("the layer is not a 3D layer".to_string()),
        }
    })
}

/// Sets only the turn and tilt of a 3D layer's view, as one undo step "Rotate 3D view" (T172, the mouse drag). Nothing
/// is changed, and no step is made, when the view already has these angles.
pub fn set_view(
    doc: &mut Document,
    graph: WindowId,
    layer: usize,
    (azimuth, elevation): (f64, f64),
) -> Result<(), String> {
    if !AZIMUTH.contains(&azimuth) || !ELEVATION.contains(&elevation) {
        return Err("Turn must be from -180 to 180 and Tilt from 0 to 90 degrees".to_string());
    }
    let now = doc.project().graph(graph).and_then(|g| g.layers.get(layer)).and_then(|l| l.coords.space3d());
    if now.is_some_and(|c| (c.azimuth_deg, c.elevation_deg) == (azimuth, elevation)) {
        return Ok(());
    }
    doc.edit("Rotate 3D view", |p| {
        let l = p.graph_mut(graph).and_then(|g| g.layers.get_mut(layer)).ok_or("the layer is gone")?;
        match &mut l.coords {
            argos_core::graph::Coords::Space3d(c) => {
                c.azimuth_deg = azimuth;
                c.elevation_deg = elevation;
                Ok(())
            }
            _ => Err("the layer is not a 3D layer".to_string()),
        }
    })
}

impl Axis3dDialog {
    /// The window on axis `dim` of a 3D layer; `None` when the layer is not 3D.
    pub fn new(project: &Project, graph: WindowId, layer: usize, dim: usize) -> Option<Self> {
        let l = project.graph(graph)?.layers.get(layer)?;
        let c = l.coords.space3d()?;
        let shown = argos_plot::space3d_scales(project, l).unwrap_or([(-1.0, 1.0, 0.5); 3]);
        Some(Axis3dDialog {
            graph,
            layer,
            dim: dim.min(2),
            scales: c.scales,
            azimuth: c.azimuth_deg,
            elevation: c.elevation_deg,
            titles: [l.x_axis.title.clone(), l.y_axis.title.clone(), l.z_title.clone()],
            automatic: argos_plot::space3d_titles(project, l),
            shown,
            xyy: c.xyy,
            camera: c.camera.is_some(),
            problem: None,
        })
    }

    /// Follows a turn made with the mouse on the same layer (T172): the window then shows the new angles, so that
    /// OK or Apply keeps them instead of writing back the ones it opened with.
    pub fn turned_to(&mut self, graph: WindowId, layer: usize, (azimuth, elevation): (f64, f64)) {
        if self.graph == graph && self.layer == layer {
            self.azimuth = azimuth;
            self.elevation = elevation;
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, doc: &mut Document) -> Outcome {
        let alive = doc.project().graph(self.graph).and_then(|g| g.layers.get(self.layer)).is_some();
        if !alive || ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            return Outcome::Closed;
        }
        let mut open = true;
        let mut result = Outcome::Open;
        egui::Window::new("3D Axis")
            .id(egui::Id::new("axis3d_window"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    for (k, name) in NAMES.iter().enumerate() {
                        ui.selectable_value(&mut self.dim, k, format!("{name} Axis"));
                    }
                });
                ui.separator();
                let d = self.dim;
                if title_applies(d, self.xyy, self.camera) {
                    egui::Grid::new("axis3d_title").num_columns(2).show(ui, |ui| {
                        let label = ui.label("Title");
                        ui.horizontal(|ui| {
                            let mut auto = self.titles[d].is_none();
                            if ui.checkbox(&mut auto, "Auto").changed() {
                                self.titles[d] = (!auto).then(|| self.automatic[d].clone());
                            }
                            match &mut self.titles[d] {
                                Some(t) => {
                                    ui.text_edit_singleline(t).labelled_by(label.id);
                                }
                                None => {
                                    let mut shown = self.automatic[d].clone();
                                    ui.add_enabled(false, egui::TextEdit::singleline(&mut shown));
                                }
                            }
                        });
                        ui.end_row();
                    });
                }
                if self.xyy && d == 1 {
                    ui.label("The Y axis of a 3D XYY graph has one tick per plot.");
                } else {
                    let (from, to, step) = self.shown[d];
                    let s = &mut self.scales[d];
                    let speed = ((to - from).abs() / 100.0).max(1e-9);
                    egui::Grid::new("axis3d_grid").num_columns(2).show(ui, |ui| {
                        ui.label("From");
                        optional_number(ui, &mut s.from, Some(from), speed);
                        ui.end_row();
                        ui.label("To");
                        optional_number(ui, &mut s.to, Some(to), speed);
                        ui.end_row();
                        ui.label("Increment");
                        optional_number(ui, &mut s.step, Some(step), speed);
                        ui.end_row();
                    });
                }
                ui.separator();
                egui::Grid::new("axis3d_view").num_columns(2).show(ui, |ui| {
                    let label = ui.label("Turn");
                    ui.add(egui::DragValue::new(&mut self.azimuth).range(AZIMUTH).speed(1.0).suffix("°"))
                        .labelled_by(label.id);
                    ui.end_row();
                    let label = ui.label("Tilt");
                    ui.add(egui::DragValue::new(&mut self.elevation).range(ELEVATION).speed(1.0).suffix("°"))
                        .labelled_by(label.id);
                    ui.end_row();
                });
                ui.weak("Or hold R and drag on the graph.");
                if let Some(e) = &self.problem {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.push_button("OK").clicked() {
                        match set_axes(
                            doc,
                            self.graph,
                            self.layer,
                            self.titles.clone(),
                            self.scales,
                            (self.azimuth, self.elevation),
                        ) {
                            Ok(()) => result = Outcome::Done,
                            Err(e) => self.problem = Some(e),
                        }
                    }
                    if ui.push_button("Apply").clicked() {
                        match set_axes(
                            doc,
                            self.graph,
                            self.layer,
                            self.titles.clone(),
                            self.scales,
                            (self.azimuth, self.elevation),
                        ) {
                            Ok(()) => {
                                self.problem = None;
                                if let Some(l) = doc.project().graph(self.graph).and_then(|g| g.layers.get(self.layer))
                                    && let Some(shown) = argos_plot::space3d_scales(doc.project(), l)
                                {
                                    self.shown = shown;
                                }
                            }
                            Err(e) => self.problem = Some(e),
                        }
                    }
                    if ui.push_button("Cancel").clicked() {
                        result = Outcome::Closed;
                    }
                });
            });
        if !open { Outcome::Closed } else { result }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_shows_unless_its_axis_names_plots_or_is_the_x_of_an_xyy_with_a_camera() {
        assert!(title_applies(0, false, false) && title_applies(1, false, true) && title_applies(2, true, true));
        assert!(title_applies(0, true, false) && title_applies(2, true, false));
        assert!(!title_applies(1, true, false) && !title_applies(1, true, true));
        assert!(!title_applies(0, true, true));
    }

    #[test]
    fn from_must_be_below_to_and_the_increment_positive() {
        let mut s = [Space3dScale::default(); 3];
        assert!(check(&s).is_ok());
        s[2] = Space3dScale { from: Some(5.0), to: Some(1.0), step: None };
        assert_eq!(check(&s).unwrap_err(), "Z: From must be less than To");
        s[2] = Space3dScale { from: None, to: None, step: Some(0.0) };
        assert_eq!(check(&s).unwrap_err(), "Z: Increment must be more than 0");
    }
}

//! Turning a 3D graph with the mouse (T172): hold R over a 3D layer and drag. Left and right turn the
//! view about Z (Turn), up and down tilt it (Tilt), inside the ranges of the 3D Axis window. A frame's
//! width is 180 degrees (Argos's speed, not measured). While the button is down only the outline of the
//! box follows the pointer; the picture is drawn again when it is let go, as one undo step ("Rotate 3D
//! view"). Escape, or a change of the project during the drag, gives the drag up with no step.
//!
//! Only a layer that is 3D and has no imported camera turns; other layers keep their gestures.

use crate::actions::Action;
use crate::dialogs::axis3d::ELEVATION;
use argos_core::graph::{Layer, Space3dCoords};
use argos_core::{Document, Project, WindowId};
use argos_plot::LayerGeometry;
use eframe::egui::{self, Color32, Pos2, Stroke};

/// The key that turns a 3D layer while it is held.
pub const KEY: egui::Key = egui::Key::R;

/// A drag that turns a 3D layer's view: where it began and the angles it shows now.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drag {
    pub layer: usize,
    /// The document revision when the drag began; a change of the project gives the drag up.
    pub revision: u64,
    /// Where the button went down, in UI points.
    pub press: Pos2,
    /// The layer's turn and tilt when the drag began.
    pub start: (f64, f64),
    /// The turn and tilt the outline shows now.
    pub angles: (f64, f64),
}

/// What `update` needs of the graph window it turns.
pub struct View<'a> {
    pub doc: &'a Document,
    pub graph: WindowId,
    pub geometry: &'a [LayerGeometry],
    /// UI points per page point.
    pub fit: f32,
    pub to_page: &'a dyn Fn(Pos2) -> (f64, f64),
    pub to_screen: &'a dyn Fn((f64, f64)) -> Pos2,
}

/// Which layers of a graph are 3D but draw no box (no data to scale it by), with the document revision they were
/// found at. Finding them reads all data of the layers, so it is done only while R is held, once for each revision.
pub type Boxless = Option<(u64, Vec<bool>)>;

fn boxless<'a>(cache: &'a mut Boxless, doc: &Document, graph: WindowId) -> &'a [bool] {
    let revision = doc.revision();
    if cache.as_ref().is_none_or(|(r, _)| *r != revision) {
        let project = doc.project();
        let empty = |l: &Layer| l.coords.space3d().is_some() && argos_plot::space3d_scales(project, l).is_none();
        let layers = project.graph(graph).map_or_else(Vec::new, |g| g.layers.iter().map(empty).collect());
        *cache = Some((revision, layers));
    }
    cache.as_ref().map_or(&[], |(_, layers)| layers)
}

/// The view of the layer `project` shows at `page` if R turns it: the top visible layer under the point, when it is
/// 3D and has no imported camera. A 3D layer without a box (`boxless`) shows nothing to turn, so the layer under it
/// is taken. Its coordinates are returned too.
fn turnable(
    project: &Project,
    graph: WindowId,
    geometry: &[LayerGeometry],
    boxless: &[bool],
    (px, py): (f64, f64),
) -> Option<(usize, Space3dCoords)> {
    let g = project.graph(graph)?;
    let (layer, _) = geometry.iter().enumerate().rev().find(|(i, geo)| {
        let f = &geo.frame;
        g.layers.get(*i).is_some_and(|l| !l.display.hidden)
            && !boxless.get(*i).copied().unwrap_or(false)
            && px >= f.x
            && px <= f.x + f.w
            && py >= f.y
            && py <= f.y + f.h
    })?;
    let c = *g.layers.get(layer)?.coords.space3d()?;
    c.camera.is_none().then_some((layer, c))
}

/// The turn (degrees, kept inside -180..=180) and tilt (kept inside 0..=90) after a drag of `delta` page points
/// from `start`, with a frame `width` page points wide as 180 degrees: right turns the near side to the right, down
/// tilts the view towards the top.
pub fn turned(start: (f64, f64), (dx, dy): (f64, f64), width: f64) -> (f64, f64) {
    let k = 180.0 / width.max(1e-9);
    let azimuth = wrap_turn(start.0 + dx * k);
    let elevation = (start.1 + dy * k).clamp(*ELEVATION.start(), *ELEVATION.end());
    (azimuth, elevation)
}

/// `a` brought into -180..=180 degrees.
fn wrap_turn(a: f64) -> f64 {
    let r = (a + 180.0).rem_euclid(360.0) - 180.0;
    if a > 0.0 && r == -180.0 { 180.0 } else { r }
}

/// The angles as the undo step keeps them: to a tenth of a degree, as the 3D Axis window shows them.
pub fn rounded((azimuth, elevation): (f64, f64)) -> (f64, f64) {
    ((azimuth * 10.0).round() / 10.0, (elevation * 10.0).round() / 10.0)
}

/// Handles the R key and the drag of one frame. Returns whether R turns the view now (the graph then takes no other
/// gesture). `menus_open` is true while a gadget or a menu of the graph is open, or another tool of the graph is in
/// use: a turn does not start then, but a drag that is under way goes on.
pub fn update(
    ui: &egui::Ui,
    response: &egui::Response,
    view: &View,
    menus_open: bool,
    drag: &mut Option<Drag>,
    empty: &mut Boxless,
    actions: &mut Vec<Action>,
) -> bool {
    let doc = view.doc;
    let project = doc.project();
    // R typed into a text field (a floating window's, a panel's, a cell) turns nothing. This asks which widget has the
    // keyboard, not for egui's text-input output: that is still empty here for a window drawn after the graph. A
    // focused button does not count, so R still turns the graph after a click on the toolbar. `menus_open` covers the
    // graph's own gadgets and every other tool of the graph.
    let typing = text_field_has_keyboard(ui.ctx());
    let held = !menus_open && !typing && ui.input(|i| i.key_down(KEY) && i.modifiers.is_none());
    let mut turn_at = |p: Pos2| {
        let boxless = boxless(empty, doc, view.graph);
        turnable(project, view.graph, view.geometry, boxless, (view.to_page)(p))
    };
    let key = held && response.hover_pos().and_then(&mut turn_at).is_some();
    if key || drag.is_some() {
        ui.ctx().set_cursor_icon(if drag.is_some() { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab });
    }
    if let Some(d) = *drag {
        let still = turnable_layer(project, view.graph, d.layer);
        if ui.input(|i| i.key_pressed(egui::Key::Escape)) || doc.revision() != d.revision || still.is_none() {
            *drag = None;
            return key;
        }
        let Some(geo) = view.geometry.get(d.layer) else {
            *drag = None;
            return key;
        };
        // egui ends a drag when any button is let go, not only the primary one, and on Escape. The drag goes on
        // while the primary button is held; a release of the primary button is its end and makes the step.
        let released = response.drag_stopped_by(egui::PointerButton::Primary);
        let alive = response.dragged() || released;
        let angles = match response.interact_pointer_pos() {
            Some(pos) if alive => {
                let delta = (pos - d.press) / view.fit;
                turned(d.start, (f64::from(delta.x), f64::from(delta.y)), geo.frame.w)
            }
            _ => d.angles,
        };
        if let (true, Some(c)) = (response.dragged(), still) {
            paint(ui.painter(), geo, &c, angles, view.to_screen);
        }
        if released {
            let (now, was) = (rounded(angles), rounded(d.start));
            if now != was {
                actions.push(Action::Rotate3d { graph: view.graph, layer: d.layer, azimuth: now.0, elevation: now.1 });
            }
        }
        *drag = response.dragged().then_some(Drag { angles, ..d });
    } else if held && response.drag_started_by(egui::PointerButton::Primary) {
        // The drag is judged by where the button went down: the pointer may have left the layer by the time the drag
        // is recognised.
        let press = ui.input(|i| i.pointer.press_origin());
        let start = press.and_then(turn_at);
        if let (Some(p), Some((layer, c))) = (press, start) {
            let angles = (c.azimuth_deg, c.elevation_deg);
            *drag = Some(Drag { layer, revision: doc.revision(), press: p, start: angles, angles });
        }
    }
    key
}

/// Whether a text field has the keyboard, wherever in the frame it is drawn: only text fields keep a text-edit state.
fn text_field_has_keyboard(ctx: &egui::Context) -> bool {
    ctx.memory(|m| m.focused()).is_some_and(|id| egui::TextEdit::load_state(ctx, id).is_some())
}

/// The coordinates of layer `layer` when it is a visible 3D layer without an imported camera.
fn turnable_layer(project: &Project, graph: WindowId, layer: usize) -> Option<Space3dCoords> {
    let l = project.graph(graph)?.layers.get(layer)?;
    let c = *l.coords.space3d()?;
    (!l.display.hidden && c.camera.is_none()).then_some(c)
}

/// The outline of the box at `angles`, over the picture.
fn paint(
    painter: &egui::Painter,
    geo: &LayerGeometry,
    c: &Space3dCoords,
    angles: (f64, f64),
    to_screen: &dyn Fn((f64, f64)) -> Pos2,
) {
    let turned = Space3dCoords { azimuth_deg: angles.0, elevation_deg: angles.1, ..*c };
    let stroke = Stroke::new(1.0_f32, Color32::from_rgb(0, 90, 200));
    for [a, b] in argos_plot::space3d_box_edges(geo, &turned) {
        painter.line_segment([to_screen(a), to_screen(b)], stroke);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_turns_by_the_frame_width_and_stays_in_range() {
        assert_eq!(turned((40.0, 25.0), (50.0, 10.0), 200.0), (40.0 + 45.0, 25.0 + 9.0));
        assert_eq!(turned((170.0, 25.0), (20.0, 0.0), 200.0).0, -172.0, "170 + 18 wraps past 180");
        assert_eq!(turned((40.0, 25.0), (0.0, 1000.0), 200.0).1, 90.0, "stops at the top");
        assert_eq!(turned((40.0, 25.0), (0.0, -1000.0), 200.0).1, 0.0, "stops at the side");
        assert_eq!(rounded((40.04, 24.96)), (40.0, 25.0));
    }
}

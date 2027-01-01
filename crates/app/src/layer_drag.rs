//! Moving and resizing a graph layer with the mouse (T752, graphing 21.18).
//!
//! Origin's help: a click on the empty part of a layer, or Alt+click anywhere in it, selects the
//! layer and shows eight handles; a drag inside it moves the layer (Shift: along one axis only), a
//! drag of a handle resizes it (Ctrl: the proportions stay).
//!
//! Argos's choices: a click that makes another layer active does only that, so the empty part must
//! be clicked once more to select; objects that can be dragged themselves keep their drag; a layer
//! stays on the page and at least [`MIN_SIDE`] of it wide and high. The new frame is stored by the
//! code of Layer Management, so linked layers follow their parent.

use argos_core::WindowId;
use argos_core::graph::{Frame, Graph};
use argos_plot::hit::Hit;
use argos_plot::scene::ObjectKind;
use argos_plot::{LayerGeometry, Rect};
use eframe::egui::{self, Color32, CursorIcon, Key, PointerButton, Pos2, Rect as ScreenRect, Stroke, Vec2};

use crate::actions::Action;
use crate::page_snap::Snap;

/// The least width and height the mouse gives a layer, as a share of the page: one interval of the
/// layer grid.
const MIN_SIDE: f64 = 0.04;
/// How far from the middle of a handle, in screen points, a press still takes it.
const HANDLE_REACH: f32 = 7.0;
/// A resize along an axis begins when the pointer has gone this far along it, in screen points: a handle
/// dragged straight down does not move its left or right edge.
const JITTER: f64 = 3.0;
/// A drawn frame that differs less than this (page points) from the stored one is the stored one.
const SAME_PT: f64 = 1e-6;

/// Which edges a drag takes, across and down: -1 the left or top one, 1 the right or bottom one, 0
/// neither. (0, 0) moves the layer.
type Grip = (i8, i8);

const HANDLES: [Grip; 8] = [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)];

/// The selected layer of a graph window and the drag of it.
#[derive(Default)]
pub struct State {
    selected: Option<usize>,
    drag: Option<Drag>,
    /// Escape was pressed with the button down: the rest of the gesture does nothing.
    cancelled: bool,
}

#[derive(Clone, Copy)]
struct Drag {
    grip: Grip,
    revision: u64,
    /// The press, in page points.
    press: (f64, f64),
}

impl State {
    /// The layer that shows its handles.
    #[cfg(test)]
    pub fn selected(&self) -> Option<usize> {
        self.selected
    }
}

/// What the graph window shows, for one frame.
pub struct View<'a> {
    pub graph: &'a Graph,
    pub id: WindowId,
    pub revision: u64,
    pub geometry: &'a [LayerGeometry],
    /// The page as drawn, in points.
    pub page: (f64, f64),
    pub active: usize,
    /// The Pointer is on and nothing else has the mouse: no tool, gadget or open menu.
    pub idle: bool,
    pub object_selected: bool,
    pub snap: Option<Snap>,
    pub to_page: &'a dyn Fn(Pos2) -> (f64, f64),
    pub to_screen: &'a dyn Fn((f64, f64)) -> Pos2,
    pub pick: &'a dyn Fn(Pos2) -> Hit,
}

/// What [`show`] did with the mouse, for the graph window's own gestures.
#[derive(Default)]
pub struct Taken {
    /// A drag of the layer began: no object under the pointer moves.
    pub drag: bool,
    /// Alt+click selected this layer: nothing under the pointer is selected.
    pub click: Option<usize>,
}

/// Selects, moves and resizes a layer, and draws its handles.
pub fn show(
    ui: &egui::Ui,
    painter: &egui::Painter,
    response: &egui::Response,
    v: &View,
    state: &mut State,
    actions: &mut Vec<Action>,
) -> Taken {
    let mut taken = Taken::default();
    let (escape, down, modifiers) = ui.input(|i| (i.key_pressed(Key::Escape), i.pointer.primary_down(), i.modifiers));
    let usable = |i: usize| {
        v.graph.layers.get(i).is_some_and(|l| !l.display.hidden)
            && v.geometry.get(i).is_some_and(|_| drawn(v, i).w > 0.0 && drawn(v, i).h > 0.0)
    };
    // The topmost layer whose frame holds a page point.
    let top_at = |at: (f64, f64)| (0..v.graph.layers.len()).rev().find(|&i| usable(i) && inside(drawn(v, i), at));
    let by_icon_only = v.graph.page.style.activate_by_icon_only;
    if !v.idle || v.object_selected || state.selected.is_some_and(|i| !usable(i) || (i != v.active && !by_icon_only)) {
        state.selected = None;
    }
    if state.selected.is_none() || state.drag.is_some_and(|d| d.revision != v.revision) {
        state.drag = None;
    }
    if escape {
        // The first Esc ends a drag, the next one the selection.
        if state.drag.take().is_none() && !down {
            state.selected = None;
        }
        state.cancelled = down;
    }

    if v.idle
        && response.clicked()
        && let Some(pos) = response.interact_pointer_pos()
    {
        let at = (v.to_page)(pos);
        let hit = (v.pick)(pos);
        state.selected = if modifiers.alt {
            taken.click = top_at(at);
            taken.click
        } else {
            matches!(hit, Hit::Layer(i) if i == v.active && usable(i)).then_some(v.active)
        };
    }

    let Some(layer) = state.selected else {
        if !down {
            state.cancelled = false;
        }
        return taken;
    };
    let frame = drawn(v, layer);
    let grip_at = |pos: Pos2| {
        let near = |g: &Grip| (v.to_screen)(handle(frame, *g)).distance(pos) <= HANDLE_REACH;
        HANDLES.into_iter().find(near).or_else(|| {
            // Not on an object with a drag of its own, and not on an inset that lies over the layer.
            let object = matches!((v.pick)(pos), Hit::Object { kind, .. } if draggable(kind));
            let on = top_at((v.to_page)(pos)).filter(|_| !object)?;
            v.graph.same_frame(layer).contains(&on).then_some((0, 0))
        })
    };
    if response.drag_started_by(PointerButton::Primary)
        && !state.cancelled
        && !escape
        && let Some(pos) = ui.input(|i| i.pointer.press_origin())
        && let Some(grip) = grip_at(pos)
    {
        state.drag = Some(Drag { grip, revision: v.revision, press: (v.to_page)(pos) });
        taken.drag = true;
    }
    if !down {
        state.cancelled = false;
    }

    let mut shown = frame;
    let mut grip = None;
    if let Some(d) = state.drag {
        grip = Some(d.grip);
        // A layer that shares its frame with its parent (a right Y layer) takes the parent along.
        let root = v.graph.root_of(layer);
        let target = if v.graph.same_frame(layer).contains(&root) { root } else { layer };
        if let Some(pos) = response.interact_pointer_pos() {
            let at = (v.to_page)(pos);
            shown = dragged(v, target, d.grip, (at.0 - d.press.0, at.1 - d.press.1), modifiers);
        }
        let resize = d.grip != (0, 0);
        if response.drag_stopped_by(PointerButton::Primary) {
            state.drag = None;
            if moved(shown, start(v, target, d.grip)) {
                let frame = stored(v, target, shown);
                actions.push(Action::PlaceLayer { graph: v.id, layer: target, revision: v.revision, frame, resize });
            }
        } else if !down {
            state.drag = None;
        }
        let from = drawn(v, target);
        for i in followers(v, target).filter(|&i| usable(i)) {
            dashed(painter, v, carried(drawn(v, i), from, shown));
        }
        dashed(painter, v, shown);
    } else {
        let r = on_screen(v, frame);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, GREEN), egui::StrokeKind::Middle);
        if let Some(pos) = response.hover_pos() {
            grip = grip_at(pos);
        }
    }
    for g in HANDLES {
        let r = ScreenRect::from_center_size((v.to_screen)(handle(shown, g)), Vec2::splat(8.0));
        painter.rect_filled(r, 0.0, GREEN);
        painter.rect_stroke(r, 0.0, Stroke::new(1.0_f32, Color32::BLACK), egui::StrokeKind::Inside);
    }
    if let Some(g) = grip {
        ui.ctx().set_cursor_icon(match g {
            (0, 0) => CursorIcon::Move,
            (0, _) => CursorIcon::ResizeVertical,
            (_, 0) => CursorIcon::ResizeHorizontal,
            (x, y) if x == y => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        });
    }
    taken
}

/// The green of the handles of a drawn object.
const GREEN: Color32 = Color32::from_rgb(0, 170, 0);

/// The objects a drag moves on their own.
fn draggable(kind: ObjectKind) -> bool {
    matches!(
        kind,
        ObjectKind::Label(_)
            | ObjectKind::Shape(_)
            | ObjectKind::Legend
            | ObjectKind::XTitle
            | ObjectKind::YTitle
            | ObjectKind::StraightLine(_)
            | ObjectKind::Scale(_)
            | ObjectKind::TrendlineLabel { .. }
            | ObjectKind::Slope(_)
    )
}

/// The frame of a layer as it is drawn, in page points. The front frame of a waterfall is smaller
/// than the layer, and the clip of a circle or a triangle is larger.
fn drawn(v: &View, layer: usize) -> Rect {
    let g = &v.geometry[layer];
    let round = v.graph.layers.get(layer).is_some_and(|l| l.coords.polar().is_some() || l.coords.ternary().is_some());
    if round { g.frame } else { g.clip }
}

/// The layers linked to `layer`: they move and grow with it.
fn followers<'a>(v: &'a View, layer: usize) -> impl Iterator<Item = usize> + 'a {
    (0..v.graph.layers.len()).filter(move |&i| v.graph.frame_parent(i) == Some(layer))
}

/// The frame a drag begins with. The page keeps room for the tick labels, so a layer near its edge can
/// be drawn smaller than it is; a move keeps the real size, a resize goes on from what is seen.
fn start(v: &View, layer: usize, grip: Grip) -> Rect {
    let seen = drawn(v, layer);
    if v.graph.frame_parent(layer).is_some() {
        return seen;
    }
    let f = v.graph.layers[layer].frame;
    let real = Rect { x: f.left * v.page.0, y: f.top * v.page.1, w: f.width * v.page.0, h: f.height * v.page.1 };
    if !moved(seen, real) {
        real
    } else if grip == (0, 0) && v.graph.layers[layer].xy_ratio.is_none() {
        Rect { w: real.w, h: real.h, ..seen }
    } else {
        seen
    }
}

/// `frame` (page points) in the page fractions that Layer Management stores.
fn stored(v: &View, layer: usize, frame: Rect) -> Frame {
    let share =
        |r: Rect| Frame { left: r.x / v.page.0, top: r.y / v.page.1, width: r.w / v.page.0, height: r.h / v.page.1 };
    match v.graph.frame_parent(layer) {
        Some(p) => share(frame).relative_to(share(drawn(v, p))).within(v.graph.page_frame(p)),
        None => share(frame),
    }
}

/// Where a drag by `delta` page points puts `layer`.
fn dragged(v: &View, layer: usize, grip: Grip, delta: (f64, f64), keys: egui::Modifiers) -> Rect {
    let from = start(v, layer, grip);
    if delta == (0.0, 0.0) {
        return from;
    }
    // The box round the layer and the layers that are seen to follow it stays on the page.
    let seen = drawn(v, layer);
    let shown = followers(v, layer).filter(|&i| !v.graph.layers[i].display.hidden);
    let all = shown.map(|i| carried(drawn(v, i), seen, from)).fold(from, union);
    let across = Side { at: from.x, len: from.w, low: all.x, high: all.x + all.w, page: v.page.0 };
    let down = Side { at: from.y, len: from.h, low: all.y, high: all.y + all.h, page: v.page.1 };
    let line = |vertical: bool| move |at: f64, range: (f64, f64)| v.snap?.line(vertical, at, range);
    if grip == (0, 0) {
        let only_x = keys.shift && delta.0.abs() >= delta.1.abs();
        let only_y = keys.shift && !only_x;
        return Rect {
            x: if only_y { from.x } else { across.shifted(delta.0, &line(true)) },
            y: if only_x { from.y } else { down.shifted(delta.1, &line(false)) },
            ..from
        };
    }
    let zoom = f64::from((v.to_screen)((1.0, 0.0)).x - (v.to_screen)((0.0, 0.0)).x);
    let real = |by: f64| if (by * zoom).abs() < JITTER { 0.0 } else { by };
    let delta = (real(delta.0), real(delta.1));
    let (mut kx, mut ky) = (across.factor(grip.0, delta.0, &line(true)), down.factor(grip.1, delta.1, &line(false)));
    if keys.command || keys.ctrl || v.graph.layers[layer].xy_ratio.is_some() {
        let k = if grip.1 == 0 || (grip.0 != 0 && (kx - 1.0).abs() >= (ky - 1.0).abs()) { kx } else { ky };
        let (a, b) = (across.factors(grip.0), down.factors(grip.1));
        let k = k.min(a.1.min(b.1)).max(a.0.max(b.0));
        (kx, ky) = (k, k);
    }
    let ((x, w), (y, h)) = (across.scaled(grip.0, kx), down.scaled(grip.1, ky));
    Rect { x, y, w, h }
}

/// A frame along one side of the page: its start and length, and the ends of the box round it and the
/// layers that follow it.
#[derive(Clone, Copy)]
struct Side {
    at: f64,
    len: f64,
    low: f64,
    high: f64,
    page: f64,
}

/// The grid line for a position within a range, if a grid is on.
type Line<'a> = &'a dyn Fn(f64, (f64, f64)) -> Option<f64>;

impl Side {
    /// The start of the frame moved by `by`: the box stays on the page, or no further off it than it was.
    fn shifted(self, by: f64, line: Line) -> f64 {
        let (a, b) = (self.at - self.low, self.at + self.page - self.high);
        let range = (a.min(b).min(self.at), a.max(b).max(self.at));
        let to = (self.at + by).clamp(range.0, range.1);
        line(to, range).unwrap_or(to)
    }

    /// The edge a resize moves and the one that stays. Without a dragged edge the start stays.
    fn edges(self, grip: i8) -> (f64, f64) {
        let end = self.at + self.len;
        if grip < 0 { (self.at, end) } else { (end, self.at) }
    }

    /// The least and the greatest factor a resize may scale by.
    fn factors(self, grip: i8) -> (f64, f64) {
        let fixed = self.edges(grip).1;
        let room = |p: f64| if p > fixed { (self.page - fixed) / (p - fixed) } else { fixed / (fixed - p) };
        let ends = [self.low, self.high].into_iter().filter(|p| (p - fixed).abs() > SAME_PT);
        (1.0_f64.min(MIN_SIDE * self.page / self.len), ends.map(room).fold(f64::INFINITY, f64::min).max(1.0))
    }

    /// The factor by which dragging an edge by `by` scales the frame.
    fn factor(self, grip: i8, by: f64, line: Line) -> f64 {
        if grip == 0 || by == 0.0 {
            return 1.0;
        }
        let (edge, fixed) = self.edges(grip);
        let (least, most) = self.factors(grip);
        let (a, b) = (fixed + least * (edge - fixed), fixed + most * (edge - fixed));
        let range = (a.min(b), a.max(b));
        let to = (edge + by).clamp(range.0, range.1);
        (line(to, range).unwrap_or(to) - fixed) / (edge - fixed)
    }

    /// The start and length of the frame scaled about the edge that stays.
    fn scaled(self, grip: i8, k: f64) -> (f64, f64) {
        if k == 1.0 {
            return (self.at, self.len);
        }
        let (edge, fixed) = self.edges(grip);
        let to = fixed + k * (edge - fixed);
        (to.min(fixed), (to - fixed).abs())
    }
}

fn handle(f: Rect, (gx, gy): Grip) -> (f64, f64) {
    (f.x + f.w * f64::from(gx + 1) / 2.0, f.y + f.h * f64::from(gy + 1) / 2.0)
}

fn inside(f: Rect, (x, y): (f64, f64)) -> bool {
    x >= f.x && x <= f.x + f.w && y >= f.y && y <= f.y + f.h
}

fn moved(a: Rect, b: Rect) -> bool {
    [a.x - b.x, a.y - b.y, a.w - b.w, a.h - b.h].iter().any(|d| d.abs() > SAME_PT)
}

fn union(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, w: (a.x + a.w).max(b.x + b.w) - x, h: (a.y + a.h).max(b.y + b.h) - y }
}

/// `r`, a frame that follows `from`, after `from` became `to`.
fn carried(r: Rect, from: Rect, to: Rect) -> Rect {
    let (kx, ky) = (to.w / from.w, to.h / from.h);
    Rect { x: to.x + (r.x - from.x) * kx, y: to.y + (r.y - from.y) * ky, w: r.w * kx, h: r.h * ky }
}

fn on_screen(v: &View, f: Rect) -> ScreenRect {
    ScreenRect::from_two_pos((v.to_screen)((f.x, f.y)), (v.to_screen)((f.x + f.w, f.y + f.h)))
}

fn dashed(painter: &egui::Painter, v: &View, f: Rect) {
    let r = on_screen(v, f);
    let path = [r.left_top(), r.right_top(), r.right_bottom(), r.left_bottom(), r.left_top()];
    painter.extend(egui::Shape::dashed_line(&path, Stroke::new(1.0_f32, Color32::from_rgb(0, 90, 200)), 5.0, 4.0));
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Line = &|_, _| None;

    fn side(at: f64, len: f64) -> Side {
        Side { at, len, low: at, high: at + len, page: 100.0 }
    }

    #[test]
    fn a_move_stops_at_the_page_and_a_frame_already_outside_can_only_come_back() {
        assert_eq!(side(20.0, 50.0).shifted(-90.0, FREE), 0.0);
        assert_eq!(side(20.0, 50.0).shifted(90.0, FREE), 50.0);
        let out = side(-30.0, 50.0);
        assert_eq!(out.shifted(-5.0, FREE), -30.0);
        assert_eq!(out.shifted(5.0, FREE), -25.0);
        // a follower that reaches further right stops the move earlier
        assert_eq!(Side { high: 90.0, ..side(20.0, 50.0) }.shifted(90.0, FREE), 30.0);
    }

    #[test]
    fn a_resize_keeps_the_other_edge_and_a_least_size() {
        let s = side(20.0, 50.0);
        assert_eq!(s.scaled(1, s.factor(1, 10.0, FREE)), (20.0, 60.0));
        let (at, len) = s.scaled(-1, s.factor(-1, 200.0, FREE));
        assert!((at - 66.0).abs() < 1e-9 && (len - 4.0).abs() < 1e-9, "{at} {len}");
        let (at, len) = s.scaled(-1, s.factor(-1, -200.0, FREE));
        assert!(at.abs() < 1e-9 && (len - 70.0).abs() < 1e-9, "{at} {len}");
    }

    #[test]
    fn a_follower_past_the_edge_of_its_parent_limits_the_growth() {
        // it ends at 1.5 times the parent's length: the parent may grow until that is at the page edge
        let s = Side { high: 95.0, ..side(20.0, 50.0) };
        let (at, len) = s.scaled(1, s.factor(1, 100.0, FREE));
        assert!((at + 1.5 * len - 100.0).abs() < 1e-9, "{at} {len}");
    }
}

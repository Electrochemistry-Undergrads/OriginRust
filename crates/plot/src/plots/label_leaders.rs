//! Straight connectors to the existing data-label boxes (graphing 18).

use super::{label_box_corners, line_stroke};
use crate::Rect;
use crate::scene::{Item, TextItem, line_to, move_to};
use argos_core::graph::{DataLabels, LineStyle};

type Point = (f64, f64);

pub(super) fn draw(out: &mut Vec<Item>, text: &TextItem, width: f64, labels: &DataLabels, point: Point, frame: Rect) {
    let leader = &labels.leader;
    if !leader.enabled
        || !leader.threshold_percent.is_finite()
        || leader.threshold_percent < 0.0
        || !leader.width_pt.is_finite()
        || leader.width_pt <= 0.0
        || !point.0.is_finite()
        || !point.1.is_finite()
        || !frame.w.is_finite()
        || !frame.h.is_finite()
        || frame.w <= 0.0
        || frame.h <= 0.0
    {
        return;
    }
    let framed = !labels.frame.is_none();
    let margin = if framed && labels.margin_percent.is_finite() {
        text.size * (4.0 / 3.0) * labels.margin_percent.clamp(0.0, 500.0) / 100.0
    } else {
        0.0
    };
    let pad_x = if framed {
        margin
    } else if labels.white_out {
        0.05 * text.size
    } else {
        0.0
    };
    let Some(mut corners) = label_box_corners(text, width, pad_x, margin) else { return };
    if framed {
        // Frames remain parallel to the page around rotated labels, as draw_label_frame does.
        let left = corners.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
        let right = corners.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
        let top = corners.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
        let bottom = corners.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
        corners = [(left, top), (right, top), (right, bottom), (left, bottom)];
    }
    let Some(end) = contact(point, corners) else { return };
    let distance = (end.0 - point.0).hypot(end.1 - point.1);
    let critical = leader.threshold_percent * 0.01 * (frame.w * 0.5 + frame.h * 0.5);
    if !distance.is_finite() || !critical.is_finite() || distance <= critical {
        return;
    }
    let color = leader.color.unwrap_or(labels.font.color);
    let style = LineStyle { dash: leader.dash, ..LineStyle::solid(color, leader.width_pt) };
    let mut d = String::new();
    move_to(&mut d, point.0, point.1);
    line_to(&mut d, end.0, end.1);
    out.push(Item::Path { d, fill: None, stroke: Some(line_stroke(&style)) });
}

/// Closest point on a convex text box; a point in or on the box needs no connector.
fn contact(point: Point, corners: [Point; 4]) -> Option<Point> {
    let mut positive = false;
    let mut negative = false;
    let mut closest = None;
    let mut best = f64::INFINITY;
    for index in 0..4 {
        let a = corners[index];
        let b = corners[(index + 1) % 4];
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let cross = dx * (point.1 - a.1) - dy * (point.0 - a.0);
        if !cross.is_finite() {
            return None;
        }
        positive |= cross > 1e-9;
        negative |= cross < -1e-9;
        let squared = dx * dx + dy * dy;
        if !(squared.is_finite() && squared > 0.0) {
            continue;
        }
        let t = (((point.0 - a.0) * dx + (point.1 - a.1) * dy) / squared).clamp(0.0, 1.0);
        let at = (a.0 + t * dx, a.1 + t * dy);
        let distance = (at.0 - point.0).hypot(at.1 - point.1);
        if distance < best {
            best = distance;
            closest = Some(at);
        }
    }
    (positive && negative).then_some(closest).flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FixedMetrics;
    use crate::scene::Scene;
    use argos_core::graph::{Dash, LabelFrame, LabelPosition};
    use argos_core::template::Template;
    use argos_core::{Color, ColumnData, Designation, Project, WindowId};

    fn color() -> Color {
        Color::rgb(177, 0, 177)
    }

    fn project() -> (Project, WindowId) {
        let mut p = Project::new();
        let book = p.add_workbook("Leaders");
        let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 1.0])).unwrap();
        let id = p.add_graph(Template::Scatter);
        p.add_plot_xy(id, 0, Some(x), y, None).unwrap();
        let layer = &mut p.graph_mut(id).unwrap().layers[0];
        layer.legend.visible = false;
        layer.x_axis.min = Some(0.0);
        layer.x_axis.max = Some(4.0);
        layer.y_axis.min = Some(0.0);
        layer.y_axis.max = Some(4.0);
        let labels = &mut layer.plots[0].decor.labels;
        labels.enable = true;
        labels.font.size_pt = 30.0;
        labels.dx_pt = 16.0;
        labels.dy_pt = 12.0;
        labels.leader.enabled = true;
        labels.leader.threshold_percent = 0.0;
        labels.leader.color = Some(color());
        (p, id)
    }

    fn labels(p: &mut Project, id: WindowId) -> &mut DataLabels {
        &mut p.graph_mut(id).unwrap().layers[0].plots[0].decor.labels
    }

    fn scene(p: &Project, id: WindowId) -> Scene {
        crate::layout::build_scene(p, id, &FixedMetrics).unwrap()
    }

    fn leaders(scene: &Scene, color: Color) -> Vec<&Item> {
        scene.layers[0]
            .plots
            .iter()
            .filter(|item| matches!(item, Item::Path { stroke: Some(stroke), fill: None, .. } if stroke.color == color))
            .collect()
    }

    #[test]
    fn contact_uses_the_nearest_edge_and_omits_contained_points() {
        let corners = [(20.0, 10.0), (40.0, 10.0), (40.0, 30.0), (20.0, 30.0)];
        assert_eq!(contact((0.0, 20.0), corners), Some((20.0, 20.0)));
        assert_eq!(contact((50.0, 40.0), corners), Some((40.0, 30.0)));
        assert_eq!(contact((30.0, 20.0), corners), None);
        assert_eq!(contact((20.0, 20.0), corners), None);
    }

    #[test]
    fn native_threshold_controls_add_at_zero_and_two_percent_and_hide_at_ten() {
        // The verified 2016 format-file controls use three points, 30 pt labels and
        // offsets corresponding to 16/12 page points. Zero and two draw; ten hides.
        let (mut p, id) = project();
        for (threshold, expected) in [(0.0, 3), (2.0, 3), (10.0, 0)] {
            labels(&mut p, id).leader.threshold_percent = threshold;
            let before = p.clone();
            assert_eq!(leaders(&scene(&p, id), color()).len(), expected);
            assert_eq!(p, before, "rendering never edits the source or saved placement");
        }
        labels(&mut p, id).leader.enabled = false;
        assert!(leaders(&scene(&p, id), color()).is_empty());
    }

    #[test]
    fn automatic_colour_tracks_the_label_font_and_manual_style_is_preserved() {
        let (mut p, id) = project();
        let l = labels(&mut p, id);
        l.leader.color = None;
        l.font.color = color();
        l.leader.width_pt = 1.5;
        l.leader.dash = Dash::DashDot;
        let s = scene(&p, id);
        assert_eq!(leaders(&s, color()).len(), 3);
        for item in leaders(&s, color()) {
            let Item::Path { stroke: Some(stroke), .. } = item else { unreachable!() };
            assert_eq!(stroke.width, 1.5);
            assert!(!stroke.dash.is_empty());
        }
        let green = Color::rgb(0, 128, 0);
        labels(&mut p, id).font.color = green;
        let s = scene(&p, id);
        assert!(leaders(&s, color()).is_empty());
        assert_eq!(leaders(&s, green).len(), 3);
        labels(&mut p, id).leader.color = Some(color());
        assert_eq!(leaders(&scene(&p, id), color()).len(), 3);
    }

    #[test]
    fn rows_disabled_labels_and_invalid_styles_do_not_emit_connectors() {
        let (mut p, id) = project();
        labels(&mut p, id).only_rows = "2".into();
        assert_eq!(leaders(&scene(&p, id), color()).len(), 1);
        labels(&mut p, id).only_rows = "99".into();
        assert!(leaders(&scene(&p, id), color()).is_empty());
        labels(&mut p, id).only_rows.clear();
        labels(&mut p, id).enable = false;
        assert!(leaders(&scene(&p, id), color()).is_empty());
        labels(&mut p, id).enable = true;
        for threshold in [-1.0, f64::NAN, f64::INFINITY] {
            labels(&mut p, id).leader.threshold_percent = threshold;
            assert!(leaders(&scene(&p, id), color()).is_empty());
        }
        labels(&mut p, id).leader.threshold_percent = 0.0;
        labels(&mut p, id).leader.width_pt = 0.0;
        assert!(leaders(&scene(&p, id), color()).is_empty());
    }

    #[test]
    fn rotated_framed_labels_keep_connectors_below_their_frames_and_text() {
        let (mut p, id) = project();
        let l = labels(&mut p, id);
        l.only_rows = "2".into();
        l.dx_pt = 80.0;
        l.dy_pt = 60.0;
        l.rotate_deg = 45.0;
        l.frame = LabelFrame::Box;
        l.margin_percent = 20.0;
        l.white_out = true;
        let s = scene(&p, id);
        let items = &s.layers[0].plots;
        let connector = items
            .iter()
            .position(|item| matches!(item, Item::Path { stroke: Some(stroke), .. } if stroke.color == color()))
            .unwrap();
        let frame = items.iter().position(|item| matches!(item, Item::Rect { .. })).unwrap();
        let text = items.iter().position(|item| matches!(item, Item::Text(_))).unwrap();
        assert!(connector < frame && frame < text);
        assert_eq!(leaders(&s, color()).len(), 1);
        let l = labels(&mut p, id);
        l.frame = LabelFrame::None;
        l.white_out = false;
        l.position = LabelPosition::Center;
        l.dx_pt = 0.0;
        l.dy_pt = 0.0;
        l.rotate_deg = 0.0;
        assert!(leaders(&scene(&p, id), color()).is_empty(), "a label covering its point needs no leader");
    }
}

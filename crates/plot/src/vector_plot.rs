//! Vector XYAM and Vector XYXY plots (T107, graphing spec "Vector plots"): an arrow per row. XYAM
//! anchors a point of the arrow at (X, Y) and runs `magnitude x multiplier` at the row's angle,
//! in page points or real-world data coordinates.
//! XYXY runs from (X, Y) to the row's end point, whose X and Y count for the axis ranges.

use crate::data::PlotData;
use crate::scene::{self, Item, Stroke};
use crate::{LayerGeometry, plots::line_stroke};
use argos_core::Project;
use argos_core::graph::LineStyle;
use argos_core::vector::{VectorPosition, VectorSpec};

type Point = (f64, f64);

/// The per-row data of a vector plot.
#[derive(Clone, Debug, PartialEq)]
pub enum VectorRows {
    /// Displacement of each row, with +Y up. The spec selects page points or data units.
    Am(Vec<Point>),
    /// The end point of each row, in data units.
    Xy(Vec<Point>),
}

pub(crate) struct VectorData {
    pub spec: VectorSpec,
    pub rows: VectorRows,
}

impl VectorData {
    /// The rows' data, read from the spec's columns.
    pub(crate) fn new(project: &Project, spec: VectorSpec, xyam: bool, rows: usize) -> VectorData {
        let col = |id| project.numeric(id).unwrap_or_default();
        let (a, b) = (col(spec.a), col(spec.b));
        let at = |v: &[f64], i: usize| v.get(i).copied().unwrap_or(f64::NAN);
        let rows = if xyam {
            VectorRows::Am(
                (0..rows)
                    .map(|i| {
                        let angle = spec.xyam_angle(at(a, i));
                        let length = at(b, i) * spec.multiplier;
                        (length * angle.cos(), length * angle.sin())
                    })
                    .collect(),
            )
        } else {
            VectorRows::Xy((0..rows).map(|i| (at(a, i), at(b, i))).collect())
        };
        VectorData { spec, rows }
    }

    /// XYXY: the end points, for the axis ranges.
    pub(crate) fn ends(&self) -> &[(f64, f64)] {
        match &self.rows {
            VectorRows::Xy(e) => e,
            VectorRows::Am(_) => &[],
        }
    }

    /// Whether the row has both numbers of its arrow: XYAM's angle and magnitude, XYXY's end X and Y.
    pub(crate) fn complete(&self, row: usize) -> bool {
        let (VectorRows::Am(values) | VectorRows::Xy(values)) = &self.rows;
        values.get(row).is_some_and(|(a, b)| a.is_finite() && b.is_finite())
    }

    /// Data-space XYAM endpoints with the same placement offsets used for the row's X and Y.
    pub(crate) fn world_endpoints(&self, pd: &PlotData, row: usize) -> Option<[Point; 2]> {
        let VectorRows::Am(deltas) = &self.rows else { return None };
        if !self.spec.real_world_space {
            return None;
        }
        let anchor = (pd.source_x_at(row), pd.source_y_at(row));
        let ends = anchored_endpoints(self.spec.position, anchor, *deltas.get(row)?);
        Some(ends.map(|(x, y)| (pd.display_x(x), pd.display_y(y))))
    }
}

/// The endpoints in the coordinate system of the anchor and displacement.
fn anchored_endpoints(position: VectorPosition, (x, y): Point, (dx, dy): Point) -> [Point; 2] {
    match position {
        VectorPosition::Tail => [(x, y), (x + dx, y + dy)],
        VectorPosition::Midpoint => [(x - dx / 2.0, y - dy / 2.0), (x + dx / 2.0, y + dy / 2.0)],
        VectorPosition::Head => [(x - dx, y - dy), (x, y)],
    }
}

/// The arrows of a vector plot.
pub(crate) fn draw_vectors(out: &mut Vec<Item>, pd: &PlotData, geom: &LayerGeometry) {
    let Some(v) = &pd.vector else { return };
    let stroke = line_stroke(&pd.plot.line);
    let spread = (v.spec.head_angle_deg / 2.0).to_radians().tan();
    for i in pd.rows() {
        let [start, end] = match &v.rows {
            VectorRows::Am(_) if v.spec.real_world_space => {
                let Some(ends) = v.world_endpoints(pd, i) else { continue };
                ends.map(|(x, y)| geom.data_to_page(x, y))
            }
            VectorRows::Am(r) => {
                let Some(&(dx, dy)) = r.get(i) else { continue };
                let anchor = geom.data_to_page(pd.x_at(i), pd.y_at(i));
                anchored_endpoints(v.spec.position, anchor, (dx, -dy))
            }
            VectorRows::Xy(e) => {
                let Some(&(ex, ey)) = e.get(i) else { continue };
                [geom.data_to_page(pd.x_at(i), pd.y_at(i)), geom.data_to_page(ex, ey)]
            }
        };
        draw_arrow(out, start, end, &stroke, v.spec.head_pt, spread, v.spec.open_head);
    }
}

/// Legend arrows point right and keep their head inside the sample's available space.
pub(crate) fn draw_legend_sample(
    out: &mut Vec<Item>,
    (x, y): (f64, f64),
    width: f64,
    height: f64,
    style: &LineStyle,
    spec: &VectorSpec,
) {
    let spread = (spec.head_angle_deg / 2.0).to_radians().tan();
    let head = spec.head_pt.max(0.0).min(width / 2.0).min(height / 2.0 / spread.abs());
    draw_arrow(out, (x, y), (x + width, y), &line_stroke(style), head, spread, spec.open_head);
}

fn draw_arrow(
    out: &mut Vec<Item>,
    (x0, y0): (f64, f64),
    (x1, y1): (f64, f64),
    stroke: &Stroke,
    head: f64,
    spread: f64,
    open_head: bool,
) {
    if ![x0, y0, x1, y1].iter().all(|c| c.is_finite()) {
        return;
    }
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = dx.hypot(dy);
    if len <= 0.0 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let head = head.min(len);
    let w = head * spread;
    let (bx, by) = (x1 - ux * head, y1 - uy * head);
    let (left, right) = ((bx - uy * w, by + ux * w), (bx + uy * w, by - ux * w));
    // Trim the shaft at the base of a filled head and connect it to the tip of an open head.
    let (sx, sy) = if open_head { (x1, y1) } else { (bx, by) };
    let mut d = String::new();
    scene::move_to(&mut d, x0, y0);
    scene::line_to(&mut d, sx, sy);
    out.push(Item::Path { d, fill: None, stroke: Some(stroke.clone()) });
    let mut h = String::new();
    if open_head {
        scene::move_to(&mut h, left.0, left.1);
        scene::line_to(&mut h, x1, y1);
        scene::line_to(&mut h, right.0, right.1);
        let mut head_stroke = stroke.clone();
        head_stroke.dash.clear();
        out.push(Item::Path { d: h, fill: None, stroke: Some(head_stroke) });
    } else {
        scene::move_to(&mut h, x1, y1);
        scene::line_to(&mut h, left.0, left.1);
        scene::line_to(&mut h, right.0, right.1);
        h.push('Z');
        out.push(Item::Path { d: h, fill: Some(stroke.color), stroke: None });
    }
}

//! Contours of XYZ columns drawn on the Delaunay triangles of the points (`docs/spec/matrices.md`, section 6, "From
//! XYZ columns"), and the triangles and data points shown over them.

use super::*;

/// The diameter of a data point, in points of the page.
const POINT_PT: f64 = 3.0;

/// The page point of a place in the plane of the triangles.
fn on_page(m: &ContourMesh, p: P, geom: &LayerGeometry) -> P {
    page(geom, m.plane.axes(p))
}

fn finite(p: &[P]) -> bool {
    p.iter().all(|p| p.0.is_finite() && p.1.is_finite())
}

/// Adds a polygon to a path, always in the same direction round it: the parts of neighbouring triangles then join
/// without a seam and never cancel each other.
fn push_polygon(d: &mut String, m: &ContourMesh, pts: &[P], geom: &LayerGeometry) {
    let mut pts: Vec<P> = pts.iter().map(|p| on_page(m, *p, geom)).collect();
    if pts.len() < 3 || !finite(&pts) {
        return;
    }
    let o = pts[0];
    let turn: f64 = pts.windows(2).map(|w| (w[0].0 - o.0) * (w[1].1 - o.1) - (w[1].0 - o.0) * (w[0].1 - o.1)).sum();
    if turn < 0.0 {
        pts.reverse();
    }
    for (i, p) in pts.iter().enumerate() {
        if i == 0 {
            move_to(d, p.0, p.1);
        } else {
            line_to(d, p.0, p.1);
        }
    }
    d.push('Z');
}

/// One path per band, with a path for the values below the scale before them and one for those above it after them.
pub(super) fn draw_bands(out: &mut Vec<Item>, field: &FieldPlot, m: &ContourMesh, geom: &LayerGeometry, lv: &Levels) {
    let n = lv.bands();
    let index = |v: f64| match lv.band(v) {
        Err(false) => 0,
        Ok(k) => k + 1,
        Err(true) => n + 1,
    };
    // Each path reaches a little into the next band, which is painted over it: no hairline shows between them.
    // The highest band does not, because the values above the scale may be left out.
    let reach = |k: usize| lv.boundary(k) + (lv.boundary(k + 1) - lv.boundary(k)) * 0.05;
    let range = |i: usize| match i {
        0 => (f64::NEG_INFINITY, reach(0)),
        i if i > n => (lv.hi.next_up(), f64::INFINITY),
        i => (lv.boundary(i - 1), if i < n { reach(i) } else { lv.hi }),
    };
    let mut paths = vec![String::new(); n + 2];
    for t in 0..m.mesh.triangles.len() {
        let (corners, z) = m.mesh.corners(t);
        // Whether the custom boundary leaves the triangle whole, or out.
        let whole = match m.outline.as_ref().map(|o| o.holds(&corners)) {
            Some(Some(false)) => continue,
            Some(None) => false,
            _ => true,
        };
        let (lo, hi) = (z[0].min(z[1]).min(z[2]), z[0].max(z[1]).max(z[2]));
        for (i, path) in paths.iter_mut().enumerate().take(index(hi) + 1).skip(index(lo)) {
            let (a, b) = range(i);
            let part = m.mesh.band(t, a, b);
            match &m.outline {
                Some(o) if !whole && !part.is_empty() => push_polygon(path, m, &o.clip(&part), geom),
                _ => push_polygon(path, m, &part, geom),
            }
        }
    }
    for (i, d) in paths.into_iter().enumerate() {
        let color = match i {
            0 => lv.color_beyond(field, false),
            i if i > n => lv.color_beyond(field, true),
            i => Some(lv.color(field.palette, i - 1)),
        };
        if color.is_some() && !d.is_empty() {
            out.push(Item::Path { d, fill: color, stroke: None });
        }
    }
}

/// The lines of a level in page points, and whether each one closes on itself.
pub(super) fn level_lines(m: &ContourMesh, level: f64, geom: &LayerGeometry) -> Vec<(Vec<P>, bool)> {
    let lines = m.mesh.level_lines(level);
    let lines = match &m.outline {
        Some(o) => lines.iter().flat_map(|l| o.clip_line(l)).collect(),
        None => lines,
    };
    lines.into_iter().map(|l| (l.points.iter().map(|p| on_page(m, *p, geom)).collect(), l.closed)).collect()
}

/// The triangles (inside the custom boundary, in half the width of the level lines) and the data points.
pub(super) fn draw_data(out: &mut Vec<Item>, field: &FieldPlot, grid: &FieldGrid, geom: &LayerGeometry) {
    if let (true, Some(m)) = (field.xyz.show_triangles, &grid.mesh) {
        let mut d = String::new();
        for (i, j) in m.mesh.sides() {
            let line = LevelLine { points: vec![m.mesh.points[i], m.mesh.points[j]], closed: false };
            for part in m.outline.as_ref().map_or_else(|| vec![line.clone()], |o| o.clip_line(&line)) {
                let ends: Vec<P> = part.points.iter().map(|p| on_page(m, *p, geom)).collect();
                if let ([a, .., b], true) = (ends.as_slice(), finite(&ends)) {
                    move_to(&mut d, a.0, a.1);
                    line_to(&mut d, b.0, b.1);
                }
            }
        }
        let width = if field.line.width_pt > 0.0 { field.line.width_pt / 2.0 } else { 0.25 };
        out.push(Item::Path { d, fill: None, stroke: Some(Stroke::solid(field.line.color, width)) });
    }
    if field.xyz.show_points {
        let points: Vec<P> = match &grid.mesh {
            Some(m) => m.mesh.points.iter().map(|p| on_page(m, *p, geom)).collect(),
            None => (0..grid.rows)
                .flat_map(|r| (0..grid.cols).map(move |c| (r, c)))
                .map(|(r, c)| page(geom, (grid.x_at(c), grid.y_at(r))))
                .collect(),
        };
        let mut d = String::new();
        for p in points.into_iter().filter(|p| finite(&[*p])) {
            crate::polar::circle(&mut d, p.0, p.1, POINT_PT / 2.0);
            d.push('Z');
        }
        out.push(Item::Path { d, fill: Some(field.line.color), stroke: None });
    }
}

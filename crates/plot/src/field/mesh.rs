//! Contours of XYZ columns drawn on the Delaunay triangles of the points (`docs/spec/matrices.md`, section 6, "From
//! XYZ columns"), and the triangles and data points shown over them.

use super::*;
use argos_calc::tricontour::{Corner, LevelLine, between, clip_to_triangle, line_outside_circle, outside_circle};

/// The diameter of a data point, in points of the page.
const POINT_PT: f64 = 3.0;

/// The page point of a place in the plane of the triangles.
fn on_page(m: &ContourMesh, p: P, geom: &LayerGeometry) -> P {
    page(geom, m.plane.axes(p))
}

/// The radius below which nothing is drawn: the lower limit of the radius axis of a polar layer. The full grids and
/// the other polar plots leave this hole empty too.
fn hole(m: &ContourMesh, geom: &LayerGeometry) -> Option<f64> {
    let limit = geom.y.min.min(geom.y.max);
    (matches!(m.plane, ContourPlane::Polar { .. }) && limit > 0.0).then_some(limit)
}

/// The parts of a line inside the custom boundary and outside the hole of a polar layer.
fn cut_line(m: &ContourMesh, line: LevelLine, hole: Option<f64>) -> Vec<LevelLine> {
    let lines = m.outline.as_ref().map_or_else(|| vec![line.clone()], |o| o.clip_line(&line));
    match hole {
        Some(radius) => lines.iter().flat_map(|l| line_outside_circle(l, radius)).collect(),
        None => lines,
    }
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
    let hole = hole(m, geom);
    let mut paths = vec![String::new(); n + 2];
    for t in 0..m.mesh.triangles.len() {
        let (corners, z) = m.mesh.corners(t);
        // The parts of the triangle that are drawn, when it is not drawn whole.
        let mut parts: Option<Vec<Vec<Corner>>> = match m.outline.as_ref().map(|o| (o, o.holds(&corners))) {
            Some((_, Some(false))) => continue,
            Some((o, None)) => Some(vec![m.mesh.inside(t, o)]),
            _ => None,
        };
        if let Some(radius) = hole {
            let part = parts.map_or_else(|| (0..3).map(|k| (corners[k], z[k])).collect(), |mut p| p.remove(0));
            parts = Some(outside_circle(part, &corners, radius));
        }
        // The band of the lowest corner has no lower edge here and that of the highest no upper one: a corner that is
        // on an edge of its band but for rounding leaves no hole.
        let (first, last) = (index(z[0].min(z[1]).min(z[2])), index(z[0].max(z[1]).max(z[2])));
        for (i, path) in paths.iter_mut().enumerate().take(last + 1).skip(first) {
            let (a, b) = range(i);
            let a = if i == first { f64::NEG_INFINITY } else { a };
            let b = if i == last { f64::INFINITY } else { b };
            match &parts {
                None => push_polygon(path, m, &m.mesh.band(t, a, b), geom),
                Some(parts) => parts.iter().for_each(|p| push_polygon(path, m, &between(p, a, b), geom)),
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

/// The lines of a level in the units of the axes, and whether each one closes on itself.
pub(super) fn level_lines(m: &ContourMesh, level: f64, geom: &LayerGeometry) -> Vec<(Vec<P>, bool)> {
    let hole = hole(m, geom);
    let lines = m.mesh.level_lines(level).into_iter().flat_map(|l| cut_line(m, l, hole));
    lines.map(|l| (l.points.iter().map(|p| m.plane.axes(*p)).collect(), l.closed)).collect()
}

/// The sides of the drawn triangles that border no other drawn triangle, and the parts of the custom boundary inside
/// the drawn triangles, as a path on the page, joined into lines so that a dash runs on along them. Where the boundary
/// runs along such a side, the line is taken from the boundary only. A triangle is drawn unless the boundary leaves it
/// out.
pub(super) fn border_path(m: &ContourMesh, geom: &LayerGeometry) -> String {
    use std::collections::HashMap;
    let hole = hole(m, geom);
    let drawn: Vec<usize> = (0..m.mesh.triangles.len())
        .filter(|&t| m.outline.as_ref().and_then(|o| o.holds(&m.mesh.corners(t).0)) != Some(false))
        .collect();
    let mut count: HashMap<(usize, usize), usize> = HashMap::with_capacity(drawn.len() * 2);
    for &t in &drawn {
        let [a, b, c] = m.mesh.triangles[t];
        for (i, j) in [(a, b), (b, c), (c, a)] {
            *count.entry((i.min(j), i.max(j))).or_default() += 1;
        }
    }
    let mut edges: Vec<(P, P)> = Vec::new();
    for &t in &drawn {
        let [a, b, c] = m.mesh.triangles[t];
        for (i, j) in [(a, b), (b, c), (c, a)] {
            if count.get(&(i.min(j), i.max(j))) == Some(&1) {
                edges.push((m.mesh.points[i], m.mesh.points[j]));
            }
        }
    }
    let size = extent(&m.mesh.points);
    let mut lines: Vec<LevelLine> = Vec::new();
    for &edge in &edges {
        for (a, b) in off_outline(m, edge, size) {
            lines.extend(cut_line(m, LevelLine { points: vec![a, b], closed: false }, hole));
        }
    }
    if let Some(outline) = &m.outline {
        for (a, b) in outline.sides() {
            for piece in outline_pieces(m, (a, b), &drawn, &edges, size) {
                let line = LevelLine { points: vec![piece.0, piece.1], closed: false };
                lines.extend(match hole {
                    Some(radius) => line_outside_circle(&line, radius),
                    None => vec![line],
                });
            }
        }
    }
    let segs: Vec<(P, P)> = lines
        .iter()
        .flat_map(|line| line.points.windows(2).map(|w| (on_page(m, w[0], geom), on_page(m, w[1], geom))))
        .filter(|(p, q)| finite(&[*p, *q]))
        .collect();
    let mut d = String::new();
    write_polylines(&mut d, &join_segments(&segs));
    d
}

/// The width and the height of the area of the points.
fn extent(points: &[P]) -> P {
    let range = |v: fn(&P) -> f64| {
        let (lo, hi) = points.iter().map(v).fold((f64::INFINITY, f64::NEG_INFINITY), |r, v| (r.0.min(v), r.1.max(v)));
        hi - lo
    };
    (range(|p| p.0), range(|p| p.1))
}

/// The part of `a`-`b`, as places from 0 to 1 along it, where `p`-`q` runs along the same line but for rounding. Lengths
/// are measured in parts of `size`, because the ranges of X and Y can differ by many powers of ten.
fn shared((a, b): (P, P), (p, q): (P, P), size: P) -> Option<(f64, f64)> {
    const NEAR: f64 = 1e-9;
    let from_a = |p: P| ((p.0 - a.0) / size.0, (p.1 - a.1) / size.1);
    let (d, p, q) = (from_a(b), from_a(p), from_a(q));
    let len2 = d.0 * d.0 + d.1 * d.1;
    let along = |p: P| (p.0 * d.0 + p.1 * d.1) / len2;
    let (tp, tq) = (along(p), along(q));
    let (s, e) = (tp.min(tq).max(0.0), tp.max(tq).min(1.0));
    // The distance between the two lines at a place of the part that they share.
    let apart = |t: f64| {
        let u = (t - tp) / (tq - tp);
        (p.0 + (q.0 - p.0) * u - d.0 * t).hypot(p.1 + (q.1 - p.1) * u - d.1 * t)
    };
    ((e - s) * len2.sqrt() > NEAR && apart(s) <= NEAR && apart(e) <= NEAR).then_some((s, e))
}

/// The parts of a side of a triangle that no side of the custom boundary runs along.
fn off_outline(m: &ContourMesh, (a, b): (P, P), size: P) -> Vec<(P, P)> {
    let mut on: Vec<(f64, f64)> =
        m.outline.iter().flat_map(|o| o.sides()).filter_map(|side| shared((a, b), side, size)).collect();
    on.sort_by(|x, y| x.0.total_cmp(&y.0));
    let at = |t: f64| if t == 1.0 { b } else { (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t) };
    let (mut out, mut from) = (Vec::new(), 0.0);
    // What is left between two parts by rounding is no line.
    for (s, e) in on.into_iter().chain([(1.0, 1.0)]) {
        if s - from > 1e-9 {
            out.push((at(from), at(s)));
        }
        from = e.max(from);
    }
    out
}

/// The parts of a side of the custom boundary inside the drawn triangles or along their outer sides (`edges`), each
/// contiguous run once: the pieces of neighbouring triangles are merged along the side, so that a dash is not restarted
/// at every triangle.
fn outline_pieces(m: &ContourMesh, (a, b): (P, P), drawn: &[usize], edges: &[(P, P)], size: P) -> Vec<(P, P)> {
    let d = (b.0 - a.0, b.1 - a.1);
    let len2 = d.0 * d.0 + d.1 * d.1;
    let param = |p: P| ((p.0 - a.0) * d.0 + (p.1 - a.1) * d.1) / len2;
    // A side along an outer side can be outside the triangle by a rounding error.
    let mut runs: Vec<(f64, f64)> = edges.iter().filter_map(|edge| shared((a, b), *edge, size)).collect();
    for &t in drawn {
        let (corners, _) = m.mesh.corners(t);
        if let Some((p, q)) = clip_to_triangle(a, b, &corners) {
            let (s, e) = (param(p), param(q));
            runs.push((s.min(e), s.max(e)));
        }
    }
    runs.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut merged: Vec<(f64, f64)> = Vec::new();
    for (s, e) in runs {
        match merged.last_mut() {
            Some(last) if s <= last.1 + 1e-12 => last.1 = last.1.max(e),
            _ => merged.push((s, e)),
        }
    }
    let at = |t: f64| (a.0 + d.0 * t, a.1 + d.1 * t);
    merged.into_iter().map(|(s, e)| (at(s), at(e))).collect()
}

/// The triangles (inside the custom boundary, in half the width of the level lines) and the data points.
pub(super) fn draw_data(out: &mut Vec<Item>, field: &FieldPlot, grid: &FieldGrid, geom: &LayerGeometry) {
    if let (true, Some(m)) = (field.xyz.show_triangles, &grid.mesh) {
        let mut d = String::new();
        let hole = hole(m, geom);
        for (i, j) in m.mesh.sides() {
            let line = LevelLine { points: vec![m.mesh.points[i], m.mesh.points[j]], closed: false };
            for part in cut_line(m, line, hole) {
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
            Some(m) => {
                let hole = hole(m, geom).unwrap_or(0.0) * (1.0 - 1e-9);
                m.mesh.points.iter().filter(|p| p.0.hypot(p.1) >= hole).map(|p| on_page(m, *p, geom)).collect()
            }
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

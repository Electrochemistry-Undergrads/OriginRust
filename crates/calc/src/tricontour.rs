//! Contours of scattered (X, Y, Z) points on their Delaunay triangles (`docs/spec/matrices.md`, section 6), after
//! the algorithm OriginLab publishes for contour plots of worksheet columns: triangulate the points in the XY plane,
//! read Z linearly along the sides of the triangles, follow each level from triangle to triangle through the
//! sides they share, and join the crossings with straight lines.
//!
//! A vertex that lies exactly on a level counts as just below it (the published rule moves it down by 1e-15), so a
//! level either misses a triangle or crosses exactly two of its sides.

use crate::xyzarea::{XyzAreaError, delaunay, merge_points};
use std::collections::HashMap;

pub type Point = (f64, f64);

/// Scattered points with their Delaunay triangles.
#[derive(Debug, Clone, PartialEq)]
pub struct TriMesh {
    /// Different positions, in the order of their first rows.
    pub points: Vec<Point>,
    /// Z at each position (the mean where a position was given more than once).
    pub z: Vec<f64>,
    /// Indices into `points`, counterclockwise.
    pub triangles: Vec<[usize; 3]>,
    /// Rows merged into another row with the same position.
    pub merged: usize,
    /// Rows left out because X, Y or Z is missing or not finite.
    pub skipped: usize,
}

/// A line of one level.
#[derive(Debug, Clone, PartialEq)]
pub struct LevelLine {
    pub points: Vec<Point>,
    /// The line returns to its first point, which is not repeated.
    pub closed: bool,
}

/// The point of the side `a`-`b` where Z reaches `level`.
fn crossing(a: Point, za: f64, b: Point, zb: f64, level: f64) -> Point {
    // Always counted from the lower end: the two triangles of a side get the same point to the last bit.
    let (a, za, b, zb) = if za <= zb { (a, za, b, zb) } else { (b, zb, a, za) };
    let t = ((level - za) / (zb - za)).clamp(0.0, 1.0);
    (a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
}

impl TriMesh {
    /// Triangulates the points. X and Y are taken as they are; when their ranges are so different that this
    /// gives no triangles, each is first divided by its range.
    pub fn new(x: &[f64], y: &[f64], z: &[f64]) -> Result<TriMesh, XyzAreaError> {
        let m = merge_points(x, y, z)?;
        let triangles = match delaunay(&m.xy) {
            Err(e @ (XyzAreaError::Collinear | XyzAreaError::NoTriangulation)) => {
                delaunay(&to_unit_square(&m.xy)).map_err(|_| e)
            }
            r => r,
        }?;
        Ok(TriMesh { points: m.xy, z: m.z, triangles, merged: m.merged, skipped: m.skipped })
    }

    /// The corners of triangle `t` and their Z values.
    pub fn corners(&self, t: usize) -> ([Point; 3], [f64; 3]) {
        let tri = self.triangles[t];
        (tri.map(|i| self.points[i]), tri.map(|i| self.z[i]))
    }

    /// The sides of the triangles, each once (point indices, the lower one first), in a fixed order.
    pub fn sides(&self) -> Vec<(usize, usize)> {
        let mut out: Vec<(usize, usize)> =
            self.triangles.iter().flat_map(|t| [side(t[0], t[1]), side(t[1], t[2]), side(t[2], t[0])]).collect();
        out.sort_unstable();
        out.dedup();
        out
    }

    /// The part of triangle `t` where Z is from `lo` to `hi` (which may be infinite): a convex polygon, empty
    /// when there is none.
    pub fn band(&self, t: usize, lo: f64, hi: f64) -> Vec<Point> {
        let (c, v) = self.corners(t);
        let mut out: Vec<Point> = Vec::with_capacity(5);
        for i in 0..3 {
            let j = (i + 1) % 3;
            if v[i] >= lo && v[i] <= hi {
                out.push(c[i]);
            }
            let cut = |level: f64| {
                ((v[i] < level && v[j] > level) || (v[i] > level && v[j] < level))
                    .then(|| crossing(c[i], v[i], c[j], v[j], level))
            };
            let (first, second) = if v[i] <= v[j] { (lo, hi) } else { (hi, lo) };
            out.extend(cut(first));
            out.extend(cut(second));
        }
        out.dedup();
        if out.len() > 1 && out.first() == out.last() {
            out.pop();
        }
        if out.len() < 3 {
            out.clear();
        }
        out
    }

    /// The lines of `level`: open ones, which start and end at the border of the triangles, first.
    pub fn level_lines(&self, level: f64) -> Vec<LevelLine> {
        // Each triangle the level crosses joins two of its sides.
        let mut joins: Vec<[(usize, usize); 2]> = Vec::new();
        for t in &self.triangles {
            let above = t.map(|i| self.z[i] > level);
            let mut hit = (0..3).filter(|&k| above[k] != above[(k + 1) % 3]).map(|k| side(t[k], t[(k + 1) % 3]));
            if let (Some(a), Some(b)) = (hit.next(), hit.next()) {
                joins.push([a, b]);
            }
        }
        let mut at: HashMap<(usize, usize), [Option<usize>; 2]> = HashMap::with_capacity(joins.len() * 2);
        for (i, j) in joins.iter().enumerate() {
            for s in j {
                let e = at.entry(*s).or_default();
                if e[0].is_none() {
                    e[0] = Some(i);
                } else {
                    e[1] = Some(i);
                }
            }
        }
        let open = |s: &(usize, usize)| at[s][1].is_none();
        let mut used = vec![false; joins.len()];
        let mut out = Vec::new();
        for closed in [false, true] {
            for start in 0..joins.len() {
                let [a, b] = joins[start];
                if used[start] || !(closed || open(&a) || open(&b)) {
                    continue;
                }
                let (first, mut tail) = if closed || open(&a) { (a, b) } else { (b, a) };
                used[start] = true;
                let mut sides = vec![first, tail];
                while let Some(next) = at[&tail].iter().flatten().copied().find(|&i| !used[i]) {
                    used[next] = true;
                    let [p, q] = joins[next];
                    tail = if p == tail { q } else { p };
                    sides.push(tail);
                }
                if closed {
                    sides.pop();
                }
                let mut points: Vec<Point> = sides
                    .into_iter()
                    .map(|(i, j)| crossing(self.points[i], self.z[i], self.points[j], self.z[j], level))
                    .collect();
                // The sides that meet in a vertex on the level all cross it there.
                points.dedup();
                if closed && points.len() > 1 && points.first() == points.last() {
                    points.pop();
                }
                if points.len() > if closed { 2 } else { 1 } {
                    out.push(LevelLine { points, closed });
                }
            }
        }
        out
    }

    /// Z at any place, read linearly in the triangle that holds it.
    pub fn reader(&self) -> Reader<'_> {
        Reader::new(self)
    }
}

fn side(a: usize, b: usize) -> (usize, usize) {
    (a.min(b), a.max(b))
}

/// The smallest box around the points: lowest and highest corner.
fn bounds(p: &[Point]) -> (Point, Point) {
    p.iter().fold(((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY)), |(lo, hi), q| {
        ((lo.0.min(q.0), lo.1.min(q.1)), (hi.0.max(q.0), hi.1.max(q.1)))
    })
}

fn to_unit_square(p: &[Point]) -> Vec<Point> {
    let (lo, hi) = bounds(p);
    let unit = |v: f64, a: f64, b: f64| if b > a { (v - a) / (b - a) } else { 0.0 };
    p.iter().map(|q| (unit(q.0, lo.0, hi.0), unit(q.1, lo.1, hi.1))).collect()
}

/// Reads Z between the points of a [`TriMesh`]. The triangles are sorted into a grid of boxes, so that many places
/// are read quickly.
pub struct Reader<'a> {
    mesh: &'a TriMesh,
    lo: Point,
    hi: Point,
    n: usize,
    boxes: Vec<Vec<u32>>,
}

impl<'a> Reader<'a> {
    fn new(mesh: &'a TriMesh) -> Self {
        let (lo, hi) = bounds(&mesh.points);
        let n = ((mesh.triangles.len() as f64 / 2.0).sqrt().ceil() as usize).clamp(1, 300);
        let mut r = Reader { mesh, lo, hi, n, boxes: vec![Vec::new(); n * n] };
        for t in 0..mesh.triangles.len() {
            let (a, b) = bounds(&mesh.corners(t).0);
            let ((c0, r0), (c1, r1)) = (r.box_of(a), r.box_of(b));
            for row in r0..=r1 {
                for col in c0..=c1 {
                    r.boxes[row * n + col].push(t as u32);
                }
            }
        }
        r
    }

    fn box_of(&self, p: Point) -> (usize, usize) {
        let k = |v: f64, a: f64, b: f64| {
            if b > a { (((v - a) / (b - a) * self.n as f64).max(0.0) as usize).min(self.n - 1) } else { 0 }
        };
        (k(p.0, self.lo.0, self.hi.0), k(p.1, self.lo.1, self.hi.1))
    }

    /// Z at `p`, `None` outside the triangles.
    pub fn at(&self, p: Point) -> Option<f64> {
        if !(p.0 >= self.lo.0 && p.0 <= self.hi.0 && p.1 >= self.lo.1 && p.1 <= self.hi.1) {
            return None;
        }
        let (col, row) = self.box_of(p);
        // The triangle in which `p` lies deepest: a place on a side, or outside by rounding only, is found.
        let mut best: Option<(f64, f64)> = None;
        for &t in &self.boxes[row * self.n + col] {
            let ([a, b, c], z) = self.mesh.corners(t as usize);
            let det = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
            let wb = ((p.0 - a.0) * (c.1 - a.1) - (p.1 - a.1) * (c.0 - a.0)) / det;
            let wc = ((b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0)) / det;
            let depth = wb.min(wc).min(1.0 - wb - wc);
            if depth >= -1e-9 && best.is_none_or(|(d, _)| depth > d) {
                best = Some((depth, z[0] + wb * (z[1] - z[0]) + wc * (z[2] - z[0])));
            }
        }
        best.map(|b| b.1)
    }
}

/// A closed outline (Origin's custom boundary): only what is inside it is drawn. The last point is joined to the
/// first.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    points: Vec<Point>,
    lo: Point,
    hi: Point,
}

impl Outline {
    /// The outline through the rows in order; rows without two numbers are left out. `None` when fewer than three
    /// different neighbouring points are left.
    pub fn new(x: &[f64], y: &[f64]) -> Option<Outline> {
        let mut points: Vec<Point> =
            x.iter().copied().zip(y.iter().copied()).filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
        points.dedup();
        while points.len() > 1 && points.first() == points.last() {
            points.pop();
        }
        if points.len() < 3 {
            return None;
        }
        let (lo, hi) = bounds(&points);
        Some(Outline { points, lo, hi })
    }

    pub fn points(&self) -> &[Point] {
        &self.points
    }

    fn sides(&self) -> impl Iterator<Item = (Point, Point)> + '_ {
        (0..self.points.len()).map(|i| (self.points[i], self.points[(i + 1) % self.points.len()]))
    }

    /// Whether `p` is inside (an even number of crossings to one side is outside).
    pub fn contains(&self, p: Point) -> bool {
        if p.0 < self.lo.0 || p.0 > self.hi.0 || p.1 < self.lo.1 || p.1 > self.hi.1 {
            return false;
        }
        self.sides().fold(false, |inside, (a, b)| {
            let crosses = (a.1 > p.1) != (b.1 > p.1) && p.0 < a.0 + (p.1 - a.1) / (b.1 - a.1) * (b.0 - a.0);
            inside != crosses
        })
    }

    /// How the convex polygon `p` lies: `Some(true)` wholly inside, `Some(false)` wholly outside, `None` when a
    /// side of the outline may run through it.
    pub fn holds(&self, p: &[Point]) -> Option<bool> {
        let (lo, hi) = bounds(p);
        if hi.0 < self.lo.0 || lo.0 > self.hi.0 || hi.1 < self.lo.1 || lo.1 > self.hi.1 {
            return Some(false);
        }
        let apart = |a: Point, b: Point| {
            a.0.max(b.0) < lo.0 || a.0.min(b.0) > hi.0 || a.1.max(b.1) < lo.1 || a.1.min(b.1) > hi.1
        };
        self.sides().all(|(a, b)| apart(a, b)).then(|| self.contains(p[0]))
    }

    /// The part of the convex polygon `window` inside the outline, as one polygon. Where the part falls into
    /// pieces, they are joined along the sides of the window by lines that are run through forth and back.
    pub fn clip(&self, window: &[Point]) -> Vec<Point> {
        let turn = |a: Point, b: Point, p: Point| (b.0 - a.0) * (p.1 - a.1) - (b.1 - a.1) * (p.0 - a.0);
        let area: f64 = (1..window.len().saturating_sub(1)).map(|i| turn(window[0], window[i], window[i + 1])).sum();
        if window.len() < 3 || area == 0.0 {
            return Vec::new();
        }
        let mut out = self.points.clone();
        for i in 0..window.len() {
            let (a, b) = (window[i], window[(i + 1) % window.len()]);
            let depth = |p: Point| turn(a, b, p) * area.signum();
            let input = std::mem::take(&mut out);
            for (k, &p) in input.iter().enumerate() {
                let q = input[(k + 1) % input.len()];
                let (dp, dq) = (depth(p), depth(q));
                if dp >= 0.0 {
                    out.push(p);
                }
                if (dp > 0.0 && dq < 0.0) || (dp < 0.0 && dq > 0.0) {
                    out.push(crossing(p, dp, q, dq, 0.0));
                }
            }
        }
        out.dedup();
        if out.len() < 3 {
            out.clear();
        }
        out
    }

    /// The parts of a line inside the outline.
    pub fn clip_line(&self, line: &LevelLine) -> Vec<LevelLine> {
        let n = line.points.len();
        let mut pieces: Vec<Vec<Point>> = Vec::new();
        let mut joined = false;
        let mut whole = true;
        for i in 0..if line.closed { n } else { n.saturating_sub(1) } {
            let (a, b) = (line.points[i], line.points[(i + 1) % n]);
            let d = (b.0 - a.0, b.1 - a.1);
            // The places along a-b where the outline crosses it.
            let mut ts = vec![0.0, 1.0];
            for (p, q) in self.sides() {
                if p.0.max(q.0) < a.0.min(b.0)
                    || p.0.min(q.0) > a.0.max(b.0)
                    || p.1.max(q.1) < a.1.min(b.1)
                    || p.1.min(q.1) > a.1.max(b.1)
                {
                    continue;
                }
                let e = (q.0 - p.0, q.1 - p.1);
                let det = d.0 * e.1 - d.1 * e.0;
                let (t, s) =
                    (((p.0 - a.0) * e.1 - (p.1 - a.1) * e.0) / det, ((p.0 - a.0) * d.1 - (p.1 - a.1) * d.0) / det);
                if t > 0.0 && t < 1.0 && (0.0..=1.0).contains(&s) {
                    ts.push(t);
                }
            }
            ts.sort_by(f64::total_cmp);
            ts.dedup();
            let place = |t: f64| if t == 1.0 { b } else { (a.0 + d.0 * t, a.1 + d.1 * t) };
            for w in ts.windows(2) {
                if !self.contains(place((w[0] + w[1]) / 2.0)) {
                    (joined, whole) = (false, false);
                    continue;
                }
                if !joined {
                    pieces.push(vec![place(w[0])]);
                }
                pieces.last_mut().expect("just added").push(place(w[1]));
                joined = true;
            }
        }
        if line.closed && whole {
            return vec![line.clone()];
        }
        // A closed line that starts inside is cut at its start: its last piece runs into its first.
        if line.closed && joined && pieces.len() > 1 && pieces[0][0] == line.points[0] {
            let first = pieces.remove(0);
            pieces.last_mut().expect("more than one").extend_from_slice(&first[1..]);
        }
        pieces.into_iter().map(|points| LevelLine { points, closed: false }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(p: &[Point]) -> f64 {
        let (x0, y0) = p.first().copied().unwrap_or_default();
        (0..p.len())
            .map(|i| {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                ((a.0 - x0) * (b.1 - y0) - (b.0 - x0) * (a.1 - y0)) / 2.0
            })
            .sum()
    }

    fn scatter(n: usize, z: impl Fn(f64, f64) -> f64) -> TriMesh {
        let mut s = 7u64;
        let mut rnd = || {
            s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            (s >> 11) as f64 / (1u64 << 53) as f64
        };
        let p: Vec<Point> = (0..n).map(|_| (rnd() * 4.0 - 2.0, rnd() * 3.0)).collect();
        let (x, y): (Vec<f64>, Vec<f64>) = p.iter().copied().unzip();
        TriMesh::new(&x, &y, &p.iter().map(|q| z(q.0, q.1)).collect::<Vec<_>>()).unwrap()
    }

    #[test]
    fn lines_of_a_plane_are_straight_and_end_at_the_border() {
        let m = scatter(120, |x, y| 2.0 * x - y);
        for level in [-3.0, -1.0, 0.3, 2.2] {
            let lines = m.level_lines(level);
            assert_eq!(lines.len(), 1, "one straight line");
            assert!(!lines[0].closed);
            for p in &lines[0].points {
                assert!((2.0 * p.0 - p.1 - level).abs() < 1e-13, "{p:?}");
            }
        }
        assert!(m.level_lines(100.0).is_empty());
    }

    #[test]
    fn the_bands_fill_the_triangles_without_gap_or_overlap() {
        let m = scatter(200, |x, y| x * x - y * x + (3.0 * y).sin());
        let edges = [f64::NEG_INFINITY, -4.0, -1.0, 0.0, 0.5, 3.0, f64::INFINITY];
        for t in 0..m.triangles.len() {
            let whole = area(&m.corners(t).0);
            let sum: f64 = edges.windows(2).map(|w| area(&m.band(t, w[0], w[1]))).sum();
            assert!((sum - whole).abs() < 1e-14, "triangle {t}: {sum} of {whole}");
        }
    }

    #[test]
    fn a_vertex_on_the_level_counts_as_below_it() {
        // A pyramid with its foot at 0 and its tip at 1.
        let (x, y) = ([-1.0, 1.0, 1.0, -1.0, 0.0], [-1.0, -1.0, 1.0, 1.0, 0.0]);
        let m = TriMesh::new(&x, &y, &[0.0, 0.0, 0.0, 0.0, 1.0]).unwrap();
        // Level 0 goes round the foot, level 1 would be the tip alone and is no line.
        let foot = m.level_lines(0.0);
        assert_eq!((foot.len(), foot[0].closed, foot[0].points.len()), (1, true, 4));
        assert_eq!(area(&foot[0].points).abs(), 4.0);
        assert!(m.level_lines(1.0).is_empty());
        // A pit whose bottom is on the level: the line shrinks to a point, which is no line either.
        let pit = TriMesh::new(&x, &y, &[1.0, 1.0, 1.0, 1.0, 0.0]).unwrap();
        assert!(pit.level_lines(0.0).is_empty());
        let half = pit.level_lines(0.5);
        assert_eq!((half.len(), half[0].closed), (1, true));
        assert_eq!(area(&half[0].points).abs(), 1.0);
        // A flat surface has no lines, and is wholly in the band that holds its value.
        let flat = TriMesh::new(&x, &y, &[3.0; 5]).unwrap();
        assert!(flat.level_lines(3.0).is_empty());
        assert_eq!((0..flat.triangles.len()).map(|t| area(&flat.band(t, 2.0, 3.0))).sum::<f64>(), 4.0);
    }

    #[test]
    fn a_saddle_between_two_peaks_gives_two_loops_then_one() {
        let peak = |x: f64, y: f64| (-(x - 1.0).powi(2) - (y - 1.5).powi(2)).exp();
        let m = scatter(3000, |x, y| peak(x, y) + peak(-x, y));
        let closed = |level| m.level_lines(level).iter().filter(|l| l.closed && l.points.len() > 20).count();
        assert_eq!((closed(0.9), closed(0.6)), (2, 1));
    }

    #[test]
    fn values_are_read_linearly_and_nowhere_outside() {
        let m = scatter(400, |x, y| 5.0 - 3.0 * x + 0.25 * y);
        let r = m.reader();
        for (p, z) in m.points.iter().zip(&m.z) {
            assert!((r.at(*p).unwrap() - z).abs() < 1e-12);
        }
        assert!((r.at((0.1, 1.4)).unwrap() - (5.0 - 0.3 + 0.35)).abs() < 1e-12);
        assert_eq!((r.at((-2.1, 1.0)), r.at((9.0, 9.0)), r.at((f64::NAN, 1.0))), (None, None, None));
    }

    #[test]
    fn shifted_and_scaled_points_give_the_same_triangles_and_lines() {
        let z = |x: f64, y: f64| x * y;
        let m = scatter(150, z);
        // Powers of two keep every coordinate exact.
        let (x, y): (Vec<f64>, Vec<f64>) = m.points.iter().map(|p| (p.0 * 2f64.powi(40), p.1 * 2f64.powi(40))).unzip();
        let big = TriMesh::new(&x, &y, &m.z).unwrap();
        assert_eq!(big.triangles, m.triangles);
        assert_eq!(big.level_lines(0.5).len(), m.level_lines(0.5).len());
        // Dates on X (2.4 million days) and a tiny Y range.
        let (x, y): (Vec<f64>, Vec<f64>) = m.points.iter().map(|p| (p.0 + 2.4e6, p.1 * 1e-14)).unzip();
        let thin = TriMesh::new(&x, &y, &m.z).unwrap();
        let area: f64 = (0..thin.triangles.len()).map(|t| area(&thin.corners(t).0)).sum();
        let want: f64 = (0..m.triangles.len()).map(|t| super::tests::area(&m.corners(t).0)).sum::<f64>() * 1e-14;
        assert!((area / want - 1.0).abs() < 1e-6, "{area} {want}");
    }

    #[test]
    fn repeated_points_are_averaged_and_missing_rows_left_out() {
        let nan = f64::NAN;
        let m =
            TriMesh::new(&[0.0, 1.0, 0.0, 1.0, 5.0], &[0.0, 0.0, 1.0, 0.0, 5.0], &[0.0, 1.0, 2.0, 3.0, nan]).unwrap();
        assert_eq!((m.points.len(), m.merged, m.skipped, m.z[1]), (3, 1, 1, 2.0));
        assert_eq!(m.sides(), [(0, 1), (0, 2), (1, 2)]);
        assert!(TriMesh::new(&[0.0, 1.0, 2.0], &[0.0, 1.0, 2.0], &[1.0; 3]).is_err());
        assert!(TriMesh::new(&[0.0, 1.0], &[0.0, 1.0], &[1.0; 2]).is_err());
    }

    #[test]
    fn an_outline_cuts_polygons_and_lines() {
        // An L: the unit squares at (0, 0), (1, 0) and (0, 1). A missing row and the repeated start are left out.
        let nan = f64::NAN;
        let l =
            Outline::new(&[0.0, 2.0, 2.0, nan, 1.0, 1.0, 0.0, 0.0], &[0.0, 0.0, 1.0, 5.0, 1.0, 2.0, 2.0, 0.0]).unwrap();
        assert_eq!(l.points().len(), 6);
        assert!(l.contains((0.5, 1.5)) && l.contains((1.5, 0.5)) && !l.contains((1.5, 1.5)));
        let square = |x: f64, y: f64, s: f64| [(x, y), (x + s, y), (x + s, y + s), (x, y + s)];
        assert_eq!(l.holds(&square(0.2, 0.2, 0.1)), Some(true));
        assert_eq!(l.holds(&square(5.0, 0.2, 0.1)), Some(false));
        assert_eq!(l.holds(&square(0.5, 0.5, 1.0)), None);
        assert_eq!(area(&l.clip(&square(0.5, 0.5, 1.0))).abs(), 0.75);
        // The window's direction does not matter, and a window over both arms gets both pieces.
        let mut w = [(1.8, 0.8), (3.0, 3.0), (0.8, 1.8)];
        let both = area(&l.clip(&w)).abs();
        w.reverse();
        assert!(both > 0.0 && (area(&l.clip(&w)).abs() - both).abs() < 1e-15);
        assert!(l.clip(&square(1.2, 1.2, 0.5)).is_empty());
        // A line through both arms, and a loop that leaves the L once.
        let line = LevelLine { points: vec![(-1.0, 3.0), (3.0, -1.0)], closed: false };
        let cut = l.clip_line(&line);
        assert_eq!(
            cut.iter().map(|c| c.points.clone()).collect::<Vec<_>>(),
            [vec![(0.0, 2.0), (1.0, 1.0), (2.0, 0.0)]]
        );
        let ring = LevelLine { points: square(0.5, 0.5, 1.0).to_vec(), closed: true };
        let cut = l.clip_line(&ring);
        assert_eq!(cut.len(), 1);
        assert_eq!(
            cut[0].points,
            [(1.5, 1.0), (1.5, 0.5), (0.5, 0.5), (0.5, 1.5), (1.0, 1.5)].iter().rev().copied().collect::<Vec<_>>()
        );
        let small = LevelLine { points: square(0.2, 0.2, 0.3).to_vec(), closed: true };
        assert_eq!(l.clip_line(&small), [small]);
        assert!(Outline::new(&[0.0, 1.0, 0.0], &[0.0, 1.0, 0.0]).is_none());
    }
}

//! Gridding of scattered XYZ points: a surface through (or near) the points that can be read at any (x, y).
//! Used by Convert to Matrix > XYZ Gridding (T789). `docs/spec/matrices.md`, section 5b, has the evidence.
//!
//! Every method works in coordinates scaled to the unit square, each axis by the range of its own values.
//! Renka-Cline, modified Shepard and the thin plate spline reproduce the matrices Origin makes for its
//! `xyz_renka`, `xyz_shep` and `xyz_tps` (suite `matrix_grid`). Kriging, weighted average and nearest follow
//! OriginLab's published formulas and were not compared with Origin's numbers.

use crate::xyzarea::delaunay;

/// The most points a method that solves a dense system takes (thin plate spline, Kriging).
pub const MAX_DENSE_POINTS: usize = 3000;
/// The most points the neighbourhood methods take (their setup is quadratic in the number of points).
pub const MAX_POINTS: usize = 20_000;
/// The most points x queries the methods that look at every point for every query take.
const MAX_WORK: f64 = 4e9;
/// The most arithmetic (points^3 / 3 summed over the systems) Kriging spends on the systems of its queries.
const MAX_SOLVE_WORK: f64 = 1e10;

/// How the points make a surface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Method {
    /// The value of the nearest point.
    Nearest,
    /// A C1 cubic on each Delaunay triangle, with gradients from local quadratic fits (`q` neighbours).
    RenkaCline { q: usize },
    /// Franke and Nielson's modified Shepard method: local quadratics blended by inverse distance. `q` and
    /// `w` are the neighbour counts that set the radius of the quadratic fits and of the weights.
    Shepard { q: usize, w: usize },
    /// Thin plate spline. The smoothing factor `s >= 0` puts `s d^2` on the diagonal, `d` the mean distance of
    /// the scaled points (OriginLab's published formula); 0 makes the surface go through the points.
    ThinPlateSpline { smoothing: f64 },
    /// Ordinary Kriging with the variogram `gamma(h) = h^lambda`, over the points near each query as OriginLab's
    /// `ocmath_2d_kriging_scat` page describes them: a `radius` of `r` holds about `(4 r)^2` evenly spread points
    /// (see `kriging_unit`), it is enlarged in a quarter round the query that has fewer than `min_points` points
    /// until it has them (or all the quarter can give), and at most `max_points` of each quarter are used.
    Kriging { lambda: f64, radius: f64, min_points: usize, max_points: usize },
    /// Weights `1 / (3 d^2 + 1)` over the points within `radius`.
    WeightedAverage { radius: f64 },
}

impl Method {
    /// The neighbour counts Origin's matrices come from: the published defaults of `xyz_shep` (13 and 19). The
    /// NAG routine `xyz_shep_nag`, which Origin's window is documented to call, takes 18 and 9 with fixed radii
    /// and is not what Argos computes.
    pub const SHEPARD: Method = Method::Shepard { q: 13, w: 19 };
    pub const RENKA_CLINE: Method = Method::RenkaCline { q: 9 };
}

#[derive(Debug, Clone, PartialEq)]
pub enum GridError {
    TooFewPoints(usize),
    TooManyPoints(usize),
    TooMuchWork,
    Collinear,
    BadParameter(&'static str),
    Singular,
}

impl std::fmt::Display for GridError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            GridError::TooFewPoints(n) => write!(f, "at least {n} points are needed"),
            GridError::TooManyPoints(n) => write!(f, "more than {n} points are too many for this method"),
            GridError::TooMuchWork => {
                f.write_str("too many points and grid cells for this method; use a smaller matrix")
            }
            GridError::Collinear => f.write_str("the points lie on a line, so they enclose no area"),
            GridError::BadParameter(m) => f.write_str(m),
            GridError::Singular => {
                f.write_str("the system of equations is singular; are some points almost in the same place?")
            }
        }
    }
}

impl std::error::Error for GridError {}

/// The points with the unit-square scaling.
#[derive(Debug, Clone)]
struct Scaled {
    x0: f64,
    y0: f64,
    sx: f64,
    sy: f64,
    p: Vec<(f64, f64)>,
    z: Vec<f64>,
}

impl Scaled {
    fn unit(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.x0) / self.sx, (y - self.y0) / self.sy)
    }
}

enum Kind {
    Nearest,
    RenkaCline(Box<Triangulated>),
    Shepard { quad: Vec<[f64; 5]>, rw: Vec<f64> },
    Tps { w: Vec<f64> },
    Kriging(Kriging),
    WeightedAverage { radius: f64 },
}

/// A surface made from points; see [`Method`].
pub struct Surface {
    s: Scaled,
    kind: Kind,
}

fn distance(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

impl Surface {
    /// `points` are (x, y, z), finite and at distinct places (see [`merge_duplicates`]; the thin plate spline
    /// with smoothing also takes points in the same place). `queries` is how often [`Surface::at`] will be
    /// called, to refuse jobs that would take too long.
    pub fn new(points: &[(f64, f64, f64)], method: Method, queries: usize) -> Result<Surface, GridError> {
        let need = match method {
            Method::Nearest | Method::WeightedAverage { .. } => 1,
            _ => 3,
        };
        if points.len() < need {
            return Err(GridError::TooFewPoints(need));
        }
        let limit = match method {
            Method::ThinPlateSpline { .. } | Method::Kriging { .. } => MAX_DENSE_POINTS,
            _ => MAX_POINTS,
        };
        if points.len() > limit {
            return Err(GridError::TooManyPoints(limit));
        }
        if points.len() as f64 * queries as f64 > MAX_WORK {
            return Err(GridError::TooMuchWork);
        }
        let range = |v: fn(&(f64, f64, f64)) -> f64| {
            points.iter().map(v).fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)))
        };
        let (x0, x1) = range(|p| p.0);
        let (y0, y1) = range(|p| p.1);
        let flat = matches!(method, Method::Nearest | Method::WeightedAverage { .. } | Method::Kriging { .. });
        if !flat && (x1 == x0 || y1 == y0) {
            return Err(GridError::Collinear);
        }
        // With all points on a line along an axis that axis needs no scaling.
        let (sx, sy) = (if x1 > x0 { x1 - x0 } else { 1.0 }, if y1 > y0 { y1 - y0 } else { 1.0 });
        let s = Scaled {
            x0,
            y0,
            sx,
            sy,
            p: points.iter().map(|p| ((p.0 - x0) / sx, (p.1 - y0) / sy)).collect(),
            z: points.iter().map(|p| p.2).collect(),
        };
        // Points on a slanted line enclose no area either; a surface through them would be set by rounding noise.
        if matches!(method, Method::Shepard { .. } | Method::ThinPlateSpline { .. })
            && crate::xyzarea::convex_hull_area(&s.p) <= 1e-13
        {
            return Err(GridError::Collinear);
        }
        let kind = match method {
            Method::Nearest => Kind::Nearest,
            Method::WeightedAverage { radius } => {
                if radius.is_nan() || radius <= 0.0 {
                    return Err(GridError::BadParameter("the search radius must be above 0"));
                }
                Kind::WeightedAverage { radius }
            }
            Method::RenkaCline { q } => {
                if q < 1 {
                    return Err(GridError::BadParameter("the number of neighbours must be at least 1"));
                }
                Kind::RenkaCline(Box::new(Triangulated::new(&s, q)?))
            }
            Method::Shepard { q, w } => {
                if q < 1 || w < 1 {
                    return Err(GridError::BadParameter("the locality factors must be at least 1"));
                }
                let near = neighbours(&s.p, q.max(w));
                let quad = (0..s.p.len()).map(|k| quadratic(&s, &near[k], k, q)).collect();
                let rw = near.iter().map(|n| radius_of(n, w)).collect();
                Kind::Shepard { quad, rw }
            }
            Method::ThinPlateSpline { smoothing } => {
                if !(smoothing.is_finite() && smoothing >= 0.0) {
                    return Err(GridError::BadParameter("the smoothing factor must be 0 or more"));
                }
                Kind::Tps { w: thin_plate(&s, smoothing)? }
            }
            Method::Kriging { lambda, radius, min_points, max_points } => {
                if !(lambda > 0.0 && lambda < 2.0) {
                    return Err(GridError::BadParameter("the smoothing factor (lambda) must be between 0 and 2"));
                }
                if radius.is_nan() || radius <= 0.0 {
                    return Err(GridError::BadParameter("the search radius must be above 0"));
                }
                if max_points < 1 || max_points < min_points {
                    return Err(GridError::BadParameter("the maximum points must be at least the minimum points"));
                }
                Kind::Kriging(Kriging::new(&s, lambda, radius, min_points, max_points)?)
            }
        };
        Ok(Surface { s, kind })
    }

    /// Refuses a job that would take too long, from the points each query really uses (Kriging solves a system
    /// for every new set of them). Call it with all the places before reading them.
    pub fn check_work(&self, queries: impl Iterator<Item = (f64, f64)>) -> Result<(), GridError> {
        let Kind::Kriging(k) = &self.kind else { return Ok(()) };
        let (mut last, mut work) = (Vec::new(), 0.0);
        for (x, y) in queries {
            let used = k.used(&self.s, self.s.unit(x, y));
            if used != last {
                work += (used.len() as f64).powi(3) / 3.0;
                if work > MAX_SOLVE_WORK {
                    return Err(GridError::TooMuchWork);
                }
                last = used;
            }
        }
        Ok(())
    }

    /// The surface at (x, y); NaN where the method has no value.
    pub fn at(&mut self, x: f64, y: f64) -> f64 {
        if !(x.is_finite() && y.is_finite()) {
            return f64::NAN;
        }
        let s = &self.s;
        let q = s.unit(x, y);
        match &mut self.kind {
            Kind::Nearest => {
                let mut best = (f64::INFINITY, f64::NAN);
                for (p, z) in s.p.iter().zip(&s.z) {
                    let d = distance(q, *p);
                    if d < best.0 {
                        best = (d, *z);
                    }
                }
                best.1
            }
            Kind::WeightedAverage { radius } => {
                let (mut sum, mut weights) = (0.0, 0.0);
                for (p, z) in s.p.iter().zip(&s.z) {
                    let d = distance(q, *p);
                    if d <= *radius {
                        let w = 1.0 / (3.0 * d * d + 1.0);
                        sum += w * z;
                        weights += w;
                    }
                }
                if weights > 0.0 { sum / weights } else { f64::NAN }
            }
            Kind::RenkaCline(t) => t.at(s, q),
            Kind::Shepard { quad, rw } => {
                let (mut sum, mut weights) = (0.0, 0.0);
                for (k, p) in s.p.iter().enumerate() {
                    let d = distance(q, *p);
                    if d == 0.0 {
                        return s.z[k];
                    }
                    if d < rw[k] {
                        let u = (rw[k] - d) / (rw[k] * d);
                        let w = u * u;
                        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
                        let c = quad[k];
                        let v = c[0] * dx * dx + c[1] * dx * dy + c[2] * dy * dy + c[3] * dx + c[4] * dy + s.z[k];
                        sum += w * v;
                        weights += w;
                    }
                }
                if weights > 0.0 { sum / weights } else { f64::NAN }
            }
            Kind::Tps { w } => {
                let n = s.p.len();
                let mut v = w[n] + w[n + 1] * q.0 + w[n + 2] * q.1;
                for (i, p) in s.p.iter().enumerate() {
                    v += w[i] * tps_kernel(q, *p);
                }
                v
            }
            Kind::Kriging(k) => k.at(s, q),
        }
    }
}

/// Every point's distances to the others, nearest first, as (distance, index): the `count` nearest ones, and
/// at least 64 for the fits that have to reach further.
fn neighbours(p: &[(f64, f64)], count: usize) -> Vec<Vec<(f64, usize)>> {
    (0..p.len())
        .map(|k| {
            let mut v: Vec<(f64, usize)> =
                (0..p.len()).filter(|&i| i != k).map(|i| (distance(p[i], p[k]), i)).collect();
            // Only the first ones are ever used; sorting all of them would take most of the time.
            nearest(&mut v, count.max(64));
            v.shrink_to_fit();
            v
        })
        .collect()
}

/// Keeps the `count` entries that are first by (distance, index), in that order.
fn nearest(v: &mut Vec<(f64, usize)>, count: usize) {
    let order = |a: &(f64, usize), b: &(f64, usize)| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1));
    if v.len() > count {
        v.select_nth_unstable_by(count, order);
        v.truncate(count);
    }
    v.sort_unstable_by(order);
}

/// The radius of a node for the neighbour count `count`: the distance of its `count`-th nearest other node (the
/// farthest one when there are fewer). Nodes strictly inside are used.
fn radius_of(near: &[(f64, usize)], count: usize) -> f64 {
    near[count.min(near.len()) - 1].0
}

/// The quadratic `c0 dx^2 + c1 dx dy + c2 dy^2 + c3 dx + c4 dy` (+ z of the node) fitted to the nodes around
/// node `k` by least squares with weights `((R - d) / (R d))^2`.
fn quadratic(s: &Scaled, near: &[(f64, usize)], k: usize, count: usize) -> [f64; 5] {
    let r = radius_of(near, count.min(near.len()));
    let used: Vec<(f64, f64, f64, f64)> = near
        .iter()
        .take_while(|(d, _)| *d < r)
        .map(|&(d, i)| {
            let u = (r - d) / (r * d);
            (s.p[i].0 - s.p[k].0, s.p[i].1 - s.p[k].1, s.z[i] - s.z[k], u.abs())
        })
        .collect();
    let solve = |used: &[(f64, f64, f64, f64)], terms: usize| -> Option<[f64; 5]> {
        let rows: Vec<[f64; 6]> = used
            .iter()
            .map(|&(dx, dy, dz, w)| {
                let all = if terms == 5 { [dx * dx, dx * dy, dy * dy, dx, dy] } else { [dx, dy, 0.0, 0.0, 0.0] };
                [all[0] * w, all[1] * w, all[2] * w, all[3] * w, all[4] * w, dz * w]
            })
            .collect();
        let c = least_squares(rows, terms)?;
        Some(if terms == 5 { c } else { [0.0, 0.0, 0.0, c[0], c[1]] })
    };
    if let Some(c) = solve(&used, 5) {
        return c;
    }
    // Too few nodes inside the radius or nodes on a line: all known neighbours with equal weight, then a plane.
    let all: Vec<(f64, f64, f64, f64)> =
        near.iter().map(|&(_, i)| (s.p[i].0 - s.p[k].0, s.p[i].1 - s.p[k].1, s.z[i] - s.z[k], 1.0)).collect();
    solve(&all, 5).or_else(|| solve(&all, 2)).unwrap_or([0.0; 5])
}

/// Least squares of the rows `[a0 .. a_{n-1}, .., b]` (b in place 5) by Householder QR; `None` when the columns are
/// dependent.
fn least_squares(mut rows: Vec<[f64; 6]>, n: usize) -> Option<[f64; 5]> {
    let m = rows.len();
    if m < n {
        return None;
    }
    let scale: Vec<f64> = (0..n).map(|j| rows.iter().map(|r| r[j] * r[j]).sum::<f64>().sqrt()).collect();
    for j in 0..n {
        let norm = rows[j..].iter().map(|r| r[j] * r[j]).sum::<f64>().sqrt();
        if norm.is_nan() || norm <= 1e-10 * scale[j] || norm == 0.0 {
            return None;
        }
        let alpha = if rows[j][j] > 0.0 { -norm } else { norm };
        let mut v: Vec<f64> = rows[j..].iter().map(|r| r[j]).collect();
        v[0] -= alpha;
        let vv: f64 = v.iter().map(|a| a * a).sum();
        if vv > 0.0 {
            for c in j..6 {
                let dot: f64 = v.iter().zip(&rows[j..]).map(|(a, r)| a * r[c]).sum();
                let f = 2.0 * dot / vv;
                for (a, r) in v.iter().zip(&mut rows[j..]) {
                    r[c] -= f * a;
                }
            }
        }
    }
    let mut x = [0.0; 5];
    for i in (0..n).rev() {
        let s: f64 = (i + 1..n).map(|k| rows[i][k] * x[k]).sum();
        x[i] = (rows[i][5] - s) / rows[i][i];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// The Delaunay triangles of the points with the gradient at every point.
struct Triangulated {
    tris: Vec<[usize; 3]>,
    grad: Vec<(f64, f64)>,
    /// Sides of the border of the triangulation.
    hull: Vec<(usize, usize)>,
    /// The triangles whose bounding box touches each cell of a `side` x `side` grid over the unit square.
    buckets: Vec<Vec<usize>>,
    side: usize,
}

impl Triangulated {
    fn new(s: &Scaled, q: usize) -> Result<Triangulated, GridError> {
        let tris = delaunay(&s.p).map_err(|_| GridError::Collinear)?;
        let near = neighbours(&s.p, q);
        let grad = (0..s.p.len())
            .map(|k| {
                let c = quadratic(s, &near[k], k, q);
                (c[3], c[4])
            })
            .collect();
        let mut sides = std::collections::HashMap::new();
        for t in &tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *sides.entry((a.min(b), a.max(b))).or_insert(0) += 1;
            }
        }
        let mut hull: Vec<(usize, usize)> = sides.iter().filter(|(_, n)| **n == 1).map(|(e, _)| *e).collect();
        hull.sort_unstable();
        let side = ((tris.len() as f64 / 2.0).sqrt().ceil() as usize).clamp(1, 200);
        let mut buckets = vec![Vec::new(); side * side];
        let cell = |v: f64| ((v * side as f64).floor().max(0.0) as usize).min(side - 1);
        for (i, t) in tris.iter().enumerate() {
            let (xs, ys) = (t.map(|k| s.p[k].0), t.map(|k| s.p[k].1));
            let min = |v: [f64; 3]| v[0].min(v[1]).min(v[2]);
            let max = |v: [f64; 3]| v[0].max(v[1]).max(v[2]);
            for row in cell(min(ys) - 1e-9)..=cell(max(ys) + 1e-9) {
                for col in cell(min(xs) - 1e-9)..=cell(max(xs) + 1e-9) {
                    buckets[row * side + col].push(i);
                }
            }
        }
        Ok(Triangulated { tris, grad, hull, buckets, side })
    }

    /// The barycentric coordinates of `q` in triangle `t`.
    fn barycentric(s: &Scaled, t: [usize; 3], q: (f64, f64)) -> [f64; 3] {
        let [a, b, c] = t.map(|k| s.p[k]);
        let det = (b.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (b.1 - a.1);
        let l1 = ((q.0 - a.0) * (c.1 - a.1) - (c.0 - a.0) * (q.1 - a.1)) / det;
        let l2 = ((b.0 - a.0) * (q.1 - a.1) - (q.0 - a.0) * (b.1 - a.1)) / det;
        [1.0 - l1 - l2, l1, l2]
    }

    /// The triangle that holds `q`, when one does.
    fn locate(&self, s: &Scaled, q: (f64, f64)) -> Option<usize> {
        if !(-1e-9..=1.0 + 1e-9).contains(&q.0) || !(-1e-9..=1.0 + 1e-9).contains(&q.1) {
            return None;
        }
        let cell = |v: f64| ((v * self.side as f64).floor().max(0.0) as usize).min(self.side - 1);
        self.buckets[cell(q.1) * self.side + cell(q.0)]
            .iter()
            .copied()
            .find(|&i| Self::barycentric(s, self.tris[i], q).iter().all(|&l| l >= -1e-12))
    }

    /// Whether `q` is inside the border of the points (on it counts).
    fn holds(&self, s: &Scaled, q: (f64, f64)) -> bool {
        self.locate(s, q).is_some()
    }

    fn at(&self, s: &Scaled, q: (f64, f64)) -> f64 {
        if let Some(i) = self.locate(s, q) {
            let t = self.tris[i];
            return clough_tocher(t.map(|k| s.p[k]), t.map(|k| s.z[k]), t.map(|k| self.grad[k]), q);
        }
        // Outside: the tangent plane of the surface at the nearest point of the border.
        let mut best = (f64::INFINITY, f64::NAN);
        for &(i, j) in &self.hull {
            let (a, b) = (s.p[i], s.p[j]);
            let e = (b.0 - a.0, b.1 - a.1);
            let len2 = e.0 * e.0 + e.1 * e.1;
            let t = (((q.0 - a.0) * e.0 + (q.1 - a.1) * e.1) / len2).clamp(0.0, 1.0);
            let foot = (a.0 + t * e.0, a.1 + t * e.1);
            let d = distance(q, foot);
            if d >= best.0 {
                continue;
            }
            // Cubic Hermite along the side; the slope across it goes linearly from end to end.
            let (gi, gj) = (self.grad[i], self.grad[j]);
            let (si, sj) = (gi.0 * e.0 + gi.1 * e.1, gj.0 * e.0 + gj.1 * e.1);
            let (fi, fj) = (s.z[i], s.z[j]);
            let (t2, t3) = (t * t, t * t * t);
            let value = (2.0 * t3 - 3.0 * t2 + 1.0) * fi
                + (t3 - 2.0 * t2 + t) * si
                + (-2.0 * t3 + 3.0 * t2) * fj
                + (t3 - t2) * sj;
            let along = (6.0 * t2 - 6.0 * t) * fi
                + (3.0 * t2 - 4.0 * t + 1.0) * si
                + (-6.0 * t2 + 6.0 * t) * fj
                + (3.0 * t2 - 2.0 * t) * sj;
            let normal = (-e.1 / len2.sqrt(), e.0 / len2.sqrt());
            let across = (1.0 - t) * (gi.0 * normal.0 + gi.1 * normal.1) + t * (gj.0 * normal.0 + gj.1 * normal.1);
            let slope = (along * e.0 / len2 + across * normal.0, along * e.1 / len2 + across * normal.1);
            best = (d, value + slope.0 * (q.0 - foot.0) + slope.1 * (q.1 - foot.1));
        }
        best.1
    }
}

/// The C1 cubic on a triangle that takes the values `f` and gradients `g` at its corners, with a slope across each
/// side that changes linearly (Clough and Tocher's element, split at the barycentre), read at `q` inside.
fn clough_tocher(v: [(f64, f64); 3], f: [f64; 3], g: [(f64, f64); 3], q: (f64, f64)) -> f64 {
    let centre = ((v[0].0 + v[1].0 + v[2].0) / 3.0, (v[0].1 + v[1].1 + v[2].1) / 3.0);
    // Bezier points: `edge[k][j]` next to corner k on the side to corner j, `inner[k]` next to corner k on the
    // line to the centre.
    let toward = |k: usize, to: (f64, f64)| f[k] + (g[k].0 * (to.0 - v[k].0) + g[k].1 * (to.1 - v[k].1)) / 3.0;
    let edge: [[f64; 3]; 3] = std::array::from_fn(|k| std::array::from_fn(|j| toward(k, v[j])));
    let inner: [f64; 3] = std::array::from_fn(|k| toward(k, centre));
    // The middle point of the cubic face on the side opposite corner k.
    let mut face = [0.0; 3];
    for (k, middle) in face.iter_mut().enumerate() {
        let (a, b) = ((k + 1) % 3, (k + 2) % 3);
        let e = (v[b].0 - v[a].0, v[b].1 - v[a].1);
        let len2 = e.0 * e.0 + e.1 * e.1;
        let h = (centre.0 - v[a].0, centre.1 - v[a].1);
        let t = (h.0 * e.0 + h.1 * e.1) / len2;
        let across = (h.0 - t * e.0, h.1 - t * e.1);
        // The slope toward the centre at the middle of the side, along the normal of the side (from the point
        // `(1 - t) v_a + t v_b` under the centre), is the mean of the end slopes.
        let toward_centre = ((g[a].0 + g[b].0) * across.0 + (g[a].1 + g[b].1) * across.1) / 2.0;
        let (b1, b2) = (edge[a][b], edge[b][a]);
        let q0 = inner[a] - ((1.0 - t) * f[a] + t * edge[a][b]);
        let q2 = inner[b] - ((1.0 - t) * edge[b][a] + t * f[b]);
        let q1 = (toward_centre / 3.0 - 0.25 * q0 - 0.25 * q2) / 0.5;
        *middle = q1 + (1.0 - t) * b1 + t * b2;
    }
    // With the centre at the barycentre each inner point is a mean of three, and the centre of those.
    let second: [f64; 3] = std::array::from_fn(|k| (inner[k] + face[(k + 1) % 3] + face[(k + 2) % 3]) / 3.0);
    let top = second.iter().sum::<f64>() / 3.0;
    let det = (v[1].0 - v[0].0) * (v[2].1 - v[0].1) - (v[2].0 - v[0].0) * (v[1].1 - v[0].1);
    let l1 = ((q.0 - v[0].0) * (v[2].1 - v[0].1) - (v[2].0 - v[0].0) * (q.1 - v[0].1)) / det;
    let l2 = ((v[1].0 - v[0].0) * (q.1 - v[0].1) - (q.0 - v[0].0) * (v[1].1 - v[0].1)) / det;
    let w = [1.0 - l1 - l2, l1, l2];
    // The part of the triangle that holds q is opposite the corner with the smallest coordinate.
    let k = (0..3).min_by(|&i, &j| w[i].total_cmp(&w[j])).unwrap_or(0);
    let (a, b) = ((k + 1) % 3, (k + 2) % 3);
    let (lc, la, lb) = (3.0 * w[k], w[a] - w[k], w[b] - w[k]);
    la * la * la * f[a]
        + lb * lb * lb * f[b]
        + lc * lc * lc * top
        + 3.0 * (la * la * lb * edge[a][b] + la * lb * lb * edge[b][a])
        + 3.0 * (la * la * lc * inner[a] + lb * lb * lc * inner[b])
        + 3.0 * (la * lc * lc * second[a] + lb * lc * lc * second[b])
        + 6.0 * la * lb * lc * face[k]
}

/// `r^2 ln r` of the distance of two points, 0 for the same point.
fn tps_kernel(a: (f64, f64), b: (f64, f64)) -> f64 {
    let r2 = (a.0 - b.0).powi(2) + (a.1 - b.1).powi(2);
    if r2 > 0.0 { 0.5 * r2 * r2.ln() } else { 0.0 }
}

/// The weights and the plane `[w_1 .. w_n, a, b, c]` of the thin plate spline.
fn thin_plate(s: &Scaled, smoothing: f64) -> Result<Vec<f64>, GridError> {
    let u = &s.p;
    let m = u.len() + 3;
    let smooth = if smoothing > 0.0 {
        let mean = mean_distance(u) * (u.len() - 1) as f64 / u.len() as f64;
        smoothing * mean * mean
    } else {
        0.0
    };
    let mut a = vec![0.0; m * m];
    let mut rhs = vec![0.0; m];
    for i in 0..u.len() {
        for j in 0..u.len() {
            a[i * m + j] = tps_kernel(u[i], u[j]) + if i == j { smooth } else { 0.0 };
        }
        for (k, v) in [1.0, u[i].0, u[i].1].into_iter().enumerate() {
            a[i * m + u.len() + k] = v;
            a[(u.len() + k) * m + i] = v;
        }
        rhs[i] = s.z[i];
    }
    solve(&mut a, &mut rhs, m).ok_or(GridError::Singular)
}

/// The mean distance of two of the points (at least two of them).
fn mean_distance(p: &[(f64, f64)]) -> f64 {
    let mut sum = 0.0;
    for (i, a) in p.iter().enumerate() {
        sum += p[i + 1..].iter().map(|b| distance(*a, *b)).sum::<f64>();
    }
    sum / (p.len() as f64 * (p.len() - 1) as f64 / 2.0)
}

/// The length of one unit of Kriging's search radius in the unit square, for `n` points.
///
/// OriginLab's `ocmath_2d_kriging_scat` page calls the unit twice the mean distance of two points, and says that
/// a radius then evaluates a place from about `(4 radius)^2` points. Over all pairs the mean distance would make
/// the default radius 2 reach every point, against the second statement. Argos takes the second one: a circle of
/// one unit times the radius holds `(4 radius)^2` of `n` evenly spread points.
fn kriging_unit(n: usize) -> f64 {
    4.0 / (std::f64::consts::PI * n as f64).sqrt()
}

/// Ordinary Kriging with `gamma(h) = h^lambda`, in the dual form: the estimate is `alpha . gamma(q) + mean`.
struct Kriging {
    lambda: f64,
    /// The search radius as a distance in the unit square.
    radius: f64,
    min_points: usize,
    max_points: usize,
    /// The points of the last system and its weights (neighbouring queries often use the same ones).
    last: Option<(Vec<usize>, Option<Vec<f64>>)>,
}

impl Kriging {
    fn new(s: &Scaled, lambda: f64, radius: f64, min_points: usize, max_points: usize) -> Result<Kriging, GridError> {
        let radius = radius * kriging_unit(s.p.len());
        let mut k = Kriging { lambda, radius, min_points, max_points, last: None };
        // With a radius that reaches every point from anywhere the one system is checked now.
        let span = s.p.iter().fold((0.0f64, 0.0f64), |m, p| (m.0.max(p.0), m.1.max(p.1)));
        if radius >= span.0.hypot(span.1) && s.p.len() <= max_points {
            let every: Vec<usize> = (0..s.p.len()).collect();
            let weights = k.weights(s, &every).ok_or(GridError::Singular)?;
            k.last = Some((every, Some(weights)));
        }
        Ok(k)
    }

    /// The points used at `q`, in the order of their index.
    fn used(&self, s: &Scaled, q: (f64, f64)) -> Vec<usize> {
        let mut quarters: [Vec<(f64, usize)>; 4] = Default::default();
        for (i, p) in s.p.iter().enumerate() {
            let (dx, dy) = (p.0 - q.0, p.1 - q.1);
            // Each half axis belongs to one quarter; a point at the query itself to the first.
            let k = if dx > 0.0 && dy >= 0.0 || dx == 0.0 && dy == 0.0 {
                0
            } else if dx <= 0.0 && dy > 0.0 {
                1
            } else if dx < 0.0 {
                2
            } else {
                3
            };
            quarters[k].push((dx.hypot(dy), i));
        }
        // In a quarter with too few points within the radius it is enlarged until the quarter has the minimum, or
        // all it can give (a quarter outside the data stays empty and does not pull in points from far away).
        let mut used = Vec::new();
        for v in &mut quarters {
            let mut radius = self.radius;
            if self.min_points > 0 && v.len() >= self.min_points {
                let (_, nth, _) = v.select_nth_unstable_by(self.min_points - 1, |a, b| a.0.total_cmp(&b.0));
                radius = radius.max(nth.0);
            } else if self.min_points > 0 {
                radius = f64::INFINITY;
            }
            v.retain(|p| p.0 <= radius);
            nearest(v, self.max_points);
            used.extend(v.iter().map(|p| p.1));
        }
        used.sort_unstable();
        used
    }

    /// Solves `[G 1; 1' 0] [alpha; m] = [z; 0]` for the points `used`.
    fn weights(&self, s: &Scaled, used: &[usize]) -> Option<Vec<f64>> {
        let n = used.len();
        let m = n + 1;
        let mut a = vec![0.0; m * m];
        let mut rhs = vec![0.0; m];
        for (r, &i) in used.iter().enumerate() {
            for (c, &j) in used.iter().enumerate() {
                a[r * m + c] = distance(s.p[i], s.p[j]).powf(self.lambda);
            }
            a[r * m + n] = 1.0;
            a[n * m + r] = 1.0;
            rhs[r] = s.z[i];
        }
        solve(&mut a, &mut rhs, m)
    }

    fn at(&mut self, s: &Scaled, q: (f64, f64)) -> f64 {
        let used = self.used(s, q);
        if used.is_empty() {
            return f64::NAN;
        }
        if self.last.as_ref().is_none_or(|l| l.0 != used) {
            let weights = self.weights(s, &used);
            self.last = Some((used, weights));
        }
        let Some((used, Some(w))) = &self.last else { return f64::NAN };
        let n = used.len();
        w[n] + used.iter().zip(w).map(|(&i, a)| a * distance(q, s.p[i]).powf(self.lambda)).sum::<f64>()
    }
}

/// Solves `a x = b` (`a` is `m` x `m`, row-major) by elimination with partial pivoting; `None` when singular.
pub fn solve(a: &mut [f64], b: &mut [f64], m: usize) -> Option<Vec<f64>> {
    for col in 0..m {
        let piv = (col..m).max_by(|&i, &j| a[i * m + col].abs().total_cmp(&a[j * m + col].abs()))?;
        if a[piv * m + col].abs() < 1e-300 {
            return None;
        }
        if piv != col {
            for k in 0..m {
                a.swap(piv * m + k, col * m + k);
            }
            b.swap(piv, col);
        }
        for i in col + 1..m {
            let f = a[i * m + col] / a[col * m + col];
            if f != 0.0 {
                for k in col..m {
                    a[i * m + k] -= f * a[col * m + k];
                }
                b[i] -= f * b[col];
            }
        }
    }
    let mut x = vec![0.0; m];
    for i in (0..m).rev() {
        let s: f64 = (i + 1..m).map(|k| a[i * m + k] * x[k]).sum();
        x[i] = (b[i] - s) / a[i * m + i];
    }
    x.iter().all(|v| v.is_finite()).then_some(x)
}

/// Whether `q` lies inside the border of the points (on it counts), for "no extrapolation outside the boundary".
pub struct Boundary {
    s: Scaled,
    t: Triangulated,
}

impl Boundary {
    pub fn new(points: &[(f64, f64, f64)]) -> Result<Boundary, GridError> {
        // The distinct places only; the values do not matter.
        let merged = merge_duplicates(points, 0.0, 0.0, Duplicates::Mean);
        let surface = Surface::new(&merged, Method::Nearest, 0)?;
        let s = surface.s;
        let t = Triangulated::new(&s, 1)?;
        Ok(Boundary { s, t })
    }

    pub fn holds(&self, x: f64, y: f64) -> bool {
        self.t.holds(&self.s, self.s.unit(x, y))
    }
}

/// What the Z values of points in the same place become.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Duplicates {
    #[default]
    Mean,
    Median,
    Maximum,
    Minimum,
    Sum,
}

impl Duplicates {
    pub const ALL: [Duplicates; 5] =
        [Duplicates::Mean, Duplicates::Median, Duplicates::Maximum, Duplicates::Minimum, Duplicates::Sum];

    pub fn label(self) -> &'static str {
        match self {
            Duplicates::Mean => "Mean",
            Duplicates::Median => "Median",
            Duplicates::Maximum => "Maximum",
            Duplicates::Minimum => "Minimum",
            Duplicates::Sum => "Sum",
        }
    }

    /// The one value the Z values at one place become.
    pub fn combine(self, mut z: Vec<f64>) -> f64 {
        z.sort_by(f64::total_cmp);
        let n = z.len();
        match self {
            Duplicates::Mean => z.iter().sum::<f64>() / n as f64,
            Duplicates::Median => (z[(n - 1) / 2] + z[n / 2]) / 2.0,
            Duplicates::Maximum => z[n - 1],
            Duplicates::Minimum => z[0],
            Duplicates::Sum => z.iter().sum(),
        }
    }
}

/// The group of each value: neighbours in sorted order within the tolerance `|a - b| < tol |a + b|` (or equal)
/// are one group, which takes the first value of the group.
fn groups(values: impl Iterator<Item = f64>, tol: f64) -> Vec<f64> {
    let v: Vec<f64> = values.collect();
    let mut order: Vec<usize> = (0..v.len()).collect();
    order.sort_by(|&a, &b| v[a].total_cmp(&v[b]));
    let mut out = v.clone();
    let mut first = f64::NAN;
    let mut last = f64::NAN;
    for i in order {
        let same = v[i] == last || (v[i] - last).abs() < tol * (v[i] + last).abs();
        if !same {
            first = v[i];
        }
        last = v[i];
        out[i] = first;
    }
    out
}

/// Points whose X and Y are both the same within the tolerances become one point, at the place of the first, in
/// the order of the first appearance.
pub fn merge_duplicates(points: &[(f64, f64, f64)], tol_x: f64, tol_y: f64, how: Duplicates) -> Vec<(f64, f64, f64)> {
    let gx = groups(points.iter().map(|p| p.0), tol_x);
    let gy = groups(points.iter().map(|p| p.1), tol_y);
    let mut index = std::collections::HashMap::new();
    let mut made: Vec<((f64, f64), Vec<f64>)> = Vec::new();
    for (i, p) in points.iter().enumerate() {
        // +0.0 and -0.0 are the same place.
        let key = ((gx[i] + 0.0).to_bits(), (gy[i] + 0.0).to_bits());
        let k = *index.entry(key).or_insert_with(|| {
            made.push(((p.0, p.1), Vec::new()));
            made.len() - 1
        });
        made[k].1.push(p.2);
    }
    made.into_iter().map(|((x, y), z)| (x, y, how.combine(z))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_neighbours_are_those_of_a_full_sort() {
        // Many equal distances: the index decides.
        let all: Vec<(f64, usize)> = (0..500).map(|i| (((i * 7) % 13) as f64, i)).collect();
        let mut sorted = all.clone();
        sorted.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for count in [1, 64, 500, 900] {
            let mut v = all.clone();
            nearest(&mut v, count);
            assert_eq!(v, sorted[..count.min(500)], "{count}");
        }
    }

    #[test]
    fn kriging_takes_the_points_of_each_quarter() {
        // A 9 x 9 lattice in the unit square, spacing 1/8.
        let p: Vec<(f64, f64, f64)> = (0..81).map(|i| ((i % 9) as f64, (i / 9) as f64, 1.0)).collect();
        let used = |radius, min_points, max_points, q| {
            let method = Method::Kriging { lambda: 1.0, radius, min_points, max_points };
            let surface = Surface::new(&p, method, 1).unwrap();
            let Kind::Kriging(k) = &surface.kind else { unreachable!() };
            k.used(&surface.s, q).len()
        };
        // Without a minimum only the radius counts; a minimum of 3 enlarges it in each quarter.
        assert_eq!(used(0.01, 0, 100, (0.5, 0.5)), 1);
        assert_eq!(used(0.01, 3, 100, (0.5, 0.5)), 12);
        // At a corner three quarters have few or no points; they do not pull in the whole data.
        assert!(used(0.01, 3, 100, (0.0, 0.0)) < 20);
        // A radius that reaches everything, and at most 5 of each quarter.
        assert_eq!(used(10.0, 3, 100, (0.5, 0.5)), 81);
        assert_eq!(used(10.0, 3, 5, (0.5, 0.5)), 20);
    }

    /// Evenly spread but scattered places in the unit square.
    fn spread(n: u32) -> Vec<(f64, f64, f64)> {
        (0..n)
            .map(|i| {
                let (x, y) = ((f64::from(i) * 0.618_033_988_7) % 1.0, (f64::from(i) * 0.754_877_666_2) % 1.0);
                (x, y, (6.0 * x).sin() + y)
            })
            .collect()
    }

    /// The default radius 2 evaluates a place from about (2 * 2 * 2)^2 = 64 points (`ocmath_2d_kriging_scat`),
    /// also for many points, so that the default job of a few hundred points on a large matrix is accepted.
    #[test]
    fn default_kriging_uses_about_sixty_four_points() {
        let method = Method::Kriging { lambda: 1.0, radius: 2.0, min_points: 10, max_points: 100 };
        let nodes = |g: u32| {
            (0..g * g).map(move |k| (f64::from(k % g) / f64::from(g - 1), f64::from(k / g) / f64::from(g - 1)))
        };
        for n in [500, 3000] {
            let surface = Surface::new(&spread(n), method, 10_000).unwrap();
            let Kind::Kriging(k) = &surface.kind else { unreachable!() };
            let centre = k.used(&surface.s, (0.5, 0.5)).len();
            assert!((55..=75).contains(&centre), "{n}: {centre}");
            for q in [(0.0, 0.0), (0.5, 0.0), (0.01, 0.5), (1.0, 1.0)] {
                let used = k.used(&surface.s, q).len();
                assert!((10..=75).contains(&used), "{n} at {q:?}: {used}");
            }
            assert_eq!(surface.check_work(nodes(100)), Ok(()), "{n}");
        }
    }
}

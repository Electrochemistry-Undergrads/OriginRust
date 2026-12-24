//! The least-squares circle or ellipse (axes along X and Y) of a set of points, by orthogonal distances.
//!
//! The curve is written as `A u^2 + B v^2 + D u + E v + F = 0` with coefficients of length 1 (a circle: `A = B` in equal
//! units). A circle of a huge radius is then a small `A`, a straight line is `A = 0`, and a parabola or a pair of
//! parallel lines, the ends of ellipses that grow without limit, are `A = 0` or `B = 0`: ordinary points where the
//! centre and the size of the curve have no finite values. The minimum is found from several starts with a
//! trust-region method: Gauss-Newton steps, and Newton steps near the end, because Gauss-Newton alone creeps where the
//! distances barely depend on the size of the curve.

use nalgebra::{DMatrix, DVector, Matrix3, SymmetricEigen, Vector3};

/// The most points used to try the starts; more points only take part in the last steps.
const SAMPLE: usize = 200;
/// Starts through as many points as the curve has parameters.
const DRAWS: u64 = 60;
/// A sum of squares within this part of another is not different from it.
const SAME: f64 = 1e-12;

/// `square[0] u^2 + square[1] v^2 + linear[0] u + linear[1] v + constant = 0`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Conic {
    pub(super) square: [f64; 2],
    pub(super) linear: [f64; 2],
    pub(super) constant: f64,
}

/// The nearest point of a conic.
#[derive(Debug, Clone, Copy)]
pub(super) struct Foot {
    /// The point in the coordinates of the conic.
    pub(super) at: [f64; 2],
    /// The gradient of the conic there, by the lengths.
    normal: [f64; 2],
    /// The length of the gradient.
    slope: f64,
    /// The distance, with the sign of the conic at the point.
    pub(super) distance: f64,
}

impl Foot {
    /// The change of the distance by parameter `j`: the centre, then the radius or the half axes.
    pub(super) fn by_parameter(&self, j: usize, circle: bool, centre: &[f64; 2], half: &[f64; 2]) -> f64 {
        let k = j % 2;
        match j {
            0 | 1 => -self.normal[k] / self.slope,
            _ if circle => -1.0,
            _ => -self.normal[k] / self.slope * (self.at[k] - centre[k]) / half[k],
        }
    }
}

impl Conic {
    fn value(&self, p: [f64; 2]) -> f64 {
        self.constant + (0..2).map(|k| (self.square[k] * p[k] + self.linear[k]) * p[k]).sum::<f64>()
    }

    /// Whether the curve has points (no squared radius below 0).
    fn is_real(&self) -> bool {
        let ([a, b], [d, e], f) = (self.square, self.linear, self.constant);
        if a == 0.0 && b == 0.0 {
            d != 0.0 || e != 0.0
        } else if (a == 0.0 && d == 0.0) || (b == 0.0 && e == 0.0) {
            d * d + e * e > 4.0 * (a + b) * f
        } else {
            d * d * b + e * e * a > 4.0 * a * b * f
        }
    }

    /// The nearest point to `p`, where a unit of `u` and `v` has the lengths `h`. The squares must not be negative,
    /// except in a circle.
    pub(super) fn foot(&self, p: [f64; 2], h: [f64; 2]) -> Option<Foot> {
        let q = self.value(p);
        let g = [0, 1].map(|k| (2.0 * self.square[k] * p[k] + self.linear[k]) / h[k]);
        let bend = [0, 1].map(|k| self.square[k] / (h[k] * h[k]));
        let steep = g[0].hypot(g[1]);
        if bend[0] == bend[1] {
            // The gradient has the same length everywhere on a circle.
            let slope = (steep * steep - 4.0 * bend[0] * q).sqrt();
            if !(slope > 0.0 && slope.is_finite()) {
                return None;
            }
            let distance = 2.0 * q / (slope + steep);
            let unit = if steep > 0.0 { [g[0] / steep, g[1] / steep] } else { [1.0, 0.0] };
            let at = [0, 1].map(|k| p[k] - distance * unit[k] / h[k]);
            return Some(Foot { at, normal: unit.map(|v| v * slope), slope, distance });
        }
        // The nearest point is p - t gradient / 2: one equation for t, falling and convex above t = -1 / (the larger
        // bend), so that Newton's method climbs to the root from any place below it.
        let m = usize::from(bend[1] > bend[0]);
        let o = 1 - m;
        let ratio = bend[o] / bend[m];
        let part = [g[0] * g[0] / 4.0, g[1] * g[1] / 4.0];
        // The root if only one direction with this bend and this gradient counted.
        let alone = |bend: f64, part: f64| {
            let root = (1.0 - q * bend / part).sqrt();
            if part > 0.0 && root > 0.0 { q / part / (root * (1.0 + root)) } else { f64::NEG_INFINITY }
        };
        let equation = |t: f64| {
            let (w, z) = (1.0 + t * bend[m], 1.0 + t * bend[o]);
            let f = q - part[m] * t * (1.0 + w) / (w * w) - part[o] * t * (1.0 + z) / (z * z);
            (f, -2.0 * (part[m] / (w * w * w) + part[o] / (z * z * z)))
        };
        let climb = |mut t: f64, equation: &dyn Fn(f64) -> (f64, f64)| {
            for _ in 0..200 {
                let (f, slope) = equation(t);
                let next = t - f / slope;
                if next.is_nan() || next - t <= 1e-16 * t.abs() {
                    break;
                }
                t = next;
            }
            t
        };
        let half = -0.5 / bend[m];
        let (t, w) = if q >= 0.0 || equation(half).0 > 0.0 {
            let low = alone(bend[o], part[0] + part[1]);
            let start = if q >= 0.0 { low.max(0.0) } else { low.max(alone(bend[m], part[m])).max(half) };
            let t = climb(start, &equation);
            (t, [1.0 + t * bend[0], 1.0 + t * bend[1]])
        } else {
            // Near the axis inside the curve t loses digits: solve for s = 1 + t bend instead.
            let other = |s: f64| {
                let (t, z) = ((s - 1.0) / bend[m], (1.0 - ratio) + s * ratio);
                (part[o] * t * (1.0 + z) / (z * z), 2.0 * part[o] / (z * z * z))
            };
            let s = if part[m] > 0.0 {
                climb(1.0 / (1.0 - q * bend[m] / part[m]).sqrt(), &|s| {
                    let (f, slope) = other(s);
                    let own = part[m] * (s * s - 1.0) / (bend[m] * s * s);
                    (q - own - f, -(2.0 * part[m] / (s * s * s) + slope) / bend[m])
                })
            } else {
                0.0
            };
            let mut w = [s; 2];
            w[o] = (1.0 - ratio) + s * ratio;
            if s == 0.0 {
                // On the axis, with two nearest points: take one.
                let t = -1.0 / bend[m];
                let along = (-(q - other(0.0).0) / bend[m]).max(0.0).sqrt();
                let mut step = [along; 2];
                step[o] = -t * g[o] / (2.0 * w[o]);
                let normal = [0, 1].map(|k| g[k] + 2.0 * bend[k] * step[k]);
                let slope = normal[0].hypot(normal[1]);
                let at = [p[0] + step[0] / h[0], p[1] + step[1] / h[1]];
                let distance = -step[0].hypot(step[1]);
                return (slope > 0.0 && distance.is_finite()).then_some(Foot { at, normal, slope, distance });
            }
            ((s - 1.0) / bend[m], w)
        };
        let normal = [g[0] / w[0], g[1] / w[1]];
        let slope = normal[0].hypot(normal[1]);
        let at = [0, 1].map(|k| p[k] - t * normal[k] / (2.0 * h[k]));
        let distance = t * slope / 2.0;
        (slope > 0.0 && distance.is_finite()).then_some(Foot { at, normal, slope, distance })
    }
}

/// Where the least-squares curve is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum End {
    /// A circle or an ellipse.
    Finite,
    /// The sum of squares falls to that of one of these as the curve grows without end.
    Line,
    Parabola,
    ParallelLines,
}

#[derive(Debug, Clone)]
pub(super) struct Solution {
    pub(super) conic: Conic,
    pub(super) feet: Vec<Foot>,
    pub(super) rss: f64,
    pub(super) iterations: usize,
    pub(super) converged: bool,
    pub(super) end: End,
    /// The sum of squares of the best curve found whose size along `u` (a circle: whose radius) or `v` is infinite.
    pub(super) ends: [Option<f64>; 2],
    /// Whether the points determine the curve: no other fits them equally well.
    pub(super) one: bool,
    /// The factor `L` of the inverse normal matrix `L L^T` of the finite parameters (centre and radius, or centre and
    /// half axes) in the coordinates of the points, by parameter; none where the points do not determine them.
    pub(super) spread: Option<DMatrix<f64>>,
}

/// One run of the search.
#[derive(Debug, Clone)]
struct Run {
    k: DVector<f64>,
    feet: Vec<Foot>,
    rss: f64,
    iterations: usize,
    converged: bool,
}

/// The change of the distances by the coefficients, on an orthonormal basis of the directions free to move.
struct Slopes {
    basis: DMatrix<f64>,
    size: DVector<f64>,
    /// The directions of the singular values, by basis vector.
    turn: DMatrix<f64>,
    /// The distances along them.
    along: DVector<f64>,
}

/// Points in units of their extent about their middle.
pub(super) struct Points {
    pub(super) at: Vec<[f64; 2]>,
    /// The lengths of the units.
    pub(super) unit: [f64; 2],
    pub(super) circle: bool,
}

impl Points {
    /// The number of coefficients.
    fn width(&self) -> usize {
        if self.circle { 4 } else { 5 }
    }

    fn conic(&self, k: &DVector<f64>) -> Conic {
        let n = k.len();
        Conic { square: [k[0], k[n - 4]], linear: [k[n - 3], k[n - 2]], constant: k[n - 1] }
    }

    /// The coefficients of a conic; `None` when it has no points.
    fn coefficients(&self, c: &Conic) -> Option<DVector<f64>> {
        let mut k = vec![c.square[0], c.square[1], c.linear[0], c.linear[1], c.constant];
        if self.circle {
            k.remove(1);
        }
        let k = DVector::from_vec(k);
        let size = k.norm();
        (c.is_real() && size > 0.0 && size.is_finite()).then(|| k / size)
    }

    fn feet(&self, k: &DVector<f64>) -> Option<Vec<Foot>> {
        let c = self.conic(k);
        if !c.is_real() {
            return None;
        }
        self.at.iter().map(|p| c.foot(*p, self.unit)).collect()
    }

    /// The change of a distance by each coefficient.
    fn slopes(&self, f: &Foot) -> [f64; 5] {
        let [u, v] = f.at;
        if self.circle {
            [(u * u + v * v) / f.slope, u / f.slope, v / f.slope, 1.0 / f.slope, 0.0]
        } else {
            [u * u / f.slope, v * v / f.slope, u / f.slope, v / f.slope, 1.0 / f.slope]
        }
    }

    /// The change of half the sum of squares of `distances` by the coefficients, with the slopes at `feet`.
    fn pull(&self, feet: &[Foot], distances: &[Foot]) -> DVector<f64> {
        let mut g = DVector::zeros(self.width());
        for (f, d) in feet.iter().zip(distances) {
            for (g, s) in g.iter_mut().zip(self.slopes(f)) {
                *g += s * d.distance;
            }
        }
        g
    }

    /// `None` when nothing can move. `held` coefficients stay as they are.
    fn linear(&self, k: &DVector<f64>, feet: &[Foot], held: [bool; 2]) -> Option<Slopes> {
        let n = self.width();
        let free: Vec<usize> = (0..n).filter(|&j| j > 1 || !held[j]).collect();
        // The directions at a right angle to k: the last columns of the reflection that takes k to an axis.
        let m = free.len();
        let mut w = DVector::from_iterator(m, free.iter().map(|&j| k[j]));
        w[0] += if w[0] < 0.0 { -1.0 } else { 1.0 };
        let ww = w.norm_squared();
        let mut basis = DMatrix::zeros(n, m - 1);
        for (a, &j) in free.iter().enumerate() {
            for b in 1..m {
                basis[(j, b - 1)] = f64::from(u8::from(a == b)) - 2.0 * w[a] * w[b] / ww;
            }
        }
        let mut jac = DMatrix::zeros(feet.len().max(m - 1), m - 1);
        for (i, f) in feet.iter().enumerate() {
            let s = self.slopes(f);
            for b in 0..m - 1 {
                jac[(i, b)] = (0..n).map(|j| s[j] * basis[(j, b)]).sum();
            }
        }
        let mut d =
            DVector::from_iterator(jac.nrows(), (0..jac.nrows()).map(|i| feet.get(i).map_or(0.0, |f| f.distance)));
        let qr = jac.qr();
        qr.q_tr_mul(&mut d);
        let svd = qr.r().try_svd(true, true, f64::EPSILON, 200)?;
        let along = svd.u?.tr_mul(&d.rows(0, m - 1));
        let turn = svd.v_t?.transpose();
        (svd.singular_values.max() > 0.0).then_some(Slopes { basis, size: svd.singular_values, turn, along })
    }

    /// The second derivatives of half the sum of squares over the Gauss-Newton matrix, less 1, in the directions of the
    /// singular values and in units of their size: what the bending of the distances adds.
    fn bending(&self, k: &DVector<f64>, feet: &[Foot], s: &Slopes) -> Option<DMatrix<f64>> {
        let m = s.size.len();
        let floor = 1e-15 * s.size.max();
        let mut out = DMatrix::zeros(m, m);
        for a in 0..m {
            let way = &s.basis * s.turn.column(a);
            let mut h: f64 = 1e-5;
            if !self.circle {
                for j in 0..2 {
                    if way[j] != 0.0 {
                        h = h.min(0.5 * k[j] / way[j].abs());
                    }
                }
            }
            let h = h.max(1e-12);
            let pull = |h: f64| {
                let k = (k + &way * h).normalize();
                self.feet(&k).map(|f| self.pull(&f, feet))
            };
            let column = s.turn.transpose() * s.basis.transpose() * ((pull(h)? - pull(-h)?) / (2.0 * h));
            for b in 0..m {
                out[(b, a)] = column[b] / (s.size[a].max(floor) * s.size[b].max(floor));
            }
        }
        Some((&out + out.transpose()) / 2.0)
    }

    /// The minimum reached from `k`. `edge` squares are held at 0.
    fn run(&self, k: &DVector<f64>, edge: [bool; 2], steps: usize, tolerance: f64) -> Option<Run> {
        let mut k = k.clone();
        for j in 0..2 {
            if edge[j] {
                k[j] = 0.0;
            }
        }
        k.normalize_mut();
        let feet = self.feet(&k)?;
        let sum = |f: &[Foot]| f.iter().map(|f| f.distance * f.distance).sum::<f64>();
        let rss = sum(&feet);
        let mut run = Run { k, feet, rss, iterations: 0, converged: false };
        let exact = 1e-30 * self.at.len() as f64;
        let mut radius = 0.5;
        while run.iterations < steps && !run.converged {
            run.iterations += 1;
            if run.rss <= exact {
                run.converged = true;
                break;
            }
            let pull = self.pull(&run.feet, &run.feet);
            let bound = [0, 1].map(|j| !self.circle && run.k[j] == 0.0);
            let mut held = [0, 1].map(|j| edge[j] || (bound[j] && pull[j] >= 0.0));
            let size = run.rss.sqrt();
            loop {
                let Some(s) = self.linear(&run.k, &run.feet, held) else {
                    run.converged = true;
                    break;
                };
                let floor = 1e-15 * s.size.max();
                let m = s.size.len();
                let step_of =
                    |z: &DVector<f64>| &s.turn * DVector::from_iterator(m, (0..m).map(|a| z[a] / s.size[a].max(floor)));
                // Newton's step, with the part of the distance it is expected to take away.
                let mut newton = None;
                let mut saddle = None;
                if s.along.norm() <= 0.3 * size
                    && let Some(b) = self.bending(&run.k, &run.feet, &s)
                    && b.iter().all(|v| v.is_finite())
                {
                    let e = SymmetricEigen::new(b + DMatrix::identity(m, m));
                    let c = e.eigenvectors.tr_mul(&s.along);
                    let low = e.eigenvalues.imin();
                    if e.eigenvalues[low] > 0.0 {
                        let z = DVector::from_iterator(m, (0..m).map(|a| -c[a] / e.eigenvalues[a]));
                        let gain = (0..m).map(|a| c[a] * c[a] / e.eigenvalues[a]).sum::<f64>().sqrt();
                        newton = Some((step_of(&(&e.eigenvectors * z)), gain));
                    } else if s.along.norm() <= 1e-3 * size {
                        // A saddle: leave it downhill.
                        let way = step_of(&(e.eigenvectors.column(low) * if c[low] > 0.0 { -1.0 } else { 1.0 }));
                        saddle = Some(way.normalize());
                    }
                }
                if newton.as_ref().is_some_and(|n| n.1 <= tolerance * size) {
                    run.converged = true;
                    break;
                }
                let mut moved = false;
                let mut hold = None;
                while radius > 1e-17 {
                    let y = match (&newton, &saddle) {
                        (Some((y, _)), _) if y.norm() <= radius => y.clone(),
                        (_, Some(way)) => way * radius,
                        _ => {
                            // Gauss-Newton within the radius.
                            let damped = |mu: f64| {
                                let part = |a: usize| -s.along[a] * s.size[a] / (s.size[a] * s.size[a] + mu);
                                &s.turn * DVector::from_iterator(m, (0..m).map(part))
                            };
                            let top = s.size.max() * s.size.max();
                            let mut y = damped(1e-30 * top);
                            if y.norm().is_nan() || y.norm() > radius {
                                let (mut lo, mut hi) = (1e-30 * top, top.max(s.along.norm() * s.size.max() / radius));
                                while hi > 1.2 * lo {
                                    let mid = (lo * hi).sqrt();
                                    if damped(mid).norm() > radius { lo = mid } else { hi = mid }
                                }
                                y = damped(hi);
                            }
                            y
                        }
                    };
                    let length = y.norm();
                    let mut way = &s.basis * y;
                    // Not past the end of the ellipses.
                    if let Some(j) = (0..2).find(|&j| bound[j] && !held[j] && way[j] < 0.0) {
                        hold = Some(j);
                        break;
                    }
                    let mut stop = None;
                    if !self.circle {
                        for j in 0..2 {
                            if run.k[j] + way[j] < 0.0 {
                                way *= -run.k[j] / way[j];
                                stop = Some(j);
                            }
                        }
                    }
                    let mut k = &run.k + way;
                    if let Some(j) = stop {
                        k[j] = 0.0;
                    }
                    k.normalize_mut();
                    // The last steps are lost in the rounding of the sum.
                    let last = newton.as_ref().is_some_and(|n| n.1 * n.1 <= 1e-15 * run.rss) && stop.is_none();
                    match self.feet(&k).map(|f| (sum(&f), f)) {
                        Some((rss, feet)) if rss < run.rss || (last && rss <= run.rss * (1.0 + 1e-14)) => {
                            if length >= 0.5 * radius {
                                radius = (2.0 * radius).min(0.5);
                            }
                            run = Run { k, feet, rss, converged: last, ..run };
                            moved = true;
                            break;
                        }
                        _ => radius = length.min(radius) / 4.0,
                    }
                }
                if let Some(j) = hold {
                    held[j] = true;
                    continue;
                }
                // No step makes the sum smaller: the minimum to working precision.
                run.converged |= !moved;
                break;
            }
        }
        Some(run)
    }

    /// The coefficients of the curve with this centre and these half axes (a circle: the radius twice).
    pub(super) fn start(&self, centre: [f64; 2], half: [f64; 2]) -> Option<DVector<f64>> {
        // A half axis of 0 has no direction to grow in.
        let half = half.map(|v| v.abs().max(1e-9));
        let unit = half[0].min(half[1]);
        let square = half.map(|v| (unit / v) * (unit / v));
        let linear = [0, 1].map(|k| -2.0 * square[k] * centre[k]);
        let constant = (0..2).map(|k| square[k] * centre[k] * centre[k]).sum::<f64>() - unit * unit;
        self.coefficients(&Conic { square, linear, constant })
    }

    /// Starts from the points: algebraic fits (Taubin's, for several ratios of the axes) and curves through some of
    /// the points.
    fn starts(&self) -> Vec<DVector<f64>> {
        let n = self.at.len() as f64;
        let mut out = Vec::new();
        let ratios: &[f64] =
            if self.circle { &[1.0] } else { &[0.0, 1e-2, 0.1, 0.3, 1.0, 3.0, 10.0, 100.0, f64::INFINITY] };
        let mean = [0, 1].map(|k| self.at.iter().map(|p| p[k]).sum::<f64>() / n);
        for r in ratios {
            let square = if r.is_infinite() { [0.0, 1.0] } else { [1.0, *r] };
            let w = |p: &[f64; 2]| (0..2).map(|k| square[k] * (p[k] - mean[k]).powi(2)).sum::<f64>();
            let mw = self.at.iter().map(w).sum::<f64>() / n;
            let (mut spread, mut slope) = (Matrix3::zeros(), Matrix3::zeros());
            for p in &self.at {
                let c = [p[0] - mean[0], p[1] - mean[1]];
                let z = Vector3::new(w(p) - mw, c[0], c[1]);
                spread += z * z.transpose();
                for k in 0..2 {
                    let mut d = Vector3::zeros();
                    d[0] = 2.0 * square[k] * c[k] / self.unit[k];
                    d[k + 1] = 1.0 / self.unit[k];
                    slope += d * d.transpose();
                }
            }
            let Some(inverse) = slope.cholesky().and_then(|c| c.l().try_inverse()) else { continue };
            let e = SymmetricEigen::new(inverse * spread * inverse.transpose());
            for j in 0..3 {
                let c = inverse.transpose() * e.eigenvectors.column(j);
                let c = if c[0] < 0.0 { -c } else { c };
                let square = square.map(|s| s * c[0]);
                let linear = [0, 1].map(|k| c[k + 1] - 2.0 * square[k] * mean[k]);
                let constant =
                    -c[0] * mw - (0..2).map(|k| c[k + 1] * mean[k] - square[k] * mean[k] * mean[k]).sum::<f64>();
                out.extend(self.coefficients(&Conic { square, linear, constant }));
            }
        }
        // Curves through points drawn by a fixed sequence.
        let mut seed = 0x9e37_79b9_7f4a_7c15u64;
        let m = self.width();
        for _ in 0..DRAWS {
            let mut rows = DMatrix::zeros(m, m);
            for i in 0..m - 1 {
                seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
                let [u, v] = self.at[(seed >> 33) as usize % self.at.len()];
                let line = [u * u, v * v, u, v, 1.0];
                for j in 0..m {
                    rows[(i, j)] = if !self.circle {
                        line[j]
                    } else if j == 0 {
                        line[0] + line[1]
                    } else {
                        line[j + 1]
                    };
                }
            }
            let Some(Some(v)) = rows.try_svd(false, true, f64::EPSILON, 200).map(|s| s.v_t) else { continue };
            let mut k = v.row(m - 1).transpose();
            if k[0] + k[m - 4] < 0.0 {
                k = -k;
            }
            for j in 0..m - 3 {
                k[j] = k[j].max(0.0);
            }
            out.extend(self.coefficients(&self.conic(&k)));
        }
        out
    }

    /// The least-squares curve: from `own` alone, or from starts found in the points and `extra`.
    pub(super) fn solve(
        &self,
        own: Option<DVector<f64>>,
        extra: Option<DVector<f64>>,
        steps: usize,
        tolerance: f64,
    ) -> Option<Solution> {
        let runs: Vec<Run> = match own {
            Some(k) => vec![self.run(&k, [false; 2], steps, tolerance)?],
            None => {
                let few = Points {
                    at: if self.at.len() <= SAMPLE {
                        self.at.clone()
                    } else {
                        // Spread over the rows without a fixed step, which could meet a period of the data.
                        let mut rows: Vec<usize> = (0..SAMPLE)
                            .map(|i| ((i as f64 * 0.618_033_988_749_895).fract() * self.at.len() as f64) as usize)
                            .collect();
                        rows.dedup();
                        rows.iter().map(|&i| self.at[i]).collect()
                    },
                    ..*self
                };
                let mut tried: Vec<Run> = few
                    .starts()
                    .iter()
                    .chain(&extra)
                    .filter_map(|k| few.run(k, [false; 2], steps.min(30), tolerance.max(1e-3)))
                    .collect();
                tried.sort_by(|a, b| a.rss.total_cmp(&b.rss));
                let mut different: Vec<Run> = Vec::new();
                for r in tried {
                    if different.len() < 6
                        && !different.iter().any(|d| (&d.k - &r.k).norm() < 1e-3 && r.rss < 1.01 * d.rss)
                    {
                        different.push(r);
                    }
                }
                different.iter().filter_map(|r| self.run(&r.k, [false; 2], steps, tolerance)).collect()
            }
        };
        let mut best = runs.into_iter().min_by(|a, b| a.rss.total_cmp(&b.rss))?;
        // A curve that is no better than its end at infinity has no best size.
        let last = self.width() - 4;
        let exact = 1e-30 * self.at.len() as f64;
        let mut ends = [None; 2];
        for (j, end) in ends.iter_mut().enumerate().take(last + 1) {
            let mut edge = [best.k[0] == 0.0, last == 1 && best.k[1] == 0.0];
            if edge[j] {
                continue;
            }
            edge[j] = true;
            if let Some(r) = self.run(&best.k, edge, steps, tolerance) {
                *end = Some(r.rss);
                if r.rss <= best.rss * (1.0 + SAME) + exact {
                    best = r;
                }
            }
        }
        if self.circle && best.k[0] < 0.0 {
            best.k = -best.k;
            best.feet.iter_mut().for_each(|f| {
                f.distance = -f.distance;
                f.normal = f.normal.map(|v| -v);
            });
        }
        let conic = self.conic(&best.k);
        let ([a, b], [d, e]) = (conic.square, conic.linear);
        let end = if a == 0.0 && b == 0.0 {
            End::Line
        } else if a != 0.0 && b != 0.0 {
            End::Finite
        } else if (if a == 0.0 { d } else { e }).abs() < 1e-9 {
            End::ParallelLines
        } else {
            End::Parabola
        };
        let slopes = self.linear(&best.k, &best.feet, [false; 2]);
        let slopes = slopes.filter(|s| s.size.min() > 1e-13 * s.size.max());
        let one = slopes.is_some() || end == End::Line;
        let spread = slopes.filter(|_| end == End::Finite).map(|s| self.spread(&conic, &s));
        let Run { feet, rss, iterations, converged, .. } = best;
        Some(Solution { conic, feet, rss, iterations, converged, end, ends, one, spread })
    }

    fn spread(&self, c: &Conic, s: &Slopes) -> DMatrix<f64> {
        let (centre, half) = c.shape();
        let rest = c.linear.iter().zip(&centre).map(|(l, m)| l * m).sum::<f64>() / -2.0 - c.constant;
        // The change of the parameters by the coefficients.
        let n = self.width();
        let full = DMatrix::from_fn(4, 5, |row, j| {
            let by_rest = [-centre[0] * centre[0], -centre[1] * centre[1], -centre[0], -centre[1], -1.0][j];
            let k = row % 2;
            let own = if j == k { 1.0 / c.square[k] } else { 0.0 };
            if row < 2 {
                -centre[k] * own - if j == k + 2 { 0.5 / c.square[k] } else { 0.0 }
            } else {
                half[k] / 2.0 * (by_rest / rest - own)
            }
        });
        let change = if self.circle {
            DMatrix::from_fn(3, 4, |row, j| if j == 0 { full[(row, 0)] + full[(row, 1)] } else { full[(row, j + 1)] })
        } else {
            full
        };
        let scaled = DMatrix::from_fn(n - 1, n - 1, |a, b| s.turn[(a, b)] / s.size[b]);
        change * &s.basis * scaled
    }
}

impl Conic {
    /// The centre and the half axes of a circle or an ellipse.
    pub(super) fn shape(&self) -> ([f64; 2], [f64; 2]) {
        let centre = [0, 1].map(|k| -self.linear[k] / (2.0 * self.square[k]));
        let rest = (0..2).map(|k| -self.linear[k] * centre[k] / 2.0).sum::<f64>() - self.constant;
        (centre, self.square.map(|a| (rest / a).sqrt()))
    }
}

//! The two-dimensional kernel density of Plot > Statistics > 2D Kernel Density (graphing spec 38; T116, T289, T782).
//!
//! The estimator is the Gaussian product kernel, `f(x, y) = 1 / (2 pi n wx wy) * sum_i exp(-((x - x_i) / wx)^2 / 2 -
//! ((y - y_i) / wy)^2 / 2)`, on an even grid. What was measured in Origin 2016 is the 32 x 32 matrix of 20 points for
//! both bandwidth methods (`tests/origin_kde2d.rs`); [`bivariate_bandwidths`] and [`Kde2dMethod::RuleOfThumb`] give both
//! matrices to the last digits. The rest follows OriginLab's published page "2D Kernel Density".

use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

/// How the bandwidths are chosen (Bandwidth Method of Origin's dialog).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kde2dMethod {
    /// "Bivariate Kernel Density Estimator", Origin's default: bandwidths from the linear diffusion process
    /// ([`bivariate_bandwidths`]); [`Kde2dMethod::RuleOfThumb`] stands in where it finds none.
    #[default]
    Bivariate,
    /// "Rule of Thumb": `sd * n^(-1/6) / 2` per axis.
    RuleOfThumb,
}

/// How the density on the grid is calculated (Density Method of Origin's dialog).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kde2dDensity {
    /// "Exact Estimation": the sum over every point.
    #[default]
    Exact,
    /// "Binned Approximate Estimation": the points are first shared out among the nodes of a grid.
    Binned,
}

/// The settings of [`density_2d`].
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Kde2dOptions {
    pub method: Kde2dMethod,
    pub density: Kde2dDensity,
    /// The number of grid points along each axis, [`MIN_GRID_2D`] to [`MAX_GRID_2D`].
    pub grid: usize,
    /// The ends of the grid along X and Y; `None` is automatic, a quarter of the data's range beyond the data.
    pub x: (Option<f64>, Option<f64>),
    pub y: (Option<f64>, Option<f64>),
}

impl Default for Kde2dOptions {
    fn default() -> Self {
        Kde2dOptions {
            method: Kde2dMethod::Bivariate,
            density: Kde2dDensity::Exact,
            grid: GRID_2D,
            x: (None, None),
            y: (None, None),
        }
    }
}

/// Origin's Number of Grid Points in X/Y.
pub const GRID_2D: usize = 32;
/// The fewest and the most grid points along an axis (Argos's limits).
pub const MIN_GRID_2D: usize = 4;
pub const MAX_GRID_2D: usize = 512;
/// How far the grid reaches beyond the data on each side, as a fraction of the data's range (Origin: a quarter).
const EXTENT_2D: f64 = 0.25;
/// Beyond this many bandwidths the kernel is below 1e-17 of its peak.
const REACH: f64 = 8.9;

/// A bivariate kernel density estimate on a grid.
#[derive(Clone, Debug, PartialEq)]
pub struct Density2d {
    /// The grid's X and Y positions, ascending.
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    /// The density at (x[i], y[j]), row by row: `z[j * x.len() + i]`.
    pub z: Vec<f64>,
    /// The bandwidths along X and Y.
    pub wx: f64,
    pub wy: f64,
    /// The method that gave the bandwidths: Rule of Thumb where the bivariate estimator found none.
    pub method: Kde2dMethod,
}

/// Why there is no density.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Kde2dError {
    TooFew,
    NoSpread,
    Range,
    Grid,
}

impl std::fmt::Display for Kde2dError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Kde2dError::TooFew => f.write_str("a 2D kernel density needs two or more points with an X and a Y value"),
            Kde2dError::NoSpread => f.write_str(
                "a 2D kernel density needs X values that differ and Y values that differ, of a size a number can hold",
            ),
            Kde2dError::Range => f.write_str("the minimum of the grid range must be below its maximum"),
            Kde2dError::Grid => {
                write!(f, "the number of grid points must be from {MIN_GRID_2D} to {MAX_GRID_2D}")
            }
        }
    }
}

impl std::error::Error for Kde2dError {}

impl Density2d {
    /// The density at a place inside the grid, read from the four grid points around it (bilinear); `None` outside.
    pub fn at(&self, x: f64, y: f64) -> Option<f64> {
        let (i, u) = cell(&self.x, x)?;
        let (j, v) = cell(&self.y, y)?;
        let n = self.x.len();
        let row = |j: usize| self.z[j * n + i] * (1.0 - u) + self.z[j * n + i + 1] * u;
        Some(row(j) * (1.0 - v) + row(j + 1) * v)
    }

    /// Whether a place is inside the grid.
    pub fn contains(&self, x: f64, y: f64) -> bool {
        cell(&self.x, x).is_some() && cell(&self.y, y).is_some()
    }
}

/// The interval of the even, ascending `grid` that holds `v`, and how far along it `v` is (0 to 1).
fn cell(grid: &[f64], v: f64) -> Option<(usize, f64)> {
    let last = grid.len() - 1;
    if !(v >= grid[0] && v <= grid[last]) {
        return None;
    }
    let p = (v - grid[0]) / (grid[last] - grid[0]) * last as f64;
    let i = (p.floor() as usize).min(last - 1);
    Some((i, (p - i as f64).clamp(0.0, 1.0)))
}

/// The pairs of finite numbers of `xs` and `ys`.
fn finite_pairs(xs: &[f64], ys: &[f64]) -> (Vec<f64>, Vec<f64>) {
    xs.iter().zip(ys).filter(|(x, y)| x.is_finite() && y.is_finite()).map(|(x, y)| (*x, *y)).unzip()
}

/// The kernel density of the finite `(x, y)` pairs on the grid of `o`.
pub fn density_2d(xs: &[f64], ys: &[f64], o: &Kde2dOptions) -> Result<Density2d, Kde2dError> {
    if !(MIN_GRID_2D..=MAX_GRID_2D).contains(&o.grid) {
        return Err(Kde2dError::Grid);
    }
    let (px, py) = finite_pairs(xs, ys);
    if px.len() < 2 {
        return Err(Kde2dError::TooFew);
    }
    let ((wx, wy), method) = bandwidths_2d(&px, &py, o.method, o.grid).ok_or(Kde2dError::NoSpread)?;
    let axis = |v: &[f64], (lo, hi): (Option<f64>, Option<f64>)| -> Result<Vec<f64>, Kde2dError> {
        let auto = extent_2d(v);
        let (lo, hi) = (lo.unwrap_or(auto.0), hi.unwrap_or(auto.1));
        if !(lo < hi && (hi - lo).is_finite()) {
            return Err(Kde2dError::Range);
        }
        Ok((0..o.grid).map(|k| lo + (hi - lo) * k as f64 / (o.grid - 1) as f64).collect())
    };
    let (gx, gy) = (axis(&px, o.x)?, axis(&py, o.y)?);
    let z = match o.density {
        Kde2dDensity::Exact => exact(&gx, &gy, &px, &py, wx, wy),
        Kde2dDensity::Binned => binned(&gx, &gy, &px, &py, wx, wy),
    };
    // Bandwidths near the smallest or largest numbers can put the density out of range.
    if !z.iter().all(|v| v.is_finite()) {
        return Err(Kde2dError::NoSpread);
    }
    Ok(Density2d { x: gx, y: gy, z, wx, wy, method })
}

fn kernel(u: f64) -> f64 {
    (-0.5 * u * u).exp()
}

/// The height of one point's kernel, `1 / (2 pi n wx wy)`.
fn height(n: usize, wx: f64, wy: f64) -> f64 {
    1.0 / (2.0 * PI) / n as f64 / wx / wy
}

/// The sum over every point. The kernel is a product, so each point needs its values along X and Y only once.
fn exact(gx: &[f64], gy: &[f64], px: &[f64], py: &[f64], wx: f64, wy: f64) -> Vec<f64> {
    let mut z = vec![0.0; gx.len() * gy.len()];
    let mut kx = vec![0.0; gx.len()];
    for (x, y) in px.iter().zip(py) {
        for (k, g) in kx.iter_mut().zip(gx) {
            *k = kernel((g - x) / wx);
        }
        for (g, row) in gy.iter().zip(z.chunks_exact_mut(gx.len())) {
            let ky = kernel((g - y) / wy);
            if ky > 0.0 {
                for (z, k) in row.iter_mut().zip(&kx) {
                    *z += ky * k;
                }
            }
        }
    }
    let h = height(px.len(), wx, wy);
    z.iter_mut().for_each(|v| *v *= h);
    z
}

/// The nodes that the binned estimate shares the points out to, evenly spaced over the data and a small part of the
/// bandwidth apart. They do not depend on the grid: nodes coarser than the bandwidth would move the points by whole
/// bandwidths, and with 32 grid points the grid often is.
struct Nodes {
    from: f64,
    /// The bandwidth.
    w: f64,
    /// Nodes per bandwidth.
    per: f64,
    count: usize,
}

/// Linear binning on nodes `s` bandwidths apart lifts or lowers a kernel by at most `s^2 / 8` of its peak: 0.05 %.
const NODES_PER_BANDWIDTH: f64 = 16.0;
/// Bounds the work for a bandwidth that is tiny against the range of the data (they are then coarser). The bandwidths
/// of both methods are far from that.
const MAX_NODES: f64 = 65536.0;

impl Nodes {
    fn new(v: &[f64], w: f64) -> Nodes {
        let (lo, hi) = min_max(v);
        // In bandwidths, so that very small and very large numbers stay in reach.
        let range = (hi - lo) / w;
        let per = NODES_PER_BANDWIDTH.min(MAX_NODES / range);
        Nodes { from: lo, w, per, count: (range * per).ceil() as usize + 2 }
    }

    /// The node at or below `v`, a value of the data, and how far `v` is on the way to the next one.
    fn share(&self, v: f64) -> (usize, f64) {
        let p = (v - self.from) / self.w * self.per;
        let i = (p.floor().max(0.0) as usize).min(self.count - 2);
        (i, (p - i as f64).clamp(0.0, 1.0))
    }

    /// The kernel values between the nodes (row) and the grid points (column).
    fn kernels(&self, grid: &[f64]) -> Vec<f64> {
        let mut out = Vec::with_capacity(grid.len() * self.count);
        for k in 0..self.count {
            out.extend(grid.iter().map(|g| kernel((g - self.from) / self.w - k as f64 / self.per)));
        }
        out
    }
}

/// The binned estimate: every point is shared out among the four nodes around it by its distances to them (linear
/// binning), and the counts are convolved with the kernel. The kernel is a product, so the convolution is done axis by
/// axis; the numbers are those of a two-dimensional Fourier transform without its rounding.
fn binned(gx: &[f64], gy: &[f64], px: &[f64], py: &[f64], wx: f64, wy: f64) -> Vec<f64> {
    let (nx, ny) = (Nodes::new(px, wx), Nodes::new(py, wy));
    let (kx, ky) = (nx.kernels(gx), ny.kernels(gy));
    // The points of each row of nodes: the node along X, the share of the next one, and the share of the row.
    let mut rows: Vec<Vec<(usize, f64, f64)>> = vec![Vec::new(); ny.count];
    for (x, y) in px.iter().zip(py) {
        let ((i, u), (j, v)) = (nx.share(*x), ny.share(*y));
        rows[j].push((i, u, 1.0 - v));
        rows[j + 1].push((i, u, v));
    }
    let mut z = vec![0.0; gx.len() * gy.len()];
    let mut counts = vec![0.0; nx.count];
    let mut smooth = vec![0.0; gx.len()];
    for (row, ky) in rows.iter().zip(ky.chunks_exact(gy.len())) {
        if row.is_empty() || ky.iter().all(|k| *k == 0.0) {
            continue;
        }
        for (i, u, share) in row {
            counts[*i] += share * (1.0 - u);
            counts[i + 1] += share * u;
        }
        // Along X.
        smooth.fill(0.0);
        for (c, k) in counts.iter_mut().zip(kx.chunks_exact(gx.len())) {
            if *c > 0.0 {
                smooth.iter_mut().zip(k).for_each(|(s, k)| *s += *c * k);
                *c = 0.0;
            }
        }
        // Along Y.
        for (out, k) in z.chunks_exact_mut(gx.len()).zip(ky) {
            if *k > 0.0 {
                out.iter_mut().zip(&smooth).for_each(|(o, s)| *o += k * s);
            }
        }
    }
    let h = height(px.len(), wx, wy);
    z.iter_mut().for_each(|v| *v *= h);
    z
}

/// The exact density at each point `(xs[i], ys[i])` (NaN where a coordinate is missing) with the bandwidths `wx` and
/// `wy`, over the finite pairs. The work grows with the square of the number of points.
pub fn density_at_points(xs: &[f64], ys: &[f64], wx: f64, wy: f64) -> Vec<f64> {
    let mut order: Vec<usize> =
        (0..xs.len().min(ys.len())).filter(|&i| xs[i].is_finite() && ys[i].is_finite()).collect();
    order.sort_by(|&a, &b| xs[a].total_cmp(&xs[b]));
    let sorted: Vec<(f64, f64)> = order.iter().map(|&i| (xs[i], ys[i])).collect();
    let h = height(order.len(), wx, wy);
    let mut out = vec![f64::NAN; xs.len().min(ys.len())];
    let mut from = 0;
    for (k, &(x, y)) in sorted.iter().enumerate() {
        // Points farther along X add less than the rounding of the point's own kernel.
        while x - sorted[from].0 > REACH * wx {
            from += 1;
        }
        let near = sorted[from..].iter().take_while(|p| p.0 - x <= REACH * wx);
        let sum: f64 = near.map(|(a, b)| (-0.5 * (((x - a) / wx).powi(2) + ((y - b) / wy).powi(2))).exp()).sum();
        out[order[k]] = sum * h;
    }
    out
}

/// The indices of the `count` lowest densities, ascending by density and by index where densities are equal; NaN is
/// left out.
pub fn lowest_densities(density: &[f64], count: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..density.len()).filter(|&i| !density[i].is_nan()).collect();
    order.sort_by(|&a, &b| density[a].total_cmp(&density[b]).then(a.cmp(&b)));
    order.truncate(count);
    order
}

fn min_max(v: &[f64]) -> (f64, f64) {
    v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &x| (a.min(x), b.max(x)))
}

/// The automatic range of the grid: the lowest and highest of `v` widened by a quarter of the range on each side.
pub fn extent_2d(v: &[f64]) -> (f64, f64) {
    let (lo, hi) = min_max(v);
    let r = hi - lo;
    (lo - EXTENT_2D * r, hi + EXTENT_2D * r)
}

/// The X and Y bandwidths of `method` for the pairs `(xs[i], ys[i])` (all finite) on a grid of `grid` points, and the
/// method that gave them; `None` with fewer than two pairs or no spread along an axis.
pub fn bandwidths_2d(xs: &[f64], ys: &[f64], method: Kde2dMethod, grid: usize) -> Option<((f64, f64), Kde2dMethod)> {
    let n = xs.len().min(ys.len());
    if n < 2 {
        return None;
    }
    let (xs, ys) = (&xs[..n], &ys[..n]);
    let thumb = |v: &[f64]| -> Option<f64> {
        let (lo, hi) = min_max(v);
        let r = hi - lo;
        if !(r > 0.0 && r.is_finite()) {
            return None;
        }
        // Over the range, so that the squares of very small or large numbers stay in reach.
        let m = v.iter().map(|x| (x - lo) / r).sum::<f64>() / n as f64;
        let sd = (v.iter().map(|x| ((x - lo) / r - m).powi(2)).sum::<f64>() / (n - 1) as f64).sqrt() * r;
        let w = sd * (n as f64).powf(-1.0 / 6.0) / 2.0;
        (w > 0.0 && w.is_finite()).then_some(w)
    };
    let thumb = (thumb(xs)?, thumb(ys)?);
    Some(match method {
        Kde2dMethod::RuleOfThumb => (thumb, method),
        Kde2dMethod::Bivariate => match bivariate_bandwidths(xs, ys, grid) {
            Some(w) => (w, method),
            None => (thumb, Kde2dMethod::RuleOfThumb),
        },
    })
}

/// The two-dimensional diffusion estimator's state.
struct Diffusion {
    /// The number of points.
    n: f64,
    /// `a2[i * sq.len() + j]`: the cosine transform of the binned data at X term `i` and Y term `j`, squared.
    a2: Vec<f64>,
    /// `k^2` for each term `k`.
    sq: Vec<f64>,
}

impl Diffusion {
    /// The functional of order `(s0, s1)` at time `t` (`s0` along Y, `s1` along X).
    fn psi(&self, s0: i32, s1: i32, t: f64) -> f64 {
        let m = self.sq.len();
        let w: Vec<f64> = self
            .sq
            .iter()
            .enumerate()
            .map(|(k, sq)| (-sq * PI * PI * t).exp() * if k == 0 { 1.0 } else { 0.5 })
            .collect();
        let v: Vec<f64> = (0..m).map(|j| w[j] * self.sq[j].powi(s0)).collect();
        let total: f64 = (0..m)
            .map(|i| {
                let inner: f64 = self.a2[i * m..(i + 1) * m].iter().zip(&v).map(|(a, v)| a * v).sum();
                w[i] * self.sq[i].powi(s1) * inner
            })
            .sum();
        let sign = if (s0 + s1) % 2 == 0 { 1.0 } else { -1.0 };
        sign * total * PI.powi(2 * (s0 + s1))
    }

    /// The functional of order `s`: orders up to 4 at the time their own plug-in gives from the next order, order 5 at
    /// `t`, memoised over one evaluation.
    fn func(&self, s: (i32, i32), t: f64, memo: &mut Vec<((i32, i32), f64)>) -> f64 {
        if let Some((_, v)) = memo.iter().find(|(k, _)| *k == s) {
            return *v;
        }
        let order = s.0 + s.1;
        let v = if order <= 4 {
            let sf = self.func((s.0 + 1, s.1), t, memo) + self.func((s.0, s.1 + 1), t, memo);
            let c = (1.0 + 0.5f64.powi(order + 1)) / 3.0;
            let time = (-2.0 * c * k_const(s.0) * k_const(s.1) / self.n / sf).powf(1.0 / (2.0 + f64::from(order)));
            self.psi(s.0, s.1, time)
        } else {
            self.psi(s.0, s.1, t)
        };
        memo.push((s, v));
        v
    }

    /// The second-order functionals `(psi_02, psi_20, psi_11)` at time `t`.
    fn second_order(&self, t: f64) -> (f64, f64, f64) {
        let mut memo = Vec::with_capacity(18);
        (self.func((0, 2), t, &mut memo), self.func((2, 0), t, &mut memo), self.func((1, 1), t, &mut memo))
    }

    /// `t - (t - t*) / t*` with `t* = (2 pi N S(t))^(-1/3)`, whose root is the diffusion time.
    fn fixed_point(&self, t: f64) -> f64 {
        let (p02, p20, p11) = self.second_order(t);
        let star = (2.0 * PI * self.n * (p02 + p20 + 2.0 * p11)).powf(-1.0 / 3.0);
        t - (t - star) / star
    }
}

/// `(-1)^s (2s - 1)!! / sqrt(2 pi)`.
fn k_const(s: i32) -> f64 {
    let prod: f64 = (0..s).map(|i| f64::from(2 * i + 1)).product();
    let sign = if s % 2 == 0 { 1.0 } else { -1.0 };
    sign * prod / (2.0 * PI).sqrt()
}

/// The upper end of the search for the diffusion time (the published algorithm searches from 0 to 0.1).
const T_MAX: f64 = 0.1;
/// The search for the diffusion time ends at the first time where the equation is off by at most this. Origin does not
/// solve the equation to the end: on the measured data it takes the third time that Brent's method tries, where the
/// equation is off by 0.025 after 0.37 at the second. Every limit between gives Origin's bandwidths there, and so would a
/// tolerance of 0.01 in the time itself. Argos takes a limit just above 0.025, which of these is as a rule the closest to
/// the full solution on other data: 0.7 % off or less in the median of generated samples and 4 % at most from 100 points
/// on. The equation can be flat, though: with a few tens of evenly scattered points one sample in twenty is more than
/// 4 % off, and a bandwidth can then be two or three times that of the full solution.
const T_RESIDUAL: f64 = 0.03;

/// Origin's "Bivariate Kernel Density Estimator" bandwidths for finite pairs with a spread along both axes: the
/// diffusion estimator of Botev, Grotowski and Kroese (2010, "Kernel density estimation via diffusion"). The points are
/// counted in `grid` x `grid` equal bins over the density grid's automatic extent, the counts are cosine transformed,
/// and Brent's method looks for the diffusion time between 0 and [`T_MAX`], stopping early (see [`T_RESIDUAL`]).
/// `None` where the time is not bracketed.
///
/// The bins, the transform, the plug-in formulas and the search reproduce the bandwidths Origin 2016 used to 13 digits.
pub fn bivariate_bandwidths(xs: &[f64], ys: &[f64], grid: usize) -> Option<(f64, f64)> {
    let m = grid;
    let n = xs.len().min(ys.len());
    // A value on the edge of two bins belongs to the upper one, also where the scaling left it a rounding below.
    let bins = |v: &[f64]| -> (Vec<usize>, f64) {
        let (lo, hi) = extent_2d(v);
        let width = hi - lo;
        let bin = |x: &f64| ((((x - lo) / width * m as f64) + 1e-9).floor().max(0.0) as usize).min(m - 1);
        (v.iter().map(bin).collect(), width)
    };
    let ((bx, sx), (by, sy)) = (bins(&xs[..n]), bins(&ys[..n]));
    let mut counts = vec![0u32; m * m];
    for (i, j) in bx.iter().zip(&by) {
        counts[i * m + j] += 1;
    }
    // `cos(pi k (i + 1/2) / m)` through one table, so that the angle never grows.
    let table: Vec<f64> = (0..4 * m).map(|q| (PI * q as f64 / (2 * m) as f64).cos()).collect();
    let cosine = |k: usize, i: usize| table[k * (2 * i + 1) % (4 * m)] * if k == 0 { 1.0 } else { 2.0 };
    // Along Y, then along X.
    let mut half = vec![0.0; m * m];
    for (row, out) in counts.chunks_exact(m).zip(half.chunks_exact_mut(m)) {
        let filled: Vec<(usize, f64)> =
            row.iter().enumerate().filter(|(_, c)| **c > 0).map(|(j, c)| (j, f64::from(*c) / n as f64)).collect();
        for (k, o) in out.iter_mut().enumerate() {
            *o = filled.iter().map(|(j, c)| c * cosine(k, *j)).sum();
        }
    }
    let mut a2 = vec![0.0; m * m];
    for (k, out) in a2.chunks_exact_mut(m).enumerate() {
        for (i, row) in half.chunks_exact(m).enumerate() {
            let c = cosine(k, i);
            out.iter_mut().zip(row).for_each(|(o, h)| *o += c * h);
        }
        out.iter_mut().for_each(|a| *a *= *a);
    }
    let d = Diffusion { n: n as f64, a2, sq: (0..m).map(|k| (k * k) as f64).collect() };
    let t = brent_until(|t| d.fixed_point(t), 0.0, T_MAX, T_RESIDUAL)?;
    let (p02, p20, p11) = d.second_order(t);
    let mix = p11 + (p20 * p02).sqrt();
    let time = |p: f64, q: f64| (p.powf(0.75) / (4.0 * PI * d.n * q.powf(0.75) * mix)).powf(1.0 / 3.0);
    let (wx, wy) = (time(p20, p02).sqrt() * sx, time(p02, p20).sqrt() * sy);
    (wx > 0.0 && wy > 0.0 && wx.is_finite() && wy.is_finite()).then_some((wx, wy))
}

/// Brent's method between `a` and `b`, ended at the first point where `|f| <= residual`; `None` where the ends do not
/// differ in sign.
fn brent_until(f: impl Fn(f64) -> f64, a: f64, b: f64, residual: f64) -> Option<f64> {
    let (mut a, mut b) = (a, b);
    let (mut fa, mut fb) = (f(a), f(b));
    if !(fa.is_finite() && fb.is_finite()) || (fa > 0.0) == (fb > 0.0) {
        return None;
    }
    let (mut c, mut fc) = (a, fa);
    let mut d = b - a;
    let mut e = d;
    for _ in 0..200 {
        if (fb > 0.0) == (fc > 0.0) {
            (c, fc) = (a, fa);
            d = b - a;
            e = d;
        }
        if fc.abs() < fb.abs() {
            (a, b, c) = (b, c, b);
            (fa, fb, fc) = (fb, fc, fb);
        }
        let tol = 2.0 * f64::EPSILON * b.abs();
        let half = 0.5 * (c - b);
        if fb.abs() <= residual || half.abs() <= tol {
            return Some(b);
        }
        if e.abs() >= tol && fa.abs() > fb.abs() {
            let s = fb / fa;
            let (mut p, mut q) = if a == c {
                (2.0 * half * s, 1.0 - s)
            } else {
                let (q, r) = (fa / fc, fb / fc);
                (s * (2.0 * half * q * (q - r) - (b - a) * (r - 1.0)), (q - 1.0) * (r - 1.0) * (s - 1.0))
            };
            if p > 0.0 {
                q = -q;
            }
            p = p.abs();
            if 2.0 * p < (3.0 * half * q - (tol * q).abs()).min((e * q).abs()) {
                e = d;
                d = p / q;
            } else {
                d = half;
                e = half;
            }
        } else {
            d = half;
            e = half;
        }
        (a, fa) = (b, fb);
        b += if d.abs() > tol { d } else { tol.copysign(half) };
        fb = f(b);
        if !fb.is_finite() {
            return None;
        }
    }
    Some(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options(method: Kde2dMethod, density: Kde2dDensity) -> Kde2dOptions {
        Kde2dOptions { method, density, ..Kde2dOptions::default() }
    }

    /// `n` deterministic points: two round clusters, the first at (0, 0) and the second at (3, 3) and wider.
    fn clusters(n: usize) -> (Vec<f64>, Vec<f64>) {
        let mut state = 12345u64;
        let mut next = || {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            ((state >> 11) as f64 + 0.5) / (1u64 << 53) as f64
        };
        (0..n)
            .map(|i| {
                let (r, a) = ((-2.0 * next().ln()).sqrt(), 2.0 * PI * next());
                let (at, sd) = if i % 2 == 0 { (0.0, 1.0) } else { (3.0, 1.6) };
                (at + sd * r * a.cos(), at + sd * r * a.sin())
            })
            .unzip()
    }

    fn peak(d: &Density2d) -> f64 {
        d.z.iter().copied().fold(0.0, f64::max)
    }

    fn worst(a: &Density2d, b: &Density2d) -> f64 {
        a.z.iter().zip(&b.z).map(|(p, q)| (p - q).abs()).fold(0.0, f64::max) / peak(a)
    }

    #[test]
    fn the_2d_density_peaks_at_the_cluster_on_origins_grid() {
        let xs = [0.0, 0.1, -0.1, 0.05, 0.02, -0.04, 0.08, -0.07, 5.0];
        let ys = [0.0, -0.1, 0.1, 0.0, 0.06, -0.03, -0.05, 0.04, 5.0];
        for method in [Kde2dMethod::Bivariate, Kde2dMethod::RuleOfThumb] {
            let d = density_2d(&xs, &ys, &options(method, Kde2dDensity::Exact)).unwrap();
            assert_eq!((d.x.len(), d.y.len(), d.z.len()), (GRID_2D, GRID_2D, GRID_2D * GRID_2D));
            assert!((d.x[0] - (-0.1 - 5.1 / 4.0)).abs() < 1e-12, "{}", d.x[0]);
            assert!((d.x[GRID_2D - 1] - (5.0 + 5.1 / 4.0)).abs() < 1e-12, "{}", d.x[GRID_2D - 1]);
            let k = d.z.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
            let (px, py) = (d.x[k % GRID_2D], d.y[k / GRID_2D]);
            assert!(px.abs() < 1.0 && py.abs() < 1.0, "{method:?}: the peak is at the cluster: {px} {py}");
        }
    }

    #[test]
    fn the_2d_density_integrates_to_about_one_and_rejects_degenerate_data() {
        let xs: Vec<f64> = (0..30).map(|i| ((i * 7) % 30) as f64).collect();
        let ys: Vec<f64> = (0..30).map(|i| ((i * 11) % 30) as f64).collect();
        for density in [Kde2dDensity::Exact, Kde2dDensity::Binned] {
            let d = density_2d(&xs, &ys, &options(Kde2dMethod::RuleOfThumb, density)).unwrap();
            let (dx, dy) = (d.x[1] - d.x[0], d.y[1] - d.y[0]);
            let total: f64 = d.z.iter().sum::<f64>() * dx * dy;
            assert!((total - 1.0).abs() < 0.05, "{total}");
        }
        let o = Kde2dOptions::default();
        assert_eq!(density_2d(&[1.0], &[1.0], &o), Err(Kde2dError::TooFew));
        assert_eq!(density_2d(&[1.0, 1.0], &[1.0, 2.0], &o), Err(Kde2dError::NoSpread), "no spread along X");
        // Equal values whose mean is rounded have no spread either.
        assert_eq!(density_2d(&[0.1; 7], &[1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0], &o), Err(Kde2dError::NoSpread));
        assert_eq!(density_2d(&[-1e308, 1e308], &[1.0, 2.0], &o), Err(Kde2dError::NoSpread));
        assert!(density_2d(&[1.0, 2.0, f64::NAN], &[1.0, 2.0, 3.0], &o).is_ok(), "the NaN pair is left out");
        assert_eq!(density_2d(&xs, &ys, &Kde2dOptions { grid: 3, ..o }), Err(Kde2dError::Grid));
        assert_eq!(density_2d(&xs, &ys, &Kde2dOptions { x: (Some(5.0), Some(5.0)), ..o }), Err(Kde2dError::Range));
        assert_eq!(density_2d(&xs, &ys, &Kde2dOptions { y: (Some(500.0), None), ..o }), Err(Kde2dError::Range));
    }

    #[test]
    fn the_density_follows_the_units_and_the_origin_of_the_data() {
        let (xs, ys) = clusters(200);
        let o = Kde2dOptions::default();
        let d = density_2d(&xs, &ys, &o).unwrap();
        for (scale, shift) in [(1e-9, 0.0), (1e12, 0.0), (1.0, 1e6), (-3.0, 7.0), (1e-150, 0.0)] {
            let moved: Vec<f64> = xs.iter().map(|x| x * scale + shift).collect();
            let e = density_2d(&moved, &ys, &o).unwrap();
            assert!((e.wx / scale.abs() / d.wx - 1.0).abs() < 1e-6, "{scale} {shift}: {} {}", e.wx, d.wx);
            assert!((e.wy / d.wy - 1.0).abs() < 1e-6);
            assert!((peak(&e) * scale.abs() / peak(&d) - 1.0).abs() < 1e-6);
        }
    }

    #[test]
    fn the_binned_estimate_is_close_to_the_exact_one() {
        let (xs, ys) = clusters(5000);
        let run = |density, grid, x, y| {
            density_2d(&xs, &ys, &Kde2dOptions { density, grid, x, y, ..Kde2dOptions::default() }).unwrap()
        };
        let auto = (None, None);
        for grid in [32, 64, 256] {
            let e = worst(&run(Kde2dDensity::Exact, grid, auto, auto), &run(Kde2dDensity::Binned, grid, auto, auto));
            assert!(e < 0.001, "{grid}: {e} of the peak");
        }
        // Points outside a range that was asked for still count.
        for (x, y) in
            [((Some(0.0), Some(3.0)), (Some(-1.0), Some(2.0))), ((Some(1.0), Some(1.001)), (Some(0.0), Some(1e-6)))]
        {
            let (a, b) = (run(Kde2dDensity::Exact, 64, x, y), run(Kde2dDensity::Binned, 64, x, y));
            assert_eq!((a.x[0], a.x[63]), (x.0.unwrap(), x.1.unwrap()));
            assert!(worst(&a, &b) < 0.001, "{x:?}: {}", worst(&a, &b));
        }
    }

    /// The step of the grid is several bandwidths here: the bins must follow the bandwidth, not the grid.
    #[test]
    fn the_binned_estimate_is_close_on_a_grid_coarser_than_the_bandwidth() {
        let (a, b) = clusters(2000);
        let skewed: (Vec<f64>, Vec<f64>) =
            (a.iter().map(|x| x.exp()).collect(), b.iter().map(|y| (0.7 * y).exp()).collect());
        let whole: (Vec<f64>, Vec<f64>) = (
            a.iter().map(|x| x.round().clamp(1.0, 5.0)).collect(),
            b.iter().map(|y| y.round().clamp(1.0, 5.0)).collect(),
        );
        let wide = (Some(-100.0), Some(100.0));
        let auto = (None, None);
        for (name, (xs, ys), range, coarse) in
            [("skewed", &skewed, auto, 2.0), ("whole numbers", &whole, auto, 1.0), ("wide range", &(a, b), wide, 5.0)]
        {
            for method in [Kde2dMethod::Bivariate, Kde2dMethod::RuleOfThumb] {
                let run = |density| {
                    density_2d(xs, ys, &Kde2dOptions { method, density, x: range, y: range, ..Default::default() })
                        .unwrap()
                };
                let (e, b) = (run(Kde2dDensity::Exact), run(Kde2dDensity::Binned));
                let steps = ((e.x[1] - e.x[0]) / e.wx).max((e.y[1] - e.y[0]) / e.wy);
                assert!(steps > coarse, "{name}: a step is {steps} bandwidths");
                assert!(worst(&e, &b) < 0.002, "{name}, {method:?}: {} of the peak", worst(&e, &b));
            }
        }
    }

    /// A bandwidth that is tiny against the range keeps the number of nodes bounded.
    #[test]
    fn the_nodes_are_bounded() {
        let n = Nodes::new(&[0.0, 1.0], 1e-12);
        assert!(n.count <= 65538, "{}", n.count);
        assert_eq!(n.share(1.0), (65536, 0.0));
        assert_eq!(Nodes::new(&[2.0, 5.0], 1.0).count, 50);
    }

    #[test]
    fn the_density_at_the_points_and_the_lowest_ones() {
        let (mut xs, ys) = clusters(400);
        xs[17] = f64::NAN;
        let d = density_2d(&xs, &ys, &Kde2dOptions { grid: 200, ..Kde2dOptions::default() }).unwrap();
        let at = density_at_points(&xs, &ys, d.wx, d.wy);
        assert!(at[17].is_nan());
        let brute = |i: usize| -> f64 {
            let s: f64 = (0..400)
                .filter(|&k| k != 17)
                .map(|k| (-0.5 * (((xs[i] - xs[k]) / d.wx).powi(2) + ((ys[i] - ys[k]) / d.wy).powi(2))).exp())
                .sum();
            s / (399.0 * 2.0 * PI * d.wx * d.wy)
        };
        for i in (0..400).filter(|&i| i != 17) {
            assert!((at[i] / brute(i) - 1.0).abs() < 1e-12, "{i}");
            let read = d.at(xs[i], ys[i]).unwrap();
            assert!((read - at[i]).abs() < 0.02 * peak(&d), "{i}: {read} against {}", at[i]);
        }
        assert_eq!(d.at(1e6, 0.0), None);
        let low = lowest_densities(&at, 10);
        let limit = at[low[9]];
        assert!(low.windows(2).all(|w| at[w[0]] <= at[w[1]]));
        assert_eq!(at.iter().filter(|v| **v <= limit).count(), 10);
        assert_eq!(lowest_densities(&[2.0, f64::NAN, 1.0, 1.0], 9), [2, 3, 0]);
        assert!(lowest_densities(&at, 0).is_empty());
    }

    #[test]
    fn a_few_points_still_have_a_density() {
        // The diffusion time is out of the search's range for so few points: Rule of Thumb stands in.
        for (xs, ys) in [(vec![1.0, 2.0], vec![1.0, 3.0]), (vec![1.0, 2.0, 2.5], vec![1.0, 3.0, 0.0])] {
            let d = density_2d(&xs, &ys, &Kde2dOptions::default()).unwrap();
            assert!(d.wx > 0.0 && d.wy > 0.0 && d.z.iter().all(|z| z.is_finite()), "{} {}", d.wx, d.wy);
        }
        // Points on a line, tied points and a far outlier.
        let line: Vec<f64> = (0..50).map(f64::from).collect();
        assert!(density_2d(&line, &line, &Kde2dOptions::default()).is_ok());
        let tied: Vec<f64> = (0..50).map(|i| f64::from(i % 2)).collect();
        assert!(density_2d(&tied, &tied, &Kde2dOptions::default()).is_ok());
        let mut far = line.clone();
        far[0] = 1e9;
        let d = density_2d(&far, &line, &Kde2dOptions::default()).unwrap();
        assert!(d.z.iter().all(|z| z.is_finite() && *z >= 0.0));
    }
}

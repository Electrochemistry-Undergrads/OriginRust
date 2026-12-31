//! XYZ gridding (Convert to Matrix > XYZ Gridding, T192 and T789): XYZ columns become a matrix. Regular data
//! is laid out on its own grid; scattered points are read off a surface (`argos_calc::gridding`) over a grid of
//! their bounding box. See `docs/spec/matrices.md`, section 5.

use crate::matrix::{MAX_CELLS, MatrixError, MatrixSheet};
use crate::matrix_convert::{xyz_grid_fill, xyz_to_matrix_combining};
use argos_calc::gridding::{Boundary, GridError, Method, Surface, merge_duplicates};
pub use argos_calc::gridding::{Duplicates, MAX_DENSE_POINTS};

/// The most points the thin plate spline takes (a dense system of `n + 3` equations is solved).
pub const MAX_TPS_POINTS: usize = MAX_DENSE_POINTS;

/// The size of the matrix Origin's thin plate spline makes when no size is given (35 x 35).
pub const TPS_DEFAULT_SIZE: usize = 35;

/// The size Origin's other gridding methods make when no size is given (20 x 20).
pub const DEFAULT_SIZE: usize = 20;

/// The gridding method.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GridMethod {
    /// Regular when the points fill at least half of their grid, otherwise Renka-Cline.
    #[default]
    Auto,
    Regular,
    Sparse,
    RenkaCline,
    Shepard,
    ThinPlateSpline,
    Kriging,
    WeightedAverage,
    Nearest,
}

impl GridMethod {
    pub const ALL: [GridMethod; 9] = [
        GridMethod::Auto,
        GridMethod::Regular,
        GridMethod::Sparse,
        GridMethod::RenkaCline,
        GridMethod::Shepard,
        GridMethod::ThinPlateSpline,
        GridMethod::Kriging,
        GridMethod::WeightedAverage,
        GridMethod::Nearest,
    ];

    pub fn label(self) -> &'static str {
        match self {
            GridMethod::Auto => "Automatic",
            GridMethod::Regular => "Regular",
            GridMethod::Sparse => "Sparse",
            GridMethod::RenkaCline => "Renka-Cline",
            GridMethod::Shepard => "Shepard",
            GridMethod::ThinPlateSpline => "Thin Plate Spline",
            GridMethod::Kriging => "Kriging Correlation",
            GridMethod::WeightedAverage => "Weighted Average",
            GridMethod::Nearest => "Nearest",
        }
    }

    /// Whether the method reads a surface at the cells of a grid of its own (so it has a size of its own).
    pub fn is_random(self) -> bool {
        !matches!(self, GridMethod::Auto | GridMethod::Regular | GridMethod::Sparse)
    }

    /// The columns and rows used when none are given; 0 for Sparse means the grid of the data.
    pub fn default_size(self) -> usize {
        match self {
            GridMethod::ThinPlateSpline => TPS_DEFAULT_SIZE,
            GridMethod::Sparse => 0,
            _ => DEFAULT_SIZE,
        }
    }
}

/// The options of XYZ gridding. A size of 0 means the method's default.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridOptions {
    pub method: GridMethod,
    pub cols: usize,
    pub rows: usize,
    /// Shepard's quadratic locality factor and weight function locality factor.
    pub q: usize,
    pub w: usize,
    /// Kriging's smoothing factor, the exponent of its variogram.
    pub lambda: f64,
    /// The thin plate spline's smoothing factor; 0.5 is that of Origin's `xyz_tps`, 0 goes through the points.
    pub tps_smoothing: f64,
    /// Search radius: of Weighted Average in the unit square of the data, of Kriging so that it holds about
    /// `(4 radius)^2` evenly spread points.
    pub radius: f64,
    /// The fewest points in each quarter round a node for Kriging.
    pub min_points: usize,
    pub duplicates: Duplicates,
    pub tolerance_x: f64,
    pub tolerance_y: f64,
    /// The X and Y range: only the points inside are used, and the matrix spans it.
    pub x_range: Option<(f64, f64)>,
    pub y_range: Option<(f64, f64)>,
    /// Cells outside the border of the points are missing.
    pub no_extrapolation: bool,
}

impl Default for GridOptions {
    fn default() -> Self {
        GridOptions {
            method: GridMethod::Auto,
            cols: 0,
            rows: 0,
            q: 13,
            w: 19,
            lambda: 1.0,
            tps_smoothing: 0.5,
            radius: 2.0,
            min_points: 10,
            duplicates: Duplicates::Mean,
            tolerance_x: 1e-8,
            tolerance_y: 1e-8,
            x_range: None,
            y_range: None,
            no_extrapolation: false,
        }
    }
}

/// The most points Kriging takes from one quarter round a node (the default of Origin's `XYZ2Mat`).
const KRIGING_MAX_POINTS: usize = 100;

fn invalid(message: impl Into<String>) -> MatrixError {
    MatrixError::Invalid(message.into())
}

/// The refusal of a job that is too large for Interpolate Z from XY. It makes no matrix and no grid, so the
/// gridding's advice ("use a smaller matrix") would not fit it.
fn too_much_work_for_z() -> MatrixError {
    invalid("too many points and places for this method; use fewer rows or another method")
}

/// The columns and rows of the regular grid Automatic lays these columns (inside the ranges) out on: at least
/// half of its cells have a value. `None` when it grids them as scattered points.
pub fn regular_grid_of(
    x: &[f64],
    y: &[f64],
    z: &[f64],
    x_range: Option<(f64, f64)>,
    y_range: Option<(f64, f64)>,
) -> Option<(usize, usize)> {
    let [x, y, z] = in_ranges(x, y, z, x_range, y_range);
    let (cols, rows, filled) = xyz_grid_fill(&x, &y, &z)?;
    (2 * filled >= rows * cols).then_some((cols, rows))
}

fn inside(v: f64, range: Option<(f64, f64)>) -> bool {
    range.is_none_or(|(a, b)| v >= a && v <= b)
}

/// The rows whose X and Y are inside the ranges.
fn in_ranges(
    x: &[f64],
    y: &[f64],
    z: &[f64],
    x_range: Option<(f64, f64)>,
    y_range: Option<(f64, f64)>,
) -> [Vec<f64>; 3] {
    let n = x.len().min(y.len()).min(z.len());
    let kept: Vec<usize> = (0..n).filter(|&i| inside(x[i], x_range) && inside(y[i], y_range)).collect();
    [x, y, z].map(|v| kept.iter().map(|&i| v[i]).collect())
}

/// Grids XYZ columns; returns the matrix and the method used (for Automatic the one chosen).
pub fn xyz_gridding(
    x: &[f64],
    y: &[f64],
    z: &[f64],
    opts: &GridOptions,
    name: &str,
) -> Result<(MatrixSheet, GridMethod), MatrixError> {
    let n = x.len().min(y.len()).min(z.len());
    let tps = opts.method == GridMethod::ThinPlateSpline;
    for (range, axis) in [(opts.x_range, "X"), (opts.y_range, "Y")] {
        if range.is_some_and(|(a, b)| !(a.is_finite() && b.is_finite() && a < b)) {
            return Err(invalid(format!("the {axis} range must run from a smaller to a larger number")));
        }
    }
    // A missing Z counts as 0 for the thin plate spline (measured); the other methods leave the row out.
    let points: Vec<(f64, f64, f64)> = (0..n)
        .filter(|&i| x[i].is_finite() && y[i].is_finite() && (tps || z[i].is_finite()))
        .filter(|&i| inside(x[i], opts.x_range) && inside(y[i], opts.y_range))
        .map(|i| (x[i], y[i], if z[i].is_finite() { z[i] } else { 0.0 }))
        .collect();
    if points.is_empty() {
        return Err(invalid("the XYZ columns hold no points"));
    }
    let method = match opts.method {
        GridMethod::Auto if regular_grid_of(x, y, z, opts.x_range, opts.y_range).is_some() => GridMethod::Regular,
        GridMethod::Auto => GridMethod::RenkaCline,
        m => m,
    };
    let min = |v: &[f64]| v.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), &v| (a.min(v), b.max(v)));
    let columns_of = |p: &[(f64, f64, f64)]| -> [Vec<f64>; 3] {
        [p.iter().map(|p| p.0).collect(), p.iter().map(|p| p.1).collect(), p.iter().map(|p| p.2).collect()]
    };
    let sized = |v: usize| if v == 0 { method.default_size() } else { v };
    let (cols, rows) = (sized(opts.cols), sized(opts.rows));
    if method == GridMethod::Regular || (method == GridMethod::Sparse && cols == 0 && rows == 0) {
        // The regular conversion reads the columns as they are (a missing Z keeps its place in the grid), and
        // points that fall in one cell are one point.
        let [a, b, c] = in_ranges(x, y, z, opts.x_range, opts.y_range);
        return Ok((xyz_to_matrix_combining(&a, &b, &c, opts.duplicates, name)?, method));
    }
    if method == GridMethod::Sparse && (cols == 0 || rows == 0) {
        return Err(invalid("give both the columns and the rows of the sparse matrix, or neither"));
    }
    if rows.checked_mul(cols).is_none_or(|c| c > MAX_CELLS) {
        return Err(MatrixError::TooLarge { rows, cols });
    }
    // The smoothing spline takes the points as they are; through the points it needs them at distinct places.
    let points_in = if tps && opts.tps_smoothing != 0.0 { points.clone() } else { merged_points(&points, opts) };
    let span = |range: Option<(f64, f64)>, k: usize| range.unwrap_or_else(|| min(&columns_of(&points_in)[k]));
    let (x1, x2) = span(opts.x_range, 0);
    let (y1, y2) = span(opts.y_range, 1);
    let mut values = vec![f64::NAN; rows * cols];
    if method == GridMethod::Sparse {
        // Origin's `xyz_sparse` (measured): a point fills a cell only when it is exactly on a node, and the
        // nodes are made by adding the step again and again, with the rounding that brings.
        let nodes = |from: f64, to: f64, count: usize| {
            let step = if count > 1 { (to - from) / (count - 1) as f64 } else { 0.0 };
            let mut v = from;
            (0..count)
                .map(|k| {
                    if k > 0 {
                        v += step;
                    }
                    v
                })
                .collect::<Vec<f64>>()
        };
        let (xs, ys) = (nodes(x1, x2, cols), nodes(y1, y2, rows));
        for &(px, py, pz) in &points_in {
            if let (Some(c), Some(r)) = (xs.iter().position(|&v| v == px), ys.iter().position(|&v| v == py)) {
                values[r * cols + c] = pz;
            }
        }
    } else {
        if x1 == x2 || y1 == y2 {
            let needed = match method {
                GridMethod::Nearest | GridMethod::WeightedAverage => 1,
                _ => 3,
            };
            return Err(invalid(if points_in.len() < needed {
                format!("at least {needed} points at different places are needed")
            } else if needed == 3 {
                "the points lie on a line, so they enclose no area".into()
            } else {
                "all points have the same X or the same Y, so the matrix would have no extent; give the X and Y \
                 ranges"
                    .into()
            }));
        }
        let surface_method = surface_method(&GridOptions { method, ..*opts }).unwrap_or(Method::Nearest);
        let mut surface = Surface::new(&points_in, surface_method, rows * cols).map_err(|e| invalid(e.to_string()))?;
        let boundary = if opts.no_extrapolation {
            Some(Boundary::new(&points_in).map_err(|e| invalid(e.to_string()))?)
        } else {
            None
        };
        // The coordinates of the cells are those of the matrix (`MatrixSheet::x_at`).
        let at = |from: f64, to: f64, k: usize, count: usize| {
            if count > 1 { from + (to - from) * k as f64 / (count - 1) as f64 } else { from }
        };
        let nodes = || (0..rows * cols).map(|k| (at(x1, x2, k % cols, cols), at(y1, y2, k / cols, rows)));
        surface.check_work(nodes()).map_err(|e| invalid(e.to_string()))?;
        for r in 0..rows {
            for c in 0..cols {
                let (px, py) = (at(x1, x2, c, cols), at(y1, y2, r, rows));
                if boundary.as_ref().is_none_or(|b| b.holds(px, py)) {
                    values[r * cols + c] = surface.at(px, py);
                }
            }
        }
    }
    Ok((MatrixSheet::from_values(name, 0, rows, cols, values, (x1, x2), (y1, y2))?, method))
}

/// The surface of a scattered-points method with its settings; `None` for Automatic, Regular and Sparse, which
/// are not surfaces.
fn surface_method(opts: &GridOptions) -> Option<Method> {
    Some(match opts.method {
        GridMethod::RenkaCline => Method::RENKA_CLINE,
        GridMethod::Shepard => Method::Shepard { q: opts.q, w: opts.w },
        GridMethod::ThinPlateSpline => Method::ThinPlateSpline { smoothing: opts.tps_smoothing },
        GridMethod::Kriging => Method::Kriging {
            lambda: opts.lambda,
            radius: opts.radius,
            min_points: opts.min_points,
            max_points: KRIGING_MAX_POINTS.max(opts.min_points),
        },
        GridMethod::WeightedAverage => Method::WeightedAverage { radius: opts.radius },
        GridMethod::Nearest => Method::Nearest,
        GridMethod::Auto | GridMethod::Regular | GridMethod::Sparse => return None,
    })
}

/// The points with the duplicates of their places replaced, as `opts` says. The tolerance of Origin's rule is
/// relative to the size of the values, which for large offsets would join different places, so it never joins
/// values further apart than a millionth of their range.
fn merged_points(points: &[(f64, f64, f64)], opts: &GridOptions) -> Vec<(f64, f64, f64)> {
    let cap = |k: usize, tol: f64| {
        let (a, b) = points
            .iter()
            .map(|p| [p.0, p.1, p.2][k])
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
        let largest = a.abs().max(b.abs()) * 2.0;
        if largest > 0.0 { tol.min((b - a) * 1e-6 / largest) } else { tol }
    };
    merge_duplicates(points, cap(0, opts.tolerance_x), cap(1, opts.tolerance_y), opts.duplicates)
}

/// Interpolate Z from XY (Analysis > Mathematics > XYZ, Origin's `interp2`, T789): the Z of the surface through the
/// scattered points `known` = (X, Y, Z) at each place `at` = (X, Y). Rows with a missing X, Y or Z are left out of
/// the points. The result has one value per place, NaN where the place has no value (a missing or non-finite X or
/// Y, or outside the boundary with `no_extrapolation`), so that the rows stay aligned. Automatic, Regular and Sparse
/// are refused: they have no value between their nodes.
pub fn interpolate_z(known: [&[f64]; 3], at: [&[f64]; 2], opts: &GridOptions) -> Result<Vec<f64>, MatrixError> {
    let Some(method) = surface_method(opts) else {
        return Err(invalid(format!(
            "{} cannot be read between the points; choose another method",
            opts.method.label()
        )));
    };
    let n = known.iter().map(|k| k.len()).min().unwrap_or(0);
    let scattered: Vec<(f64, f64, f64)> = (0..n)
        .filter(|&i| known.iter().all(|k| k[i].is_finite()))
        .map(|i| (known[0][i], known[1][i], known[2][i]))
        .collect();
    // The smoothing spline takes the points as they are (as in the window).
    let smoothing = opts.method == GridMethod::ThinPlateSpline && opts.tps_smoothing != 0.0;
    let points = if smoothing { scattered } else { merged_points(&scattered, opts) };
    if points.len() < 2 {
        return Err(invalid(format!("the XYZ columns hold {} usable point(s); more are needed", points.len())));
    }
    let m = at[0].len().max(at[1].len());
    let place = |i: usize| (at[0].get(i).copied().unwrap_or(f64::NAN), at[1].get(i).copied().unwrap_or(f64::NAN));
    let queries: Vec<(f64, f64)> = (0..m).map(place).filter(|(x, y)| x.is_finite() && y.is_finite()).collect();
    let mut surface = Surface::new(&points, method, queries.len()).map_err(|e| match e {
        GridError::TooMuchWork => too_much_work_for_z(),
        e => invalid(format!("the data has {} usable points: {e}", points.len())),
    })?;
    surface.check_work(queries.iter().copied()).map_err(|e| match e {
        GridError::TooMuchWork => too_much_work_for_z(),
        e => invalid(e.to_string()),
    })?;
    let boundary =
        if opts.no_extrapolation { Some(Boundary::new(&points).map_err(|e| invalid(e.to_string()))?) } else { None };
    Ok((0..m)
        .map(|i| {
            let (x, y) = place(i);
            if !(x.is_finite() && y.is_finite()) || boundary.as_ref().is_some_and(|b| !b.holds(x, y)) {
                f64::NAN
            } else {
                surface.at(x, y)
            }
        })
        .collect())
}

/// Origin's `xyz_tps`: a smoothing thin plate spline through the points, read off a `cols` x `rows` grid over the
/// bounding box of the points (0 means 35); see [`xyz_gridding`].
pub fn tps_to_matrix(
    x: &[f64],
    y: &[f64],
    z: &[f64],
    cols: usize,
    rows: usize,
    name: &str,
) -> Result<MatrixSheet, MatrixError> {
    let opts = GridOptions { method: GridMethod::ThinPlateSpline, cols, rows, ..GridOptions::default() };
    xyz_gridding(x, y, z, &opts, name).map(|(m, _)| m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(x: &[f64], y: &[f64], z: &[f64], opts: GridOptions) -> (MatrixSheet, GridMethod) {
        xyz_gridding(x, y, z, &opts, "M").unwrap()
    }

    #[test]
    fn automatic_takes_a_regular_grid_as_it_is_and_grids_scattered_points() {
        let (x, y, z) = ([1.0, 2.0, 1.0, 2.0], [5.0, 5.0, 7.0, 7.0], [1.0, 2.0, 3.0, 4.0]);
        let (m, method) = grid(&x, &y, &z, GridOptions::default());
        assert_eq!((method, m.cols, m.rows, m.value(1, 1)), (GridMethod::Regular, 2, 2, 4.0));
        assert_eq!(regular_grid_of(&x, &y, &z, None, None), Some((2, 2)));
        // Points on a line across a grid fill too little of it.
        let d = [0.0, 1.0, 2.0, 3.0, 4.0];
        assert_eq!(regular_grid_of(&d, &d, &d, None, None), None);
        let (x, y, z) = ([0.0, 1.0, 0.0, 1.0, 0.4], [0.0, 0.0, 1.0, 1.0, 0.7], [0.0, 1.0, 2.0, 3.0, 1.8]);
        assert_eq!(grid(&x, &y, &z, GridOptions::default()).1, GridMethod::RenkaCline);
    }

    #[test]
    fn duplicates_are_replaced_as_chosen() {
        let (x, y, z) = ([0.0, 1.0, 0.0, 1.0, 1.0], [0.0, 0.0, 1.0, 1.0, 1.0], [0.0, 1.0, 2.0, 3.0, 9.0]);
        for (duplicates, corner) in
            [(Duplicates::Mean, 6.0), (Duplicates::Sum, 12.0), (Duplicates::Minimum, 3.0), (Duplicates::Maximum, 9.0)]
        {
            for method in [GridMethod::Regular, GridMethod::Nearest] {
                let opts = GridOptions { method, duplicates, cols: 2, rows: 2, ..GridOptions::default() };
                assert_eq!(grid(&x, &y, &z, opts).0.value(1, 1), corner, "{duplicates:?} {method:?}");
            }
        }
    }

    #[test]
    fn scattered_points_of_three_decimals_are_not_laid_out_on_their_grid() {
        // 200 points on a grid of step 0.001: about 10 000 x 10 000 cells, which must not be made to say no.
        let at = |i: usize, f: f64| ((i as f64 * f) % 1.0 * 10_000.0).round() / 1000.0;
        let x: Vec<f64> = (0..200).map(|i| at(i, 0.618_033_988_7)).collect();
        let y: Vec<f64> = (0..200).map(|i| at(i, 0.754_877_666_2)).collect();
        let start = std::time::Instant::now();
        for _ in 0..50 {
            assert_eq!(regular_grid_of(&x, &y, &x, None, None), None);
        }
        assert!(start.elapsed().as_secs_f64() < 5.0, "{:?}", start.elapsed());
    }

    #[test]
    fn regular_takes_the_chosen_value_for_places_that_differ_by_rounding() {
        let (x, y, z) = ([0.0, 0.3, 0.0, 0.3, 0.1 + 0.2], [0.0, 0.0, 1.0, 1.0, 1.0], [1.0, 2.0, 3.0, 4.0, 14.0]);
        for (duplicates, corner) in [(Duplicates::Maximum, 14.0), (Duplicates::Sum, 18.0), (Duplicates::Median, 9.0)] {
            let opts = GridOptions { method: GridMethod::Regular, duplicates, ..GridOptions::default() };
            let m = grid(&x, &y, &z, opts).0;
            assert_eq!((m.cols, m.rows, m.value(1, 1)), (2, 2, corner), "{duplicates:?}");
        }
    }

    #[test]
    fn the_duplicate_rule_does_not_change_the_size_of_a_regular_matrix() {
        // The last row of the grid has no Z.
        let (x, y) = ([0.0, 1.0, 0.0, 1.0, 0.0, 1.0], [0.0, 0.0, 1.0, 1.0, 2.0, 2.0]);
        let z = [1.0, 2.0, 3.0, 4.0, f64::NAN, f64::NAN];
        for duplicates in Duplicates::ALL {
            let opts = GridOptions { method: GridMethod::Regular, duplicates, ..GridOptions::default() };
            let m = grid(&x, &y, &z, opts).0;
            assert_eq!((m.cols, m.rows, m.y_to), (2, 3, 2.0), "{duplicates:?}");
        }
    }

    #[test]
    fn the_thin_plate_spline_without_smoothing_goes_through_the_points() {
        let (x, y, z) = ([0.0, 1.0, 0.0, 1.0, 0.5], [0.0, 0.0, 1.0, 1.0, 0.5], [0.0, 0.0, 0.0, 0.0, 1.0]);
        let middle = |tps_smoothing| {
            let method = GridMethod::ThinPlateSpline;
            let opts = GridOptions { method, tps_smoothing, cols: 3, rows: 3, ..GridOptions::default() };
            grid(&x, &y, &z, opts).0.value(1, 1)
        };
        assert!((middle(0.0) - 1.0).abs() < 1e-9 && middle(0.5) < 0.9, "{} {}", middle(0.0), middle(0.5));
    }

    #[test]
    fn too_few_points_are_not_called_a_line() {
        let opts = GridOptions { method: GridMethod::RenkaCline, ..GridOptions::default() };
        let e = xyz_gridding(&[1.0], &[2.0], &[3.0], &opts, "M").unwrap_err().to_string();
        assert!(e.contains("at least 3 points"), "{e}");
    }

    #[test]
    fn ranges_restrict_the_points_and_the_matrix_and_bad_ones_are_refused() {
        let (x, y, z) = ([0.0, 1.0, 2.0, 10.0], [0.0, 1.0, 2.0, 0.0], [1.0, 2.0, 3.0, 99.0]);
        let opts = GridOptions {
            method: GridMethod::Nearest,
            cols: 3,
            rows: 2,
            x_range: Some((-1.0, 3.0)),
            ..GridOptions::default()
        };
        let m = grid(&x, &y, &z, opts).0;
        assert_eq!((m.x_from, m.x_to, m.y_from, m.y_to), (-1.0, 3.0, 0.0, 2.0));
        assert!(m.values().iter().all(|&v| v < 99.0));
        let bad = GridOptions { x_range: Some((1.0, 1.0)), ..opts };
        assert!(xyz_gridding(&x, &y, &z, &bad, "M").is_err());
        let none = GridOptions { x_range: Some((20.0, 30.0)), ..opts };
        assert!(xyz_gridding(&x, &y, &z, &none, "M").is_err());
    }

    #[test]
    fn large_offsets_do_not_join_different_places() {
        // The relative tolerance would join everything at 1E9.
        let x: Vec<f64> = [0.0, 1.0, 0.0, 1.0, 0.5].iter().map(|v| v + 1e9).collect();
        let (y, z) = ([0.0, 0.0, 1.0, 1.0, 0.4], [0.0, 1.0, 2.0, 3.0, 1.3]);
        let opts = GridOptions { method: GridMethod::RenkaCline, cols: 3, rows: 3, ..GridOptions::default() };
        let m = grid(&x, &y, &z, opts).0;
        assert_eq!((m.value(0, 0), m.value(2, 2)), (0.0, 3.0));
    }

    /// Origin's `xyz_tps` gives the same numbers for a missing Z as for a Z of 0 (measured).
    #[test]
    fn a_missing_z_counts_as_zero() {
        let (x, y) = ([0.0, 4.0, 1.0, 3.0, 9.0], [0.0, 1.0, 5.0, 4.0, 2.0]);
        let missing = tps_to_matrix(&x, &y, &[1.0, 2.0, 3.0, 4.0, f64::NAN], 4, 3, "M").unwrap();
        let zero = tps_to_matrix(&x, &y, &[1.0, 2.0, 3.0, 4.0, 0.0], 4, 3, "M").unwrap();
        assert_eq!(missing.x_to, 9.0);
        assert_eq!(missing, zero);
    }

    #[test]
    fn interpolate_z_too_large_a_job_gets_its_own_advice() {
        // 20 000 points times 200 001 places is above the work limit of the Renka-Cline surface.
        let n = 20_000;
        let x: Vec<f64> = (0..n).map(|i| (i % 141) as f64).collect();
        let y: Vec<f64> = (0..n).map(|i| (i / 141) as f64).collect();
        let z: Vec<f64> = x.iter().zip(&y).map(|(a, b)| a + 2.0 * b).collect();
        let places = vec![0.5; 200_001];
        let opts = GridOptions { method: GridMethod::RenkaCline, ..GridOptions::default() };
        let err = interpolate_z([&x, &y, &z], [&places, &places], &opts).unwrap_err().to_string();
        assert!(err.contains("fewer rows"), "{err}");
        assert!(!err.contains("matrix"), "{err}");
    }
}

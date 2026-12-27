//! Origin's matrix tools (T835): 2D Volume Integrate (Analysis > Mathematics), Replace (Edit >
//! Replace), 2D Interpolate/Extrapolate (Analysis > Mathematics) and the ASCII export of a
//! matrix (File > Export). The facts come from OriginLab's published help; the edge rules are
//! Argos's choice, as `docs/spec/matrices.md` section 7o says. Nothing here is measured in Origin.

use crate::column::ColumnData;
use crate::matrix::{MatrixError, MatrixSheet, check_cells, spaced};
use argos_calc::{InterpMethod, InterpOptions, interp1};

/// Volume between the plane Z = 0 and the matrix surface (Origin's `integ2`, menu "2D Volume
/// Integrate"). Every cell between four neighbouring points contributes the mean of its corners
/// times `dx * dy`, where `dx` and `dy` are the spacing of the columns and rows (the X and Y
/// ranges divided by the number of gaps, taken as positive). A cell with a missing corner is
/// left out. Returns the volume and the number of cells left out.
pub fn volume(sheet: &MatrixSheet) -> Result<(f64, usize), MatrixError> {
    if sheet.rows < 2 || sheet.cols < 2 {
        return Err(MatrixError::Invalid("the volume needs at least 2 rows and 2 columns".into()));
    }
    let dx = (sheet.x_to - sheet.x_from).abs() / (sheet.cols - 1) as f64;
    let dy = (sheet.y_to - sheet.y_from).abs() / (sheet.rows - 1) as f64;
    let mut total = 0.0;
    let mut complete = 0usize;
    let mut left_out = 0usize;
    for i in 0..sheet.rows - 1 {
        for j in 0..sheet.cols - 1 {
            let corners = [sheet.value(i, j), sheet.value(i, j + 1), sheet.value(i + 1, j), sheet.value(i + 1, j + 1)];
            if corners.iter().any(|v| v.is_nan()) {
                left_out += 1;
                continue;
            }
            complete += 1;
            total += corners.iter().sum::<f64>() / 4.0 * dx * dy;
        }
    }
    if complete == 0 {
        return Err(MatrixError::Invalid("no cell has four numbers, so there is no volume to integrate".into()));
    }
    Ok((total, left_out))
}

/// The condition of [`replace`] (Origin's `cond`): `Eq` is =, `Lt` is <, `Le` is <=, `Gt` is >,
/// `Ge` is >= and `Ne` is <>.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum ReplaceCondition {
    Eq,
    Lt,
    Le,
    Gt,
    Ge,
    Ne,
}

/// Options of [`replace`] (Origin's `mreplace`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct ReplaceOptions {
    pub condition: ReplaceCondition,
    /// The value to find; NaN is a missing value ("--").
    pub find: f64,
    /// The new value; NaN is a missing value.
    pub replace: f64,
    /// "Absolute Error": with `Eq`, a value closer than this to `find` is equal. Zero means
    /// exactly equal. Not used by `Lt`, `Gt` and `Ne`.
    pub tolerance: f64,
    /// Compare the absolute value of each cell with `find`.
    pub absolute: bool,
    /// A cell that was negative gets `-replace` instead of `replace`.
    pub keep_sign: bool,
    /// Cells that do not meet the condition become missing.
    pub else_missing: bool,
}

/// Whether a cell meets the condition. A missing cell meets only `Eq` with a missing `find`; a
/// number never equals a missing `find`, but it is `Ne` to it.
fn meets(v: f64, o: &ReplaceOptions) -> bool {
    if v.is_nan() {
        return o.condition == ReplaceCondition::Eq && o.find.is_nan();
    }
    let x = if o.absolute { v.abs() } else { v };
    let equal = if o.tolerance > 0.0 { (x - o.find).abs() < o.tolerance } else { x == o.find };
    match o.condition {
        ReplaceCondition::Eq => equal,
        ReplaceCondition::Ne => x != o.find,
        ReplaceCondition::Lt => x < o.find,
        ReplaceCondition::Gt => x > o.find,
        // Argos's choice: "or equal" uses the same tolerance as `Eq`.
        ReplaceCondition::Le => x < o.find || equal,
        ReplaceCondition::Ge => x > o.find || equal,
    }
}

/// Replaces the cells that meet the condition (Origin's `mreplace`, menu Edit > Replace). Returns
/// the new sheet (the same name, identity and labels) and the number of cells found.
pub fn replace(sheet: &MatrixSheet, o: &ReplaceOptions) -> (MatrixSheet, usize) {
    let mut found = 0usize;
    let out: Vec<f64> = sheet
        .values()
        .iter()
        .map(|&v| {
            if meets(v, o) {
                found += 1;
                if o.keep_sign && v < 0.0 { -o.replace } else { o.replace }
            } else if o.else_missing {
                f64::NAN
            } else {
                v
            }
        })
        .collect();
    let mut s = sheet.clone();
    s.data = ColumnData::numeric(out);
    (s, found)
}

/// The method of [`interpolate`]. Origin also has bicubic convolution, biquadratic and bicubic
/// Lagrange, which are left out (see the task T835).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum InterpolateMethod {
    Nearest,
    Bilinear,
    /// Tensor product of cubic splines with not-a-knot ends (Origin's default).
    Spline,
}

/// Options of [`interpolate`] (Origin's `minterp2`): the size and the X and Y ranges of the new
/// matrix (`x_range` is from the first column to the last, likewise `y_range`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct InterpolateOptions {
    pub method: InterpolateMethod,
    pub rows: usize,
    pub cols: usize,
    pub x_range: (f64, f64),
    pub y_range: (f64, f64),
}

/// Where position `t` lies on a uniform axis of `n` nodes from `first` to `last` (placed as
/// [`spaced`] places them): the lower node `k` used, the upper node `k + 1` and the weight of the
/// upper one (0 at node `k`, 1 at node `k + 1`). Outside the axis the end segment continues, so the
/// weight is below 0 or above 1. The index comes from the position, not from a search, so a long
/// axis costs nothing and tiny or reversed ranges work. A single node, or equal ends, give node 0
/// with weight 0.
fn bracket(first: f64, last: f64, n: usize, t: f64) -> (usize, usize, f64) {
    let upper = usize::from(n > 1);
    if n <= 1 || first == last {
        return (0, upper, 0.0);
    }
    let s = (t - first) / (last - first) * (n - 1) as f64;
    // A position that is on a node or halfway between two but for rounding is put there exactly. The rounding of `t` and
    // of the ends counts in units of the spacing.
    let spacing = (last - first).abs() / (n - 1) as f64;
    let size = first.abs().max(last.abs()).max(t.abs());
    let allowance = (1e-12 + 4.0 * f64::EPSILON * size / spacing).min(0.01);
    let half = (2.0 * s).round() / 2.0;
    let s = if (s - half).abs() <= allowance { half } else { s };
    let k = if s <= 0.0 { 0 } else { (s.floor() as usize).min(n - 2) };
    (k, k + 1, s - k as f64)
}

/// Spline through the points `(c, v)` evaluated at `at`, with not-a-knot ends. One point gives a
/// constant. The values must all be numbers.
fn spline_line(c: &[f64], v: &[f64], at: &[f64]) -> Vec<f64> {
    if c.len() == 1 {
        return vec![v[0]; at.len()];
    }
    let opts = InterpOptions { method: InterpMethod::CubicSpline, ..InterpOptions::default() };
    interp1(c, v, at, &opts)
}

/// 2D Interpolate/Extrapolate (Origin's `minterp2`): a new matrix of `opts.rows` x `opts.cols`
/// with values at the positions of its own grid, from the input matrix. The result keeps the
/// name and the X, Y and Z labels of the input; the caller gives it its book.
///
/// Outside the input range Bilinear and Spline continue the end piece, and Nearest takes the edge.
/// A tie in Nearest takes the higher index. A missing value makes Nearest and Bilinear give a
/// missing result wherever one of the cells used is missing; Spline refuses such input.
pub fn interpolate(sheet: &MatrixSheet, opts: &InterpolateOptions) -> Result<MatrixSheet, MatrixError> {
    if opts.rows == 0 || opts.cols == 0 {
        return Err(MatrixError::Invalid("the new matrix needs at least one column and one row".into()));
    }
    check_cells(opts.rows, opts.cols)?;
    if ![opts.x_range.0, opts.x_range.1, opts.y_range.0, opts.y_range.1].iter().all(|v| v.is_finite()) {
        return Err(MatrixError::Invalid("the X and Y ranges must be numbers".into()));
    }
    if sheet.rows == 0 || sheet.cols == 0 || sheet.values().is_empty() {
        return Err(MatrixError::Invalid("the matrix has no numbers to interpolate".into()));
    }
    if sheet.cols > 1 && sheet.x_from == sheet.x_to {
        return Err(MatrixError::Invalid(
            "the X range of the matrix is a single value: give it two different ends".into(),
        ));
    }
    if sheet.rows > 1 && sheet.y_from == sheet.y_to {
        return Err(MatrixError::Invalid(
            "the Y range of the matrix is a single value: give it two different ends".into(),
        ));
    }
    let xs: Vec<f64> = (0..sheet.cols).map(|c| sheet.x_at(c)).collect();
    let ys: Vec<f64> = (0..sheet.rows).map(|r| sheet.y_at(r)).collect();
    let xo: Vec<f64> = (0..opts.cols).map(|c| spaced(opts.x_range.0, opts.x_range.1, c, opts.cols)).collect();
    let yo: Vec<f64> = (0..opts.rows).map(|r| spaced(opts.y_range.0, opts.y_range.1, r, opts.rows)).collect();
    // the input nodes used for each new column and row, found once
    let xb: Vec<(usize, usize, f64)> = xo.iter().map(|&t| bracket(sheet.x_from, sheet.x_to, sheet.cols, t)).collect();
    let yb: Vec<(usize, usize, f64)> = yo.iter().map(|&t| bracket(sheet.y_from, sheet.y_to, sheet.rows, t)).collect();
    let z = |r: usize, c: usize| sheet.value(r, c);
    let mut out = Vec::with_capacity(opts.rows * opts.cols);
    match opts.method {
        InterpolateMethod::Nearest => {
            for &(r0, r1, wy) in &yb {
                let r = nearest(r0, r1, wy);
                for &(c0, c1, wx) in &xb {
                    out.push(z(r, nearest(c0, c1, wx)));
                }
            }
        }
        InterpolateMethod::Bilinear => {
            for &(r0, r1, wy) in &yb {
                for &(c0, c1, wx) in &xb {
                    let corners = [z(r0, c0), z(r0, c1), z(r1, c0), z(r1, c1)];
                    out.push(if corners.iter().any(|v| v.is_nan()) {
                        f64::NAN
                    } else {
                        (1.0 - wy) * ((1.0 - wx) * corners[0] + wx * corners[1])
                            + wy * ((1.0 - wx) * corners[2] + wx * corners[3])
                    });
                }
            }
        }
        InterpolateMethod::Spline => {
            if sheet.values().iter().any(|v| !v.is_finite()) {
                return Err(MatrixError::Invalid(
                    "the spline needs every value of the matrix to be a number: fill the missing ones first".into(),
                ));
            }
            // along the rows first (each input row through the new columns), then along the new columns
            let mut mid = vec![0.0; sheet.rows * opts.cols];
            for r in 0..sheet.rows {
                let row: Vec<f64> = (0..sheet.cols).map(|c| z(r, c)).collect();
                for (c, v) in spline_line(&xs, &row, &xo).into_iter().enumerate() {
                    mid[r * opts.cols + c] = v;
                }
            }
            let mut grid = vec![0.0; opts.rows * opts.cols];
            for c in 0..opts.cols {
                let col: Vec<f64> = (0..sheet.rows).map(|r| mid[r * opts.cols + c]).collect();
                for (r, v) in spline_line(&ys, &col, &yo).into_iter().enumerate() {
                    grid[r * opts.cols + c] = v;
                }
            }
            out = grid;
        }
    }
    let mut s = sheet.like(opts.rows, opts.cols, out);
    s.x_from = opts.x_range.0;
    s.x_to = opts.x_range.1;
    s.y_from = opts.y_range.0;
    s.y_to = opts.y_range.1;
    Ok(s)
}

/// The nearer of the nodes `k0` and `k1` for a weight `w` of `k1` (see [`bracket`]). A tie takes the
/// higher node; [`bracket`] has already removed the rounding of the position.
fn nearest(k0: usize, k1: usize, w: f64) -> usize {
    if w >= 0.5 { k1 } else { k0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A matrix of `rows` x `cols` numbers from `f(row, col)`, with the given ranges.
    fn grid(rows: usize, cols: usize, x: (f64, f64), y: (f64, f64), f: impl Fn(usize, usize) -> f64) -> MatrixSheet {
        let v = (0..rows).flat_map(|r| (0..cols).map(move |c| (r, c))).map(|(r, c)| f(r, c)).collect();
        MatrixSheet::from_values("M", 1, rows, cols, v, x, y).unwrap()
    }

    /// Rows of a sheet as a vector of vectors, for comparing with the numbers in the brief.
    fn rows_of(s: &MatrixSheet) -> Vec<Vec<f64>> {
        (0..s.rows).map(|r| (0..s.cols).map(|c| s.value(r, c)).collect()).collect()
    }

    fn close(a: &[Vec<f64>], b: &[Vec<f64>], tol: f64) {
        assert_eq!(a.len(), b.len());
        for (ra, rb) in a.iter().zip(b) {
            assert_eq!(ra.len(), rb.len());
            for (x, y) in ra.iter().zip(rb) {
                let same_missing = x.is_nan() && y.is_nan();
                assert!(same_missing || (x - y).abs() <= tol, "{x} differs from {y} (tolerance {tol}); rows {a:?}");
            }
        }
    }

    // A. Volume. Expected values from scipy.integrate.trapezoid applied twice, see the task T835.
    #[test]
    fn a1_volume_of_a_small_matrix_is_29() {
        // 3 rows x 4 columns, X 0..3 and Y 0..2: dx = dy = 1
        let s = MatrixSheet::from_values(
            "M",
            1,
            3,
            4,
            vec![1.0, 2.0, 4.0, 7.0, 2.0, 3.0, 5.0, 8.0, 5.0, 6.0, 8.0, 11.0],
            (0.0, 3.0),
            (0.0, 2.0),
        )
        .unwrap();
        assert_eq!(volume(&s).unwrap(), (29.0, 0));
    }

    #[test]
    fn a1_reversed_x_range_gives_the_same_volume() {
        let s = MatrixSheet::from_values(
            "M",
            1,
            3,
            4,
            vec![1.0, 2.0, 4.0, 7.0, 2.0, 3.0, 5.0, 8.0, 5.0, 6.0, 8.0, 11.0],
            (3.0, 0.0),
            (0.0, 2.0),
        )
        .unwrap();
        assert_eq!(volume(&s).unwrap(), (29.0, 0));
    }

    #[test]
    fn a1_a_missing_first_value_leaves_out_one_cell() {
        let s = MatrixSheet::from_values(
            "M",
            1,
            3,
            4,
            vec![f64::NAN, 2.0, 4.0, 7.0, 2.0, 3.0, 5.0, 8.0, 5.0, 6.0, 8.0, 11.0],
            (0.0, 3.0),
            (0.0, 2.0),
        )
        .unwrap();
        // 29 minus the first cell (mean 2) gives 27
        assert_eq!(volume(&s).unwrap(), (27.0, 1));
    }

    #[test]
    fn a2_volume_of_a_wavy_surface_matches_the_trapezoid_rule() {
        // 4 rows x 5 columns, X 1..10, Y 1..10, z = sin(i) + cos(j) + 10 with i the row and j the
        // column, both counted from 1 (the brief's formula). Expected 806.1363310 from
        // scipy.integrate.trapezoid over both axes; counted from 0 scipy gives 845.1495258 instead.
        let s = grid(4, 5, (1.0, 10.0), (1.0, 10.0), |i, j| ((i + 1) as f64).sin() + ((j + 1) as f64).cos() + 10.0);
        let (v, left) = volume(&s).unwrap();
        assert_eq!(left, 0);
        assert!((v - 806.1363310).abs() <= 1e-9 * 806.1363310, "{v}");
    }

    #[test]
    fn volume_needs_two_rows_and_a_complete_cell() {
        let one_row = grid(1, 3, (0.0, 2.0), (0.0, 0.0), |_, _| 1.0);
        assert!(volume(&one_row).is_err());
        let all_missing = grid(2, 2, (0.0, 1.0), (0.0, 1.0), |_, _| f64::NAN);
        assert!(volume(&all_missing).is_err());
    }

    // C. Replace on 2 rows x 3 columns [-3, -1, 0], [1, 2.005, --].
    fn input() -> MatrixSheet {
        MatrixSheet::from_values("M", 1, 2, 3, vec![-3.0, -1.0, 0.0, 1.0, 2.005, f64::NAN], (1.0, 3.0), (1.0, 2.0))
            .unwrap()
    }

    fn opts(condition: ReplaceCondition, find: f64, replace: f64) -> ReplaceOptions {
        ReplaceOptions {
            condition,
            find,
            replace,
            tolerance: 0.01,
            absolute: false,
            keep_sign: false,
            else_missing: false,
        }
    }

    #[test]
    fn c1_equal_with_tolerance_changes_only_the_close_value() {
        let (s, n) = replace(&input(), &opts(ReplaceCondition::Eq, 2.0, 9.0));
        assert_eq!(n, 1);
        close(&rows_of(&s), &[vec![-3.0, -1.0, 0.0], vec![1.0, 9.0, f64::NAN]], 0.0);
    }

    #[test]
    fn c2_greater_with_absolute_value_and_keep_sign() {
        let o = ReplaceOptions { absolute: true, keep_sign: true, ..opts(ReplaceCondition::Gt, 1.5, 10.0) };
        let (s, n) = replace(&input(), &o);
        assert_eq!(n, 2);
        close(&rows_of(&s), &[vec![-10.0, -1.0, 0.0], vec![1.0, 10.0, f64::NAN]], 0.0);
    }

    #[test]
    fn c3_not_equal_zero_with_else_missing() {
        let o = ReplaceOptions { else_missing: true, ..opts(ReplaceCondition::Ne, 0.0, 1.0) };
        let (s, n) = replace(&input(), &o);
        assert_eq!(n, 4);
        close(&rows_of(&s), &[vec![1.0, 1.0, f64::NAN], vec![1.0, 1.0, f64::NAN]], 0.0);
    }

    #[test]
    fn c4_equal_missing_replaces_only_the_missing_cell() {
        let (s, n) = replace(&input(), &opts(ReplaceCondition::Eq, f64::NAN, 7.0));
        assert_eq!(n, 1);
        close(&rows_of(&s), &[vec![-3.0, -1.0, 0.0], vec![1.0, 2.005, 7.0]], 0.0);
    }

    #[test]
    fn replace_keeps_the_identity_and_labels_of_the_sheet() {
        let mut s = input();
        s.z.long_name = "Height".into();
        let (r, _) = replace(&s, &opts(ReplaceCondition::Eq, 2.0, 9.0));
        assert_eq!((r.name.as_str(), r.data_id, r.rows, r.cols), ("M", 1, 2, 3));
        assert_eq!(r.z.long_name, "Height");
    }

    #[test]
    fn equal_with_zero_tolerance_is_exact() {
        let o = ReplaceOptions { tolerance: 0.0, ..opts(ReplaceCondition::Eq, 2.0, 9.0) };
        assert_eq!(replace(&input(), &o).1, 0);
    }

    #[test]
    fn less_or_equal_uses_the_tolerance_for_equal() {
        // Argos's choice: "or equal" uses the same tolerance as "=": 2.005 is equal to 2 within 0.01
        let (_, n) = replace(&input(), &opts(ReplaceCondition::Le, 2.0, 0.0));
        assert_eq!(n, 5);
        let (_, n) = replace(&input(), &opts(ReplaceCondition::Ge, 2.0, 0.0));
        assert_eq!(n, 1);
    }

    // B. Interpolate. Input 4 rows x 5 columns, X 0..4, Y 0..3, z = sin(x) + 0.5 y^2 + 0.1 x y.
    fn wavy() -> MatrixSheet {
        // row r is y = r, column c is x = c (the input's ranges are X 0..4 and Y 0..3)
        grid(4, 5, (0.0, 4.0), (0.0, 3.0), |r, c| {
            let (x, y) = (c as f64, r as f64);
            x.sin() + 0.5 * y * y + 0.1 * x * y
        })
    }

    fn target(method: InterpolateMethod) -> InterpolateOptions {
        InterpolateOptions { method, rows: 3, cols: 4, x_range: (0.0, 4.0), y_range: (0.0, 3.0) }
    }

    #[test]
    fn b_spline_matches_scipy() {
        // Expected from scipy RectBivariateSpline(s=0), rows from first to last
        let s = interpolate(&wavy(), &target(InterpolateMethod::Spline)).unwrap();
        close(
            &rows_of(&s),
            &[
                vec![0.0, 0.9626088883, 0.4559613570, -0.7568024953],
                vec![1.1250000000, 2.2876088883, 1.9809613570, 0.9681975047],
                vec![4.5000000000, 5.8626088883, 5.7559613570, 4.9431975047],
            ],
            1e-9,
        );
    }

    #[test]
    fn b_bilinear_matches_scipy() {
        // Expected from scipy RegularGridInterpolator (linear)
        let s = interpolate(&wavy(), &target(InterpolateMethod::Bilinear)).unwrap();
        close(
            &rows_of(&s),
            &[
                vec![0.0, 0.8640797988, 0.3971791476, -0.7568024953],
                vec![1.2500000000, 2.3140797988, 2.0471791476, 1.0931975047],
                vec![4.5000000000, 5.7640797988, 5.6971791476, 4.9431975047],
            ],
            1e-9,
        );
    }

    #[test]
    fn b_nearest_takes_the_higher_index_at_a_tie() {
        // y = 1.5 lies between rows 1 and 2 (y = 1 and 2); the tie takes y = 2
        let s = interpolate(&wavy(), &target(InterpolateMethod::Nearest)).unwrap();
        close(
            &rows_of(&s),
            &[
                vec![0.0, 0.8414709848, 0.1411200081, -0.7568024953],
                vec![2.0000000000, 3.0414709848, 2.7411200081, 2.0431975047],
                vec![4.5000000000, 5.6414709848, 5.5411200081, 4.9431975047],
            ],
            1e-9,
        );
    }

    #[test]
    fn b_the_same_size_and_ranges_give_the_input_back() {
        let input = wavy();
        for m in [InterpolateMethod::Nearest, InterpolateMethod::Bilinear, InterpolateMethod::Spline] {
            let o = InterpolateOptions { method: m, rows: 4, cols: 5, x_range: (0.0, 4.0), y_range: (0.0, 3.0) };
            let s = interpolate(&input, &o).unwrap();
            close(&rows_of(&s), &rows_of(&input), 1e-9);
        }
    }

    #[test]
    fn b_spline_refuses_a_missing_value() {
        let mut s = wavy();
        s.set_value(1, 1, f64::NAN).unwrap();
        assert!(interpolate(&s, &target(InterpolateMethod::Spline)).is_err());
    }

    #[test]
    fn b_bilinear_and_nearest_give_missing_next_to_a_missing_value() {
        let mut s = wavy();
        s.set_value(0, 0, f64::NAN).unwrap();
        let b = interpolate(&s, &target(InterpolateMethod::Bilinear)).unwrap();
        assert!(b.value(0, 0).is_nan());
        assert!(!b.value(2, 3).is_nan());
        let n = interpolate(&s, &target(InterpolateMethod::Nearest)).unwrap();
        assert!(n.value(0, 0).is_nan());
    }

    #[test]
    fn b_outside_the_range_the_end_piece_continues_and_nearest_takes_the_edge() {
        let s = wavy();
        let o = InterpolateOptions {
            method: InterpolateMethod::Bilinear,
            rows: 1,
            cols: 1,
            x_range: (5.0, 5.0),
            y_range: (0.0, 0.0),
        };
        // z(y = 0, x = 5) continues the line through x = 3 and x = 4 at y = 0
        let b = interpolate(&s, &o).unwrap();
        let expect = s.value(0, 4) + (s.value(0, 4) - s.value(0, 3));
        assert!((b.value(0, 0) - expect).abs() < 1e-12);
        let o = InterpolateOptions { method: InterpolateMethod::Nearest, ..o };
        assert_eq!(interpolate(&s, &o).unwrap().value(0, 0), s.value(0, 4));
    }

    #[test]
    fn a_range_that_is_not_a_number_is_refused() {
        let o = InterpolateOptions { x_range: (f64::NAN, 4.0), ..target(InterpolateMethod::Bilinear) };
        assert!(interpolate(&wavy(), &o).is_err());
        let o = InterpolateOptions { y_range: (0.0, f64::INFINITY), ..target(InterpolateMethod::Nearest) };
        assert!(interpolate(&wavy(), &o).is_err());
    }

    /// The values of a single row (a 1 x n matrix) of `cols` numbers from `f(col)`.
    fn row_of(cols: usize, x: (f64, f64), f: impl Fn(usize) -> f64) -> MatrixSheet {
        grid(1, cols, x, (0.0, 1.0), |_, c| f(c))
    }

    // Ties (review of T835): 11 input columns from 0 to 1 onto 21 columns from 0 to 1. The new
    // columns at 0.05, 0.15, ... 0.95 lie exactly halfway; the higher node must win each time.
    #[test]
    fn a_tie_between_two_nodes_takes_the_higher_one_for_all_ten_midpoints() {
        let input = grid(2, 11, (0.0, 1.0), (0.0, 1.0), |_, c| c as f64);
        let o = InterpolateOptions {
            method: InterpolateMethod::Nearest,
            rows: 1,
            cols: 21,
            x_range: (0.0, 1.0),
            y_range: (0.0, 1.0),
        };
        let s = interpolate(&input, &o).unwrap();
        for c in 0..21 {
            // new column c lies at c / 20; the nodes are c' / 10. Odd c are midpoints.
            let expected = if c % 2 == 1 { (c + 1) / 2 } else { c / 2 };
            assert_eq!(s.value(0, c), expected as f64, "new column {c}");
        }
    }

    // Dates per minute: the rounding of a position grows with its size against the spacing. Every odd new column is a midpoint.
    #[test]
    fn a_tie_takes_the_higher_node_also_far_from_zero_and_between_uneven_numbers() {
        for (x, n) in [((2460000.0, 2460001.0), 1441), ((45001.0, 45000.0), 1441), ((1.0, 2.0), 11)] {
            let o = InterpolateOptions {
                method: InterpolateMethod::Nearest,
                rows: 1,
                cols: 2 * n - 1,
                x_range: x,
                y_range: (0.0, 1.0),
            };
            let s = interpolate(&row_of(n, x, |c| c as f64), &o).unwrap();
            let wrong = (0..2 * n - 1).filter(|&c| s.value(0, c) != c.div_ceil(2) as f64).count();
            assert_eq!(wrong, 0, "X {x:?}");
        }
    }

    // On its own grid a column uses itself and the next one (the last column: the one before), so a missing column m
    // blanks m - 1 and m, whatever the rounding of the positions.
    #[test]
    fn a_missing_column_blanks_the_same_neighbours_everywhere() {
        let o = InterpolateOptions {
            method: InterpolateMethod::Bilinear,
            rows: 1,
            cols: 11,
            x_range: (1.0, 2.0),
            y_range: (0.0, 1.0),
        };
        for m in 1..10 {
            let input = row_of(11, (1.0, 2.0), |c| if c == m { f64::NAN } else { c as f64 });
            let s = interpolate(&input, &o).unwrap();
            let blank: Vec<usize> = (0..11).filter(|&c| s.value(0, c).is_nan()).collect();
            let expected = if m == 9 { vec![8, 9, 10] } else { vec![m - 1, m] };
            assert_eq!(blank, expected, "column {m} missing");
        }
    }

    // Tiny spacing (review of T835): nodes 0 .. 4e-170, the position 2.5e-170 is a midpoint of cells 2 and 3.
    #[test]
    fn tiny_ranges_locate_the_cell_from_the_position() {
        let input = row_of(5, (0.0, 4e-170), |c| c as f64);
        let at =
            |m| InterpolateOptions { method: m, rows: 1, cols: 1, x_range: (2.5e-170, 2.5e-170), y_range: (0.0, 1.0) };
        // Bilinear: halfway between node 2 (value 2) and node 3 (value 3)
        assert_eq!(interpolate(&input, &at(InterpolateMethod::Bilinear)).unwrap().value(0, 0), 2.5);
        // Nearest: the tie takes the higher node
        assert_eq!(interpolate(&input, &at(InterpolateMethod::Nearest)).unwrap().value(0, 0), 3.0);
    }

    // Reversed and negative ranges (review of T835): the values are the X coordinates themselves, so a
    // linear method must give back the position whatever the direction of the range.
    #[test]
    fn reversed_and_negative_ranges_interpolate_the_positions() {
        // input: X from 4 down to 0 (column c has x = 4 - c), value = x
        let input = row_of(5, (4.0, 0.0), |c| 4.0 - c as f64);
        let o = InterpolateOptions {
            method: InterpolateMethod::Bilinear,
            rows: 1,
            cols: 3,
            x_range: (0.5, 2.5),
            y_range: (0.0, 1.0),
        };
        let s = interpolate(&input, &o).unwrap();
        assert_eq!((s.value(0, 0), s.value(0, 1), s.value(0, 2)), (0.5, 1.5, 2.5));
        // output X reversed: 1 down to -1, outside the input on the right and left
        let o = InterpolateOptions { x_range: (1.0, -1.0), cols: 3, ..o };
        let s = interpolate(&input, &o).unwrap();
        assert!(
            (s.value(0, 0) - 1.0).abs() < 1e-12
                && (s.value(0, 1) - 0.0).abs() < 1e-12
                && (s.value(0, 2) + 1.0).abs() < 1e-12
        );
        // negative input range -3 .. -1 (value = x)
        let input = row_of(3, (-3.0, -1.0), |c| -3.0 + c as f64);
        let o = InterpolateOptions {
            method: InterpolateMethod::Bilinear,
            rows: 1,
            cols: 2,
            x_range: (-2.5, -0.5),
            y_range: (0.0, 1.0),
        };
        let s = interpolate(&input, &o).unwrap();
        assert_eq!((s.value(0, 0), s.value(0, 1)), (-2.5, -0.5));
    }

    // Spline outside the input range and with 2 or 3 points (review of T835). With 2 points the spline is
    // a line, and the tensor product of lines is exact for a linear surface; with 3 points the
    // not-a-knot spline is the parabola through them, exact for x squared.
    #[test]
    fn spline_with_two_points_is_a_line_and_continues_outside_the_range() {
        // z = 2x + 4y on the grid of x and y in {0, 1}, so z = 0, 2 / 4, 6 at the corners
        let input = MatrixSheet::from_values("M", 1, 2, 2, vec![0.0, 2.0, 4.0, 6.0], (0.0, 1.0), (0.0, 1.0)).unwrap();
        let o = InterpolateOptions {
            method: InterpolateMethod::Spline,
            rows: 3,
            cols: 3,
            x_range: (0.0, 2.0),
            y_range: (0.0, 2.0),
        };
        let s = interpolate(&input, &o).unwrap();
        for r in 0..3 {
            for c in 0..3 {
                let expected = 2.0 * c as f64 + 4.0 * r as f64;
                assert!((s.value(r, c) - expected).abs() < 1e-12, "({r}, {c}) = {}", s.value(r, c));
            }
        }
    }

    #[test]
    fn spline_with_three_points_is_the_parabola_through_them_outside_too() {
        // X at 0, 1, 2 with value x squared; Y has two rows of the same values (constant in Y)
        let input = grid(2, 3, (0.0, 2.0), (0.0, 1.0), |_, c| (c * c) as f64);
        let o = InterpolateOptions {
            method: InterpolateMethod::Spline,
            rows: 2,
            cols: 3,
            x_range: (0.5, 3.0),
            y_range: (0.0, 1.0),
        };
        let s = interpolate(&input, &o).unwrap();
        // x = 0.5, 1.75, 3.0 (outside on the right): 0.25, 3.0625, 9
        assert!((s.value(0, 0) - 0.25).abs() < 1e-12, "{}", s.value(0, 0));
        assert!((s.value(1, 1) - 1.75 * 1.75).abs() < 1e-12, "{}", s.value(1, 1));
        assert!((s.value(0, 2) - 9.0).abs() < 1e-12, "{}", s.value(0, 2));
    }

    #[test]
    fn spline_refuses_an_infinite_value_too() {
        let mut s = wavy();
        s.set_value(1, 1, f64::INFINITY).unwrap();
        assert!(interpolate(&s, &target(InterpolateMethod::Spline)).is_err());
    }

    #[test]
    fn several_rows_with_one_y_value_are_an_error() {
        let input = grid(3, 2, (0.0, 1.0), (2.0, 2.0), |r, _| r as f64);
        for method in [InterpolateMethod::Nearest, InterpolateMethod::Bilinear, InterpolateMethod::Spline] {
            let o = InterpolateOptions { method, rows: 3, cols: 2, x_range: (0.0, 1.0), y_range: (0.0, 1.0) };
            assert!(interpolate(&input, &o).unwrap_err().to_string().contains("Y range"));
        }
    }

    #[test]
    fn several_columns_with_one_x_value_are_an_error() {
        let s = grid(2, 3, (1.0, 1.0), (0.0, 1.0), |_, _| 1.0);
        let o = InterpolateOptions {
            method: InterpolateMethod::Bilinear,
            rows: 2,
            cols: 2,
            x_range: (0.0, 1.0),
            y_range: (0.0, 1.0),
        };
        assert!(interpolate(&s, &o).is_err());
        // one column has no spacing to lose: its X is taken as it is
        let one = grid(2, 1, (1.0, 1.0), (0.0, 1.0), |_, _| 1.0);
        assert!(interpolate(&one, &o).is_ok());
    }

    #[test]
    fn the_labels_and_the_name_are_copied_to_the_new_matrix() {
        let mut s = wavy();
        s.name = "MSheet7".into();
        s.x.long_name = "Time".into();
        s.x.units = "s".into();
        s.y.long_name = "Depth".into();
        s.z.long_name = "Height".into();
        s.z.comments = "measured by hand".into();
        let r = interpolate(&s, &target(InterpolateMethod::Bilinear)).unwrap();
        assert_eq!(r.name, "MSheet7");
        assert_eq!((r.x.long_name.as_str(), r.x.units.as_str()), ("Time", "s"));
        assert_eq!(r.y.long_name, "Depth");
        assert_eq!((r.z.long_name.as_str(), r.z.comments.as_str()), ("Height", "measured by hand"));
    }

    #[test]
    fn a_single_point_axis_repeats_its_value() {
        let s = grid(1, 1, (2.0, 2.0), (3.0, 3.0), |_, _| 4.5);
        for m in [InterpolateMethod::Nearest, InterpolateMethod::Bilinear, InterpolateMethod::Spline] {
            let o = InterpolateOptions { method: m, rows: 2, cols: 2, x_range: (0.0, 1.0), y_range: (0.0, 1.0) };
            let r = interpolate(&s, &o).unwrap();
            assert!(rows_of(&r).iter().flatten().all(|&v| v == 4.5), "{m:?}");
        }
    }
}

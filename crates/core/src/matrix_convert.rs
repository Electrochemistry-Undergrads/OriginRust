//! Conversions between worksheets and matrices (Origin's `w2m`, `m2w` and `xyz_regular`). The
//! rules, and what was measured in Origin 2016, are in `docs/spec/matrices.md`.

use crate::column::{Column, ColumnData, Designation};
use crate::ids::ColumnId;
use crate::matrix::{MAX_CELLS, MatrixError, MatrixSheet};
use crate::worksheet::Worksheet;

/// Where the coordinates of a worksheet that is converted to a matrix (or that a matrix is
/// written to) are kept.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum XyLayout {
    /// No coordinates: the matrix has its columns and rows numbered 1, 2, 3, ...
    None,
    /// X values run across the columns (one per data column); the Y values are in the first
    /// column when [`W2mOptions::coords_in_first_column`] is set. Matrix columns are sheet columns.
    XAcrossColumns,
    /// Y values run across the columns (one per data column); the X values are in the first column
    /// when [`W2mOptions::coords_in_first_column`] is set. Matrix rows are sheet columns.
    YAcrossColumns,
}

/// Which label row of a column holds a coordinate value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ColumnParam {
    LongName,
    Units,
    Comments,
    /// A user-defined parameter row, by name.
    User(String),
}

impl ColumnParam {
    fn read(&self, c: &Column) -> String {
        match self {
            ColumnParam::LongName => c.long_name.clone(),
            ColumnParam::Units => c.units.clone(),
            ColumnParam::Comments => c.comments.clone(),
            ColumnParam::User(name) => c.params.get(name).cloned().unwrap_or_default(),
        }
    }

    fn write(&self, c: &mut Column, text: String) {
        match self {
            ColumnParam::LongName => c.long_name = text,
            ColumnParam::Units => c.units = text,
            ColumnParam::Comments => c.comments = text,
            ColumnParam::User(name) => {
                c.params.insert(name.clone(), text);
            }
        }
    }
}

/// Where the coordinates along the columns (X for [`XyLayout::XAcrossColumns`], Y for
/// [`XyLayout::YAcrossColumns`]) are read from or written to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LabelSource {
    /// Not stored: the coordinates are 1, 2, 3, ...
    None,
    /// The first data row of the worksheet.
    FirstRow,
    /// A label row of the columns.
    Parameter(ColumnParam),
}

/// Options of [`worksheet_to_matrix`]; the default is what Origin's `w2m` does with no options.
#[derive(Clone, Debug, PartialEq)]
pub struct W2mOptions {
    pub layout: XyLayout,
    /// Where the coordinates across the columns are stored (ignored for [`XyLayout::None`]).
    pub labels: LabelSource,
    /// The first column holds the other coordinate (Y for X across columns, X for Y across).
    pub coords_in_first_column: bool,
    /// How unevenly spaced the coordinates may be, as a percentage: by how much the largest step
    /// exceeds the mean step, divided by the size of the mean step (measured in Origin 2016: a step
    /// shorter than the mean does not count, and for descending coordinates the largest step is the
    /// numerically largest, the shortest step down), rounded to two decimals. Matrix coordinates are always even, so
    /// coordinates that are uneven by more than this make the conversion fail.
    pub tolerance_percent: f64,
    /// Place the first and last coordinate on a straight line fitted through all of them instead
    /// of at the first and last value.
    pub linear_fit: bool,
    /// Leave out rows and columns of the matrix that hold no number at all.
    pub trim: bool,
}

impl Default for W2mOptions {
    fn default() -> Self {
        W2mOptions {
            layout: XyLayout::None,
            labels: LabelSource::None,
            coords_in_first_column: false,
            tolerance_percent: 5.0,
            linear_fit: false,
            trim: true,
        }
    }
}

fn numbers(c: &Column) -> Vec<f64> {
    match c.numeric() {
        Some(v) => v.to_vec(),
        None => vec![f64::NAN; c.len()],
    }
}

/// What the X or Y range of a new matrix runs from and to when Origin finds no coordinate for that end.
const DEFAULT_RANGE: (f64, f64) = (1.0, 10.0);

/// Origin's missing number. Its evenness check does its arithmetic with it.
const ORIGIN_MISSING: f64 = -1.234_567_89e-300;

/// The range between the coordinates of the first and last of a run, each end falling back to
/// [`DEFAULT_RANGE`] when it is missing.
fn range_of(first: f64, last: f64) -> (f64, f64) {
    let or = |v: f64, d: f64| if v.is_finite() { v } else { d };
    (or(first, DEFAULT_RANGE.0), or(last, DEFAULT_RANGE.1))
}

/// The first and last of `n` coordinates that must be evenly spaced, or the reason they are not.
/// Origin's rules (measured, matrices spec section 5): the tolerance is 0 to 100 percent; a missing
/// coordinate takes part in the check and the linear fit as [`ORIGIN_MISSING`] (next to 0), and a
/// step that comes out as that number is 0; the end of the range a missing coordinate would give is 1
/// (first) or 10 (last); coordinates whose steps add up to zero are accepted whatever they are.
/// `from_sheet` says the coordinates were read from the worksheet: a linear fit refuses a single one of
/// those, but not the single number Origin counts for a matrix with no coordinates.
fn even_range(
    coords: &[f64],
    tolerance: f64,
    linear_fit: bool,
    from_sheet: bool,
    what: &str,
) -> Result<(f64, f64), MatrixError> {
    if !(0.0..=100.0).contains(&tolerance) {
        return Err(MatrixError::Invalid(format!("the tolerance of {tolerance} % is not between 0 and 100")));
    }
    let n = coords.len();
    let ends = range_of(coords[0], coords[n - 1]);
    if linear_fit && from_sheet && n == 1 {
        return Err(MatrixError::Invalid(format!("a linear fit needs more than one {what} coordinate")));
    }
    if n == 1 {
        return Ok(ends);
    }
    let filled: Vec<f64> = coords.iter().map(|&v| if v.is_finite() { v } else { ORIGIN_MISSING }).collect();
    let steps: Vec<f64> =
        filled.windows(2).map(|w| w[1] - w[0]).map(|s| if s == ORIGIN_MISSING { 0.0 } else { s }).collect();
    let mean = steps.iter().sum::<f64>() / steps.len() as f64;
    // Origin's measure (T726): only steps above the mean count, signed, so a short step, or the long
    // first step of a descending run, is not a deviation. The percentage is rounded to two decimals
    // before it is compared (Origin accepts 6.4516 % at a tolerance of 6.45 and refuses 3.2258 % at
    // 3.225).
    if mean != 0.0 {
        let deviation = steps.iter().map(|s| s - mean).fold(0.0, f64::max) / mean.abs() * 100.0;
        let deviation = (deviation * 100.0).round() / 100.0;
        if deviation > tolerance {
            return Err(MatrixError::Invalid(format!(
                "the {what} coordinates are not evenly spaced (the largest step exceeds the mean step by \
                 {deviation:.2} %, more than the tolerance of {tolerance} %)"
            )));
        }
    }
    if !linear_fit || coords.iter().all(|v| !v.is_finite()) {
        return Ok(ends);
    }
    // Least-squares line through (k, coordinate k).
    let kmean = (n - 1) as f64 / 2.0;
    let cmean = filled.iter().sum::<f64>() / n as f64;
    let (mut sxy, mut sxx) = (0.0, 0.0);
    for (k, c) in filled.iter().enumerate() {
        sxy += (k as f64 - kmean) * (c - cmean);
        sxx += (k as f64 - kmean) * (k as f64 - kmean);
    }
    let slope = sxy / sxx;
    Ok((cmean - slope * kmean, cmean + slope * ((n - 1) as f64 - kmean)))
}

/// Converts worksheet columns to a matrix sheet (Origin's `w2m`, Convert to Matrix > Direct).
/// `columns` are the columns to convert, left to right; the matrix gets `name` and data id 0 (the
/// project gives the real id when it adopts the sheet).
pub fn worksheet_to_matrix(columns: &[&Column], opts: &W2mOptions, name: &str) -> Result<MatrixSheet, MatrixError> {
    shown_rows_to_matrix(columns, None, opts, name)
}

/// [`worksheet_to_matrix`] of the rows `shown` only (those a filter lets through, in order; `None`: all), as Origin
/// does. Coordinates that are counted still run from 1 to the number of the last row shown.
pub fn shown_rows_to_matrix(
    columns: &[&Column],
    shown: Option<&[usize]>,
    opts: &W2mOptions,
    name: &str,
) -> Result<MatrixSheet, MatrixError> {
    if columns.is_empty() {
        return Err(MatrixError::Invalid("there are no columns to convert".into()));
    }
    let mut cols: Vec<Vec<f64>> = columns.iter().map(|c| numbers(c)).collect();
    let mut headers: Vec<&Column> = columns.to_vec();
    // Rows at the end that hold nothing in any column (the coordinate columns included) are not part of
    // the worksheet's data: Origin makes no matrix rows for them, with or without `trim`.
    let nrows_sheet = cols.iter().filter_map(|c| c.iter().rposition(|v| !v.is_nan()).map(|i| i + 1)).max().unwrap_or(0);
    for c in &mut cols {
        c.resize(nrows_sheet, f64::NAN);
    }
    let mut from: Vec<usize> = match shown {
        Some(rows) => rows.iter().copied().filter(|&r| r < nrows_sheet).collect(),
        None => (0..nrows_sheet).collect(),
    };
    if from.is_empty() && nrows_sheet > 0 {
        return Err(MatrixError::Invalid("the filter hides every row".into()));
    }
    let layout = opts.layout;

    // The coordinates in the first column.
    let mut first_col: Option<Vec<f64>> = None;
    if layout != XyLayout::None && opts.coords_in_first_column {
        first_col = Some(cols.remove(0));
        headers.remove(0);
    }
    if cols.is_empty() {
        return Err(MatrixError::Invalid("there is no data column after the coordinate column".into()));
    }
    // The coordinates across the columns.
    let mut across: Option<Vec<f64>> = None;
    let mut data_start = 0;
    if layout != XyLayout::None {
        match &opts.labels {
            LabelSource::None => {}
            LabelSource::FirstRow => {
                if nrows_sheet == 0 {
                    return Err(MatrixError::Invalid("the worksheet has no rows".into()));
                }
                // The first row shown gives the coordinates. When that is not row 1, Origin keeps it among the
                // data too.
                across = Some(cols.iter().map(|c| c[from[0]]).collect());
                data_start = 1;
            }
            LabelSource::Parameter(p) => {
                let mut v = Vec::with_capacity(cols.len());
                for h in &headers {
                    let text = p.read(h);
                    v.push(text.trim().parse::<f64>().map_err(|_| {
                        MatrixError::Invalid(format!(
                            "the label '{}' of column {} is not a number, so it cannot be a coordinate",
                            text, h.short_name
                        ))
                    })?);
                }
                across = Some(v);
            }
        }
    }
    from.retain(|&r| r >= data_start);
    let first_col: Option<Vec<f64>> = first_col.map(|c| from.iter().map(|&r| c[r]).collect());
    let nrows = from.len();
    if nrows == 0 {
        return Err(MatrixError::Invalid("the worksheet has no data rows".into()));
    }
    if let Some(f) = &first_col {
        debug_assert_eq!(f.len(), nrows);
    }

    // Lay the data out as a matrix of `mrows` x `mcols`, with a coordinate for each.
    let sheet_cols = cols.len();
    let one_to = |n: usize| (1..=n).map(|k| k as f64).collect::<Vec<f64>>();
    // The rows counted, evenly from 1 to the last one: where rows are hidden, the steps are longer.
    let last = from[nrows - 1] - data_start;
    let step = if nrows > 1 { last as f64 / (nrows - 1) as f64 } else { 0.0 };
    let counted = || (0..nrows).map(|k| 1.0 + k as f64 * step).collect::<Vec<f64>>();
    // Across the columns with neither labels nor a first column, Origin has no coordinates at all and the
    // range is that of a new matrix (all missing); with a first column it counts them 1, 2, 3, ...
    let across_missing = |n: usize| {
        if layout != XyLayout::None && opts.labels == LabelSource::None && first_col.is_none() {
            vec![f64::NAN; n]
        } else {
            one_to(n)
        }
    };
    let (x_read, y_read) = match layout {
        XyLayout::None => (false, false),
        XyLayout::XAcrossColumns => (across.is_some(), first_col.is_some()),
        XyLayout::YAcrossColumns => (first_col.is_some(), across.is_some()),
    };
    let (mrows, mcols, xs, ys, values) = match layout {
        XyLayout::None | XyLayout::XAcrossColumns => {
            let xs = across.clone().unwrap_or_else(|| across_missing(sheet_cols));
            let ys = match (&first_col, layout) {
                (Some(f), XyLayout::XAcrossColumns) => f.clone(),
                _ => counted(),
            };
            let mut v = Vec::with_capacity(nrows * sheet_cols);
            for &r in &from {
                v.extend(cols.iter().map(|c| c[r]));
            }
            (nrows, sheet_cols, xs, ys, v)
        }
        XyLayout::YAcrossColumns => {
            let ys = across.clone().unwrap_or_else(|| across_missing(sheet_cols));
            let xs = first_col.clone().unwrap_or_else(counted);
            // Matrix row k is sheet column k; matrix column r is sheet row r.
            let mut v = Vec::with_capacity(nrows * sheet_cols);
            for c in &cols {
                v.extend(from.iter().map(|&r| c[r]));
            }
            (sheet_cols, nrows, xs, ys, v)
        }
    };
    matrix_from_grid(
        Grid { rows: mrows, cols: mcols, xs, ys, x_read, y_read, values },
        headers.first().copied(),
        opts,
        name,
    )
}

/// Worksheet cells laid out as a matrix, row by row, with a coordinate for every column and row.
pub(crate) struct Grid {
    pub rows: usize,
    pub cols: usize,
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    /// The coordinates were read from the worksheet, not counted.
    pub x_read: bool,
    pub y_read: bool,
    pub values: Vec<f64>,
}

/// The last step of a conversion, shared by Direct and Expand: leaves out the rows and columns without a number
/// (with [`W2mOptions::trim`]), sets the ranges from the even coordinates and takes the Z labels from `first`, the
/// first data column.
pub(crate) fn matrix_from_grid(
    grid: Grid,
    first: Option<&Column>,
    opts: &W2mOptions,
    name: &str,
) -> Result<MatrixSheet, MatrixError> {
    let Grid { rows: mrows, cols: mcols, xs, ys, x_read, y_read, values } = grid;
    if mrows.checked_mul(mcols).is_none_or(|n| n > MAX_CELLS) {
        return Err(MatrixError::TooLarge { rows: mrows, cols: mcols });
    }

    let (mut rows_keep, mut cols_keep): (Vec<usize>, Vec<usize>) = ((0..mrows).collect(), (0..mcols).collect());
    if opts.trim {
        rows_keep.retain(|&r| (0..mcols).any(|c| !values[r * mcols + c].is_nan()));
        cols_keep.retain(|&c| (0..mrows).any(|r| !values[r * mcols + c].is_nan()));
        // With no number anywhere Origin leaves the matrix as it is.
        if rows_keep.is_empty() || cols_keep.is_empty() {
            (rows_keep, cols_keep) = ((0..mrows).collect(), (0..mcols).collect());
        }
    }
    // The ranges come from all the coordinates, also of the rows and columns that `trim` leaves out.
    let (x1, x2) = even_range(&xs, opts.tolerance_percent, opts.linear_fit, x_read, "X")?;
    let (y1, y2) = even_range(&ys, opts.tolerance_percent, opts.linear_fit, y_read, "Y")?;
    let mut out = Vec::with_capacity(rows_keep.len() * cols_keep.len());
    for &r in &rows_keep {
        for &c in &cols_keep {
            out.push(values[r * mcols + c]);
        }
    }
    let mut m = MatrixSheet::from_values(name, 0, rows_keep.len(), cols_keep.len(), out, (x1, x2), (y1, y2))?;
    // The labels of the first data column describe the cell values.
    if let Some(first) = first {
        m.z.long_name = first.long_name.clone();
        m.z.units = first.units.clone();
    }
    Ok(m)
}

/// Converts XYZ columns that lie on a regular grid to a matrix (Origin's `xyz_regular`).
///
/// The distinct X values and the distinct Y values are sorted. The grid spacing is the smallest
/// difference between neighbouring values, so a grid with gaps keeps its gaps (the cells that no
/// point falls in are missing). Several points in one cell are averaged. Rows with a missing X or Y
/// are ignored; a missing Z leaves its cell missing. Points that do not sit on the grid make the
/// conversion fail, because the points are scattered, not regular.
pub fn xyz_to_matrix(x: &[f64], y: &[f64], z: &[f64], name: &str) -> Result<MatrixSheet, MatrixError> {
    let n = x.len().min(y.len()).min(z.len());
    let pts: Vec<usize> = (0..n).filter(|&i| x[i].is_finite() && y[i].is_finite()).collect();
    if pts.is_empty() {
        return Err(MatrixError::Invalid("the XYZ columns hold no points".into()));
    }
    let axis = |v: &dyn Fn(usize) -> f64, what: &str| -> Result<(f64, f64, usize), MatrixError> {
        let mut vals: Vec<f64> = pts.iter().map(|&i| v(i)).collect();
        vals.sort_by(f64::total_cmp);
        let (lo, hi) = (vals[0], vals[vals.len() - 1]);
        let eps = (hi - lo).abs() * 1e-9;
        let mut step = f64::INFINITY;
        for w in vals.windows(2) {
            let d = w[1] - w[0];
            if d > eps && d < step {
                step = d;
            }
        }
        if !step.is_finite() {
            return Ok((lo, hi, 1));
        }
        let count = ((hi - lo) / step).round() + 1.0;
        if !(count.is_finite() && count >= 1.0 && count <= MAX_CELLS as f64) {
            return Err(MatrixError::Invalid(format!("the {what} values do not form a regular grid")));
        }
        let count = count as usize;
        // Every value must sit on the grid.
        let spacing = (hi - lo) / (count - 1).max(1) as f64;
        for &val in &vals {
            let k = ((val - lo) / spacing).round();
            if (lo + k * spacing - val).abs() > spacing * 1e-6 {
                return Err(MatrixError::Invalid(format!(
                    "the points are not on a regular grid: the {what} value {val} does not fall on the grid of spacing {spacing}; \
                     the points are scattered and need gridding by interpolation"
                )));
            }
        }
        Ok((lo, hi, count))
    };
    let (x1, x2, cols) = axis(&|i| x[i], "X")?;
    let (y1, y2, rows) = axis(&|i| y[i], "Y")?;
    if rows.checked_mul(cols).is_none_or(|c| c > MAX_CELLS) {
        return Err(MatrixError::TooLarge { rows, cols });
    }
    let mut sum = vec![0.0; rows * cols];
    let mut cnt = vec![0u32; rows * cols];
    for &i in &pts {
        if !z[i].is_finite() {
            continue;
        }
        let c = if cols > 1 { ((x[i] - x1) / (x2 - x1) * (cols - 1) as f64).round() as usize } else { 0 };
        let r = if rows > 1 { ((y[i] - y1) / (y2 - y1) * (rows - 1) as f64).round() as usize } else { 0 };
        sum[r * cols + c] += z[i];
        cnt[r * cols + c] += 1;
    }
    let values = sum.iter().zip(&cnt).map(|(s, &c)| if c > 0 { s / f64::from(c) } else { f64::NAN }).collect();
    MatrixSheet::from_values(name, 0, rows, cols, values, (x1, x2), (y1, y2))
}

/// Order of the points when a matrix is written as XYZ columns.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum XyzOrder {
    /// X stays the same while Y runs through all rows (Origin's default, "X Const 1st").
    #[default]
    XConstFirst,
    /// Y stays the same while X runs through all columns ("Y Const 1st").
    YConstFirst,
}

/// How a matrix is written to a worksheet.
#[derive(Clone, Debug, PartialEq)]
pub enum M2wMethod {
    /// One worksheet column per matrix column (or per matrix row for Y across columns), with the
    /// coordinates in the first row or column, or not at all.
    Direct { layout: XyLayout, labels: LabelSource, coords_in_first_column: bool },
    /// Three columns X, Y and Z with a row per matrix cell.
    Xyz { order: XyzOrder, skip_missing: bool },
}

impl Default for M2wMethod {
    fn default() -> Self {
        M2wMethod::Direct { layout: XyLayout::None, labels: LabelSource::None, coords_in_first_column: false }
    }
}

/// The text m2w writes for a coordinate in a label row: 14 significant digits, as Origin 2016 wrote
/// them (T726: `0.33333333333333`, `3.3333333333333E-8`, `1E-4`, `100000000000000`).
fn label_text(v: f64) -> String {
    crate::format::format_origin_digits(v, 14)
}

/// Writes a matrix sheet as worksheet columns (Origin's `m2w`). `new_id` gives each column an
/// identifier.
pub fn matrix_to_worksheet(
    m: &MatrixSheet,
    method: &M2wMethod,
    sheet_name: &str,
    mut new_id: impl FnMut() -> ColumnId,
) -> Worksheet {
    let mut ws = Worksheet::new(sheet_name);
    let mut push = |ws: &mut Worksheet, d: Designation, data: Vec<f64>| -> usize {
        let name = ws.next_short_name();
        ws.columns.push(Column::new(new_id(), name, d, ColumnData::numeric(data)));
        ws.columns.len() - 1
    };
    match method {
        M2wMethod::Direct { layout, labels, coords_in_first_column } => {
            let layout = *layout;
            let first_row = layout != XyLayout::None && *labels == LabelSource::FirstRow;
            let with_first = layout != XyLayout::None && *coords_in_first_column;
            // `lines` are the worksheet columns of data; `across` the coordinate of each of them and
            // `along` the coordinate of each of their rows.
            let (lines, across, along): (Vec<Vec<f64>>, Vec<f64>, Vec<f64>) = if layout == XyLayout::YAcrossColumns {
                let lines = (0..m.rows).map(|r| (0..m.cols).map(|c| m.value(r, c)).collect()).collect();
                ((lines), (0..m.rows).map(|r| m.y_at(r)).collect(), (0..m.cols).map(|c| m.x_at(c)).collect())
            } else {
                let lines = (0..m.cols).map(|c| (0..m.rows).map(|r| m.value(r, c)).collect()).collect();
                (lines, (0..m.cols).map(|c| m.x_at(c)).collect(), (0..m.rows).map(|r| m.y_at(r)).collect())
            };
            if with_first {
                let mut col = Vec::new();
                if first_row {
                    col.push(f64::NAN);
                }
                col.extend(&along);
                // Origin 2016 (T726): the X values of Y across columns make an X column, but the
                // Y values of X across columns stay a Y column like the data.
                let d = if layout == XyLayout::XAcrossColumns { Designation::Y } else { Designation::X };
                push(&mut ws, d, col);
            }
            for (k, line) in lines.into_iter().enumerate() {
                let mut col = Vec::new();
                if first_row {
                    col.push(across[k]);
                }
                col.extend(line);
                let idx = push(&mut ws, Designation::Y, col);
                if layout != XyLayout::None
                    && let LabelSource::Parameter(p) = labels
                {
                    p.write(&mut ws.columns[idx], label_text(across[k]));
                }
            }
        }
        M2wMethod::Xyz { order, skip_missing } => {
            let (mut xs, mut ys, mut zs) = (Vec::new(), Vec::new(), Vec::new());
            let mut add = |r: usize, c: usize| {
                let z = m.value(r, c);
                if *skip_missing && z.is_nan() {
                    return;
                }
                xs.push(m.x_at(c));
                ys.push(m.y_at(r));
                zs.push(z);
            };
            match order {
                XyzOrder::XConstFirst => (0..m.cols).for_each(|c| (0..m.rows).for_each(|r| add(r, c))),
                XyzOrder::YConstFirst => (0..m.rows).for_each(|r| (0..m.cols).for_each(|c| add(r, c))),
            }
            let xi = push(&mut ws, Designation::X, xs);
            let yi = push(&mut ws, Designation::Y, ys);
            let zi = push(&mut ws, Designation::Z, zs);
            ws.columns[xi].long_name = m.x.long_name.clone();
            ws.columns[xi].units = m.x.units.clone();
            ws.columns[yi].long_name = m.y.long_name.clone();
            ws.columns[yi].units = m.y.units.clone();
            ws.columns[zi].long_name = m.z.long_name.clone();
            ws.columns[zi].units = m.z.units.clone();
            ws.columns[zi].comments = m.z.comments.clone();
        }
    }
    ws
}

/// The most scattered points [`scatter_to_matrix`] triangulates.
pub const MAX_SCATTER_POINTS: usize = 20_000;

/// Reads scattered XYZ points off a regular grid by linear interpolation in their Delaunay
/// triangulation (the surface the contour plot of XYZ columns shows). The grid covers the
/// bounding box of the points with `cols` x `rows` nodes (0 means a size chosen from the number of
/// points); nodes outside the convex hull of the points are missing. Points with a missing X, Y or
/// Z are ignored; of several points at one place the first is used.
///
/// This is Argos's own gridding method, not one of Origin's (Origin's other gridding methods are
/// not implemented; see `docs/spec/matrices.md`).
pub fn scatter_to_matrix(
    x: &[f64],
    y: &[f64],
    z: &[f64],
    cols: usize,
    rows: usize,
    name: &str,
) -> Result<MatrixSheet, MatrixError> {
    let n = x.len().min(y.len()).min(z.len());
    let mut pts: Vec<(f64, f64, f64)> = Vec::new();
    for i in 0..n {
        if x[i].is_finite() && y[i].is_finite() && z[i].is_finite() && !pts.iter().any(|p| p.0 == x[i] && p.1 == y[i]) {
            pts.push((x[i], y[i], z[i]));
        }
        if pts.len() > MAX_SCATTER_POINTS {
            return Err(MatrixError::Invalid(format!(
                "more than {MAX_SCATTER_POINTS} scattered points cannot be triangulated"
            )));
        }
    }
    if pts.len() < 3 {
        return Err(MatrixError::Invalid("at least three points are needed to triangulate".into()));
    }
    let (mut x1, mut x2, mut y1, mut y2) = (f64::INFINITY, f64::NEG_INFINITY, f64::INFINITY, f64::NEG_INFINITY);
    for p in &pts {
        x1 = x1.min(p.0);
        x2 = x2.max(p.0);
        y1 = y1.min(p.1);
        y2 = y2.max(p.1);
    }
    if x1 == x2 || y1 == y2 {
        return Err(MatrixError::Invalid("the points lie on a line, so they enclose no area".into()));
    }
    let auto = ((4.0 * (pts.len() as f64).sqrt()).round() as usize).clamp(50, 250);
    let (cols, rows) = (if cols == 0 { auto } else { cols }, if rows == 0 { auto } else { rows });
    check_cells(rows, cols)?;
    let tris = delaunay(&pts);
    let mut out = vec![f64::NAN; rows * cols];
    let (dx, dy) = ((x2 - x1) / (cols - 1).max(1) as f64, (y2 - y1) / (rows - 1).max(1) as f64);
    for t in &tris {
        let (a, b, c) = (pts[t[0]], pts[t[1]], pts[t[2]]);
        let (tx1, tx2) = (a.0.min(b.0).min(c.0), a.0.max(b.0).max(c.0));
        let (ty1, ty2) = (a.1.min(b.1).min(c.1), a.1.max(b.1).max(c.1));
        let c_lo = (((tx1 - x1) / dx).ceil().max(0.0)) as usize;
        let c_hi = (((tx2 - x1) / dx).floor()) as i64;
        let r_lo = (((ty1 - y1) / dy).ceil().max(0.0)) as usize;
        let r_hi = (((ty2 - y1) / dy).floor()) as i64;
        let det = (b.1 - c.1) * (a.0 - c.0) + (c.0 - b.0) * (a.1 - c.1);
        if det == 0.0 {
            continue;
        }
        for r in r_lo..=(r_hi.max(-1) as usize).min(rows - 1) {
            if r_hi < 0 {
                break;
            }
            for cc in c_lo..=(c_hi.max(-1) as usize).min(cols - 1) {
                if c_hi < 0 {
                    break;
                }
                let (px, py) = (x1 + cc as f64 * dx, y1 + r as f64 * dy);
                let l1 = ((b.1 - c.1) * (px - c.0) + (c.0 - b.0) * (py - c.1)) / det;
                let l2 = ((c.1 - a.1) * (px - c.0) + (a.0 - c.0) * (py - c.1)) / det;
                let l3 = 1.0 - l1 - l2;
                let eps = -1e-9;
                if l1 >= eps && l2 >= eps && l3 >= eps {
                    out[r * cols + cc] = l1 * a.2 + l2 * b.2 + l3 * c.2;
                }
            }
        }
    }
    if out.iter().all(|v| v.is_nan()) {
        return Err(MatrixError::Invalid("the points lie on a line, so they enclose no area".into()));
    }
    MatrixSheet::from_values(name, 0, rows, cols, out, (x1, x2), (y1, y2))
}

fn check_cells(rows: usize, cols: usize) -> Result<(), MatrixError> {
    match rows.checked_mul(cols) {
        Some(n) if n <= MAX_CELLS => Ok(()),
        _ => Err(MatrixError::TooLarge { rows, cols }),
    }
}

/// Delaunay triangulation (Bowyer-Watson); triangles are indices into `pts`.
fn delaunay(pts: &[(f64, f64, f64)]) -> Vec<[usize; 3]> {
    let n = pts.len();
    let (mut lo, mut hi) = ((f64::INFINITY, f64::INFINITY), (f64::NEG_INFINITY, f64::NEG_INFINITY));
    for p in pts {
        lo = (lo.0.min(p.0), lo.1.min(p.1));
        hi = (hi.0.max(p.0), hi.1.max(p.1));
    }
    let span = (hi.0 - lo.0).max(hi.1 - lo.1).max(1e-300);
    let mid = ((lo.0 + hi.0) / 2.0, (lo.1 + hi.1) / 2.0);
    // Scale the points to the unit square for the in-circle test's sake.
    let mut v: Vec<(f64, f64)> = pts.iter().map(|p| ((p.0 - mid.0) / span, (p.1 - mid.1) / span)).collect();
    v.push((-20.0, -20.0));
    v.push((20.0, -20.0));
    v.push((0.0, 20.0));
    let mut tris: Vec<[usize; 3]> = vec![[n, n + 1, n + 2]];
    let in_circle = |t: &[usize; 3], p: (f64, f64)| -> bool {
        let (a, b, c) = (v[t[0]], v[t[1]], v[t[2]]);
        let (ax, ay, bx, by, cx, cy) = (a.0 - p.0, a.1 - p.1, b.0 - p.0, b.1 - p.1, c.0 - p.0, c.1 - p.1);
        let det = (ax * ax + ay * ay) * (bx * cy - cx * by) - (bx * bx + by * by) * (ax * cy - cx * ay)
            + (cx * cx + cy * cy) * (ax * by - bx * ay);
        let orient = (b.0 - a.0) * (c.1 - a.1) - (b.1 - a.1) * (c.0 - a.0);
        if orient > 0.0 { det > 0.0 } else { det < 0.0 }
    };
    for (i, &p) in v.iter().enumerate().take(n) {
        let (bad, keep): (Vec<[usize; 3]>, Vec<[usize; 3]>) = tris.iter().partition(|t| in_circle(t, p));
        // The boundary of the hole: edges that belong to exactly one bad triangle.
        let mut edges: Vec<(usize, usize)> = Vec::new();
        for t in &bad {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if let Some(pos) = edges.iter().position(|&(c, d)| (c, d) == (b, a) || (c, d) == (a, b)) {
                    edges.swap_remove(pos);
                } else {
                    edges.push((a, b));
                }
            }
        }
        tris = keep;
        for (a, b) in edges {
            tris.push([a, b, i]);
        }
    }
    tris.retain(|t| t.iter().all(|&i| i < n));
    tris
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plane z = 2x - 3y + 1 is reproduced exactly by linear interpolation in any triangulation,
    /// inside the hull of the points.
    #[test]
    fn scattered_points_of_a_plane_are_read_back_exactly_inside_their_hull() {
        let pts: Vec<(f64, f64)> = (0..30)
            .map(|i| (((i * 37) % 31) as f64 / 7.0 + (i % 4) as f64 * 0.013, ((i * 53) % 29) as f64 / 6.0))
            .collect();
        let (x, y): (Vec<f64>, Vec<f64>) = pts.iter().copied().unzip();
        let z: Vec<f64> = pts.iter().map(|p| 2.0 * p.0 - 3.0 * p.1 + 1.0).collect();
        let m = scatter_to_matrix(&x, &y, &z, 20, 15, "S").unwrap();
        assert_eq!((m.cols, m.rows), (20, 15));
        let mut inside = 0;
        for r in 0..m.rows {
            for c in 0..m.cols {
                let v = m.value(r, c);
                if !v.is_nan() {
                    inside += 1;
                    let want = 2.0 * m.x_at(c) - 3.0 * m.y_at(r) + 1.0;
                    assert!((v - want).abs() < 1e-9, "({r},{c}): {v} vs {want}");
                }
            }
        }
        assert!(inside > 100, "most nodes are inside the hull: {inside}");
        // The corners of the bounding box that lie outside the hull are missing, the points' own
        // extremes are on the range.
        assert_eq!(m.x_from, x.iter().copied().fold(f64::INFINITY, f64::min));
        assert_eq!(m.y_to, y.iter().copied().fold(f64::NEG_INFINITY, f64::max));
    }

    #[test]
    fn too_few_or_collinear_points_cannot_be_triangulated() {
        assert!(scatter_to_matrix(&[0.0, 1.0], &[0.0, 1.0], &[1.0, 2.0], 0, 0, "S").is_err());
        assert!(scatter_to_matrix(&[0.0, 1.0, 2.0], &[0.0, 1.0, 2.0], &[1.0, 2.0, 3.0], 5, 5, "S").is_err());
        assert!(scatter_to_matrix(&[0.0, 1.0, 2.0], &[0.0, 0.0, 0.0], &[1.0, 2.0, 3.0], 5, 5, "S").is_err());
    }

    #[test]
    fn a_text_column_cannot_be_converted_to_numbers_but_does_not_panic() {
        let c = Column::new(ColumnId(1), "A", Designation::Y, ColumnData::text(vec!["a".into(), "b".into()]));
        // Text reads as missing values; with trimming nothing is left.
        let r = worksheet_to_matrix(&[&c], &W2mOptions::default(), "M");
        assert!(r.is_err());
    }

    #[test]
    fn a_label_that_is_not_a_number_is_named_in_the_error() {
        let mut a = Column::new(ColumnId(1), "A", Designation::Y, ColumnData::numeric(vec![1.0, 2.0]));
        a.long_name = "abc".into();
        let opts = W2mOptions {
            layout: XyLayout::XAcrossColumns,
            labels: LabelSource::Parameter(ColumnParam::LongName),
            ..W2mOptions::default()
        };
        let e = worksheet_to_matrix(&[&a], &opts, "M").unwrap_err().to_string();
        assert!(e.contains("abc") && e.contains("column A"), "{e}");
    }
}

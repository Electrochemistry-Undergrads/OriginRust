//! Worksheet > Convert to Matrix > Expand (Origin's documented `wexpand2m`, T818): several worksheet rows make one
//! matrix row, or several worksheet columns make one matrix column. It puts together again a matrix whose rows were
//! too long for the file they came in. Not measured in Origin; which parts are documented and which are Argos's
//! choice is in `docs/spec/matrices.md`, section 7n.

use crate::column::{Column, ColumnData};
use crate::ids::{ColumnId, WindowId};
use crate::matrix::{MAX_CELLS, MatrixError, MatrixSheet};
use crate::matrix_convert::{Grid, W2mOptions, matrix_from_grid};
use crate::project::{Project, ProjectError};

/// What is joined ("Orientation" in the window, `order` in Origin).
#[derive(Copy, Clone, Debug, PartialEq, Eq, Default)]
pub enum ExpandOrder {
    /// Worksheet rows, end to end, make a matrix row (the default).
    #[default]
    Rows,
    /// Worksheet columns, one under the other, make a matrix column.
    Columns,
}

impl ExpandOrder {
    pub const ALL: [ExpandOrder; 2] = [ExpandOrder::Rows, ExpandOrder::Columns];

    pub fn label(self) -> &'static str {
        match self {
            ExpandOrder::Rows => "Row",
            ExpandOrder::Columns => "Column",
        }
    }

    /// "row" or "column", for messages.
    fn unit(self) -> &'static str {
        match self {
            ExpandOrder::Rows => "row",
            ExpandOrder::Columns => "column",
        }
    }
}

/// Options of [`expand_to_matrix`]; the defaults give what Convert to Matrix > Direct gives.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ExpandOptions {
    /// How many worksheet rows (columns) make one matrix row (column).
    pub factor: usize,
    pub order: ExpandOrder,
    /// Leave out matrix rows and columns that hold no number at all, as Direct does.
    pub trim: bool,
}

impl Default for ExpandOptions {
    fn default() -> Self {
        ExpandOptions { factor: 1, order: ExpandOrder::Rows, trim: true }
    }
}

/// Reads the factor from what the user typed. Anything but a whole number of at least 1 is refused.
pub fn parse_factor(text: &str) -> Result<usize, MatrixError> {
    match text.trim().parse::<usize>() {
        Ok(n) if n >= 1 => Ok(n),
        _ => Err(bad_factor(text.trim())),
    }
}

fn bad_factor(text: &str) -> MatrixError {
    MatrixError::Invalid(format!(
        "the number of worksheet rows or columns to expand must be a whole number of at least 1, not '{text}'"
    ))
}

/// The size a conversion gives before empty rows and columns are left out.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ExpandShape {
    pub rows: usize,
    pub cols: usize,
    /// How many worksheet rows (columns) the last matrix row (column) is made of: the factor, or less when the
    /// worksheet does not divide evenly.
    pub last_group: usize,
}

/// The size of the matrix made from `rows` x `cols` worksheet cells, or why it cannot be made.
pub fn expand_shape(rows: usize, cols: usize, factor: usize, order: ExpandOrder) -> Result<ExpandShape, MatrixError> {
    if factor == 0 {
        return Err(bad_factor("0"));
    }
    if cols == 0 {
        return Err(MatrixError::Invalid("there are no columns to convert".into()));
    }
    if rows == 0 {
        return Err(MatrixError::Invalid("the worksheet has no data rows".into()));
    }
    let (lines, (mrows, mcols)) = match order {
        ExpandOrder::Rows => (rows, (rows.div_ceil(factor), cols.saturating_mul(factor))),
        ExpandOrder::Columns => (cols, (rows.saturating_mul(factor), cols.div_ceil(factor))),
    };
    if mrows.checked_mul(mcols).is_none_or(|n| n > MAX_CELLS) {
        return Err(MatrixError::TooLarge { rows: mrows, cols: mcols });
    }
    Ok(ExpandShape { rows: mrows, cols: mcols, last_group: (lines - 1) % factor + 1 })
}

/// What a conversion could not carry over one to one, so that the user is told.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ExpandReport {
    pub options: ExpandOptions,
    pub shape: ExpandShape,
    /// Text cells of the worksheet: they are missing values in the matrix.
    pub text_cells: usize,
    /// Matrix rows and columns without a number that were left out.
    pub rows_left_out: usize,
    pub cols_left_out: usize,
    /// Some of them lay between others, so rows (columns) after them moved up (left). The ranges still run from
    /// the first to the last one kept, as in Direct.
    pub rows_moved: bool,
    pub cols_moved: bool,
}

impl ExpandReport {
    /// A sentence for everything the user should know; empty when the conversion was one to one.
    pub fn notes(&self) -> Vec<String> {
        let mut out = Vec::new();
        let unit = self.options.order.unit();
        let (factor, last) = (self.options.factor, self.shape.last_group);
        if last < factor {
            out.push(format!(
                "the last matrix {unit} got only {last} of {factor} worksheet {unit}s, the rest is empty"
            ));
        }
        match self.text_cells {
            0 => {}
            1 => out.push("1 text cell became a missing value".into()),
            n => out.push(format!("{n} text cells became missing values")),
        }
        for (n, moved, what, way) in [
            (self.rows_left_out, self.rows_moved, "row", "up"),
            (self.cols_left_out, self.cols_moved, "column", "left"),
        ] {
            if n > 0 {
                let (s, was) = if n == 1 { ("", "was") } else { ("s", "were") };
                let then = if moved { format!(", so {what}s after a gap moved {way}") } else { String::new() };
                out.push(format!("{n} matrix {what}{s} without a number {was} left out{then}"));
            }
        }
        out
    }
}

/// The cells that hold text (blank cells do not count).
fn text_cells(c: &Column) -> usize {
    match &c.data {
        ColumnData::Numeric(_) => 0,
        ColumnData::Text(v) => v.iter().filter(|t| !t.is_empty()).count(),
        ColumnData::Mixed { texts, .. } => texts.keys().filter(|&&r| c.data.text_cell(r).is_some()).count(),
    }
}

/// Converts worksheet columns to a matrix sheet in which each matrix row holds [`ExpandOptions::factor`] worksheet
/// rows end to end, or each matrix column that many worksheet columns one under the other. `columns` go left to
/// right. Short columns are filled with missing values first, so every cell keeps its place. As in Direct, text is
/// missing, X and Y count from 1 and the Z labels are those of the first column; with a factor of 1 the result is
/// Direct's.
pub fn expand_to_matrix(
    columns: &[&Column],
    opts: &ExpandOptions,
    name: &str,
) -> Result<(MatrixSheet, ExpandReport), MatrixError> {
    let (w, n) = (columns.len(), columns.iter().map(|c| c.len()).max().unwrap_or(0));
    let shape = expand_shape(n, w, opts.factor, opts.order)?;
    let cols: Vec<&[f64]> = columns.iter().map(|c| c.numeric().unwrap_or(&[])).collect();
    let cell = |c: usize, r: usize| cols.get(c).and_then(|v| v.get(r)).copied().unwrap_or(f64::NAN);
    let lines = match opts.order {
        ExpandOrder::Rows => n,
        ExpandOrder::Columns => w,
    };
    // A factor above the number of rows (columns) only adds empty cells at the end, which the trim leaves out.
    let factor = if opts.trim { opts.factor.min(lines) } else { opts.factor };
    let (rows, mcols, values) = match opts.order {
        ExpandOrder::Rows => {
            let (rows, mcols) = (n.div_ceil(factor), w * factor);
            // Joining rows end to end is reading the worksheet row by row.
            let mut v = Vec::with_capacity(rows * mcols);
            for r in 0..n {
                v.extend((0..w).map(|c| cell(c, r)));
            }
            v.resize(rows * mcols, f64::NAN);
            (rows, mcols, v)
        }
        ExpandOrder::Columns => {
            let (rows, mcols) = (n * factor, w.div_ceil(factor));
            let mut v = Vec::with_capacity(rows * mcols);
            for k in 0..factor {
                for r in 0..n {
                    v.extend((0..mcols).map(|g| cell(g * factor + k, r)));
                }
            }
            (rows, mcols, v)
        }
    };
    let one_to = |n: usize| (1..=n).map(|k| k as f64).collect::<Vec<f64>>();
    let grid = Grid { rows, cols: mcols, xs: one_to(mcols), ys: one_to(rows), values };
    let direct = W2mOptions { trim: opts.trim, ..W2mOptions::default() };
    let m = matrix_from_grid(grid, columns.first().copied(), &direct, name)?;
    // The coordinates count from 1, so a range is as long as the rows (columns) from the first to the last kept.
    let gaps = |from: f64, to: f64, kept: usize| (to - from) as usize + 1 > kept;
    let report = ExpandReport {
        options: *opts,
        shape,
        text_cells: columns.iter().map(|c| text_cells(c)).sum(),
        rows_left_out: shape.rows - m.rows,
        cols_left_out: shape.cols - m.cols,
        rows_moved: gaps(m.y_from, m.y_to, m.rows),
        cols_moved: gaps(m.x_from, m.x_to, m.cols),
    };
    Ok((m, report))
}

impl Project {
    /// Convert to Matrix > Expand: makes a new matrix book from columns of a worksheet (every column with no
    /// `columns`) and returns its id. The book's long name is the workbook's.
    pub fn worksheet_expand_to_matrix(
        &mut self,
        book: WindowId,
        sheet: usize,
        columns: Option<&[ColumnId]>,
        opts: &ExpandOptions,
    ) -> Result<(WindowId, ExpandReport), ProjectError> {
        let (cols, long) = self.columns_to_convert(book, sheet, columns)?;
        let (m, report) = expand_to_matrix(&cols, opts, "MSheet1")?;
        Ok((self.adopt_matrix_book(&long, vec![m]), report))
    }
}

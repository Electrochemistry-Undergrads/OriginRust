//! Worksheet > Convert to Matrix > Expand (Origin's `wexpand2m`, T818): several worksheet rows make one matrix row, or
//! several worksheet columns make one matrix column. It puts together again a matrix whose rows were too long for the
//! file they came in. Measured in Origin (`docs/spec/matrices.md`, section 7n).

use crate::column::{Column, ColumnData};
use crate::ids::{ColumnId, WindowId};
use crate::matrix::{DEFAULT_RANGE, MAX_CELLS, MatrixError, MatrixSheet};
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

/// Options of [`expand_to_matrix`].
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct ExpandOptions {
    /// How many worksheet rows (columns) make one matrix row (column).
    pub factor: usize,
    pub order: ExpandOrder,
}

impl Default for ExpandOptions {
    fn default() -> Self {
        ExpandOptions { factor: 1, order: ExpandOrder::Rows }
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

/// The size a conversion gives.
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
        out
    }
}

/// The cells of the rows `rows` that hold text (blank cells do not count).
fn text_cells(c: &Column, rows: &[usize]) -> usize {
    match &c.data {
        ColumnData::Numeric(_) => 0,
        ColumnData::Text(v) => rows.iter().filter(|&&r| v.get(r).is_some_and(|t| !t.is_empty())).count(),
        ColumnData::Mixed { .. } => rows.iter().filter(|&&r| c.data.text_cell(r).is_some()).count(),
    }
}

/// Converts worksheet columns to a matrix sheet in which each matrix row holds [`ExpandOptions::factor`] worksheet
/// rows end to end, or each matrix column that many worksheet columns one under the other. `columns` go left to
/// right. `shown` are the rows a filter lets through (`None`: all); the others are skipped, as Origin does. Short
/// columns are filled with missing values first, so every cell keeps its place, and nothing is left out, not even
/// empty rows and columns. Text is missing, X and Y run from 1 to 10 whatever the size, and there are no labels.
pub fn expand_to_matrix(
    columns: &[&Column],
    shown: Option<&[usize]>,
    opts: &ExpandOptions,
    name: &str,
) -> Result<(MatrixSheet, ExpandReport), MatrixError> {
    let (w, factor) = (columns.len(), opts.factor);
    let longest = columns.iter().map(|c| c.len()).max().unwrap_or(0);
    let from: Vec<usize> = match shown {
        Some(rows) => rows.iter().copied().filter(|&r| r < longest).collect(),
        None => (0..longest).collect(),
    };
    let n = from.len();
    let shape = expand_shape(n, w, factor, opts.order)?;
    let cols: Vec<&[f64]> = columns.iter().map(|c| c.numeric().unwrap_or(&[])).collect();
    let cell = |c: usize, r: usize| cols.get(c).and_then(|v| v.get(from[r])).copied().unwrap_or(f64::NAN);
    let mut values = Vec::with_capacity(shape.rows * shape.cols);
    match opts.order {
        ExpandOrder::Rows => {
            // Joining rows end to end is reading the worksheet row by row.
            for r in 0..n {
                values.extend((0..w).map(|c| cell(c, r)));
            }
            values.resize(shape.rows * shape.cols, f64::NAN);
        }
        ExpandOrder::Columns => {
            for k in 0..factor {
                for r in 0..n {
                    values.extend((0..shape.cols).map(|g| cell(g * factor + k, r)));
                }
            }
        }
    }
    let m = MatrixSheet::from_values(name, 0, shape.rows, shape.cols, values, DEFAULT_RANGE, DEFAULT_RANGE)?;
    let text_cells = columns.iter().map(|c| text_cells(c, &from)).sum();
    Ok((m, ExpandReport { options: *opts, shape, text_cells }))
}

impl Project {
    /// Convert to Matrix > Expand: makes a new matrix book from columns of a worksheet (every column with no
    /// `columns`) and returns its id. Rows that the sheet's filter hides are skipped. The book's long name is the workbook's.
    pub fn worksheet_expand_to_matrix(
        &mut self,
        book: WindowId,
        sheet: usize,
        columns: Option<&[ColumnId]>,
        opts: &ExpandOptions,
    ) -> Result<(WindowId, ExpandReport), ProjectError> {
        let (cols, long) = self.columns_to_convert(book, sheet, columns)?;
        let longest = cols.iter().map(|c| c.len()).max().unwrap_or(0);
        let shown = self.workbook(book).and_then(|b| b.sheets.get(sheet)?.shown_rows(longest));
        let (m, report) = expand_to_matrix(&cols, shown.as_deref(), opts, "ExpandMat1")?;
        Ok((self.adopt_matrix_book(&long, vec![m]), report))
    }
}

//! Analysis > Mathematics > Special Filter (Origin's `specialflt2`) and Custom Filter (`filter2`) on a matrix
//! (T755, matrices spec 7m). A filter is laid over every cell: the cell becomes the sum of the products of the
//! filter's elements with the cells under them. The filters, the method and the paddings are from Origin's
//! documentation; what it does not say (see [`special_filter`] and [`custom_filter`]) is Argos's choice, not measured.

use crate::ids::WindowId;
use crate::matrix::{MatrixError, MatrixSheet};
use crate::matrix_project::MatrixOp;
use crate::project::{Project, ProjectError};

/// The supplied filters, in the order of Origin's documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SpecialFilter {
    #[default]
    Average,
    HorizontalPrewitt,
    VerticalPrewitt,
    HorizontalSobel,
    VerticalSobel,
}

impl SpecialFilter {
    pub const ALL: [SpecialFilter; 5] = [
        SpecialFilter::Average,
        SpecialFilter::HorizontalPrewitt,
        SpecialFilter::VerticalPrewitt,
        SpecialFilter::HorizontalSobel,
        SpecialFilter::VerticalSobel,
    ];

    pub fn label(self) -> &'static str {
        match self {
            SpecialFilter::Average => "Average",
            SpecialFilter::HorizontalPrewitt => "Horizontal Prewitt",
            SpecialFilter::VerticalPrewitt => "Vertical Prewitt",
            SpecialFilter::HorizontalSobel => "Horizontal Sobel",
            SpecialFilter::VerticalSobel => "Vertical Sobel",
        }
    }

    /// The filter's elements, first row first.
    pub fn kernel(self) -> [[f64; 3]; 3] {
        match self {
            SpecialFilter::Average => [[1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, 1.0, 1.0]],
            SpecialFilter::HorizontalPrewitt => [[1.0, 1.0, 1.0], [0.0, 0.0, 0.0], [-1.0, -1.0, -1.0]],
            SpecialFilter::VerticalPrewitt => [[1.0, 0.0, -1.0], [1.0, 0.0, -1.0], [1.0, 0.0, -1.0]],
            SpecialFilter::HorizontalSobel => [[1.0, 2.0, 1.0], [0.0, 0.0, 0.0], [-1.0, -2.0, -1.0]],
            SpecialFilter::VerticalSobel => [[1.0, 0.0, -1.0], [2.0, 0.0, -2.0], [1.0, 0.0, -1.0]],
        }
    }
}

/// What stands in the cells outside the matrix that the filter covers at the border.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum FilterPadding {
    #[default]
    Zero,
    /// Reflection. Origin's documentation of its matrix padding method says that the immediate neighbours are
    /// repeated and cells further in are reflected only for more than one line of padding; that Special Filter
    /// does the same is inferred. A 3 x 3 filter needs one line, so this gives the same numbers as
    /// [`FilterPadding::Repeat`].
    Map,
    /// The border cell repeats outward.
    Repeat,
}

impl FilterPadding {
    pub const ALL: [FilterPadding; 3] = [FilterPadding::Zero, FilterPadding::Map, FilterPadding::Repeat];

    pub fn label(self) -> &'static str {
        match self {
            FilterPadding::Zero => "Zero Padding",
            FilterPadding::Map => "Map Padding",
            FilterPadding::Repeat => "Repeat Padding",
        }
    }
}

/// The largest side of a custom filter (Argos's choice): a filter of 99 x 99 elements is the largest accepted.
pub const MAX_FILTER_SIDE: usize = 99;

/// The most multiplications one custom filter may make: the filter's elements times the matrix's cells (Argos's
/// choice). The limit is about a thousand million, which a release build runs in some seconds (not measured
/// here); a debug build needs about three quarters of a minute (scaled from a smaller run). A larger filter
/// over a larger matrix is refused with a message, so that the program does not hang. Ordinary filters of a
/// few elements over a large matrix are far below it (an 11 x 11 filter over 1000 x 1100 cells is 133 million).
pub const MAX_FILTER_WORK: usize = 1_000_000_000;

/// A custom filter of Analysis > Mathematics > Custom Filter (T755): the elements laid over every cell, first row
/// first. Both sides are odd, so that one element is in the middle and lies over the cell that is filtered.
#[derive(Clone, Debug, PartialEq)]
pub struct FilterKernel {
    rows: usize,
    cols: usize,
    values: Vec<f64>,
}

impl FilterKernel {
    /// A filter of `rows` x `cols` elements. Each refusal says what to change.
    pub fn new(rows: usize, cols: usize, values: Vec<f64>) -> Result<FilterKernel, MatrixError> {
        if rows == 0 || cols == 0 || values.is_empty() {
            return Err(MatrixError::Invalid("the filter is empty: type at least one number".into()));
        }
        for (side, what) in [(rows, "rows"), (cols, "columns")] {
            if side > MAX_FILTER_SIDE {
                return Err(MatrixError::Invalid(format!(
                    "the filter has {side} {what}; the limit is {MAX_FILTER_SIDE}"
                )));
            }
            if side % 2 == 0 {
                return Err(MatrixError::Invalid(format!(
                    "the filter has {side} {what}; it needs an odd number, so that one element is in the middle"
                )));
            }
        }
        if let Some(k) = values.iter().position(|v| !v.is_finite()) {
            return Err(MatrixError::Invalid(format!(
                "the filter element at row {}, column {} is not a number",
                k / cols + 1,
                k % cols + 1
            )));
        }
        Ok(FilterKernel { rows, cols, values })
    }

    /// The filter of the numbers typed in: one row per line or per semicolon, numbers separated by spaces, tabs or
    /// commas. Blank lines do not count; rows of different length are refused with the number of the row.
    pub fn parse(text: &str) -> Result<FilterKernel, MatrixError> {
        let mut values = Vec::new();
        let mut cols = None;
        let mut rows = 0;
        for line in text.split(['\n', ';']) {
            let numbers: Vec<&str> =
                line.split(|c: char| c.is_whitespace() || c == ',').filter(|s| !s.is_empty()).collect();
            if numbers.is_empty() {
                continue;
            }
            rows += 1;
            for word in &numbers {
                let v: f64 = word
                    .parse()
                    .map_err(|_| MatrixError::Invalid(format!("row {rows} has \"{word}\", which is not a number")))?;
                values.push(v);
            }
            match cols {
                None => cols = Some(numbers.len()),
                Some(n) if n != numbers.len() => {
                    return Err(MatrixError::Invalid(format!(
                        "row {rows} has {} numbers; the first row has {n}",
                        numbers.len()
                    )));
                }
                Some(_) => {}
            }
        }
        FilterKernel::new(rows, cols.unwrap_or(0), values)
    }

    /// The filter that a matrix holds: its rows and columns, and its cells as the elements.
    pub fn from_sheet(s: &MatrixSheet) -> Result<FilterKernel, MatrixError> {
        FilterKernel::new(s.rows, s.cols, s.values().to_vec())
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn cols(&self) -> usize {
        self.cols
    }

    pub fn values(&self) -> &[f64] {
        &self.values
    }
}

/// The index of the cell a filter element reads, for an index outside the matrix (`len` cells in the line), under the
/// padding. Zero: None, the padding cell counts as 0. Repeat: the border cell repeats outward. Map: the cells
/// mirror at the border (a b c d stand for ... c b a | a b c d | d c b ...), which for one cell in the padding is
/// the same as Repeat.
fn source(index: isize, len: usize, padding: FilterPadding) -> Option<usize> {
    let n = len as isize;
    if len == 0 {
        return None;
    }
    if (0..n).contains(&index) {
        return Some(index as usize);
    }
    match padding {
        FilterPadding::Zero => None,
        FilterPadding::Repeat => Some(index.clamp(0, n - 1) as usize),
        FilterPadding::Map => {
            let m = index.rem_euclid(2 * n);
            Some(if m < n { m } else { 2 * n - 1 - m } as usize)
        }
    }
}

/// The divisor of a filter: its sum when `divide` is on. A sum of 0, or one that is only rounding (no more than
/// 1e-12 of the elements' absolute sum), is not divided by; then the divisor is 1. Argos's choice.
fn divisor_of(values: &[f64], divide: bool) -> f64 {
    if !divide {
        return 1.0;
    }
    let sum: f64 = values.iter().sum();
    let size: f64 = values.iter().map(|v| v.abs()).sum();
    if sum.abs() <= 1e-12 * size { 1.0 } else { sum }
}

/// The convolution of a sheet with a filter of `kr` x `kc` elements: every cell becomes the sum of the products of
/// the elements with the cells under them (the filter centred on the cell, not turned round), divided by `divisor`.
/// A missing cell under any element gives a missing cell, and so does a result that is not a finite number.
fn correlate(
    s: &MatrixSheet,
    kr: usize,
    kc: usize,
    values: &[f64],
    divisor: f64,
    padding: FilterPadding,
) -> MatrixSheet {
    let (rows, cols) = (s.rows, s.cols);
    let (hr, hc) = ((kr / 2) as isize, (kc / 2) as isize);
    let mut out = Vec::with_capacity(rows * cols);
    for r in 0..rows {
        for c in 0..cols {
            let mut sum = 0.0;
            for i in 0..kr {
                let Some(rr) = source(r as isize + i as isize - hr, rows, padding) else { continue };
                for j in 0..kc {
                    let Some(cc) = source(c as isize + j as isize - hc, cols, padding) else { continue };
                    // Elements of 0 take part, so that a missing cell under them counts too.
                    sum += values[i * kc + j] * s.value(rr, cc);
                }
            }
            let v = sum / divisor;
            out.push(if v.is_finite() { v } else { f64::NAN });
        }
    }
    s.like(rows, cols, out)
}

/// `s` filtered, with its size, ranges, labels and name kept.
///
/// Argos's choices: the average is divided by the filter's weight, 9 (the documented default of Origin's
/// general matrix filter), also where padding stands in for cells; the four edge filters, whose weight is 0,
/// are not divided; a missing cell anywhere under the filter gives a missing cell, and so does a result that is
/// not a finite number, as in Set Values.
pub fn special_filter(s: &MatrixSheet, filter: SpecialFilter, padding: FilterPadding) -> MatrixSheet {
    let values: Vec<f64> = filter.kernel().iter().flatten().copied().collect();
    correlate(s, 3, 3, &values, divisor_of(&values, true), padding)
}

/// `s` filtered with a custom kernel (T755), the same convolution and paddings as [`special_filter`]. `divide` divides
/// by the sum of the elements (see [`divisor_of`]). A filter whose cells would take more than [`MAX_FILTER_WORK`]
/// multiplications is refused.
pub fn custom_filter(
    s: &MatrixSheet,
    kernel: &FilterKernel,
    divide: bool,
    padding: FilterPadding,
) -> Result<MatrixSheet, MatrixError> {
    let work = kernel.values.len().saturating_mul(s.rows * s.cols);
    if work > MAX_FILTER_WORK {
        return Err(MatrixError::Invalid(format!(
            "the filter of {} x {} elements over {} x {} cells takes {work} multiplications; the limit is {MAX_FILTER_WORK}: use a smaller filter",
            kernel.rows, kernel.cols, s.rows, s.cols
        )));
    }
    Ok(correlate(s, kernel.rows, kernel.cols, &kernel.values, divisor_of(&kernel.values, divide), padding))
}

impl Project {
    /// Analysis > Mathematics > Special Filter (T755): the filtered sheet as a new matrix book, whose sheet
    /// is named after the filter. To filter a sheet in place use [`MatrixOp::SpecialFilter`].
    pub fn matrix_special_filter(
        &mut self,
        book: WindowId,
        sheet: usize,
        filter: SpecialFilter,
        padding: FilterPadding,
    ) -> Result<WindowId, ProjectError> {
        let mut out = MatrixOp::SpecialFilter { filter, padding }.apply(self.matrix_sheet(book, sheet)?)?;
        out.name = filter.label().to_string();
        let name = self.matrix_book(book).map(|b| b.name.clone()).unwrap_or_default();
        Ok(self.adopt_matrix_book(&format!("Special Filter of {name}"), vec![out]))
    }

    /// Analysis > Mathematics > Custom Filter (T755): the filtered sheet as a new matrix book, the sheet named
    /// "Custom Filter". To filter a sheet in place use [`MatrixOp::CustomFilter`].
    pub fn matrix_custom_filter(
        &mut self,
        book: WindowId,
        sheet: usize,
        kernel: &FilterKernel,
        padding: FilterPadding,
        divide: bool,
    ) -> Result<WindowId, ProjectError> {
        let op = MatrixOp::CustomFilter { kernel: kernel.clone(), padding, divide };
        let mut out = op.apply(self.matrix_sheet(book, sheet)?)?;
        out.name = "Custom Filter".to_string();
        let name = self.matrix_book(book).map(|b| b.name.clone()).unwrap_or_default();
        Ok(self.adopt_matrix_book(&format!("Custom Filter of {name}"), vec![out]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sheet(rows: usize, cols: usize, v: Vec<f64>) -> MatrixSheet {
        MatrixSheet::from_values("M", 7, rows, cols, v, (10.0, 40.0), (1.0, 3.0)).unwrap()
    }

    /// Expected sums (the average times 9) from scipy 1.18's `ndimage.correlate`, modes `constant` (zero) and
    /// `reflect` (map; `nearest`, repeat, gives the same). By hand: the first average with zero padding is
    /// 1 + 2 + 3 + 5 = 11; the inner cell of the horizontal Sobel is 1 + 2*2 + 4 - (8 + 2*6 + 9) = -20.
    #[test]
    fn the_five_filters_and_the_paddings_match_scipy() {
        use SpecialFilter as F;
        let s = sheet(3, 4, vec![1.0, 2.0, 4.0, 7.0, 3.0, 5.0, -2.0, 0.5, 8.0, 6.0, 9.0, 1.0]);
        let cases: [(F, [f64; 12], [f64; 12]); 5] = [
            (
                F::Average,
                [11.0, 13.0, 16.5, 9.5, 25.0, 36.0, 32.5, 19.5, 22.0, 29.0, 19.5, 8.5],
                [19.0, 20.0, 29.5, 35.0, 37.0, 36.0, 32.5, 28.0, 55.0, 52.0, 35.5, 21.0],
            ),
            (
                F::HorizontalPrewitt,
                [-8.0, -6.0, -3.5, 1.5, -11.0, -16.0, -3.0, 1.0, 8.0, 6.0, 3.5, -1.5],
                [-7.0, 1.0, 9.5, 19.0, -18.0, -16.0, -3.0, 7.0, -11.0, -17.0, -12.5, -12.0],
            ),
            (
                F::VerticalPrewitt,
                [-7.0, 2.0, -0.5, 2.0, -13.0, 1.0, 4.5, 11.0, -11.0, 4.0, 9.5, 7.0],
                [-4.0, -1.0, -5.5, -8.5, -1.0, 1.0, 4.5, 2.5, 2.0, 3.0, 14.5, 13.5],
            ),
            (
                F::HorizontalSobel,
                [-11.0, -11.0, -1.5, 1.0, -18.0, -20.0, -8.0, 7.0, 11.0, 11.0, 1.5, -1.0],
                [-9.0, -2.0, 15.5, 25.5, -25.0, -20.0, -8.0, 13.0, -16.0, -18.0, -23.5, -12.5],
            ),
            (
                F::VerticalSobel,
                [-9.0, -1.0, -5.5, 6.0, -18.0, 6.0, 9.0, 9.0, -17.0, 3.0, 14.5, 16.0],
                [-5.0, -4.0, -10.5, -11.5, -3.0, 6.0, 9.0, 0.0, 4.0, 2.0, 19.5, 21.5],
            ),
        ];
        for (filter, zero, edge) in cases {
            let by = if filter == F::Average { 9.0 } else { 1.0 };
            for (padding, want) in
                [(FilterPadding::Zero, zero), (FilterPadding::Map, edge), (FilterPadding::Repeat, edge)]
            {
                let got = special_filter(&s, filter, padding);
                assert_eq!((got.rows, got.cols, got.x_to, got.y_to), (3, 4, 40.0, 3.0), "the ranges stay");
                for (k, w) in want.iter().enumerate() {
                    let g = got.values()[k];
                    assert!((g * by - w).abs() < 1e-12, "{filter:?} {padding:?} cell {k}: {g} for {w} / {by}");
                }
            }
        }
    }

    #[test]
    fn a_missing_cell_blanks_the_cells_whose_filter_covers_it() {
        let mut v = vec![1.0; 20];
        v[0] = f64::NAN;
        let s = sheet(4, 5, v);
        for filter in SpecialFilter::ALL {
            let got = special_filter(&s, filter, FilterPadding::Repeat);
            for r in 0..4 {
                for c in 0..5 {
                    assert_eq!(got.value(r, c).is_nan(), r < 2 && c < 2, "{filter:?} {r},{c}");
                }
            }
        }
        // An infinite cell counts as a missing one.
        let mut v = vec![1.0; 20];
        v[19] = f64::INFINITY;
        for filter in SpecialFilter::ALL {
            let got = special_filter(&sheet(4, 5, v.clone()), filter, FilterPadding::Zero);
            for (k, g) in got.values().iter().enumerate() {
                assert_eq!(g.is_nan(), k / 5 > 1 && k % 5 > 2, "{filter:?} cell {k}: {g}");
            }
        }
        // One cell: only the padding is around it.
        let one = sheet(1, 1, vec![9.0]);
        assert_eq!(special_filter(&one, SpecialFilter::Average, FilterPadding::Zero).values(), [1.0]);
        assert_eq!(special_filter(&one, SpecialFilter::Average, FilterPadding::Map).values(), [9.0]);
    }
}

#[cfg(test)]
mod custom_tests {
    use super::*;

    fn sheet(rows: usize, cols: usize, v: Vec<f64>) -> MatrixSheet {
        MatrixSheet::from_values("M", 7, rows, cols, v, (10.0, 40.0), (1.0, 3.0)).unwrap()
    }

    fn kernel(text: &str) -> FilterKernel {
        FilterKernel::parse(text).unwrap()
    }

    fn refusal(text: &str) -> String {
        match FilterKernel::parse(text) {
            Err(MatrixError::Invalid(m)) => m,
            other => panic!("{text:?} should be refused, got {other:?}"),
        }
    }

    fn close(got: &[f64], want: &[f64]) {
        assert_eq!(got.len(), want.len());
        for (k, (g, w)) in got.iter().zip(want).enumerate() {
            assert!((g - w).abs() < 1e-12, "cell {k}: {g} for {w}");
        }
    }

    /// The 3 x 4 matrix and the 3 x 5 filter of the Special Filter test, which is not symmetric and wider than 3.
    /// The reference is a naive loop in Python (the correlation of Origin's padding modes, the filter centred on the
    /// cell and not turned round), not Argos's code. Not measured in Origin.
    #[test]
    fn custom_filter_matches_the_reference_table() {
        let s = sheet(3, 4, vec![1.0, 2.0, 4.0, 7.0, 3.0, 5.0, -2.0, 0.5, 8.0, 6.0, 9.0, 1.0]);
        let k = kernel("0, 1, 2, 0, -1; 1, 2, 4, 1, 0; 0, 0, 3, 1, 2");
        assert_eq!((k.rows(), k.cols()), (3, 5));
        let zero = [16.0, 28.0, 22.5, 39.5, 63.0, 51.0, 43.5, 24.0, 46.0, 61.5, 58.0, 27.0];
        let map = [19.0, 27.0, 26.5, 57.0, 75.0, 54.0, 38.5, 39.5, 119.0, 98.5, 87.5, 52.0];
        let repeat = [18.0, 27.0, 26.5, 59.0, 73.0, 54.0, 38.5, 20.5, 121.0, 98.5, 87.5, 33.5];
        for (padding, want) in [(FilterPadding::Zero, zero), (FilterPadding::Map, map), (FilterPadding::Repeat, repeat)]
        {
            // The sum of the elements is 16: dividing gives the same numbers over 16.
            let not = custom_filter(&s, &k, false, padding).unwrap();
            assert_eq!((not.rows, not.cols), (3, 4));
            close(not.values(), &want);
            let divided = custom_filter(&s, &k, true, padding).unwrap();
            let over: Vec<f64> = want.iter().map(|v| v / 16.0).collect();
            close(divided.values(), &over);
        }
    }

    #[test]
    fn the_special_kernels_as_custom_filters_give_the_same_cells() {
        let s = sheet(3, 4, vec![1.0, 2.0, 4.0, 7.0, 3.0, 5.0, -2.0, 0.5, 8.0, 6.0, 9.0, 1.0]);
        for filter in SpecialFilter::ALL {
            let values: Vec<f64> = filter.kernel().iter().flatten().copied().collect();
            let k = FilterKernel::new(3, 3, values).unwrap();
            for padding in FilterPadding::ALL {
                let custom = custom_filter(&s, &k, true, padding).unwrap();
                assert_eq!(custom.values(), special_filter(&s, filter, padding).values(), "{filter:?} {padding:?}");
            }
        }
    }

    #[test]
    fn a_one_element_filter_gives_the_input_and_a_wide_one_on_one_cell_reads_the_padding() {
        let s = sheet(2, 2, vec![1.0, 2.0, 3.0, 4.0]);
        let one = custom_filter(&s, &kernel("1"), true, FilterPadding::Zero).unwrap();
        assert_eq!(one.values(), s.values());
        let ones = kernel("1 1 1 1 1; 1 1 1 1 1; 1 1 1 1 1; 1 1 1 1 1; 1 1 1 1 1");
        let cell = sheet(1, 1, vec![9.0]);
        for padding in [FilterPadding::Map, FilterPadding::Repeat] {
            assert_eq!(custom_filter(&cell, &ones, true, padding).unwrap().values(), [9.0], "{padding:?}");
        }
        assert_eq!(custom_filter(&cell, &ones, true, FilterPadding::Zero).unwrap().values(), [9.0 / 25.0]);
        assert_eq!(custom_filter(&cell, &ones, false, FilterPadding::Zero).unwrap().values(), [9.0]);
    }

    #[test]
    fn one_row_matrix_with_a_column_filter() {
        // Three rows of one element: the rows above and below the one row are padding.
        let s = sheet(1, 3, vec![1.0, 2.0, 3.0]);
        let col = kernel("1; 2; 3");
        assert_eq!(custom_filter(&s, &col, false, FilterPadding::Zero).unwrap().values(), [2.0, 4.0, 6.0]);
        assert_eq!(custom_filter(&s, &col, false, FilterPadding::Repeat).unwrap().values(), [6.0, 12.0, 18.0]);
        assert_eq!(custom_filter(&s, &col, false, FilterPadding::Map).unwrap().values(), [6.0, 12.0, 18.0]);
    }

    #[test]
    fn a_sum_that_is_only_rounding_is_not_divided() {
        // The elements sum to 0 up to rounding (0.1 + 0.2 - 0.3 is not exactly 0): nothing is divided.
        let s = sheet(1, 4, vec![1.0, 2.0, 3.0, 4.0]);
        let k = kernel("0.1 0.2 -0.3");
        let got = custom_filter(&s, &k, true, FilterPadding::Zero).unwrap();
        close(got.values(), &[-0.4, -0.4, -0.4, 1.1]);
    }

    #[test]
    fn a_missing_cell_blanks_the_cells_the_filter_covers() {
        let s = sheet(1, 3, vec![f64::NAN, 2.0, 3.0]);
        let got = custom_filter(&s, &kernel("1 1 1"), false, FilterPadding::Zero).unwrap();
        assert!(got.value(0, 0).is_nan() && got.value(0, 1).is_nan(), "under the filter");
        assert_eq!(got.value(0, 2), 5.0);
    }

    #[test]
    fn wrong_kernels_are_refused_with_what_to_change() {
        assert!(refusal("1 2; 3 4").contains("2 rows; it needs an odd number"));
        assert!(refusal("1 2 3 4 5 6 7 8 9 10").contains("10 columns; it needs an odd number"));
        assert!(refusal("1 2 3\n4 5").contains("row 2 has 2 numbers; the first row has 3"));
        assert!(refusal("1 2 x").contains("\"x\", which is not a number"));
        assert!(refusal("1 nan 2").contains("row 1, column 2 is not a number"));
        assert!(refusal(" \n  \n").contains("empty"));
        let wide = FilterKernel::new(1, 101, vec![1.0; 101]);
        assert!(matches!(wide, Err(MatrixError::Invalid(m)) if m.contains("101 columns")));
        let odd = FilterKernel::new(1, 3, vec![1.0, f64::INFINITY, 1.0]);
        assert!(matches!(odd, Err(MatrixError::Invalid(m)) if m.contains("row 1, column 2")));
    }

    #[test]
    fn blank_lines_and_commas_do_not_count() {
        let k = kernel("\n1,2,1\n\n 2 4 2 \n1\t2\t1\n");
        assert_eq!((k.rows(), k.cols()), (3, 3));
        assert_eq!(k.values(), [1.0, 2.0, 1.0, 2.0, 4.0, 2.0, 1.0, 2.0, 1.0]);
        assert_eq!(kernel("1 2 1; 2 4 2; 1 2 1"), k);
    }

    #[test]
    fn a_huge_filter_over_a_large_matrix_is_refused_not_run() {
        let big = FilterKernel::new(99, 99, vec![1.0; 99 * 99]).unwrap();
        // 9801 elements over 120000 cells: 1 176 120 000 multiplications, above the limit.
        let s = sheet(400, 300, vec![1.0; 120_000]);
        let err = custom_filter(&s, &big, true, FilterPadding::Map).unwrap_err();
        assert!(err.to_string().contains("multiplications; the limit is"), "{err}");
        let small = sheet(10, 10, vec![1.0; 100]);
        assert!(custom_filter(&small, &big, true, FilterPadding::Map).is_ok(), "a small matrix is still filtered");
    }
}

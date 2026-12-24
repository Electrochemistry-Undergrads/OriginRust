//! Analysis > Mathematics > Special Filter on a matrix (T755, matrices spec 7m), Origin's `specialflt2`:
//! one of five supplied 3 x 3 filters is laid over every cell. The cell becomes the sum of the products of
//! the filter's elements with the cells under them. The filters, the method and the paddings are from
//! Origin's documentation; what it does not say (see [`special_filter`]) is Argos's choice, not measured.

use crate::ids::WindowId;
use crate::matrix::MatrixSheet;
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

/// `s` filtered, with its size, ranges, labels and name kept.
///
/// Argos's choices: the average is divided by the filter's weight, 9 (the documented default of Origin's
/// general matrix filter), also where padding stands in for cells; the four edge filters, whose weight is 0,
/// are not divided; a missing cell anywhere under the filter gives a missing cell, and so does a result that is
/// not a finite number, as in Set Values.
pub fn special_filter(s: &MatrixSheet, filter: SpecialFilter, padding: FilterPadding) -> MatrixSheet {
    let (rows, cols) = (s.rows, s.cols);
    let kernel = filter.kernel();
    let weight: f64 = kernel.iter().flatten().sum();
    let divisor = if weight == 0.0 { 1.0 } else { weight };
    let at = |r: isize, c: isize| {
        let (rr, cc) = (r.clamp(0, rows as isize - 1), c.clamp(0, cols as isize - 1));
        if padding == FilterPadding::Zero && (rr, cc) != (r, c) { 0.0 } else { s.value(rr as usize, cc as usize) }
    };
    let mut out = Vec::with_capacity(rows * cols);
    for r in 0..rows as isize {
        for c in 0..cols as isize {
            let mut sum = 0.0;
            for (dr, line) in (-1..).zip(&kernel) {
                for (dc, k) in (-1..).zip(line) {
                    // Elements of 0 take part, so that a missing cell under them counts too.
                    sum += k * at(r + dr, c + dc);
                }
            }
            let v = sum / divisor;
            out.push(if v.is_finite() { v } else { f64::NAN });
        }
    }
    s.like(rows, cols, out)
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

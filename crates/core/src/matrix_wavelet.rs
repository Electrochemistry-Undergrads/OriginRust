//! 2D Decompose and 2D Reconstruction of a matrix sheet (`docs/spec/analysis-tools.md` 19.9): one level of the
//! separable periodic transform of `argos_calc::wavelet2d`, written as a new matrix book with four sheets named
//! `ca`, `ch`, `cv` and `cd`, and back from those four sheets. Each change of the project is one undo step, as
//! for the other matrix operations.

use argos_calc::wavelet::Wavelet;
use argos_calc::wavelet2d::{Dwt2, dwt2, idwt2};

use crate::ids::WindowId;
use crate::matrix::{MatrixError, MatrixSheet};
use crate::project::{Project, ProjectError};

/// The sheets of a 2D decomposition, in Origin's order of the four outputs.
const QUARTERS: [&str; 4] = ["ca", "ch", "cv", "cd"];

fn invalid(text: impl Into<String>) -> ProjectError {
    MatrixError::Invalid(text.into()).into()
}

impl Project {
    /// Analysis > Signal Processing > Wavelet > 2D Decompose (T803): one level of the transform of a sheet, which
    /// needs an even number of rows and columns and no missing values. Returns the new matrix book.
    pub fn matrix_dwt2(&mut self, book: WindowId, sheet: usize, wavelet: Wavelet) -> Result<WindowId, ProjectError> {
        let src = self.matrix_sheet(book, sheet)?;
        let (rows, cols) = (src.rows, src.cols);
        let name = self.matrix_book(book).map(|b| b.name.clone()).unwrap_or_default();
        let d = dwt2(src.values(), rows, cols, wavelet).map_err(|e| invalid(e.to_string()))?;
        let (hr, hc) = (d.half_rows(), d.half_cols());
        // Each quarter covers the same X and Y range as the input (as Special Filter keeps it); Origin's
        // 2D window is not known to do otherwise.
        let quarter = |name: &str, data: &[f64]| {
            let mut s = MatrixSheet::new(name, 0, hr, hc);
            s.values_mut().copy_from_slice(data);
            (s.x_from, s.x_to, s.y_from, s.y_to) = (src.x_from, src.x_to, src.y_from, src.y_to);
            s
        };
        let sheets = vec![
            quarter(QUARTERS[0], &d.ca),
            quarter(QUARTERS[1], &d.ch),
            quarter(QUARTERS[2], &d.cv),
            quarter(QUARTERS[3], &d.cd),
        ];
        Ok(self.adopt_matrix_book(&format!("2D DWT of {name}"), sheets))
    }

    /// Analysis > Signal Processing > Wavelet > 2D Reconstruction (T803): the inverse of [`Project::matrix_dwt2`]
    /// from the book's sheets `ca`, `ch`, `cv` and `cd` (the same size). Returns the new matrix book, whose one sheet
    /// is named `Reconstructed`.
    pub fn matrix_idwt2(&mut self, book: WindowId, wavelet: Wavelet) -> Result<WindowId, ProjectError> {
        let b = self.matrix_book(book).ok_or(ProjectError::NoSuchWindow(book))?;
        let named = |n: &str| {
            b.sheets.iter().find(|s| s.name.eq_ignore_ascii_case(n)).ok_or_else(|| {
                invalid(format!("the matrix book has no sheet {n}; 2D Reconstruction needs ca, ch, cv and cd"))
            })
        };
        let [ca, ch, cv, cd] = [named(QUARTERS[0])?, named(QUARTERS[1])?, named(QUARTERS[2])?, named(QUARTERS[3])?];
        let (hr, hc) = (ca.rows, ca.cols);
        if [ch, cv, cd].iter().any(|s| s.rows != hr || s.cols != hc) {
            return Err(invalid("the four sheets of a 2D decomposition must have the same size"));
        }
        let d = Dwt2 {
            rows: 2 * hr,
            cols: 2 * hc,
            ca: ca.values().to_vec(),
            ch: ch.values().to_vec(),
            cv: cv.values().to_vec(),
            cd: cd.values().to_vec(),
        };
        let out = idwt2(&d, wavelet).map_err(|e| invalid(e.to_string()))?;
        let mut s = MatrixSheet::new("Reconstructed", 0, 2 * hr, 2 * hc);
        s.values_mut().copy_from_slice(&out);
        // The range of the quarters (all four share it), so the reconstruction covers the input's range.
        (s.x_from, s.x_to, s.y_from, s.y_to) = (ca.x_from, ca.x_to, ca.y_from, ca.y_to);
        Ok(self.adopt_matrix_book("2D reconstruction", vec![s]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 4 x 6 matrix of numbers that are not symmetric, as a sheet of the project.
    fn book(p: &mut Project, values: &[f64], rows: usize, cols: usize) -> WindowId {
        let mut s = MatrixSheet::new("M", 0, rows, cols);
        s.values_mut().copy_from_slice(values);
        p.adopt_matrix_book("test", vec![s])
    }

    fn sample() -> Vec<f64> {
        (0..24).map(|i| (i as f64 * 0.7).sin() + 0.1 * (i % 5) as f64).collect()
    }

    #[test]
    fn a_constant_matrix_has_only_approximation_twice_the_value_for_haar() {
        // The Haar filters are 1/sqrt(2) each: two samples of c give (c + c) / sqrt(2) and the 2D approximation 2c.
        let mut p = Project::new();
        let b = book(&mut p, &[3.0; 24], 4, 6);
        let d = p.matrix_dwt2(b, 0, Wavelet::Haar).unwrap();
        let book = p.matrix_book(d).unwrap();
        let names: Vec<&str> = book.sheets.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["ca", "ch", "cv", "cd"]);
        assert_eq!((book.sheets[0].rows, book.sheets[0].cols), (2, 3));
        assert!(book.sheets[0].values().iter().all(|v| (v - 6.0).abs() < 1e-12));
        assert!(book.sheets[3].values().iter().all(|v| v.abs() < 1e-12));
    }

    #[test]
    fn reconstruction_returns_the_matrix_for_every_wavelet() {
        for w in Wavelet::all() {
            let mut p = Project::new();
            let b = book(&mut p, &sample(), 4, 6);
            let d = p.matrix_dwt2(b, 0, w).unwrap();
            let r = p.matrix_idwt2(d, w).unwrap();
            let got = p.matrix_book(r).unwrap().sheets[0].values().to_vec();
            for (a, want) in got.iter().zip(sample()) {
                assert!((a - want).abs() < 1e-10, "{}: {a} vs {want}", w.name());
            }
        }
    }

    #[test]
    fn odd_sizes_and_missing_values_are_refused() {
        let mut p = Project::new();
        let odd = book(&mut p, &[1.0; 15], 3, 5);
        assert!(p.matrix_dwt2(odd, 0, Wavelet::Haar).is_err());
        let mut v = sample();
        v[7] = f64::NAN;
        let holes = book(&mut p, &v, 4, 6);
        assert!(p.matrix_dwt2(holes, 0, Wavelet::Haar).is_err());
    }

    #[test]
    fn the_x_and_y_range_goes_to_the_quarters_and_back() {
        // A 4 x 6 matrix over X 10..24 and Y 100..150: each quarter covers the same range, and the
        // reconstruction gets it back.
        let mut p = Project::new();
        let mut s = MatrixSheet::new("M", 0, 4, 6);
        s.values_mut().copy_from_slice(&sample());
        (s.x_from, s.x_to, s.y_from, s.y_to) = (10.0, 24.0, 100.0, 150.0);
        let b = p.adopt_matrix_book("test", vec![s]);
        let d = p.matrix_dwt2(b, 0, Wavelet::Db(2)).unwrap();
        for q in &p.matrix_book(d).unwrap().sheets {
            assert_eq!((q.x_from, q.x_to, q.y_from, q.y_to), (10.0, 24.0, 100.0, 150.0), "{}", q.name);
        }
        let r = p.matrix_idwt2(d, Wavelet::Db(2)).unwrap();
        let back = &p.matrix_book(r).unwrap().sheets[0];
        assert_eq!((back.x_from, back.x_to, back.y_from, back.y_to), (10.0, 24.0, 100.0, 150.0));
    }

    #[test]
    fn a_range_that_is_not_finite_becomes_the_column_and_row_numbers() {
        // A project with such a range can be saved but not opened, so neither tool passes it on.
        let mut p = Project::new();
        let b = book(&mut p, &sample(), 4, 6);
        let s = p.matrix_sheet_mut(b, 0).unwrap();
        (s.x_from, s.y_to) = (f64::NAN, f64::INFINITY);
        let d = p.matrix_dwt2(b, 0, Wavelet::Haar).unwrap();
        for q in &p.matrix_book(d).unwrap().sheets {
            assert_eq!((q.x_from, q.x_to, q.y_from, q.y_to), (1.0, 3.0, 1.0, 2.0), "{}", q.name);
        }
        p.matrix_sheet_mut(d, 0).unwrap().x_to = f64::NAN;
        let r = p.matrix_idwt2(d, Wavelet::Haar).unwrap();
        let back = &p.matrix_book(r).unwrap().sheets[0];
        assert_eq!((back.x_from, back.x_to, back.y_from, back.y_to), (1.0, 6.0, 1.0, 2.0));
    }

    #[test]
    fn reconstruction_needs_the_four_sheets() {
        let mut p = Project::new();
        let b = book(&mut p, &sample(), 4, 6);
        assert!(p.matrix_idwt2(b, Wavelet::Haar).is_err());
    }
}

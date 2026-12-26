//! The options of Continuous Wavelet that are not in its coefficient sheet (`docs/spec/analysis-tools.md` 19.9):
//! Origin's "Use Pseudo-Frequency" (a Pseudo-Frequency column in the scale sheet, `Fa = Fc / (s Delta)`) and
//! "Coefficient Matrix" (a matrix book with one sheet per signal, rows = scales, columns = samples, and its image
//! plot). The coefficients are those of `argos_calc::cwt`, the same as the sheet's.
//!
//! The matrix has evenly spaced rows and columns. Its Y range runs from the first to the last scale (or the last
//! pseudo-frequency), so the rows are not placed at the exact values of an uneven scale list.

use argos_calc::cwt::{CwtWavelet, cwt, pseudo_frequency};

use crate::analysis::AnalysisError;
use crate::column::{ColumnData, Designation};
use crate::ids::{ColumnId, WindowId};
use crate::matrix::MatrixSheet;
use crate::project::Project;
use crate::template::FieldTemplate;

/// Which of the two outputs a Continuous Wavelet run also makes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CwtOutputs {
    /// Origin's Use Pseudo-Frequency: a column of pseudo-frequencies at the end of the scale column's sheet.
    pub pseudo_frequency: bool,
    /// Origin's Coefficient Matrix: a matrix book and a heat map of it.
    pub coefficient_matrix: bool,
}

impl CwtOutputs {
    pub fn any(self) -> bool {
        self.pseudo_frequency || self.coefficient_matrix
    }
}

/// The sheet that holds a column: the book and the 0-based sheet index.
fn home_of(p: &Project, column: ColumnId) -> Option<(WindowId, usize)> {
    p.workbooks()
        .find_map(|wb| wb.sheets.iter().position(|s| s.columns.iter().any(|c| c.id == column)).map(|i| (wb.id, i)))
}

/// The first and last finite X values of the sheet of `column` with their row numbers, when it has an X column.
fn x_span(p: &Project, column: ColumnId) -> Option<(usize, f64, usize, f64)> {
    let (wb, i) = home_of(p, column)?;
    let sheet = p.workbook(wb)?.sheets.get(i)?;
    let x = sheet.columns.iter().find(|c| c.designation == Designation::X)?.numeric()?;
    let first = x.iter().position(|v| v.is_finite())?;
    let last = x.iter().rposition(|v| v.is_finite())?;
    (last > first).then(|| (first, x[first], last, x[last]))
}

/// The sample period Delta: the mean X step of the sheet of `column` (the row number without an X column).
fn sample_period(p: &Project, column: ColumnId) -> Result<f64, AnalysisError> {
    match x_span(p, column) {
        None => Ok(1.0),
        Some((i0, x0, i1, x1)) => {
            let dt = ((x1 - x0) / (i1 - i0) as f64).abs();
            if dt.is_finite() && dt > 0.0 {
                Ok(dt)
            } else {
                Err(AnalysisError::BadOption("the X values have no step, so there is no sample period".into()))
            }
        }
    }
}

impl Project {
    /// Writes the outputs that `out` asks for. Returns the matrix book and its heat map when a matrix was made.
    /// The coefficients are computed again here from the signals and the scales of the run.
    pub fn cwt_extra_outputs(
        &mut self,
        signals: &[ColumnId],
        scales: ColumnId,
        wavelet: CwtWavelet,
        param: f64,
        out: CwtOutputs,
    ) -> Result<Option<(WindowId, WindowId)>, AnalysisError> {
        if !out.any() {
            return Ok(None);
        }
        let scale_column = self.column(scales).ok_or(AnalysisError::NoSuchColumn(scales))?;
        let all =
            scale_column.numeric().ok_or_else(|| AnalysisError::BadOption("the scales are not numbers".into()))?;
        let end = all.iter().rposition(|x| !x.is_nan()).map_or(0, |i| i + 1);
        let scale_values = all[..end].to_vec();
        let scale_rows = all.len();
        let first = *signals.first().ok_or(AnalysisError::NoColumns)?;
        let dt = sample_period(self, first)?;
        let pseudo = if out.pseudo_frequency {
            Some(
                pseudo_frequency(wavelet, param, &scale_values, dt)
                    .map_err(|e| AnalysisError::BadOption(e.to_string()))?,
            )
        } else {
            None
        };
        if let Some(pf) = pseudo.as_ref() {
            let mut column: Vec<f64> = pf.clone();
            column.resize(scale_rows, f64::NAN);
            let (wb, i) = home_of(self, scales).ok_or(AnalysisError::NoSuchColumn(scales))?;
            let id = self
                .add_column(wb, i, Designation::Y, ColumnData::numeric(column))
                .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
            if let Some(c) = self.column_mut(id) {
                c.long_name = "Pseudo-Frequency".to_string();
            }
        }
        if !out.coefficient_matrix {
            return Ok(None);
        }
        let rows = scale_values.len();
        let mut sheets = Vec::new();
        let mut names = Vec::new();
        for &signal in signals {
            let column = self.column(signal).ok_or(AnalysisError::NoSuchColumn(signal))?;
            let y = column.numeric().ok_or_else(|| AnalysisError::BadOption("a signal is not numbers".into()))?;
            if y.iter().any(|v| !v.is_finite()) {
                return Err(AnalysisError::BadOption(format!("column {} has missing values", column.short_name)));
            }
            let coefficients = cwt(y, &scale_values, wavelet, param)
                .map_err(|e| AnalysisError::BadOption(format!("column {}: {e}", column.short_name)))?;
            let cols = y.len();
            let mut sheet = MatrixSheet::new(column.short_name.clone(), 0, rows, cols);
            for (r, row) in coefficients.iter().enumerate() {
                sheet.values_mut()[r * cols..(r + 1) * cols].copy_from_slice(row);
            }
            // Columns: the samples' X values (or the row numbers); rows: the scales, or the pseudo-frequencies.
            let (x_from, x_to) = match x_span(self, signal) {
                Some((_, a, _, b)) => (a, b),
                None => (1.0, cols as f64),
            };
            let (y_from, y_to) = match pseudo.as_ref() {
                Some(pf) if out.pseudo_frequency => (pf[0], pf[rows - 1]),
                _ => (scale_values[0], scale_values[rows - 1]),
            };
            sheet.x_from = x_from;
            sheet.x_to = x_to;
            sheet.y_from = y_from;
            sheet.y_to = y_to;
            names.push(column.short_name.clone());
            sheets.push(sheet);
        }
        let label = format!("CWT coefficients of {}", names.join(", "));
        let book = self.adopt_matrix_book(&label, sheets);
        let graph =
            self.plot_matrix(FieldTemplate::HeatMap, book, 0).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
        Ok(Some((book, graph)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet of 32 samples at X = 0, 0.5, ... with the signal and a scale column (padded with missing values).
    fn sheet(p: &mut Project, scales: &[f64]) -> (ColumnId, ColumnId) {
        let book = p.add_workbook("cwt");
        let x: Vec<f64> = (0..32).map(|i| 0.5 * i as f64).collect();
        let y: Vec<f64> = (0..32).map(|i| (i as f64 * 0.4).sin() + 0.1 * i as f64).collect();
        let mut sc = scales.to_vec();
        sc.resize(32, f64::NAN);
        p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
        let signal = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let scale = p.add_column(book, 0, Designation::Y, ColumnData::numeric(sc)).unwrap();
        (signal, scale)
    }

    #[test]
    fn pseudo_frequency_is_centre_over_scale_times_step_and_fills_the_scale_sheet() {
        // Morlet wave number 5: Fc = 13/16 (OriginLab's page); the step of X is 0.5, so Fa = Fc / (floor(s) * 0.5).
        let mut p = Project::new();
        let (signal, scales) = sheet(&mut p, &[1.0, 2.0, 4.5]);
        let out = CwtOutputs { pseudo_frequency: true, coefficient_matrix: false };
        assert!(matches!(p.cwt_extra_outputs(&[signal], scales, CwtWavelet::Morlet, 5.0, out), Ok(None)));
        let book = p.workbooks().next().unwrap();
        let pf = book.sheets[0].columns.iter().find(|c| c.long_name == "Pseudo-Frequency").expect("the column");
        let v = pf.numeric().unwrap();
        assert_eq!(v.len(), 32);
        for (got, want) in v.iter().zip([1.625, 0.8125, 0.40625]) {
            assert!((got - want).abs() < 1e-12, "{got} vs {want}");
        }
        assert!(v[3..].iter().all(|x| x.is_nan()));
    }

    #[test]
    fn coefficient_matrix_has_scales_as_rows_and_the_sheet_coefficients_and_a_heat_map() {
        let mut p = Project::new();
        let (signal, scales) = sheet(&mut p, &[1.0, 2.0, 4.5]);
        let out = CwtOutputs { pseudo_frequency: false, coefficient_matrix: true };
        let (book, graph) = p.cwt_extra_outputs(&[signal], scales, CwtWavelet::Morlet, 5.0, out).unwrap().unwrap();
        let m = &p.matrix_book(book).unwrap().sheets[0];
        assert_eq!((m.rows, m.cols), (3, 32));
        let y: Vec<f64> = (0..32).map(|i| (i as f64 * 0.4).sin() + 0.1 * i as f64).collect();
        let want = cwt(&y, &[1.0, 2.0, 4.5], CwtWavelet::Morlet, 5.0).unwrap();
        for (r, row) in want.iter().enumerate() {
            for (c, v) in row.iter().enumerate() {
                assert!((m.value(r, c) - v).abs() < 1e-12);
            }
        }
        assert_eq!((m.x_from, m.x_to), (0.0, 15.5));
        assert_eq!((m.y_from, m.y_to), (1.0, 4.5));
        assert!(p.window(graph).is_some());
    }

    #[test]
    fn a_missing_value_in_the_signal_is_refused_for_the_matrix() {
        let mut p = Project::new();
        let (signal, scales) = sheet(&mut p, &[1.0, 2.0]);
        let book = p.workbooks().next().unwrap().id;
        let mut y = vec![0.0; 32];
        y[5] = f64::NAN;
        let id = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
        let out = CwtOutputs { pseudo_frequency: false, coefficient_matrix: true };
        assert!(p.cwt_extra_outputs(&[id], scales, CwtWavelet::Morlet, 5.0, out).is_err());
        assert!(p.cwt_extra_outputs(&[signal], scales, CwtWavelet::Morlet, 5.0, out).is_ok());
    }
}

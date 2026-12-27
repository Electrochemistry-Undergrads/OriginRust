//! The options of Continuous Wavelet that are not in its coefficient sheet (`docs/spec/analysis-tools.md` 19.9):
//! Origin's "Use Pseudo-Frequency" (a Pseudo-Frequency column at the end of the scale column's sheet,
//! `Fa = Fc / (s Delta)`) and "Coefficient Matrix" (a matrix book with one sheet per signal, rows = scales,
//! columns = samples, and a heat map of it). Both are made by the run itself, from the rows the run used
//! (`analysis/wavelet.rs`, `cwt_extras`), so they follow its row range, its blanks and its X column.

use crate::analysis::AnalysisError;
use crate::column::{ColumnData, Designation};
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;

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

impl Project {
    /// Adds the Pseudo-Frequency column (values per scale, missing below them) to the sheet of the scale column,
    /// as a Y column named Pseudo-Frequency.
    pub(crate) fn add_pseudo_frequency(&mut self, scales: ColumnId, values: Vec<f64>) -> Result<(), AnalysisError> {
        let (wb, i) = self
            .workbooks()
            .find_map(|wb| wb.sheets.iter().position(|s| s.column(scales).is_some()).map(|i| (wb.id, i)))
            .ok_or(AnalysisError::NoSuchColumn(scales))?;
        let len = self.column(scales).map_or(0, |c| c.len()).max(values.len());
        let mut column = values;
        column.resize(len, f64::NAN);
        let id = self
            .add_column(wb, i, Designation::Y, ColumnData::numeric(column))
            .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
        if let Some(c) = self.column_mut(id) {
            c.long_name = "Pseudo-Frequency".to_string();
        }
        Ok(())
    }

    /// The heat map of a coefficient matrix book (its first sheet).
    pub(crate) fn coefficient_heat_map(&mut self, book: WindowId) -> Result<WindowId, AnalysisError> {
        self.plot_matrix(crate::template::FieldTemplate::HeatMap, book, 0)
            .map_err(|e| AnalysisError::BadOption(e.to_string()))
    }
}

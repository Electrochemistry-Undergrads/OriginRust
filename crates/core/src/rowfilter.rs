//! The worksheet filter (Column > Filter): a condition in the column-formula language that hides the
//! rows for which it does not hold, without deleting them. Hidden rows stay in the data; the grid
//! does not show them, and plotting and analysis skip them when Ignore Hidden Rows is on. The
//! result is kept until the filter is applied again (Reapply Filter), so editing a cell does not
//! change the rows shown.

use crate::analysis::AnalysisError;
use crate::column::Column;
use crate::graph::Plot;
use crate::ids::{ColumnId, WindowId};
use crate::project::Project;
use crate::worksheet::Worksheet;
use argos_expr::{ColumnRef, Expr};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;

/// A filter on the rows of a worksheet.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct RowFilter {
    pub condition: String,
    /// False while the filter is switched off (Enable/Disable Filter): all rows show.
    pub enabled: bool,
    /// For each row of the sheet when the filter was applied: true when it passed. Rows beyond
    /// the end pass.
    pub keep: Vec<bool>,
}

impl RowFilter {
    pub fn passes(&self, row: usize) -> bool {
        !self.enabled || self.keep.get(row).copied().unwrap_or(true)
    }

    fn hides_rows(&self) -> bool {
        self.enabled && self.keep.iter().any(|keep| !keep)
    }
}

impl Worksheet {
    /// Whether the filter lets this row show (true without a filter).
    pub fn row_shown(&self, row: usize) -> bool {
        self.filter.as_ref().is_none_or(|f| f.passes(row))
    }

    fn analysis_filter(&self) -> Option<&RowFilter> {
        self.filter.as_ref().filter(|_| self.view.ignore_hidden_rows)
    }

    pub(crate) fn analysis_includes_row(&self, row: usize) -> bool {
        self.analysis_filter().is_none_or(|f| f.passes(row))
    }

    pub(crate) fn ignores_any_rows(&self) -> bool {
        self.analysis_filter().is_some_and(RowFilter::hides_rows)
    }

    /// The numbers of a column as analysis reads them. Masked cells and ignored rows use missing
    /// values in the original row positions. Borrowed when nothing is left out.
    pub fn values_of<'a>(&self, c: &'a Column) -> Option<Cow<'a, [f64]>> {
        let values = c.numeric_unmasked()?;
        let Some(f) = self.analysis_filter().filter(|f| f.hides_rows()) else {
            return Some(values);
        };
        let mut owned = values.into_owned();
        for (i, v) in owned.iter_mut().enumerate() {
            if !f.passes(i) {
                *v = f64::NAN;
            }
        }
        Some(Cow::Owned(owned))
    }

    /// [`Worksheet::values_of`] with the rows outside the column's data range (Set As Begin / Set As End, T87) also
    /// missing. Borrowed when the column has no range and nothing else is left out.
    pub fn values_in_range<'a>(&self, c: &'a Column) -> Option<Cow<'a, [f64]>> {
        let values = self.values_of(c)?;
        let Some(range) = c.data_range else { return Some(values) };
        let mut owned = values.into_owned();
        for (r, v) in owned.iter_mut().enumerate() {
            if !range.contains(r) {
                *v = f64::NAN;
            }
        }
        Some(Cow::Owned(owned))
    }

    /// The rows the grid shows among the first `rows`: all of them without an active filter.
    pub fn shown_rows(&self, rows: usize) -> Option<Vec<usize>> {
        let f = self.filter.as_ref().filter(|f| f.hides_rows())?;
        Some((0..rows).filter(|r| f.passes(*r)).collect())
    }

    /// The text of the Filter row (T92) under the column at `position`: the condition under the
    /// columns it reads with `col()` or `wcol()` (under the first column when it reads none),
    /// with "(OFF)" before it while the filter is disabled, as Origin writes it.
    pub fn filter_row_text(&self, position: usize) -> String {
        let Some(f) = &self.filter else { return String::new() };
        let reads: Vec<usize> = Expr::parse(&f.condition)
            .map(|e| e.columns().iter().filter_map(|r| self.position_read(r)).collect())
            .unwrap_or_default();
        if !(reads.contains(&position) || reads.is_empty() && position == 0) {
            return String::new();
        }
        let off = if f.enabled { "" } else { "(OFF)" };
        format!("{off}{}", f.condition)
    }

    /// The position of the column of this sheet that `col(...)` names, as a condition reads it.
    fn position_read(&self, r: &ColumnRef) -> Option<usize> {
        let cols = &self.columns;
        match r {
            ColumnRef::Short(name) => cols
                .iter()
                .position(|c| c.short_name.eq_ignore_ascii_case(name))
                .or_else(|| cols.iter().position(|c| c.long_name == *name)),
            ColumnRef::Long(name) => cols.iter().position(|c| c.long_name == *name),
            ColumnRef::Index(n) => n.checked_sub(1).filter(|i| *i < cols.len()),
            ColumnRef::Relative(_) | ColumnRef::Scoped { .. } => None,
        }
    }
}

impl Project {
    /// Active filters on source sheets that ignore hidden rows in plots. A row must pass all of them;
    /// repeated references to the same sheet share one filter. Masks are deliberately separate:
    /// the graph still draws a visible masked point in red.
    pub fn plot_row_filters(&self, plot: &Plot) -> Vec<&RowFilter> {
        let mut filters: Vec<&RowFilter> = Vec::new();
        for id in [
            Some(plot.y),
            plot.x,
            plot.y_error,
            plot.error.minus_column,
            plot.x_error,
            plot.y_base,
            plot.size_from,
            plot.color_from,
        ]
        .into_iter()
        .flatten()
        {
            if let Some(filter) = self.locate(id).and_then(|(_, s, _)| s.analysis_filter())
                && filter.hides_rows()
                && !filters.iter().any(|f| std::ptr::eq(*f, filter))
            {
                filters.push(filter);
            }
        }
        filters
    }

    /// The numbers of a Y column that a plot of it shows (before any row range of the plot): rows passing the
    /// sheet's plotting filter, and not masked while Hide Masked Points is on. Empty for a column without numbers.
    pub fn shown_values(&self, y: ColumnId) -> Vec<f64> {
        let Some(values) = self.numeric(y) else { return Vec::new() };
        let filter = self.locate(y).and_then(|(_, s, _)| s.analysis_filter()).filter(|f| f.hides_rows());
        let mask = self.column(y).and_then(|c| c.active_mask()).filter(|_| self.hide_masked);
        values
            .iter()
            .enumerate()
            .filter(|(r, _)| filter.is_none_or(|f| f.passes(*r)) && !mask.is_some_and(|m| m.contains(r)))
            .map(|(_, v)| *v)
            .collect()
    }

    /// The worksheet rows a pie of `plot` shows (T837, the same rules as the drawing): the rows of its range and
    /// of the column's Set As Begin / End that pass the filters of its sheets, hold a positive number, and are not
    /// masked while Hide Masked Points is on (the same mask rule as `plot_values`).
    pub fn pie_rows(&self, plot: &Plot) -> Vec<usize> {
        self.pie_rows_sliced(plot, None)
    }

    /// [`Project::pie_rows`] of a plot in a graph: also without the rows its Graph Slicer hides (`slicer` is
    /// [`crate::graph::Graph::slicer_filter_in`] of the plot).
    pub fn pie_rows_sliced(&self, plot: &Plot, slicer: Option<&RowFilter>) -> Vec<usize> {
        let Some(values) = self.numeric(plot.y) else { return Vec::new() };
        let (start, end) = crate::stack::row_range(plot, values.len());
        let column = self.column(plot.y);
        let (start, end) = column.and_then(|c| c.data_range).map_or((start, end), |r| r.clip(start, end));
        let (start, end) = (start.min(values.len()), end.min(values.len()));
        let mask = column.and_then(|c| c.active_mask()).filter(|_| self.hide_masked);
        let filters = self.plot_row_filters(plot);
        (start..end)
            .filter(|&r| {
                values[r].is_finite()
                    && values[r] > 0.0
                    && !mask.is_some_and(|m| m.contains(&r))
                    && filters.iter().copied().chain(slicer).all(|f| f.passes(r))
            })
            .collect()
    }

    /// The numbers a statistics plot of this layer's `plot` is made from: the rows of its row range (and of the
    /// column's Set As Begin / End) that pass the filters of its sheets and are not masked while Hide Masked
    /// Points is on.
    pub fn plot_values(&self, plot: &Plot) -> Vec<f64> {
        self.plot_values_sliced(plot, None)
    }

    /// [`Project::plot_values`] of a plot in a graph: also without the rows its Graph Slicer hides (`slicer` is
    /// [`crate::graph::Graph::slicer_filter_in`] of the plot).
    pub fn plot_values_sliced(&self, plot: &Plot, slicer: Option<&RowFilter>) -> Vec<f64> {
        let Some(values) = self.numeric(plot.y) else { return Vec::new() };
        let (start, end) = crate::stack::row_range(plot, values.len());
        let column = self.column(plot.y);
        let (start, end) = column.and_then(|c| c.data_range).map_or((start, end), |r| r.clip(start, end));
        let (start, end) = (start.min(values.len()), end.min(values.len()));
        let mask = column.and_then(|c| c.active_mask()).filter(|_| self.hide_masked);
        let filters = self.plot_row_filters(plot);
        (start..end)
            .filter(|&r| {
                filters.iter().copied().chain(slicer).all(|f| f.passes(r)) && !mask.is_some_and(|m| m.contains(&r))
            })
            .map(|r| values[r])
            .collect()
    }

    /// Sets the filter of a sheet to a condition and applies it. Returns the number of rows that
    /// pass. An existing filter keeps its enabled state turned on. A sheet that had no filter
    /// shows its Filter row from now on, as Origin does when a filter is added; changing a
    /// filter leaves the row as it is.
    pub fn set_row_filter(&mut self, book: WindowId, sheet: usize, condition: &str) -> Result<usize, AnalysisError> {
        let expr = Expr::parse(condition).map_err(|e| AnalysisError::Condition(e.to_string()))?;
        let ws = self.workbook(book).and_then(|b| b.sheets.get(sheet)).ok_or(AnalysisError::NoSuchSheet)?;
        let n = ws.row_count();
        let values =
            crate::formula::eval_on_sheet(&expr, ws, n).map_err(|e| AnalysisError::Condition(e.to_string()))?;
        let keep: Vec<bool> = values.iter().map(|v| *v != 0.0 && !v.is_nan()).collect();
        let kept = keep.iter().filter(|k| **k).count();
        let ws = &mut self.workbook_mut(book).expect("checked above").sheets[sheet];
        ws.view.filter_row |= ws.filter.is_none();
        ws.filter = Some(RowFilter { condition: condition.trim().to_string(), enabled: true, keep });
        Ok(kept)
    }

    /// Applies the sheet's filter condition again (after the data changed). Without a filter
    /// nothing happens.
    pub fn reapply_row_filter(&mut self, book: WindowId, sheet: usize) -> Result<(), AnalysisError> {
        let Some(f) = self.workbook(book).and_then(|b| b.sheets.get(sheet)).and_then(|s| s.filter.clone()) else {
            return Ok(());
        };
        self.set_row_filter(book, sheet, &f.condition)?;
        if !f.enabled
            && let Some(nf) = &mut self.workbook_mut(book).expect("exists").sheets[sheet].filter
        {
            nf.enabled = false;
        }
        Ok(())
    }

    /// Removes the filter of a sheet; all rows show again.
    pub fn remove_row_filter(&mut self, book: WindowId, sheet: usize) {
        if let Some(ws) = self.workbook_mut(book).and_then(|b| b.sheets.get_mut(sheet)) {
            ws.filter = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::{ColumnData, Designation};

    #[test]
    fn a_filter_hides_rows_without_deleting_them_and_analysis_skips_them() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 5.0, 2.0, 8.0])).unwrap();
        assert_eq!(p.set_row_filter(book, 0, "col(A) > 1.5").unwrap(), 3);
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.shown_rows(6), Some(vec![1, 2, 3, 4, 5]), "rows below the data show");
        assert_eq!(ws.column(a).unwrap().len(), 4, "nothing was deleted");
        let v = ws.values_of(ws.column(a).unwrap()).unwrap();
        assert!(v[0].is_nan() && v[1] == 5.0);
        // Disabled: every row shows again; reapply keeps it disabled.
        p.workbook_mut(book).unwrap().sheets[0].filter.as_mut().unwrap().enabled = false;
        p.reapply_row_filter(book, 0).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert!(ws.shown_rows(4).is_none() && !ws.filter.as_ref().unwrap().enabled);
        p.remove_row_filter(book, 0);
        assert!(p.workbook(book).unwrap().sheets[0].filter.is_none());
        assert!(p.set_row_filter(book, 0, "col(A) >").is_err());
    }

    #[test]
    fn the_filter_row_shows_with_a_new_filter_and_names_the_condition_under_the_columns_it_reads() {
        // T92, Origin 2016 (re-workspace/scratch/t92-corner ph, pj, r5-filtered.png).
        let mut p = Project::new();
        let book = p.add_workbook("");
        for _ in 0..3 {
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0])).unwrap();
        }
        let sheet = |p: &Project| p.workbook(book).unwrap().sheets[0].clone();
        assert!(!sheet(&p).view.filter_row);
        assert_eq!(sheet(&p).filter_row_text(0), "");
        p.set_row_filter(book, 0, "col(B) > 1").unwrap();
        let s = sheet(&p);
        assert!(s.view.filter_row, "a new filter shows the row");
        assert_eq!([0, 1, 2].map(|c| s.filter_row_text(c)), ["", "col(B) > 1", ""]);
        // Changing and reapplying a filter leave a hidden row hidden; so does removing it.
        p.workbook_mut(book).unwrap().sheets[0].view.filter_row = false;
        p.set_row_filter(book, 0, "col(C) > col(1)").unwrap();
        p.reapply_row_filter(book, 0).unwrap();
        assert!(!sheet(&p).view.filter_row);
        assert_eq!([0, 1, 2].map(|c| sheet(&p).filter_row_text(c)), ["col(C) > col(1)", "", "col(C) > col(1)"]);
        p.workbook_mut(book).unwrap().sheets[0].filter.as_mut().unwrap().enabled = false;
        assert_eq!(sheet(&p).filter_row_text(2), "(OFF)col(C) > col(1)");
        p.remove_row_filter(book, 0);
        assert!(!sheet(&p).view.filter_row && sheet(&p).filter_row_text(2).is_empty());
        // A condition that reads no column is shown under the first one.
        p.set_row_filter(book, 0, "i > 1").unwrap();
        assert_eq!([0, 1].map(|c| sheet(&p).filter_row_text(c)), ["i > 1", ""]);
    }

    #[test]
    fn comparisons_with_missing_values_are_false_as_in_origins_worksheet_query() {
        // T687 (re-workspace/scratch/t685 p6, p7): Origin 2016's wxt on A = 1, --, 3, 0, -1, 2 and B = 10..80 (two rows
        // longer); the rows each condition kept.
        let mut p = Project::new();
        let book = p.add_workbook("");
        let n = f64::NAN;
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, n, 3.0, 0.0, -1.0, 2.0])).unwrap();
        let b = (1..=8).map(|k| f64::from(k) * 10.0).collect();
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(b)).unwrap();
        let cases = [
            ("col(A) < 2", 3),
            ("col(A) >= 0", 4),
            ("col(B) > 15", 7),
            ("col(A) < 2 || col(B) > 15", 8),
            ("col(A) == 1/0", 3),
            ("col(B) > 15 && col(A) > -5", 4),
            ("col(B) > 15 || col(A) > 100", 7),
        ];
        for (condition, kept) in cases {
            assert_eq!(p.set_row_filter(book, 0, condition).unwrap(), kept, "{condition}");
        }
        // The query rule holds where a ?: branch may be text too (T692), and the Not missing preset hides the gap
        // and the rows past A's end.
        assert_eq!(p.set_row_filter(book, 0, "(col(B) > 25 ? col(A) : \"none\") < 2").unwrap(), 2);
        assert_eq!(p.set_row_filter(book, 0, "(col(B) > 25 ? col(A) : 0) < 2").unwrap(), 4);
        assert_eq!(p.set_row_filter(book, 0, "!isna(col(A))").unwrap(), 5);
    }

    #[test]
    fn a_plot_is_made_from_the_rows_of_its_range_that_the_filter_keeps() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric((1..=8).map(f64::from).collect())).unwrap();
        p.set_row_filter(book, 0, "col(A) != 4").unwrap();
        let graph = p.plot_columns(crate::template::Template::Histogram, &[y]).unwrap();
        let mut plot = p.graph(graph).unwrap().layers[0].plots[0].clone();
        assert_eq!(p.plot_values(&plot), [1.0, 2.0, 3.0, 5.0, 6.0, 7.0, 8.0]);
        plot.rows = Some((2, 6));
        assert_eq!(p.plot_values(&plot), [3.0, 5.0, 6.0]);
        plot.rows = Some((6, 99));
        assert_eq!(p.plot_values(&plot), [7.0, 8.0]);
    }

    #[test]
    fn the_above_average_condition_uses_mean() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0, 10.0])).unwrap();
        assert_eq!(p.set_row_filter(book, 0, "col(A) > mean(col(A))").unwrap(), 1);
    }

    #[test]
    fn data_can_include_hidden_rows_while_the_grid_keeps_filtering() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1000.0, 3.0, 4.0])).unwrap();
        p.set_row_filter(book, 0, "i != 2").unwrap();
        p.column_mut(y).unwrap().mask.insert(2);
        p.hide_masked = true;
        let sheet = p.workbook(book).unwrap().sheet();
        assert!(sheet.view.ignore_hidden_rows);
        assert_eq!(p.shown_values(y), [1.0, 4.0]);
        assert!(sheet.values_of(sheet.column(y).unwrap()).unwrap()[1].is_nan());

        p.workbook_mut(book).unwrap().sheet_mut().view.ignore_hidden_rows = false;
        let sheet = p.workbook(book).unwrap().sheet();
        assert_eq!(sheet.shown_rows(4), Some(vec![0, 2, 3]));
        assert!(sheet.analysis_includes_row(1));
        assert_eq!(p.shown_values(y), [1.0, 1000.0, 4.0]);
        let values = sheet.values_of(sheet.column(y).unwrap()).unwrap();
        assert_eq!(values[1], 1000.0);
        assert!(values[2].is_nan(), "masking is independent of the worksheet filter");
        let saved = serde_json::to_string(&sheet.view).unwrap();
        assert!(!serde_json::from_str::<crate::sheet_view::SheetView>(&saved).unwrap().ignore_hidden_rows);
        assert!(serde_json::from_str::<crate::sheet_view::SheetView>("{}").unwrap().ignore_hidden_rows);
    }

    #[test]
    fn plot_filters_intersect_source_sheets_and_deduplicate_shared_sources() {
        let mut p = Project::new();
        let a = p.add_workbook("first");
        let y = p.add_column(a, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let err = p.add_column(a, 0, Designation::YError, ColumnData::numeric(vec![0.1; 3])).unwrap();
        let b = p.add_workbook("second");
        let x = p.add_column(b, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let g = p.add_graph(crate::template::Template::Line);
        p.add_plot(g, 0, y).unwrap();
        let plot = &mut p.graph_mut(g).unwrap().layers[0].plots[0];
        plot.x = Some(x);
        plot.y_error = Some(err);
        p.set_row_filter(a, 0, "col(A) > 1").unwrap();
        p.set_row_filter(b, 0, "col(A) < 3").unwrap();
        let plot = p.graph(g).unwrap().layers[0].plots[0].clone();
        let filters = p.plot_row_filters(&plot);
        assert_eq!(filters.len(), 2, "Y and its error share one sheet filter");
        assert_eq!((0..4).map(|r| filters.iter().all(|f| f.passes(r))).collect::<Vec<_>>(), [false, true, false, true]);
        p.workbook_mut(a).unwrap().sheet_mut().view.ignore_hidden_rows = false;
        let filters = p.plot_row_filters(&plot);
        assert_eq!(filters.len(), 1);
        assert!(filters[0].passes(0), "the Y sheet opted in to using its hidden rows");
        assert!(!filters[0].passes(2), "the X sheet still filters its input");
        p.workbook_mut(a).unwrap().sheet_mut().view.ignore_hidden_rows = true;
        p.workbook_mut(b).unwrap().sheet_mut().filter.as_mut().unwrap().enabled = false;
        assert_eq!(p.plot_row_filters(&plot).len(), 1);
        p.column_mut(y).unwrap().mask.insert(1);
        assert!(p.plot_row_filters(&plot).iter().all(|f| f.passes(1)), "masks stay separate");
        p.remove_row_filter(a, 0);
        assert!(p.plot_row_filters(&plot).is_empty());
    }
}

//! A copy of a project with the data taken out (File > Save Project without Data... and
//! File > Duplicate Project without Data).
//!
//! The windows, names, column labels, units, designations, number formats, formulas and every
//! graph stay; the values go. What Origin's own items clear is undocumented for 2016, so this
//! follows the documented "clear all data, keep windows and operations" mode of Origin's
//! Clone Project (UNMEASURED Argos choice, see `docs/spec/project-file-format.md`).

use crate::column::{ColumnData, FormulaState};
use crate::project::{Project, Window};

impl Project {
    /// A copy without any cell value. The open project is not touched.
    ///
    /// Kept: windows and their places, names, column labels and designations, formulas, graphs
    /// (they plot the same, now empty, columns). Removed: every value (a column keeps its
    /// storage kind), masks, cell notes, cell formats, conditional formats, the row filter,
    /// analysis marks and links (they would recalculate data back), and the comparison source
    /// of a report sheet. Matrix sheets retain dimensions, coordinate maps, labels and identifiers;
    /// their numeric cells become missing values.
    pub fn without_data(&self) -> Project {
        let mut copy = self.clone();
        for w in &mut copy.windows {
            let Window::Workbook(book) = w else {
                if let Window::Matrix(book) = w {
                    for sheet in &mut book.sheets {
                        sheet.values_mut().fill(f64::NAN);
                    }
                }
                continue;
            };
            for sheet in &mut book.sheets {
                sheet.filter = None;
                sheet.cond_formats.clear();
                sheet.notes.clear();
                sheet.cell_formats = Default::default();
                sheet.comparison_source = None;
                for c in &mut sheet.columns {
                    c.data = match &c.data {
                        ColumnData::Numeric(_) => ColumnData::numeric(Vec::new()),
                        ColumnData::Text(_) => ColumnData::text(Vec::new()),
                        ColumnData::Mixed { .. } => ColumnData::mixed_numbers(Vec::new()),
                    };
                    c.mask.clear();
                    c.analysis = None;
                    c.fit_result = false;
                    c.params.clear();
                    c.formula_rows = None;
                    if c.formula_state == FormulaState::Pending {
                        c.formula_state = FormulaState::Current;
                    }
                }
            }
        }
        copy.analysis_links.clear();
        // The reports hold values (the results of the data that is taken out).
        copy.results_log.clear();
        copy
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::column::Designation;
    use crate::template::Template;

    fn sample() -> (Project, crate::ids::WindowId, crate::ids::ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("Data");
        let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![1.0, 2.0, 3.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![4.0, 5.0, 6.0])).unwrap();
        p.column_mut(y).unwrap().long_name = "Signal".into();
        p.column_mut(y).unwrap().units = "mV".into();
        p.column_mut(y).unwrap().mask.insert(1);
        p.column_mut(y).unwrap().formula = Some("col(A)*2".into());
        let t = p.add_column(book, 0, Designation::Y, ColumnData::text(vec!["a".into(), "b".into()])).unwrap();
        let _ = (x, t);
        p.add_graph(Template::Line);
        (p, book, y)
    }

    #[test]
    fn values_go_and_structure_stays() {
        let (p, book, y) = sample();
        let copy = p.without_data();
        let b = copy.workbook(book).unwrap();
        assert_eq!(b.sheets[0].columns.len(), 3);
        assert!(b.sheets[0].columns.iter().all(|c| c.is_empty()));
        let c = copy.column(y).unwrap();
        assert_eq!((c.long_name.as_str(), c.units.as_str()), ("Signal", "mV"));
        assert_eq!(c.formula.as_deref(), Some("col(A)*2"));
        assert!(c.mask.is_empty());
        assert!(matches!(b.sheets[0].columns[2].data, ColumnData::Text(_)));
        assert_eq!(copy.windows.len(), p.windows.len());
    }

    #[test]
    fn the_original_is_untouched() {
        let (p, _, y) = sample();
        let before = p.clone();
        let _ = p.without_data();
        assert_eq!(p, before);
        assert_eq!(p.column(y).unwrap().len(), 3);
    }

    fn add_matrix_fixture(p: &mut Project) -> crate::ids::WindowId {
        use crate::matrix::MatrixSheet;
        let mut first = MatrixSheet::from_values(
            "MapA",
            0,
            2,
            3,
            vec![11.0, 12.0, f64::NAN, 21.0, 22.0, 23.0],
            (-2.0, 5.0),
            (10.0, -10.0),
        )
        .unwrap();
        first.x.long_name = "Potential".into();
        first.x.units = "V".into();
        first.y.long_name = "Time".into();
        first.y.units = "s".into();
        first.z.long_name = "Current".into();
        first.z.units = "mA".into();
        first.z.comments = "Keep these coordinate labels".into();
        let second =
            MatrixSheet::from_values("MapB", 0, 3, 1, vec![-1.0, 0.0, f64::INFINITY], (2.0, 2.0), (4.0, 8.0)).unwrap();
        let empty = MatrixSheet::new("Empty", 0, 0, 4);
        let id = p.adopt_matrix_book("Keep matrix metadata", vec![first, second, empty]);
        p.matrix_book_mut(id).unwrap().active_sheet = 1;
        id
    }

    fn matrix_bits(p: &Project) -> Vec<Vec<u64>> {
        p.matrix_books().flat_map(|b| &b.sheets).map(|s| s.values().iter().map(|v| v.to_bits()).collect()).collect()
    }

    #[test]
    fn matrix_values_go_but_sheet_shapes_and_metadata_stay() {
        let (mut p, _, y) = sample();
        let id = add_matrix_fixture(&mut p);
        let metadata = serde_json::to_value(p.matrix_book(id).unwrap()).unwrap();
        let original = matrix_bits(&p);
        let copy = p.without_data();
        assert_eq!(
            matrix_bits(&p),
            original,
            "source numeric buffers, including missing/infinite cells, stay unchanged"
        );
        assert!(copy.column(y).unwrap().is_empty(), "the existing workbook clearing still applies");
        let book = copy.matrix_book(id).unwrap();
        assert_eq!(
            serde_json::to_value(book).unwrap(),
            metadata,
            "IDs, names, dimensions, ranges, labels and active sheet stay"
        );
        for sheet in &book.sheets {
            assert_eq!(sheet.values().len(), sheet.rows * sheet.cols);
            assert!(sheet.values().iter().all(|v| v.is_nan()), "{} still holds matrix data", sheet.name);
        }
    }

    #[test]
    fn matrix_only_projects_are_copied_without_numeric_values() {
        let mut p = Project::new();
        let id = add_matrix_fixture(&mut p);
        assert_eq!(p.workbooks().count(), 0);
        let copy = p.without_data();
        assert_eq!(copy.windows.len(), 1);
        assert_eq!(copy.matrix_book(id).unwrap().id, id);
        assert!(copy.matrix_books().flat_map(|b| &b.sheets).flat_map(|s| s.values()).all(|v| v.is_nan()));
    }

    #[test]
    fn matrix_source_buffers_are_independent_of_the_copy() {
        let mut p = Project::new();
        let id = add_matrix_fixture(&mut p);
        let original = matrix_bits(&p);
        let mut copy = p.without_data();
        copy.matrix_book_mut(id).unwrap().sheets[0].set_value(0, 0, 999.0).unwrap();
        assert_eq!(matrix_bits(&p), original, "editing a copied cell cannot change its source");
        assert_eq!(p.matrix_book(id).unwrap().sheets[0].value(0, 0), 11.0);
    }

    #[test]
    fn matrix_blank_sheets_keep_their_dimensions_and_identifiers() {
        let mut p = Project::new();
        let id = p.add_matrix_book("Already blank");
        let metadata = serde_json::to_value(p.matrix_book(id).unwrap()).unwrap();
        let before = matrix_bits(&p);
        let copy = p.without_data();
        assert_eq!(matrix_bits(&p), before);
        assert_eq!(matrix_bits(&copy), before);
        assert_eq!(serde_json::to_value(copy.matrix_book(id).unwrap()).unwrap(), metadata);
        assert_eq!(matrix_bits(&copy.without_data()), before, "clearing again leaves the blank matrix unchanged");
    }
}

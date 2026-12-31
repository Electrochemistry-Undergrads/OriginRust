//! Interpolate Z from XY (Analysis > Mathematics > XYZ, Origin's `interp2`, T789): the Z of the surface through
//! scattered X, Y, Z points, read at the places of two more columns, X and Y. The numbers come from
//! `argos_core::matrix_grid::interpolate_z`; `docs/spec/matrices.md`, section 5b.

use super::xyzarea::read;
use super::*;
use crate::matrix_grid::GridOptions;

const TOOL: &str = "Interpolate Z from XY";

/// The result column: its units, its comment and its values, one per row of the places' X column.
pub(super) struct Made {
    pub units: String,
    pub comments: String,
    pub data: Vec<f64>,
}

/// The five columns are the points' X, Y and Z, then the places' X and Y. Rows with a missing X, Y or Z of the
/// points are left out; a missing or non-finite place gives an empty cell in its row, so the rows stay aligned.
pub(super) fn run(
    options: &GridOptions,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Made, AnalysisError> {
    let [xk, yk, zk, xn, yn] = columns else {
        return Err(AnalysisError::BadOption(
            "Interpolate Z from XY needs five columns: X, Y and Z of the points, then X and Y of the places".into(),
        ));
    };
    if xk == yk || xk == zk || yk == zk {
        return Err(AnalysisError::BadOption("choose three different columns for the points' X, Y and Z".into()));
    }
    if xn == yn {
        return Err(AnalysisError::BadOption("choose two different columns for the places' X and Y".into()));
    }
    let (_, _, x) = read(sheet, *xk, rows, TOOL)?;
    let (_, _, y) = read(sheet, *yk, rows, TOOL)?;
    let (zn, zu, z) = read(sheet, *zk, rows, TOOL)?;
    let (_, _, px) = read(sheet, *xn, rows, TOOL)?;
    let (_, _, py) = read(sheet, *yn, rows, TOOL)?;
    let data = crate::matrix_grid::interpolate_z([&x, &y, &z], [&px, &py], options)
        .map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    let comments = format!("{} interp2 of {zn}", options.method.label());
    Ok(Made { units: zu, comments, data })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::matrix_grid::GridMethod;

    /// A 4 x 4 grid of points on the plane z = 2x + 3y + 1, with Z replaced by `z` (NaN where missing), then the
    /// places, padded with NaN to the length of the grid. Columns: X, Y, Z of the points, X and Y of the places.
    fn project(z: Option<Vec<f64>>, places: (Vec<f64>, Vec<f64>)) -> (Project, WindowId, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("t");
        let (mut x, mut y, mut plane) = (Vec::new(), Vec::new(), Vec::new());
        for i in 0..4 {
            for j in 0..4 {
                let (a, b) = (i as f64, j as f64);
                x.push(a);
                y.push(b);
                plane.push(2.0 * a + 3.0 * b + 1.0);
            }
        }
        let pad = |mut v: Vec<f64>| {
            v.resize(16, f64::NAN);
            v
        };
        let data = [x, y, z.unwrap_or(plane), pad(places.0), pad(places.1)];
        let designations = [Designation::X, Designation::Y, Designation::Z, Designation::X, Designation::Y];
        let ids = data
            .into_iter()
            .zip(designations)
            .map(|(v, d)| p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap())
            .collect();
        (p, book, ids)
    }

    fn tps() -> GridOptions {
        GridOptions { method: GridMethod::ThinPlateSpline, tps_smoothing: 0.0, ..GridOptions::default() }
    }

    fn result(p: &Project, book: WindowId) -> Vec<f64> {
        let ws = &p.workbook(book).unwrap().sheets[0];
        let col = ws.columns.iter().find(|c| c.long_name == "InterpolatedZ1").expect("the result column");
        col.numeric().unwrap().to_vec()
    }

    #[test]
    fn a_plane_is_reproduced_at_new_places_and_at_a_data_point() {
        // (0.5, 0.5) gives 3.5; (2, 1) is a data point with Z = 2 * 2 + 3 + 1 = 8; (3, 0) gives 7.
        let (mut p, book, ids) = project(None, (vec![0.5, 2.0, 3.0], vec![0.5, 1.0, 0.0]));
        let request = Request { columns: ids.clone(), rows: RowRange::All, tool: Tool::InterpolateZ(tps()) };
        p.analyze(&request).unwrap();
        let z = result(&p, book);
        assert_eq!(z.len(), 16);
        for (got, want) in z.iter().zip([3.5, 8.0, 7.0]) {
            assert!((got - want).abs() < 1e-9, "{z:?}");
        }
        // The new column goes to the end of the sheet, as XYZ Trace Interpolation does.
        let ws = &p.workbook(book).unwrap().sheets[0];
        let last = ws.columns.last().unwrap();
        assert_eq!(last.long_name, "InterpolatedZ1");
        assert_eq!(last.designation, Designation::Z);
    }

    #[test]
    fn the_new_column_is_last_when_a_column_follows_the_places_y() {
        // A sixth column (a note, here numeric) after the places' Y: the result still goes to the end of the sheet.
        let (mut p, book, ids) = project(None, (vec![0.5, 2.0], vec![0.5, 1.0]));
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![9.0; 16])).unwrap();
        let request = Request { columns: ids.clone(), rows: RowRange::All, tool: Tool::InterpolateZ(tps()) };
        p.analyze(&request).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        assert_eq!(ws.columns.len(), 7);
        assert_eq!(ws.columns[4].id, ids[4]);
        assert_eq!(ws.columns[5].numeric().unwrap()[0], 9.0);
        assert_eq!(ws.columns[6].long_name, "InterpolatedZ1");
        assert!((result(&p, book)[0] - 3.5).abs() < 1e-9);
    }

    #[test]
    fn rows_stay_aligned_when_a_place_is_missing_and_a_point_is_left_out() {
        // Row 5 of the points loses its Z, so it is not used; row 1 of the places has no X, so its cell is empty.
        let mut z: Vec<f64> = (0..4).flat_map(|i| (0..4).map(move |j| (2 * i + 3 * j + 1) as f64)).collect();
        z[5] = f64::NAN;
        let (mut p, book, ids) = project(Some(z), (vec![0.5, f64::NAN, 3.0], vec![0.5, 1.0, 0.0]));
        let request = Request { columns: ids, rows: RowRange::All, tool: Tool::InterpolateZ(tps()) };
        p.analyze(&request).unwrap();
        let z = result(&p, book);
        assert!(z[1].is_nan(), "{z:?}");
        assert!((z[0] - 3.5).abs() < 1e-6 && (z[2] - 7.0).abs() < 1e-6, "{z:?}");
    }

    #[test]
    fn too_few_points_automatic_and_repeated_columns_are_refused() {
        // Only two points have a Z: a thin plate spline needs three.
        let mut z = vec![f64::NAN; 16];
        z[0] = 1.0;
        z[1] = 2.0;
        let (mut p, _book, ids) = project(Some(z), (vec![0.5], vec![0.5]));
        let request = Request { columns: ids.clone(), rows: RowRange::All, tool: Tool::InterpolateZ(tps()) };
        let err = p.analyze(&request).unwrap_err().to_string();
        assert!(err.contains("usable points") && err.contains("at least 3"), "{err}");

        let (mut p, _book, ids) = project(None, (vec![0.5], vec![0.5]));
        let auto = Tool::InterpolateZ(GridOptions::default());
        let err = p.analyze(&Request { columns: ids.clone(), rows: RowRange::All, tool: auto }).unwrap_err();
        assert!(err.to_string().contains("cannot be read between the points"), "{err}");

        let same_point_column = vec![ids[0], ids[0], ids[2], ids[3], ids[4]];
        let request = Request { columns: same_point_column, rows: RowRange::All, tool: Tool::InterpolateZ(tps()) };
        assert!(matches!(p.analyze(&request), Err(AnalysisError::BadOption(_))));
        let request = Request { columns: ids[..4].to_vec(), rows: RowRange::All, tool: Tool::InterpolateZ(tps()) };
        assert!(matches!(p.analyze(&request), Err(AnalysisError::BadOption(_))));
    }

    #[test]
    fn the_result_can_go_to_a_new_sheet() {
        let (mut p, book, ids) = project(None, (vec![0.5, 2.0], vec![0.5, 1.0]));
        let request = Request { columns: ids, rows: RowRange::All, tool: Tool::InterpolateZ(tps()) };
        let r = p.analyze_to(&request, &OutputTarget::NewSheet).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns.len(), 1);
        assert!((ws.columns[0].numeric().unwrap()[0] - 3.5).abs() < 1e-9);
    }
}

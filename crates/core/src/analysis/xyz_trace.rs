//! XYZ Trace Interpolation (Analysis > Mathematics > XYZ, Origin's `interpxyz`): three columns resampled at
//! evenly spaced points along the path through them in space. The numbers come from
//! `argos_calc::trace_interp_xyz`; `docs/spec/analysis-tools.md`, section 16.1.

use super::xyzarea::read;
use super::*;

/// The method as Origin words it in the comment of a trace interpolation (T326).
pub(super) fn method_word(method: TraceMethod) -> &'static str {
    match method {
        TraceMethod::Linear => "Linear",
        TraceMethod::CubicSpline => "Spline",
        TraceMethod::CubicBSpline => "B-Spline",
    }
}

/// Refuses a number of points no trace can have.
pub(super) fn check_points(points: usize) -> Result<(), AnalysisError> {
    if points < 2 {
        return Err(AnalysisError::BadOption(format!("{points} points are too few, a trace needs at least 2")));
    }
    if points > MAX_TRACE_POINTS {
        return Err(AnalysisError::BadOption(format!("{points} points are too many, the most is {MAX_TRACE_POINTS}")));
    }
    Ok(())
}

/// The three result columns: their designations, names, units, comments and values.
pub(super) fn run(
    spec: &TraceInterpSpec,
    sheet: &Worksheet,
    columns: &[ColumnId],
    rows: RowRange,
) -> Result<Vec<(Designation, SheetColumn)>, AnalysisError> {
    check_points(spec.points)?;
    let [xi, yi, zi] = columns else {
        return Err(AnalysisError::BadOption("XYZ Trace Interpolation needs three columns: X, Y and Z".into()));
    };
    if xi == yi || xi == zi || yi == zi {
        return Err(AnalysisError::BadOption("choose three different columns for X, Y and Z".into()));
    }
    const TOOL: &str = "XYZ Trace Interpolation";
    let (_, xu, x) = read(sheet, *xi, rows, TOOL)?;
    let (_, yu, y) = read(sheet, *yi, rows, TOOL)?;
    let (zn, zu, z) = read(sheet, *zi, rows, TOOL)?;
    let (x, y, z) = calc::trace_interp_xyz(&x, &y, &z, spec.method, spec.points).ok_or_else(|| {
        let need = if spec.method == TraceMethod::CubicBSpline { 4 } else { 2 };
        AnalysisError::BadOption(format!("{zn} needs at least {need} different points with numbers in X, Y and Z"))
    })?;
    let n = next_label_index(sheet, "InterpolatedX");
    let comment = format!("{} trace interp of {zn}", method_word(spec.method));
    let column = |designation: Designation, axis: &str, units: String, comments: String, data: Vec<f64>| {
        let long_name = format!("Interpolated{axis}{n}");
        (designation, SheetColumn { designation, long_name, units, comments, data: ColumnData::numeric(data) })
    };
    Ok(vec![
        column(Designation::X, "X", xu, String::new(), x),
        column(Designation::Y, "Y", yu, String::new(), y),
        column(Designation::Z, "Z", zu, comment, z),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project(z: Vec<f64>) -> (Project, WindowId, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("t");
        let ids = [vec![0.0, 1.0, 2.0, 3.0], vec![0.0, 2.0, 4.0, 6.0], z]
            .into_iter()
            .zip([Designation::X, Designation::Y, Designation::Z])
            .map(|(v, d)| p.add_column(book, 0, d, ColumnData::numeric(v)).unwrap())
            .collect();
        (p, book, ids)
    }

    #[test]
    fn three_columns_go_to_the_end_of_the_sheet_or_a_new_one() {
        let (mut p, book, ids) = project(vec![1.0, 1.0, 1.0, 1.0]);
        let tool = Tool::XyzTraceInterp(TraceInterpSpec { method: TraceMethod::Linear, points: 7 });
        let request = Request { columns: ids.clone(), rows: RowRange::All, tool };
        p.analyze(&request).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[0];
        let added = &ws.columns[ws.columns.len() - 3..];
        let names: Vec<&str> = added.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(names, ["InterpolatedX1", "InterpolatedY1", "InterpolatedZ1"]);
        let designations: Vec<Designation> = added.iter().map(|c| c.designation).collect();
        assert_eq!(designations, [Designation::X, Designation::Y, Designation::Z]);
        for (k, v) in added[0].numeric().unwrap().iter().enumerate() {
            assert!((v - 0.5 * k as f64).abs() < 1e-12, "{v}");
        }
        let r = p.analyze_to(&request, &OutputTarget::NewSheet).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns.len(), 3);
        let two = Request { columns: ids[..2].to_vec(), ..request };
        assert!(matches!(p.analyze(&two), Err(AnalysisError::BadOption(_))));
    }
}

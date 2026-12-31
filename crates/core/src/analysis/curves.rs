//! The curve mathematics tools of `Project::analyze`: Average/Merge Multiple Curves, Intersect and Polygon
//! Area. The numerics are in `argos_calc::curves`; this module reads the chosen curves and writes the
//! result sheets. The rules are in `docs/spec/analysis-curve-math.md`; the defaults, output names and
//! Polygon Area were measured in Origin (section 4).

use super::*;
use argos_calc::{AverageOptions, MeetKind, MergeSort};

/// What [`Tool::AverageCurves`] does: the mean of all chosen curves on a common X, or all their points
/// joined into one curve. The extra columns are Origin's (Std Dev, Std Err, N, Minimum, Maximum, SD times 2
/// and 3), all off by default as in Origin.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct AverageSpec {
    pub options: AverageOptions,
    /// Add the sample standard deviation as an error column of the mean.
    pub sd: bool,
    /// Add the number of curves that contributed at each X.
    pub count: bool,
    /// Add the standard error of the mean.
    #[serde(default)]
    pub se: bool,
    /// Add the smallest and the largest value of the curves.
    #[serde(default)]
    pub min: bool,
    #[serde(default)]
    pub max: bool,
    /// Add two and three standard deviations (Origin's SD times 2 and SD times 3).
    #[serde(default)]
    pub sd2: bool,
    #[serde(default)]
    pub sd3: bool,
    /// Origin's Method Merge with its Sort X: join the points instead of averaging; the options and the
    /// extra columns of the average are then not used.
    #[serde(default)]
    pub merge: Option<MergeSort>,
}

/// What [`Tool::Intersect`] does: the points where the two chosen curves meet.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct IntersectSpec {
    /// Also list the points where the curves touch without crossing.
    pub include_touching: bool,
}

/// Output of one of these tools; `analyze` places it.
pub(super) struct Output {
    pub table: Option<ResultTable>,
    pub on_sheet: Vec<SheetColumn>,
    pub notes: Vec<String>,
}

fn numeric(designation: Designation, name: &str, units: &str, comments: String, data: Vec<f64>) -> SheetColumn {
    SheetColumn {
        designation,
        long_name: name.to_string(),
        units: units.to_string(),
        comments,
        data: ColumnData::numeric(data),
    }
}

pub(super) fn run(tool: &Tool, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    match tool {
        Tool::AverageCurves(spec) => average(spec, inputs),
        Tool::Intersect(spec) => intersect(spec, inputs),
        Tool::PolygonArea => polygon_area(inputs),
        _ => unreachable!("only the curve mathematics tools come here"),
    }
}

fn names(inputs: &[Input<'_>]) -> String {
    inputs.iter().map(|i| i.short.as_str()).collect::<Vec<_>>().join(", ")
}

/// The unit every input has, or "" when they differ.
fn shared_unit<'a>(mut units: impl Iterator<Item = &'a str>) -> String {
    let first = units.next().unwrap_or("");
    if units.all(|u| u == first) { first.to_string() } else { String::new() }
}

fn average(spec: &AverageSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    if inputs.len() < 2 {
        return Err(AnalysisError::BadOption(
            "Average/Merge Multiple Curves needs at least two curves; choose two or more columns".into(),
        ));
    }
    let curves: Vec<(&[f64], &[f64])> = inputs.iter().map(|i| (i.xs(), i.ys())).collect();
    let first = &inputs[0];
    if let Some(sort) = spec.merge {
        let (x, y) = calc::merge_curves(&curves, sort).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
        let points = x.len();
        // The joined curves may disagree on units; then the column has none (OriginLab's avecurves page).
        let x_units = shared_unit(inputs.iter().map(|i| i.x_units.as_str()));
        let y_units = shared_unit(inputs.iter().map(|i| i.units.as_str()));
        let on_sheet = vec![
            numeric(Designation::X, "Merged X", &x_units, String::new(), x),
            numeric(Designation::Y, "Merged Y", &y_units, format!("Merge of {}", names(inputs)), y),
        ];
        let notes = vec![format!("{} curves merged into {points} points", inputs.len())];
        return Ok(Output { table: None, on_sheet, notes });
    }
    // Refused here: the result columns of a mistyped number would not fit in memory.
    if let calc::CommonX::Evenly(n) | calc::CommonX::Trace(Some(n)) = spec.options.x
        && n > MAX_TRACE_POINTS
    {
        return Err(AnalysisError::BadOption(format!("{n} points are too many, the most is {MAX_TRACE_POINTS}")));
    }
    let r = calc::average_curves(&curves, &spec.options).map_err(|e| AnalysisError::BadOption(e.to_string()))?;
    // Origin's names and comment (measured).
    let comment = format!("Average of {}", names(inputs));
    let points = r.x.len();
    let se: Vec<f64> = r.sd.iter().zip(&r.n).map(|(s, &n)| s / (n as f64).sqrt()).collect();
    let times = |k: f64| r.sd.iter().map(|s| k * s).collect::<Vec<_>>();
    let (sd2, sd3) = (times(2.0), times(3.0));
    let mut on_sheet = vec![
        numeric(Designation::X, "Averaged X", &first.x_units, String::new(), r.x),
        numeric(Designation::Y, "Averaged Y", &first.units, comment, r.mean),
    ];
    if spec.sd {
        on_sheet.push(numeric(Designation::YError, "Standard Deviation", &first.units, String::new(), r.sd));
    }
    if spec.se {
        on_sheet.push(numeric(Designation::Y, "Standard Error", &first.units, String::new(), se));
    }
    if spec.count {
        on_sheet.push(numeric(Designation::Y, "Count", "", String::new(), r.n.iter().map(|&n| n as f64).collect()));
    }
    if spec.min {
        on_sheet.push(numeric(Designation::Y, "Minimum", &first.units, String::new(), r.min));
    }
    if spec.max {
        on_sheet.push(numeric(Designation::Y, "Maximum", &first.units, String::new(), r.max));
    }
    for (wanted, name, data) in [(spec.sd2, "SD times 2", sd2), (spec.sd3, "SD times 3", sd3)] {
        if wanted {
            on_sheet.push(numeric(Designation::Y, name, &first.units, String::new(), data));
        }
    }
    let mut notes = vec![format!("{} curves averaged at {points} X values", inputs.len())];
    if matches!(spec.options.x, calc::CommonX::Trace(_)) {
        notes.extend(inputs.iter().filter_map(moved_ends));
    }
    Ok(Output { table: None, on_sheet, notes })
}

/// A note when Follow Curve Trace does not start or end where the curve does: trace interpolation first
/// makes one point of neighbours with the same X or the same Y, so a flat start or end is cut short.
fn moved_ends(input: &Input<'_>) -> Option<String> {
    let (x, y) = (input.xs(), input.ys());
    let raw: Vec<(f64, f64)> =
        x.iter().zip(y).map(|(&a, &b)| (a, b)).filter(|p| p.0.is_finite() && p.1.is_finite()).collect();
    let used = calc::trace_points(x, y);
    let span = |get: fn(&(f64, f64)) -> f64| {
        let (lo, hi) = raw.iter().map(get).fold((f64::INFINITY, f64::NEG_INFINITY), |a, v| (a.0.min(v), a.1.max(v)));
        // trace interpolation's own tolerance, so that the rounding of a mean is not a move
        1e-8 * (hi - lo)
    };
    let (tx, ty) = (span(|p| p.0), span(|p| p.1));
    let moved = |a: &(f64, f64), b: &(f64, f64)| (a.0 - b.0).abs() > tx || (a.1 - b.1).abs() > ty;
    let ends = match (moved(raw.first()?, used.first()?), moved(raw.last()?, used.last()?)) {
        (false, false) => return None,
        (true, false) => "start",
        (false, true) => "end",
        (true, true) => "start and end",
    };
    Some(format!(
        "{}: the {ends} of the curve moved, because neighbouring points with the same X or the same Y are \
         replaced by one point (their mean) before the curve is traced",
        input.short
    ))
}

fn intersect(spec: &IntersectSpec, inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    let [a, b] = inputs else {
        return Err(AnalysisError::BadOption(format!(
            "Intersect needs exactly two curves, not {}; choose two columns",
            inputs.len()
        )));
    };
    let found = calc::intersections(a.xs(), a.ys(), b.xs(), b.ys(), spec.include_touching);
    let comment = format!("{} and {}", a.short, b.short);
    let mut on_sheet = vec![
        numeric(Designation::X, "Intersection X1", &a.x_units, comment.clone(), found.iter().map(|h| h.x).collect()),
        numeric(Designation::Y, "Intersection Y1", &a.units, comment.clone(), found.iter().map(|h| h.y).collect()),
    ];
    if spec.include_touching {
        let kinds = found
            .iter()
            .map(|h| match h.kind {
                MeetKind::Crossing => "Crossing".to_string(),
                MeetKind::Touching => "Touching".to_string(),
            })
            .collect();
        on_sheet.push(SheetColumn {
            designation: Designation::Label,
            long_name: "Type".to_string(),
            units: String::new(),
            comments: comment,
            data: ColumnData::text(kinds),
        });
    }
    let notes = vec![match found.len() {
        0 => format!("{} and {} do not meet", a.short, b.short),
        1 => format!("{} and {} meet at 1 point", a.short, b.short),
        n => format!("{} and {} meet at {n} points", a.short, b.short),
    }];
    Ok(Output { table: None, on_sheet, notes })
}

fn polygon_area(inputs: &[Input<'_>]) -> Result<Output, AnalysisError> {
    let mut t = ResultTable::new(&[
        "Area",
        "Signed area",
        "Centroid X",
        "Centroid Y",
        "Perimeter",
        "Self-intersecting",
        "Points",
    ]);
    let mut notes = Vec::new();
    for inp in inputs {
        let p = calc::polygon_area(inp.xs(), inp.ys())
            .ok_or_else(|| AnalysisError::BadOption(format!("column {} has no point with numbers", inp.short)))?;
        let area_unit = unit_product(&inp.units, &inp.x_units);
        let (cx, cy) = p.centroid.unwrap_or((f64::NAN, f64::NAN));
        t.push_row(
            inp.label.clone(),
            vec![p.area, p.signed_area, cx, cy, p.perimeter, f64::from(u8::from(p.self_intersecting)), p.points as f64],
            vec![
                area_unit.clone(),
                area_unit,
                inp.x_units.clone(),
                inp.units.clone(),
                inp.x_units.clone(),
                String::new(),
                String::new(),
            ],
        );
        if p.self_intersecting {
            notes.push(format!(
                "{} crosses itself: its signed area counts the parts that run the other way as negative, so \
                 the area is not the total enclosed",
                inp.short
            ));
        }
    }
    Ok(Output { table: Some(t), on_sheet: Vec::new(), notes })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Row by row for scans that share an X column (Origin's Same as Source X), with the standard
    /// deviation and count columns.
    fn rows() -> AverageSpec {
        let options = argos_calc::AverageOptions {
            x: argos_calc::CommonX::Points,
            range: argos_calc::XRange::Intersection,
            method: argos_calc::AverageMethod::Linear,
            ..argos_calc::AverageOptions::default()
        };
        AverageSpec { options, sd: true, count: true, ..AverageSpec::default() }
    }

    #[test]
    fn a_saved_average_without_the_new_settings_reads_with_the_old_ones() {
        let old = r#"{"options":{"x":"Auto","range":"Full","method":"Linear"},"sd":true,"count":false}"#;
        let spec: AverageSpec = serde_json::from_str(old).unwrap();
        assert_eq!(spec, AverageSpec { sd: true, ..AverageSpec::default() });
    }

    #[test]
    fn merge_and_sd_multiples_write_their_columns() {
        let (mut p, book, ys) = scans();
        let merge = AverageSpec { merge: Some(MergeSort::Descending), ..AverageSpec::default() };
        let r = p.analyze(&req(&ys, Tool::AverageCurves(merge))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert!(ws.name.starts_with("MergeResult"), "{}", ws.name);
        let x = ws.columns[0].numeric().unwrap().to_vec();
        assert_eq!(ws.columns[1].long_name, "Merged Y");
        assert!(x.windows(2).all(|w| w[0] >= w[1]), "{x:?}");
        let spec = AverageSpec { sd: true, sd2: true, sd3: true, ..rows() };
        let r = p.analyze(&req(&ys, Tool::AverageCurves(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let column = |name: &str| ws.columns.iter().find(|c| c.long_name == name).unwrap().numeric().unwrap().to_vec();
        let sd = column("Standard Deviation");
        for (k, name) in [(2.0, "SD times 2"), (3.0, "SD times 3")] {
            assert!(column(name).iter().zip(&sd).all(|(a, b)| *a == k * b || (a.is_nan() && b.is_nan())));
        }
    }

    #[test]
    fn merged_columns_keep_a_unit_only_when_every_input_has_it() {
        let (mut p, book, ys) = scans();
        p.column_mut(ys[1]).unwrap().units = "mA".into();
        p.column_mut(ys[0]).unwrap().units = "mA".into();
        let merge = AverageSpec { merge: Some(MergeSort::Ascending), ..AverageSpec::default() };
        let r = p.analyze(&req(&ys, Tool::AverageCurves(merge))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[1].units, "mA");
        p.column_mut(ys[1]).unwrap().units = "V".into();
        let r = p.analyze(&req(&ys, Tool::AverageCurves(merge))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[1].units, "", "{:?}", ws.columns[1].units);
    }

    #[test]
    fn same_x_of_curves_with_their_own_x_keeps_every_x_value() {
        // Origin's Same as Source X with curves of different X: every X value of every curve is kept
        // (T729 measured it for 0..4 and 0.5..4.5, ten X values from 0 to 4.5).
        let mut p = Project::new();
        let book = p.add_workbook("");
        let mut column =
            |designation, data: Vec<f64>| p.add_column(book, 0, designation, ColumnData::numeric(data)).unwrap();
        column(Designation::X, vec![0.0, 1.0, 2.0, 3.0, 4.0]);
        let a = column(Designation::Y, vec![0.0, 1.0, 2.0, 3.0, 4.0]);
        column(Designation::X, vec![0.5, 1.5, 2.5, 3.5, 4.5]);
        let b = column(Designation::Y, vec![1.0, 2.0, 3.0, 4.0, 5.0]);
        let spec = AverageSpec { options: rows().options, ..AverageSpec::default() };
        let r = p.analyze(&req(&[a, b], Tool::AverageCurves(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let x = ws.columns[0].numeric().unwrap().to_vec();
        assert_eq!(x, vec![0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 3.0, 3.5, 4.0, 4.5]);
    }

    #[test]
    fn follow_curve_trace_says_when_a_flat_start_or_end_is_cut_short() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let mut column = |designation, data: [f64; 6]| {
            p.add_column(book, 0, designation, ColumnData::numeric(data.to_vec())).unwrap()
        };
        column(Designation::X, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        let flat_start = column(Designation::Y, [0.0, 0.0, 0.0, 1.0, 2.0, 3.0]);
        let flat_end = column(Designation::Y, [0.0, 1.0, 2.0, 3.0, 3.0, 3.0]);
        let ramp = column(Designation::Y, [0.0, 1.0, 2.0, 3.0, 4.0, 5.0]);
        let trace = |x| AverageSpec {
            options: argos_calc::AverageOptions { x, ..Default::default() },
            ..AverageSpec::default()
        };
        let spec = trace(argos_calc::CommonX::Trace(Some(5)));
        let r = p.analyze(&req(&[flat_start, flat_end, ramp], Tool::AverageCurves(spec))).unwrap();
        assert_eq!(r.notes.len(), 3, "{:?}", r.notes);
        assert!(r.notes[1].starts_with("B: the start of"), "{:?}", r.notes);
        assert!(r.notes[2].starts_with("C: the end of"), "{:?}", r.notes);
        // Averaged over X nothing is merged, so there is nothing to say.
        let spec = trace(argos_calc::CommonX::Auto);
        assert_eq!(p.analyze(&req(&[flat_start, ramp], Tool::AverageCurves(spec))).unwrap().notes.len(), 1);
    }

    #[test]
    fn a_number_of_points_beyond_the_limit_is_refused() {
        let (mut p, _, ys) = scans();
        for x in [argos_calc::CommonX::Evenly(MAX_TRACE_POINTS + 1), argos_calc::CommonX::Trace(Some(usize::MAX))] {
            let options = argos_calc::AverageOptions { x, ..Default::default() };
            let spec = AverageSpec { options, ..AverageSpec::default() };
            let e = p.analyze(&req(&ys, Tool::AverageCurves(spec))).unwrap_err().to_string();
            assert!(e.contains("points are too many, the most is 10000000"), "{e}");
        }
    }

    #[test]
    fn average_with_origins_defaults_names_its_columns_as_origin() {
        let (mut p, book, ys) = scans();
        let spec = AverageSpec { se: true, min: true, max: true, sd: true, count: true, ..AverageSpec::default() };
        let r = p.analyze(&req(&ys, Tool::AverageCurves(spec))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
        assert_eq!(
            names,
            ["Averaged X", "Averaged Y", "Standard Deviation", "Standard Error", "Count", "Minimum", "Maximum"]
        );
        assert_eq!(ws.columns[1].comments, "Average of B, C");
        // Auto: 5 x 4 points, evenly from 0 to 3.
        assert_eq!(ws.columns[0].numeric().unwrap().len(), 20);
        let plain = p.analyze(&req(&ys, Tool::AverageCurves(AverageSpec::default()))).unwrap();
        assert_eq!(plain.new_columns.len(), 2, "Origin writes only X and the mean by default");
    }
    use crate::analysis_link::LinkTool;
    use crate::column::{FormulaState, RecalcMode};

    fn req(columns: &[ColumnId], tool: Tool) -> Request {
        Request { columns: columns.to_vec(), rows: RowRange::All, tool }
    }

    /// One shared X column and two Y columns (a ramp and a shifted ramp).
    fn scans() -> (Project, WindowId, Vec<ColumnId>) {
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0, 3.0])).unwrap();
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 1.0, 2.0, 3.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![2.0, 3.0, 4.0, 5.0])).unwrap();
        (p, book, vec![a, b])
    }

    #[test]
    fn average_writes_mean_sd_and_count_to_a_new_sheet() {
        let (mut p, book, ys) = scans();
        let r = p.analyze(&req(&ys, Tool::AverageCurves(rows()))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.name, "AverageResult1");
        let cols: Vec<_> = ws.columns.iter().map(|c| (c.designation, c.numeric().unwrap().to_vec())).collect();
        assert_eq!(cols[0], (Designation::X, vec![0.0, 1.0, 2.0, 3.0]));
        assert_eq!(cols[1], (Designation::Y, vec![1.0, 2.0, 3.0, 4.0]));
        assert_eq!(cols[2].0, Designation::YError);
        assert!(cols[2].1.iter().all(|s| (s - 2.0_f64.sqrt()).abs() < 1e-12));
        assert_eq!(cols[3].1, vec![2.0; 4]);
        // Without the optional columns only X and the mean are written.
        let spec = AverageSpec { sd: false, count: false, ..rows() };
        let r = p.analyze(&req(&ys, Tool::AverageCurves(spec))).unwrap();
        assert_eq!(r.new_columns.len(), 2);
    }

    #[test]
    fn average_needs_two_curves_and_sorts_a_turning_x() {
        let (mut p, _, ys) = scans();
        assert!(p.analyze(&req(&ys[..1], Tool::AverageCurves(rows()))).is_err());
        // Two curves, each with its own X, one of them a full cycle.
        let book = p.add_workbook("Cycle");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 0.0])).unwrap();
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 0.5, 1.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        // T325: as Origin's avecurves, the turning curve is sorted by X (its two points at X = 0 average
        // to 1) instead of being refused.
        assert!(p.analyze(&req(&[a, b], Tool::AverageCurves(rows()))).is_ok());
    }

    #[test]
    fn intersect_lists_the_crossings() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 4.0])).unwrap();
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 4.0])).unwrap();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 4.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![4.0, 0.0])).unwrap();
        // T322: Origin's intersect adds Intersection X1 (X) and Y1 (Y) at the end of the input sheet,
        // without comments; a second run adds X2 and Y2.
        let r = p.analyze(&req(&[a, b], Tool::Intersect(IntersectSpec::default()))).unwrap();
        assert!(r.new_sheet.is_none());
        let ws = &p.workbook(book).unwrap().sheets[0];
        let added = &ws.columns[4..];
        assert_eq!(added[0].numeric().unwrap(), [2.0]);
        assert_eq!(added[1].numeric().unwrap(), [2.0]);
        assert_eq!((added[0].long_name.as_str(), added[1].long_name.as_str()), ("Intersection X1", "Intersection Y1"));
        assert_eq!((added[0].designation, added[0].comments.as_str()), (Designation::X, ""));
        p.analyze(&req(&[a, b], Tool::Intersect(IntersectSpec::default()))).unwrap();
        assert_eq!(p.workbook(book).unwrap().sheets[0].columns[6].long_name, "Intersection X2");
        assert!(r.notes[0].contains("1 point"));
        // Three curves are refused.
        assert!(p.analyze(&req(&[a, b, a], Tool::Intersect(IntersectSpec::default()))).is_err());
    }

    #[test]
    fn polygon_area_of_a_loop_in_a_table() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        let x = p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 2.0, 2.0, 0.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 3.0, 3.0])).unwrap();
        p.column_mut(x).unwrap().units = "V".into();
        p.column_mut(y).unwrap().units = "A".into();
        let r = p.analyze(&req(&[y], Tool::PolygonArea)).unwrap();
        let t = r.table.unwrap();
        assert_eq!(t.headers[0], "Area");
        assert_eq!(t.rows[0].1[..2], [6.0, 6.0]);
        assert_eq!(t.rows[0].1[2..4], [1.0, 1.5]);
        assert!(t.unit(0, 0).contains('A') && t.unit(0, 0).contains('V'));
        assert!(r.notes.is_empty());
    }

    #[test]
    fn linked_average_follows_its_input() {
        let (mut p, _, ys) = scans();
        let request = req(&ys, Tool::AverageCurves(rows()));
        assert!(Project::can_link(&request.tool));
        let r = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let mean = r.new_columns[1];
        assert_eq!(p.numeric(mean).unwrap(), [1.0, 2.0, 3.0, 4.0]);
        let before = p.clone();
        p.column_mut(ys[1]).unwrap().data = ColumnData::numeric(vec![4.0, 3.0, 4.0, 5.0]);
        let problems = p.update_analysis_links(&before);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(p.numeric(mean).unwrap()[0], 2.0);
    }
    /// Two curves with their own X, as the Intersect and Polygon Area tests need.
    fn pair() -> (Project, WindowId, ColumnId, ColumnId) {
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 4.0])).unwrap();
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 4.0])).unwrap();
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 4.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![4.0, 0.0])).unwrap();
        (p, book, a, b)
    }

    #[test]
    fn a_manual_intersect_link_waits_then_follows_its_input() {
        let (mut p, _, a, b) = pair();
        let request = req(&[a, b], Tool::Intersect(IntersectSpec::default()));
        assert!(Project::can_link(&request.tool));
        let r = p.analyze_linked(&request, &OutputTarget::NewSheet, RecalcMode::Manual).unwrap();
        let (x, y) = (r.new_columns[0], r.new_columns[1]);
        assert_eq!((p.numeric(x).unwrap(), p.numeric(y).unwrap()), ([2.0].as_slice(), [2.0].as_slice()));
        let before = p.clone();
        // The second curve now runs from 8 down to 0: the crossing moves to (8/3, 8/3).
        p.column_mut(b).unwrap().data = ColumnData::numeric(vec![8.0, 0.0]);
        p.update_analysis_links(&before);
        assert_eq!(p.numeric(x).unwrap(), [2.0].as_slice(), "not recalculated yet");
        assert_eq!(p.column(x).unwrap().analysis.unwrap().state, FormulaState::Pending);
        let link = p.analysis_link_of(x).unwrap();
        p.recalculate_analysis(link).unwrap();
        assert!((p.numeric(x).unwrap()[0] - 8.0 / 3.0).abs() < 1e-12);
        assert_eq!(p.column(x).unwrap().analysis.unwrap().state, FormulaState::Current);
    }

    #[test]
    fn an_auto_polygon_area_link_replaces_its_table() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 2.0, 2.0, 0.0])).unwrap();
        let y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 3.0, 3.0])).unwrap();
        let request = req(&[y], Tool::PolygonArea);
        assert!(Project::can_link(&request.tool));
        let r = p.analyze_linked(&request, &OutputTarget::NextToInput, RecalcMode::Auto).unwrap();
        let area = r.new_columns[1];
        assert_eq!(p.numeric(area).unwrap(), [6.0].as_slice());
        let sheets = p.workbook(book).unwrap().sheets.len();
        let before = p.clone();
        p.column_mut(y).unwrap().data = ColumnData::numeric(vec![0.0, 0.0, 1.0, 1.0]);
        let problems = p.update_analysis_links(&before);
        assert!(problems.is_empty(), "{problems:?}");
        assert_eq!(p.numeric(area).unwrap(), [2.0].as_slice());
        assert_eq!(p.workbook(book).unwrap().sheets.len(), sheets, "the result was replaced, not added");
    }

    #[test]
    fn an_intersect_link_whose_curve_loses_its_numbers_gives_an_empty_result() {
        let (mut p, _, a, b) = pair();
        let request = req(&[a, b], Tool::Intersect(IntersectSpec::default()));
        let r = p.analyze_linked(&request, &OutputTarget::NewSheet, RecalcMode::Auto).unwrap();
        let x = r.new_columns[0];
        let before = p.clone();
        // A column with no numbers cannot be a curve any more.
        p.column_mut(b).unwrap().data = ColumnData::numeric(vec![f64::NAN, f64::NAN]);
        let problems = p.update_analysis_links(&before);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(p.numeric(x).unwrap().is_empty(), "nothing meets any more");
    }

    #[test]
    fn the_new_links_survive_a_save_as_json() {
        let (mut p, book, a, b) = pair();
        p.analyze_linked(
            &req(&[a, b], Tool::Intersect(IntersectSpec { include_touching: true })),
            &OutputTarget::NewSheet,
            RecalcMode::Manual,
        )
        .unwrap();
        p.analyze_linked(&req(&[a, b], Tool::AverageCurves(rows())), &OutputTarget::NewSheet, RecalcMode::Auto)
            .unwrap();
        // A closed curve (the 2 x 3 rectangle) so the Polygon Area link really exists.
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 2.0, 2.0, 0.0])).unwrap();
        let loop_y = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 3.0, 3.0])).unwrap();
        p.analyze_linked(&req(&[loop_y], Tool::PolygonArea), &OutputTarget::NewSheet, RecalcMode::Auto).unwrap();
        assert_eq!(p.analysis_links.len(), 3);
        assert!(p.analysis_links.iter().any(|l| l.tool == LinkTool::PolygonArea));
        let text = serde_json::to_string(&p).unwrap();
        let back: Project = serde_json::from_str(&text).unwrap();
        assert_eq!(back.analysis_links, p.analysis_links);
    }

    #[test]
    fn changing_the_column_count_of_a_linked_result_leaves_no_stale_sheet() {
        let (mut p, book, ys) = scans();
        let full = req(&ys, Tool::AverageCurves(rows()));
        let (r, outputs) = p.analyze_linked_into(None, &full, &OutputTarget::NewSheet, RecalcMode::Auto).unwrap();
        assert_eq!(outputs.len(), 4);
        let sheets = p.workbook(book).unwrap().sheets.len();
        // Untick SD and Count: two columns instead of four.
        let slim = req(&ys, Tool::AverageCurves(AverageSpec { sd: false, count: false, ..rows() }));
        let (r2, now) =
            p.analyze_linked_into(Some(&outputs), &slim, &OutputTarget::NewSheet, RecalcMode::Auto).unwrap();
        assert_eq!(now.len(), 2);
        assert_eq!(p.workbook(book).unwrap().sheets.len(), sheets, "the old result sheet is gone");
        for old in &outputs {
            assert!(!now.contains(old) && p.column(*old).is_none(), "old column removed");
        }
        assert_eq!(p.workbook(book).unwrap().sheets[r2.new_sheet.unwrap()].columns.len(), 2);
        assert_eq!(r.new_sheet.is_some(), r2.new_sheet.is_some());
        // Every marked column belongs to the one link that names it.
        assert_eq!(p.analysis_links.len(), 1);
        assert_eq!(p.analysis_links[0].outputs, now);
        let marked =
            p.workbook(book).unwrap().sheets.iter().flat_map(|s| &s.columns).filter(|c| c.analysis.is_some()).count();
        assert_eq!(marked, 2);
        // Recalculate still works on the new result.
        p.recalculate_analysis(0).unwrap();
    }

    #[test]
    fn polygon_area_of_too_few_points_is_zero_and_an_empty_column_is_refused() {
        // Origin 2016's polyarea gives 0 for one or two points (T729); a column without numbers refuses the run.
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 2.0, 2.0, 0.0])).unwrap();
        let good = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 0.0, 3.0, 3.0])).unwrap();
        let short =
            p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 2.0, f64::NAN, f64::NAN])).unwrap();
        let empty = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![f64::NAN; 4])).unwrap();
        assert!(p.analyze(&req(&[good, short], Tool::PolygonArea)).is_ok(), "two points have the area 0");
        let e = p.analyze(&req(&[good, empty], Tool::PolygonArea)).unwrap_err();
        assert!(e.to_string().contains("no point with numbers"), "{e}");
        assert!(e.to_string().contains(&p.column(empty).unwrap().short_name), "{e}");
    }

    #[test]
    fn intersect_can_list_touching_points_with_their_kind() {
        let mut p = Project::new();
        let book = p.add_workbook("");
        p.add_column(book, 0, Designation::X, ColumnData::numeric(vec![0.0, 1.0, 2.0])).unwrap();
        let a = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![0.0, 1.0, 0.0])).unwrap();
        let b = p.add_column(book, 0, Designation::Y, ColumnData::numeric(vec![1.0, 1.0, 1.0])).unwrap();
        let none = p.analyze(&req(&[a, b], Tool::Intersect(IntersectSpec::default()))).unwrap();
        assert!(none.notes[0].contains("do not meet"), "{:?}", none.notes);
        let r = p.analyze(&req(&[a, b], Tool::Intersect(IntersectSpec { include_touching: true }))).unwrap();
        let ws = &p.workbook(book).unwrap().sheets[r.new_sheet.unwrap()];
        assert_eq!(ws.columns[0].numeric().unwrap(), [1.0]);
        assert_eq!(ws.columns.len(), 3, "X, Y and the kind");
    }
}

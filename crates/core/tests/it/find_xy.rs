//! Find X from Y and Find Y from X after a fit (T779, `docs/spec/fitting-find-xy.md`).
//!
//! References: the closed forms of OriginLab's page "Finding Y/X from X/Y Standard Curves" worked out with numpy and
//! statsmodels; for the other fits scipy (`curve_fit`, `brentq` on the curve and on the limits of its band).

use argos_core::analysis_link::LinkTool;
use argos_core::column::RecalcMode;
use argos_core::fitting::find_xy::{FindRequest, SavedCurve};
use argos_core::fitting::{BandChoice, FindOptions, FitModel, FitOutcome, FitRequest, FitWeighting, ParamSetting};
use argos_core::{ColumnData, ColumnId, Designation, Document, Project};

const X: [f64; 10] = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 8.0, 10.0, 12.0];
const Y: [f64; 10] = [0.02, 0.115, 0.198, 0.312, 0.401, 0.489, 0.618, 0.795, 1.012, 1.19];

const DECAY: [f64; 13] = [10.1, 8.0, 6.6, 5.3, 4.7, 3.9, 3.6, 3.0, 2.8, 2.7, 2.4, 2.5, 2.2];

fn project(x: &[f64], y: &[f64]) -> (Project, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("curve");
    let cx = p.add_column(book, 0, Designation::X, ColumnData::numeric(x.to_vec())).unwrap();
    let cy = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y.to_vec())).unwrap();
    p.column_mut(cx).unwrap().units = "mg/L".into();
    p.column_mut(cy).unwrap().units = "a.u.".into();
    (p, cy)
}

fn decay() -> (Project, ColumnId) {
    project(&(0..13).map(f64::from).collect::<Vec<_>>(), &DECAY)
}

fn find(values: &[f64], x_columns: usize, limits: bool) -> Option<FindOptions> {
    Some(FindOptions { values: values.to_vec(), x_columns, limits })
}

fn sheet(p: &Project, o: &FitOutcome, index: Option<usize>) -> (String, Vec<String>, Vec<Vec<f64>>) {
    let s = &p.workbook(o.book).unwrap().sheets[index.expect("the sheet was made")];
    (
        s.name.clone(),
        s.columns.iter().map(|c| c.long_name.clone()).collect(),
        s.columns.iter().map(|c| c.numeric().unwrap().to_vec()).collect(),
    )
}

#[track_caller]
fn near(got: &[f64], want: &[f64], tolerance: f64) {
    assert_eq!(got.len(), want.len(), "{got:?}");
    for (g, w) in got.iter().zip(want) {
        assert!((g.is_nan() && w.is_nan()) || (g - w).abs() <= tolerance * w.abs().max(1e-3), "{got:?}, not {want:?}");
    }
}

const NAN: f64 = f64::NAN;

#[test]
fn a_straight_line_gives_the_published_limits_within_and_beyond_the_data() {
    let (mut p, y) = project(&X, &Y);
    let mut r = FitRequest::new(y, FitModel::Linear);
    r.find_x = find(&[0.5, 0.25, 1.5, 0.0, NAN], 3, true);
    r.find_y = find(&[2.5, -3.0, 20.0], 1, true);
    r.bands = BandChoice::Confidence;
    let o = p.fit(&r).unwrap();
    let (name, titles, c) = sheet(&p, &o, o.find_x_sheet);
    assert_eq!(name, "FitLinearFindXfromY1");
    // A straight line has one solution, whatever the number of X columns.
    assert_eq!(
        titles,
        [
            "Enter Y values:",
            "X Value",
            "95% Lower Confidence Limit of X Value",
            "95% Upper Confidence Limit of X Value"
        ]
    );
    near(&c[1], &[4.9479086064676245, 2.4130520475947144, 15.087334841959267, -0.12180451127819582, NAN], 1e-11);
    near(&c[2], &[4.677114213998218, 2.1359546355875096, 14.946800500548042, -0.2623388526894218, NAN], 1e-9);
    near(&c[3], &[5.218702998937031, 2.690149459601919, 15.227869183370492, 0.01872983013303016, NAN], 1e-9);
    let (name, titles, c) = sheet(&p, &o, o.find_y_sheet);
    assert_eq!(name, "FitLinearFindYfromX1");
    assert_eq!(titles[0], "Enter X values:");
    assert_eq!(titles[3], "95% Upper Confidence Limit of Y Value");
    near(&c[1], &[0.25857523398128157, -0.28386177105831534, 1.9845111591072715], 1e-12);
    near(&c[2], &[0.24875761944528113, -0.30312501892776644, 1.9513285967605816], 1e-9);
    near(&c[3], &[0.268392848517282, -0.26459852318886423, 2.0176937214539614], 1e-9);
    let s = &p.workbook(o.book).unwrap().sheets[o.find_x_sheet.unwrap()];
    let units: Vec<&str> = s.columns.iter().map(|c| c.units.as_str()).collect();
    assert_eq!(units, ["a.u.", "mg/L", "mg/L", "mg/L"]);
    assert_eq!((s.columns[0].designation, s.columns[1].designation), (Designation::Y, Designation::X));
    assert_eq!(s.columns[1].comments, "Linear fit of B");
}

#[test]
fn a_falling_line_has_the_lower_limit_below_the_upper_one() {
    let falling: Vec<f64> = Y.iter().map(|y| 3.0 - y).collect();
    let (mut p, y) = project(&X, &falling);
    let mut r = FitRequest::new(y, FitModel::Linear);
    r.find_x = find(&[2.5], 1, true);
    let o = p.fit(&r).unwrap();
    let (_, _, c) = sheet(&p, &o, o.find_x_sheet);
    near(&[c[1][0], c[2][0], c[3][0]], &[4.9479086064676245, 4.677114213998217, 5.218702998937032], 1e-9);
}

#[test]
fn weights_or_a_fixed_parameter_leave_the_limits_of_x_missing() {
    let mut weighted = FitRequest::new(ColumnId(0), FitModel::Linear);
    weighted.weighting = FitWeighting::Statistical;
    let mut fixed = FitRequest::new(ColumnId(0), FitModel::Linear);
    fixed.params =
        vec![ParamSetting { name: "Intercept".into(), initial: Some(0.5), fixed: true, ..Default::default() }];
    let mut slope = FitRequest::new(ColumnId(0), FitModel::Linear);
    slope.params = vec![ParamSetting { name: "Slope".into(), initial: Some(0.1), fixed: true, ..Default::default() }];
    for mut r in [weighted, fixed, slope] {
        let (mut p, y) = project(&X, &Y);
        r.y = y;
        r.find_x = find(&[0.5, 2.0], 1, true);
        r.find_y = find(&[2.5], 1, true);
        let o = p.fit(&r).unwrap();
        let (a, b) = (o.report.params[0].value, o.report.params[1].value);
        let (_, _, c) = sheet(&p, &o, o.find_x_sheet);
        near(&c[1], &[(0.5 - a) / b, (2.0 - a) / b], 1e-10);
        assert!(c[2].iter().chain(&c[3]).all(|v| v.is_nan()), "{c:?}");
        let (_, _, c) = sheet(&p, &o, o.find_y_sheet);
        assert!(c[2][0] < c[1][0] && c[1][0] < c[3][0], "Y from X takes the band: {c:?}");
    }
}

#[test]
fn a_parabola_has_two_solutions_with_limits_from_its_band() {
    let x: Vec<f64> = (0..11).map(f64::from).collect();
    let y = [1.1, 2.9, 5.2, 6.4, 7.1, 7.6, 7.2, 6.3, 5.1, 3.2, 0.8];
    let (mut p, y) = project(&x, &y);
    let mut r = FitRequest::new(y, FitModel::Polynomial { order: 2 });
    r.find_x = find(&[4.0, 7.3, 1.0, 0.5, 9.0], 2, true);
    let o = p.fit(&r).unwrap();
    let (name, titles, c) = sheet(&p, &o, o.find_x_sheet);
    assert_eq!(name, "FitPolynomialFindXfromY1");
    assert_eq!((titles[1].as_str(), titles[4].as_str()), ("X Value 1", "X Value 2"));
    // 7.3 lies so near the top that the band holds it from one solution to the other; 0.5 and 9 are beyond the data.
    near(&c[1], &[1.3726153842158078, 4.247864129746262, 0.042745025905056515, NAN, NAN], 1e-10);
    near(&c[2], &[1.2761175480623823, 3.8982206115435902, NAN, NAN, NAN], 1e-9);
    near(&c[3], &[1.4667454592723967, 6.078082666225824, 0.15016377692656102, NAN, NAN], 1e-9);
    near(&c[4], &[8.603236008973058, 5.727987263442604, 9.93310636728381, NAN, NAN], 1e-10);
    near(&c[5], &[8.509657679040895, 3.8982206115435902, 9.826641423882382, NAN, NAN], 1e-9);
    near(&c[6], &[8.699061749700439, 6.078082666225824, NAN, NAN, NAN], 1e-9);
}

/// Exact data whose lowest or highest value is the turning point of the fitted curve: that Y has the one X value there.
#[test]
fn the_turning_point_of_a_fitted_curve_is_one_solution() {
    let x: Vec<f64> = (0..11).map(f64::from).collect();
    let turned = |f: &dyn Fn(f64) -> f64, model: FitModel, top: f64| {
        let (mut p, y) = project(&x, &x.iter().map(|x| f(*x)).collect::<Vec<_>>());
        let mut r = FitRequest::new(y, model);
        r.find_x = find(&[top], 2, false);
        let o = p.fit(&r).unwrap();
        let (_, _, c) = sheet(&p, &o, o.find_x_sheet);
        assert!((c[1][0] - 5.0).abs() < 1e-4 && c[2][0].is_nan(), "{top}: {c:?}");
    };
    for shift in [0.0, 1.0, 101.0, 1e6] {
        turned(&|x| shift + (x - 5.0) * (x - 5.0), FitModel::Polynomial { order: 2 }, shift);
        turned(&|x| shift - 2.0 * (x - 5.0) * (x - 5.0), FitModel::Polynomial { order: 2 }, shift);
    }
    turned(&|x| 1.0 + 5.0 * (-0.5 * ((x - 5.0) / 1.5).powi(2)).exp(), FitModel::BuiltIn("GaussAmp".into()), 6.0);
}

#[test]
fn a_nonlinear_fit_is_searched_and_limited_by_its_band() {
    let formula =
        FitModel::Formula { formula: "y0 + A*exp(-x/t)".into(), params: vec!["y0".into(), "A".into(), "t".into()] };
    let start = |name: &str, v: f64| ParamSetting { name: name.into(), initial: Some(v), ..Default::default() };
    let (mut p, y) = decay();
    let mut r = FitRequest::new(y, formula);
    r.params = vec![start("y0", 2.0), start("A", 8.0), start("t", 3.0)];
    r.tolerance = 1e-15;
    r.find_x = find(&[5.0, 2.3], 1, true);
    r.find_y = find(&[2.5, 15.0], 1, true);
    let o = p.fit(&r).unwrap();
    let (name, _, c) = sheet(&p, &o, o.find_x_sheet);
    assert_eq!(name, "FitNLFindXfromY1");
    near(&c[1], &[3.4653331501664733, 11.791479182422833], 1e-6);
    near(&c[2], &[3.341620714287956, 10.655725486805258], 1e-5);
    near(&c[3], &[3.5917764773871563, NAN], 1e-5);
    let (_, _, c) = sheet(&p, &o, o.find_y_sheet);
    near(&c[1], &[5.949288621798741, 2.1361651235873875], 1e-7);
    near(&c[2], &[5.840757777525798, 1.9901944481886835], 1e-6);
    near(&c[3], &[6.057819466071683, 2.2821357989860918], 1e-6);
    // A weighted nonlinear fit keeps its limits: only the straight line loses them.
    let (mut p, y) = decay();
    r.y = y;
    r.weighting = FitWeighting::Statistical;
    r.find_x = find(&[5.0], 1, true);
    let o = p.fit(&r).unwrap();
    let (_, _, c) = sheet(&p, &o, o.find_x_sheet);
    near(&[c[1][0], c[2][0], c[3][0]], &[3.471283813517028, 3.3264703294268076, 3.6194640027329545], 1e-5);
}

#[test]
fn a_value_typed_later_is_computed_at_once_undone_and_saved() {
    let (p, y) = decay();
    let mut doc = Document::new(p);
    let mut r = FitRequest::new(y, FitModel::BuiltIn("ExpDec1".into()));
    r.find_x = Some(FindOptions { limits: true, ..Default::default() });
    r.find_y = Some(FindOptions::default());
    let o = doc.edit("Fit", |p| p.fit(&r)).unwrap();
    let (_, _, c) = sheet(doc.project(), &o, o.find_x_sheet);
    assert!(c.iter().all(Vec::is_empty), "an empty table: {c:?}");
    let input = doc.project().workbook(o.book).unwrap().sheets[o.find_x_sheet.unwrap()].columns[0].id;
    let typed = |d: &mut Document, v: &[f64]| {
        d.apply("Type", |p| p.column_mut(input).unwrap().data = ColumnData::numeric(v.to_vec()));
    };
    typed(&mut doc, &[5.0, NAN, 50.0]);
    let (_, _, c) = sheet(doc.project(), &o, o.find_x_sheet);
    let value = |d: &Document, x: f64| {
        let v = |n: &str| o.report.params.iter().find(|q| q.name == n).unwrap().value;
        let _ = d;
        v("y0") + v("A1") * (-x / v("t1")).exp()
    };
    assert!((value(&doc, c[1][0]) - 5.0).abs() < 1e-12, "{c:?}");
    assert!(c[2][0] < c[1][0] && c[1][0] < c[3][0]);
    assert!(c[1][1].is_nan() && c[1][2].is_nan(), "missing, and beyond the data");
    // The fit keeps its curve when the data change; undo takes the typed value and its result back together.
    doc.apply("Data", |p| p.column_mut(y).unwrap().data = ColumnData::numeric(vec![1.0; 13]));
    assert_eq!(sheet(doc.project(), &o, o.find_x_sheet).2[1][0], c[1][0]);
    doc.undo();
    // Saved and read back, the table goes on working.
    let text = serde_json::to_string(doc.project()).unwrap();
    let back: Project = serde_json::from_str(&text).unwrap();
    assert_eq!(back.analysis_links.len(), 2);
    let mut other = Document::new(back);
    typed(&mut other, &[4.0]);
    let (_, _, d) = sheet(other.project(), &o, o.find_x_sheet);
    assert!((value(&other, d[1][0]) - 4.0).abs() < 1e-12, "{d:?}");
    doc.undo();
    assert!(sheet(doc.project(), &o, o.find_x_sheet).2.iter().all(Vec::is_empty));
    // The operation list names the tables.
    let ops = doc.project().book_operations(o.book);
    assert_eq!(ops.iter().map(|o| o.name).collect::<Vec<_>>(), ["Find X from Y", "Find Y from X"]);
    assert!(ops[0].parameters.contains("ExpDec1") && ops[0].mode == RecalcMode::Auto, "{:?}", ops[0]);
    assert!(matches!(doc.project().analysis_links[0].tool, LinkTool::FindXY(_)));
}

#[test]
fn a_fit_without_degrees_of_freedom_has_values_but_no_limits_and_can_be_saved() {
    let (mut p, y) = project(&[1.0, 2.0], &[3.0, 5.0]);
    let mut r = FitRequest::new(y, FitModel::Linear);
    r.find_x = find(&[4.0], 1, true);
    r.find_y = find(&[1.5], 1, true);
    let o = p.fit(&r).unwrap();
    let (_, _, c) = sheet(&p, &o, o.find_x_sheet);
    assert!((c[1][0] - 1.5).abs() < 1e-14 && c[2][0].is_nan() && c[3][0].is_nan(), "{c:?}");
    let mut r = FitRequest::new(y, FitModel::BuiltIn("Line".into()));
    r.find_y = find(&[1.5], 1, true);
    p.fit(&r).unwrap();
    let text = serde_json::to_string(&p).unwrap();
    let back: Project = serde_json::from_str(&text).expect("no number of the table stops the project from opening");
    assert_eq!(back.analysis_links.len(), 3);
}

#[test]
fn constant_data_and_refused_requests() {
    let (mut p, y) = project(&X, &[1e6 / 3.0; 10]);
    let mut r = FitRequest::new(y, FitModel::Linear);
    r.find_x = find(&[1e6 / 3.0, 2.0], 1, true);
    let o = p.fit(&r).unwrap();
    let (_, _, c) = sheet(&p, &o, o.find_x_sheet);
    assert!(c[1..].iter().flatten().all(|v| v.is_nan()), "a horizontal line has no X: {c:?}");
    r.find_x = find(&[1.0], 0, false);
    assert!(p.fit(&r).unwrap_err().to_string().contains("between 1 and 20"));
    r.model = FitModel::LinearXError;
    r.find_x = find(&[1.0], 1, true);
    assert!(p.fit(&r).unwrap_err().to_string().contains("no confidence limits"));
}

#[test]
fn a_global_fit_gives_each_dataset_its_tables() {
    let (mut p, y) = decay();
    let book = p.workbooks().next().unwrap().id;
    let y2 =
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(DECAY.iter().map(|v| 2.0 * v).collect())).unwrap();
    let mut a = FitRequest::new(y, FitModel::BuiltIn("ExpDec1".into()));
    a.find_x = find(&[6.0], 1, false);
    let b = FitRequest { y: y2, ..a.clone() };
    let m = p.fit_multi(&[a, b], Some(&["t1".to_string()])).unwrap();
    let xs: Vec<f64> = m.outcomes.iter().map(|o| sheet(&p, o, o.find_x_sheet).2[1][0]).collect();
    assert!(xs[0] > 2.0 && xs[1] > xs[0] + 2.0, "each on its own curve: {xs:?}");
    for (o, x) in m.outcomes.iter().zip(&xs) {
        let v = |n: &str| o.report.params.iter().find(|q| q.name == n).unwrap().value;
        assert!((v("y0") + v("A1") * (-x / v("t1")).exp() - 6.0).abs() < 1e-12);
    }
}

#[test]
fn add_find_xy_makes_the_sheets_of_a_fitted_curve_and_one_undo_takes_them_away() {
    // The gadgets' Find X/Y (T779): the curve of a Quick Fit, saved as a fit saves it, gives the fit's own numbers.
    let (p, y) = project(&X, &Y);
    let (_, curve) = argos_fit::linear::fit_linear_with_curve(&X, &Y, &Default::default()).unwrap();
    let range = argos_fit::find_xy::DataRange::of(X.iter().copied().zip(Y.iter().copied())).unwrap();
    let request = FindRequest {
        y,
        model: FitModel::Linear,
        curve: SavedCurve::Line { curve, weighted: false },
        range,
        comment: "Linear fit of B".into(),
        find_x: find(&[0.5], 1, true),
        find_y: None,
    };
    let mut doc = Document::new(p);
    let (book, x_sheet, y_sheet) = doc.edit("Find X/Y", |p| p.add_find_xy(&request)).unwrap();
    assert_eq!(y_sheet, None);
    let sheets = &doc.project().workbook(book).unwrap().sheets;
    let x_sheet = x_sheet.expect("the Find X from Y sheet");
    assert_eq!(sheets[x_sheet].name, "FitLinearFindXfromY1");
    let c: Vec<Vec<f64>> = sheets[x_sheet].columns.iter().map(|c| c.numeric().unwrap().to_vec()).collect();
    near(&c[1], &[4.9479086064676245], 1e-11);
    near(&c[2], &[4.677114213998218], 1e-9);
    near(&c[3], &[5.218702998937031], 1e-9);
    // Another request without tables makes nothing; a bad number of X columns is refused and leaves no sheet.
    let before = doc.project().workbook(book).unwrap().sheets.len();
    let bad = FindRequest { find_x: find(&[0.5], 0, false), ..request.clone() };
    assert!(doc.edit("Find X/Y", |p| p.add_find_xy(&bad)).is_err());
    assert_eq!(doc.project().workbook(book).unwrap().sheets.len(), before);
    doc.undo();
    assert_eq!(doc.project().workbook(book).unwrap().sheets.len(), 1);
}

//! The further results of the Peak Analyzer (T800): quantities of the Integrate Peaks page, properties, bounds and
//! parameters of the Fit Peaks page. The numbers of the calculations are checked in `argos-calc` and `argos-fit`;
//! here is what reaches the sheets.

use argos_core::analysis::*;
use argos_core::{ColumnData, ColumnId, Designation, Project, WindowId};

/// Three peaks on a constant level of 0.5.
fn project(f: impl Fn(f64) -> f64) -> (Project, WindowId, ColumnId) {
    let mut p = Project::new();
    let book = p.add_workbook("Book1");
    let x: Vec<f64> = (0..=600).map(|i| f64::from(i) * 0.05).collect();
    let y: Vec<f64> = x.iter().map(|&v| 0.5 + f(v)).collect();
    let xc = p.add_column(book, 0, Designation::X, ColumnData::numeric(x)).unwrap();
    let yc = p.add_column(book, 0, Designation::Y, ColumnData::numeric(y)).unwrap();
    p.column_mut(xc).unwrap().units = "s".into();
    p.column_mut(yc).unwrap().units = "A".into();
    (p, book, yc)
}

fn gauss3(x: f64) -> f64 {
    [(5.0, 0.4, 1.0), (15.0, 0.5, 2.0), (24.0, 0.3, 1.5)]
        .iter()
        .map(|&(c, s, h)| h * (-0.5 * ((x - c) / s) * ((x - c) / s)).exp())
        .sum()
}

fn spec() -> PeakChainSpec {
    PeakChainSpec {
        chain: ChainOptions {
            baseline: ChainBaseline::ConstantStat(BaselineStat::Minimum),
            find: FindOptions { filter: PeakFilter::Height(0.1), ..FindOptions::default() },
            limits: LimitMode::Baseline,
        },
        integrate: true,
        fit: None,
        centers: Vec::new(),
        regions: Vec::new(),
        integral: IntegralSpec::default(),
    }
}

fn run(p: &mut Project, y: ColumnId, spec: PeakChainSpec) -> Result<Report, AnalysisError> {
    p.analyze(&Request { columns: vec![y], rows: RowRange::All, tool: Tool::PeakChain(spec) })
}

fn at(t: &ResultTable, row: usize, header: &str) -> f64 {
    let i = t.headers.iter().position(|h| h == header).unwrap_or_else(|| panic!("no {header} in {:?}", t.headers));
    t.rows[row].1[i]
}

fn fit(shape: PeakShape) -> PeakFitSpec {
    PeakFitSpec::of(shape, FitBaseline::Constant)
}

const TAU: f64 = std::f64::consts::TAU;

#[test]
fn ticked_quantities_stand_after_the_measured_columns() {
    let (mut p, book, y) = project(gauss3);
    let integral =
        IntegralSpec { curve_area: true, left_half: true, right_half: true, centroid: true, ..IntegralSpec::default() };
    let t = run(&mut p, y, PeakChainSpec { integral, ..spec() }).unwrap().table.unwrap();
    let ws = &p.workbook(book).unwrap().sheets[1];
    assert_eq!(ws.name, "Integration_Result1");
    let names: Vec<&str> = ws.columns.iter().map(|c| c.long_name.as_str()).collect();
    assert_eq!(names[8..], ["Height", "Curve Area", "Left Half Width", "Right Half Width", "Centroid"]);
    assert_eq!((ws.columns[9].units.as_str(), ws.columns[12].units.as_str()), ("C", "s"));
    let whole = TAU.sqrt() * (0.4 + 2.0 * 0.5 + 1.5 * 0.3);
    for (k, (center, sigma)) in [(5.0, 0.4), (15.0, 0.5), (24.0, 0.3)].into_iter().enumerate() {
        assert!((at(&t, k, "Curve Area") - whole).abs() < 1e-9);
        assert!((at(&t, k, "Centroid") - center).abs() < 1e-6);
        let half = sigma * (2.0 * 2f64.ln()).sqrt();
        assert!((at(&t, k, "Left Half Width") - half).abs() < 2e-3, "{}", at(&t, k, "Left Half Width"));
        assert_eq!(at(&t, k, "Left Half Width") + at(&t, k, "Right Half Width"), at(&t, k, "FWHM"));
        assert_eq!(ws.columns[12].numeric().unwrap()[k], at(&t, k, "Centroid"));
    }
}

#[test]
fn a_fixed_window_from_zero_for_the_first_peaks() {
    let (mut p, book, y) = project(gauss3);
    let mut s = spec();
    s.chain.limits = LimitMode::Fixed { left: 2.0, right: 3.0 };
    s.integral = IntegralSpec { from_zero: true, first: Some(2), ..IntegralSpec::default() };
    let t = run(&mut p, y, s).unwrap().table.unwrap();
    assert_eq!(t.rows.len(), 2);
    assert_eq!((at(&t, 0, "Left limit"), at(&t, 0, "Right limit")), (3.0, 8.0));
    // The peak and the level of 0.5 over 5 units of X.
    assert!((at(&t, 0, "Area") - (0.4 * TAU.sqrt() + 2.5)).abs() < 1e-5, "{}", at(&t, 0, "Area"));
    assert!((at(&t, 0, "Height") - 1.0).abs() < 1e-9, "the height is above the baseline");
    let ws = &p.workbook(book).unwrap().sheets;
    assert_eq!(ws[2].columns.len(), 4, "the curves of two peaks");
    let running = ws[2].columns[1].numeric().unwrap();
    assert!((running[running.len() - 1] - at(&t, 0, "Area")).abs() < 1e-12);
    // Refusals.
    let bad = |f: &dyn Fn(&mut PeakChainSpec)| {
        let (mut p, _, y) = project(gauss3);
        let mut s = spec();
        f(&mut s);
        run(&mut p, y, s).unwrap_err().to_string()
    };
    assert!(bad(&|s| s.integral.first = Some(0)).contains("1 or more"));
    assert!(bad(&|s| s.chain.limits = LimitMode::AnchorPoints).contains("User Defined"));
    assert!(
        bad(&|s| {
            s.integral.first = Some(1);
            s.fit = Some(fit(PeakShape::Gauss));
        })
        .contains("all found peaks")
    );
}

#[test]
fn fitted_properties_are_columns_of_the_result_sheet() {
    let (mut p, book, y) = project(gauss3);
    let properties = PeakProperties {
        area_in_range: true,
        area_in_range_percent: true,
        area_by_data: true,
        area_by_data_percent: true,
        gravity_center: true,
        width_at: Some(10.0),
        area_above: Some(50.0),
        area_to: Some(0.0),
        variance: true,
        skew: true,
        excess: true,
        resolution: true,
        moment3: true,
        moment4: true,
    };
    let f = PeakFitSpec { properties: Box::new(properties), parameters: true, ..fit(PeakShape::Gauss) };
    let r = run(&mut p, y, PeakChainSpec { integrate: false, fit: Some(f), ..spec() }).unwrap();
    let t = r.table.unwrap();
    let (s, h) = (0.4, 1.0);
    let area = h * s * TAU.sqrt();
    for (name, want) in [
        ("Area FitT", area),
        ("Area FitTP", 100.0 * 0.4 / 1.85),
        ("Area Intg", area),
        ("Center Grvty", 5.0),
        ("WidthAtP (10%)", 2.0 * s * (2.0 * 10f64.ln()).sqrt()),
        ("CumArea (0)", area / 2.0),
        ("Variance", s * s),
        ("Skew", 0.0),
        ("Excess", 0.0),
        // Base widths of 4 sigma.
        ("Resolution", 10.0 / (0.5 * (1.6 + 2.0))),
        ("Moment4", 3.0 * s.powi(4)),
    ] {
        assert!((at(&t, 0, name) - want).abs() < 1e-5, "{name}: {} instead of {want}", at(&t, 0, name));
    }
    assert!(at(&t, 2, "Resolution").is_nan());
    assert!(r.notes.iter().all(|n| !n.contains("does not exist")), "{:?}", r.notes);
    // The table and the parameters, each in a sheet.
    let ws = &p.workbook(book).unwrap().sheets;
    let names: Vec<&str> = ws.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Sheet1", "PeakAnalysis1", "Peak_Parameters1"]);
    assert_eq!(ws[1].columns.last().unwrap().units, "s^4");
    assert_eq!(ws[2].columns[3].text().unwrap()[..4], ["y0", "xc", "w", "A"]);
    let value = ws[2].columns[4].numeric().unwrap();
    assert!((value[0] - 0.5).abs() < 1e-6 && (value[1] - 5.0).abs() < 1e-6 && (value[2] - 0.8).abs() < 1e-6);
    assert!(ws[2].columns[1].numeric().unwrap()[0].is_nan(), "the baseline has no peak number");
}

#[test]
fn a_lorentz_peak_has_no_moments_and_the_note_says_so() {
    let (mut p, _, y) = project(|x| 1.0 / (1.0 + (x - 15.0) * (x - 15.0)));
    let properties = PeakProperties { gravity_center: true, variance: true, ..PeakProperties::default() };
    let f = PeakFitSpec { properties: Box::new(properties), ..fit(PeakShape::Lorentz) };
    let r = run(&mut p, y, PeakChainSpec { fit: Some(f), ..spec() }).unwrap();
    let t = r.table.unwrap();
    assert!((at(&t, 0, "Fit area") - std::f64::consts::PI).abs() < 1e-6);
    assert!(at(&t, 0, "Center Grvty").is_nan() && at(&t, 0, "Variance").is_nan());
    assert!(r.notes.iter().any(|n| n.contains("does not exist")), "{:?}", r.notes);
}

/// A tailing peak fitted with one of the new functions: the parameters come back, and the sheet names them.
#[test]
fn a_tailing_peak_is_fitted_with_gaussmod() {
    let truth = [3.0, 12.0, 0.5, 0.9];
    let (mut p, book, y) = project(|x| PeakShape::GaussMod.eval(&truth, x));
    let r = run(&mut p, y, PeakChainSpec { fit: Some(fit(PeakShape::GaussMod)), ..spec() }).unwrap();
    assert!(r.notes[0].contains("GaussMod fit of 1 peaks"), "{:?}", r.notes);
    let t = r.table.unwrap();
    assert!((at(&t, 0, "Fit area") - 3.0).abs() < 1e-5);
    let ws = p.workbook(book).unwrap().sheets.last().unwrap();
    assert_eq!(ws.name, "Peak_Parameters1");
    assert_eq!(ws.columns[2].text().unwrap(), ["Baseline", "GaussMod", "GaussMod", "GaussMod", "GaussMod"]);
    assert_eq!(ws.columns[3].text().unwrap(), ["y0", "A", "xc", "w", "t0"]);
    for (got, want) in ws.columns[4].numeric().unwrap()[1..].iter().zip(truth) {
        assert!((got - want).abs() < 1e-4, "{got} {want}");
    }
}

#[test]
fn preset_bounds_and_refusals_reach_the_fit() {
    let (mut p, _, y) = project(gauss3);
    let bounds = PeakBounds { percent: true, width: Some((0.0, 5.0)), ..PeakBounds::default() };
    let f = PeakFitSpec { bounds: Some(Box::new(bounds)), ..fit(PeakShape::Lorentz) };
    // The FWHM of the search is 0.4 sqrt(8 ln 2); a Lorentz curve would go below it.
    let t = run(&mut p, y, PeakChainSpec { fit: Some(f.clone()), ..spec() }).unwrap().table.unwrap();
    let found = at(&t, 0, "FWHM");
    let w = at(&t, 0, "Fit FWHM");
    assert!(w >= found * (1.0 - 1e-9) && w <= 1.05 * found * (1.0 + 1e-9), "{w} {found}");
    let before = p.clone();
    let bad = PeakFitSpec {
        bounds: Some(Box::new(PeakBounds { center: Some((-1.0, 0.0)), ..PeakBounds::default() })),
        ..fit(PeakShape::Gauss)
    };
    let e = run(&mut p, y, PeakChainSpec { fit: Some(bad), ..spec() }).unwrap_err().to_string();
    assert!(e.contains("0 or more"), "{e}");
    let bad = PeakFitSpec {
        properties: Box::new(PeakProperties { width_at: Some(120.0), ..PeakProperties::default() }),
        ..fit(PeakShape::Gauss)
    };
    let e = run(&mut p, y, PeakChainSpec { fit: Some(bad), ..spec() }).unwrap_err().to_string();
    assert!(e.contains("below 100"), "{e}");
    assert_eq!(p, before);
}

/// Downward peaks without a baseline of the search start from the level above them.
#[test]
fn downward_peaks_are_fitted_without_a_baseline() {
    let (mut p, _, y) = project(|x| -0.5 - gauss3(x)); // on the level 0
    let mut s = spec();
    s.chain.baseline = ChainBaseline::None;
    s.chain.find.direction = PeakDirection::Negative;
    s.chain.find.filter = PeakFilter::Height(0.8);
    let bounds = PeakBounds { percent: true, amplitude: Some((10.0, 10.0)), ..PeakBounds::default() };
    let f = PeakFitSpec { bounds: Some(Box::new(bounds)), ..fit(PeakShape::Gauss) };
    let t = run(&mut p, y, PeakChainSpec { fit: Some(f), ..s.clone() }).unwrap().table.unwrap();
    for (k, h) in [1.0, 2.0, 1.5].into_iter().enumerate() {
        assert!((at(&t, k, "Fit height") + h).abs() < 1e-5, "{}", at(&t, k, "Fit height"));
    }
    let e = run(&mut p, y, PeakChainSpec { fit: Some(fit(PeakShape::Pulse)), ..s }).unwrap_err().to_string();
    assert!(e.contains("cannot be negative"), "{e}");
}

/// Multiple Peak Fit: the centres are given and there is no baseline. Which way the peaks point is read off the data.
#[test]
fn downward_peaks_are_fitted_at_the_given_centres() {
    let g = |x: f64, c: f64, s: f64| (-0.5 * ((x - c) / s).powi(2)).exp();
    let one = |sign: f64, shape: PeakShape| {
        // On the levels 2 and -2.
        let (mut p, _, y) = project(move |x| sign * (g(x, 6.0, 0.4) + 0.6 * g(x, 13.0, 0.5)) - sign * 2.0 - 0.5);
        let mut s = spec();
        s.chain.baseline = ChainBaseline::None;
        s.integrate = false;
        s.centers = vec![6.1, 12.8];
        run(&mut p, y, PeakChainSpec { fit: Some(fit(shape)), ..s })
    };
    for sign in [1.0, -1.0] {
        for shape in [PeakShape::Gauss, PeakShape::GaussAmp, PeakShape::PsdVoigt1, PeakShape::Bigaussian] {
            let r = one(sign, shape).unwrap();
            let t = r.table.unwrap();
            for (k, (c, h)) in [(6.0, 1.0), (13.0, 0.6)].into_iter().enumerate() {
                let (center, height) = (at(&t, k, "Fit center"), at(&t, k, "Fit height"));
                assert!((center - c).abs() < 1e-4, "{} {sign}: {center}", shape.name());
                assert!((height - sign * h).abs() < 1e-4, "{} {sign}: {height}", shape.name());
                assert_eq!(at(&t, k, "Height").signum(), sign);
            }
        }
    }
    for shape in [PeakShape::PearsonVII, PeakShape::Ecs, PeakShape::Pulse, PeakShape::Sine] {
        let e = one(-1.0, shape).unwrap_err().to_string();
        assert!(e.contains("cannot be negative"), "{e}");
    }
}

/// Settings written before T800 (peak themes) load, with nothing of the new kind on.
#[test]
fn settings_saved_before_load_and_give_the_same_result() {
    let old = r#"{"chain":{"baseline":{"ConstantStat":"Minimum"},"find":{"method":"LocalMax","npts":5,"smooth_points":0,
        "direction":"Positive","filter":{"Height":0.1},"min_fwhm":0.0,"fsd":null},"limits":"Baseline"},
        "integrate":true,"fit":{"shape":"Voigt","baseline":"Linear","shapes":["Gauss"],"peak_curves":false},
        "centers":[]}"#;
    let s: PeakChainSpec = serde_json::from_str(old).unwrap();
    let f = s.fit.clone().unwrap();
    assert!(s.integral.is_default() && f.properties.is_default() && f.bounds.is_none() && !f.parameters);
    assert_eq!(f.shapes, [PeakShape::Gauss]);
    // And the new settings come back as they were.
    let new = PeakChainSpec {
        chain: ChainOptions { limits: LimitMode::Fixed { left: 1.0, right: 2.0 }, ..s.chain.clone() },
        integral: IntegralSpec { first: Some(3), centroid: true, ..IntegralSpec::default() },
        fit: Some(PeakFitSpec {
            bounds: Some(Box::new(PeakBounds { center: Some((1.0, 2.0)), ..PeakBounds::default() })),
            properties: Box::new(PeakProperties { width_at: Some(5.0), ..PeakProperties::default() }),
            ..fit(PeakShape::Hvl)
        }),
        ..s
    };
    let text = serde_json::to_string(&new).unwrap();
    assert_eq!(serde_json::from_str::<PeakChainSpec>(&text).unwrap(), new);
}

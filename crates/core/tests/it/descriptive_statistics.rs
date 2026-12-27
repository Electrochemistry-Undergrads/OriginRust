//! T763: the further quantities of Statistics on Columns and on Rows, the weights and the variance divisor: values by
//! hand, units, notes and refusals. The formulas are checked in `crates/calc/tests/it/colstats_reference.rs`.
use argos_core::{
    Project,
    analysis::{
        Report, Request, ResultTable, RowRange, RowStatsSpec, StatQuantities, StatQuantity, StatWeights,
        StatisticsSpec, Tool, VarianceDivisor,
    },
    column::{ColumnData, Designation},
    data_range::DataRange,
    ids::{ColumnId, WindowId},
};

fn sheet(columns: &[&[f64]]) -> (Project, WindowId, Vec<ColumnId>) {
    let mut p = Project::new();
    let book = p.add_workbook("Data");
    let ids = columns
        .iter()
        .map(|c| p.add_column(book, 0, Designation::Y, ColumnData::numeric(c.to_vec())).unwrap())
        .collect();
    (p, book, ids)
}

fn every() -> StatisticsSpec {
    let mut spec = StatisticsSpec::default();
    spec.add("every").unwrap();
    spec
}

fn run(p: &mut Project, columns: &[ColumnId], spec: StatisticsSpec) -> Result<Report, String> {
    let request = Request { columns: columns.to_vec(), rows: RowRange::All, tool: Tool::Statistics(spec) };
    p.analyze(&request).map_err(|e| e.to_string())
}

fn at(t: &ResultTable, name: &str) -> usize {
    t.headers.iter().position(|h| h == name).unwrap_or_else(|| panic!("no {name} in {:?}", t.headers))
}

#[test]
fn every_quantity_has_its_column_its_unit_and_its_name() {
    let (mut p, _, ids) = sheet(&[&[2.0, 3.5, f64::NAN, 6.0, 3.5]]);
    p.column_mut(ids[0]).unwrap().units = "mA/cm2".into();
    let t = run(&mut p, &ids, every()).unwrap().table.unwrap();
    assert_eq!(t.headers.len(), 11 + StatQuantity::ALL.len() + 2);
    for q in StatQuantity::ALL {
        assert_eq!(StatQuantity::parse(q.key()), Some(q));
        at(&t, q.header());
    }
    let value = |name: &str| t.rows[0].1[at(&t, name)];
    let unit = |name: &str| t.unit(0, at(&t, name)).to_string();
    assert_eq!((value("Mode"), value("Range"), value("Sum of Weights")), (3.5, 4.0, 4.0));
    // The rows of the sheet, the missing one counted.
    assert_eq!((value("Index of Minimum"), value("Index of Maximum")), (1.0, 4.0));
    assert_eq!((value("SD times 2"), value("SD times 3")), (2.0 * value("SD"), 3.0 * value("SD")));
    assert_eq!((value("Corrected Sum of Squares"), value("Uncorrected Sum of Squares")), (8.25, 64.5));
    for squared in ["Variance", "Corrected Sum of Squares", "Uncorrected Sum of Squares"] {
        assert_eq!(unit(squared), "(mA/cm2)^2", "{squared}");
    }
    for data in ["SD", "SD times 2", "Geometric Mean", "Harmonic Mean", "Mode", "Range", "Median Absolute Deviation"] {
        assert_eq!(unit(data), "mA/cm2", "{data}");
    }
    for none in ["N", "CV", "Robust CV", "Geometric SD", "Index of Minimum", "Skewness", "Kurtosis", "Sum of Weights"] {
        assert_eq!(unit(none), "", "{none}");
    }
    assert!(StatisticsSpec::default().add("nonsense").unwrap_err().contains("geomean"));
}

#[test]
fn weights_are_one_column_for_each_input_or_one_for_all() {
    let (mut p, _, ids) = sheet(&[&[1.0, 2.0, 4.0], &[10.0, 20.0, 40.0], &[1.0, 1.0, 2.0], &[3.0, 1.0, 0.0]]);
    let mean = |p: &mut Project, weights: StatWeights| {
        let t = run(p, &ids[..2], StatisticsSpec { weights, ..every() }).unwrap().table.unwrap();
        let m = at(&t, "Mean");
        [t.rows[0].1[m], t.rows[1].1[m]]
    };
    assert_eq!(mean(&mut p, StatWeights::Direct(vec![ids[2]])), [11.0 / 4.0, 110.0 / 4.0]);
    assert_eq!(mean(&mut p, StatWeights::Direct(vec![ids[2], ids[3]])), [11.0 / 4.0, 50.0 / 4.0]);
    // 1/1, 1/1, 1/4.
    assert_eq!(mean(&mut p, StatWeights::Instrumental(vec![ids[2]])), [4.0 / 2.25, 40.0 / 2.25]);
    // sum(x/x) / sum(1/x): the harmonic mean.
    let [a, b] = mean(&mut p, StatWeights::Statistical);
    assert!((a - 3.0 / 1.75).abs() < 1e-14 && (b - 30.0 / 1.75).abs() < 1e-13);

    let refused = |p: &mut Project, columns: &[ColumnId], weights: StatWeights| {
        run(p, columns, StatisticsSpec { weights, ..every() }).unwrap_err()
    };
    let e = refused(&mut p, &ids[..3], StatWeights::Direct(ids[..2].to_vec()));
    assert!(e.contains("2 weight column(s) for 3 data column(s)"), "{e}");
    assert!(refused(&mut p, &ids[..1], StatWeights::Instrumental(vec![ids[3]])).contains("row 3: an error of 0"));
    assert!(refused(&mut p, &ids[3..], StatWeights::Statistical).contains("row 3: statistical weighting"));
    p.column_mut(ids[2]).unwrap().data = ColumnData::numeric(vec![1.0, -1.0, 1.0]);
    assert!(refused(&mut p, &ids[..1], StatWeights::Direct(vec![ids[2]])).contains("row 2: a weight must be 0 or"));
}

#[test]
fn missing_and_masked_weights_leave_the_row_out_and_units_follow_the_weights() {
    let (mut p, _, ids) = sheet(&[&[1.0, 2.0, 4.0, 100.0, 3.0], &[1.0, 1.0, 1.0, 5.0]]);
    p.column_mut(ids[0]).unwrap().units = "V".into();
    p.column_mut(ids[1]).unwrap().mask.insert(3);
    let spec = StatisticsSpec { weights: StatWeights::Direct(vec![ids[1]]), ..every() };
    // Row 4 has a masked weight, row 5 none: the column is shorter.
    let r = run(&mut p, &ids[..1], spec.clone()).unwrap();
    let t = r.table.unwrap();
    let value = |name: &str| t.rows[0].1[at(&t, name)];
    assert_eq!((value("N"), value("Missing"), value("Sum"), value("Maximum")), (3.0, 2.0, 7.0, 4.0));
    assert_eq!((t.unit(0, at(&t, "SD")), t.unit(0, at(&t, "Variance"))), ("V", "V^2"));
    assert!(r.notes.iter().any(|n| n.contains("Weights: A by B.")), "{:?}", r.notes);
    // Weights with a unit: the numbers of their size have neither unit.
    p.column_mut(ids[1]).unwrap().units = "g".into();
    let t = run(&mut p, &ids[..1], spec.clone()).unwrap().table.unwrap();
    let unit = |name: &str| t.unit(0, at(&t, name)).to_string();
    assert_eq!(
        (unit("Sum of Weights"), unit("Mean"), unit("Mean Absolute Deviation")),
        ("g".into(), "V".into(), "V".into())
    );
    for sized in ["SD", "SEM", "Sum", "Variance", "SD times 2", "Corrected Sum of Squares", "Lower 95% CL of Mean"] {
        assert_eq!(unit(sized), "", "{sized}");
    }
    // The divisor WS takes the unit of the weights out of the variance, but not out of the SEM.
    let spec = StatisticsSpec { divisor: VarianceDivisor::Ws, ..spec };
    let t = run(&mut p, &ids[..1], spec).unwrap().table.unwrap();
    let unit = |name: &str| t.unit(0, at(&t, name)).to_string();
    assert_eq!((unit("SD"), unit("Variance"), unit("Upper 95% CL of Mean")), ("V".into(), "V^2".into(), "V".into()));
    assert_eq!((unit("SEM"), unit("Corrected Sum of Squares")), (String::new(), String::new()));
}

#[test]
fn the_divisor_and_the_quantities_that_cannot_be_computed_leave_a_note() {
    let (mut p, _, ids) = sheet(&[&[9.0, 0.0, 2.0, 1.0, -1.0]]);
    // The data range starts at row 2: the index counts from there.
    p.column_mut(ids[0]).unwrap().data_range = Some(DataRange { begin: 1, end: Some(3) });
    let r = run(&mut p, &ids, StatisticsSpec { divisor: VarianceDivisor::Ws, ..every() }).unwrap();
    let t = r.table.unwrap();
    let value = |name: &str| t.rows[0].1[at(&t, name)];
    assert!((value("Variance") - 2.0 / 3.0).abs() < 1e-15);
    assert!(value("Skewness").is_nan() && value("Kurtosis").is_nan() && value("SEM").is_nan());
    // Of 0, 2 and 1 the geometric SD takes 2 and 1, with the divisor n.
    assert!((value("Geometric SD") - (2f64.ln() / 2.0).exp()).abs() < 1e-15);
    assert_eq!((value("Geometric Mean"), value("Harmonic Mean"), value("Index of Maximum")), (0.0, 0.0, 2.0));
    for part in ["index counts from row 2", "1 value(s) at or below 0", "divisor WS", "as in Origin"] {
        assert!(r.notes.iter().any(|n| n.contains(part)), "{part}: {:?}", r.notes);
    }
    // The default says nothing.
    assert!(run(&mut p, &ids, StatisticsSpec::default()).unwrap().notes.is_empty());
}

#[test]
fn rows_have_the_same_quantities() {
    let nan = f64::NAN;
    let (mut p, book, ids) = sheet(&[&[1.0, 5.0, nan, 4.0], &[4.0, nan, nan, -1.0], &[4.0, 2.0]]);
    for id in &ids {
        p.column_mut(*id).unwrap().units = "V".into();
    }
    let more = StatQuantities::of(&StatQuantity::ALL);
    let spec = RowStatsSpec { mean: false, sd: false, missing: true, more, ..Default::default() };
    p.analyze(&Request { columns: ids, rows: RowRange::All, tool: Tool::RowStatistics(spec) }).unwrap();
    let columns = &p.workbook(book).unwrap().sheets[0].columns;
    let named = |name: &str| columns.iter().find(|c| c.long_name == name).unwrap_or_else(|| panic!("{name}"));
    let near = |name: &str, want: [f64; 4]| {
        for (g, w) in named(name).numeric().unwrap().iter().zip(want) {
            assert!(g.is_nan() && w.is_nan() || (g - w).abs() < 1e-12, "{name}: {g} {w}");
        }
    };
    near("Number of Missing Values", [0.0, 1.0, nan, 1.0]);
    // No value twice in a row: no mode.
    near("Mode", [4.0, nan, nan, nan]);
    near("Range", [3.0, 3.0, nan, 5.0]);
    // The place among the chosen columns.
    near("Index of Minimum", [1.0, 3.0, nan, 2.0]);
    near("Variance", [3.0, 4.5, nan, 12.5]);
    near("Geometric Mean", [16f64.cbrt(), 10f64.sqrt(), nan, nan]);
    assert_eq!((named("Variance").units.as_str(), named("CV").units.as_str()), ("V^2", ""));
    assert!(columns.iter().all(|c| c.long_name != "Sum of Weights"));
}

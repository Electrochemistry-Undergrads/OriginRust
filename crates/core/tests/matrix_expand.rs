//! Convert to Matrix > Expand (T818) against `tests/data/matrix_expand.json`, which
//! `tools/matrix-expand-ref.py` checks with its own code. Not measured in Origin.

use argos_core::column::{Column, ColumnData, Designation};
use argos_core::matrix_convert::{W2mOptions, worksheet_to_matrix};
use argos_core::matrix_expand::{ExpandOptions, ExpandOrder, ExpandReport, expand_to_matrix, parse_factor};
use argos_core::{ColumnId, MatrixSheet, Project};
use serde_json::Value;
use std::collections::BTreeMap;

/// A column of the reference: Text when it holds only text, Text & Numeric when it holds both.
fn column(id: u64, cells: &Value) -> Column {
    let cells = cells.as_array().unwrap();
    let numbers: Vec<f64> = cells.iter().map(|v| v.as_f64().unwrap_or(f64::NAN)).collect();
    let texts: BTreeMap<usize, String> =
        cells.iter().enumerate().filter_map(|(r, v)| Some((r, v.as_str()?.to_string()))).collect();
    let data = if texts.is_empty() {
        ColumnData::numeric(numbers)
    } else if numbers.iter().all(|v| v.is_nan()) {
        ColumnData::text(cells.iter().map(|v| v.as_str().unwrap_or("").to_string()).collect())
    } else {
        ColumnData::mixed(numbers, texts)
    };
    Column::new(ColumnId(id), format!("C{id}"), Designation::Y, data)
}

fn bits(v: f64) -> Option<u64> {
    (!v.is_nan()).then(|| v.to_bits())
}

fn assert_cells(m: &MatrixSheet, expected: &Value, what: &str) {
    let rows = expected.as_array().unwrap();
    assert_eq!((m.rows, m.cols), (rows.len(), rows[0].as_array().unwrap().len()), "{what}: size");
    for (r, row) in rows.iter().enumerate() {
        for (c, v) in row.as_array().unwrap().iter().enumerate() {
            assert_eq!(bits(m.value(r, c)), v.as_f64().map(f64::to_bits), "{what}: row {r}, column {c}");
        }
    }
}

fn expand(
    columns: &[Column],
    factor: usize,
    order: ExpandOrder,
    trim: bool,
) -> Result<(MatrixSheet, ExpandReport), String> {
    let refs: Vec<&Column> = columns.iter().collect();
    expand_to_matrix(&refs, &ExpandOptions { factor, order, trim }, "M").map_err(|e| e.to_string())
}

#[test]
fn every_reference_case_agrees_bit_for_bit() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/data/matrix_expand.json");
    let fixture: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let (mut made, mut refused) = (0, 0);
    for case in fixture["cases"].as_array().unwrap() {
        let name = case["name"].as_str().unwrap();
        let order = match case["order"].as_str().unwrap() {
            "rows" => ExpandOrder::Rows,
            _ => ExpandOrder::Columns,
        };
        let columns: Vec<Column> =
            case["columns"].as_array().unwrap().iter().enumerate().map(|(i, c)| column(i as u64 + 1, c)).collect();
        // The factor comes as the user types it, in the window and on the command line.
        let result = parse_factor(&case["expand"].to_string())
            .map_err(|e| e.to_string())
            .and_then(|f| Ok((f, expand(&columns, f, order, true)?)));
        if case["error"] == true {
            let message = result.expect_err(name);
            let expected = match name {
                "all_missing" => "the columns hold no numbers",
                "no_columns" => "there are no columns to convert",
                "too_large" => "is too large",
                _ => "a whole number of at least 1",
            };
            assert!(message.contains(expected), "{name}: {message}");
            refused += 1;
            continue;
        }
        let (factor, (m, _)) = result.unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_cells(&m, &case["matrix"], name);
        let range = |v: &Value| (v[0].as_f64().unwrap(), v[1].as_f64().unwrap());
        assert_eq!(((m.x_from, m.x_to), (m.y_from, m.y_to)), (range(&case["x"]), range(&case["y"])), "{name}: ranges");
        // Without the trim every cell stays, the empty rows and columns too.
        let full = case.get("before_trim").unwrap_or(&case["matrix"]);
        let (all, report) = expand(&columns, factor, order, false).unwrap();
        assert_cells(&all, full, &format!("{name}, not trimmed"));
        assert_eq!((report.rows_left_out, report.cols_left_out), (0, 0), "{name}");
        if factor == 1 {
            let refs: Vec<&Column> = columns.iter().collect();
            let direct = worksheet_to_matrix(&refs, &W2mOptions::default(), "M").unwrap();
            assert_eq!(m, direct, "{name}: a factor of 1 is Direct");
        }
        made += 1;
    }
    assert_eq!((made, refused), (24, 5), "every case was run");
}

#[test]
fn the_report_tells_what_did_not_fit() {
    let numbers = |id, v: &[f64]| Column::new(ColumnId(id), "A", Designation::Y, ColumnData::numeric(v.to_vec()));
    let even = [numbers(1, &[1.0, 2.0, 3.0, 4.0]), numbers(2, &[5.0, 6.0, 7.0, 8.0])];
    let (_, r) = expand(&even, 2, ExpandOrder::Rows, true).unwrap();
    assert!(r.notes().is_empty(), "nothing to tell: {:?}", r.notes());
    let (_, r) = expand(&even, 3, ExpandOrder::Rows, true).unwrap();
    assert_eq!(r.notes(), ["the last matrix row got only 1 of 3 worksheet rows, the rest is empty"]);
    // More columns than there are: one matrix column, whose empty end is left out.
    let (m, r) = expand(&even, 5, ExpandOrder::Columns, true).unwrap();
    assert_eq!((m.rows, m.cols, r.shape.rows), (8, 1, 20));
    assert_eq!(
        r.notes(),
        [
            "the last matrix column got only 2 of 5 worksheet columns, the rest is empty",
            "12 matrix rows without a number were left out"
        ]
    );
    let text = Column::new(
        ColumnId(3),
        "T",
        Designation::Y,
        ColumnData::text(vec!["12".into(), String::new(), "x".into(), String::new()]),
    );
    let mixed = Column::new(
        ColumnId(4),
        "M",
        Designation::Y,
        ColumnData::mixed(vec![1.0, f64::NAN, 3.0, 4.0], BTreeMap::from([(1, "n/a".to_string())])),
    );
    let (_, r) = expand(&[mixed, text], 2, ExpandOrder::Rows, true).unwrap();
    // Before the trim: 1 - - - / 3 - 4 -, so the third column moves left.
    assert_eq!(
        r.notes(),
        [
            "3 text cells became missing values",
            "2 matrix columns without a number were left out, so columns after a gap moved left"
        ]
    );
}

#[test]
fn a_large_worksheet_and_a_large_factor_stay_fast() {
    let rows = 1_000_000;
    let columns: Vec<Column> = (0..8)
        .map(|c| {
            let v = (0..rows).map(|r| (r * 8 + c) as f64).collect();
            Column::new(ColumnId(c as u64 + 1), "A", Designation::Y, ColumnData::numeric(v))
        })
        .collect();
    let start = std::time::Instant::now();
    for order in ExpandOrder::ALL {
        for factor in [2, 1000] {
            // 1000 columns of a million rows are over the limit, and are refused without being made.
            let result = expand(&columns, factor, order, true);
            if (factor, order) == (1000, ExpandOrder::Columns) {
                assert!(result.unwrap_err().contains("too large"));
                continue;
            }
            let (m, _) = result.unwrap();
            assert_eq!(m.rows * m.cols, 8 * rows);
            if order == ExpandOrder::Rows {
                assert!(m.values().iter().enumerate().all(|(i, v)| *v == i as f64), "row by row");
            }
        }
    }
    // Generous, for a slow machine with other work: the code needs well under a second when optimised.
    assert!(start.elapsed().as_secs() < 60, "{:?}", start.elapsed());
}

#[test]
fn the_project_makes_a_book_of_all_or_of_the_named_columns() {
    let mut p = Project::new();
    let book = p.add_workbook("wrapped");
    let ids: Vec<ColumnId> = [[1.0, 4.0], [2.0, 5.0], [3.0, 6.0]]
        .into_iter()
        .map(|v| p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap())
        .collect();
    p.workbook_mut(book).unwrap().sheets[0].columns[0].long_name = "Height".into();
    let opts = ExpandOptions { factor: 2, ..Default::default() };
    let (all, _) = p.worksheet_expand_to_matrix(book, 0, None, &opts).unwrap();
    let m = p.matrix_book(all).unwrap();
    assert_eq!((m.long_name.as_str(), m.sheets[0].z.long_name.as_str()), ("wrapped", "Height"));
    assert_eq!(m.sheets[0].values(), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    let (two, _) = p.worksheet_expand_to_matrix(book, 0, Some(&ids[1..]), &opts).unwrap();
    assert_eq!(p.matrix_book(two).unwrap().sheets[0].values(), [2.0, 3.0, 5.0, 6.0]);
    let before = p.clone();
    assert!(p.worksheet_expand_to_matrix(book, 0, None, &ExpandOptions { factor: 0, ..opts }).is_err());
    assert_eq!(p, before, "a refusal changes nothing");
}

#[test]
fn hidden_columns_filtered_rows_and_masked_cells_are_converted_like_the_rest() {
    let mut p = Project::new();
    let book = p.add_workbook("hidden");
    for v in [[1.0, 3.0], [2.0, 4.0]] {
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(v.to_vec())).unwrap();
    }
    let ws = &mut p.workbook_mut(book).unwrap().sheets[0];
    ws.columns[0].hidden = true;
    ws.columns[1].mask.insert(0);
    let keep = vec![false, true];
    ws.filter = Some(argos_core::rowfilter::RowFilter { condition: "col(A) > 2".into(), enabled: true, keep });
    let opts = ExpandOptions { factor: 2, ..Default::default() };
    let (id, report) = p.worksheet_expand_to_matrix(book, 0, None, &opts).unwrap();
    assert_eq!(p.matrix_book(id).unwrap().sheets[0].values(), [1.0, 2.0, 3.0, 4.0]);
    assert!(report.notes().is_empty());
}

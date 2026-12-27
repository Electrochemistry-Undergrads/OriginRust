//! Convert to Matrix > Expand (T818): what Origin's cases (`tests/data/origin/matrix_wexpand2m.json`, run by
//! `origin_cases`) cannot hold: text, filters, messages, size and the project's side.

use argos_core::column::{Column, ColumnData, Designation};
use argos_core::matrix_expand::{ExpandOptions, ExpandOrder, ExpandReport, expand_to_matrix};
use argos_core::{ColumnId, MatrixSheet, Project};
use std::collections::BTreeMap;

fn expand(columns: &[Column], factor: usize, order: ExpandOrder) -> Result<(MatrixSheet, ExpandReport), String> {
    let refs: Vec<&Column> = columns.iter().collect();
    expand_to_matrix(&refs, None, &ExpandOptions { factor, order }, "M").map_err(|e| e.to_string())
}

/// Measured: a sheet without any number still gives a matrix, all missing.
#[test]
fn a_sheet_without_numbers_gives_an_empty_matrix() {
    let c = |id| Column::new(ColumnId(id), "A", Designation::Y, ColumnData::numeric(vec![f64::NAN; 2]));
    let (m, r) = expand(&[c(1), c(2)], 2, ExpandOrder::Rows).unwrap();
    assert_eq!((m.rows, m.cols, m.x_from, m.x_to, m.y_from, m.y_to), (1, 4, 1.0, 10.0, 1.0, 10.0));
    assert!(m.values().iter().all(|v| v.is_nan()) && r.notes().is_empty());
}

#[test]
fn the_report_tells_what_did_not_fit() {
    let numbers = |id, v: &[f64]| Column::new(ColumnId(id), "A", Designation::Y, ColumnData::numeric(v.to_vec()));
    let even = [numbers(1, &[1.0, 2.0, 3.0, 4.0]), numbers(2, &[5.0, 6.0, 7.0, 8.0])];
    let (_, r) = expand(&even, 2, ExpandOrder::Rows).unwrap();
    assert!(r.notes().is_empty(), "nothing to tell: {:?}", r.notes());
    let (_, r) = expand(&even, 3, ExpandOrder::Rows).unwrap();
    assert_eq!(r.notes(), ["the last matrix row got only 1 of 3 worksheet rows, the rest is empty"]);
    // More columns than there are: one matrix column, whose empty end stays.
    let (m, r) = expand(&even, 5, ExpandOrder::Columns).unwrap();
    assert_eq!((m.rows, m.cols), (20, 1));
    assert_eq!(r.notes(), ["the last matrix column got only 2 of 5 worksheet columns, the rest is empty"]);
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
    let (m, r) = expand(&[mixed, text], 2, ExpandOrder::Rows).unwrap();
    assert_eq!(r.notes(), ["3 text cells became missing values"]);
    assert_eq!((m.rows, m.cols, m.value(1, 0), m.value(1, 2)), (2, 4, 3.0, 4.0), "empty columns stay");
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
            let result = expand(&columns, factor, order);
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
    assert_eq!(
        (m.long_name.as_str(), m.sheets[0].name.as_str(), m.sheets[0].z.long_name.as_str()),
        ("wrapped", "ExpandMat1", "")
    );
    assert_eq!(m.sheets[0].values(), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    let (two, _) = p.worksheet_expand_to_matrix(book, 0, Some(&ids[1..]), &opts).unwrap();
    assert_eq!(p.matrix_book(two).unwrap().sheets[0].values(), [2.0, 3.0, 5.0, 6.0]);
    let before = p.clone();
    assert!(p.worksheet_expand_to_matrix(book, 0, None, &ExpandOptions { factor: 0, ..opts }).is_err());
    assert_eq!(p, before, "a refusal changes nothing");
}

/// Measured: hidden columns are used, rows that a filter hides are not, and the groups are made of the rows left.
#[test]
fn hidden_columns_and_masked_cells_are_converted_and_filtered_rows_are_skipped() {
    let mut p = Project::new();
    let book = p.add_workbook("hidden");
    for k in [0.0, 10.0] {
        let v = (1..=6).map(|r| k + r as f64).collect();
        p.add_column(book, 0, Designation::Y, ColumnData::numeric(v)).unwrap();
    }
    let ws = &mut p.workbook_mut(book).unwrap().sheets[0];
    ws.columns[0].hidden = true;
    ws.columns[1].mask.insert(1);
    let keep = vec![false, true, false, true, true, false];
    ws.filter = Some(argos_core::rowfilter::RowFilter { condition: "col(A) > 1".into(), enabled: true, keep });
    let opts = ExpandOptions { factor: 2, ..Default::default() };
    let (id, report) = p.worksheet_expand_to_matrix(book, 0, None, &opts).unwrap();
    let m = &p.matrix_book(id).unwrap().sheets[0];
    assert_eq!((m.rows, m.cols), (2, 4));
    assert_eq!(&m.values()[..6], [2.0, 12.0, 4.0, 14.0, 5.0, 15.0]);
    assert!(m.values()[6..].iter().all(|v| v.is_nan()));
    assert_eq!(report.notes(), ["the last matrix row got only 1 of 2 worksheet rows, the rest is empty"]);
}

/// Direct with a filter, against what Origin's `w2m` gave (2026-12-24): the rows shown, the ranges, the labels.
#[test]
fn direct_skips_filtered_rows_as_origin_does() {
    use argos_core::matrix_convert::{LabelSource, W2mOptions, XyLayout, shown_rows_to_matrix};
    let nan = f64::NAN;
    let sheet = |v: [[f64; 5]; 3]| -> Vec<Column> {
        (1..)
            .zip(v)
            .map(|(id, v)| Column::new(ColumnId(id), "C", Designation::Y, ColumnData::numeric(v.to_vec())))
            .collect()
    };
    let run = |cols: &[Column], shown: &[usize], opts: &W2mOptions| {
        shown_rows_to_matrix(&cols.iter().collect::<Vec<_>>(), Some(shown), opts, "M").map_err(|e| e.to_string())
    };
    let ranges = |m: &MatrixSheet| (m.x_from, m.x_to, m.y_from, m.y_to);
    let plain = sheet([[1.0, 2.0, 3.0, 4.0, 5.0], [11.0, 12.0, nan, 14.0, 15.0], [21.0, 22.0, nan, 24.0, 25.0]]);
    let m = run(&plain, &[1, 3], &W2mOptions::default()).unwrap();
    assert_eq!((m.rows, m.cols, ranges(&m)), (2, 3, (1.0, 3.0, 1.0, 4.0)));
    assert_eq!(m.values(), [2.0, 12.0, 22.0, 4.0, 14.0, 24.0]);
    let m = run(&plain, &[1, 2, 3, 4], &W2mOptions { trim: false, ..Default::default() }).unwrap();
    assert_eq!((m.rows, ranges(&m)), (4, (1.0, 3.0, 1.0, 5.0)));
    assert!(run(&plain, &[], &W2mOptions::default()).unwrap_err().contains("hides every row"));

    let labels = W2mOptions { layout: XyLayout::XAcrossColumns, labels: LabelSource::FirstRow, ..Default::default() };
    let m = run(&plain, &[1, 2, 3, 4], &labels).unwrap();
    assert_eq!((m.rows, ranges(&m), m.value(0, 0)), (4, (2.0, 22.0, 1.0, 4.0), 2.0), "row 2 is label and data");

    let both = W2mOptions { coords_in_first_column: true, ..labels };
    let coords = sheet([[0.0, 10.0, 20.0, 30.0, 40.0], [1.0, 11.0, 21.0, 31.0, 41.0], [2.0, 12.0, 22.0, 32.0, 42.0]]);
    let m = run(&coords, &[1, 2, 3], &both).unwrap();
    assert_eq!((m.rows, ranges(&m)), (3, (11.0, 12.0, 10.0, 30.0)));
    assert!(run(&coords, &[0, 1, 3, 4], &both).unwrap_err().contains("not evenly spaced"), "10, 30, 40");
    let column = W2mOptions { labels: LabelSource::None, ..both };
    let m = run(&coords, &[0, 1, 2], &column).unwrap();
    assert_eq!((m.rows, ranges(&m)), (3, (1.0, 2.0, 0.0, 20.0)));
    let m = run(&coords, &[0, 1, 2], &W2mOptions { layout: XyLayout::YAcrossColumns, ..column }).unwrap();
    assert_eq!(((m.rows, m.cols), ranges(&m)), ((2, 3), (0.0, 20.0, 1.0, 2.0)));
    assert_eq!(m.values(), [1.0, 11.0, 21.0, 2.0, 12.0, 22.0]);
}

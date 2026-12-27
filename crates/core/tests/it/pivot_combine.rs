//! Pivot Table's "Others" against the same merge done with pandas (`data/pivot_combine.json`, made by
//! `tools/pivot-combine-ref.py`).

use argos_core::ColumnId;
use argos_core::pivot::{Combine, CombineMode, Key, Method, PivotOptions, Record, Sort, build};
use serde_json::Value;

fn numbers(v: &Value) -> Vec<f64> {
    v.as_array().unwrap().iter().map(|x| x.as_f64().unwrap_or(f64::NAN)).collect()
}

fn same(a: &[f64], b: &[f64], what: &str) {
    assert_eq!(a.len(), b.len(), "{what}");
    for (x, y) in a.iter().zip(b) {
        assert!(x.is_nan() && y.is_nan() || (x - y).abs() <= 1e-9 * y.abs().max(1.0), "{what}: {a:?} != {b:?}");
    }
}

#[test]
fn combined_tables_agree_with_pandas() {
    let data: Value = serde_json::from_str(include_str!("../data/pivot_combine.json")).unwrap();
    let text = |v: &Value| Key::Text(v.as_str().unwrap().to_string());
    let records: Vec<Record> = data["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (vec![text(&r[0])], text(&r[1]), r[2].as_f64().unwrap_or(f64::NAN)))
        .collect();
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 40);
    for case in cases {
        let name = |k: &str| case[k].as_str().unwrap();
        let method = *Method::ALL.iter().find(|m| m.label().eq_ignore_ascii_case(name("method"))).unwrap();
        let combine = if name("direction") == "column" { Combine::Column } else { Combine::Row };
        let mode = match name("mode") {
            "percent" => CombineMode::PercentOfTotal,
            "ref-percent" => CombineMode::PercentOfReference,
            "top" => CombineMode::TopOfTotal,
            _ => CombineMode::TopOfReference,
        };
        let o = PivotOptions {
            method,
            combine,
            mode,
            threshold: case["threshold"].as_f64(),
            reference: name("reference").to_string(),
            row_totals: true,
            column_totals: true,
            sort_rows: Sort::LabelsAscending,
            ..PivotOptions::new(vec![ColumnId(1)], ColumnId(2), Some(ColumnId(3)))
        };
        let what = format!("{} {} {}", name("method"), name("direction"), name("mode"));
        let t = build(&records, &o).unwrap();
        let labels = |v: &Value| -> Vec<String> {
            v.as_array().unwrap().iter().map(|s| s.as_str().unwrap().to_string()).collect()
        };
        let rows: Vec<String> = t.rows.iter().map(|k| k[0].label()).collect();
        let columns: Vec<String> = t.columns.iter().map(Key::label).collect();
        assert_eq!(rows, labels(&case["rows"]), "{what}");
        assert_eq!(columns, labels(&case["columns"]), "{what}");
        for (r, row) in case["cells"].as_array().unwrap().iter().enumerate() {
            same(&t.cells[r], &numbers(row), &what);
        }
        same(t.row_totals.as_ref().unwrap(), &numbers(&case["row_totals"]), &what);
        same(t.column_totals.as_ref().unwrap(), &numbers(&case["column_totals"]), &what);
        same(&[t.grand_total.unwrap()], &[case["grand"].as_f64().unwrap()], &what);
    }
}

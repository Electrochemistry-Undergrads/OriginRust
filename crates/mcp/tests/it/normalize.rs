//! `analyze` with normalize's reference methods (T260): `cell` divides by one cell of a reference
//! column, `ref` scales to a statistic of it. The numbers are those of the window and the command line.

use argos_mcp::Server;
use argos_mcp::roots::Roots;
use serde_json::{Value, json};
use std::path::PathBuf;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("argos-mcp-normalize-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p.canonicalize().unwrap())
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn call(s: &mut Server, name: &str, args: Value) -> Value {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let out = s.handle_line(&line.to_string()).expect("a reply");
    let v: Value = serde_json::from_str(&out).unwrap();
    v["result"].clone()
}

fn text(r: &Value) -> String {
    r["content"][0]["text"].as_str().unwrap_or("").to_string()
}

fn payload(r: &Value) -> Value {
    assert_eq!(r["isError"], false, "{r}");
    serde_json::from_str(&text(r)).unwrap()
}

fn number(v: &Value) -> f64 {
    v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(f64::NAN)
}

#[test]
fn normalize_cell_and_ref_divide_and_match_a_reference_statistic() {
    let dir = Dir::new("ref");
    // Column A is 1, 2, 3, 4, 6 (short name B: the sheet's short name A is the X column); the reference R
    // is 1, 4, 2, 8, 3, so its row 2 is 4.
    std::fs::write(dir.0.join("data.csv"), "X,A,R\n1,1,1\n2,2,4\n3,3,2\n4,4,8\n5,6,3\n").unwrap();
    let mut s = Server::new(Roots::new(std::slice::from_ref(&dir.0)).unwrap());
    payload(&call(&mut s, "import_files", json!({"files": ["data.csv"]})));

    let r = payload(&call(
        &mut s,
        "analyze",
        json!({"tool": "normalize", "columns": ["B"], "options": {"method": "cell", "reference": "R", "row": 2}}),
    ));
    // The result goes next to the input, in the same sheet: one of its columns holds the quotients.
    let sheet = r["sheet"].as_str().unwrap().to_string();
    let read = payload(&call(&mut s, "read_columns", json!({"sheet": sheet, "limit": 100})));
    let rows = read["rows"].as_array().unwrap();
    let want = [0.25, 0.5, 0.75, 1.0, 1.5];
    let found = (0..rows[0].as_array().unwrap().len())
        .any(|c| rows.len() == want.len() && rows.iter().zip(want).all(|(row, w)| (number(&row[c]) - w).abs() < 1e-9));
    assert!(found, "no column holds A divided by the reference cell: {read}");

    // Method ref: A scaled so that its maximum (6) becomes the maximum of R (8): y * 8 / 6.
    let r = payload(&call(
        &mut s,
        "analyze",
        json!({"tool": "normalize", "columns": ["B"], "options": {"method": "ref", "reference": "R", "stat": "max"}}),
    ));
    let sheet = r["sheet"].as_str().unwrap().to_string();
    let read = payload(&call(&mut s, "read_columns", json!({"sheet": sheet, "limit": 100})));
    let rows = read["rows"].as_array().unwrap();
    let want: Vec<f64> = [1.0, 2.0, 3.0, 4.0, 6.0].iter().map(|y| y * 8.0 / 6.0).collect();
    let found = (0..rows[0].as_array().unwrap().len())
        .any(|c| rows.len() == want.len() && rows.iter().zip(&want).all(|(row, w)| (number(&row[c]) - w).abs() < 1e-9));
    assert!(found, "no column holds A scaled to the reference maximum: {read}");

    // An option that the method does not use is refused by name.
    let e = text(&call(
        &mut s,
        "analyze",
        json!({"tool": "normalize", "columns": ["B"], "options": {"method": "ref", "reference": "R", "row": 3}}),
    ));
    assert!(e.contains("\"row\"") && e.contains("method cell"), "{e}");

    // A reference cell row that does not exist, and a missing reference, are refused by name.
    let e = text(&call(
        &mut s,
        "analyze",
        json!({"tool": "normalize", "columns": ["B"], "options": {"method": "cell", "row": 2}}),
    ));
    assert!(e.contains("\"reference\""), "{e}");
    let e = text(&call(
        &mut s,
        "analyze",
        json!({"tool": "normalize", "columns": ["B"], "options": {"method": "cell", "reference": "R", "row": 0}}),
    ));
    assert!(e.contains("counts from 1"), "{e}");
}

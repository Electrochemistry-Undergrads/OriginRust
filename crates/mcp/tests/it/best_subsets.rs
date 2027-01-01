//! The fit tool's best subset options (T347): `force` and `max_predictors` in `options`, with `regress` and
//! `best_subsets`, reach the fit; without `best_subsets` they are refused.
use argos_core::{ColumnData, Designation, Project};
use argos_mcp::{Server, roots::Roots};
use serde_json::{Value, json};
use std::path::PathBuf;

struct Dir(PathBuf);
impl Dir {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!("argos-mcp-best-subsets-{tag}-{}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        Self(p.canonicalize().unwrap())
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn call(server: &mut Server, name: &str, arguments: Value) -> Value {
    let request = json!({"jsonrpc":"2.0", "id":1, "method":"tools/call", "params":{"name":name,"arguments":arguments}});
    let response: Value = serde_json::from_str(&server.handle_line(&request.to_string()).unwrap()).unwrap();
    response["result"].clone()
}
fn payload(result: &Value) -> Value {
    assert_eq!(result["isError"], false, "{result}");
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap()).unwrap()
}
/// Three candidates a, b, c and the response y, as worksheet columns with these short names.
fn server(dir: &Dir) -> Server {
    let mut p = Project::new();
    let book = p.add_workbook("Synthetic");
    let n = 30;
    let a: Vec<f64> = (0..n).map(|i| f64::from(i) / 3.0).collect();
    let b: Vec<f64> = (0..n).map(|i| (f64::from(i) * 1.7).sin()).collect();
    let c: Vec<f64> = (0..n).map(|i| (f64::from(i) * 0.4).cos() * 2.0).collect();
    let y: Vec<f64> = (0..n as usize).map(|i| 3.0 + 1.5 * a[i] + 0.8 * c[i] + 0.02 * (i as f64 * 5.1).sin()).collect();
    for (name, values) in [("a", a), ("b", b), ("c", c), ("y", y)] {
        let id = p.add_column(book, 0, Designation::Y, ColumnData::numeric(values)).unwrap();
        p.column_mut(id).unwrap().short_name = name.into();
    }
    argos_io::project_file::save(&p, &dir.0.join("input.argos")).unwrap();
    let mut s = Server::new(Roots::new(std::slice::from_ref(&dir.0)).unwrap());
    payload(&call(&mut s, "open_project", json!({"path": "input.argos"})));
    s
}

#[test]
fn the_fit_options_force_a_predictor_and_limit_the_size() {
    let dir = Dir::new("force");
    let mut s = server(&dir);
    let args = json!({"y": ["y"], "options": {
        "best_subsets": true, "regress": ["a", "b", "c"], "force": ["b"], "max_predictors": 2
    }});
    let out = payload(&call(&mut s, "fit", args));
    let table = &out["best_subsets"]["table"];
    let rows = table["rows"].as_array().unwrap();
    // The subsets with b and at most two predictors: {b}, {a, b} and {b, c}.
    assert_eq!(rows.len(), 3, "{out}");
    for row in rows {
        assert!(row[0].as_str().unwrap().contains('b'), "{row}");
        assert!(row[1].as_f64().unwrap() <= 2.0, "{row}");
    }
}

#[test]
fn the_fit_options_refuse_force_and_the_size_without_best_subsets() {
    let dir = Dir::new("refused");
    let mut s = server(&dir);
    let force = json!({"y": ["y"], "options": {"regress": ["a", "b", "c"], "force": ["b"]}});
    let result = call(&mut s, "fit", force);
    assert_eq!(result["isError"], true, "{result}");
    assert!(result.to_string().contains("best_subsets"), "{result}");
    let size = json!({"y": ["y"], "options": {"regress": ["a", "b", "c"], "max_predictors": 2}});
    let result = call(&mut s, "fit", size);
    assert_eq!(result["isError"], true, "{result}");
    assert!(result.to_string().contains("best_subsets"), "{result}");
}

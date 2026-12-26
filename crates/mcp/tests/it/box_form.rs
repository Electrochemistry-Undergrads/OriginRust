//! The `plot` tool's box chart options (T783), driven over the protocol.

use argos_core::box_form::{BoxStyle, RangeKind};
use argos_mcp::Server;
use argos_mcp::roots::Roots;
use serde_json::{Value, json};

fn call(s: &mut Server, name: &str, args: Value) -> (bool, String) {
    let line = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": name, "arguments": args}});
    let reply: Value = serde_json::from_str(&s.handle_line(&line.to_string()).expect("a reply")).unwrap();
    let r = &reply["result"];
    (r["isError"] == false, r["content"][0]["text"].as_str().unwrap_or("").to_string())
}

#[test]
fn a_box_chart_takes_its_ranges_and_a_wrong_one_makes_no_graph() {
    let root = std::env::temp_dir().join(format!("argos-mcp-box-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(root.join("d.csv"), "A,B\n1,2\n2,4\n3,6\n4,8\n5,9\n").unwrap();
    let mut s = Server::new(Roots::new(std::slice::from_ref(&root)).unwrap());
    assert!(call(&mut s, "import_files", json!({"files": ["d.csv"]})).0);

    let wrong = json!({"template": "box", "y": ["B"], "style": {"whisker_range": "ci:200"}});
    let (ok, text) = call(&mut s, "plot", wrong);
    assert!(!ok && text.contains("whisker_range: needs a number"), "{text}");
    let style = json!({"box_style": "notched", "whisker_range": "min-max", "box_width": "60", "box_percentiles": "median",
        "box_outliers": "none", "box_connect": "median"});
    let (ok, text) = call(&mut s, "plot", json!({"template": "box", "y": ["A", "B"], "style": style}));
    assert!(ok, "{text}");
    let bar = json!({"graph": "Graph1", "style": {"box_bar": "mean", "box_error": "+se:2"}});
    let (ok, text) = call(&mut s, "plot", bar);
    assert!(ok, "{text}");
    let (ok, text) = call(&mut s, "save_project", json!({"path": "p.argos"}));
    assert!(ok, "{text}");
    let project = argos_io::project_file::load(&root.join("p.argos")).unwrap();
    assert_eq!(project.graphs().count(), 1);
    let form = &project.graphs().next().unwrap().layers[0].plots[1].decor.boxes.form;
    assert_eq!((form.style, form.whisker.kind, form.width_pct), (BoxStyle::Notched, RangeKind::MinMax, 60.0));
    assert!(!form.outliers.show && form.marks.median.is_some() && form.connect.median.is_some());
    let bar = form.bar.unwrap();
    assert_eq!((bar.error.kind, bar.error.coef), (RangeKind::Se, 2.0));
    let _ = std::fs::remove_dir_all(&root);
}

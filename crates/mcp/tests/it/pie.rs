//! The `plot` tool's pie options (T837), driven over the protocol.

use argos_core::graph::PieStyle;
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
fn the_pie_options_take_their_names_in_one_call_and_a_wrong_one_makes_no_graph() {
    let root = std::env::temp_dir().join(format!("argos-mcp-pie-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(root.join("p.csv"), "name,v\nA,3\nB,5\nC,2\nD,7\nE,4\n").unwrap();
    let mut s = Server::new(Roots::new(std::slice::from_ref(&root)).unwrap());
    assert!(call(&mut s, "import_files", json!({"files": ["p.csv"]})).0);

    let style = json!({"pie_start": 75, "pie_ccw": true, "pie_view": 60, "pie_thickness": 20,
        "pie_explode": [2, 4], "pie_displacement": 20, "pie_labels": "category,value"});
    let (ok, text) = call(&mut s, "plot", json!({"template": "pie-bw", "y": ["v"], "style": style}));
    assert!(ok, "{text}");
    let (ok, text) = call(&mut s, "save_project", json!({"path": "pie.argos"}));
    assert!(ok, "{text}");
    let project = argos_io::project_file::load(&root.join("pie.argos")).unwrap();
    let p = &project.graphs().next().unwrap().layers[0].plots[0].pie;
    assert_eq!(
        p,
        &PieStyle {
            start_azimuth_deg: Some(75.0),
            counter_clockwise: true,
            view_angle_deg: Some(60.0),
            thickness_pct: Some(20.0),
            explode: vec![1, 3],
            displacement_pct: 20.0,
            // The labels (T837): the category and the value, without the percentage.
            label_value: true,
            label_percent: false,
            label_category: true,
        }
    );
    let (ok, text) = call(&mut s, "plot", json!({"template": "pie-bw", "y": ["v"], "style": {"pie_view": 5}}));
    assert!(!ok && text.contains("between 10 and 90"), "{text}");
    let (ok, text) = call(&mut s, "plot", json!({"template": "pie-bw", "y": ["v"], "style": {"pie_explode": [9]}}));
    assert!(!ok && text.contains("row 9 is not a slice"), "{text}");
}

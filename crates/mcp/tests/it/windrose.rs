//! The `plot` tool's wind rose options (T807), driven over the protocol.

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
fn a_wind_rose_takes_its_options_and_writes_the_sheet() {
    let root = std::env::temp_dir().join(format!("argos-mcp-windrose-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    std::fs::write(root.join("w.csv"), "Direction,Speed\n0,0\n90,3\n180,9\n").unwrap();
    let mut s = Server::new(Roots::new(std::slice::from_ref(&root)).unwrap());
    assert!(call(&mut s, "import_files", json!({"files": ["w.csv"]})).0);

    let style = json!({"wind_sectors": 8, "wind_labels": 4, "wind_ends": "5", "wind_percent": true,
        "wind_calm_circle": true, "wind_subtotal": true});
    let (ok, text) = call(&mut s, "plot", json!({"template": "wind-rose-raw", "y": ["Speed"], "style": style}));
    assert!(ok, "{text}");
    let (ok, text) = call(&mut s, "save_project", json!({"path": "p.argos"}));
    assert!(ok, "{text}");
    let project = argos_io::project_file::load(&root.join("p.argos")).unwrap();
    assert_eq!(project.graphs().next().unwrap().layers[0].plots.len(), 2);
    let sheet = &project.workbooks().next().unwrap().sheets[1];
    assert_eq!((sheet.name.as_str(), sheet.columns[0].data.len()), ("WindRose1", 8));

    let (ok, text) =
        call(&mut s, "plot", json!({"template": "wind-rose-raw", "y": ["Speed"], "style": {"wind_sectors": 1}}));
    assert!(!ok && text.contains("from 2 to 360"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

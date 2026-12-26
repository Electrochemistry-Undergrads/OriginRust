//! The `plot` tool's 2D kernel density options (T782), driven over the protocol.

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
fn a_2d_kernel_density_takes_its_settings_and_makes_the_matrix_book() {
    let root = std::env::temp_dir().join(format!("argos-mcp-kde2d-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let rows: String = (0..60).map(|i| format!("{},{}\n", i * 37 % 61, i * 23 % 59)).collect();
    std::fs::write(root.join("d.csv"), format!("x,y\n{rows}")).unwrap();
    let mut s = Server::new(Roots::new(std::slice::from_ref(&root)).unwrap());
    assert!(call(&mut s, "import_files", json!({"files": ["d.csv"]})).0);

    let style = json!({"kde_method": "thumb", "kde_density": "binned", "kde_grid": 24, "kde_points": "5",
        "kde_interpolate": true, "kde_type": "image", "kde_x_min": -20, "kde_matrix": true});
    let (ok, text) = call(&mut s, "plot", json!({"template": "kde-2d", "y": ["y"], "style": style}));
    assert!(ok, "{text}");
    let (ok, text) = call(&mut s, "save_project", json!({"path": "p.argos"}));
    assert!(ok, "{text}");
    let project = argos_io::project_file::load(&root.join("p.argos")).unwrap();
    let k = project.graphs().next().unwrap().layers[0].plots[0].decor.kde2d.unwrap();
    assert_eq!((k.grid, k.x_min, k.interpolate, k.fourth_root), (24, Some(-20.0), true, true));
    assert_eq!(project.matrix_books().next().unwrap().sheets[0].rows, 24);

    let (ok, text) = call(&mut s, "plot", json!({"template": "kde-2d", "y": ["y"], "style": {"kde_grid": 2}}));
    assert!(!ok && text.contains("from 4 to 512"), "{text}");
    let _ = std::fs::remove_dir_all(&root);
}

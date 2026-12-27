//! `argos import` of an Ivium potentiostat file (T741).

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-ivium-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn argos(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_argos")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Imports `bytes` under `name` and returns the saved project.
fn import(tag: &str, name: &str, bytes: &[u8]) -> argos_core::Project {
    let dir = scratch(tag);
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    let out_path = dir.join("out.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    argos_io::project_file::load(&out_path).unwrap()
}

#[test]
fn an_ivium_file_imports_one_sheet_per_data_set() {
    let set = "Method=Impedance\r\nTitle=Test\r\nprimary_data\r\n3\r\n2\r\n10 -5 1000\r\n20 -2 100\r\n";
    let bytes = format!("\0\0H\0\r\n{set}{set}\0\0\r\n");
    // The extension may be in upper case.
    let p = import("import", "cell.IDS", bytes.as_bytes());
    let book = p.workbooks().next().unwrap();
    let names: Vec<&str> = book.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Test", "Test_2"]);
    let s = &book.sheets[1];
    assert_eq!(s.columns[1].numeric().unwrap(), [-5.0, -2.0]);
    assert_eq!((s.columns[0].long_name.as_str(), s.columns[2].units.as_str()), ("Z'", "Hz"));
    assert_eq!(book.source.as_ref().unwrap().importer, "ivium");
}

#[test]
fn an_idf_file_without_data_sets_is_read_as_text() {
    let p = import("other", "building.idf", b"x,y\n1,2\n3,4\n");
    let book = p.workbooks().next().unwrap();
    assert_eq!(book.source.as_ref().unwrap().importer, "ascii");
    assert_eq!(book.sheets[0].columns[1].numeric().unwrap(), [2.0, 4.0]);
}

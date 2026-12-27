//! `argos import` of a KaleidaGraph data file (T661): a column per KaleidaGraph column, named after it.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-kgraph-{tag}-{}", std::process::id()));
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

#[test]
fn a_kaleidagraph_file_imports_its_columns() {
    // Version 12, two double columns "t" and "y" of two rows (big-endian).
    let mut f = 12i16.to_be_bytes().to_vec();
    f.extend(2i16.to_be_bytes());
    f.resize(512, 0);
    f.extend(2i32.to_be_bytes());
    f.extend(2i32.to_be_bytes());
    f.extend(3i16.to_be_bytes());
    f.extend(3i16.to_be_bytes());
    f.extend([0u8; 80]);
    for (values, name) in [([0.5f64, 1.0], "t"), ([4.0, -2.5], "y")] {
        values.iter().for_each(|v| f.extend(v.to_be_bytes()));
        f.extend([0u8; 4]);
        f.extend([12, 0, 0, 0, 3, 0, 0, 0]);
        let mut n = name.as_bytes().to_vec();
        n.resize(128, 0);
        f.extend(n);
    }
    let dir = scratch("import");
    let path = dir.join("data.qda");
    std::fs::write(&path, f).unwrap();
    let out_path = dir.join("data.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.columns[0].long_name, "t");
    assert_eq!(s.columns[1].long_name, "y");
    assert_eq!(s.columns[1].numeric().unwrap(), [4.0, -2.5]);
}

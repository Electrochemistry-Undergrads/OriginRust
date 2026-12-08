//! `sheaf import` of a MATLAB MAT-file (T653): a column per matrix column named `<variable> <j>`.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-matlab-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn sheaf(args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_sheaf")).args(args).output().expect("the program starts");
    (
        out.status.success(),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

fn el(kind: u32, data: &[u8]) -> Vec<u8> {
    let mut out = kind.to_le_bytes().to_vec();
    out.extend((data.len() as u32).to_le_bytes());
    out.extend(data);
    while !out.len().is_multiple_of(8) {
        out.push(0);
    }
    out
}

#[test]
fn a_mat_file_imports_its_matrix_columns() {
    // y = [0.5 1; 1.5 2] (double, 2 x 2): columns y 1 and y 2.
    let mut b = b"MATLAB 5.0 MAT-file, made by hand".to_vec();
    b.resize(116, b' ');
    b.extend([0u8; 8]);
    b.extend([0x00, 0x01]);
    b.extend(b"IM");
    let mut body = el(6, &[6u32.to_le_bytes(), 0u32.to_le_bytes()].concat());
    body.extend(el(5, &[2i32.to_le_bytes(), 2i32.to_le_bytes()].concat()));
    body.extend(el(1, b"y"));
    body.extend(el(9, &[0.5f64, 1.5, 1.0, 2.0].iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()));
    b.extend(el(14, &body));
    let dir = scratch("import");
    let path = dir.join("pair.mat");
    std::fs::write(&path, b).unwrap();
    let out_path = dir.join("pair.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.columns[0].long_name, "y 1");
    assert_eq!(s.columns[1].numeric().unwrap(), [1.0, 2.0]);
}

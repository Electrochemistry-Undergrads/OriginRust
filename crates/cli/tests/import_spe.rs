//! `argos import` of a Princeton Instruments SPE file (T654): one Y column of the strip's values, as Origin 2016.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-spe-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn an_spe_strip_imports_as_one_y_column() {
    let mut bytes = vec![0u8; 4100];
    bytes[42..44].copy_from_slice(&3u16.to_le_bytes());
    bytes[108..110].copy_from_slice(&3i16.to_le_bytes());
    bytes[656..658].copy_from_slice(&1u16.to_le_bytes());
    bytes[1446..1450].copy_from_slice(&1i32.to_le_bytes());
    bytes[1992..1996].copy_from_slice(&2.5f32.to_le_bytes());
    for v in [7u16, 300, 65535] {
        bytes.extend(v.to_le_bytes());
    }
    let dir = scratch("import");
    let path = dir.join("strip.spe");
    std::fs::write(&path, bytes).unwrap();
    let out_path = dir.join("strip.argos");
    let out = Command::new(env!("CARGO_BIN_EXE_argos"))
        .args(["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()])
        .output()
        .expect("the program starts");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "strip");
    assert_eq!(s.columns.len(), 1);
    assert_eq!(s.columns[0].numeric().unwrap(), [7.0, 300.0, 65535.0]);
}

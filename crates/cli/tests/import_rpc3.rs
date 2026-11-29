//! `sheaf import` of an MTS RPC III time-history file (T517): a Time column and one column per channel.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-rpc3-{tag}-{}", std::process::id()));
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

#[test]
fn an_rpc3_file_imports_as_time_and_channels() {
    let records = [
        ("FORMAT", "BINARY_IEEE_LITTLE_END"),
        ("NUM_HEADER_BLOCKS", "2"),
        ("NUM_PARAMS", "8"),
        ("CHANNELS", "1"),
        ("DELTA_T", "0.01"),
        ("PTS_PER_FRAME", "4"),
        ("PTS_PER_GROUP", "4"),
        ("FRAMES", "1"),
    ];
    let mut bytes = vec![0u8; 1024];
    for (i, (k, v)) in records.iter().enumerate() {
        bytes[i * 128..i * 128 + k.len()].copy_from_slice(k.as_bytes());
        bytes[i * 128 + 32..i * 128 + 32 + v.len()].copy_from_slice(v.as_bytes());
    }
    for v in [100i16, -200, 300, -400] {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    let dir = scratch("import");
    let path = dir.join("road.rsp");
    std::fs::write(&path, bytes).unwrap();
    let out_path = dir.join("road.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.columns[0].long_name, "Time");
    assert_eq!(s.columns[1].numeric().unwrap(), [100.0, -200.0, 300.0, -400.0]);
    assert!((s.columns[0].numeric().unwrap()[3] - 0.03).abs() < 1e-12);
}

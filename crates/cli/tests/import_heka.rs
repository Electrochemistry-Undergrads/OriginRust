//! `sheaf import` of a HEKA PatchMaster bundle (T664): a sheet per series, a column per trace.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-heka-{tag}-{}", std::process::id()));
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

fn record(size: usize, fields: &[(usize, &[u8])]) -> Vec<u8> {
    let mut b = vec![0u8; size];
    for (at, v) in fields {
        b[*at..*at + v.len()].copy_from_slice(v);
    }
    b
}

#[test]
fn a_heka_bundle_imports_its_trace() {
    // Root (version 9), group "G", series "IV", one sweep with one int16 trace "Imon" (A, scaler 0.5) at 8192.
    let mut pul = b"eerT".to_vec();
    for v in [5i32, 544, 128, 1312, 160, 304] {
        pul.extend(v.to_le_bytes());
    }
    pul.extend(record(544, &[(0, &9i16.to_le_bytes())]));
    pul.extend(1i32.to_le_bytes());
    pul.extend(record(128, &[(4, b"G")]));
    pul.extend(1i32.to_le_bytes());
    pul.extend(record(1312, &[(4, b"IV")]));
    pul.extend(1i32.to_le_bytes());
    pul.extend(record(160, &[]));
    pul.extend(1i32.to_le_bytes());
    pul.extend(record(
        304,
        &[
            (4, b"Imon"),
            (40, &8192i32.to_le_bytes()),
            (44, &3i32.to_le_bytes()),
            (64, &1i16.to_le_bytes()),
            (72, &0.5f64.to_le_bytes()),
            (96, b"A"),
            (104, &0.001f64.to_le_bytes()),
            (120, b"s"),
        ],
    ));
    pul.extend(0i32.to_le_bytes());
    let mut f = vec![0u8; 256];
    f[..4].copy_from_slice(b"DAT2");
    f[52] = 1;
    f[64..68].copy_from_slice(&256i32.to_le_bytes());
    f[72..77].copy_from_slice(b".pul\0");
    f.extend(pul);
    f.resize(8192, 0);
    for v in [2i16, 4, -6] {
        f.extend(v.to_le_bytes());
    }
    let dir = scratch("import");
    let path = dir.join("cell.dat");
    std::fs::write(&path, f).unwrap();
    let out_path = dir.join("cell.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "1_IV");
    let c = &s.columns[0];
    assert_eq!((c.long_name.as_str(), c.units.as_str(), c.comments.as_str()), ("IV", "A", "Imon"));
    assert_eq!(c.numeric().unwrap(), [1.0, 2.0, -3.0]);
    assert_eq!(c.sampling.as_ref().unwrap().inc, 0.001);
}

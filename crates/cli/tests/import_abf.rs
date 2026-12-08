//! `sheaf import` of an Axon ABF file (T663): a column per channel of a gap-free recording, scaled to its units.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-abf-{tag}-{}", std::process::id()));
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
fn an_abf_file_imports_its_channel() {
    // ABF 1.4, gap-free, one channel "IN 0" in pA, 100 µs, range 10 V over 32768 steps, scale 1.
    let mut b = vec![0u8; 2048];
    let mut put = |at: usize, v: &[u8]| b[at..at + v.len()].copy_from_slice(v);
    put(0, b"ABF ");
    put(4, &1.4f32.to_le_bytes());
    put(8, &3i16.to_le_bytes());
    put(10, &2i32.to_le_bytes());
    put(40, &4i32.to_le_bytes());
    put(120, &1i16.to_le_bytes());
    put(122, &100.0f32.to_le_bytes());
    put(244, &10.0f32.to_le_bytes());
    put(252, &32768i32.to_le_bytes());
    put(442, b"IN 0      ");
    put(602, b"pA      ");
    put(922, &1.0f32.to_le_bytes());
    b.extend(16384i16.to_le_bytes());
    b.extend((-3277i16).to_le_bytes());
    let dir = scratch("import");
    let path = dir.join("cell.abf");
    std::fs::write(&path, b).unwrap();
    let out_path = dir.join("cell.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let c = &p.workbooks().next().unwrap().sheets[0].columns[0];
    assert_eq!((c.short_name.as_str(), c.long_name.as_str(), c.units.as_str()), ("Ch0", "IN 0", "pA"));
    let v = c.numeric().unwrap();
    assert_eq!(v[0], 5.0);
    assert!((v[1] + 3277.0 * 10.0 / 32768.0).abs() < 1e-12);
    assert_eq!(c.sampling.as_ref().unwrap().inc, 0.1);
}

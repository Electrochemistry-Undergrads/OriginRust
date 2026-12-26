//! `argos import` of a NASA CDF file (T670): a column per variable, as Origin 2016.

use std::path::PathBuf;
use std::process::Command;

#[test]
fn a_cdf_file_imports_as_one_sheet() {
    let dir = std::env::temp_dir().join(format!("argos-cli-cdf-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let probe = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../io/tests/fixtures/cdf_probe_a.cdf");
    let path = dir.join("probe.cdf");
    std::fs::copy(probe, &path).unwrap();
    let out_path = dir.join("probe.argos");
    let out = Command::new(env!("CARGO_BIN_EXE_argos"))
        .args(["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()])
        .output()
        .expect("the program starts");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!((s.name.as_str(), s.columns[1].long_name.as_str(), s.columns[1].units.as_str()), ("count", "volt", "V"));
    assert_eq!(s.columns[2].numeric().unwrap(), [7.0, -3.0, 70000.0]);
}

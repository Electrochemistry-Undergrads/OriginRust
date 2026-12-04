//! `sheaf import` of a JCAMP-DX spectrum (T646): compressed `##XYDATA=` into an X and a Y column.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-jcamp-{tag}-{}", std::process::id()));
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
fn a_jcamp_spectrum_imports_as_x_and_y() {
    // The values Origin 2016's JCAMP filter gave for this file: X 1..6, Y 0, 0.5, ..., 2.5.
    let text = "##TITLE= Water vapour\r\n##JCAMP-DX= 4.24\r\n##DATA TYPE= INFRARED SPECTRUM\r\n##XUNITS= 1/CM\r\n\
                ##YUNITS= ABSORBANCE\r\n##XFACTOR= 1\r\n##YFACTOR= 0.5\r\n##FIRSTX= 1\r\n##LASTX= 6\r\n\
                ##NPOINTS= 6\r\n##XYDATA=(X++(Y..Y))\r\n1@JJ\r\n3BJJ\r\n5DJ\r\n6E\r\n##END=\r\n";
    let dir = scratch("import");
    let path = dir.join("vapour.jdx");
    std::fs::write(&path, text).unwrap();
    let out_path = dir.join("vapour.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "vapour");
    assert_eq!(s.columns[0].numeric().unwrap(), [1.0, 2.0, 3.0, 4.0, 5.0, 6.0]);
    assert_eq!(s.columns[1].numeric().unwrap(), [0.0, 0.5, 1.0, 1.5, 2.0, 2.5]);
    assert_eq!((s.columns[0].units.as_str(), s.columns[1].units.as_str()), ("1/CM", "ABSORBANCE"));
}

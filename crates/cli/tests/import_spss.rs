//! `sheaf import` of an SPSS system file (T659): a column per variable, labels as long names, as Origin 2016.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-spss-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn an_spss_file_imports_as_one_sheet() {
    let mut f = b"$FL2".to_vec();
    f.extend(format!("{:<60}", "@(#) SPSS DATA FILE test").as_bytes());
    for x in [2i32, 2, 0, 0, 2] {
        f.extend(x.to_le_bytes());
    }
    f.extend(100f64.to_le_bytes());
    f.extend(b"07 Dec 2612:00:00");
    f.extend([b' '; 64]);
    f.extend([0u8; 3]);
    for (name, label) in [("T", Some("Time")), ("Y", None)] {
        for x in [2i32, 0, i32::from(label.is_some()), 0, 0x050802, 0x050802] {
            f.extend(x.to_le_bytes());
        }
        f.extend(format!("{name:<8}").as_bytes());
        if let Some(l) = label {
            f.extend((l.len() as i32).to_le_bytes());
            f.extend(l.as_bytes());
        }
    }
    f.extend(999i32.to_le_bytes());
    f.extend(0i32.to_le_bytes());
    for v in [0.0f64, 1.5, 1.0, -2.0] {
        f.extend(v.to_le_bytes());
    }
    let dir = scratch("import");
    let path = dir.join("survey.sav");
    std::fs::write(&path, f).unwrap();
    let out_path = dir.join("survey.sheaf");
    let out = Command::new(env!("CARGO_BIN_EXE_sheaf"))
        .args(["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()])
        .output()
        .expect("the program starts");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(
        (s.name.as_str(), s.columns[0].long_name.as_str(), s.columns[1].long_name.as_str()),
        ("survey", "Time", "")
    );
    assert_eq!(s.columns[1].numeric().unwrap(), [1.5, -2.0]);
}

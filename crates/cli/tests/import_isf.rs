//! `sheaf import` of a Tektronix waveform (T651): an X column of time and a Y column of scaled samples.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-isf-{tag}-{}", std::process::id()));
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
fn an_isf_waveform_imports_as_time_and_volts() {
    let mut bytes = b":WFMPRE:BYT_NR 2;BIT_NR 16;ENCDG BIN;BN_FMT RI;BYT_OR MSB;NR_PT 3;WFID \"Ch1\";PT_FMT Y;\
XINCR 1.0E-3;PT_OFF 0;XZERO 0.0E0;XUNIT \"s\";YMULT 1.0E-1;YZERO 0.0E0;YOFF 0.0E0;YUNIT \"V\";:CURVE #16"
        .to_vec();
    for v in [10i16, -20, 30] {
        bytes.extend(v.to_be_bytes());
    }
    let dir = scratch("import");
    let path = dir.join("pulse.isf");
    std::fs::write(&path, bytes).unwrap();
    let out_path = dir.join("pulse.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "pulse");
    assert_eq!(s.columns[1].numeric().unwrap(), [1.0, -2.0, 3.0]);
    assert_eq!((s.columns[0].units.as_str(), s.columns[1].comments.as_str()), ("s", "Ch1"));
}

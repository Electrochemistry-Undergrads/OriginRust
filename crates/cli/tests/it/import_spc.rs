//! `argos import` of a Thermo Galactic SPC spectrum (T648): a Y column with a sampling interval.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-spc-{tag}-{}", std::process::id()));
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
fn an_spc_spectrum_imports_with_origin_s_names() {
    // The file Origin 2016 was given: float Y, X from 100 to 400, Wavenumber against Absorbance.
    let mut bytes = vec![0u8; 512];
    bytes[1] = 0x4B;
    bytes[3] = 0x80;
    bytes[4..8].copy_from_slice(&4u32.to_le_bytes());
    bytes[8..16].copy_from_slice(&100f64.to_le_bytes());
    bytes[16..24].copy_from_slice(&400f64.to_le_bytes());
    bytes[24..28].copy_from_slice(&1u32.to_le_bytes());
    bytes[28] = 1;
    bytes[29] = 2;
    let mut sub = vec![0u8; 32];
    sub[1] = 0x80;
    bytes.extend(sub);
    for v in [0.5f32, 1.5, -2.0, 4.25] {
        bytes.extend(v.to_le_bytes());
    }
    let dir = scratch("import");
    let path = dir.join("film.spc");
    std::fs::write(&path, bytes).unwrap();
    let out_path = dir.join("film.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "film");
    assert_eq!(s.columns[0].long_name, "Absorbance");
    assert_eq!(s.columns[0].numeric().unwrap(), [0.5, 1.5, -2.0, 4.25]);
    let interval = s.columns[0].sampling.as_ref().unwrap();
    assert_eq!((interval.x0, interval.inc, interval.units.as_str()), (100.0, 100.0, "cm-1"));
}

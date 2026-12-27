//! `argos import` of a Bruker OPUS file (T657): an X and a Y column per spectrum with Origin 2016's labels.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-opus-{tag}-{}", std::process::id()));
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

/// A parameter: name, NUL, type, size in 16-bit words, value.
fn par(name: &str, kind: i16, data: &[u8]) -> Vec<u8> {
    let mut out = name.as_bytes().to_vec();
    out.push(0);
    out.extend(kind.to_le_bytes());
    out.extend(((data.len() / 2) as i16).to_le_bytes());
    out.extend(data);
    out
}

#[test]
fn an_opus_file_imports_its_absorbance_spectrum() {
    // A data status block (NPT 3, 1000 to 1002 cm-1, absorbance units) and an absorbance block of three floats.
    let mut status = par("NPT", 0, &3i32.to_le_bytes());
    status.extend(par("FXV", 1, &1000.0f64.to_le_bytes()));
    status.extend(par("LXV", 1, &1002.0f64.to_le_bytes()));
    status.extend(par("DXU", 3, b"WN\0\0"));
    status.extend(par("DYU", 3, b"AB\0\0"));
    status.extend(b"END\0\0\0\0\0");
    let data: Vec<u8> = [0.25f32, 0.5, 0.75].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut f = vec![0x0A, 0x0A, 0xFE, 0xFE];
    f.extend(920622.0f64.to_le_bytes());
    for v in [24u32, 3, 3] {
        f.extend(v.to_le_bytes());
    }
    let first = 24 + 36;
    let entries = [
        (0x3400u32, 9u32, 24u32),
        (0x101F, (status.len() / 4) as u32, first as u32),
        (0x100F, 3, (first + status.len()) as u32),
    ];
    for (t, l, o) in entries {
        f.extend(t.to_le_bytes());
        f.extend(l.to_le_bytes());
        f.extend(o.to_le_bytes());
    }
    f.extend(&status);
    f.extend(&data);
    let dir = scratch("import");
    let path = dir.join("sample.0");
    std::fs::write(&path, f).unwrap();
    let out_path = dir.join("sample.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.columns[0].numeric().unwrap(), [1000.0, 1001.0, 1002.0]);
    assert_eq!(s.columns[0].units, "Wavenumber cm-1");
    assert_eq!(s.columns[1].long_name, "Absorbance Spectrum");
    assert_eq!(s.columns[1].units, "Absorbance Units");
    assert_eq!(s.columns[1].numeric().unwrap(), [0.25, 0.5, 0.75]);
}

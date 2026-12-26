//! `argos import` of an EDF recording (T650): a column per signal with Origin's scaling and a sampling interval.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-edf-{tag}-{}", std::process::id()));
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

fn pad(s: &str, n: usize) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    b.resize(n, b' ');
    b
}

#[test]
fn an_edf_recording_imports_one_column_per_signal() {
    // One signal of 3 samples in a 0.5 s record, the file Origin 2016 read as -5.0000763, 0, 4.9999237.
    let mut b = pad("0", 8);
    for (s, n) in [("X X X hand", 80), ("Startdate 04-DEC-2026", 80), ("04.12.26", 8), ("10.20.30", 8), ("512", 8)] {
        b.extend(pad(s, n));
    }
    b.extend(pad("", 44));
    for (s, n) in [("1", 8), ("0.5", 8), ("1", 4), ("ECG", 16), ("AgAgCl", 80), ("mV", 8), ("-5", 8), ("5", 8)] {
        b.extend(pad(s, n));
    }
    for (s, n) in [("-32768", 8), ("32767", 8), ("", 80), ("3", 8), ("", 32)] {
        b.extend(pad(s, n));
    }
    for v in [-32768i16, 0, 32767] {
        b.extend(v.to_le_bytes());
    }
    let dir = scratch("import");
    let path = dir.join("heart.edf");
    std::fs::write(&path, b).unwrap();
    let out_path = dir.join("heart.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "heart");
    assert_eq!((s.columns[0].long_name.as_str(), s.columns[0].units.as_str()), ("ECG", "mV"));
    let v = s.columns[0].numeric().unwrap();
    assert!((v[0] + 5.0000762951094835).abs() < 1e-12 && v[1] == 0.0);
    assert_eq!(s.columns[0].comments, "6 Hz");
}

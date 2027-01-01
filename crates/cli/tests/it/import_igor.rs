//! `argos import` of an Igor Pro binary wave (T652): a column named after the wave with its X scaling.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-igor-{tag}-{}", std::process::id()));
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
fn an_igor_wave_imports_with_its_scaling() {
    // Version 5, double, 3 points from 10 in steps of 0.5: the file Origin 2016 read as volts.
    let mut b = vec![0u8; 384];
    b[0..2].copy_from_slice(&5i16.to_le_bytes());
    b[64 + 12..64 + 16].copy_from_slice(&3i32.to_le_bytes());
    b[64 + 16..64 + 18].copy_from_slice(&4i16.to_le_bytes());
    b[64 + 28..64 + 33].copy_from_slice(b"volts");
    b[64 + 68..64 + 72].copy_from_slice(&3i32.to_le_bytes());
    b[64 + 84..64 + 92].copy_from_slice(&0.5f64.to_le_bytes());
    b[64 + 116..64 + 124].copy_from_slice(&10f64.to_le_bytes());
    for v in [1.5f64, -2.0, 4.25] {
        b.extend(v.to_le_bytes());
    }
    let dir = scratch("import");
    let path = dir.join("volts.ibw");
    std::fs::write(&path, b).unwrap();
    let out_path = dir.join("volts.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.columns[0].long_name, "volts");
    assert_eq!(s.columns[0].numeric().unwrap(), [1.5, -2.0, 4.25]);
    let i = s.columns[0].sampling.as_ref().unwrap();
    assert_eq!((i.x0, i.inc), (10.0, 0.5));
}

#[test]
fn an_igor_text_wave_imports_as_text() {
    // Version 5, text, 5 strings: "Mary had a little lamb", written as Igor writes it (T652).
    let mut b = vec![0u8; 384];
    b[0..2].copy_from_slice(&5i16.to_le_bytes());
    b[4..8].copy_from_slice(&338i32.to_le_bytes());
    b[52..56].copy_from_slice(&20i32.to_le_bytes());
    b[64 + 12..64 + 16].copy_from_slice(&5i32.to_le_bytes());
    b[64 + 28..64 + 33].copy_from_slice(b"words");
    b.extend(b"Maryhadalittlelamb");
    for end in [4i32, 7, 8, 14, 18] {
        b.extend(end.to_le_bytes());
    }
    let dir = scratch("text");
    let path = dir.join("words.ibw");
    std::fs::write(&path, b).unwrap();
    let out_path = dir.join("words.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let c = &p.workbooks().next().unwrap().sheets[0].columns[0];
    assert_eq!((c.long_name.as_str(), c.designation), ("words", argos_core::Designation::Label));
    let cells: Vec<String> = (0..5).map(|r| c.cell_text(r).to_string()).collect();
    assert_eq!(cells, ["Mary", "had", "a", "little", "lamb"]);
}

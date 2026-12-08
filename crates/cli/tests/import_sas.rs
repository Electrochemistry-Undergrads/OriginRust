//! `sheaf import` of a SAS data set (T669): a Text & Numeric column per SAS column, named after it.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-sas-{tag}-{}", std::process::id()));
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

fn u32s(v: &[u32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A 32-bit data set of one numeric column "dose" with two rows, on one mix page.
fn data_set() -> Vec<u8> {
    let mut h = vec![0u8; 1024];
    h[37] = 1;
    h[84..92].copy_from_slice(b"SAS FILE");
    h[196..208].copy_from_slice(&u32s(&[1024, 4096, 1]));
    // Subheaders: row size, column size, column text, column names, column attributes.
    let mut rs = vec![0xF7; 4];
    rs.resize(64, 0);
    rs[20..24].copy_from_slice(&8u32.to_le_bytes());
    rs[24..28].copy_from_slice(&2u32.to_le_bytes());
    rs[60..64].copy_from_slice(&2u32.to_le_bytes());
    let mut cs = vec![0xF6; 4];
    cs.extend(u32s(&[1, 0]));
    let mut text = vec![0xFD, 0xFF, 0xFF, 0xFF];
    text.extend(b"dose");
    let mut names = vec![0xFF; 4];
    names.resize(28, 0);
    names[16..18].copy_from_slice(&4u16.to_le_bytes()); // index 0, offset 0, length 4
    let mut attrs = vec![0xFC, 0xFF, 0xFF, 0xFF];
    attrs.resize(32, 0);
    attrs[16..20].copy_from_slice(&8u32.to_le_bytes());
    attrs[22] = 1;
    let subs = [rs, cs, text, names, attrs];
    let mut p = vec![0u8; 4096];
    p[16..18].copy_from_slice(&512u16.to_le_bytes());
    p[20..22].copy_from_slice(&(subs.len() as u16).to_le_bytes());
    let mut end = 4096;
    for (k, s) in subs.iter().enumerate() {
        end -= s.len().div_ceil(8) * 8;
        p[end..end + s.len()].copy_from_slice(s);
        p[24 + 12 * k..32 + 12 * k].copy_from_slice(&u32s(&[end as u32, s.len() as u32]));
    }
    let start = (24 + 12 * subs.len()).div_ceil(8) * 8;
    p[start..start + 8].copy_from_slice(&0.5f64.to_le_bytes());
    p[start + 8..start + 16].copy_from_slice(&1.25f64.to_le_bytes());
    h.extend(p);
    h
}

#[test]
fn a_sas_data_set_imports_its_column() {
    let dir = scratch("import");
    let path = dir.join("doses.sas7bdat");
    std::fs::write(&path, data_set()).unwrap();
    let out_path = dir.join("doses.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "doses");
    assert_eq!(s.columns[0].long_name, "dose");
    assert_eq!(s.columns[0].numeric().unwrap(), [0.5, 1.25]);
}

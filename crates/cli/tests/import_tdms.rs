//! `sheaf import` of a National Instruments TDMS file (T656): a sheet per group, a column per channel, as Origin 2016.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-tdms-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn s(text: &str) -> Vec<u8> {
    let mut v = (text.len() as u32).to_le_bytes().to_vec();
    v.extend(text.as_bytes());
    v
}

#[test]
fn a_tdms_group_imports_as_a_sheet() {
    let mut meta = 2u32.to_le_bytes().to_vec();
    meta.extend(s("/'Run'"));
    meta.extend(0xFFFF_FFFFu32.to_le_bytes());
    meta.extend(0u32.to_le_bytes());
    meta.extend(s("/'Run'/'volts'"));
    for x in [20u32, 10, 1] {
        meta.extend(x.to_le_bytes());
    }
    meta.extend(3u64.to_le_bytes());
    meta.extend(1u32.to_le_bytes());
    meta.extend(s("unit_string"));
    meta.extend(0x20u32.to_le_bytes());
    meta.extend(s("V"));
    let raw: Vec<u8> = [1.5f64, -2.0, 4.0].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut bytes = b"TDSm".to_vec();
    bytes.extend(14u32.to_le_bytes());
    bytes.extend(4713u32.to_le_bytes());
    bytes.extend(((meta.len() + raw.len()) as u64).to_le_bytes());
    bytes.extend((meta.len() as u64).to_le_bytes());
    bytes.extend(meta);
    bytes.extend(raw);
    let dir = scratch("import");
    let path = dir.join("bench.tdms");
    std::fs::write(&path, bytes).unwrap();
    let out_path = dir.join("bench.sheaf");
    let out = Command::new(env!("CARGO_BIN_EXE_sheaf"))
        .args(["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()])
        .output()
        .expect("the program starts");
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let book = p.workbooks().next().unwrap();
    assert_eq!(book.long_name, "bench");
    let s = &book.sheets[0];
    assert_eq!((s.name.as_str(), s.columns[0].long_name.as_str(), s.columns[0].units.as_str()), ("Run", "volts", "V"));
    assert_eq!(s.columns[0].numeric().unwrap(), [1.5, -2.0, 4.0]);
}

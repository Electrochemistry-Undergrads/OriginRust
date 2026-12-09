//! `sheaf import` of a SigmaPlot notebook (T668): a sheet per worksheet, Text & Numeric columns.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-jnb-{tag}-{}", std::process::id()));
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

fn i32s(v: &[i32]) -> Vec<u8> {
    v.iter().flat_map(|x| x.to_le_bytes()).collect()
}

/// A worksheet stream with one column of two numbers, named "Dose", padded to 4096 bytes.
fn worksheet() -> Vec<u8> {
    let mut b = i32s(&[360_704, 0, 28_674, 16]);
    b.extend(b"JSDataWorksheet\0");
    b.extend(8324u16.to_le_bytes());
    b.extend([3, 0]);
    b.extend(16i32.to_le_bytes());
    b.resize(56, 0);
    let mut body = i32s(&[83_914_754, 0, 201_662_592, 0, 1_253_511, 0, 6, 0, 0, 0, 0, 1, 0, 0]);
    body.extend([0u8; 16]);
    for v in [0.25f64, 0.75] {
        let mut slot = v.to_le_bytes().to_vec();
        slot.resize(16, 0);
        slot[15] = 22;
        body.extend(slot);
    }
    let mut name = i32s(&[83_914_754, 0, 8322, 256]);
    let mut field = b"Dose".to_vec();
    field.resize(256, 0);
    name.extend(field);
    name.extend(i32s(&[336_003, 16, 0]));
    for (kind, body) in [(1u8, body), (2, name), (134, Vec::new())] {
        b.extend([kind, 0x20, 0x05, 0x00]);
        b.extend((body.len() as i32).to_le_bytes());
        b.extend(body);
    }
    let left = (b.len() - 8) as i32;
    b[4..8].copy_from_slice(&left.to_le_bytes());
    b.resize(4096, 0);
    b
}

/// A compound file of 512-byte sectors: [contents 8][summary 8][directory 1][FAT 1].
fn notebook() -> Vec<u8> {
    let mut summary = b"\x05Doses Worksheet\0".to_vec();
    summary.resize(4096, 0);
    let mut fat: Vec<u32> = Vec::new();
    for start in [0u32, 8] {
        for k in 0..8 {
            fat.push(if k == 7 { 0xFFFF_FFFE } else { start + k + 1 });
        }
    }
    fat.push(0xFFFF_FFFE); // directory
    fat.push(0xFFFF_FFFD); // FAT
    let entry = |name: &str, kind: u8, child: u32, right: u32, start: u32, size: u32| {
        let mut e = vec![0u8; 128];
        let units: Vec<u16> = name.encode_utf16().collect();
        for (k, u) in units.iter().enumerate() {
            e[2 * k..2 * k + 2].copy_from_slice(&u.to_le_bytes());
        }
        e[64..66].copy_from_slice(&((units.len() as u16 + 1) * 2).to_le_bytes());
        e[66] = kind;
        e[68..72].copy_from_slice(&u32::MAX.to_le_bytes());
        e[72..76].copy_from_slice(&right.to_le_bytes());
        e[76..80].copy_from_slice(&child.to_le_bytes());
        e[116..120].copy_from_slice(&start.to_le_bytes());
        e[120..124].copy_from_slice(&size.to_le_bytes());
        e
    };
    let mut dir = entry("Root Entry", 5, 1, u32::MAX, 0xFFFF_FFFE, 0);
    dir.extend(entry("JNBContents", 2, u32::MAX, 2, 0, 4096));
    dir.extend(entry("JNBSummaryInformation", 2, u32::MAX, u32::MAX, 8, 4096));
    dir.resize(512, 0);
    let mut h = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    h.resize(24, 0);
    h.extend([0x3E, 0, 3, 0, 0xFE, 0xFF, 9, 0, 6, 0]);
    h.resize(44, 0);
    for v in [1u32, 16, 0, 4096, 0xFFFF_FFFE, 0, 0xFFFF_FFFE, 0, 17] {
        h.extend(v.to_le_bytes());
    }
    h.resize(512, 0xFF);
    h.extend(worksheet());
    h.extend(summary);
    h.extend(dir);
    let mut f: Vec<u8> = fat.iter().flat_map(|v| v.to_le_bytes()).collect();
    f.resize(512, 0xFF);
    h.extend(f);
    h
}

#[test]
fn a_sigmaplot_notebook_imports_its_worksheet() {
    let dir = scratch("import");
    let path = dir.join("doses.jnb");
    std::fs::write(&path, notebook()).unwrap();
    let out_path = dir.join("doses.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "Doses");
    assert_eq!(s.columns[0].long_name, "Dose");
    assert_eq!(s.columns[0].numeric().unwrap(), [0.25, 0.75]);
}

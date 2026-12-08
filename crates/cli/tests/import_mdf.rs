//! `sheaf import` of an MDF 3 measurement file (T662): a column per channel, the time channel as X.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-mdf-{tag}-{}", std::process::id()));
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

fn padded(s: &str, n: usize) -> Vec<u8> {
    let mut b = s.as_bytes().to_vec();
    b.resize(n, 0);
    b
}

/// A 228-byte CN block (no TX links).
fn cn(next: u32, cc: u32, master: bool, name: &str, first_bit: u16, bits: u16, data_type: u16) -> Vec<u8> {
    let mut b = b"CN".to_vec();
    b.extend(228u16.to_le_bytes());
    for link in [next, cc, 0, 0, 0] {
        b.extend(link.to_le_bytes());
    }
    b.extend(u16::from(master).to_le_bytes());
    b.extend(padded(name, 32));
    b.extend(padded("", 128));
    for v in [first_bit, bits, data_type] {
        b.extend(v.to_le_bytes());
    }
    b.resize(228, 0);
    b
}

#[test]
fn an_mdf_file_imports_its_channels() {
    // Layout: ID 0, HD 64 (164), DG 228 (28), CG 256 (26), CN value 282, CN time 510, CC 738 (62), data 800.
    let mut f = padded("MDF     ", 8);
    f.extend(padded("3.00", 8));
    f.extend(padded("Sheaf", 8));
    f.extend([0, 0, 0, 0, 0x2C, 0x01]);
    f.resize(64, 0);
    let mut hd = b"HD".to_vec();
    hd.extend(164u16.to_le_bytes());
    hd.extend(228u32.to_le_bytes());
    hd.extend([0u8; 8]);
    hd.extend(1u16.to_le_bytes());
    hd.resize(164, 0);
    f.extend(hd);
    let mut dg = b"DG".to_vec();
    dg.extend(28u16.to_le_bytes());
    for link in [0u32, 256, 0, 800] {
        dg.extend(link.to_le_bytes());
    }
    dg.extend(1u16.to_le_bytes());
    dg.extend(0u16.to_le_bytes());
    dg.resize(28, 0);
    f.extend(dg);
    let mut cg = b"CG".to_vec();
    cg.extend(26u16.to_le_bytes());
    for link in [0u32, 282, 0] {
        cg.extend(link.to_le_bytes());
    }
    cg.extend([1u8, 0, 2, 0, 5, 0]);
    cg.extend(2u32.to_le_bytes());
    f.extend(cg);
    f.extend(cn(510, 738, false, "Speed", 32, 8, 0));
    f.extend(cn(0, 0, true, "Time", 0, 32, 2));
    let mut cc = b"CC".to_vec();
    cc.extend(62u16.to_le_bytes());
    cc.extend([0u8; 18]);
    cc.extend(padded("km/h", 20));
    cc.extend(0u16.to_le_bytes());
    cc.extend(2u16.to_le_bytes());
    cc.extend(0.0f64.to_le_bytes());
    cc.extend(0.5f64.to_le_bytes());
    f.extend(cc);
    for (t, v) in [(0.0f32, 10u8), (0.1, 30)] {
        f.extend(t.to_le_bytes());
        f.push(v);
    }
    let dir = scratch("import");
    let path = dir.join("drive.mdf");
    std::fs::write(&path, f).unwrap();
    let out_path = dir.join("drive.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!((s.columns[0].long_name.as_str(), s.columns[0].units.as_str()), ("Speed", "km/h"));
    assert_eq!(s.columns[0].numeric().unwrap(), [5.0, 15.0]);
    assert_eq!(s.columns[1].long_name, "Time");
    assert_eq!(s.columns[1].numeric().unwrap(), [0.0, f64::from(0.1f32)]);
}

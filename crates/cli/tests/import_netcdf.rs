//! `sheaf import` of a classic NetCDF file (T649): one-dimensional variables as columns.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-netcdf-{tag}-{}", std::process::id()));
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

/// A name as the classic format writes it: length, bytes, padding to 4.
fn name(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u32).to_be_bytes());
    out.extend(s.as_bytes());
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
}

#[test]
fn a_netcdf_file_imports_its_variables() {
    // CDF-1: dimension x(3); variables x (double, units cm) and volt (double), data after the header.
    let mut b = b"CDF\x01".to_vec();
    b.extend(0u32.to_be_bytes());
    b.extend(0x0Au32.to_be_bytes());
    b.extend(1u32.to_be_bytes());
    name(&mut b, "x");
    b.extend(3u32.to_be_bytes());
    b.extend([0u8; 8]);
    b.extend(0x0Bu32.to_be_bytes());
    b.extend(2u32.to_be_bytes());
    let mut begins = Vec::new();
    for (var, units) in [("x", Some("cm")), ("volt", None)] {
        name(&mut b, var);
        b.extend(1u32.to_be_bytes());
        b.extend(0u32.to_be_bytes());
        match units {
            Some(u) => {
                b.extend(0x0Cu32.to_be_bytes());
                b.extend(1u32.to_be_bytes());
                name(&mut b, "units");
                b.extend(2u32.to_be_bytes());
                name(&mut b, u);
            }
            None => b.extend([0u8; 8]),
        }
        b.extend(6u32.to_be_bytes());
        b.extend(24u32.to_be_bytes());
        begins.push(b.len());
        b.extend(0u32.to_be_bytes());
    }
    for (k, values) in [[1.0f64, 2.0, 4.0], [0.5, 1.5, -2.0]].iter().enumerate() {
        let at = b.len() as u32;
        b[begins[k]..begins[k] + 4].copy_from_slice(&at.to_be_bytes());
        for v in values {
            b.extend(v.to_be_bytes());
        }
    }
    let dir = scratch("import");
    let path = dir.join("probe.nc");
    std::fs::write(&path, b).unwrap();
    let out_path = dir.join("probe.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "volt");
    assert_eq!((s.columns[0].long_name.as_str(), s.columns[0].units.as_str()), ("x", "cm"));
    assert_eq!(s.columns[1].units, "None");
    assert_eq!(s.columns[1].numeric().unwrap(), [0.5, 1.5, -2.0]);
}

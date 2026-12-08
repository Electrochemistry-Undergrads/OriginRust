//! `sheaf import` of an HDF5 file (T665): a sheet per dataset, named after it.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-hdf5-{tag}-{}", std::process::id()));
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

/// A version 2 object header of (type, data) messages; checksum left zero.
fn ohdr(msgs: &[(u8, Vec<u8>)]) -> Vec<u8> {
    let mut body = Vec::new();
    for (t, d) in msgs {
        body.push(*t);
        body.extend((d.len() as u16).to_le_bytes());
        body.push(0);
        body.extend(d);
    }
    let mut h = b"OHDR".to_vec();
    h.extend([2, 2]);
    h.extend(((body.len() + 4) as u32).to_le_bytes());
    h.extend(body);
    h.extend([0; 4]);
    h
}

#[test]
fn an_hdf5_file_imports_its_dataset() {
    // Superblock 2 at 0 (48 bytes), the dataset's header at 48, the root group's header after it.
    let mut space = vec![2, 1, 0, 1];
    space.extend(3u64.to_le_bytes());
    let mut dtype = vec![0x11, 0x20, 0x3f, 0];
    dtype.extend(8u32.to_le_bytes());
    dtype.extend([0, 0, 64, 0, 52, 11, 0, 52, 0xff, 3, 0, 0]);
    let mut layout = vec![4, 0];
    layout.extend(24u16.to_le_bytes());
    for v in [0.5f64, 1.5, -2.0] {
        layout.extend(v.to_le_bytes());
    }
    let data = ohdr(&[(1, space), (3, dtype), (8, layout)]);
    let mut link = vec![1, 0, 4];
    link.extend(b"temp");
    link.extend(48u64.to_le_bytes());
    let root = ohdr(&[(6, link)]);
    let root_at = 48 + data.len() as u64;
    let mut f = b"\x89HDF\r\n\x1a\n".to_vec();
    f.extend([2, 8, 8, 0]);
    for v in [0u64, u64::MAX, root_at + root.len() as u64, root_at] {
        f.extend(v.to_le_bytes());
    }
    f.extend([0; 4]);
    f.extend(data);
    f.extend(root);
    let dir = scratch("import");
    let path = dir.join("run.h5");
    std::fs::write(&path, f).unwrap();
    let out_path = dir.join("run.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "temp");
    assert_eq!(s.columns[0].long_name, "temp");
    assert_eq!(s.columns[0].comments, "Member of \"/temp\"");
    assert_eq!(s.columns[0].numeric().unwrap(), [0.5, 1.5, -2.0]);
}

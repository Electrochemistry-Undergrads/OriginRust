//! `sheaf import` of an imc FAMOS file (T660): a column per channel with Origin 2016's labels and sampling interval.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("sheaf-cli-famos-{tag}-{}", std::process::id()));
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

fn key(k: &str, params: &[u8]) -> Vec<u8> {
    let mut out = format!("|{k},{},{},", if k == "CF" || k == "CD" { 2 } else { 1 }, params.len()).into_bytes();
    out.extend(params);
    out.push(b';');
    out
}

#[test]
fn a_famos_file_imports_its_channel() {
    // One int16 channel "U1" in V, raw * 0.5, sampled every 0.01 s from 0.
    let data: Vec<u8> = [2i16, 4, -6].iter().flat_map(|v| v.to_le_bytes()).collect();
    let mut f = key("CF", b"1");
    f.extend(key("CK", b"1,1"));
    f.extend(key("CG", b"1,1,1"));
    f.extend(key("CD", b"0.01,1,1,s,0,0,0,0,0"));
    f.extend(key("CC", b"1,1"));
    f.extend(key("CP", b"1,2,4,16,0,0,1,0"));
    f.extend(key("Cb", b"1,0,1,1,0,6,0,6,0,0,0,"));
    f.extend(key("CR", b"1,0.5,0,1,1,V"));
    f.extend(key("CN", b"0,0,0,2,U1,0,"));
    let mut cs = b"1,".to_vec();
    cs.extend(&data);
    f.extend(key("CS", &cs));
    let dir = scratch("import");
    let path = dir.join("run.dat");
    std::fs::write(&path, f).unwrap();
    let out_path = dir.join("run.sheaf");
    let (ok, _, err) = sheaf(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = sheaf_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    let c = &s.columns[0];
    assert_eq!((c.long_name.as_str(), c.units.as_str()), ("U1", "V"));
    assert_eq!(c.numeric().unwrap(), [1.0, 2.0, -3.0]);
    assert_eq!(c.sampling.as_ref().unwrap().inc, 0.01);
}

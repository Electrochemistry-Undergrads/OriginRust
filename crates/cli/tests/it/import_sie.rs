//! `argos import` of an SIE file (T671): a sheet per test, a column per channel dimension.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-sie-{tag}-{}", std::process::id()));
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

fn block(group: u32, payload: &[u8]) -> Vec<u8> {
    let size = payload.len() as u32 + 20;
    let mut b = size.to_be_bytes().to_vec();
    b.extend(group.to_be_bytes());
    b.extend(0x51ED_A7A0u32.to_be_bytes());
    b.extend(payload);
    b.extend(0u32.to_be_bytes());
    b.extend(size.to_be_bytes());
    b
}

#[test]
fn an_sie_file_imports_its_channel() {
    let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<sie version="0.1">
 <decoder id="2"><read var="v0" bits="64" type="uint" endian="little"/><loop var="v0"><read var="v1" bits="32" type="float" endian="little"/><sample/></loop></decoder>
 <ch id="0" name="th@load" private="base">
  <dim index="0"><tag id="core:label">Time</tag><tag id="core:units">secs</tag><xform scale="0.25" offset="0"/><data decoder="2" v="0"/></dim>
  <dim index="1"><tag id="core:label">load</tag><tag id="core:units">N</tag><data decoder="2" v="1"/></dim>
 </ch>
 <test id="0"><ch id="1" base="0" group="4" name="th@load.RN_1"/></test>
"#;
    let mut data = 0u64.to_le_bytes().to_vec();
    for v in [10.0f32, 20.0, 30.0] {
        data.extend(v.to_le_bytes());
    }
    let mut f = block(0, xml.as_bytes());
    f.extend(block(4, &data));
    let dir = scratch("import");
    let path = dir.join("rig.sie");
    std::fs::write(&path, f).unwrap();
    let out_path = dir.join("rig.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.name, "Test id 0_rig.sie");
    assert_eq!(s.columns[0].numeric().unwrap(), [0.0, 0.25, 0.5]);
    assert_eq!((s.columns[1].long_name.as_str(), s.columns[1].units.as_str()), ("load", "N"));
    assert_eq!(s.columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
}

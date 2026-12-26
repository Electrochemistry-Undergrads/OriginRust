//! `argos import` of an mzXML file (T655): an X and a Y column per scan, named as Origin 2016 names them.

use std::path::PathBuf;
use std::process::Command;

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-cli-mzxml-{tag}-{}", std::process::id()));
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
fn an_mzxml_file_imports_a_column_pair_per_scan() {
    // One scan of two peaks, (100.25, 10.5) and (150.5, 20), as big-endian 32-bit floats.
    let peaks = "QsiAAEEoAABDFoAAQaAAAA==";
    let xml = format!(
        "<?xml version=\"1.0\"?>\n<mzXML xmlns=\"http://sashimi.sourceforge.net/schema_revision/mzXML_3.2\">\n\
         <msRun scanCount=\"1\"><scan num=\"7\" msLevel=\"1\" peaksCount=\"2\"><peaks precision=\"32\" \
         byteOrder=\"network\" contentType=\"m/z-int\" compressionType=\"none\">{peaks}</peaks></scan></msRun></mzXML>\n"
    );
    let dir = scratch("import");
    let path = dir.join("run.mzXML");
    std::fs::write(&path, xml).unwrap();
    let out_path = dir.join("run.argos");
    let (ok, _, err) = argos(&["import", path.to_str().unwrap(), "-o", out_path.to_str().unwrap()]);
    assert!(ok, "{err}");
    let p = argos_io::project_file::load(&out_path).unwrap();
    let s = &p.workbooks().next().unwrap().sheets[0];
    assert_eq!(s.columns[0].long_name, "m/z array of scan #7");
    assert_eq!(s.columns[0].numeric().unwrap(), [100.25, 150.5]);
    assert_eq!(s.columns[1].long_name, "intensity array of scan #7");
    assert_eq!(s.columns[1].numeric().unwrap(), [10.5, 20.0]);
}

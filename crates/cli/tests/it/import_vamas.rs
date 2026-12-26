//! Synthetic VAMAS XPS data through ordinary import, project persistence and re-import.

use argos_io::{ImportKind, import_file, import_file_again, reimport_kind_of};
use std::process::Command;

const XPS: &[u8] = include_bytes!("../../../io/tests/fixtures/vamas/xps.vms");

#[test]
fn an_xps_file_imports_all_blocks_and_preserves_energy_and_signal_units() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sample.VMS");
    std::fs::write(&path, XPS).unwrap();
    let output = dir.path().join("sample.argos");
    let result =
        Command::new(env!("CARGO_BIN_EXE_argos")).arg("import").arg(&path).arg("-o").arg(&output).output().unwrap();
    assert!(result.status.success(), "{}", String::from_utf8_lossy(&result.stderr));
    let project = argos_io::project_file::load(&output).unwrap();
    let book = project.workbooks().next().unwrap();
    assert_eq!(book.source.as_ref().unwrap().importer, "vamas");
    assert_eq!(book.sheets.len(), 2);
    let survey = &book.sheets[0];
    assert_eq!(survey.columns.len(), 3);
    assert_eq!(survey.columns[0].numeric().unwrap(), [100.0, 100.5, 101.0]);
    assert_eq!(survey.columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
    assert_eq!(survey.columns[2].numeric().unwrap(), [1.0, 0.9, 0.8]);
    assert_eq!(survey.columns[0].units, "eV");
    assert_eq!(survey.columns[1].units, "counts/s");
    let c1s = &book.sheets[1];
    assert_eq!(c1s.columns[0].numeric().unwrap(), [285.0, 284.5, 284.0]);
    assert_eq!(c1s.columns[1].numeric().unwrap(), [40.0, 50.0, 60.0]);
}

#[test]
fn vamas_content_is_detected_without_an_extension_and_can_be_read_again() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spectrum");
    std::fs::write(&path, XPS).unwrap();
    let first = import_file(&path, ImportKind::Auto, &Default::default(), &Default::default()).unwrap();
    assert_eq!(first.format, "vamas");
    let source = first.workbook.source.as_ref().unwrap();
    assert_eq!(reimport_kind_of(source), Some(ImportKind::Auto));
    let again = import_file_again(&path, ImportKind::Auto, source).unwrap();
    assert_eq!(again.format, "vamas");
    assert_eq!(again.workbook.sheets.len(), 2);
    assert_eq!(again.workbook.sheets[0].columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
}

#[test]
fn a_malformed_named_vamas_file_does_not_fall_back_to_ascii() {
    let dir = tempfile::tempdir().unwrap();
    for name in ["bad.vms", "bad.VAMAS"] {
        let path = dir.path().join(name);
        std::fs::write(&path, "x,y\n1,2\n3,4\n").unwrap();
        let error = import_file(&path, ImportKind::Auto, &Default::default(), &Default::default()).unwrap_err();
        assert!(error.to_string().contains(name), "{error}");
        let ascii = import_file(&path, ImportKind::Ascii, &Default::default(), &Default::default()).unwrap();
        assert_eq!(ascii.format, "ascii");
    }
}

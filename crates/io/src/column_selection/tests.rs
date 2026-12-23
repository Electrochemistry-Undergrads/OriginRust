use super::*;
use crate::{ImportKind, import_file, import_file_again};
use sheaf_core::Project;
use std::path::{Path, PathBuf};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("sheaf-column-selection-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn read(path: &Path) -> Imported {
    import_file(path, ImportKind::Auto, &Default::default(), &Default::default()).unwrap()
}

fn columns() -> BTreeMap<usize, Vec<usize>> {
    BTreeMap::from([(0, vec![1, 3])])
}

#[test]
fn nonadjacent_columns_keep_identity_labels_designations_params_and_reader_settings() {
    let dir = Scratch::new("identity");
    let path = dir.path("table.csv");
    std::fs::write(&path, "time,omit,voltage,omit2,current\n1,10,2,20,3\n4,40,5,50,6\n").unwrap();
    let mut imported = read(&path);
    let before = imported.workbook.clone();
    let ids = before.sheets[0].columns.iter().map(|c| c.id).collect::<Vec<_>>();
    imported.workbook.sheets[0].columns[2].params.insert("Signal".into(), "voltage".into());
    imported.workbook.sheets[0].set_note(ids[1], 0, "dropped note");
    imported.workbook.sheets[0].set_note(ids[2], 0, "retained note");
    apply_import_column_selection(&mut imported, &columns()).unwrap();
    let sheet = &imported.workbook.sheets[0];
    assert_eq!(sheet.columns.len(), 3);
    assert_eq!(sheet.columns.iter().map(|c| c.id).collect::<Vec<_>>(), [ids[0], ids[2], ids[4]]);
    for (kept, index) in sheet.columns.iter().zip([0, 2, 4]) {
        assert_eq!(kept.long_name, before.sheets[0].columns[index].long_name);
        assert_eq!(kept.designation, before.sheets[0].columns[index].designation);
        assert_eq!(kept.units, before.sheets[0].columns[index].units);
    }
    assert_eq!(sheet.columns.iter().map(|c| c.short_name.as_str()).collect::<Vec<_>>(), ["A", "B", "C"]);
    assert_eq!(sheet.columns[1].numeric().unwrap(), [2.0, 5.0]);
    assert_eq!(sheet.columns[2].numeric().unwrap(), [3.0, 6.0]);
    assert_eq!(sheet.columns[1].params["Signal"], "voltage");
    assert_eq!(sheet.notes.len(), 1);
    assert_eq!(sheet.notes[0].column, ids[2]);
    let source = imported.workbook.source.as_ref().unwrap();
    assert_eq!(source.options, before.source.unwrap().options);
    assert_eq!(source.excluded_columns, columns());
}

#[test]
fn vamas_sheets_use_independent_column_masks_with_different_widths() {
    let mut imported = Imported {
        path: PathBuf::from("synthetic.vms"),
        workbook: crate::vamas::read_vamas(include_bytes!("../../tests/fixtures/vamas/xps.vms"), "synthetic.vms")
            .unwrap()
            .workbook,
        format: "vamas",
        suggested_template: sheaf_core::template::Template::Line,
        meta: Vec::new(),
        warnings: Vec::new(),
    };
    // Survey has X/counts/transmission; C1s has X/counts. Omitting X is allowed too.
    let selection = BTreeMap::from([(0, vec![2]), (1, vec![0])]);
    apply_import_column_selection(&mut imported, &selection).unwrap();
    assert_eq!(imported.workbook.sheets[0].columns.len(), 2);
    assert_eq!(imported.workbook.sheets[1].columns.len(), 1);
    assert_eq!(imported.workbook.sheets[0].columns[1].numeric().unwrap(), [10.0, 20.0, 30.0]);
    assert_eq!(imported.workbook.sheets[1].columns[0].numeric().unwrap(), [40.0, 50.0, 60.0]);
    assert_eq!(imported.workbook.sheets[1].columns[0].designation, sheaf_core::column::Designation::Y);
    assert_eq!(imported.workbook.source.unwrap().excluded_columns, selection);
}

#[test]
fn no_selection_keeps_the_default_import_and_legacy_sources_deserialize() {
    let dir = Scratch::new("default");
    let path = dir.path("table.csv");
    std::fs::write(&path, "x,y,z\n1,2,3\n4,5,6\n").unwrap();
    let mut imported = read(&path);
    let before = imported.workbook.clone();
    apply_import_column_selection(&mut imported, &BTreeMap::new()).unwrap();
    assert_eq!(imported.workbook, before);
    let legacy: ImportSource =
        serde_json::from_str(r#"{"path":"legacy.csv","importer":"ascii","options":null}"#).unwrap();
    assert!(legacy.excluded_columns.is_empty());
    assert!(!serde_json::to_string(&legacy).unwrap().contains("excluded_columns"));
}

#[test]
fn duplicate_and_missing_indices_are_ignored_but_empty_data_sheets_are_rejected_atomically() {
    let dir = Scratch::new("invalid");
    let path = dir.path("table.csv");
    std::fs::write(&path, "x,y,z\n1,2,3\n4,5,6\n").unwrap();
    let mut imported = read(&path);
    let duplicate = imported.workbook.sheets[0].clone();
    imported.workbook.sheets.push(duplicate);
    let before = imported.workbook.clone();
    let invalid = BTreeMap::from([(0, vec![1]), (1, vec![0, 1, 2, 2, 999])]);
    let error = apply_import_column_selection(&mut imported, &invalid).unwrap_err().to_string();
    assert!(error.contains("choose at least one column"), "{error}");
    assert_eq!(imported.workbook, before, "validation precedes mutation of every sheet");
    apply_import_column_selection(&mut imported, &BTreeMap::from([(0, vec![1, 1, 999]), (999, vec![0])])).unwrap();
    assert_eq!(imported.workbook.sheets[0].columns.len(), 2);
    assert_eq!(imported.workbook.sheets[0].columns[1].numeric().unwrap(), [3.0, 6.0]);
}

#[test]
fn reimport_reads_the_same_nonadjacent_columns_and_preserves_options_and_selection() {
    let dir = Scratch::new("reimport");
    let path = dir.path("table.csv");
    std::fs::write(&path, "x,skip,y,skip2,z\n1,10,2,20,3\n4,40,5,50,6\n").unwrap();
    let mut imported = read(&path);
    apply_import_column_selection(&mut imported, &columns()).unwrap();
    let source = imported.workbook.source.unwrap();
    std::fs::write(&path, "x,skip,y,skip2,z\n11,100,12,200,13\n14,400,15,500,16\n").unwrap();
    let fresh = import_file_again(&path, ImportKind::Auto, &source).unwrap();
    let s = &fresh.workbook.sheets[0];
    assert_eq!(s.columns.len(), 3);
    assert_eq!(s.columns[0].numeric().unwrap(), [11.0, 14.0]);
    assert_eq!(s.columns[1].numeric().unwrap(), [12.0, 15.0]);
    assert_eq!(s.columns[2].numeric().unwrap(), [13.0, 16.0]);
    let saved = fresh.workbook.source.unwrap();
    assert_eq!(saved.options, source.options);
    assert_eq!(saved.excluded_columns, source.excluded_columns);
}

#[test]
fn project_roundtrip_and_skipped_data_reload_restore_only_chosen_columns() {
    let dir = Scratch::new("project");
    let path = dir.path("table.csv");
    std::fs::write(&path, "x,skip,y,skip2,z\n1,10,2,20,3\n4,40,5,50,6\n").unwrap();
    let mut imported = read(&path);
    apply_import_column_selection(&mut imported, &columns()).unwrap();
    let mut project = Project::new();
    let book = project.adopt_workbook(imported.workbook);
    let file = dir.path("normal.sheaf");
    crate::project_file::save(&project, &file).unwrap();
    let roundtrip = crate::project_file::load(&file).unwrap();
    assert_eq!(roundtrip.workbook(book).unwrap().source.as_ref().unwrap().excluded_columns, columns());
    project.workbook_mut(book).unwrap().skip_saving_data = true;
    let file = dir.path("skipped.sheaf");
    crate::project_file::save(&project, &file).unwrap();
    assert!(
        crate::project_file::load(&file).unwrap().workbook(book).unwrap().sheets[0]
            .columns
            .iter()
            .all(|c| c.data.is_empty())
    );
    std::fs::write(&path, "x,skip,y,skip2,z\n11,100,12,200,13\n14,400,15,500,16\n").unwrap();
    let reopened = crate::open_project(&file).unwrap();
    assert!(reopened.warnings.is_empty(), "{:?}", reopened.warnings);
    let b = reopened.project.workbook(book).unwrap();
    assert_eq!(b.sheets[0].columns.len(), 3);
    assert_eq!(b.sheets[0].columns[1].numeric().unwrap(), [12.0, 15.0]);
    assert_eq!(b.sheets[0].columns[2].numeric().unwrap(), [13.0, 16.0]);
    assert_eq!(b.source.as_ref().unwrap().excluded_columns, columns());
}

#[test]
fn custom_names_and_formula_references_are_kept_when_columns_compact_physically() {
    let dir = Scratch::new("custom");
    let path = dir.path("table.csv");
    std::fs::write(&path, "x,skip,y,skip2,z\n1,10,2,20,3\n4,40,5,50,6\n").unwrap();
    let mut custom = read(&path);
    custom.workbook.sheets[0].columns[2].short_name = "Voltage".into();
    apply_import_column_selection(&mut custom, &columns()).unwrap();
    assert_eq!(
        custom.workbook.sheets[0].columns.iter().map(|c| c.short_name.as_str()).collect::<Vec<_>>(),
        ["A", "Voltage", "E"]
    );
    let mut formula = read(&path);
    formula.workbook.sheets[0].columns[4].formula = Some("col(A)+col(C)".into());
    apply_import_column_selection(&mut formula, &columns()).unwrap();
    assert_eq!(
        formula.workbook.sheets[0].columns.iter().map(|c| c.short_name.as_str()).collect::<Vec<_>>(),
        ["A", "C", "E"]
    );
    assert_eq!(formula.workbook.sheets[0].columns[2].formula.as_deref(), Some("col(A)+col(C)"));
}

#[test]
fn skipped_vamas_project_reads_the_saved_per_spectrum_selection_again() {
    let dir = Scratch::new("vamas-project");
    let path = dir.path("xps.vms");
    let fixture = include_str!("../../tests/fixtures/vamas/xps.vms");
    std::fs::write(&path, fixture).unwrap();
    let mut imported = read(&path);
    let selection = BTreeMap::from([(0, vec![2]), (1, vec![0])]);
    apply_import_column_selection(&mut imported, &selection).unwrap();
    let mut project = Project::new();
    let book = project.adopt_workbook(imported.workbook);
    project.workbook_mut(book).unwrap().skip_saving_data = true;
    let output = dir.path("xps.sheaf");
    crate::project_file::save(&project, &output).unwrap();
    let changed = fixture.replacen("\n10\n1\n20\n", "\n11\n1\n21\n", 1).replacen("\n40\n50\n60\n", "\n41\n51\n61\n", 1);
    assert_ne!(changed, fixture);
    std::fs::write(&path, changed).unwrap();
    let opened = crate::open_project(&output).unwrap();
    assert!(opened.warnings.is_empty(), "{:?}", opened.warnings);
    let b = opened.project.workbook(book).unwrap();
    assert_eq!(b.sheets[0].columns.len(), 2);
    assert_eq!(b.sheets[1].columns.len(), 1);
    assert_eq!(b.sheets[0].columns[1].numeric().unwrap(), [11.0, 21.0, 30.0]);
    assert_eq!(b.sheets[1].columns[0].numeric().unwrap(), [41.0, 51.0, 61.0]);
    assert_eq!(b.source.as_ref().unwrap().excluded_columns, selection);
}

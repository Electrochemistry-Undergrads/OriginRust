//! Import checkboxes keep the preview fixed and compact only the created table.

use super::*;

fn source(tag: &str, name: &str) -> PathBuf {
    csv_file(tag, name, "time,discard,keep\n1,10,100\n2,20,200\n3,30,300\n")
}

fn open(h: &mut Harness<'static, ArgosApp>, files: Vec<PathBuf>) {
    h.state_mut().start_import(Some(files), ImportPick::Single);
    settle(h);
}

fn checked(h: &Harness<'static, ArgosApp>, label: &str) -> bool {
    h.get_by_label(label).accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)
}

#[test]
fn unchecked_columns_stay_in_preview_positions_then_compact_on_import_and_reimport() {
    let path = source("column-checkbox-compact", "three");
    let mut h = start(vec![]);
    open(&mut h, vec![path.clone()]);
    for label in ["Import A(X)", "Import B(Y)", "Import C(Y)"] {
        assert!(checked(&h, label), "every column starts checked");
    }
    let third_x = h.get_by_label("Import C(Y)").rect().center().x;
    click(&mut h, "Import B(Y)");
    assert!(!checked(&h, "Import B(Y)"));
    assert!(checked(&h, "Import C(Y)"));
    assert!(
        (h.get_by_label("Import C(Y)").rect().center().x - third_x).abs() < 0.5,
        "unchecking must not move the preview's third column"
    );
    assert!(has_label(&h, "discard"), "the unchecked column remains in the preview");
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    let book = b.id;
    assert_eq!(b.sheet().columns.len(), 2);
    assert_eq!(b.sheet().columns[1].short_name, "B", "the third column becomes the second output column");
    assert_eq!(b.sheet().columns[1].long_name, "keep");
    assert_eq!(b.sheet().columns[1].numeric().unwrap(), [100.0, 200.0, 300.0]);
    assert_eq!(b.source.as_ref().unwrap().excluded_columns.get(&0), Some(&vec![1]));
    std::fs::write(&path, "time,discard,keep\n1,999,101\n2,999,201\n3,999,301\n").unwrap();
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Reimport { book, choose: false }, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheet().columns[1].numeric().unwrap(), [101.0, 201.0, 301.0]);
    h.state_mut().apply(Action::Undo, &ctx);
    settle(&mut h);
    assert_eq!(project(&h).workbook(book).unwrap().sheet().columns[1].numeric().unwrap(), [100.0, 200.0, 300.0]);
}

#[test]
fn selecting_none_requires_a_column_and_new_imports_start_with_all_checked() {
    let path = source("column-checkbox-all", "three");
    let mut h = start(vec![]);
    open(&mut h, vec![path.clone()]);
    click(&mut h, "Deselect all");
    assert!(is_disabled(&h, "OK"));
    for label in ["Import A(X)", "Import B(Y)", "Import C(Y)"] {
        assert!(!checked(&h, label));
    }
    click(&mut h, "Select all");
    assert!(!is_disabled(&h, "OK"));
    for label in ["Import A(X)", "Import B(Y)", "Import C(Y)"] {
        assert!(checked(&h, label));
    }
    click(&mut h, "Import B(Y)");
    click(&mut h, "Cancel");
    open(&mut h, vec![path]);
    assert!(checked(&h, "Import B(Y)"));
}

#[test]
fn xps_spectra_keep_independent_column_choices_while_switching_preview_sheets() {
    let path = source("column-checkbox-xps", "placeholder").with_file_name("xps.vms");
    std::fs::write(&path, include_bytes!("../../../../io/tests/fixtures/vamas/xps.vms")).unwrap();
    let mut h = start(vec![]);
    open(&mut h, vec![path]);
    click(&mut h, "Import B(Y)");
    h.get_by_value("Survey").click();
    settle(&mut h);
    click(&mut h, "C1s");
    assert!(checked(&h, "Import B(Y)"), "C1s starts with its own columns checked");
    h.get_by_value("C1s").click();
    settle(&mut h);
    click(&mut h, "Survey");
    assert!(!checked(&h, "Import B(Y)"), "Survey remembers its own deselection");
    assert!(checked(&h, "Import C(Y)"));
    click(&mut h, "OK");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheets[0].columns.len(), 2);
    assert_eq!(b.sheets[0].columns[1].long_name, "Transmission");
    assert_eq!(b.sheets[1].columns.len(), 2);
    assert_eq!(b.sheets[1].columns[1].numeric().unwrap(), [40.0, 50.0, 60.0]);
}

#[test]
fn batch_files_keep_their_own_column_choices() {
    let a = source("column-checkbox-batch", "first");
    let b = source("column-checkbox-batch-second", "second");
    let mut h = start(vec![]);
    open(&mut h, vec![a.clone(), b.clone()]);
    click(&mut h, "Import B(Y)");
    click(&mut h, b.file_name().unwrap().to_str().unwrap());
    assert!(checked(&h, "Import B(Y)"));
    click(&mut h, "Import C(Y)");
    click(&mut h, a.file_name().unwrap().to_str().unwrap());
    assert!(!checked(&h, "Import B(Y)"));
    assert!(checked(&h, "Import C(Y)"));
    click(&mut h, "OK");
    let books: Vec<_> = project(&h).workbooks().collect();
    assert_eq!(books.len(), 2);
    assert_eq!(books[0].sheet().columns[1].long_name, "keep");
    assert_eq!(books[1].sheet().columns[1].long_name, "discard");
}

#[test]
fn import_wizard_uses_the_same_column_checkboxes_and_compacts_only_at_finish() {
    let path = source("column-checkbox-wizard", "three");
    let mut h = start(vec![]);
    let mut wizard = ImportWizard::new(vec![path]);
    wizard.show_page(WizardPage::DataColumns);
    h.state_mut().import_wizard = Some(wizard);
    settle(&mut h);
    assert!(checked(&h, "Import B(Y)"));
    let third_x = h.get_by_label("Import C(Y)").rect().center().x;
    click(&mut h, "Import B(Y)");
    assert!((h.get_by_label("Import C(Y)").rect().center().x - third_x).abs() < 0.5);
    click(&mut h, "Finish");
    let b = project(&h).workbooks().next().unwrap();
    assert_eq!(b.sheet().columns.len(), 2);
    assert_eq!(b.sheet().columns[1].short_name, "B");
    assert_eq!(b.sheet().columns[1].long_name, "keep");
}

const ALL_FILES: &str = "Apply the same column selection to all files";

#[test]
fn long_import_labels_stay_inside_the_header_and_controls_remain_reachable_after_resizing() {
    let long = "Long instrument metadata ".repeat(35);
    let path = csv_file(
        "import-preview-layout",
        "labels",
        &format!(
            "{long},signal,other\neV,counts/s,d\n{long},comment,comment\n1001,2001,3001\n1002,2002,3002\n1003,2003,3003\n"
        ),
    );
    let mut h = start(vec![]);
    open(&mut h, vec![path]);
    h.state_mut().import.as_mut().unwrap().edit_options(|kind, ascii, _| {
        *kind = argos_io::ImportKind::Ascii;
        ascii.header_lines = Some(3);
        ascii.long_name_line = Some(1);
        ascii.units_line = Some(2);
        ascii.comments_line = Some(3);
    });
    settle(&mut h);
    let checkbox = h.get_by_label("Import A(X)").rect();
    let first = grid_text(&h, "1001").rect();
    assert!(first.top() > checkbox.bottom());
    assert!(first.top() - checkbox.top() < 100.0, "long labels must not stretch the header");
    for size in [egui::vec2(800.0, 600.0), egui::vec2(640.0, 480.0), egui::vec2(1280.0, 800.0)] {
        h.set_size(size);
        settle(&mut h);
        let ok = h.get_by_label("OK").rect();
        let cancel = h.get_by_label("Cancel").rect();
        assert!(ok.left() >= 0.0 && ok.right() <= size.x && ok.bottom() <= size.y, "OK must remain visible: {ok:?}");
        assert!(cancel.left() >= ok.right() && cancel.bottom() <= size.y);
    }
    click(&mut h, "Import B(Y)");
    assert!(has_label(&h, "Import C(Y)"));
    click(&mut h, "OK");
    let book = project(&h).workbooks().next().unwrap();
    assert_eq!(book.sheet().columns.len(), 2);
    assert_eq!(book.sheet().columns[0].numeric().unwrap(), [1001.0, 1002.0, 1003.0]);
}

#[test]
fn a_shared_column_selection_reaches_unvisited_files_with_different_widths() {
    let a = source("columns-all-first", "first");
    let b = csv_file("columns-all-wide", "wide", "time,discard,keep,extra\n1,10,100,7\n2,20,200,8\n3,30,300,9\n");
    let c = csv_file("columns-all-narrow", "narrow", "time,discard\n1,10\n2,20\n3,30\n");
    let mut h = start(vec![]);
    open(&mut h, vec![a, b, c]);
    assert!(!checked(&h, ALL_FILES), "independent selection remains the default");
    click(&mut h, "Import B(Y)");
    click(&mut h, ALL_FILES);
    assert!(checked(&h, ALL_FILES));
    click(&mut h, "OK");
    let books: Vec<_> = project(&h).workbooks().collect();
    assert_eq!(books.iter().map(|b| b.sheet().columns.len()).collect::<Vec<_>>(), [2, 3, 1]);
    assert_eq!(books[1].sheet().columns[1].long_name, "keep");
    assert_eq!(books[1].sheet().columns[2].long_name, "extra");
    for book in books {
        assert_eq!(book.source.as_ref().unwrap().excluded_columns.get(&0), Some(&vec![1]));
    }
}

#[test]
fn shared_choices_update_from_any_file_and_turning_off_restores_individual_choices() {
    let a = source("columns-share-toggle-first", "first");
    let b = source("columns-share-toggle-second", "second");
    let mut h = start(vec![]);
    open(&mut h, vec![a.clone(), b.clone()]);
    click(&mut h, "Import B(Y)");
    click(&mut h, ALL_FILES);
    click(&mut h, b.file_name().unwrap().to_str().unwrap());
    assert!(!checked(&h, "Import B(Y)"));
    click(&mut h, "Import C(Y)");
    click(&mut h, a.file_name().unwrap().to_str().unwrap());
    assert!(!checked(&h, "Import C(Y)"));
    click(&mut h, ALL_FILES);
    assert!(!checked(&h, "Import B(Y)"));
    assert!(checked(&h, "Import C(Y)"));
    click(&mut h, b.file_name().unwrap().to_str().unwrap());
    assert!(checked(&h, "Import B(Y)"));
    assert!(checked(&h, "Import C(Y)"));
}

#[test]
fn shared_xps_selection_covers_every_spectrum_even_when_a_column_is_missing() {
    let a = source("columns-share-xps-first", "placeholder").with_file_name("first.vms");
    let b = source("columns-share-xps-second", "placeholder").with_file_name("second.vms");
    let fixture = include_bytes!("../../../../io/tests/fixtures/vamas/xps.vms");
    std::fs::write(&a, fixture).unwrap();
    std::fs::write(&b, fixture).unwrap();
    let mut h = start(vec![]);
    open(&mut h, vec![a, b]);
    click(&mut h, ALL_FILES);
    let third_x = h.get_by_label("Import C(Y)").rect().center().x;
    click(&mut h, "Import C(Y)");
    assert!((h.get_by_label("Import C(Y)").rect().center().x - third_x).abs() < 0.5);
    click(&mut h, "OK");
    let books: Vec<_> = project(&h).workbooks().collect();
    assert_eq!(books.len(), 2);
    for book in books {
        assert_eq!(book.sheets.iter().map(|s| s.columns.len()).collect::<Vec<_>>(), [2, 2]);
        assert_eq!(book.sheets[0].columns[1].long_name, "counts");
        assert_eq!(book.sheets[1].columns[1].numeric().unwrap(), [40.0, 50.0, 60.0]);
    }
}

#[test]
fn wizard_shares_column_choices_across_all_files_at_finish() {
    let a = source("columns-share-wizard-first", "first");
    let b = source("columns-share-wizard-second", "second");
    let mut h = start(vec![]);
    let mut wizard = ImportWizard::new(vec![a, b]);
    wizard.show_page(WizardPage::DataColumns);
    h.state_mut().import_wizard = Some(wizard);
    settle(&mut h);
    click(&mut h, "Import B(Y)");
    click(&mut h, ALL_FILES);
    click(&mut h, "Finish");
    let books: Vec<_> = project(&h).workbooks().collect();
    assert_eq!(books.len(), 2);
    for book in books {
        assert_eq!(book.sheet().columns.len(), 2);
        assert_eq!(book.sheet().columns[1].long_name, "keep");
    }
}

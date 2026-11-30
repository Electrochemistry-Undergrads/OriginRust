//! Tools > Import Filters Manager (T106, import-ascii.md "Dialog themes").

use super::*;

#[test]
fn the_tools_menu_opens_the_filter_manager() {
    let mut h = start(vec![data_file("filter-manager")]);
    show_window(&mut h, "Book1 - sample.csv");
    menu_path(&mut h, &["Tools", "Import Filters Manager..."]);
    assert!(h.state().filter_manager.is_some(), "the window opened");
    assert!(h.query_by_label("*.xls;*.xlsx;*.xlsm").is_some(), "the Excel filter is listed");
    h.key_press(egui::Key::Escape);
    settle(&mut h);
    assert!(h.state().filter_manager.is_none());
}

fn start_with(path: &Path) -> Harness<'static, SheafApp> {
    let startup = Startup { import_filters_path: Some(path.to_owned()), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| SheafApp::new(cc, startup));
    settle(&mut h);
    h
}

fn drop_files(h: &mut Harness<'static, SheafApp>, paths: &[&Path]) {
    h.input_mut()
        .dropped_files
        .extend(paths.iter().map(|&path| egui::DroppedFile { path: Some(path.to_owned()), ..Default::default() }));
    settle(h);
}

#[test]
fn filter_manager_applies_and_reloads_drop_settings() {
    let csv = data_file("drop-filter-settings").with_file_name("sample.CSV");
    let txt = csv.with_file_name("sample.txt");
    let settings = csv.with_file_name("import-filters.json");
    std::fs::rename(csv.with_file_name("sample.csv"), &txt).unwrap();
    std::fs::copy(&txt, &csv).unwrap();

    let mut h = start_with(&settings);
    menu_path(&mut h, &["Tools", "Import Filters Manager..."]);
    click(&mut h, "Support CSV drag and drop");
    click(&mut h, "Cancel");
    assert!(!settings.exists());
    drop_files(&mut h, &[&csv]);
    assert!(h.state().import.is_some(), "Cancel preserved CSV drops");
    click(&mut h, "Cancel");

    menu_path(&mut h, &["Tools", "Import Filters Manager..."]);
    click(&mut h, "Support CSV drag and drop");
    click(&mut h, "Apply");
    assert!(h.state().filter_manager.is_some(), "Apply keeps the manager open");
    click(&mut h, "Cancel");
    drop_files(&mut h, &[&csv]);
    assert!(h.state().import.is_none(), "Apply immediately changed CSV drops");
    assert!(h.state().status.contains("sample.CSV"));
    assert_eq!(project(&h).windows.len(), 0);

    let mut h = start_with(&settings);
    drop_files(&mut h, &[&csv]);
    assert!(h.state().import.is_none(), "the next session loaded the disabled rule");
    drop_files(&mut h, &[&csv, &txt]);
    assert!(h.state().import.is_some(), "the same drop still accepts the TXT file");
    click(&mut h, "OK");
    let workbooks: Vec<_> = project(&h).workbooks().collect();
    assert_eq!(workbooks.len(), 1);
    assert_eq!(workbooks[0].long_name, "sample.txt");

    h.state_mut().start_import(Some(vec![csv]), crate::actions::ImportPick::Csv);
    settle(&mut h);
    assert!(h.state().import.is_some(), "explicit File > Import still opens the CSV");
}

#[test]
fn filter_manager_exclusions_match_file_names_and_wildcards() {
    let allowed = data_file("drop-filter-exclusions");
    let excluded = allowed.with_file_name("RUN1.CSV");
    let settings = allowed.with_file_name("import-filters.json");
    std::fs::copy(&allowed, &excluded).unwrap();
    let mut h = start_with(&settings);

    menu_path(&mut h, &["Tools", "Import Filters Manager..."]);
    h.get_by_label("CSV exclusions").focus();
    settle(&mut h);
    h.event(egui::Event::Text("run?.csv; other.csv".into()));
    settle(&mut h);
    click(&mut h, "Apply");
    click(&mut h, "Cancel");
    drop_files(&mut h, &[&excluded]);
    assert!(h.state().import.is_none());
    drop_files(&mut h, &[&allowed]);
    assert!(h.state().import.is_some());
}

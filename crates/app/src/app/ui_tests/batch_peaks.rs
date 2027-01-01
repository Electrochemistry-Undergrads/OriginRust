//! Peak Analyzer Save as Theme and Batch Peak Analysis Using Theme... (T169).

use super::*;

fn peak_file(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-ui-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut text = String::from("x,a,b\n");
    for i in 0..=80 {
        let x = f64::from(i) * 0.25;
        let a = 0.1 + (-(x - 6.0).powi(2) / 0.5).exp() + 0.6 * (-(x - 14.0).powi(2) / 0.8).exp();
        let b = 0.2 + 0.8 * (-(x - 10.0).powi(2) / 0.6).exp();
        text.push_str(&format!("{x},{a},{b}\n"));
    }
    let path = dir.join("peaks.csv");
    std::fs::write(&path, text).unwrap();
    path
}

#[test]
fn a_peak_analyzer_theme_is_saved_and_run_on_every_curve_of_the_sheet() {
    let file = peak_file("batch-peaks");
    let themes = file.parent().unwrap().join("peak-themes.json");
    let startup = Startup { paths: vec![file], peak_themes_path: Some(themes.clone()), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let a = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;

    // The Peak Analyzer saves its settings under a name.
    h.state_mut().apply(Action::Analyze { book, columns: vec![a], kind: AnalysisKind::PeakChain }, &ctx);
    settle(&mut h);
    h.get_by_label("Theme").click();
    h.query_all_by_role(egui::accesskit::Role::TextInput).last().expect("the theme name box").focus();
    settle(&mut h);
    h.event(egui::Event::Text("Two peaks".into()));
    settle(&mut h);
    click(&mut h, "Save as Theme");
    assert_eq!(argos_io::peak_themes::names(&themes), ["Two peaks"]);
    h.state_mut().analysis = None;
    settle(&mut h);

    // Batch Peak Analysis on the sheet's curves (none selected: both Y columns).
    let sheets = project(&h).workbook(book).unwrap().sheets.len();
    h.state_mut().apply(Action::BatchPeaks { book, columns: Vec::new() }, &ctx);
    settle(&mut h);
    assert_eq!(h.state().batch_peaks.as_ref().unwrap().columns.len(), 2);
    h.get_by_label("Batch Peak Analysis").get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().batch_peaks.is_none(), "OK runs and closes");
    // The theme's goal is Integrate: Origin's three sheets per curve (T333).
    assert_eq!(project(&h).workbook(book).unwrap().sheets.len(), sheets + 6, "three result sheets per curve");
    assert_eq!(h.state().doc.undo_label(), Some("Batch peak analysis"));
}

#[test]
fn a_saved_theme_loads_back_into_a_new_peak_analyzer() {
    let file = peak_file("load-theme");
    let themes = file.parent().unwrap().join("peak-themes.json");
    let startup = Startup { paths: vec![file], peak_themes_path: Some(themes.clone()), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let a = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;

    // The window's settings are changed from the defaults, saved under a name, and the window is closed.
    h.state_mut().apply(Action::Analyze { book, columns: vec![a], kind: AnalysisKind::PeakChain }, &ctx);
    settle(&mut h);
    h.state_mut().analysis.as_mut().unwrap().set_peak_search(argos_core::analysis::PeakDirection::Negative, 5);
    h.get_by_label("Theme").click();
    h.query_all_by_role(egui::accesskit::Role::TextInput).last().expect("the theme name box").focus();
    settle(&mut h);
    h.event(egui::Event::Text("Two peaks".into()));
    settle(&mut h);
    click(&mut h, "Save as Theme");
    let saved = argos_io::peak_themes::load(&themes, "Two peaks").expect("the saved theme").spec;
    h.state_mut().analysis = None;
    settle(&mut h);

    // A new Peak Analyzer loads the theme from Load Theme: its settings are the saved ones, and they were not the
    // defaults of a new window.
    h.state_mut().apply(Action::Analyze { book, columns: vec![a], kind: AnalysisKind::PeakChain }, &ctx);
    settle(&mut h);
    let fresh = h.state().analysis.as_ref().expect("the Peak Analyzer is open").tool();
    assert_ne!(fresh, Ok(argos_core::analysis::Tool::PeakChain(saved.clone())), "the window starts elsewhere");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Load Theme")).click();
    settle(&mut h);
    h.get_by_label("Two peaks").click();
    settle(&mut h);
    assert!(h.query_by_label("Loaded the theme Two peaks").is_some(), "the window says what it loaded");
    let loaded = h.state().analysis.as_ref().expect("the Peak Analyzer is open").tool();
    assert_eq!(loaded, Ok(argos_core::analysis::Tool::PeakChain(saved)));
}

#[test]
fn a_theme_with_an_infinite_number_is_refused_and_the_window_says_so() {
    use argos_core::analysis::{ChainBaseline, Tool};
    let file = peak_file("infinite-theme");
    let themes = file.parent().unwrap().join("peak-themes.json");
    let startup = Startup { paths: vec![file], peak_themes_path: Some(themes.clone()), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let a = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;
    h.state_mut().apply(Action::Analyze { book, columns: vec![a], kind: AnalysisKind::PeakChain }, &ctx);
    settle(&mut h);

    // An older theme of the name, then Baseline Mode Constant, Custom = inf under the same name.
    let Ok(Tool::PeakChain(mut spec)) = h.state().analysis.as_ref().unwrap().tool() else { panic!("a peak chain") };
    argos_io::peak_themes::save(&themes, "Two peaks", &spec).unwrap();
    let before = std::fs::read(&themes).unwrap();
    spec.chain.baseline = ChainBaseline::Constant(f64::INFINITY);
    h.state_mut().analysis.as_mut().unwrap().load_peak_chain(&spec);
    h.query_all_by_role(egui::accesskit::Role::TextInput).last().expect("the theme name box").focus();
    settle(&mut h);
    h.event(egui::Event::Text("Two peaks".into()));
    settle(&mut h);
    click(&mut h, "Save as Theme");
    assert!(h.query_by_label("a theme cannot hold a number that is not finite").is_some(), "the window says why");
    assert_eq!(std::fs::read(&themes).unwrap(), before, "the older theme stays");
}

#[test]
fn the_batch_window_says_what_the_chosen_theme_does_and_what_it_cannot_read() {
    use argos_core::analysis::Tool;
    let file = peak_file("batch-summary");
    let themes = file.parent().unwrap().join("peak-themes.json");
    let startup = Startup { paths: vec![file], peak_themes_path: Some(themes.clone()), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    let ctx = h.ctx.clone();
    let book = project(&h).workbooks().next().unwrap().id;
    let a = project(&h).workbook(book).unwrap().sheets[0].columns[1].id;
    h.state_mut().apply(Action::Analyze { book, columns: vec![a], kind: AnalysisKind::PeakChain }, &ctx);
    settle(&mut h);
    let Ok(Tool::PeakChain(mut plain)) = h.state().analysis.as_ref().unwrap().tool() else { panic!("a peak chain") };
    plain.chain.baseline = argos_core::analysis::ChainBaseline::None;
    let mut regional = plain.clone();
    regional.regions = vec![(0.0, 10.0), (10.0, 20.0)];
    argos_io::peak_themes::save(&themes, "Plain", &plain).unwrap();
    argos_io::peak_themes::save(&themes, "Regions", &regional).unwrap();
    // A theme of another version that this one cannot read.
    let mut store: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&themes).unwrap()).unwrap();
    store["themes"].as_array_mut().unwrap().push(serde_json::json!({"name": "Future", "spec": "another version"}));
    std::fs::write(&themes, store.to_string()).unwrap();
    h.state_mut().analysis = None;
    settle(&mut h);

    h.state_mut().apply(Action::BatchPeaks { book, columns: Vec::new() }, &ctx);
    settle(&mut h);
    assert!(h.query_by_label("Baseline: none").is_some(), "the first theme's summary is shown");
    assert!(h.query_by_label("Regions: 0 to 10; 10 to 20").is_none());
    assert!(has_label_containing(&h, "cannot be read"), "the window says which theme it cannot read");
    h.get(By::new().role(egui::accesskit::Role::ComboBox).value("Plain")).click();
    settle(&mut h);
    h.get_by_label("Regions").click();
    settle(&mut h);
    assert!(h.query_by_label("Regions: 0 to 10; 10 to 20").is_some(), "the chosen theme's summary follows the list");
}

//! Export through the actual colour picker, checking file bytes and unchanged document/preferences.
use super::*;
use sheaf_core::Color;

const VALUES: [Color; 3] = [Color::rgb(17, 131, 213), Color::RED, Color::rgb(9, 45, 87)];
const PAL: &[u8] = b"JASC-PAL\r\n0100\r\n3\r\n17 131 213\r\n255 0 0\r\n9 45 87\r\n";

fn fixture(tag: &str, wells: &[Color]) -> (Harness<'static, SheafApp>, PathBuf) {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("t58-well-pal-export-{tag}-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let data = dir.join("sample.csv");
    std::fs::write(&data, "t,up,down\n1,2.5,30.5\n2,4.5,20.5\n3,6.5,10.5\n").unwrap();
    let file = dir.join("custom-colors.json");
    std::fs::write(&file, serde_json::to_vec(&serde_json::json!({"version":1,"colors":wells})).unwrap()).unwrap();
    let startup = Startup { paths: vec![data], custom_colors_path: Some(file), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| SheafApp::new(cc, startup));
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    show_window(&mut h, "Graph1 - sample");
    let id = graph(&h).id;
    h.state_mut().graphs.get_mut(&id).unwrap().selected = Some((0, ObjectKind::Legend));
    settle(&mut h);
    (h, dir)
}

fn open_color(h: &mut Harness<'static, SheafApp>) {
    click(h, "Format toolbar: Font Color");
    click(h, "Font Color: Custom RGB...");
}

fn path(h: &mut Harness<'static, SheafApp>, file: &Path) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Graph font color: Export file").click();
    settle(h);
    ctrl(h, egui::Key::A);
    h.event(egui::Event::Text(file.to_string_lossy().into_owned()));
    settle(h);
}

fn no_temporary_files(dir: &Path) {
    assert!(
        std::fs::read_dir(dir).unwrap().all(|entry| entry.unwrap().path().extension().is_none_or(|ext| ext != "tmp"))
    );
}

#[test]
fn exporting_preserves_colour_order_and_changes_only_the_chosen_palette_file() {
    let (mut h, dir) = fixture("ordered", &VALUES);
    let settings = dir.join("custom-colors.json");
    let settings_bytes = std::fs::read(&settings).unwrap();
    let settings_time = std::fs::metadata(&settings).unwrap().modified().unwrap();
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    let dirty = h.state().doc.dirty;
    let undo = h.state().doc.undo_label().map(str::to_owned);
    let id = graph(&h).id;
    let svg = sheaf_plot::render_svg(&before, id).unwrap();
    let output = dir.join("generated-export.pal");
    std::fs::write(&output, b"previous file content").unwrap();
    open_color(&mut h);
    click(&mut h, "Graph font color: Export JASC-PAL...");
    path(&mut h, &output);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(project(&h), &before, "Enter in the export field cannot apply the colour draft");
    click(&mut h, "Graph font color: Export colors");
    assert_eq!(std::fs::read(&output).unwrap(), PAL);
    assert_eq!(crate::dialogs::cond_format::load_palette_file(&output).unwrap().colors, VALUES);
    click(&mut h, "Graph font color: Export colors");
    assert_eq!(std::fs::read(&output).unwrap(), PAL);
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(h.state().doc.dirty, dirty);
    assert_eq!(h.state().doc.undo_label(), undo.as_deref());
    assert_eq!(sheaf_plot::render_svg(project(&h), id).unwrap(), svg);
    assert_eq!(std::fs::read(&settings).unwrap(), settings_bytes);
    assert_eq!(std::fs::metadata(&settings).unwrap().modified().unwrap(), settings_time);
    no_temporary_files(&dir);
}

#[test]
fn cancelling_or_a_failed_export_preserves_files_and_a_retry_can_succeed() {
    let (mut h, dir) = fixture("retry", &VALUES);
    let settings = dir.join("custom-colors.json");
    let settings_bytes = std::fs::read(&settings).unwrap();
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    let cancelled = dir.join("cancelled.pal");
    open_color(&mut h);
    click(&mut h, "Graph font color: Export JASC-PAL...");
    path(&mut h, &cancelled);
    click(&mut h, "Graph font color: Cancel palette export");
    assert!(!cancelled.exists());
    let blocked = dir.join("blocked.pal");
    std::fs::create_dir(&blocked).unwrap();
    std::fs::write(blocked.join("preserved.txt"), b"keep this file").unwrap();
    click(&mut h, "Graph font color: Export JASC-PAL...");
    path(&mut h, &blocked);
    click(&mut h, "Graph font color: Export colors");
    assert!(h.query_by_label("Could not export palette.").is_some());
    assert_eq!(std::fs::read(blocked.join("preserved.txt")).unwrap(), b"keep this file");
    no_temporary_files(&dir);
    let output = dir.join("retry-export.pal");
    path(&mut h, &output);
    click(&mut h, "Graph font color: Export colors");
    assert!(h.query_by_label("Could not export palette.").is_none());
    assert_eq!(std::fs::read(&output).unwrap(), PAL);
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(std::fs::read(&settings).unwrap(), settings_bytes);
    no_temporary_files(&dir);
}

#[test]
fn empty_wells_cannot_export_and_the_active_preferences_are_not_an_export_target() {
    let (mut empty, _) = fixture("empty", &[]);
    let before = project(&empty).clone();
    open_color(&mut empty);
    assert!(empty.get_by_label("Graph font color: Export JASC-PAL...").accesskit_node().is_disabled());
    assert_eq!(project(&empty), &before);
    drop(empty);
    let (mut h, dir) = fixture("profile", &VALUES);
    let settings = dir.join("custom-colors.json");
    let settings_bytes = std::fs::read(&settings).unwrap();
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    open_color(&mut h);
    click(&mut h, "Graph font color: Export JASC-PAL...");
    path(&mut h, &settings);
    click(&mut h, "Graph font color: Export colors");
    assert!(h.query_by_label("Choose a different file from the Custom color preferences.").is_some());
    assert_eq!(std::fs::read(&settings).unwrap(), settings_bytes);
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    no_temporary_files(&dir);
}

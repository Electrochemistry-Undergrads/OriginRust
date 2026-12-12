//! Import through real picker controls; file and document effects are checked independently.
use super::*;
use sheaf_core::Color;

const IMPORTED: Color = Color::rgb(17, 131, 213);
const OTHER: Color = Color::rgb(9, 45, 87);

fn fixture(tag: &str, wells: &[Color]) -> (Harness<'static, SheafApp>, PathBuf) {
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let dir = std::env::var_os("CARGO_TARGET_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join(format!("t58-riff-well-{tag}-{}-{stamp}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let data = dir.join("sample.csv");
    std::fs::write(&data, "t,up,down\n1,2.5,30.5\n2,4.5,20.5\n3,6.5,10.5\n").unwrap();
    let file = dir.join("custom-colors.json");
    std::fs::write(&file, serde_json::to_vec(&serde_json::json!({"version":1,"colors":wells})).unwrap()).unwrap();
    (start_with(&data, &file), dir)
}

fn start_with(data: &Path, file: &Path) -> Harness<'static, SheafApp> {
    let startup =
        Startup { paths: vec![data.to_path_buf()], custom_colors_path: Some(file.to_path_buf()), ..Default::default() };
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
    h
}

fn open_import(h: &mut Harness<'static, SheafApp>) {
    click(h, "Format toolbar: Font Color");
    click(h, "Font Color: Custom RGB...");
    click(h, "Graph font color: Import Microsoft PAL...");
}

fn path(h: &mut Harness<'static, SheafApp>, file: &Path) {
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Graph font color: Palette file").click();
    settle(h);
    ctrl(h, egui::Key::A);
    h.event(egui::Event::Text(file.to_string_lossy().into_owned()));
    settle(h);
}

fn wells(file: &Path) -> Vec<Color> {
    let value: serde_json::Value = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
    assert_eq!(value["version"], 1);
    serde_json::from_value(value["colors"].clone()).unwrap()
}

#[test]
fn palette_import_adds_unique_wells_without_applying_and_survives_restart() {
    let (mut h, dir) = fixture("restart", &[Color::RED]);
    let input = dir.join("generated.PAL");
    let bytes = riff(&[[17, 131, 213], [255, 0, 0], [17, 131, 213], [9, 45, 87]]);
    std::fs::write(&input, &bytes).unwrap();
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    let dirty = h.state().doc.dirty;
    let undo = h.state().doc.undo_label().map(str::to_owned);
    let id = graph(&h).id;
    let svg = sheaf_plot::render_svg(&before, id).unwrap();
    open_import(&mut h);
    path(&mut h, &input);
    h.key_press(egui::Key::Enter);
    settle(&mut h);
    assert_eq!(project(&h), &before, "Enter in the file field cannot apply the graph font draft");
    click(&mut h, "Graph font color: Import colors");
    assert_eq!(wells(&dir.join("custom-colors.json")), [Color::RED, IMPORTED, OTHER]);
    assert_eq!(std::fs::read(&input).unwrap(), bytes);
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    assert_eq!(h.state().doc.dirty, dirty);
    assert_eq!(h.state().doc.undo_label(), undo.as_deref());
    assert_eq!(sheaf_plot::render_svg(project(&h), id).unwrap(), svg);
    click(&mut h, "Cancel font color");
    let saved = std::fs::read(dir.join("custom-colors.json")).unwrap();
    drop(h);
    let mut fresh = start_with(&dir.join("sample.csv"), &dir.join("custom-colors.json"));
    let before = project(&fresh).clone();
    let id = graph(&fresh).id;
    click(&mut fresh, "Format toolbar: Font Color");
    click(&mut fresh, "Font Color: Custom colors");
    click(&mut fresh, "Font Color: Custom 17,131,213");
    let mut expected = before.clone();
    expected.graph_mut(id).unwrap().layers[0].legend.font.color = IMPORTED;
    assert_eq!(project(&fresh), &expected);
    assert!(sheaf_plot::render_svg(project(&fresh), id).unwrap().contains("#1183D5"));
    menu(&mut fresh, "Edit", "Undo");
    assert_eq!(project(&fresh), &before);
    assert_eq!(std::fs::read(dir.join("custom-colors.json")).unwrap(), saved);
}

#[test]
fn a_bad_or_cancelled_import_keeps_wells_and_document_then_can_retry() {
    let (mut h, dir) = fixture("retry", &[Color::BLUE]);
    let file = dir.join("custom-colors.json");
    let saved = std::fs::read(&file).unwrap();
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    let input = dir.join("generated.PAL");
    std::fs::write(&input, {
        let mut bytes = riff(&[[17, 131, 213]]);
        bytes.pop();
        bytes
    })
    .unwrap();
    open_import(&mut h);
    path(&mut h, &input);
    click(&mut h, "Graph font color: Cancel palette import");
    assert_eq!(std::fs::read(&file).unwrap(), saved, "cancel never imports a valid prefix");
    click(&mut h, "Graph font color: Import Microsoft PAL...");
    path(&mut h, &input);
    click(&mut h, "Graph font color: Import colors");
    assert_eq!(std::fs::read(&file).unwrap(), saved, "a bad second color cannot import the first");
    assert!(h.query_by_label("Microsoft PAL file size does not match its RIFF header.").is_some());
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
    std::fs::write(&input, riff(&[[17, 131, 213]])).unwrap();
    click(&mut h, "Graph font color: Import colors");
    assert!(h.query_by_label("Microsoft PAL file size does not match its RIFF header.").is_none());
    assert_eq!(wells(&file), [Color::BLUE, IMPORTED]);
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
}

#[test]
fn a_full_pool_accepts_duplicates_but_rejects_new_colors_without_a_partial_write() {
    let initial: Vec<_> = (0..64).map(|r| Color::rgb(r, 17, 213)).collect();
    let (mut h, dir) = fixture("capacity", &initial);
    let file = dir.join("custom-colors.json");
    let saved = std::fs::read(&file).unwrap();
    let before = project(&h).clone();
    let revision = h.state().doc.revision();
    let input = dir.join("generated.PAL");
    std::fs::write(&input, riff(&[[0, 17, 213], [63, 17, 213]])).unwrap();
    open_import(&mut h);
    path(&mut h, &input);
    click(&mut h, "Graph font color: Import colors");
    assert_eq!(std::fs::read(&file).unwrap(), saved, "duplicate-only imports do not rewrite preferences");
    std::fs::write(&input, riff(&[[0, 17, 213], [17, 131, 213], [9, 45, 87]])).unwrap();
    click(&mut h, "Graph font color: Import colors");
    assert!(h.query_by_label("This palette would exceed the 64 custom colors limit.").is_some());
    assert_eq!(wells(&file), initial);
    assert_eq!(std::fs::read(&file).unwrap(), saved);
    assert_eq!(project(&h), &before);
    assert_eq!(h.state().doc.revision(), revision);
}

fn riff(colors: &[[u8; 3]]) -> Vec<u8> {
    let length = 4 + colors.len() * 4;
    let mut result = b"RIFF".to_vec();
    result.extend(((12 + length) as u32).to_le_bytes());
    result.extend(b"PAL data");
    result.extend((length as u32).to_le_bytes());
    result.extend([0, 3]);
    result.extend((colors.len() as u16).to_le_bytes());
    for color in colors {
        result.extend(color);
        result.push(0);
    }
    result
}

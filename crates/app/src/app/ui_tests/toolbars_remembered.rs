//! View > Toolbars remembers the hidden bars at the next start (T843): the bars switched off stay off
//! when the program starts again with the same settings file. The file is in a temporary folder.
use super::*;
use crate::toolbar::Bar;

fn start_with_toolbars(file: PathBuf) -> Harness<'static, ArgosApp> {
    let startup = Startup { toolbars_path: Some(file), ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    h.state_mut().panels.set_pinned(PanelId::Explorer, true);
    settle(&mut h);
    h
}

#[test]
fn a_bar_hidden_in_view_toolbars_is_still_hidden_at_the_next_start() {
    let dir = std::env::temp_dir().join(format!("argos-app-toolbars-start-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("toolbars.json");
    {
        let mut h = start_with_toolbars(file.clone());
        assert!(h.state().toolbars.shown(Bar::Mask));
        menu(&mut h, "View", "Toolbars...");
        settle(&mut h);
        h.get_by_role_and_label(egui::accesskit::Role::CheckBox, "Mask").click();
        settle(&mut h);
        assert!(!h.state().toolbars.shown(Bar::Mask), "the Mask bar is hidden");
        assert!(file.exists(), "the choice is written at once");
    }
    let h = start_with_toolbars(file);
    assert!(!h.state().toolbars.shown(Bar::Mask), "the Mask bar stays hidden at the next start");
    assert!(h.state().toolbars.shown(Bar::Column), "the other bars are shown");
}

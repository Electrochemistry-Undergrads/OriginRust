//! Help > Check for Updates and the update settings of the window (crates/app/src/updater.rs).

use super::*;
use crate::updater::Install;
use eframe::App as _;

/// A program file beside its settings folder, in a folder of its own.
fn installed(tag: &str) -> (PathBuf, Install) {
    let dir = std::env::temp_dir().join(format!("argos-app-update-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let exe = dir.join("argos-app");
    std::fs::write(&exe, b"program").unwrap();
    let install = Install::at(exe, &dir.join("autosave.json"));
    (dir, install)
}

#[test]
fn check_for_updates_during_the_check_at_start_asks_for_the_answer() {
    let mut h = start(vec![data_file("update-menu")]);
    let (tx, rx) = std::sync::mpsc::channel::<crate::updater::Outcome>();
    h.state_mut().update_run = Some((false, rx));
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::CheckForUpdates, &ctx);
    settle(&mut h);
    assert!(
        h.state().update_run.as_ref().is_some_and(|(from_menu, _)| *from_menu),
        "the running check now reports its answer in a message"
    );
    tx.send(crate::updater::Outcome::UpToDate).unwrap();
    settle(&mut h);
    assert!(h.state().update_run.is_none());
    assert_eq!(h.state().message.as_ref().map(|m| m.1.as_str()), Some("Argos is up to date."));
}

#[test]
fn a_new_version_keeps_its_old_copy_until_its_first_frame_is_drawn() {
    let (dir, install) = installed("first-frame");
    let failed = dir.join("argos-app.failed-1");
    std::fs::write(&failed, b"old copy").unwrap();
    // The harness would draw until the screen is still, which is more than one frame, so the frames are run here.
    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut frame = eframe::Frame::_new_kittest();
    let startup = Startup { update_install: Some(install), ..Default::default() };
    let mut app = ArgosApp::new(&cc, startup);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1280.0, 800.0))),
        ..Default::default()
    };
    // A new worksheet font discards the first try, so egui calls the app twice before anything is on the screen.
    let mut calls = 0;
    let _ = ctx.run(input.clone(), |ctx| {
        calls += 1;
        app.update(ctx, &mut frame);
        ctx.request_discard("a new font");
    });
    assert_eq!(calls, 2);
    assert!(failed.exists(), "nothing is on the screen yet");
    let _ = ctx.run(input, |ctx| app.update(ctx, &mut frame));
    assert!(!failed.exists(), "the second frame shows the first one was drawn");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_menu_says_that_updates_are_off_in_a_run_without_them() {
    let mut h = start(vec![data_file("update-off")]);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::CheckForUpdates, &ctx);
    assert!(h.state().update_run.is_none());
    assert_eq!(h.state().message.as_ref().map(|m| m.1.as_str()), Some("Updates are turned off in this run."));
}

#[test]
fn the_options_box_turns_the_check_at_start_off() {
    let (dir, install) = installed("options-clear");
    let startup = Startup { update_install: Some(install.clone()), update_check_at_start: true, ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    settle(&mut h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Options, &ctx);
    settle(&mut h);
    h.get_by_label("Check for updates when Argos starts").click();
    settle(&mut h);
    assert!(install.check_at_start(), "not before OK");
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(!install.check_at_start());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn options_ok_keeps_the_check_at_start_that_argos_was_told_to_skip() {
    let (dir, install) = installed("options");
    // ARGOS_NO_UPDATE_CHECK: the check at start is off for this run, and no choice was made in Options.
    let startup = Startup { update_install: Some(install.clone()), update_check_at_start: false, ..Default::default() };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, startup));
    settle(&mut h);
    let ctx = h.ctx.clone();
    h.state_mut().apply(Action::Options, &ctx);
    settle(&mut h);
    h.get_by_label("OK").click();
    settle(&mut h);
    assert!(h.state().options.is_none());
    assert!(install.check_at_start(), "the saved setting is still on");
    assert!(!install.state.exists(), "nothing was written");
    let _ = std::fs::remove_dir_all(&dir);
}

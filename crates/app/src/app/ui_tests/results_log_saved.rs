//! The Results Log is saved with the project, comes back when it is opened, and is empty after New (T825).
use super::autosave::{MINUTE, orphans, plant_orphan, recovery_file, start_in, wait_for_write};
use super::*;

fn settle(h: &mut Harness<'static, ArgosApp>) {
    h.run_steps(30);
}

/// A fresh, empty folder for one test (the project files of the test go there).
fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-app-results-log-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn start() -> Harness<'static, ArgosApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .with_step_dt(0.02)
        .build_eframe(|cc| ArgosApp::new(cc, Startup::default()));
    settle(&mut h);
    h
}

#[test]
fn the_results_log_is_saved_with_the_project_and_comes_back_on_open() {
    let dir = scratch("saved");
    let file = dir.join("log.argos");
    let mut h = start();
    h.state_mut().logs.result("Fit A", vec!["x = 1".into()]);
    assert!(h.state_mut().save_to(file.clone()));
    // The open project keeps the reports in the log, not in the document (so that undo does not copy them).
    assert!(project(&h).results_log.is_empty());

    let ctx = h.ctx.clone();
    h.state_mut().do_pending(Pending::New, &ctx);
    settle(&mut h);
    assert!(h.state().logs.results.is_empty(), "New starts without the reports of the project before");

    assert!(h.state_mut().load_project(file));
    settle(&mut h);
    let [block] = h.state().logs.results.as_slice() else { panic!("expected one saved report") };
    assert_eq!(block.title, "Fit A");
    assert_eq!(block.lines, vec!["x = 1".to_string()]);
    assert!(block.at.is_none(), "a report read from a file has no time of its own");
}

#[test]
fn opening_a_project_without_a_log_leaves_no_reports_of_the_one_before() {
    let dir = scratch("other");
    let plain = dir.join("plain.argos");
    let mut h = start();
    assert!(h.state_mut().save_to(plain.clone()));
    h.state_mut().logs.result("Old run", vec!["y = 2".into()]);

    assert!(h.state_mut().load_project(plain));
    settle(&mut h);
    assert!(h.state().logs.results.is_empty());
}

#[test]
fn recover_brings_back_the_results_log_and_keeps_it_in_our_own_copy() {
    let dir = scratch("recover");
    let original = scratch("recover-original").join("lab.argos");
    // A project of a crashed run, with one report in its log (as a project saved with reports has).
    let h = super::start(vec![data_file("results-log-recover")]);
    let mut planted = h.state().doc.project().clone();
    planted.results_log = vec![argos_core::LoggedResult { title: "Fit A".into(), lines: vec!["x = 1".into()] }];
    plant_orphan(&dir, &planted, Some(&original));
    drop(h);

    let mut h = start_in(Vec::new(), &dir, None);
    assert_eq!(orphans(&dir), 1);
    click(&mut h, "Recover");
    let [block] = h.state().logs.results.as_slice() else { panic!("expected the recovered report") };
    assert_eq!(block.title, "Fit A");
    assert_eq!(block.lines, vec!["x = 1".to_string()]);
    assert!(project(&h).results_log.is_empty(), "the document does not hold the log");
    // This run's own copy keeps the log, so the next recovery of it does not lose the report.
    let own = argos_io::project_file::load(&recovery_file(&h)).unwrap();
    assert_eq!(own.results_log, planted.results_log);
}

#[test]
fn the_timed_autosave_writes_the_results_log() {
    let dir = scratch("autosave");
    let mut h = start_in(vec![data_file("results-log-autosave")], &dir, None);
    h.state_mut().logs.result("Fit A", vec!["x = 1".into()]);
    assert!(h.state().doc.dirty, "the import made the project modified");
    assert!(!recovery_file(&h).exists());

    h.state_mut().autosave.advance(13 * MINUTE);
    wait_for_write(&mut h);
    let written = argos_io::project_file::load(&recovery_file(&h)).unwrap();
    let expected = argos_core::LoggedResult { title: "Fit A".into(), lines: vec!["x = 1".into()] };
    assert_eq!(written.results_log, vec![expected]);
    assert!(project(&h).results_log.is_empty(), "the document does not hold the log");
}

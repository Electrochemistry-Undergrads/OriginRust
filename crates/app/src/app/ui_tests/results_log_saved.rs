//! The Results Log is saved with the project, comes back when it is opened, and is empty after New (T825).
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

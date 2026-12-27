//! The backup before saving, the copy of an unsaved project and Help > Open Folder (T787). Every test uses its own
//! folders under the temporary folder.

use super::*;
use argos_io::project_file;
use argos_io::safety_copies::{Folders, unsaved_original};
use std::time::{Duration, SystemTime};

struct Place {
    dir: PathBuf,
    folders: Folders,
}

impl Place {
    fn new(tag: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("argos-app-nets-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let folders = Folders::beside(&dir.join("Recovery")).unwrap();
        Place { dir, folders }
    }

    fn start(&self, paths: Vec<PathBuf>) -> Harness<'static, ArgosApp> {
        let startup = Startup {
            paths,
            recovery_dir: Some(self.dir.join("Recovery")),
            copy_dirs: Some(self.folders.clone()),
            settings_path: Some(self.dir.join("autosave.json")),
            recent_path: Some(self.dir.join("recent.json")),
            ..Default::default()
        };
        let mut h = Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .with_step_dt(0.02)
            .build_eframe(|cc| ArgosApp::new(cc, startup));
        settle(&mut h);
        h
    }

    fn unsaved(&self, name: &str) -> PathBuf {
        self.folders.unsaved.join(name)
    }

    fn backup(&self, name: &str) -> PathBuf {
        self.folders.backup.join(name)
    }
}

fn names(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn content(project: &Project) -> Project {
    let mut p = project.clone();
    p.window_places.clear();
    p
}

fn act(h: &mut Harness<'static, ArgosApp>, action: Action) {
    let ctx = h.ctx.clone();
    h.state_mut().apply(action, &ctx);
    settle(h);
}

/// Makes a file `days` old.
fn age(path: &Path, days: u64) {
    let when = SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
    std::fs::OpenOptions::new().write(true).open(path).unwrap().set_modified(when).unwrap();
}

/// File > New and the answer "Don't save".
fn new_without_saving(h: &mut Harness<'static, ArgosApp>) {
    act(h, Action::NewProject);
    click(h, "Don't save");
}

fn open(h: &mut Harness<'static, ArgosApp>, path: &Path) {
    h.state_mut().open_picked(path.to_path_buf());
    settle(h);
}

/// Makes the project modified.
fn change(h: &mut Harness<'static, ArgosApp>) {
    act(h, Action::NewGraph);
    assert!(h.state().doc.dirty);
}

#[test]
fn dont_save_keeps_the_project_as_untitled_and_it_opens_with_equal_data() {
    let place = Place::new("untitled");
    let mut h = place.start(vec![data_file("nets-untitled")]);
    let before = content(h.state().doc.project());
    act(&mut h, Action::NewProject);
    assert!(names(&place.folders.unsaved).is_empty(), "nothing before the answer");
    click(&mut h, "Cancel");
    assert!(names(&place.folders.unsaved).is_empty(), "nor after Cancel");
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    assert!(h.state().doc.project().windows.is_empty(), "the new project is there");
    assert_eq!(names(&place.folders.unsaved), ["UNTITLED.argos"]);

    let copy = place.unsaved("UNTITLED.argos");
    h.state_mut().open_picked(copy.clone());
    settle(&mut h);
    assert_eq!(content(h.state().doc.project()), before);
    assert!(h.state().path.is_none() && h.state().recovered_from.is_none(), "Save asks for a name");
    assert!(h.state().recent.projects().iter().all(|p| *p != copy), "not among the recent projects");
    assert_ne!(h.state().folder(), Some(place.folders.unsaved.clone()));

    // Saving it under a name of its own removes the copy.
    assert!(h.state_mut().save_to(place.dir.join("kept.argos")));
    settle(&mut h);
    assert!(names(&place.folders.unsaved).is_empty());
    assert_eq!(content(&project_file::load(&place.dir.join("kept.argos")).unwrap()), before);
}

#[test]
fn a_named_project_keeps_its_name_and_a_later_save_removes_the_copy() {
    let place = Place::new("named");
    let file = place.dir.join("thesis.argos");
    let mut h = place.start(vec![data_file("nets-named")]);
    assert!(h.state_mut().save_to(file.clone()));
    change(&mut h);
    let changed = content(h.state().doc.project());
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    let copy = place.unsaved("thesis.argos");
    assert_eq!(unsaved_original(&copy), Some(Some(file.clone())));
    assert_eq!(content(&project_file::load(&copy).unwrap()), changed);
    assert_ne!(content(&project_file::load(&file).unwrap()), changed, "the user's file is not touched");
    // The new project has nothing to do with the old one.
    change(&mut h);
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    assert_eq!(names(&place.folders.unsaved), ["UNTITLED.argos", "thesis.argos"]);

    h.state_mut().open_picked(copy);
    settle(&mut h);
    assert_eq!(h.state().recovered_from.as_deref(), Some(file.as_path()), "Save suggests the file it had");
    assert!(h.state_mut().save_to(file.clone()));
    assert_eq!(content(&project_file::load(&file).unwrap()), changed);
    assert_eq!(names(&place.folders.unsaved), ["UNTITLED.argos"]);
}

#[test]
fn quitting_without_saving_keeps_the_copy_too() {
    let place = Place::new("quit");
    let mut h = place.start(vec![data_file("nets-quit")]);
    let before = content(h.state().doc.project());
    act(&mut h, Action::Quit);
    click(&mut h, "Don't save");
    h.state_mut().end_autosave();
    assert_eq!(content(&project_file::load(&place.unsaved("UNTITLED.argos")).unwrap()), before);
    drop(h);
    // The next start does not call it a crash.
    let h = place.start(Vec::new());
    assert!(h.state().recovery_offer.is_none());
    assert_eq!(names(&place.folders.unsaved), ["UNTITLED.argos"]);
}

#[test]
fn opening_the_unsaved_copy_over_an_untitled_project_does_not_lose_it() {
    let place = Place::new("clash");
    let mut h = place.start(vec![data_file("nets-clash")]);
    let first = content(h.state().doc.project());
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    change(&mut h);
    let second = content(h.state().doc.project());
    let copy = place.unsaved("UNTITLED.argos");
    h.state_mut().open_picked(copy.clone());
    settle(&mut h);
    click(&mut h, "Don't save");
    assert_eq!(content(h.state().doc.project()), first, "the copy that was asked for");
    assert_eq!(content(&project_file::load(&copy).unwrap()), first);
    assert_eq!(content(&project_file::load(&place.unsaved("UNTITLED (2).argos")).unwrap()), second);
    // Changed again and again not saved: its own copy has the last changes.
    change(&mut h);
    let third = content(h.state().doc.project());
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    assert_eq!(content(&project_file::load(&copy).unwrap()), third);
    assert_eq!(names(&place.folders.unsaved), ["UNTITLED (2).argos", "UNTITLED.argos"]);
}

#[test]
fn a_copy_moved_to_the_users_folder_is_an_ordinary_file() {
    let place = Place::new("moved");
    let mut h = place.start(vec![data_file("nets-moved")]);
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    let mine = place.dir.join("mine.argos");
    std::fs::rename(place.unsaved("UNTITLED.argos"), &mine).unwrap();
    h.state_mut().open_picked(mine.clone());
    settle(&mut h);
    assert_eq!(h.state().path.as_deref(), Some(mine.as_path()));
    let bytes = std::fs::read(&mine).unwrap();
    // Neither a save under another name nor "Don't save" touches it.
    assert!(h.state_mut().save_to(place.dir.join("other.argos")));
    assert_eq!(std::fs::read(&mine).unwrap(), bytes);
    h.state_mut().open_picked(mine.clone());
    settle(&mut h);
    change(&mut h);
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    assert_eq!(std::fs::read(&mine).unwrap(), bytes);
    assert_eq!(names(&place.folders.unsaved), ["mine.argos"]);
}

#[test]
fn a_save_first_copies_the_version_on_disk() {
    let place = Place::new("backup");
    let file = place.dir.join("lab.argos");
    let mut h = place.start(vec![data_file("nets-backup")]);
    assert!(h.state_mut().save_to(file.clone()));
    assert!(names(&place.folders.backup).is_empty(), "there was no version before");
    for _ in 0..2 {
        let on_disk = std::fs::read(&file).unwrap();
        change(&mut h);
        assert!(h.state_mut().save(false));
        assert_eq!(std::fs::read(place.backup("lab.argos")).unwrap(), on_disk);
        assert_ne!(std::fs::read(&file).unwrap(), on_disk);
    }
    assert_eq!(names(&place.folders.backup), ["lab.argos"]);

    // The backup opens without its file name, so that Save cannot write over it.
    let kept = content(&project_file::load(&place.backup("lab.argos")).unwrap());
    h.state_mut().open_picked(place.backup("lab.argos"));
    settle(&mut h);
    assert_eq!(content(h.state().doc.project()), kept);
    assert!(h.state().path.is_none());
    assert_ne!(h.state().folder(), Some(place.folders.backup.clone()), "and the chooser starts elsewhere");
}

#[test]
fn a_backup_that_fails_warns_and_the_save_goes_on() {
    let place = Place::new("backup-fails");
    let file = place.dir.join("lab.argos");
    let mut h = place.start(vec![data_file("nets-backup-fails")]);
    assert!(h.state_mut().save_to(file.clone()));
    std::fs::write(&place.folders.backup, "a file where the folder should be").unwrap();
    change(&mut h);
    assert!(h.state_mut().save(false));
    assert!(!h.state().doc.dirty);
    assert_eq!(content(&project_file::load(&file).unwrap()), content(h.state().doc.project()));
    assert!(h.state().logs.messages.iter().any(|m| m.text.contains("Could not back up the previous version")));
}

#[test]
fn the_switches_of_the_options_window_turn_both_copies_off() {
    let place = Place::new("off");
    let mut h = place.start(vec![data_file("nets-off")]);
    menu(&mut h, "Tools", "Options...");
    click(&mut h, "Backup project before saving");
    click(&mut h, "Autosave Unsaved Project");
    click(&mut h, "OK");
    let kept = argos_io::recovery::AutosaveSettings::load(&place.dir.join("autosave.json"));
    assert!(kept.enabled && !kept.backup && !kept.unsaved);
    let file = place.dir.join("lab.argos");
    assert!(h.state_mut().save_to(file));
    change(&mut h);
    assert!(h.state_mut().save(false));
    change(&mut h);
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    assert!(!place.folders.backup.exists() && !place.folders.unsaved.exists());
}

#[test]
fn a_run_without_folders_writes_nothing_and_greys_open_folder() {
    let mut h = start(vec![data_file("nets-none")]);
    assert!(h.state().startup.copy_dirs.is_none(), "the tests' own start has no folders");
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    menu_path(&mut h, &["Help", "Open Folder"]);
    for item in ["Autosave", "Project Backup", "Unsaved Projects"] {
        assert!(!entry_enabled(&h, item), "{item}");
    }
}

#[test]
fn help_open_folder_shows_the_three_folders() {
    let place = Place::new("open-folder");
    let mut h = place.start(Vec::new());
    for item in ["Autosave", "Project Backup", "Unsaved Projects"] {
        menu_path(&mut h, &["Help", "Open Folder", item]);
        close_menus(&mut h);
    }
    let wanted = [place.dir.join("Recovery"), place.folders.backup.clone(), place.folders.unsaved.clone()];
    assert_eq!(h.state().shown_folders, wanted);
    assert!(wanted.iter().all(|d| d.is_dir()), "a folder that holds nothing yet is made");
}

#[test]
fn start_up_drops_copies_older_than_seven_days_and_no_backups() {
    let place = Place::new("prune");
    let mut h = place.start(vec![data_file("nets-prune")]);
    act(&mut h, Action::NewProject);
    click(&mut h, "Don't save");
    drop(h);
    let copy = place.unsaved("UNTITLED.argos");
    std::fs::create_dir_all(&place.folders.backup).unwrap();
    std::fs::copy(&copy, place.backup("old.argos")).unwrap();
    age(&copy, 6);
    place.start(Vec::new());
    assert!(copy.exists());
    age(&copy, 8);
    age(&place.backup("old.argos"), 800);
    let h = place.start(Vec::new());
    assert!(!copy.exists());
    assert!(place.backup("old.argos").exists());
    assert!(h.state().logs.messages.iter().any(|m| m.text.contains("older than 7 days")));
    assert!(!has_label(&h, "Recover"));
}

#[test]
fn dont_save_never_writes_over_the_users_own_file_in_the_unsaved_folder() {
    let place = Place::new("own-file");
    let mut h = place.start(vec![data_file("nets-own-file")]);
    new_without_saving(&mut h);
    // The user opens the copy and saves it under a name of its own, in the same folder.
    open(&mut h, &place.unsaved("UNTITLED.argos"));
    let mine = place.unsaved("thesis.argos");
    assert!(h.state_mut().save_to(mine.clone()));
    let bytes = std::fs::read(&mine).unwrap();
    change(&mut h);
    new_without_saving(&mut h);
    assert_eq!(std::fs::read(&mine).unwrap(), bytes, "the user declined to save");
    assert_eq!(names(&place.folders.unsaved), ["thesis (2).argos", "thesis.argos"]);
    // Opened again, changed and not saved: the same, and one copy is enough.
    open(&mut h, &mine);
    change(&mut h);
    let changed = content(h.state().doc.project());
    new_without_saving(&mut h);
    assert_eq!(std::fs::read(&mine).unwrap(), bytes);
    assert_eq!(names(&place.folders.unsaved), ["thesis (2).argos", "thesis.argos"]);
    assert_eq!(content(&project_file::load(&place.unsaved("thesis (2).argos")).unwrap()), changed);
    // A week later the copy goes and the user's file stays.
    drop(h);
    age(&mine, 8);
    age(&place.unsaved("thesis (2).argos"), 8);
    place.start(Vec::new());
    assert_eq!(names(&place.folders.unsaved), ["thesis.argos"]);
    assert_eq!(std::fs::read(&mine).unwrap(), bytes);
}

#[test]
fn a_file_of_the_user_named_untitled_is_spared_too() {
    let place = Place::new("bystander");
    let mut h = place.start(vec![data_file("nets-bystander")]);
    let mine = place.unsaved("UNTITLED.argos");
    std::fs::create_dir_all(&place.folders.unsaved).unwrap();
    project_file::save(&Project::new(), &mine).unwrap();
    let bytes = std::fs::read(&mine).unwrap();
    let before = content(h.state().doc.project());
    new_without_saving(&mut h);
    assert_eq!(std::fs::read(&mine).unwrap(), bytes);
    assert_eq!(content(&project_file::load(&place.unsaved("UNTITLED (2).argos")).unwrap()), before);
}

#[test]
fn an_old_copy_that_argos_is_started_with_is_opened_and_not_dropped() {
    let place = Place::new("start-with-old");
    let mut h = place.start(vec![data_file("nets-start-with-old")]);
    let before = content(h.state().doc.project());
    new_without_saving(&mut h);
    drop(h);
    let copy = place.unsaved("UNTITLED.argos");
    let other = place.unsaved("other.argos");
    std::fs::copy(&copy, &other).unwrap();
    age(&copy, 8);
    age(&other, 8);
    let h = place.start(vec![copy.clone()]);
    assert_eq!(content(h.state().doc.project()), before);
    assert_eq!(names(&place.folders.unsaved), ["UNTITLED.argos"], "the other one is dropped as always");
    drop(h);
    // The same for a recovery file of more than 30 days.
    let orphan = plant_orphan(&place, &before, None);
    age(&orphan, 31);
    let h = place.start(vec![orphan.clone()]);
    assert_eq!(content(h.state().doc.project()), before);
    assert!(orphan.exists());
}

/// What a crashed run leaves in the recovery folder: the project file.
fn plant_orphan(place: &Place, project: &Project, original: Option<&Path>) -> PathBuf {
    argos_io::recovery::Session::start(&place.dir.join("Recovery")).unwrap().save(project, original).unwrap()
}

#[test]
fn a_recovery_file_opened_from_its_folder_is_nobodys_file() {
    let place = Place::new("recovery-file");
    let mut h = place.start(vec![data_file("nets-recovery-file")]);
    let before = content(h.state().doc.project());
    let file = place.dir.join("lab.argos");
    assert!(h.state_mut().save_to(file.clone()));
    let orphan = plant_orphan(&place, &before, Some(&file));
    open(&mut h, &orphan);
    assert_eq!(content(h.state().doc.project()), before);
    assert!(h.state().path.is_none(), "Save must not write into the recovery folder");
    assert_eq!(h.state().recovered_from.as_deref(), Some(file.as_path()));
    assert_eq!(h.state().folder().as_deref(), Some(place.dir.as_path()));
    assert!(h.state().doc.dirty, "its file may be removed, so it counts as not saved");
    assert!(h.state().recent.projects().iter().all(|p| *p != orphan));
    // Saved: the recovery is not offered again.
    assert!(h.state_mut().save_to(file.clone()));
    assert!(!orphan.exists());
    assert_eq!(content(&project_file::load(&file).unwrap()), before);

    // One without a known file: no name to suggest, and the choosers start elsewhere.
    let orphan = plant_orphan(&place, &before, None);
    open(&mut h, &orphan);
    assert!(h.state().path.is_none() && h.state().recovered_from.is_none());
    assert_ne!(h.state().folder(), Some(place.dir.join("Recovery")));
    // Not saved: the copy goes to the unsaved folder and the recovery file stays.
    new_without_saving(&mut h);
    assert_eq!(names(&place.folders.unsaved), ["UNTITLED.argos"]);
    assert!(orphan.exists());

    // A project of the user that lies in the recovery folder is an ordinary file.
    let mine = place.dir.join("Recovery").join("thesis.argos");
    project_file::save(&before, &mine).unwrap();
    open(&mut h, &mine);
    assert_eq!(h.state().path.as_deref(), Some(mine.as_path()));
    assert!(!h.state().doc.dirty);
}

#[test]
fn the_recovery_file_argos_is_started_with_is_not_offered_as_well() {
    let place = Place::new("recovery-start");
    let project = Project::new();
    let (first, second) = (plant_orphan(&place, &project, None), plant_orphan(&place, &project, None));
    let h = place.start(vec![second.clone()]);
    let offered: Vec<PathBuf> =
        h.state().recovery_offer.as_ref().unwrap().orphans.iter().map(|r| r.project.clone()).collect();
    assert_eq!(offered, std::slice::from_ref(&first));
    drop(h);
    std::fs::remove_file(&first).unwrap();
    let h = place.start(vec![second.clone()]);
    assert!(h.state().recovery_offer.is_none() && second.exists());
}

#[test]
fn opening_this_runs_own_recovery_file_does_not_lose_it() {
    let place = Place::new("own-recovery");
    let mut h = place.start(vec![data_file("nets-own-recovery")]);
    let before = content(h.state().doc.project());
    let snapshot = h.state().autosave_snapshot();
    let revision = h.state().doc.revision();
    h.state_mut().autosave.write_now(&snapshot, None, revision).unwrap();
    let own = h.state().autosave.project_path().unwrap();
    open(&mut h, &own);
    click(&mut h, "Don't save");
    settle(&mut h);
    assert_eq!(content(h.state().doc.project()), before);
    assert!(h.state().path.is_none() && h.state().doc.dirty);
    assert!(own.exists(), "the recovery stays while the project is not saved");
}

#[test]
fn choosers_do_not_start_in_the_backup_folder_after_an_opj_from_there() {
    let place = Place::new("backup-opj");
    let mut h = place.start(vec![data_file("nets-backup-opj")]);
    let file = place.dir.join("lab.opj");
    assert!(h.state_mut().save_to(file.clone()));
    assert!(h.state_mut().save(false));
    // As the backup of a file that Origin wrote: no companion, so it is read from the .opj.
    std::fs::remove_file(place.backup("lab.opj.argos")).unwrap();
    open(&mut h, &place.backup("lab.opj"));
    assert!(h.state().path.is_none());
    assert_ne!(h.state().folder(), Some(place.folders.backup.clone()));
}

#[test]
fn restoring_a_damaged_project_keeps_the_good_backup() {
    let place = Place::new("restore");
    let file = place.dir.join("lab.argos");
    let mut h = place.start(vec![data_file("nets-restore")]);
    assert!(h.state_mut().save_to(file.clone()));
    assert!(h.state_mut().save(false));
    let good = std::fs::read(place.backup("lab.argos")).unwrap();
    std::fs::write(&file, "corrupted").unwrap();
    open(&mut h, &place.backup("lab.argos"));
    // The save fails: a folder is where its temporary file goes.
    let blocked = place.dir.join(format!(".lab.argos.{}.tmp", std::process::id()));
    std::fs::create_dir(&blocked).unwrap();
    assert!(!h.state_mut().save_to(file.clone()));
    assert_eq!(std::fs::read(place.backup("lab.argos")).unwrap(), good);
    assert_eq!(std::fs::read(place.backup("lab (2).argos")).unwrap(), b"corrupted", "nothing is thrown away");
    assert!(!h.state_mut().save_to(file.clone()));
    assert_eq!(names(&place.folders.backup), ["lab (2).argos", "lab.argos"], "a second try keeps no second copy");
    // The next try works, and from then on the project has its one backup again.
    std::fs::remove_dir(&blocked).unwrap();
    h.state_mut().message = None;
    assert!(h.state_mut().save_to(file.clone()));
    assert_eq!(std::fs::read(place.backup("lab.argos")).unwrap(), good);
    let restored = std::fs::read(&file).unwrap();
    assert!(h.state_mut().save(false));
    assert_eq!(std::fs::read(place.backup("lab.argos")).unwrap(), restored);
}

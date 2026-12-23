use super::*;
use argos_core::column::{Column, ColumnData, Designation};
use argos_core::ids::{ColumnId, WindowId};
use argos_core::worksheet::{Workbook, Worksheet};

const DAY: Duration = Duration::from_secs(24 * 60 * 60);

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("argos-io-copies-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn project(title: &str, values: &[f64]) -> Project {
    let mut sheet = Worksheet::new("Data");
    sheet.columns = vec![Column::new(ColumnId(0), "A", Designation::X, ColumnData::numeric(values.to_vec()))];
    let mut book = Workbook::new(WindowId(0), title);
    book.sheets = vec![sheet];
    let mut p = Project::new();
    p.adopt_named_workbook(book);
    p
}

/// Numbers that hardly compress.
fn noise(n: u64) -> Vec<f64> {
    (0..n).map(|i| f64::from_bits((i.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 12) | 0x3FF0_0000_0000_0000)).collect()
}

fn set_mtime(path: &Path, when: SystemTime) {
    std::fs::OpenOptions::new().write(true).open(path).unwrap().set_modified(when).unwrap();
}

fn names(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut names: Vec<String> = entries.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn keep(p: &Project, original: Option<&Path>, dir: &Path) -> PathBuf {
    let target = unsaved_path(dir, original);
    assert_eq!(keep_unsaved(p, original, &target, UNSAVED_LIMIT).unwrap(), Kept::Written(target.clone()));
    target
}

#[test]
fn the_folders_are_beside_the_recovery_folder_or_inside_a_named_one() {
    let f = Folders::beside(Path::new("/data/Argos/Recovery")).unwrap();
    assert_eq!((f.backup, f.unsaved), ("/data/Argos/Backup".into(), "/data/Argos/Unsaved".into()));
    let f = Folders::beside(Path::new("/h/.local/share/argos/recovery")).unwrap();
    assert_eq!(f.backup, PathBuf::from("/h/.local/share/argos/backup"));
    assert_eq!(f.unsaved, PathBuf::from("/h/.local/share/argos/unsaved"));
    assert_eq!(Folders::inside(Path::new("/x")).unsaved, PathBuf::from("/x/Unsaved"));
}

#[test]
fn a_backup_holds_the_bytes_that_were_on_disk_and_the_next_save_replaces_it() {
    let dir = scratch("backup");
    let (file, backup) = (dir.join("lab.argos"), dir.join("Backup"));
    assert_eq!(backup_previous(&file, &backup).unwrap(), None, "nothing on disk yet");
    assert!(!backup.exists(), "and no folder is made for nothing");
    for n in 0..3 {
        project_file::save(&project(&format!("version {n}"), &[f64::from(n)]), &file).unwrap();
        let when = SystemTime::now() - DAY * (10 - n);
        set_mtime(&file, when);
        let bytes = std::fs::read(&file).unwrap();
        let copy = backup_previous(&file, &backup).unwrap().unwrap();
        assert_eq!(copy, backup.join("lab.argos"));
        assert_eq!(std::fs::read(&copy).unwrap(), bytes, "version {n}");
        let kept = std::fs::metadata(&copy).unwrap().modified().unwrap();
        assert!(kept.duration_since(when).unwrap_or_default() < Duration::from_secs(2), "the date comes along");
        assert_eq!(names(&backup), ["lab.argos"], "one backup, no temporary file");
    }
}

#[test]
fn projects_of_one_name_share_a_backup_and_others_do_not() {
    let dir = scratch("backup-names");
    let backup = dir.join("Backup");
    for sub in ["a", "b"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
        std::fs::write(dir.join(sub).join("lab.argos"), sub).unwrap();
        backup_previous(&dir.join(sub).join("lab.argos"), &backup).unwrap().unwrap();
    }
    std::fs::write(dir.join("other.argos"), "other").unwrap();
    backup_previous(&dir.join("other.argos"), &backup).unwrap().unwrap();
    assert_eq!(names(&backup), ["lab.argos", "other.argos"]);
    assert_eq!(std::fs::read(backup.join("lab.argos")).unwrap(), b"b");
    // A file in the backup folder is not copied onto itself.
    assert_eq!(backup_previous(&backup.join("lab.argos"), &backup).unwrap(), None);
    assert_eq!(names(&backup), ["lab.argos", "other.argos"]);
}

#[test]
fn an_opj_takes_its_companion_along_and_opens_from_the_backup_as_before() {
    let dir = scratch("backup-opj");
    let (file, backup) = (dir.join("lab.opj"), dir.join("Backup"));
    let companion = save::companion_path(&file);
    let mut p = project("with a companion", &[1.0, 2.0]);
    // Page Setup is not stored in an .opj, so saving writes a companion.
    p.page_setup.orientation = argos_core::page_setup::Orientation::Landscape;
    save::save_project(&p, &file).unwrap();
    assert!(companion.exists(), "this project needs a companion");
    backup_previous(&file, &backup).unwrap().unwrap();
    assert_eq!(names(&backup), ["lab.opj", "lab.opj.argos"]);
    assert!(crate::open_project(&backup.join("lab.opj")).unwrap().companion_used);

    // The .opj was changed in Origin after the companion: the backup must not make the companion look fresh.
    set_mtime(&companion, SystemTime::now() - DAY);
    backup_previous(&file, &backup).unwrap().unwrap();
    assert!(!crate::open_project(&backup.join("lab.opj")).unwrap().companion_used);

    // Without a companion now, the old backup's companion goes, but only one that Argos wrote.
    std::fs::remove_file(&companion).unwrap();
    backup_previous(&file, &backup).unwrap().unwrap();
    assert_eq!(names(&backup), ["lab.opj"]);
    std::fs::write(backup.join("lab.opj.argos"), "the user's").unwrap();
    backup_previous(&file, &backup).unwrap().unwrap();
    assert_eq!(names(&backup), ["lab.opj", "lab.opj.argos"]);
}

#[test]
fn a_failed_backup_says_so_and_keeps_the_older_one() {
    let dir = scratch("backup-fails");
    let file = dir.join("lab.argos");
    std::fs::write(&file, "new").unwrap();
    // A file where the folder should be.
    std::fs::write(dir.join("Backup"), "not a folder").unwrap();
    assert!(backup_previous(&file, &dir.join("Backup")).is_err());
    // A folder where the backup should be.
    let backup = dir.join("B");
    std::fs::create_dir_all(backup.join("lab.argos").join("x")).unwrap();
    assert!(backup_previous(&file, &backup).is_err());
    assert_eq!(names(&backup), ["lab.argos"], "no temporary file stays");
}

#[cfg(unix)]
#[test]
fn a_link_is_replaced_and_never_written_through_and_the_backup_is_as_private_as_the_file() {
    use std::os::unix::fs::PermissionsExt;
    let dir = scratch("links");
    let (backup, unsaved) = (dir.join("Backup"), dir.join("Unsaved"));
    std::fs::create_dir_all(&backup).unwrap();
    std::fs::create_dir_all(&unsaved).unwrap();
    let victim = dir.join("victim");
    std::fs::write(&victim, "keep me").unwrap();
    std::os::unix::fs::symlink(&victim, backup.join("lab.argos")).unwrap();
    std::os::unix::fs::symlink(&victim, unsaved.join("UNTITLED.argos")).unwrap();
    let file = dir.join("lab.argos");
    std::fs::write(&file, "project").unwrap();
    std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let copy = backup_previous(&file, &backup).unwrap().unwrap();
    keep(&project("p", &[1.0]), None, &unsaved);
    assert_eq!(std::fs::read(&victim).unwrap(), b"keep me");
    let meta = std::fs::symlink_metadata(&copy).unwrap();
    assert!(meta.is_file());
    assert_eq!(meta.permissions().mode() & 0o077, 0);
    // A link in the unsaved folder is not taken for a copy.
    std::os::unix::fs::symlink(unsaved.join("UNTITLED.argos"), unsaved.join("link.argos")).unwrap();
    assert!(!discard_unsaved(&unsaved.join("link.argos")).unwrap());
    assert!(unsaved.join("UNTITLED.argos").exists());
}

#[test]
fn an_unsaved_copy_opens_with_equal_data_and_names_its_file() {
    let dir = scratch("unsaved");
    let unsaved = dir.join("Unsaved");
    let p = project("mine", &[1.0, 2.5, -3.0]);
    let copy = keep(&p, None, &unsaved);
    assert_eq!(copy, unsaved.join("UNTITLED.argos"));
    assert_eq!(project_file::load(&copy).unwrap(), p);
    assert_eq!(unsaved_original(&copy), Some(None));
    // Named projects, also an .opj and one that was opened by its companion.
    let thesis = dir.join("thesis.opj");
    assert_eq!(keep(&p, Some(&thesis), &unsaved), unsaved.join("thesis.argos"));
    assert_eq!(unsaved_path(&unsaved, Some(&dir.join("thesis.opj.argos"))), unsaved.join("thesis.argos"));
    assert_eq!(unsaved_original(&unsaved.join("thesis.argos")), Some(Some(thesis)));
    // One file per name: the last one stays.
    let q = project("later", &[7.0]);
    keep(&q, None, &unsaved);
    assert_eq!(names(&unsaved), ["UNTITLED.argos", "thesis.argos"]);
    assert_eq!(project_file::load(&copy).unwrap(), q);
    // Ordinary projects and other files are not copies.
    project_file::save(&p, &unsaved.join("own.argos")).unwrap();
    std::fs::write(unsaved.join("x.argos"), "x").unwrap();
    assert_eq!(unsaved_original(&unsaved.join("own.argos")), None);
    assert_eq!(unsaved_original(&unsaved.join("x.argos")), None);
    assert_eq!(unsaved_original(&unsaved.join("none.argos")), None);
}

#[test]
fn a_project_at_the_size_limit_is_not_kept_and_the_older_copy_stays() {
    let dir = scratch("limit");
    let older = project("older", &[1.0]);
    let copy = keep(&older, None, &dir);
    let big = project("big", &noise(20_000));
    project_file::save_unsaved(&big, &dir.join("size.argos"), "", u64::MAX).unwrap();
    let size = std::fs::metadata(dir.join("size.argos")).unwrap().len();
    std::fs::remove_file(dir.join("size.argos")).unwrap();
    assert_eq!(keep_unsaved(&big, None, &copy, size).unwrap(), Kept::TooLarge, "less than, not equal");
    assert_eq!(project_file::load(&copy).unwrap(), older);
    // So much data that it is not even compressed to find out.
    assert_eq!(keep_unsaved(&big, None, &copy, 15_000).unwrap(), Kept::TooLarge);
    assert_eq!(names(&dir), ["UNTITLED.argos"], "no temporary file stays");
    assert_eq!(keep_unsaved(&big, None, &copy, size + 1).unwrap(), Kept::Written(copy.clone()));
    assert_eq!(project_file::load(&copy).unwrap(), big);
}

#[test]
fn the_copy_that_is_about_to_be_opened_is_not_overwritten() {
    let dir = scratch("taken");
    let copy = keep(&project("p", &[1.0]), None, &dir);
    assert_eq!(beside_taken(copy.clone(), None), copy);
    assert_eq!(beside_taken(copy.clone(), Some(&dir.join("other.argos"))), copy);
    assert_eq!(beside_taken(copy.clone(), Some(&copy)), dir.join("UNTITLED (2).argos"));
    std::fs::write(dir.join("UNTITLED (2).argos"), "").unwrap();
    assert_eq!(beside_taken(copy.clone(), Some(&copy)), dir.join("UNTITLED (3).argos"));
}

#[test]
fn saving_a_project_removes_its_own_copy_only() {
    let dir = scratch("saved");
    let unsaved = dir.join("Unsaved");
    let p = project("p", &[1.0]);
    for sub in ["a", "b"] {
        std::fs::create_dir_all(dir.join(sub)).unwrap();
        project_file::save(&p, &dir.join(sub).join("lab.argos")).unwrap();
    }
    let (a, b) = (dir.join("a").join("lab.argos"), dir.join("b").join("lab.argos"));
    keep(&p, Some(&a), &unsaved);
    keep(&p, None, &unsaved);
    assert!(!saved(&unsaved, &b).unwrap(), "the same name in another folder is another project");
    assert!(!saved(&unsaved, &dir.join("UNTITLED.argos")).unwrap(), "nor does a new file claim UNTITLED");
    assert_eq!(names(&unsaved), ["UNTITLED.argos", "lab.argos"]);
    assert!(saved(&unsaved, &a).unwrap());
    assert_eq!(names(&unsaved), ["UNTITLED.argos"]);
    // The user's own project in the unsaved folder is never removed.
    project_file::save(&p, &unsaved.join("lab.argos")).unwrap();
    assert!(!saved(&unsaved, &a).unwrap());
    assert!(!saved(&unsaved, &unsaved.join("lab.argos")).unwrap());
    assert!(unsaved.join("lab.argos").exists());
}

#[test]
fn copies_older_than_a_week_are_dropped_and_nothing_else() {
    let dir = scratch("prune");
    let p = project("p", &[1.0]);
    let old = keep(&p, None, &dir);
    keep(&p, Some(Path::new("/w/young.argos")), &dir);
    project_file::save(&p, &dir.join("own.argos")).unwrap();
    for f in ["notes.txt", ".UNTITLED.argos.12.tmp", ".lab.opj.12.3.tmp", ".hidden.tmp"] {
        std::fs::write(dir.join(f), "x").unwrap();
    }
    let now = SystemTime::now();
    assert_eq!(prune_unsaved(&dir, UNSAVED_AGE, now + DAY * 6), 0);
    for n in names(&dir) {
        let age = if n == "young.argos" { DAY } else { DAY * 8 };
        set_mtime(&dir.join(n), now - age);
    }
    assert_eq!(prune_unsaved(&dir, UNSAVED_AGE, now), 1);
    assert!(!old.exists());
    assert_eq!(names(&dir), [".hidden.tmp", "notes.txt", "own.argos", "young.argos"]);
    assert_eq!(prune_unsaved(&dir.join("missing"), UNSAVED_AGE, now), 0);
}

#[test]
fn backups_are_never_dropped_only_leftovers_of_a_killed_copy() {
    let dir = scratch("prune-backup");
    for f in ["lab.argos", "lab.opj", ".lab.OPJ.12.3.tmp"] {
        std::fs::write(dir.join(f), "x").unwrap();
    }
    prune_backup_leftovers(&dir, SystemTime::now());
    assert_eq!(names(&dir).len(), 3, "a copy that may be running is left alone");
    prune_backup_leftovers(&dir, SystemTime::now() + DAY * 400);
    assert_eq!(names(&dir), ["lab.argos", "lab.opj"]);
}

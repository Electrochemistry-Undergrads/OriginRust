//! The copies of a project besides the user's own file (T787): the backup before a save, the copy of a project the
//! user did not save, and Help > Open Folder. The files are the work of `argos_io::safety_copies`; the rules are in
//! `docs/spec/autosave.md`, section 8.

use super::{ArgosApp, Pending, same_file};
use crate::actions::SafetyFolder;
use argos_io::safety_copies::{self as copies, Kept};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The unsaved copy the open project was read from.
#[derive(Clone, Debug)]
pub(super) struct UnsavedSource {
    file: PathBuf,
    /// The file's date when it was read: another run may have written a newer copy since.
    modified: Option<SystemTime>,
    /// The project it was opened as (`Document::generation`): New or Open makes it someone else's.
    generation: u64,
}

fn modified(path: &Path) -> Option<SystemTime> {
    path.metadata().and_then(|m| m.modified()).ok()
}

impl ArgosApp {
    /// At start-up: drops the unsaved copies older than seven days. Backups are never dropped.
    pub(super) fn prune_safety_copies(&mut self) {
        let Some(dirs) = self.startup.copy_dirs.clone() else { return };
        let now = SystemTime::now();
        let dropped = copies::prune_unsaved(&dirs.unsaved, copies::UNSAVED_AGE, now);
        if dropped > 0 {
            self.logs.info(format!("Dropped {dropped} copy(ies) of unsaved projects older than 7 days"));
        }
        copies::prune_backup_leftovers(&dirs.backup, now);
    }

    /// Before a save writes over `path`: keeps the version on disk in the backup folder. A backup that cannot be made
    /// is reported and does not stop the save.
    pub(super) fn backup_before_saving(&mut self, path: &Path) {
        if !self.autosave.settings.backup {
            return;
        }
        let Some(dirs) = &self.startup.copy_dirs else { return };
        if let Err(e) = copies::backup_previous(path, &dirs.backup) {
            self.warn(format!("Could not back up the previous version of {}: {e}", path.display()));
        }
    }

    /// The project was saved as `path`: the copy of its changes that were once not saved is out of date.
    pub(super) fn drop_unsaved_copy(&mut self, path: &Path) {
        let source = self.own_unsaved_source();
        self.unsaved_source = None;
        let Some(dirs) = &self.startup.copy_dirs else { return };
        let own = match source.filter(|s| !same_file(s, path)) {
            Some(file) => copies::discard_unsaved(&file).map(|_| ()),
            None => Ok(()),
        };
        if let Err(e) = own.and(copies::saved(&dirs.unsaved, path).map(|_| ())) {
            self.logs.warn(format!("Could not remove the unsaved copy of {}: {e}", path.display()));
        }
    }

    /// The unsaved copy the open project came from, while that file is still the one that was read.
    fn own_unsaved_source(&self) -> Option<PathBuf> {
        let s = self.unsaved_source.as_ref()?;
        let same = s.generation == self.doc.generation() && s.modified.is_some() && modified(&s.file) == s.modified;
        same.then(|| s.file.clone())
    }

    /// The answer "Don't save": writes the modified project to the unsaved folder before it goes.
    pub(super) fn keep_unsaved_copy(&mut self, pending: Pending) {
        if !self.autosave.settings.unsaved || !self.doc.dirty {
            return;
        }
        let Some(dirs) = self.startup.copy_dirs.clone() else { return };
        let original = self.recovery_original();
        let target =
            self.own_unsaved_source().unwrap_or_else(|| copies::unsaved_path(&dirs.unsaved, original.as_deref()));
        // The user may be about to open the very copy this one would replace.
        let opening = self.pending_path.as_deref().filter(|_| pending == Pending::OpenFile);
        let target = copies::beside_taken(target, opening);
        let kept = copies::keep_unsaved(&self.autosave_snapshot(), original.as_deref(), &target, copies::UNSAVED_LIMIT);
        match kept {
            Ok(Kept::Written(file)) => {
                self.logs.info(format!(
                    "The changes that were not saved are kept for 7 days in {} (Help > Open Folder > Unsaved Projects)",
                    file.display()
                ));
            }
            Ok(Kept::TooLarge) => {
                self.logs
                    .warn("The changes that were not saved were not kept: the project is not under 20 MB".to_string());
            }
            Err(e) => {
                // On the way out nobody sees the Messages Log.
                eprintln!("could not keep a copy of the unsaved project: {e}");
                self.warn(format!("Could not keep a copy of the unsaved project: {e}"));
            }
        }
    }

    /// After `path` was opened: a copy from the unsaved or the backup folder gets no file name, so that Save asks for
    /// one instead of writing into Argos's own folder. True when `path` is in one of these folders.
    pub(super) fn opened_safety_copy(&mut self, path: &Path) -> bool {
        self.unsaved_source = None;
        // A copy the user moved to a folder of their own is their file: it opens, saves and stays as any other.
        if !self.in_copy_folder(path) {
            return false;
        }
        if let Some(original) = copies::unsaved_original(path) {
            self.path = None;
            self.recovered_from = original;
            // A project that came from an Origin file keeps its `.bak` copy when it is saved over it.
            self.foreign_source = self
                .recovered_from
                .clone()
                .filter(|p| p.exists() && p.extension().is_some_and(|e| e.eq_ignore_ascii_case("opj")));
            self.unsaved_source = Some(UnsavedSource {
                file: path.to_path_buf(),
                modified: modified(path),
                generation: self.doc.generation(),
            });
            self.say(format!(
                "Opened the unsaved copy {}; it has no file name yet, so Save asks for one",
                path.display()
            ));
            return true;
        }
        self.path = None;
        self.recovered_from = Some(path.to_path_buf());
        self.say(format!(
            "Opened {} from Argos's own folder; it has no file name yet, so Save asks for one",
            path.display()
        ));
        true
    }

    /// True for a file in Argos's own backup folder or unsaved folder: file choosers do not start there.
    pub(super) fn in_copy_folder(&self, path: &Path) -> bool {
        self.startup
            .copy_dirs
            .as_ref()
            .is_some_and(|d| copies::is_in(path, &d.backup) || copies::is_in(path, &d.unsaved))
    }

    /// The folder of Help > Open Folder, when this run has one.
    pub(super) fn safety_folder(&self, which: SafetyFolder) -> Option<&Path> {
        let dirs = self.startup.copy_dirs.as_ref();
        match which {
            SafetyFolder::Autosave => self.startup.recovery_dir.as_deref(),
            SafetyFolder::Backup => dirs.map(|d| d.backup.as_path()),
            SafetyFolder::Unsaved => dirs.map(|d| d.unsaved.as_path()),
        }
    }

    /// Help > Open Folder: shows the folder in the system's file manager, making it when nothing was kept yet.
    pub(super) fn open_safety_folder(&mut self, which: SafetyFolder) {
        let Some(dir) = self.safety_folder(which).map(Path::to_path_buf) else { return };
        let shown = std::fs::create_dir_all(&dir).and_then(|()| self.show_folder(&dir));
        match shown {
            Ok(()) => self.say(format!("Opened the folder {}", dir.display())),
            Err(e) => {
                self.message = Some(("Could not open the folder".to_string(), format!("{}\n\n{e}", dir.display())));
            }
        }
    }

    #[cfg(not(test))]
    fn show_folder(&mut self, dir: &Path) -> std::io::Result<()> {
        use std::process::{Command, Stdio};
        let program = if cfg!(windows) {
            "explorer.exe"
        } else if cfg!(target_os = "macos") {
            "open"
        } else {
            "xdg-open"
        };
        let mut child =
            Command::new(program).arg(dir).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
        // Explorer's exit code says nothing; the thread only collects it.
        std::thread::spawn(move || child.wait());
        Ok(())
    }

    /// The tests only note the folder.
    #[cfg(test)]
    fn show_folder(&mut self, dir: &Path) -> std::io::Result<()> {
        self.shown_folders.push(dir.to_path_buf());
        Ok(())
    }
}

//! The copies of a project that Argos keeps besides the user's own file (T787), as Origin documents them:
//!
//! - **Project Backup:** before a save replaces a project file, the version that is on disk is copied to a backup
//!   folder under the same file name. One backup per name; the older one is replaced.
//! - **Unsaved Projects:** when the user answers "Don't save", the modified project is written to an unsaved folder
//!   as `<name>.argos` or `UNTITLED.argos`. The copy is marked in its manifest, so that only files Argos wrote there are
//!   ever removed: after [`UNSAVED_AGE`], or when the project they belong to is saved.
//!
//! The rules are in `docs/spec/autosave.md`, section 8. The crash recovery is in `crate::recovery`.

use crate::error::IoError;
use crate::{project_file, recovery, save};
use argos_core::Project;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime};

/// How long an unsaved copy is kept (Origin's documented default, 7 days).
pub const UNSAVED_AGE: Duration = Duration::from_secs(7 * 24 * 60 * 60);
/// Unsaved copies are kept only when their file is smaller than this (Origin's documented default, 20 MB).
pub const UNSAVED_LIMIT: u64 = 20 * 1024 * 1024;
/// The name of the unsaved copy of a project that has no file name.
pub const UNTITLED: &str = "UNTITLED";

/// The folders of the two kinds of copies.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folders {
    pub backup: PathBuf,
    pub unsaved: PathBuf,
}

impl Folders {
    /// The folders beside the default recovery folder; `None` when there is no such folder.
    pub fn beside(recovery_dir: &Path) -> Option<Folders> {
        let lower = recovery_dir.file_name()?.to_str().is_some_and(|n| n.chars().all(|c| !c.is_uppercase()));
        let (backup, unsaved) = if lower { ("backup", "unsaved") } else { ("Backup", "Unsaved") };
        let base = recovery_dir.parent()?;
        Some(Folders { backup: base.join(backup), unsaved: base.join(unsaved) })
    }

    /// The folders inside a recovery folder the user named (`--recovery-dir DIR`): nothing is written outside `DIR`.
    pub fn inside(recovery_dir: &Path) -> Folders {
        Folders { backup: recovery_dir.join("Backup"), unsaved: recovery_dir.join("Unsaved") }
    }
}

/// The folders on this computer, beside `recovery::default_dir`.
pub fn default_folders() -> Option<Folders> {
    Folders::beside(&recovery::default_dir()?)
}

/// The folder a file is in, for a comparison that sees through links and relative names.
fn folder_of(path: &Path) -> Option<PathBuf> {
    let parent = path.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    std::fs::canonicalize(parent).ok()
}

/// True when the file `path` lies directly in the folder `dir`.
pub fn is_in(path: &Path, dir: &Path) -> bool {
    match (folder_of(path), std::fs::canonicalize(dir)) {
        (Some(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// True when both names are one file, also through links and relative names.
pub(crate) fn same_file(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// `<name> (2).<ext>`, `<name> (3).<ext>`... beside `path`.
fn numbered(path: &Path) -> impl Iterator<Item = PathBuf> + use<> {
    let path = path.to_path_buf();
    let stem = path.file_stem().unwrap_or_default().to_os_string();
    let extension = path.extension().map(|e| e.to_os_string());
    (2u32..).map(move |n| {
        let mut name = stem.clone();
        name.push(format!(" ({n})"));
        if let Some(e) = &extension {
            name.push(".");
            name.push(e);
        }
        path.with_file_name(name)
    })
}

/// True when nothing, not even a dangling link, can be seen under this name. (In a folder that cannot be read every name
/// is free; the write then fails and says why.)
fn is_free(path: &Path) -> bool {
    path.symlink_metadata().is_err()
}

// ----- Project Backup ------------------------------------------------------------------------

/// Copies `source` to a new temporary file in `dir`. The file date comes along: it says when that version was saved,
/// and it decides whether a companion is as new as its `.opj` (`crate::open_project`).
fn stage(source: &Path, dir: &Path) -> Result<PathBuf, IoError> {
    static COPIES: AtomicU64 = AtomicU64::new(0);
    let name = source.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let n = COPIES.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!(".{name}.{}.{n}.tmp", std::process::id()));
    let mut from = std::fs::File::open(source).map_err(|e| IoError::io(source, e))?;
    let meta = from.metadata().map_err(|e| IoError::io(source, e))?;
    let mut options = std::fs::OpenOptions::new();
    // create_new never follows a link and never writes into a file that is there.
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
        // Nobody may read the backup who may not read the project.
        options.mode((meta.mode() & 0o777) | 0o600);
    }
    let mut to = options.open(&tmp).map_err(|e| IoError::io(&tmp, e))?;
    let copied = std::io::copy(&mut from, &mut to).and_then(|_| {
        if let Ok(when) = meta.modified() {
            let _ = to.set_modified(when);
        }
        to.sync_all()
    });
    drop(to);
    if let Err(e) = copied {
        let _ = std::fs::remove_file(&tmp);
        return Err(IoError::io(&tmp, e));
    }
    Ok(tmp)
}

/// True when both are regular files with the same bytes.
fn same_bytes(a: &Path, b: &Path) -> bool {
    let len = |p: &Path| p.symlink_metadata().ok().filter(|m| m.is_file()).map(|m| m.len());
    len(a).is_some() && len(a) == len(b) && matches!((std::fs::read(a), std::fs::read(b)), (Ok(x), Ok(y)) if x == y)
}

/// Before a save writes over `path`: copies the version on disk to `dir`, under the same file name, in place of an
/// older backup of that name. The backup the project was opened from (`opened`) is not replaced: until the save has
/// worked it may be the only good version, so the version on disk gets a numbered name beside it. For an `.opj` its
/// companion `.opj.argos` goes along (and a companion of an older backup goes away when there is none now). Returns the
/// backup, or `None` when there is nothing to copy: no file yet, or `path` is itself in the backup folder. A link in the
/// backup folder is replaced, never written through.
pub fn backup_previous(path: &Path, dir: &Path, opened: Option<&Path>) -> Result<Option<PathBuf>, IoError> {
    let companion = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("opj"))
        .then(|| save::companion_path(path))
        .filter(|c| c.is_file() && project_file::is_companion(c));
    let sources: Vec<PathBuf> =
        path.is_file().then(|| path.to_path_buf()).into_iter().chain(companion.clone()).collect();
    if sources.is_empty() || is_in(path, dir) {
        return Ok(None);
    }
    std::fs::create_dir_all(dir).map_err(|e| IoError::io(dir, e))?;
    let plain = dir.join(path.file_name().unwrap_or_default());
    let holds = |main: &Path| {
        opened.is_some_and(|o| !is_free(o) && (same_file(o, main) || same_file(o, &save::companion_path(main))))
    };
    let main = if holds(&plain) {
        // A second try after a save that failed finds its copy there already.
        let fits = |source: &Path, p: &Path| is_free(p) || same_bytes(source, p);
        let usable =
            |p: &PathBuf| fits(path, p) && fits(companion.as_deref().unwrap_or(path), &save::companion_path(p));
        numbered(&plain).find(usable).unwrap_or(plain)
    } else {
        plain
    };
    // All copies are made before the first replaces an older backup, so a full disk leaves the older backup whole.
    let mut staged = Vec::new();
    let mut result = Ok(());
    for source in &sources {
        let target = if Some(source) == companion.as_ref() { save::companion_path(&main) } else { main.clone() };
        match stage(source, dir) {
            Ok(tmp) => staged.push((tmp, target)),
            Err(e) => {
                result = Err(e);
                break;
            }
        }
    }
    for (tmp, target) in &staged {
        if result.is_ok() {
            result = save::rename_over(tmp, target);
        }
        if result.is_err() {
            let _ = std::fs::remove_file(tmp);
        }
    }
    result?;
    if companion.is_none() {
        let stale = save::companion_path(&main);
        if project_file::is_companion(&stale) {
            recovery::remove_regular(&stale)?;
        }
    }
    Ok(Some(staged.swap_remove(0).1))
}

// ----- Unsaved Projects ----------------------------------------------------------------------

/// What [`keep_unsaved`] did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Kept {
    Written(PathBuf),
    /// The project is not smaller than the limit; nothing was written.
    TooLarge,
}

/// Where the unsaved copy of the project that belongs to the file `original` goes: `<name>.argos`, or
/// `UNTITLED.argos` for a project without a file.
pub fn unsaved_path(dir: &Path, original: Option<&Path>) -> PathBuf {
    let named = original.map(|p| save::companion_target(p).unwrap_or_else(|| p.to_path_buf()));
    let mut name = named.as_deref().and_then(Path::file_stem).unwrap_or(UNTITLED.as_ref()).to_os_string();
    name.push(".");
    name.push(project_file::EXTENSION);
    dir.join(name)
}

/// The name the manifest of a copy gives the project's file; empty for none.
fn original_text(original: Option<&Path>) -> String {
    // A relative name (a file named on the command line) would mean another file in a later run.
    original
        .map(|p| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Where a copy that should go to `path` can be written without harm: there, when nothing or an unsaved copy has that
/// name. A file of the user in that place, or the file `taken` (it is about to be opened), is never written over: then
/// the copy is `<name> (2).argos`, `<name> (3).argos`..., the first that is free or an earlier copy of the same named
/// project.
pub fn unsaved_target(path: PathBuf, original: Option<&Path>, taken: Option<&Path>) -> PathBuf {
    let is_taken = |p: &Path| taken.is_some_and(|t| same_file(t, p));
    if !is_taken(&path) && (is_free(&path) || unsaved_original(&path).is_some()) {
        return path;
    }
    let own = original.map(|_| PathBuf::from(original_text(original)));
    let usable =
        |p: &PathBuf| is_free(p) || (own.is_some() && !is_taken(p) && unsaved_original(p) == Some(own.clone()));
    numbered(&path).find(usable).unwrap_or(path)
}

/// Writes `project`, which belongs to the file `original`, to `target` in the unsaved folder when the file is smaller
/// than `limit` bytes. The file is marked as an unsaved copy and names `original`. Whatever has that name is replaced;
/// [`unsaved_target`] finds a name that is safe.
pub fn keep_unsaved(project: &Project, original: Option<&Path>, target: &Path, limit: u64) -> Result<Kept, IoError> {
    if let Some(dir) = target.parent() {
        std::fs::create_dir_all(dir).map_err(|e| IoError::io(dir, e))?;
    }
    let written = project_file::save_unsaved(project, target, &original_text(original), limit)?;
    Ok(if written { Kept::Written(target.to_path_buf()) } else { Kept::TooLarge })
}

/// For an unsaved copy that Argos wrote: the file its project belongs to (`Some(None)` for a project without one).
/// `None` for every other file.
pub fn unsaved_original(path: &Path) -> Option<Option<PathBuf>> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    let original = meta.is_file().then(|| project_file::unsaved_marker(path)).flatten()?;
    Some((!original.is_empty()).then(|| PathBuf::from(original)))
}

/// Removes an unsaved copy. A file that is not one stays.
pub fn discard_unsaved(copy: &Path) -> Result<bool, IoError> {
    if unsaved_original(copy).is_none() {
        return Ok(false);
    }
    recovery::remove_regular(copy).map(|()| true)
}

/// After the project was saved as `saved`: removes the unsaved copy of that same project, also a numbered one. The
/// copy of a project of the same name in another folder stays. True when a copy was removed.
pub fn saved(dir: &Path, saved: &Path) -> Result<bool, IoError> {
    let plain = unsaved_path(dir, Some(saved));
    let mut removed = false;
    for copy in std::iter::once(plain.clone()).chain(numbered(&plain).take_while(|p| !is_free(p))) {
        if let Some(Some(original)) = unsaved_original(&copy)
            && same_file(&original, saved)
            && !same_file(&copy, saved)
        {
            removed |= discard_unsaved(&copy)?;
        }
    }
    Ok(removed)
}

/// True for the temporary file of a copy: `.<name>.<ext>.<pid>.tmp` or `.<name>.<ext>.<pid>.<n>.tmp`.
fn is_temporary(name: &str) -> bool {
    let Some(rest) = name.strip_prefix('.').and_then(|n| n.strip_suffix(".tmp")) else { return false };
    let stem = rest.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.').to_lowercase();
    stem.len() + 1 < rest.len() && (stem.ends_with(".argos") || stem.ends_with(".opj"))
}

/// Removes the unsaved copies in `dir` that are older than `max_age` at `now`, and returns how many. Only files with
/// the mark of an unsaved copy count, and temporary files a killed write left behind (these are not counted). The files
/// `keep` stay: they are about to be opened.
pub fn prune_unsaved(dir: &Path, max_age: Duration, now: SystemTime, keep: &[PathBuf]) -> usize {
    let mut dropped = 0;
    for (path, name) in old_files(dir, max_age, now) {
        if keep.iter().any(|k| same_file(k, &path)) {
            continue;
        }
        if is_temporary(&name) {
            let _ = recovery::remove_regular(&path);
        } else if name.ends_with(".argos") && discard_unsaved(&path).unwrap_or(false) {
            dropped += 1;
        }
    }
    dropped
}

/// Removes the temporary files a killed copy left in the backup folder. Backups themselves are never removed.
pub fn prune_backup_leftovers(dir: &Path, now: SystemTime) {
    for (path, name) in old_files(dir, UNSAVED_AGE, now) {
        if is_temporary(&name) {
            let _ = recovery::remove_regular(&path);
        }
    }
}

/// The regular files of `dir` last written more than `max_age` before `now`.
fn old_files(dir: &Path, max_age: Duration, now: SystemTime) -> Vec<(PathBuf, String)> {
    let Ok(entries) = std::fs::read_dir(dir) else { return Vec::new() };
    entries
        .flatten()
        .filter_map(|entry| {
            let meta = std::fs::symlink_metadata(entry.path()).ok().filter(|m| m.is_file())?;
            let age = now.duration_since(meta.modified().ok()?).ok()?;
            (age > max_age).then(|| (entry.path(), entry.file_name().to_string_lossy().into_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests;

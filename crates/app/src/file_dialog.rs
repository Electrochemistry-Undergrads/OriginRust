//! The system's file windows (File > Open, Save, Import, Export...).
//!
//! Windows and macOS use `rfd` as it is. On Linux `rfd` asks the desktop portal and then `zenity`, and three
//! things differ from the other systems, so [`FileDialog`] wraps it there (docs/tasks/T740-linux-desktop-app.md):
//!
//! - File patterns are case-sensitive: `*.txt` hides the `RUN1.TXT` an instrument wrote. Each extension is
//!   offered in small and in capital letters.
//! - The window returns the name as typed, without the extension of the file type. It is added here; when that
//!   names a file that exists, the window opens again with the full name, so it asks before overwriting it.
//! - With neither a portal nor `zenity`, `rfd` only logs the failure and returns "nothing chosen". [`take_problem`]
//!   hands the app a text to show instead.

#[cfg(not(target_os = "linux"))]
pub use rfd::FileDialog;

#[cfg(target_os = "linux")]
pub use linux::{FileDialog, take_problem, watch_log};

/// Only Linux can lack a file window.
#[cfg(not(target_os = "linux"))]
pub fn take_problem() -> Option<String> {
    None
}

#[cfg(target_os = "linux")]
mod linux {
    use std::path::{Path, PathBuf};
    use std::sync::Mutex;

    /// The last error `rfd` logged; it reports a missing file window in no other way.
    static LAST_ERROR: Mutex<Option<String>> = Mutex::new(None);
    /// What the app still has to show.
    static PROBLEM: Mutex<Option<String>> = Mutex::new(None);

    fn put(slot: &Mutex<Option<String>>, value: Option<String>) -> Option<String> {
        std::mem::replace(&mut *slot.lock().unwrap_or_else(|e| e.into_inner()), value)
    }

    /// The failure of a file window since the last call, as a text for the person at the screen.
    pub fn take_problem() -> Option<String> {
        put(&PROBLEM, None)
    }

    /// Writes the libraries' errors to standard error and keeps those of `rfd`.
    struct Log;

    impl log::Log for Log {
        fn enabled(&self, metadata: &log::Metadata) -> bool {
            metadata.level() <= log::Level::Error
        }

        fn log(&self, record: &log::Record) {
            if !self.enabled(record.metadata()) {
                return;
            }
            eprintln!("{}: {}", record.target(), record.args());
            if record.target().starts_with("rfd") {
                put(&LAST_ERROR, Some(record.args().to_string()));
            }
        }

        fn flush(&self) {}
    }

    /// Starts listening to the libraries' errors; called once when the app starts.
    pub fn watch_log() {
        if log::set_logger(&Log).is_ok() {
            log::set_max_level(log::LevelFilter::Error);
        }
    }

    /// `txt` becomes `txt` and `TXT`; `*` and extensions given in both forms stay as they are. The small letters
    /// come first because some desktops add the first one to a typed name.
    pub(super) fn both_cases(extensions: &[String]) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for form in [str::to_string as fn(&str) -> String, str::to_uppercase] {
            for ext in extensions {
                let ext = form(ext);
                if !out.contains(&ext) {
                    out.push(ext);
                }
            }
        }
        out
    }

    /// `path` with the first of `extensions` added when it ends in none of them. Nothing is added when any file
    /// may be chosen (`*`, or no file types at all).
    pub(super) fn completed(path: &Path, extensions: &[String]) -> PathBuf {
        let Some(first) = extensions.first() else { return path.to_path_buf() };
        let known = path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| extensions.iter().any(|known| known.eq_ignore_ascii_case(e)));
        if known || extensions.iter().any(|e| e == "*") {
            return path.to_path_buf();
        }
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(first);
        path.with_file_name(name)
    }

    /// The text to show when `error`, the last one `rfd` logged, means that no file window could open. The portal
    /// failing alone is no problem: `zenity` is tried next, and only its error is the end.
    pub(super) fn problem_of(error: Option<String>) -> Option<String> {
        error.filter(|e| e.contains("zenity")).map(|e| {
            format!(
                "This desktop has no file window that Sheaf can use. Install xdg-desktop-portal with the backend of \
                 your desktop (for example xdg-desktop-portal-gtk), or zenity, and try again.\n\n{e}"
            )
        })
    }

    /// The part of `rfd::FileDialog` the app uses.
    #[derive(Debug, Clone, Default)]
    pub struct FileDialog {
        inner: rfd::FileDialog,
        extensions: Vec<String>,
    }

    impl FileDialog {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn set_title(mut self, title: impl Into<String>) -> Self {
            self.inner = self.inner.set_title(title);
            self
        }

        pub fn set_directory(mut self, dir: impl AsRef<Path>) -> Self {
            self.inner = self.inner.set_directory(dir);
            self
        }

        pub fn set_file_name(mut self, name: impl Into<String>) -> Self {
            self.inner = self.inner.set_file_name(name);
            self
        }

        pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
            let extensions: Vec<String> = extensions.iter().map(ToString::to_string).collect();
            self.inner = self.inner.add_filter(name, &both_cases(&extensions));
            self.extensions.extend(extensions);
            self
        }

        pub fn pick_file(self) -> Option<PathBuf> {
            open(|| self.inner.pick_file())
        }

        pub fn pick_files(self) -> Option<Vec<PathBuf>> {
            // A cancelled zenity window comes back as an empty list.
            open(|| self.inner.pick_files()).filter(|files| !files.is_empty())
        }

        pub fn pick_folder(self) -> Option<PathBuf> {
            open(|| self.inner.pick_folder())
        }

        pub fn save_file(self) -> Option<PathBuf> {
            let Self { mut inner, extensions } = self;
            loop {
                let path = open(|| inner.clone().save_file())?;
                let full = completed(&path, &extensions);
                if full == path || !full.exists() {
                    return Some(full);
                }
                // The person agreed to write `name`, not to replace `name.opj`: ask with the full name.
                inner = inner.set_file_name(full.file_name().unwrap_or_default().to_string_lossy());
                if let Some(dir) = full.parent() {
                    inner = inner.set_directory(dir);
                }
            }
        }
    }

    /// Shows a file window and notes when there was none to show.
    fn open<T>(show: impl FnOnce() -> Option<T>) -> Option<T> {
        put(&LAST_ERROR, None);
        let chosen = show();
        let error = put(&LAST_ERROR, None);
        if chosen.is_none() {
            put(&PROBLEM, problem_of(error));
        }
        chosen
    }

    #[cfg(test)]
    pub(crate) fn set_problem_for_test(text: &str) {
        put(&PROBLEM, Some(text.to_string()));
    }
}

#[cfg(all(test, target_os = "linux"))]
pub(crate) use linux::set_problem_for_test;

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::linux::{both_cases, completed, problem_of};
    use std::path::Path;

    fn list(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn extensions_are_offered_in_small_and_capital_letters_once() {
        assert_eq!(both_cases(&list(&["txt", "csv"])), ["txt", "csv", "TXT", "CSV"]);
        assert_eq!(both_cases(&list(&["fdf", "FDF"])), ["fdf", "FDF"]);
        assert_eq!(both_cases(&list(&["*"])), ["*"]);
    }

    #[test]
    fn a_typed_name_gets_the_extension_of_the_first_file_type() {
        let project = list(&["opj", "sheaf"]);
        let full = |name: &str| completed(Path::new(name), &project);
        assert_eq!(full("/d/lab"), Path::new("/d/lab.opj"));
        assert_eq!(full("/d/run 1.5"), Path::new("/d/run 1.5.opj"), "a dot in a name is no file type");
        assert_eq!(full("/d/lab.sheaf"), Path::new("/d/lab.sheaf"));
        assert_eq!(full("/d/LAB.OPJ"), Path::new("/d/LAB.OPJ"));
    }

    #[test]
    fn a_name_stays_as_typed_when_every_file_may_be_chosen() {
        assert_eq!(completed(Path::new("/d/lab"), &[]), Path::new("/d/lab"));
        assert_eq!(completed(Path::new("/d/lab"), &list(&["txt", "*"])), Path::new("/d/lab"));
    }

    #[test]
    fn only_the_failure_of_both_file_windows_is_a_problem() {
        assert_eq!(problem_of(None), None, "cancelled");
        assert_eq!(problem_of(Some("Failed to pick file: no portal".into())), None, "zenity was tried next");
        let text = problem_of(Some("Failed to pick file with zenity: No such file or directory".into())).unwrap();
        assert!(text.contains("xdg-desktop-portal") && text.contains("No such file"), "{text}");
    }
}

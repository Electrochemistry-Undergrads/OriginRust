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

/// The file window of every Insert Images From Files... (T202, T216, T823): the picture formats that
/// `argos_io::image_import` reads, one filter for all of them.
pub fn pictures() -> FileDialog {
    FileDialog::new().add_filter("Pictures", &argos_io::image_import::EXTENSIONS)
}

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
    thread_local! {
        /// What the app still has to show. File windows open on the thread that draws the app, so the message stays
        /// there: another app in the same process (the UI tests run side by side) does not take it.
        static PROBLEM: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
    }

    fn put(slot: &Mutex<Option<String>>, value: Option<String>) -> Option<String> {
        std::mem::replace(&mut *slot.lock().unwrap_or_else(|e| e.into_inner()), value)
    }

    /// The failure of a file window since the last call, as a text for the person at the screen.
    pub fn take_problem() -> Option<String> {
        PROBLEM.take()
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

    /// The extension of `path` when it is one of `extensions`.
    fn known_extension<'a>(path: &'a Path, extensions: &[String]) -> Option<&'a str> {
        let ext = path.extension()?.to_str()?;
        extensions.iter().any(|known| known.eq_ignore_ascii_case(ext)).then_some(ext)
    }

    /// `path` with an extension added when it ends in none of `extensions`: that of the `suggested` name, which
    /// follows the format chosen in the window before, else the first one. Nothing is added when any file may be
    /// chosen (`*`, or no file types at all).
    pub(super) fn completed(path: &Path, suggested: &str, extensions: &[String]) -> PathBuf {
        let Some(first) = extensions.first() else { return path.to_path_buf() };
        if known_extension(path, extensions).is_some() || extensions.iter().any(|e| e == "*") {
            return path.to_path_buf();
        }
        let added = known_extension(Path::new(suggested), extensions).unwrap_or(first);
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".");
        name.push(added);
        path.with_file_name(name)
    }

    /// The text to show when `error`, the last one `rfd` logged, means that no file window could open. The portal
    /// failing alone is no problem: `zenity` is tried next, and only its error is the end.
    pub(super) fn problem_of(error: Option<String>) -> Option<String> {
        error.filter(|e| e.contains("zenity")).map(|e| {
            format!(
                "This desktop has no file window that Argos can use. Install xdg-desktop-portal with the backend of \
                 your desktop (for example xdg-desktop-portal-gtk), or zenity, and try again.\n\n{e}"
            )
        })
    }

    /// The part of `rfd::FileDialog` the app uses.
    #[derive(Debug, Clone, Default)]
    pub struct FileDialog {
        inner: rfd::FileDialog,
        extensions: Vec<String>,
        suggested: String,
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
            self.suggested = name.into();
            self.inner = self.inner.set_file_name(&self.suggested);
            self
        }

        pub fn add_filter(mut self, name: impl Into<String>, extensions: &[impl ToString]) -> Self {
            let extensions: Vec<String> = extensions.iter().map(ToString::to_string).collect();
            self.inner = self.inner.add_filter(name, &both_cases(&extensions));
            self.extensions.extend(extensions);
            self
        }

        pub fn pick_file(self) -> Option<PathBuf> {
            open(|| self.inner.pick_file()).0
        }

        pub fn pick_files(self) -> Option<Vec<PathBuf>> {
            // A cancelled zenity window comes back as an empty list.
            open(|| self.inner.pick_files()).0.filter(|files| !files.is_empty())
        }

        pub fn pick_folder(self) -> Option<PathBuf> {
            open(|| self.inner.pick_folder()).0
        }

        pub fn save_file(self) -> Option<PathBuf> {
            let Self { mut inner, extensions, suggested } = self;
            loop {
                let (path, by_zenity) = open(|| inner.clone().save_file());
                let path = path?;
                let full = completed(&path, &suggested, &extensions);
                if full == path || !full.exists() {
                    return Some(full);
                }
                // The person agreed to write `name`, not to replace `name.opj`: ask with the full name, in the
                // folder they chose. `rfd` gives zenity no folder, so there the name carries it.
                inner = if by_zenity {
                    inner.set_file_name(full.to_string_lossy())
                } else {
                    let name = full.file_name().unwrap_or_default().to_string_lossy();
                    inner.set_file_name(name).set_directory(full.parent().unwrap_or(&full))
                };
            }
        }
    }

    /// Shows a file window, notes when there was none to show, and tells whether zenity stood in for the portal
    /// (`rfd` logs the portal's failure before it tries zenity).
    fn open<T>(show: impl FnOnce() -> Option<T>) -> (Option<T>, bool) {
        put(&LAST_ERROR, None);
        let chosen = show();
        let error = put(&LAST_ERROR, None);
        let portal_failed = error.is_some();
        if chosen.is_none() {
            PROBLEM.set(problem_of(error));
        }
        (chosen, portal_failed)
    }

    #[cfg(test)]
    pub(crate) fn set_problem_for_test(text: &str) {
        PROBLEM.set(Some(text.to_string()));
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
        let project = list(&["opj", "argos"]);
        let full = |name: &str| completed(Path::new(name), "Untitled.opj", &project);
        assert_eq!(full("/d/lab"), Path::new("/d/lab.opj"));
        assert_eq!(full("/d/run 1.5"), Path::new("/d/run 1.5.opj"), "a dot in a name is no file type");
        assert_eq!(full("/d/lab.argos"), Path::new("/d/lab.argos"));
        assert_eq!(full("/d/LAB.OPJ"), Path::new("/d/LAB.OPJ"));
    }

    #[test]
    fn the_format_of_the_suggested_name_wins_over_the_first_file_type() {
        // Export Worksheet lists csv first and suggests data.txt when tab-separated text is chosen.
        let sheet = list(&["csv", "txt", "dat", "tsv"]);
        assert_eq!(completed(Path::new("/d/data"), "Book1.txt", &sheet), Path::new("/d/data.txt"));
        assert_eq!(completed(Path::new("/d/data"), "Book1.csv", &sheet), Path::new("/d/data.csv"));
        assert_eq!(completed(Path::new("/d/data"), "", &sheet), Path::new("/d/data.csv"));
    }

    #[test]
    fn a_name_stays_as_typed_when_every_file_may_be_chosen() {
        assert_eq!(completed(Path::new("/d/lab"), "", &[]), Path::new("/d/lab"));
        assert_eq!(completed(Path::new("/d/lab"), "a.txt", &list(&["txt", "*"])), Path::new("/d/lab"));
    }

    #[test]
    fn only_the_failure_of_both_file_windows_is_a_problem() {
        assert_eq!(problem_of(None), None, "cancelled");
        assert_eq!(problem_of(Some("Failed to pick file: no portal".into())), None, "zenity was tried next");
        let text = problem_of(Some("Failed to pick file with zenity: No such file or directory".into())).unwrap();
        assert!(text.contains("xdg-desktop-portal") && text.contains("No such file"), "{text}");
    }
}

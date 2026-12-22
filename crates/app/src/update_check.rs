//! Help > Check for Updates...: asks the installer's launcher to update now and reports what happened.
//!
//! The update itself lives in the installer (`installer/README.md`, ADR 0015), not in the app. This
//! module runs `argos-launcher --update-now` (next to `argos-app`) on a background thread and turns its
//! exit code into a message. Without the launcher this copy was not set up by the installer (for example a
//! `cargo run` build) and has nothing to update.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;

const LAUNCHER: &str = if cfg!(windows) { "argos-launcher.exe" } else { "argos-launcher" };

/// What the check found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    UpToDate,
    Updated,
    BuildFailed,
    NotInstalled,
    Busy,
    Failed,
}

impl Outcome {
    /// The exit codes of `argos-launcher --update-now` (`UpdateOutcome::code` in `crates/launcher`).
    pub fn from_code(code: Option<i32>) -> Outcome {
        match code {
            Some(0) => Outcome::UpToDate,
            Some(10) => Outcome::Updated,
            Some(11) => Outcome::BuildFailed,
            Some(12) => Outcome::NotInstalled,
            Some(13) => Outcome::Busy,
            _ => Outcome::Failed,
        }
    }

    /// The title and text of the message that reports it.
    pub fn message(self) -> (&'static str, &'static str) {
        match self {
            Outcome::UpToDate => ("Check for Updates", "Argos is up to date."),
            Outcome::Updated => (
                "Check for Updates",
                "A new version of Argos was installed.\n\nClose Argos and open it again to use it. Your projects are not changed.",
            ),
            Outcome::BuildFailed => (
                "Check for Updates",
                "The newest version could not be built on this computer, so Argos keeps the version it has. It tries again when a newer version is published.\n\nThe reason is in logs/update.log in the Argos install folder.",
            ),
            Outcome::NotInstalled => (
                "Check for Updates",
                "This copy of Argos was not set up by the Argos installer, so it cannot update itself. Run the installer from the Argos repository (installer/README.md) to get updates.",
            ),
            Outcome::Busy => (
                "Check for Updates",
                "An update is already running in the background. It finishes by itself; restart Argos afterwards to use it.",
            ),
            Outcome::Failed => (
                "Could not check for updates",
                "The update did not finish. Check that you are signed in to GitHub and online, then try again.\n\nThe reason is in logs/update.log in the Argos install folder.",
            ),
        }
    }
}

/// The launcher next to the running program, if there is one.
fn launcher_beside(exe: &Path) -> Option<PathBuf> {
    let p = exe.parent()?.join(LAUNCHER);
    p.is_file().then_some(p)
}

/// Starts the check on its own thread. The result arrives on the returned channel; the sender is dropped
/// without a result only if the thread panicked, which the receiver sees as a disconnect.
pub fn start() -> mpsc::Receiver<Outcome> {
    let (tx, rx) = mpsc::channel();
    let launcher = std::env::current_exe().ok().and_then(|exe| launcher_beside(&exe));
    std::thread::spawn(move || {
        let outcome = match launcher {
            None => Outcome::NotInstalled,
            Some(launcher) => {
                let status = Command::new(launcher)
                    .arg("--update-now")
                    .stdin(Stdio::null())
                    .stdout(Stdio::null())
                    .stderr(Stdio::null())
                    .status();
                match status {
                    Ok(s) => Outcome::from_code(s.code()),
                    Err(_) => Outcome::Failed,
                }
            }
        };
        let _ = tx.send(outcome);
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_match_the_launcher() {
        assert_eq!(Outcome::from_code(Some(0)), Outcome::UpToDate);
        assert_eq!(Outcome::from_code(Some(10)), Outcome::Updated);
        assert_eq!(Outcome::from_code(Some(11)), Outcome::BuildFailed);
        assert_eq!(Outcome::from_code(Some(12)), Outcome::NotInstalled);
        assert_eq!(Outcome::from_code(Some(13)), Outcome::Busy);
        assert_eq!(Outcome::from_code(Some(14)), Outcome::Failed);
        assert_eq!(Outcome::from_code(Some(1)), Outcome::Failed, "the launcher's own error exit");
        assert_eq!(Outcome::from_code(None), Outcome::Failed, "killed by a signal");
    }

    #[test]
    fn every_outcome_has_a_message() {
        for o in [
            Outcome::UpToDate,
            Outcome::Updated,
            Outcome::BuildFailed,
            Outcome::NotInstalled,
            Outcome::Busy,
            Outcome::Failed,
        ] {
            let (title, text) = o.message();
            assert!(!title.is_empty() && !text.is_empty());
        }
    }

    #[test]
    fn no_launcher_beside_a_plain_build() {
        let dir = std::env::temp_dir().join(format!("argos-update-check-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("argos-app");
        assert_eq!(launcher_beside(&exe), None);
        std::fs::write(dir.join(LAUNCHER), "").unwrap();
        assert_eq!(launcher_beside(&exe), Some(dir.join(LAUNCHER)));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

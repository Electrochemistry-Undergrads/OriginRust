//! `sheaf-launcher`: what the installed Sheaf shortcuts start.
//!
//! ```text
//! sheaf-launcher [ARGS...]    start sheaf-app (next to this program) with ARGS
//! ```
//!
//! Before starting the app it checks whether an update check is due and, if so, starts the installer in
//! the background (`install.sh --update --background`, or `install.ps1 -Update -Background` on Windows),
//! with no window and at low priority. The installer fetches the branch, rebuilds when there are new
//! commits and replaces the installed programs; the next start runs the new version. The folder layout
//! and the files shared with the installer are described in `installer/README.md`. Setting
//! `SHEAF_NO_UPDATE_CHECK` skips the check.

// No console window on Windows: the launcher is started from shortcuts and shows errors in a dialog.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime};

const APP: &str = if cfg!(windows) { "sheaf-app.exe" } else { "sheaf-app" };
const INSTALLER: &str = if cfg!(windows) { "install.ps1" } else { "install.sh" };
/// `sheaf-launcher --update-now`: run the update now, wait for it and exit with an [`UpdateOutcome`] code.
const UPDATE_NOW: &str = "--update-now";

fn main() {
    let args: Vec<OsString> = std::env::args_os().skip(1).filter(|a| !is_process_serial_number(a)).collect();
    let Some(dir) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(Path::to_path_buf)) else {
        fail("Sheaf could not find the folder it was started from.");
    };
    if args.first().is_some_and(|a| a == UPDATE_NOW) {
        let home = sheaf_home(
            &dir,
            std::env::var_os("SHEAF_HOME"),
            default_home(Platform::current(), &|n| std::env::var_os(n)),
        );
        std::process::exit(update_now(home.as_deref()).code());
    }
    let app = dir.join(APP);
    if !app.is_file() {
        fail(&format!(
            "Sheaf is not installed correctly: {} is missing.\n\nRun the Sheaf installer again.",
            app.display()
        ));
    }

    let update = if std::env::var_os("SHEAF_NO_UPDATE_CHECK").is_some() {
        None
    } else {
        sheaf_home(&dir, std::env::var_os("SHEAF_HOME"), default_home(Platform::current(), &|n| std::env::var_os(n)))
            .and_then(|home| installer_if_due(&home, SystemTime::now()))
    };
    run(&app, &args, update.as_deref());
}

/// Starts the update (if any), then becomes the app: `exec` keeps this process, so on macOS it stays the
/// bundle's own process and the Dock shows one Sheaf.
#[cfg(unix)]
fn run(app: &Path, args: &[OsString], update: Option<&Path>) -> ! {
    use std::os::unix::process::CommandExt;
    if let Some(script) = update
        && let Err(e) = spawn_update(script)
    {
        eprintln!("sheaf-launcher: could not start the update check: {e}");
    }
    let e = Command::new(app).args(args).exec();
    fail(&format!("Sheaf could not start {}: {e}", app.display()));
}

/// Starts the app, then the update (if any), and returns.
#[cfg(windows)]
fn run(app: &Path, args: &[OsString], update: Option<&Path>) {
    if let Err(e) = Command::new(app).args(args).spawn() {
        fail(&format!("Sheaf could not start {}: {e}", app.display()));
    }
    if let Some(script) = update {
        // Nowhere to report this without bothering the user; the next start tries again.
        let _ = spawn_update(script);
    }
}

/// `sh` puts the update in the background and exits at once, so the update is adopted by init rather than
/// waiting as a zombie on the app this process becomes. Its own process group keeps it alive when the
/// terminal that started Sheaf closes.
#[cfg(unix)]
fn spawn_update(script: &Path) -> std::io::Result<()> {
    use std::os::unix::process::CommandExt;
    const START: &str = "if command -v nice >/dev/null 2>&1; then nice -n 10 bash \"$0\" --update --background & \
                         else bash \"$0\" --update --background & fi";
    let mut sh = Command::new("/bin/sh")
        .arg("-c")
        .arg(START)
        .arg(script)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn()?;
    sh.wait()?;
    Ok(())
}

/// Windows PowerShell with no window at below-normal priority, which `cargo` and `rustc` inherit.
#[cfg(windows)]
fn spawn_update(script: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    let powershell = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("powershell.exe"));
    Command::new(powershell)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .args(["-Update", "-Background"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS)
        .spawn()
        .map(drop)
}

/// What `sheaf-launcher --update-now` did. The app's Help > Check for Updates runs it and reads the exit
/// code, so the numbers are part of the contract with `crates/app/src/update_check.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum UpdateOutcome {
    /// The installed commit is the newest one.
    UpToDate,
    /// A newer commit was built and installed; the next start of Sheaf runs it.
    Updated,
    /// The newest commit does not build, so the installed version stays.
    BuildFailed,
    /// No installer script was found: this copy was not set up by the installer.
    NotInstalled,
    /// Another update holds the lock; it finishes on its own.
    Busy,
    /// The installer could not be run, or stopped with an error (for example git could not sign in).
    Failed,
}

impl UpdateOutcome {
    fn code(self) -> i32 {
        match self {
            UpdateOutcome::UpToDate => 0,
            UpdateOutcome::Updated => 10,
            UpdateOutcome::BuildFailed => 11,
            UpdateOutcome::NotInstalled => 12,
            UpdateOutcome::Busy => 13,
            UpdateOutcome::Failed => 14,
        }
    }
}

/// The facts about an update run that decide its [`UpdateOutcome`].
struct UpdateRun {
    /// The installer exited with success.
    ok: bool,
    /// `commit` in `state/installed.txt` before and after the run.
    before: Option<String>,
    after: Option<String>,
    /// `state/failed-commit` exists after the run (the installer deletes it after a good build).
    failed_commit: bool,
    /// `update.lock` still exists after the run (the installer removes its own).
    locked: bool,
}

fn classify(run: &UpdateRun) -> UpdateOutcome {
    if run.after.is_some() && run.after != run.before {
        return UpdateOutcome::Updated;
    }
    if run.locked {
        return UpdateOutcome::Busy;
    }
    if run.failed_commit {
        return UpdateOutcome::BuildFailed;
    }
    if run.ok { UpdateOutcome::UpToDate } else { UpdateOutcome::Failed }
}

/// `commit=...` from the `key=value` lines of `state/installed.txt`.
fn installed_commit(home: &Path) -> Option<String> {
    let text = std::fs::read_to_string(home.join("state").join("installed.txt")).ok()?;
    text.lines().find_map(|l| l.strip_prefix("commit=")).map(|c| c.trim().to_string()).filter(|c| !c.is_empty())
}

/// Runs the installer's update now and waits for it. Unlike the check at start it ignores `auto_update`
/// and the time since the last check.
fn update_now(home: Option<&Path>) -> UpdateOutcome {
    let Some(home) = home else { return UpdateOutcome::NotInstalled };
    let script = home.join(INSTALLER);
    if !script.is_file() {
        return UpdateOutcome::NotInstalled;
    }
    let before = installed_commit(home);
    let ok = run_update_and_wait(&script).unwrap_or(false);
    classify(&UpdateRun {
        ok,
        before,
        after: installed_commit(home),
        failed_commit: std::fs::metadata(home.join("state").join("failed-commit")).is_ok_and(|m| m.len() > 0),
        locked: home.join("update.lock").exists(),
    })
}

#[cfg(unix)]
fn run_update_and_wait(script: &Path) -> std::io::Result<bool> {
    let nice = Command::new("nice").arg("-n").arg("0").arg("true").stdout(Stdio::null()).stderr(Stdio::null()).status();
    let mut cmd = if nice.is_ok_and(|s| s.success()) {
        let mut c = Command::new("nice");
        c.args(["-n", "10", "bash"]);
        c
    } else {
        Command::new("bash")
    };
    Ok(cmd
        .arg(script)
        .args(["--update", "--background"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()?
        .success())
}

#[cfg(windows)]
fn run_update_and_wait(script: &Path) -> std::io::Result<bool> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;
    let powershell = std::env::var_os("SystemRoot")
        .map(|root| PathBuf::from(root).join(r"System32\WindowsPowerShell\v1.0\powershell.exe"))
        .filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("powershell.exe"));
    Ok(Command::new(powershell)
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(script)
        .args(["-Update", "-Background"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS)
        .status()?
        .success())
}

/// macOS before 10.9 passed `-psn_0_12345` to apps started from Finder; it is not a file to open.
fn is_process_serial_number(arg: &OsString) -> bool {
    cfg!(target_os = "macos") && arg.to_str().is_some_and(|a| a.starts_with("-psn_"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Platform {
    Windows,
    Mac,
    Other,
}

impl Platform {
    fn current() -> Self {
        if cfg!(windows) {
            Platform::Windows
        } else if cfg!(target_os = "macos") {
            Platform::Mac
        } else {
            Platform::Other
        }
    }
}

/// The installer's folder when none is given: `%LOCALAPPDATA%\Programs\Sheaf` on Windows,
/// `~/Library/Application Support/Sheaf/Installation` on macOS and `$XDG_DATA_HOME/sheaf/installation` (or
/// `~/.local/share/sheaf/installation`) elsewhere. It must stay in step with both installer scripts.
fn default_home(platform: Platform, get: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let var = |name: &str| get(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    match platform {
        Platform::Windows => Some(var("LOCALAPPDATA")?.join("Programs").join("Sheaf")),
        Platform::Mac => {
            Some(var("HOME")?.join("Library").join("Application Support").join("Sheaf").join("Installation"))
        }
        Platform::Other => {
            // A Unix absolute path starts at the root; on a Windows host `/data` has a root but no drive, so
            // `is_absolute` alone would refuse it (T597).
            let data = var("XDG_DATA_HOME")
                .filter(|p| p.is_absolute() || p.has_root())
                .or_else(|| var("HOME").map(|h| h.join(".local").join("share")))?;
            Some(data.join("sheaf").join("installation"))
        }
    }
}

/// `SHEAF_HOME` if set; else the parent of `exe_dir` when that is the installer's `bin` folder (Windows and
/// Linux, also for an install folder chosen at install time); else `default`.
fn sheaf_home(exe_dir: &Path, env_home: Option<OsString>, default: Option<PathBuf>) -> Option<PathBuf> {
    if let Some(home) = env_home.filter(|h| !h.is_empty()) {
        return Some(PathBuf::from(home));
    }
    if exe_dir.file_name().is_some_and(|n| n == "bin")
        && let Some(parent) = exe_dir.parent()
        && parent.join("source").is_dir()
    {
        return Some(parent.to_path_buf());
    }
    default
}

/// The `settings.conf` keys the launcher reads. The installer reads the others (`branch`).
#[derive(Debug, PartialEq)]
struct Settings {
    auto_update: bool,
    check_interval: Duration,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { auto_update: true, check_interval: Duration::from_secs(60 * 60) }
    }
}

impl Settings {
    /// `key = value` lines; `#` starts a comment. Unknown keys and values that do not parse are ignored.
    fn parse(text: &str) -> Settings {
        let mut s = Settings::default();
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((key, value)) = line.split_once('=') else { continue };
            let value = value.trim().to_ascii_lowercase();
            match key.trim().to_ascii_lowercase().as_str() {
                "auto_update" => match value.as_str() {
                    "on" | "true" | "yes" | "1" => s.auto_update = true,
                    "off" | "false" | "no" | "0" => s.auto_update = false,
                    _ => {}
                },
                "check_hours" => {
                    if let Ok(hours) = value.parse::<f64>()
                        && hours.is_finite()
                        && (0.0..=24.0 * 365.0).contains(&hours)
                    {
                        s.check_interval = Duration::from_secs_f64(hours * 3600.0);
                    }
                }
                _ => {}
            }
        }
        s
    }
}

/// Whether to start an update check, given how long ago the last one started (`None`: never, or in the
/// future because the clock went back).
fn is_due(settings: &Settings, since_last_check: Option<Duration>) -> bool {
    settings.auto_update && since_last_check.is_none_or(|age| age >= settings.check_interval)
}

/// The installer script to start in the background, when an update check is due for `home`.
fn installer_if_due(home: &Path, now: SystemTime) -> Option<PathBuf> {
    let script = home.join(INSTALLER);
    if !script.is_file() {
        return None;
    }
    let settings = std::fs::read_to_string(home.join("settings.conf")).map(|t| Settings::parse(&t)).unwrap_or_default();
    // A running update touched last-check when it started, so it is normally not started again. Whether
    // one is still running (`update.lock`) is left to the installer, which can also tell that its process
    // died (after a crash or a restart) and must not be waited for.
    let last_check = std::fs::metadata(home.join("state").join("last-check"))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|modified| now.duration_since(modified).ok());
    is_due(&settings, last_check).then_some(script)
}

fn fail(message: &str) -> ! {
    eprintln!("sheaf-launcher: {message}");
    show_error(message);
    std::process::exit(1);
}

#[cfg(windows)]
fn show_error(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
    let wide = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
    let (text, caption) = (wide(message), wide("Sheaf"));
    // SAFETY: both pointers are to NUL-terminated UTF-16 buffers that outlive the call; there is no
    // owner window.
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), caption.as_ptr(), MB_OK | MB_ICONERROR) };
}

/// The message goes to the script as an argument, so it needs no quoting for AppleScript.
#[cfg(target_os = "macos")]
fn show_error(message: &str) {
    let _ = Command::new("/usr/bin/osascript")
        .args([
            "-e",
            "on run argv",
            "-e",
            "display alert \"Sheaf\" message (item 1 of argv) as critical",
            "-e",
            "end run",
        ])
        .arg(message)
        .status();
}

#[cfg(all(unix, not(target_os = "macos")))]
fn show_error(message: &str) {
    let shown = Command::new("zenity")
        .args(["--error", "--no-markup", "--title=Sheaf", "--text"])
        .arg(message)
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success());
    if !shown {
        let _ = Command::new("notify-send").args(["--urgency=critical", "Sheaf"]).arg(message).status();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    const HOUR: Duration = Duration::from_secs(3600);

    fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
        move |name| vars.iter().find(|(k, _)| *k == name).map(|(_, v)| OsString::from(v))
    }

    #[test]
    fn settings_defaults_and_values() {
        assert_eq!(Settings::parse(""), Settings::default());
        let s = Settings::parse("# comment\nauto_update = off\ncheck_hours = 0.5\nbranch = main\n");
        assert_eq!(s, Settings { auto_update: false, check_interval: Duration::from_secs(1800) });
        let s = Settings::parse("  AUTO_UPDATE=Yes  # trailing comment\r\ncheck_hours=0\r\n");
        assert_eq!(s, Settings { auto_update: true, check_interval: Duration::ZERO });
    }

    #[test]
    fn settings_ignore_bad_values() {
        let s =
            Settings::parse("auto_update = maybe\ncheck_hours = -1\ncheck_hours = soon\ncheck_hours = inf\nnonsense");
        assert_eq!(s, Settings::default());
        // The last valid line wins.
        assert!(!Settings::parse("auto_update = on\nauto_update = off").auto_update);
    }

    #[test]
    fn due_follows_interval_and_switch() {
        let s = Settings::default();
        assert!(is_due(&s, None));
        assert!(!is_due(&s, Some(HOUR / 2)));
        assert!(is_due(&s, Some(HOUR)));
        let off = Settings { auto_update: false, ..Settings::default() };
        assert!(!is_due(&off, None));
        let always = Settings { check_interval: Duration::ZERO, ..Settings::default() };
        assert!(is_due(&always, Some(Duration::ZERO)));
    }

    #[test]
    fn default_home_per_platform() {
        let vars = [("LOCALAPPDATA", r"C:\Users\a\AppData\Local"), ("HOME", "/home/a")];
        assert_eq!(
            default_home(Platform::Windows, &env(&vars)),
            Some(PathBuf::from(r"C:\Users\a\AppData\Local").join("Programs").join("Sheaf"))
        );
        assert_eq!(
            default_home(Platform::Mac, &env(&vars)),
            Some(PathBuf::from("/home/a/Library/Application Support/Sheaf/Installation"))
        );
        assert_eq!(
            default_home(Platform::Other, &env(&vars)),
            Some(PathBuf::from("/home/a/.local/share/sheaf/installation"))
        );
        let xdg = [("XDG_DATA_HOME", "/data"), ("HOME", "/home/a")];
        assert_eq!(default_home(Platform::Other, &env(&xdg)), Some(PathBuf::from("/data/sheaf/installation")));
        let relative = [("XDG_DATA_HOME", "data"), ("HOME", "/home/a")];
        assert_eq!(
            default_home(Platform::Other, &env(&relative)),
            Some(PathBuf::from("/home/a/.local/share/sheaf/installation"))
        );
        assert_eq!(default_home(Platform::Windows, &env(&[("LOCALAPPDATA", "")])), None);
    }

    #[test]
    fn home_from_env_bin_folder_or_default() {
        let tmp = tempfile::tempdir().unwrap();
        let bin = tmp.path().join("bin");
        fs::create_dir_all(&bin).unwrap();
        let default = Some(PathBuf::from("default"));
        // A bin folder without source/ next to it is not an installation (a build folder, say).
        assert_eq!(sheaf_home(&bin, None, default.clone()), default);
        fs::create_dir(tmp.path().join("source")).unwrap();
        assert_eq!(sheaf_home(&bin, None, default.clone()), Some(tmp.path().to_path_buf()));
        assert_eq!(sheaf_home(&bin, Some("elsewhere".into()), default.clone()), Some(PathBuf::from("elsewhere")));
        assert_eq!(sheaf_home(&bin, Some("".into()), default.clone()), Some(tmp.path().to_path_buf()));
        assert_eq!(sheaf_home(tmp.path(), None, default.clone()), default);
    }

    #[test]
    fn installer_due_from_files() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        let now = SystemTime::now();
        assert_eq!(installer_if_due(home, now), None, "no installer, no check");

        let script = home.join(INSTALLER);
        fs::write(&script, "").unwrap();
        assert_eq!(installer_if_due(home, now), Some(script.clone()), "never checked");

        fs::create_dir(home.join("state")).unwrap();
        let last = home.join("state").join("last-check");
        fs::write(&last, "").unwrap();
        let checked = fs::metadata(&last).unwrap().modified().unwrap();
        assert_eq!(installer_if_due(home, checked + HOUR / 2), None, "checked half an hour ago");
        assert_eq!(installer_if_due(home, checked + 2 * HOUR), Some(script.clone()), "checked two hours ago");
        // A last check in the future (the clock went back) does not stop checks.
        fs::OpenOptions::new().write(true).open(&last).unwrap().set_modified(now + 24 * HOUR).unwrap();
        assert_eq!(installer_if_due(home, now), Some(script.clone()));

        fs::write(home.join("settings.conf"), "auto_update = off\n").unwrap();
        assert_eq!(installer_if_due(home, now), None, "updates turned off");
    }

    fn run(ok: bool, before: Option<&str>, after: Option<&str>, failed_commit: bool, locked: bool) -> UpdateRun {
        UpdateRun { ok, before: before.map(String::from), after: after.map(String::from), failed_commit, locked }
    }

    #[test]
    fn update_outcome_from_what_the_installer_left() {
        use UpdateOutcome::*;
        assert_eq!(classify(&run(true, Some("a"), Some("a"), false, false)), UpToDate);
        assert_eq!(classify(&run(true, Some("a"), Some("b"), false, false)), Updated);
        assert_eq!(classify(&run(true, None, Some("b"), false, false)), Updated, "first install");
        assert_eq!(classify(&run(false, Some("a"), Some("a"), true, false)), BuildFailed);
        assert_eq!(classify(&run(true, Some("a"), Some("a"), true, false)), BuildFailed, "skipped a known bad commit");
        assert_eq!(classify(&run(true, Some("a"), Some("a"), false, true)), Busy);
        assert_eq!(classify(&run(false, Some("a"), Some("a"), false, false)), Failed);
        assert_eq!(classify(&run(false, None, None, false, false)), Failed);
        let codes: Vec<i32> =
            [UpToDate, Updated, BuildFailed, NotInstalled, Busy, Failed].map(UpdateOutcome::code).into();
        assert_eq!(codes, [0, 10, 11, 12, 13, 14]);
    }

    #[test]
    fn installed_commit_reads_the_state_file() {
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(installed_commit(tmp.path()), None);
        fs::create_dir(tmp.path().join("state")).unwrap();
        fs::write(
            tmp.path().join("state").join("installed.txt"),
            "branch=main
commit=abc123
version=0.1.0
",
        )
        .unwrap();
        assert_eq!(installed_commit(tmp.path()).as_deref(), Some("abc123"));
        fs::write(
            tmp.path().join("state").join("installed.txt"),
            "commit=
",
        )
        .unwrap();
        assert_eq!(installed_commit(tmp.path()), None);
    }

    #[test]
    fn update_now_without_an_installer() {
        assert_eq!(update_now(None), UpdateOutcome::NotInstalled);
        let tmp = tempfile::tempdir().unwrap();
        assert_eq!(update_now(Some(tmp.path())), UpdateOutcome::NotInstalled);
    }

    /// A stand-in `install.sh` that "installs" the commit in `next-commit`, to run the whole path.
    #[cfg(unix)]
    #[test]
    fn update_now_runs_the_installer_and_reports() {
        let tmp = tempfile::tempdir().unwrap();
        let home = tmp.path();
        fs::create_dir(home.join("state")).unwrap();
        fs::write(
            home.join(INSTALLER),
            "#!/bin/bash
home=\"$(dirname \"$0\")\"
[[ $1 == --update && $2 == --background ]] || exit 2
             next=\"$(cat \"$home/next-commit\")\"
             [[ $next == bad ]] && { echo bad > \"$home/state/failed-commit\"; exit 1; }
             echo \"commit=$next\" > \"$home/state/installed.txt\"
",
        )
        .unwrap();
        fs::write(home.join("next-commit"), "c1").unwrap();
        assert_eq!(update_now(Some(home)), UpdateOutcome::Updated);
        assert_eq!(update_now(Some(home)), UpdateOutcome::UpToDate);
        fs::write(home.join("next-commit"), "bad").unwrap();
        assert_eq!(update_now(Some(home)), UpdateOutcome::BuildFailed);
        fs::remove_file(home.join("state").join("failed-commit")).unwrap();
        fs::create_dir(home.join("update.lock")).unwrap();
        assert_eq!(update_now(Some(home)), UpdateOutcome::Busy);
    }
}

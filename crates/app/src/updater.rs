//! Argos updates itself: Help > Check for Updates..., and a check at start when the last one is a day old.
//!
//! The newest release lists its builds in `argos.txt` (the release workflow writes it): the build number of the
//! program (yyyymmddhhmm, the same as `ARGOS_BUILD` when it was made) and the file, size and SHA-256 of the copy for
//! each system. A newer build is downloaded beside the program, checked (size, checksum, and the build that its
//! `--version` prints), and then put in place by renames. The running copy becomes `NAME.old`, and it stays until the
//! new program has drawn its first frame. If the new program does not get that far (two starts without a frame), the
//! next start puts the old copy back and skips that build.
//!
//! A computer can lose power, and a window can be closed, at any moment. So the new program is written through to the
//! disk and its trial is saved before the first rename, the exit of the program waits for the renames (`Gate`), and
//! no copy is ever removed while there is no program under its own name.
//!
//! Everything that decides is in functions that take paths and a `Host`. `Real` is the one place that runs curl and
//! the programs; the tests give their own `Host` and use temporary folders, so they never touch the network.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::ffi::OsStr;
use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

/// The list of the newest release.
pub const MANIFEST_URL: &str =
    "https://github.com/Electrochemistry-Undergrads/OriginRust/releases/latest/download/argos.txt";
/// The files of a release are at `RELEASE_URL/TAG/FILE`.
const RELEASE_URL: &str = "https://github.com/Electrochemistry-Undergrads/OriginRust/releases/download";
/// The system whose lines of the list this program takes.
pub const SYSTEM: &str = if cfg!(windows) {
    "windows"
} else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
    "macos-intel"
} else if cfg!(target_os = "macos") {
    "macos"
} else {
    "linux"
};
/// A list longer than this is not trusted.
const MAX_LIST: u64 = 64 * 1024;
/// A program larger than this is not trusted.
const MAX_PROGRAM: u64 = 1 << 30;
/// A build is yyyymmddhhmm: twelve digits at most.
const MAX_BUILD: u64 = 999_999_999_999;
/// A check at start is due this long after the last one.
const DAY_SECS: u64 = 24 * 60 * 60;
/// After a check that did not finish (no network, or Argos was closed), the next one is due this long after it.
const RETRY_SECS: u64 = 60 * 60;
/// Starts of a new version without a frame; the start after them puts the old copy back.
const TRIAL_STARTS: u32 = 2;
/// The new program must print its `--version` within this time.
const RUN_LIMIT: Duration = Duration::from_secs(60);
const STATE_FILE: &str = "update.json";
const LOCK_FILE: &str = "update.lock";
/// A rename that a virus scanner blocks is tried this many times, `RENAME_WAIT` apart.
const RENAME_TRIES: u32 = 20;
const RENAME_WAIT: Duration = Duration::from_millis(100);

/// The build this program was made in: `ARGOS_BUILD`, set only by the release workflow. `None` for a build from source.
pub fn own_build() -> Option<u64> {
    option_env!("ARGOS_BUILD").and_then(parse_build)
}

fn parse_build(text: &str) -> Option<u64> {
    let n: u64 = text.trim().parse().ok()?;
    (1..=MAX_BUILD).contains(&n).then_some(n)
}

/// Seconds since 1970.
pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// One program of the list: the file on the release and what to check it against.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub file: String,
    pub size: u64,
    /// Lowercase hex.
    pub sha256: String,
}

/// The list of the newest release, for one system.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub build: u64,
    pub tag: String,
    pub package: Package,
}

/// Reads the list for `system`. `Ok(None)` when the list has no program for that system at all.
pub fn parse_manifest(text: &str, system: &str) -> Result<Option<Manifest>, String> {
    let mut keys: std::collections::HashMap<&str, &str> = std::collections::HashMap::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        let Some((key, value)) = line.split_once('=') else {
            return Err(format!("a line of the list is not key=value: {line}"));
        };
        if keys.insert(key.trim(), value.trim()).is_some() {
            return Err(format!("{} is listed twice", key.trim()));
        }
    }
    let get = |key: &str| keys.get(key).copied().ok_or_else(|| format!("the list has no {key} line"));
    for key in ["build", "commit", "tag", "version", "date"] {
        get(key)?;
    }
    let system_keys = [format!("{system}.file"), format!("{system}.size"), format!("{system}.sha256")];
    let present = system_keys.iter().filter(|k| keys.contains_key(k.as_str())).count();
    if present == 0 {
        return Ok(None);
    }
    for key in &system_keys {
        get(key)?;
    }
    let build = number(get("build")?, MAX_BUILD, "build")?;
    let tag = name(get("tag")?, "tag")?;
    let file = name(get(&system_keys[0])?, "file")?;
    let size = number(get(&system_keys[1])?, MAX_PROGRAM, "size")?;
    let sha = get(&system_keys[2])?.to_ascii_lowercase();
    if sha.len() != 64 || !sha.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(format!("{system}.sha256 is not a SHA-256 in hex"));
    }
    Ok(Some(Manifest { build, tag, package: Package { file, size, sha256: sha } }))
}

/// A number from 1 to `max`.
fn number(text: &str, max: u64, what: &str) -> Result<u64, String> {
    match text.parse::<u64>() {
        Ok(n) if (1..=max).contains(&n) => Ok(n),
        _ => Err(format!("{what} is not a number from 1 to {max}: {text}")),
    }
}

/// A tag or file name from the list. It becomes part of a path and of an address, so only letters, digits, '.', '-'
/// and '_' are allowed, and not "." or "..".
fn name(text: &str, what: &str) -> Result<String, String> {
    let ok = !text.is_empty()
        && text != "."
        && text != ".."
        && text.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'));
    if ok { Ok(text.to_owned()) } else { Err(format!("the {what} in the list is not a plain name: {text}")) }
}

/// What `--version` prints: the version and, when there is one, the build (the update reads it from there).
pub fn version_text(build: Option<u64>) -> String {
    match build {
        Some(b) => format!("argos {} build {b}", env!("CARGO_PKG_VERSION")),
        None => format!("argos {}", env!("CARGO_PKG_VERSION")),
    }
}

/// The build named in the text of `--version`, if it names one.
pub fn build_in_version(text: &str) -> Option<u64> {
    let mut words = text.split_whitespace();
    while let Some(word) = words.next() {
        if word == "build" {
            return parse_build(words.next()?);
        }
    }
    None
}

/// The files of the running program: the program, what an update replaces (on macOS the `.app` bundle the program
/// is in), and the settings files beside `autosave.json`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Install {
    pub exe: PathBuf,
    pub unit: PathBuf,
    pub state: PathBuf,
    pub lock: PathBuf,
}

impl Install {
    /// The files of the running program; `None` without a settings folder (no state can be kept) or without a
    /// program path.
    pub fn current(settings: Option<&Path>) -> Option<Install> {
        let exe = std::env::current_exe().ok()?;
        Some(Install::at(exe, settings?))
    }

    pub fn at(exe: PathBuf, settings: &Path) -> Install {
        Install::on(SYSTEM, exe, settings)
    }

    /// `at` for a given system, so that the bundles of macOS are tested everywhere.
    fn on(system: &str, exe: PathBuf, settings: &Path) -> Install {
        let unit = unit_of(&exe, system);
        Install { exe, unit, state: settings.with_file_name(STATE_FILE), lock: settings.with_file_name(LOCK_FILE) }
    }

    /// Whether the check at start is switched on (the Options tick box).
    pub fn check_at_start(&self) -> bool {
        State::load(&self.state).check_at_start
    }
}

fn unit_of(exe: &Path, system: &str) -> PathBuf {
    if is_mac(system)
        && let Some(bundle) = exe.ancestors().find(|p| p.extension().is_some_and(|e| e == "app"))
    {
        return bundle.to_path_buf();
    }
    exe.to_path_buf()
}

/// `path` with `suffix` added to its name.
fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// The program inside the unit that is `new_root` now: `exe` is inside `unit` (a bundle) or is `unit` itself.
fn inside(exe: &Path, unit: &Path, new_root: &Path) -> PathBuf {
    match exe.strip_prefix(unit) {
        Ok(rel) if !rel.as_os_str().is_empty() => new_root.join(rel),
        _ => new_root.to_path_buf(),
    }
}

/// What the settings file keeps between runs. Missing or unreadable, it gives the defaults.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    /// The last check, in seconds since 1970 (0 for never).
    pub checked: u64,
    /// The check at start is on (the Options tick box).
    pub check_at_start: bool,
    /// Builds that did not start here; they are not installed again.
    pub bad: Vec<u64>,
    /// The new versions that are installed and have not drawn their first frame yet, one for each copy of Argos.
    pub trials: Vec<Trial>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Trial {
    /// The copy of Argos it is for (`Install::unit`): all copies of a user share the settings file.
    pub unit: String,
    pub build: u64,
    /// Starts of this version that ended without a frame, and the one that runs now.
    pub starts: u32,
}

impl Trial {
    fn new(unit: &Path, build: u64) -> Trial {
        Trial { unit: unit.to_string_lossy().into_owned(), build, starts: 0 }
    }
}

impl Default for State {
    fn default() -> Self {
        State { checked: 0, check_at_start: true, bad: Vec::new(), trials: Vec::new() }
    }
}

impl State {
    pub fn load(path: &Path) -> State {
        State::read(path).unwrap_or_default()
    }

    /// `load`, but a file that is there and cannot be read now is an error, so that it is not replaced by defaults.
    fn read(path: &Path) -> Result<State, String> {
        match fs::read(path) {
            Ok(bytes) => Ok(serde_json::from_slice(&bytes).unwrap_or_default()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(State::default()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Writes the file so that a power cut leaves the old or the new one. The caller holds `State::lock`.
    fn save(&self, path: &Path) -> Result<(), String> {
        let json = serde_json::to_vec_pretty(self).map_err(|e| e.to_string())?;
        let tmp = with_suffix(path, &format!(".{}.tmp", std::process::id()));
        let written = File::create(&tmp)
            .and_then(|mut file| file.write_all(&json).and_then(|()| file.sync_all()))
            .and_then(|()| fs::rename(&tmp, path));
        if written.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        written.map_err(|e| e.to_string())
    }

    /// Waits for the lock that everybody holds between reading and saving the file (for a moment only; the update
    /// lock is another one, held for the whole download).
    fn lock(path: &Path) -> Result<File, String> {
        let file = open_lock(&with_suffix(path, ".lock"))?;
        file.lock().map_err(|e| e.to_string())?;
        Ok(file)
    }

    /// Reads the file, changes it and saves it, with no change of another window in between.
    fn change(path: &Path, change: impl FnOnce(&mut State)) -> Result<(), String> {
        let _lock = State::lock(path)?;
        let mut state = State::read(path)?;
        change(&mut state);
        state.save(path)
    }

    /// The trial of the copy at `unit`.
    fn trial(&self, unit: &Path) -> Option<&Trial> {
        let unit = unit.to_string_lossy();
        self.trials.iter().find(|t| t.unit == unit)
    }

    /// Ends the trial of the copy at `unit`.
    fn end_trial(&mut self, unit: &Path) {
        let unit = unit.to_string_lossy();
        self.trials.retain(|t| t.unit != unit);
    }

    /// Ends the trial of the copy at `unit` as failed: its build is skipped from now on.
    fn fail_trial(&mut self, unit: &Path, build: u64) {
        self.end_trial(unit);
        if !self.bad.contains(&build) {
            self.bad.push(build);
        }
    }
}

/// Keeps the program from ending in the middle of the renames: they hold the gate, and the exit closes it.
pub struct Gate(Mutex<bool>);

impl Gate {
    const fn new() -> Gate {
        Gate(Mutex::new(false))
    }

    /// Held during the renames; `None` when the program is ending.
    fn enter(&self) -> Option<MutexGuard<'_, bool>> {
        let closed = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        (!*closed).then_some(closed)
    }

    /// Waits for renames that have begun, and lets no others begin.
    fn close(&self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
    }
}

static GATE: Gate = Gate::new();

/// Before the program ends: an update that is putting the new version in place finishes that first.
pub fn before_exit() {
    GATE.close();
}

/// What the update needs from outside: the network, running a program, a tool of the system, and renames. `Real`
/// does it for the app; the tests give their own.
pub trait Host {
    /// The text at `url`, at most `max` bytes.
    fn text(&self, url: &str, max: u64) -> Result<String, String>;
    /// Saves the file at `url` as `to`, at most `max` bytes.
    fn save(&self, url: &str, to: &Path, max: u64) -> Result<(), String>;
    /// The build the program at `program` prints for `--version`; `None` when it prints none.
    fn build_of(&self, program: &Path) -> Result<Option<u64>, String>;
    /// Runs a tool of the system (macOS: ditto and codesign), which must end well.
    fn tool(&self, program: &str, args: &[&OsStr]) -> Result<(), String>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        fs::rename(from, to)
    }
    /// Gives a file a second name. Only where a rename can then replace the first name while the program runs.
    fn link(&self, from: &Path, to: &Path) -> io::Result<()> {
        if cfg!(unix) { fs::hard_link(from, to) } else { Err(io::ErrorKind::Unsupported.into()) }
    }
    /// Exchanges the names of two folders in one step, where the system can.
    fn exchange(&self, a: &Path, b: &Path) -> io::Result<()> {
        exchange(a, b)
    }
    /// Removes a file or a folder; a missing one is not an error.
    fn remove(&self, path: &Path) -> Result<(), String> {
        remove_path(path)
    }
    /// Writes a file through to the disk.
    fn flush(&self, path: &Path) -> io::Result<()> {
        // Windows flushes only a file that is open for writing.
        let file = if cfg!(windows) { fs::OpenOptions::new().write(true).open(path)? } else { File::open(path)? };
        file.sync_all()
    }
    fn gate(&self) -> &Gate {
        &GATE
    }
}

#[cfg(target_os = "macos")]
fn exchange(a: &Path, b: &Path) -> io::Result<()> {
    use std::ffi::{CString, c_char, c_int, c_uint};
    use std::os::unix::ffi::OsStrExt;
    unsafe extern "C" {
        fn renamex_np(from: *const c_char, to: *const c_char, flags: c_uint) -> c_int;
    }
    const RENAME_SWAP: c_uint = 2;
    let a = CString::new(a.as_os_str().as_bytes())?;
    let b = CString::new(b.as_os_str().as_bytes())?;
    // SAFETY: both are C strings that live until the call returns.
    if unsafe { renamex_np(a.as_ptr(), b.as_ptr(), RENAME_SWAP) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

#[cfg(not(target_os = "macos"))]
fn exchange(_a: &Path, _b: &Path) -> io::Result<()> {
    Err(io::ErrorKind::Unsupported.into())
}

/// The real host: the system's curl (by its full path, no shell), the programs and the disk.
pub struct Real;

impl Host for Real {
    fn text(&self, url: &str, max: u64) -> Result<String, String> {
        let out = curl(url, max).output().map_err(|e| e.to_string())?;
        if !out.status.success() {
            return Err(curl_failure(&out));
        }
        String::from_utf8(out.stdout).map_err(|e| e.to_string())
    }

    fn save(&self, url: &str, to: &Path, max: u64) -> Result<(), String> {
        let out = curl(url, max).arg("--output").arg(to).output().map_err(|e| e.to_string())?;
        if out.status.success() { Ok(()) } else { Err(curl_failure(&out)) }
    }

    fn build_of(&self, program: &Path) -> Result<Option<u64>, String> {
        let mut child = Command::new(program)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|e| e.to_string())?;
        let started = Instant::now();
        loop {
            match child.try_wait().map_err(|e| e.to_string())? {
                Some(status) => {
                    let mut text = String::new();
                    if let Some(mut out) = child.stdout.take() {
                        let _ = out.read_to_string(&mut text);
                    }
                    return if status.success() {
                        Ok(build_in_version(&text))
                    } else {
                        Err(format!("the program ended with {status}"))
                    };
                }
                None if started.elapsed() > RUN_LIMIT => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err("the program did not end in time".into());
                }
                None => std::thread::sleep(Duration::from_millis(20)),
            }
        }
    }

    fn tool(&self, program: &str, args: &[&OsStr]) -> Result<(), String> {
        let mut command = Command::new(program);
        command.args(args).stdin(Stdio::null());
        without_console(&mut command);
        let out = command.output().map_err(|e| format!("{program}: {e}"))?;
        if out.status.success() { Ok(()) } else { Err(format!("{program} failed: {}", curl_failure(&out))) }
    }
}

/// curl with the rules of the update: https only, time limits, and a size limit. `--disable` comes first (curl takes it
/// only there): it leaves out the user's own settings file, which could turn off the check of the certificate.
fn curl(url: &str, max: u64) -> Command {
    let program = if cfg!(windows) { system_folder().join("curl.exe") } else { PathBuf::from("/usr/bin/curl") };
    let mut command = Command::new(program);
    command
        .args([
            "--disable",
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--connect-timeout",
            "20",
            "--speed-limit",
            "1000",
            "--speed-time",
            "60",
            "--max-filesize",
        ])
        .arg(max.to_string())
        .stdin(Stdio::null());
    without_console(&mut command);
    command.arg(url);
    command
}

/// Where Windows has its own tools.
fn system_folder() -> PathBuf {
    std::env::var_os("SystemRoot").map_or_else(|| PathBuf::from(r"C:\Windows"), PathBuf::from).join("System32")
}

/// Windows opens a console window for a tool unless it is told not to.
fn without_console(_command: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        _command.creation_flags(CREATE_NO_WINDOW);
    }
}

fn curl_failure(out: &std::process::Output) -> String {
    let text = String::from_utf8_lossy(&out.stderr).trim().to_owned();
    if text.is_empty() { format!("the exit code is {}", out.status) } else { text }
}

/// What Help > Check for Updates... (or the check at start) found, and the message that tells it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// Updates are not on in this run.
    Off,
    BuiltFromSource,
    UpToDate,
    Updated,
    /// A new version is installed already and must be started first.
    Restart,
    /// The newest build did not start here before.
    Skipped,
    /// The list has no program for this system.
    NoPackage,
    NotWritable,
    /// Another window is updating now.
    Busy,
    /// The list or the program could not be read from the network; the reason.
    Offline(String),
    /// Something else went wrong and nothing was changed; the reason.
    Failed(String),
    /// The renames failed and could not be taken back: the program is at the first path and should be at the second.
    Stranded(PathBuf, PathBuf),
}

impl Outcome {
    /// The title and text of the message that reports it.
    pub fn message(&self) -> (&'static str, String) {
        let text = match self {
            Outcome::Off => "Updates are turned off in this run.",
            Outcome::BuiltFromSource => "This copy was built from source; update it with git pull and build it again.",
            Outcome::UpToDate => "Argos is up to date.",
            Outcome::Updated => {
                "A new version of Argos was installed.\n\nClose Argos and open it again to use it. Your projects are not changed."
            }
            Outcome::Restart => {
                "A new version of Argos is already installed.\n\nClose Argos and open it again to use it. Then check again for a newer one."
            }
            Outcome::Skipped => {
                "The newest version of Argos did not start on this computer, so Argos keeps the version it has. It is skipped until a newer one is published."
            }
            Outcome::NoPackage => "No version of Argos is published for this system yet.",
            Outcome::NotWritable => "Move Argos to Applications (or to a folder of your own) first.",
            Outcome::Busy => {
                "An update is already running in the background. It finishes by itself; restart Argos afterwards to use it."
            }
            Outcome::Offline(reason) => {
                return (
                    "Could not check for updates",
                    format!(
                        "The update did not finish, so Argos keeps the version it has. Check that you are online, then try again.\n\n{reason}"
                    ),
                );
            }
            Outcome::Failed(reason) => {
                return (
                    "Could not update Argos",
                    format!("The update did not finish, so Argos keeps the version it has.\n\n{reason}"),
                );
            }
            Outcome::Stranded(from, to) => {
                return (
                    "Could not update Argos",
                    format!(
                        "The update did not finish, and Argos is not under its own name now. Check for updates again, or rename\n{}\nto\n{}",
                        from.display(),
                        to.display()
                    ),
                );
            }
        };
        ("Check for Updates", text.to_owned())
    }

    /// Whether the check at start shows it too: only when the program on the disk is another one now.
    pub fn is_news(&self) -> bool {
        matches!(self, Outcome::Updated | Outcome::Stranded(..))
    }
}

/// Opens a lock file, and makes it when it is missing.
fn open_lock(path: &Path) -> Result<File, String> {
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    fs::OpenOptions::new().create(true).write(true).truncate(false).open(path).map_err(|e| e.to_string())
}

/// Takes the update lock. `Ok(None)`: another window holds it.
fn lock(path: &Path) -> Result<Option<File>, String> {
    let file = open_lock(path)?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(TryLockError::WouldBlock) => Ok(None),
        Err(TryLockError::Error(e)) => Err(e.to_string()),
    }
}

/// Whether the folder of the program can take a new copy: it must be writable and not a copy that macOS runs from
/// a quarantine folder (AppTranslocation).
fn can_replace(install: &Install) -> bool {
    if install.unit.components().any(|c| c.as_os_str() == "AppTranslocation") {
        return false;
    }
    let Some(dir) = install.unit.parent() else { return false };
    let probe = dir.join(format!(".argos-write-test-{}", std::process::id()));
    match File::create(&probe) {
        Ok(_) => {
            let _ = fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// The whole update: reads the list and, when its build is newer than `own`, downloads, checks and installs the
/// program. Nothing is changed unless every check has passed. `system` picks the lines of the list, `now` is the time
/// of the check (seconds since 1970).
pub fn update(install: &Install, own: Option<u64>, system: &str, host: &dyn Host, now: u64) -> Outcome {
    let Some(own) = own else { return Outcome::BuiltFromSource };
    let _lock = match lock(&install.lock) {
        Ok(Some(file)) => file,
        Ok(None) => return Outcome::Busy,
        Err(e) => return Outcome::Failed(e),
    };
    if !can_replace(install) {
        return Outcome::NotWritable;
    }
    let outcome = update_locked(install, own, system, host, now);
    if matches!(outcome, Outcome::UpToDate | Outcome::Skipped | Outcome::NoPackage | Outcome::Updated) {
        let _ = State::change(&install.state, |s| s.checked = now);
    }
    outcome
}

/// `update` with the update lock held.
fn update_locked(install: &Install, own: u64, system: &str, host: &dyn Host, now: u64) -> Outcome {
    let unit = &install.unit;
    if let Err(outcome) = repair(unit, host) {
        return outcome;
    }
    // Only a check that ends with an answer counts for a day (see `update`).
    let _ = State::change(&install.state, |s| s.checked = now.saturating_sub(DAY_SECS - RETRY_SECS));
    let text = match host.text(MANIFEST_URL, MAX_LIST) {
        Ok(text) => text,
        Err(e) => return Outcome::Offline(e),
    };
    let manifest = match parse_manifest(&text, system) {
        Ok(Some(manifest)) => manifest,
        Ok(None) => return Outcome::NoPackage,
        Err(e) => return Outcome::Failed(e),
    };
    if manifest.build <= own {
        return Outcome::UpToDate;
    }
    // This window may be older than the program on the disk, which another window has updated.
    let installed = installed_build(install, host);
    let state = State::load(&install.state);
    let on_trial = |build| state.trial(unit).is_some_and(|t| t.build == build);
    if installed.is_some_and(|build| build >= manifest.build || (build > own && on_trial(build))) {
        return Outcome::Restart;
    }
    if state.bad.contains(&manifest.build) {
        return Outcome::Skipped;
    }
    if let Err(e) = clear_old(unit, host) {
        return Outcome::Failed(e);
    }
    let new_unit = with_suffix(unit, ".new");
    if let Err(outcome) = stage(install, &manifest, system, host, &new_unit) {
        return outcome;
    }
    install_staged(install, manifest.build, &new_unit, host)
}

/// Puts the checked copy at `new_unit` in place, on trial. The trial is saved first: whatever ends the program here,
/// the next start knows of it.
fn install_staged(install: &Install, build: u64, new_unit: &Path, host: &dyn Host) -> Outcome {
    let unit = &install.unit;
    let Some(_gate) = host.gate().enter() else {
        let _ = host.remove(new_unit);
        return Outcome::Failed("Argos was closed.".into());
    };
    let saved = State::change(&install.state, |s| {
        s.end_trial(unit);
        s.trials.push(Trial::new(unit, build));
    });
    if let Err(e) = saved {
        let _ = host.remove(new_unit);
        return Outcome::Failed(e);
    }
    let old = with_suffix(unit, ".old");
    let outcome = match swap(unit, new_unit, &old, host) {
        Ok(()) => {
            flush_folder(unit.parent());
            return Outcome::Updated;
        }
        // Both copies stay: they are all there is.
        Err(_) if !exists(unit) => Outcome::Stranded(old, unit.clone()),
        Err(e) => {
            let _ = host.remove(new_unit);
            Outcome::Failed(e)
        }
    };
    let _ = State::change(&install.state, |s| s.end_trial(unit));
    outcome
}

/// The build of the program on the disk. A trial of another build is over: the program was replaced by hand, or an
/// update or a way back was interrupted. When it had used up its starts, its build is skipped.
fn installed_build(install: &Install, host: &dyn Host) -> Option<u64> {
    let printed = host.build_of(&install.exe).ok()?;
    let unit = &install.unit;
    let stale = |s: &State| s.trial(unit).filter(|t| Some(t.build) != printed).cloned();
    if stale(&State::load(&install.state)).is_some() {
        let _ = State::change(&install.state, |s| {
            if let Some(trial) = stale(s) {
                if trial.starts >= TRIAL_STARTS { s.fail_trial(unit, trial.build) } else { s.end_trial(unit) }
            }
        });
    }
    printed
}

fn exists(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok()
}

/// Puts a program back under its own name when there is none, because the renames of an earlier update were cut off.
/// There is a `.new` copy only of a program that has passed every check then.
fn repair(unit: &Path, host: &dyn Host) -> Result<(), Outcome> {
    if exists(unit) {
        return Ok(());
    }
    let copies = [with_suffix(unit, ".old"), with_suffix(unit, ".new")];
    let Some(first) = copies.iter().find(|c| exists(c)) else {
        return Err(Outcome::Failed(format!("There is no program at {}.", unit.display())));
    };
    if copies.iter().any(|copy| exists(copy) && rename(host, copy, unit).is_ok()) {
        return Ok(());
    }
    Err(Outcome::Stranded(first.clone(), unit.to_path_buf()))
}

/// Makes the name `.old` free for the next old copy. On Windows a copy that still runs cannot be removed, only renamed;
/// a later first frame removes it.
fn clear_old(unit: &Path, host: &dyn Host) -> Result<(), String> {
    if !exists(unit) {
        return Err(format!("There is no program at {}.", unit.display()));
    }
    let old = with_suffix(unit, ".old");
    let Err(e) = host.remove(&old) else { return Ok(()) };
    let aside = (1..1000).map(|n| with_suffix(unit, &format!(".old-{n}"))).find(|p| !exists(p)).ok_or(e)?;
    rename(host, &old, &aside).map_err(|e| format!("{}: {e}", old.display()))
}

/// A rename that waits for a virus scanner to let go of the file.
fn rename(host: &dyn Host, from: &Path, to: &Path) -> io::Result<()> {
    let mut tries = 1;
    loop {
        match host.rename(from, to) {
            Err(e) if tries < RENAME_TRIES && is_in_use(&e) => std::thread::sleep(RENAME_WAIT),
            result => return result,
        }
        tries += 1;
    }
}

/// Whether another program may hold the file. Windows: access denied, sharing violation (32), lock violation (33).
fn is_in_use(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::PermissionDenied || (cfg!(windows) && matches!(e.raw_os_error(), Some(32 | 33)))
}

/// Downloads `m` to `new_unit` and checks it. On an error `new_unit` and the download are removed.
fn stage(install: &Install, m: &Manifest, system: &str, host: &dyn Host, new_unit: &Path) -> Result<(), Outcome> {
    let download = with_suffix(&install.unit, ".download");
    let url = format!("{RELEASE_URL}/{}/{}", m.tag, m.package.file);
    let result = remove_path(new_unit).and_then(|()| remove_path(&download)).map_err(Outcome::Failed).and_then(|()| {
        host.save(&url, &download, m.package.size)
            .map_err(|e| Outcome::Offline(format!("The download failed: {e}")))?;
        check_and_place(install, m, system, host, &download, new_unit).map_err(Outcome::Failed)
    });
    let _ = remove_path(&download);
    let _ = remove_path(&with_suffix(&download, ".unpack"));
    if result.is_err() {
        let _ = remove_path(new_unit);
    }
    result
}

/// Checks the download and makes it the new unit, written through to the disk.
fn check_and_place(
    install: &Install,
    m: &Manifest,
    system: &str,
    host: &dyn Host,
    download: &Path,
    new_unit: &Path,
) -> Result<(), String> {
    let len = fs::metadata(download).map_err(|e| e.to_string())?.len();
    if len != m.package.size {
        return Err(format!("the download has {len} bytes, the list says {}", m.package.size));
    }
    if sha256_of(download)? != m.package.sha256 {
        return Err("the checksum of the download does not match the list".into());
    }
    place(system, m.package.file.ends_with(".zip"), host, download, new_unit)?;
    flush_all(new_unit, host).map_err(|e| format!("the new program could not be written to the disk: {e}"))?;
    flush_folder(new_unit.parent());
    let program = inside(&install.exe, &install.unit, new_unit);
    match host.build_of(&program)? {
        Some(build) if build == m.build => Ok(()),
        printed => Err(format!("the new program printed {printed:?}, not build {}", m.build)),
    }
}

/// Makes the download the new unit: a program file as it is or out of its zip, on macOS the bundle out of the zip
/// (checked with codesign first).
fn place(system: &str, zipped: bool, host: &dyn Host, download: &Path, new_unit: &Path) -> Result<(), String> {
    let folder = with_suffix(download, ".unpack");
    if is_mac(system) || zipped {
        remove_path(&folder)?;
        fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    }
    if is_mac(system) {
        host.tool("/usr/bin/ditto", &[OsStr::new("-x"), OsStr::new("-k"), download.as_os_str(), folder.as_os_str()])?;
        let bundle = only_one(&folder, "app")?;
        host.tool(
            "/usr/bin/codesign",
            &[OsStr::new("--verify"), OsStr::new("--deep"), OsStr::new("--strict"), bundle.as_os_str()],
        )?;
        rename(host, &bundle, new_unit).map_err(|e| e.to_string())?;
        remove_path(&folder)
    } else if zipped {
        // The tar of Windows reads zip files; it is there since curl is.
        let tar = system_folder().join("tar.exe");
        host.tool(
            &tar.to_string_lossy(),
            &[OsStr::new("-xf"), download.as_os_str(), OsStr::new("-C"), folder.as_os_str()],
        )?;
        rename(host, &only_one(&folder, "exe")?, new_unit).map_err(|e| e.to_string())?;
        remove_path(&folder)?;
        set_program_mode(new_unit)
    } else {
        rename(host, download, new_unit).map_err(|e| e.to_string())?;
        set_program_mode(new_unit)
    }
}

/// Writes a program file, or every file of a bundle, through to the disk: the checks may have read only the memory.
fn flush_all(path: &Path, host: &dyn Host) -> io::Result<()> {
    let kind = fs::symlink_metadata(path)?.file_type();
    if kind.is_dir() {
        for entry in fs::read_dir(path)? {
            flush_all(&entry?.path(), host)?;
        }
        flush_folder(Some(path));
    } else if kind.is_file() {
        host.flush(path)?;
    }
    Ok(())
}

/// Writes the names in a folder through to the disk, where the system can (not every file system does).
fn flush_folder(dir: Option<&Path>) {
    if cfg!(unix)
        && let Some(dir) = dir
        && let Ok(dir) = File::open(dir)
    {
        let _ = dir.sync_all();
    }
}

/// The one file or folder with this extension in the unpacked download.
fn only_one(folder: &Path, extension: &str) -> Result<PathBuf, String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).map_err(|e| e.to_string())? {
        let path = entry.map_err(|e| e.to_string())?.path();
        if path.extension().is_some_and(|e| e == extension) && path.is_dir() == (extension == "app") {
            found.push(path);
        }
    }
    match found.len() {
        1 => Ok(found.remove(0)),
        n => Err(format!("the download holds {n} .{extension} programs, not one")),
    }
}

fn is_mac(system: &str) -> bool {
    system.starts_with("macos")
}

#[cfg(unix)]
fn set_program_mode(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())
}

#[cfg(not(unix))]
fn set_program_mode(_path: &Path) -> Result<(), String> {
    Ok(())
}

/// The SHA-256 of a file, in lowercase hex.
fn sha256_of(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex(&hasher.finalize()))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Puts `new_unit` in place of `unit`, and the old one at `old` (a free name). On an error the old one is in place as
/// before, or, when even that failed, there is no `unit` and both copies are left.
///
/// Where the system can do it, there is a program under its own name at every moment. Otherwise (Windows) there is none
/// between two renames.
fn swap(unit: &Path, new_unit: &Path, old: &Path, host: &dyn Host) -> Result<(), String> {
    let in_place = |e: io::Error| format!("the new copy could not be put in place: {e}");
    if unit.is_dir() && host.exchange(new_unit, unit).is_ok() {
        // The old one is at `new_unit` now. When it cannot get its name, all goes back.
        return match rename(host, new_unit, old) {
            Err(e) if host.exchange(new_unit, unit).is_ok() => Err(in_place(e)),
            _ => Ok(()),
        };
    }
    if unit.is_file() && host.link(unit, old).is_ok() {
        return rename(host, new_unit, unit).map_err(|e| {
            let _ = host.remove(old);
            in_place(e)
        });
    }
    rename(host, unit, old).map_err(|e| format!("the old copy could not be moved: {e}"))?;
    let Err(e) = rename(host, new_unit, unit) else { return Ok(()) };
    if rename(host, old, unit).is_err() && rename(host, new_unit, unit).is_ok() {
        return Ok(());
    }
    Err(in_place(e))
}

/// The name the copy that is taken out of the way gets (it is removed once the old copy runs again).
fn failed_name(unit: &Path, build: u64) -> PathBuf {
    with_suffix(unit, &format!(".failed-{build}"))
}

/// Puts `old` back in place of `unit`; the copy that was there goes to `failed`.
fn restore(unit: &Path, old: &Path, failed: &Path, host: &dyn Host) -> Result<(), String> {
    if !exists(old) {
        return Err("there is no old copy".into());
    }
    host.remove(failed)?;
    swap(unit, old, failed, host)
}

/// Removes a file or a folder; a missing one is not an error.
fn remove_path(path: &Path) -> Result<(), String> {
    let meta = match fs::symlink_metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e.to_string()),
    };
    let result = if meta.is_dir() { fs::remove_dir_all(path) } else { fs::remove_file(path) };
    result.map_err(|e| format!("{}: {e}", path.display()))
}

/// What the start of the program decided before its window opens.
#[derive(Debug)]
pub enum Start {
    /// Open the window. A start of a version on trial gets a file to keep until its first frame is drawn: while it is
    /// open, other starts know that this one has not failed.
    Continue(Option<File>),
    /// The old copy was put back and must be started instead of this program.
    Restored,
}

/// Before the window opens: counts this start of a new version that has not drawn a frame yet. After `TRIAL_STARTS`
/// such starts, the old copy is put back and this build is skipped from then on. A start while another one is still
/// on its way (three projects opened at once) is not counted: that one has not failed.
pub fn at_start(install: &Install, own: Option<u64>, host: &dyn Host) -> Start {
    let Some(own) = own else { return Start::Continue(None) };
    let on_trial = || State::load(&install.state).trial(&install.unit).map(|t| t.build);
    if on_trial().is_none() {
        return Start::Continue(None);
    }
    // Another window that is updating may be about to rename the program: then nothing is put back now.
    let update_lock = lock(&install.lock).ok().flatten();
    if update_lock.is_some() && on_trial().is_some_and(|build| build != own) {
        installed_build(install, host);
    }
    count_start(install, own, host, update_lock.is_some()).unwrap_or(Start::Continue(None))
}

fn count_start(install: &Install, own: u64, host: &dyn Host, may_restore: bool) -> Result<Start, String> {
    let unit = &install.unit;
    let _lock = State::lock(&install.state)?;
    let mut state = State::read(&install.state)?;
    let Some(trial) = state.trials.iter_mut().find(|t| t.build == own && t.unit == unit.to_string_lossy()) else {
        return Ok(Start::Continue(None));
    };
    // Every start on its way holds this file shared, so only a start that is alone gets it for itself. The lock of the
    // state keeps other starts out until this one has its share.
    let mark = open_lock(&with_suffix(&install.state, ".starts"))?;
    if mark.try_lock().is_ok() {
        if trial.starts < TRIAL_STARTS {
            trial.starts += 1;
            let _ = state.save(&install.state);
        } else if may_restore && restore(unit, &with_suffix(unit, ".old"), &failed_name(unit, own), host).is_ok() {
            // Saved after the renames: if the program ends before this, the old copy finds the trial and ends it
            // (`installed_build`).
            state.fail_trial(unit, own);
            let _ = state.save(&install.state);
            return Ok(Start::Restored);
        }
        let _ = mark.unlock();
    }
    let _ = mark.try_lock_shared();
    Ok(Start::Continue(Some(mark)))
}

/// The first frame of the window is drawn: a new version has started, so the old copy is not needed any more.
pub fn frame_drawn(install: &Install, own: Option<u64>, host: &dyn Host) {
    let unit = &install.unit;
    let started = own.is_some_and(|own| State::load(&install.state).trial(unit).is_some_and(|t| t.build == own));
    if started {
        let _ = State::change(&install.state, |s| s.end_trial(unit));
    }
    let left = left_copies(unit);
    if !started && left.is_empty() {
        return;
    }
    // Not while another window updates: `.old` can be its way back.
    let Ok(Some(_lock)) = lock(&install.lock) else { return };
    if !exists(unit) {
        // A way back that failed halfway. The copies are all there is, so none is removed.
        let _ = repair(unit, host);
        return;
    }
    // On Windows the old copy stays locked while an old window still runs it. The trial is over either way; a copy
    // left behind is moved aside by the next update.
    if started {
        let _ = host.remove(&with_suffix(unit, ".old"));
    }
    for copy in left {
        let _ = host.remove(&copy);
    }
}

/// The copies that an earlier restore or update took out of the way.
fn left_copies(unit: &Path) -> Vec<PathBuf> {
    let (Some(dir), Some(name)) = (unit.parent(), unit.file_name()) else { return Vec::new() };
    let name = name.to_string_lossy();
    let prefixes = [format!("{name}.failed-"), format!("{name}.old-")];
    let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
    let is_left = |entry: &fs::DirEntry| {
        let found = entry.file_name();
        prefixes.iter().any(|p| found.to_string_lossy().starts_with(p))
    };
    entries.flatten().filter(is_left).map(|entry| entry.path()).collect()
}

/// Whether the check at start is due: on, a build of this program, and the last check a day or more ago (or the clock
/// has gone back).
pub fn check_due(install: &Install, own: Option<u64>, now: u64) -> bool {
    if own.is_none() {
        return false;
    }
    let state = State::load(&install.state);
    state.check_at_start && (now < state.checked || now - state.checked >= DAY_SECS)
}

/// Saves the Options tick box (the check at start).
pub fn set_check_at_start(install: &Install, on: bool) -> Result<(), String> {
    State::change(&install.state, |s| s.check_at_start = on)
}

/// Runs the update on its own thread with the real host. The outcome arrives on the returned channel; if the thread
/// panics, the channel disconnects instead.
pub fn spawn(install: Install) -> mpsc::Receiver<Outcome> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let outcome = update(&install, own_build(), SYSTEM, &Real, now_secs());
        let _ = tx.send(outcome);
    });
    rx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};

    const OLD: u64 = 202601010000;
    const NEW: u64 = 202612260000;
    const NOW: u64 = 1_800_000_000;
    const NEW_BYTES: &[u8] = b"new program";

    /// A folder of its own for one test, removed at the end.
    struct Folder(PathBuf);

    impl Folder {
        fn new(name: &str) -> Folder {
            let path = std::env::temp_dir().join(format!("argos-updater-{}-{name}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Folder(path)
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// The installed program (the old build's bytes) with its settings folder beside it.
    fn installed(folder: &Folder) -> Install {
        let exe = folder.0.join("app").join("argos-app");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, b"old program").unwrap();
        Install::at(exe, &folder.0.join("settings").join("autosave.json"))
    }

    fn list(build: u64, package: &[u8], system: &str) -> String {
        let sha = hex(&Sha256::digest(package));
        format!(
            "build={build}\ncommit=abc123\ntag=v1\nversion=0.2.0\ndate=2026-12-26\n\
             {system}.file=argos-app\n{system}.size={}\n{system}.sha256={sha}\n",
            package.len()
        )
    }

    /// Whether a rename from the first to the second path fails, and how.
    type RenameFault = Box<dyn Fn(&Path, &Path) -> Option<io::ErrorKind>>;

    /// The network, the programs and the disk of a test: the list it reads, the bytes its download gives, and what
    /// fails.
    struct Fake {
        list: String,
        package: Vec<u8>,
        cut_short: bool,
        /// What the new program prints; the old one prints `OLD`.
        printed: Result<Option<u64>, String>,
        rename_fault: RenameFault,
        /// A file can get a second name (Unix); without it an update takes two renames, as on Windows.
        links: bool,
        /// Folders can be exchanged, as on macOS.
        exchanges: bool,
        /// A file that another program holds, so that it cannot be removed.
        locked: Option<PathBuf>,
        /// Runs during the download.
        during_download: Box<dyn Fn()>,
        /// The bundles in the zip of macOS, and whether codesign accepts them.
        bundles: usize,
        signed: bool,
        gate: Gate,
        calls: Cell<u32>,
        /// The tools and disk operations, in their order.
        log: RefCell<Vec<String>>,
    }

    impl Fake {
        fn new(list: String) -> Fake {
            Fake {
                list,
                package: NEW_BYTES.to_vec(),
                cut_short: false,
                printed: Ok(Some(NEW)),
                rename_fault: Box::new(|_, _| None),
                links: true,
                exchanges: false,
                locked: None,
                during_download: Box::new(|| ()),
                bundles: 1,
                signed: true,
                gate: Gate::new(),
                calls: Cell::new(0),
                log: RefCell::default(),
            }
        }

        /// A host that offers the new build for Linux.
        fn newer() -> Fake {
            Fake::new(list(NEW, NEW_BYTES, "linux"))
        }

        fn note(&self, what: &str, path: &Path) {
            self.log.borrow_mut().push(format!("{what} {}", path.file_name().unwrap().to_string_lossy()));
        }
    }

    impl Host for Fake {
        fn text(&self, url: &str, _max: u64) -> Result<String, String> {
            self.calls.set(self.calls.get() + 1);
            assert_eq!(url, MANIFEST_URL);
            Ok(self.list.clone())
        }

        fn save(&self, url: &str, to: &Path, _max: u64) -> Result<(), String> {
            self.calls.set(self.calls.get() + 1);
            assert!(url.starts_with(RELEASE_URL), "{url}");
            (self.during_download)();
            let n = if self.cut_short { self.package.len() / 2 } else { self.package.len() };
            fs::write(to, &self.package[..n]).map_err(|e| e.to_string())
        }

        fn build_of(&self, program: &Path) -> Result<Option<u64>, String> {
            match fs::read(program).map_err(|e| e.to_string())?.as_slice() {
                b"old program" => Ok(Some(OLD)),
                NEW_BYTES => self.printed.clone(),
                _ => Err("not a program".into()),
            }
        }

        fn tool(&self, program: &str, args: &[&OsStr]) -> Result<(), String> {
            let last = Path::new(args.last().unwrap());
            self.note(program, last);
            match program {
                "/usr/bin/ditto" => {
                    for n in 0..self.bundles {
                        write_bundle(&last.join(format!("Argos{n}.app")), NEW_BYTES);
                    }
                    Ok(())
                }
                "/usr/bin/codesign" if self.signed => Ok(()),
                tar if Path::new(tar).file_name() == Some(OsStr::new("tar.exe")) => {
                    fs::write(last.join("README.txt"), b"text").unwrap();
                    for n in 0..self.bundles {
                        fs::write(last.join(format!("Argos{n}.exe")), NEW_BYTES).unwrap();
                    }
                    Ok(())
                }
                _ => Err("refused".into()),
            }
        }

        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            if let Some(kind) = (self.rename_fault)(from, to) {
                return Err(kind.into());
            }
            fs::rename(from, to)?;
            self.note("rename to", to);
            Ok(())
        }

        fn link(&self, from: &Path, to: &Path) -> io::Result<()> {
            if self.links { fs::hard_link(from, to) } else { Err(io::ErrorKind::Unsupported.into()) }
        }

        fn exchange(&self, a: &Path, b: &Path) -> io::Result<()> {
            if !self.exchanges {
                return Err(io::ErrorKind::Unsupported.into());
            }
            let between = with_suffix(a, ".between");
            fs::rename(a, &between)?;
            fs::rename(b, a)?;
            fs::rename(&between, b)
        }

        fn remove(&self, path: &Path) -> Result<(), String> {
            if self.locked.as_deref() == Some(path) { Err("in use".into()) } else { remove_path(path) }
        }

        fn flush(&self, path: &Path) -> io::Result<()> {
            self.note("flush", path);
            Ok(())
        }

        fn gate(&self) -> &Gate {
            &self.gate
        }
    }

    const IN_BUNDLE: &str = "Contents/MacOS/argos-app";

    fn write_bundle(bundle: &Path, program: &[u8]) {
        let exe = bundle.join(IN_BUNDLE);
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(exe, program).unwrap();
    }

    /// The update of these tests, from the old build.
    fn run(install: &Install, host: &Fake) -> Outcome {
        update(install, Some(OLD), "linux", host, NOW)
    }

    fn trial_of(install: &Install) -> Option<(u64, u32)> {
        State::load(&install.state).trial(&install.unit).map(|t| (t.build, t.starts))
    }

    fn save_trial(install: &Install, unit: &Path, build: u64, starts: u32) {
        let trial = Trial { starts, ..Trial::new(unit, build) };
        State::change(&install.state, |s| s.trials.push(trial)).unwrap();
    }

    /// A start of `own` that ends at once, without a frame. Whether it put the old copy back.
    fn failed_start(install: &Install, own: u64, host: &Fake) -> bool {
        matches!(at_start(install, Some(own), host), Start::Restored)
    }

    fn beside(install: &Install, suffix: &str) -> PathBuf {
        with_suffix(&install.unit, suffix)
    }

    fn read(path: &Path) -> String {
        String::from_utf8(fs::read(path).unwrap()).unwrap()
    }

    fn unit_is_old(install: &Install) -> bool {
        read(&install.unit) == "old program"
    }

    #[test]
    fn the_list_is_read_for_each_system() {
        let text = format!(
            "{}windows.file=argos-app.exe\nwindows.size=10\nwindows.sha256={}\n",
            list(NEW, b"x", "linux"),
            "a".repeat(64)
        );
        let mine = parse_manifest(&text, "windows").unwrap().unwrap();
        assert_eq!(mine.build, NEW);
        assert_eq!(mine.tag, "v1");
        assert_eq!(mine.package.file, "argos-app.exe");
        assert_eq!(mine.package.size, 10);
        assert_eq!(parse_manifest(&text, "macos").unwrap(), None, "no lines for macOS");
        assert!(parse_manifest(&text, "linux").unwrap().is_some());
    }

    #[test]
    fn a_list_with_a_wrong_name_is_refused() {
        for bad in ["../argos", "argos app", "a/b", "..", ".", ""] {
            let text = list(NEW, b"x", "linux").replace("linux.file=argos-app", &format!("linux.file={bad}"));
            assert!(parse_manifest(&text, "linux").is_err(), "file name {bad:?}");
        }
        let text = list(NEW, b"x", "linux").replace("tag=v1", "tag=v 1");
        assert!(parse_manifest(&text, "linux").is_err(), "tag with a space");
        let text = list(NEW, b"x", "linux").replace("tag=v1", "tag=..");
        assert!(parse_manifest(&text, "linux").is_err(), "tag ..");
    }

    #[test]
    fn a_list_with_a_missing_line_is_refused() {
        for key in ["build=", "tag=", "version=", "commit=", "date=", "linux.file=", "linux.sha256="] {
            let text: String =
                list(NEW, b"x", "linux").lines().filter(|l| !l.starts_with(key)).map(|l| format!("{l}\n")).collect();
            assert!(parse_manifest(&text, "linux").is_err(), "without {key}");
        }
    }

    #[test]
    fn a_number_too_large_is_refused() {
        let text = list(NEW, b"x", "linux").replace(&format!("build={NEW}"), "build=9999999999999");
        assert!(parse_manifest(&text, "linux").is_err(), "a build of 13 digits");
        let text = list(NEW, b"x", "linux").replace("linux.size=1", &format!("linux.size={}", MAX_PROGRAM + 1));
        assert!(parse_manifest(&text, "linux").is_err(), "a program bigger than the limit");
        let text = list(NEW, b"x", "linux").replace("linux.size=1", "linux.size=99999999999999999999999");
        assert!(parse_manifest(&text, "linux").is_err(), "a size beyond u64");
        let text = list(NEW, b"x", "linux").replace("linux.size=1", "linux.size=0");
        assert!(parse_manifest(&text, "linux").is_err(), "a size of 0");
        let text = list(NEW, b"x", "linux").replace(&hex(&Sha256::digest(b"x")), "xyz");
        assert!(parse_manifest(&text, "linux").is_err(), "a checksum that is not hex");
    }

    #[test]
    fn a_newer_build_is_installed_and_a_same_or_older_one_is_not() {
        let folder = Folder::new("newer");
        let install = installed(&folder);
        let host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::Updated);
        assert_eq!(read(&install.unit), "new program");

        for same_or_older in [OLD, OLD - 1] {
            let folder = Folder::new(&format!("not-newer-{same_or_older}"));
            let install = installed(&folder);
            let host = Fake::new(list(OLD, NEW_BYTES, "linux"));
            assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::UpToDate);
            assert_eq!(host.calls.get(), 1, "only the list is read");
            assert!(unit_is_old(&install));
        }
    }

    #[test]
    fn a_successful_update_keeps_the_old_program_until_the_first_frame() {
        let folder = Folder::new("keep");
        let install = installed(&folder);
        let host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::Updated);
        let old = with_suffix(&install.unit, ".old");
        assert_eq!(read(&old), "old program");
        assert_eq!(read(&install.unit), "new program");
        assert_eq!(trial_of(&install), Some((NEW, 0)));
        assert_eq!(State::load(&install.state).checked, NOW);

        frame_drawn(&install, Some(OLD), &host);
        assert!(old.exists(), "the old program does not decide it has drawn a frame");
        frame_drawn(&install, Some(NEW), &host);
        assert!(!old.exists(), "the first frame of the new version removes the old copy");
        assert_eq!(trial_of(&install), None);
        assert_eq!(read(&install.unit), "new program");
    }

    #[test]
    fn a_download_cut_short_changes_nothing() {
        let folder = Folder::new("cut");
        let install = installed(&folder);
        let mut host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        host.cut_short = true;
        assert!(matches!(run(&install, &host), Outcome::Failed(_)));
        assert!(unit_is_old(&install));
        assert!(!with_suffix(&install.unit, ".new").exists());
        assert!(!with_suffix(&install.unit, ".download").exists());
        assert_eq!(trial_of(&install), None);

        // The checksum is that of the download, so only the size can refuse it.
        let size = NEW_BYTES.len();
        let host =
            Fake::new(list(NEW, NEW_BYTES, "linux").replace(&format!("size={size}"), &format!("size={}", size + 1)));
        let Outcome::Failed(reason) = run(&install, &host) else { panic!("a wrong size is refused") };
        assert!(reason.contains("bytes"), "{reason}");
        assert!(unit_is_old(&install));
    }

    #[test]
    fn a_wrong_checksum_changes_nothing() {
        let folder = Folder::new("sum");
        let install = installed(&folder);
        // Same size as the download, other bytes: only the checksum can refuse it.
        let host = Fake::new(list(NEW, b"NEW PROGRAX", "linux"));
        let Outcome::Failed(reason) = run(&install, &host) else { panic!("a wrong checksum is refused") };
        assert!(reason.contains("checksum"), "{reason}");
        assert!(unit_is_old(&install));
        assert!(!with_suffix(&install.unit, ".new").exists());
    }

    #[test]
    fn a_new_program_that_fails_or_prints_another_build_changes_nothing() {
        for printed in [Err("exit code 1".to_string()), Ok(Some(NEW + 1)), Ok(None)] {
            let folder = Folder::new(&format!("print-{}", printed.is_ok()));
            let install = installed(&folder);
            let mut host = Fake::new(list(NEW, NEW_BYTES, "linux"));
            host.printed = printed.clone();
            assert!(matches!(run(&install, &host), Outcome::Failed(_)), "{printed:?}");
            assert!(unit_is_old(&install));
            assert!(!with_suffix(&install.unit, ".new").exists());
            assert!(!with_suffix(&install.unit, ".old").exists());
        }
    }

    #[test]
    fn a_second_rename_that_fails_puts_the_old_program_back() {
        for links in [true, false] {
            let folder = Folder::new(&format!("rename-{links}"));
            let install = installed(&folder);
            let mut host = Fake::newer();
            host.links = links;
            let new = beside(&install, ".new");
            host.rename_fault = Box::new(move |from, _| (from == new).then_some(io::ErrorKind::Other));
            assert!(matches!(run(&install, &host), Outcome::Failed(_)));
            assert!(unit_is_old(&install), "the old program is in place");
            assert!(!beside(&install, ".old").exists());
            assert!(!beside(&install, ".new").exists());
            assert_eq!(trial_of(&install), None);
        }
    }

    #[test]
    fn a_rename_that_a_scanner_blocks_for_a_moment_is_tried_again() {
        let folder = Folder::new("scanner");
        let install = installed(&folder);
        let mut host = Fake::newer();
        host.links = false;
        let (new, tries) = (beside(&install, ".new"), Cell::new(0));
        host.rename_fault = Box::new(move |from, _| {
            (from == new && tries.replace(tries.get() + 1) < 2).then_some(io::ErrorKind::PermissionDenied)
        });
        assert_eq!(run(&install, &host), Outcome::Updated);
        assert_eq!(read(&install.unit), "new program");
    }

    #[test]
    fn when_nothing_can_be_put_in_place_both_copies_stay_and_the_next_check_repairs_it() {
        let folder = Folder::new("stranded");
        let install = installed(&folder);
        let mut host = Fake::newer();
        host.links = false;
        let unit = install.unit.clone();
        host.rename_fault = Box::new(move |_, to| (to == unit).then_some(io::ErrorKind::Other));
        let (old, new) = (beside(&install, ".old"), beside(&install, ".new"));
        let stranded = Outcome::Stranded(old.clone(), install.unit.clone());
        assert_eq!(run(&install, &host), stranded);
        assert!(stranded.is_news() && stranded.message().1.contains(&*old.to_string_lossy()), "it names the copy");
        // Neither another check nor a frame may remove what is left.
        assert_eq!(run(&install, &host), stranded);
        fs::write(beside(&install, ".failed-1"), b"old program").unwrap();
        frame_drawn(&install, Some(OLD), &host);
        assert!(!install.unit.exists());
        assert_eq!((read(&old), read(&new)), ("old program".into(), "new program".into()));
        assert!(beside(&install, ".failed-1").exists());

        host.rename_fault = Box::new(|_, _| None);
        host.list = list(OLD, NEW_BYTES, "linux");
        assert_eq!(run(&install, &host), Outcome::UpToDate);
        assert!(unit_is_old(&install), "the old program is back under its name");
    }

    #[test]
    fn the_new_program_is_on_the_disk_before_it_gets_its_name() {
        let folder = Folder::new("flush");
        let install = installed(&folder);
        let host = Fake::newer();
        assert_eq!(run(&install, &host), Outcome::Updated);
        assert_eq!(*host.log.borrow(), ["rename to argos-app.new", "flush argos-app.new", "rename to argos-app"]);
    }

    #[test]
    fn there_is_a_program_under_its_name_when_the_new_one_comes() {
        let folder = Folder::new("no-gap");
        let install = installed(&folder);
        let mut host = Fake::newer();
        let unit = install.unit.clone();
        host.rename_fault = Box::new(move |_, to| {
            assert!(to != unit || unit_exists_as_old(&unit), "the name is never free");
            None
        });
        assert_eq!(run(&install, &host), Outcome::Updated);
        assert_eq!(read(&beside(&install, ".old")), "old program");
    }

    fn unit_exists_as_old(unit: &Path) -> bool {
        fs::read(unit).is_ok_and(|bytes| bytes == b"old program")
    }

    #[test]
    fn a_program_that_ends_right_after_the_renames_still_has_its_way_back() {
        let folder = Folder::new("cut-off");
        let install = installed(&folder);
        let mut host = Fake::newer();
        host.links = false;
        // The process ends when the new program has its name: nothing after that rename runs.
        let state = install.state.clone();
        let (unit, seen) = (install.unit.clone(), std::rc::Rc::new(RefCell::new(State::default())));
        let saved = seen.clone();
        host.rename_fault = Box::new(move |_, to| {
            if to == unit {
                *saved.borrow_mut() = State::load(&state);
            }
            None
        });
        assert_eq!(run(&install, &host), Outcome::Updated);
        let at_the_end = seen.borrow().clone();
        State::change(&install.state, |s| *s = at_the_end).unwrap();
        assert_eq!(trial_of(&install), Some((NEW, 0)));
        assert!(!failed_start(&install, NEW, &host));
        assert!(!failed_start(&install, NEW, &host));
        assert!(failed_start(&install, NEW, &host), "the old copy is put back");
        assert!(unit_is_old(&install));
    }

    #[test]
    fn an_update_cut_off_before_the_renames_leaves_no_trial() {
        let folder = Folder::new("cut-off-early");
        let install = installed(&folder);
        let host = Fake::newer();
        save_trial(&install, &install.unit, NEW, 0);
        assert!(!failed_start(&install, OLD, &host));
        assert_eq!(trial_of(&install), None);
        assert!(State::load(&install.state).bad.is_empty(), "the new version was never started");
        assert_eq!(run(&install, &host), Outcome::Updated);
    }

    #[test]
    fn the_exit_waits_for_the_renames_and_stops_later_ones() {
        let folder = Folder::new("exit");
        let install = installed(&folder);
        let host = Fake::newer();
        host.gate.close();
        assert!(matches!(run(&install, &host), Outcome::Failed(_)));
        assert!(unit_is_old(&install));
        assert!(!beside(&install, ".new").exists());
        assert_eq!(trial_of(&install), None);

        let gate = Gate::new();
        let (tx, rx) = mpsc::channel();
        std::thread::scope(|scope| {
            let renames = gate.enter().expect("open");
            scope.spawn(|| {
                gate.close();
                tx.send(()).unwrap();
            });
            assert!(rx.recv_timeout(Duration::from_millis(50)).is_err(), "the exit waits");
            drop(renames);
            rx.recv().unwrap();
        });
        assert!(gate.enter().is_none());
    }

    #[test]
    fn the_renames_hold_the_gate() {
        let folder = Folder::new("gate");
        let install = installed(&folder);
        let mut host = Fake::newer();
        let gate: &'static Gate = Box::leak(Box::new(Gate::new()));
        let (unit, held) = (install.unit.clone(), std::rc::Rc::new(Cell::new(false)));
        let seen = held.clone();
        host.rename_fault = Box::new(move |_, to| {
            if to == unit {
                seen.set(gate.0.try_lock().is_err());
            }
            None
        });
        let host = Gated(host, gate);
        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::Updated);
        assert!(held.get());
    }

    /// A `Fake` with a gate from outside, which its own closures can look at.
    struct Gated(Fake, &'static Gate);

    impl Host for Gated {
        fn text(&self, url: &str, max: u64) -> Result<String, String> {
            self.0.text(url, max)
        }
        fn save(&self, url: &str, to: &Path, max: u64) -> Result<(), String> {
            self.0.save(url, to, max)
        }
        fn build_of(&self, program: &Path) -> Result<Option<u64>, String> {
            self.0.build_of(program)
        }
        fn tool(&self, program: &str, args: &[&OsStr]) -> Result<(), String> {
            self.0.tool(program, args)
        }
        fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
            self.0.rename(from, to)
        }
        fn gate(&self) -> &Gate {
            self.1
        }
    }

    #[test]
    fn starts_that_are_still_on_their_way_are_not_counted_as_failed() {
        let folder = Folder::new("three-starts");
        let install = installed(&folder);
        let host = Fake::newer();
        assert_eq!(run(&install, &host), Outcome::Updated);
        let mut starting = Vec::new();
        for _ in 0..4 {
            match at_start(&install, Some(NEW), &host) {
                Start::Continue(Some(mark)) => starting.push(mark),
                other => panic!("{other:?}"),
            }
        }
        assert_eq!(trial_of(&install), Some((NEW, 1)), "one start is counted");
        // The first one ends while others are still on their way.
        starting.remove(0);
        assert!(!failed_start(&install, NEW, &host));
        assert_eq!(trial_of(&install), Some((NEW, 1)));
        drop(starting);
        assert!(!failed_start(&install, NEW, &host));
        assert_eq!(trial_of(&install), Some((NEW, 2)), "a start alone is counted again");
        assert_eq!(read(&install.unit), "new program");
    }

    #[test]
    fn nothing_is_put_back_while_another_window_updates() {
        let folder = Folder::new("restore-busy");
        let install = installed(&folder);
        let host = Fake::newer();
        assert_eq!(run(&install, &host), Outcome::Updated);
        assert!(!failed_start(&install, NEW, &host));
        assert!(!failed_start(&install, NEW, &host));
        let held = lock(&install.lock).unwrap().expect("free");
        assert!(!failed_start(&install, NEW, &host));
        assert_eq!(read(&install.unit), "new program");
        drop(held);
        assert!(failed_start(&install, NEW, &host));
    }

    #[test]
    fn a_missing_old_copy_leaves_the_new_program_in_place() {
        let folder = Folder::new("no-old");
        let install = installed(&folder);
        let host = Fake::newer();
        assert_eq!(run(&install, &host), Outcome::Updated);
        fs::remove_file(beside(&install, ".old")).unwrap();
        host.log.borrow_mut().clear();
        for _ in 0..4 {
            assert!(!failed_start(&install, NEW, &host));
        }
        assert!(host.log.borrow().is_empty(), "nothing was renamed");
        assert_eq!(read(&install.unit), "new program");
    }

    #[test]
    fn a_way_back_that_was_not_saved_is_finished_by_the_old_program() {
        let folder = Folder::new("restored-unsaved");
        let install = installed(&folder);
        let host = Fake::newer();
        // The old copy is back, but the program ended before the trial was closed.
        save_trial(&install, &install.unit, NEW, TRIAL_STARTS);
        assert_eq!(run(&install, &host), Outcome::Skipped);
        assert_eq!(State::load(&install.state).bad, [NEW]);
        assert_eq!(trial_of(&install), None);
    }

    #[test]
    fn each_copy_of_argos_has_its_own_trial() {
        let folder = Folder::new("two-copies");
        let install = installed(&folder);
        let host = Fake::newer();
        let other = Path::new("/elsewhere/argos-app");
        save_trial(&install, other, NEW, 1);
        assert_eq!(run(&install, &host), Outcome::Updated, "the trial of another copy blocks nothing");
        frame_drawn(&install, Some(NEW), &host);
        assert_eq!(trial_of(&install), None);
        assert_eq!(State::load(&install.state).trial(other).map(|t| t.starts), Some(1), "it keeps its way back");
        for _ in 0..3 {
            assert!(!failed_start(&install, NEW, &host));
        }
    }

    #[test]
    fn a_choice_made_during_the_download_is_kept() {
        let folder = Folder::new("choice");
        let install = installed(&folder);
        let mut host = Fake::newer();
        let same = install.clone();
        host.during_download = Box::new(move || set_check_at_start(&same, false).unwrap());
        assert_eq!(run(&install, &host), Outcome::Updated);
        assert!(!install.check_at_start());
        assert_eq!(trial_of(&install), Some((NEW, 0)));
    }

    #[test]
    fn an_old_window_does_not_install_what_is_there_already() {
        let folder = Folder::new("old-window");
        let install = installed(&folder);
        // Another window has installed the new build, and it has drawn its first frame.
        fs::write(&install.unit, NEW_BYTES).unwrap();
        for listed in [NEW, NEW - 1] {
            let host = Fake::new(list(listed, NEW_BYTES, "linux"));
            assert_eq!(run(&install, &host), Outcome::Restart);
            assert_eq!(host.calls.get(), 1, "nothing is downloaded");
            assert_eq!(read(&install.unit), "new program");
        }
    }

    #[test]
    fn an_old_copy_that_still_runs_does_not_stop_the_next_update() {
        let folder = Folder::new("old-in-use");
        let install = installed(&folder);
        let old = beside(&install, ".old");
        fs::write(&old, b"older program").unwrap();
        let mut host = Fake::newer();
        host.locked = Some(old.clone());
        assert_eq!(run(&install, &host), Outcome::Updated);
        assert_eq!(read(&old), "old program");
        let aside = beside(&install, ".old-1");
        assert_eq!(read(&aside), "older program");
        frame_drawn(&install, Some(NEW), &host);
        assert!(!aside.exists(), "a later frame removes it");
    }

    #[test]
    fn a_check_that_did_not_finish_is_due_again_after_an_hour() {
        let folder = Folder::new("retry");
        let install = installed(&folder);
        let mut host = Fake::newer();
        host.cut_short = true;
        assert!(matches!(run(&install, &host), Outcome::Failed(_)));
        assert!(!check_due(&install, Some(OLD), NOW + RETRY_SECS - 1));
        assert!(check_due(&install, Some(OLD), NOW + RETRY_SECS));
    }

    #[test]
    fn curl_leaves_out_the_settings_file_of_the_user() {
        let command = curl(MANIFEST_URL, 10);
        assert_eq!(command.get_args().next(), Some(OsStr::new("--disable")), "curl takes it only as the first one");
    }

    /// An installed bundle of macOS with the old program.
    fn installed_bundle(folder: &Folder) -> Install {
        let bundle = folder.0.join("Argos.app");
        write_bundle(&bundle, b"old program");
        let install = Install::on("macos", bundle.join(IN_BUNDLE), &folder.0.join("settings").join("autosave.json"));
        assert_eq!(install.unit, bundle, "the whole bundle is replaced");
        install
    }

    #[test]
    fn a_bundle_is_replaced_and_put_back_as_a_whole() {
        for exchanges in [true, false] {
            let folder = Folder::new(&format!("bundle-{exchanges}"));
            let install = installed_bundle(&folder);
            let mut host = Fake::new(list(NEW, NEW_BYTES, "macos"));
            host.exchanges = exchanges;
            assert_eq!(update(&install, Some(OLD), "macos", &host, NOW), Outcome::Updated);
            assert_eq!(read(&install.exe), "new program");
            assert_eq!(read(&beside(&install, ".old").join(IN_BUNDLE)), "old program");
            assert!(!beside(&install, ".new").exists());
            assert!(!beside(&install, ".download.unpack").exists());
            let log = host.log.borrow().join(", ");
            assert!(log.contains("/usr/bin/codesign Argos0.app, rename to Argos.app.new, flush argos-app"), "{log}");

            assert!(!failed_start(&install, NEW, &host));
            assert!(!failed_start(&install, NEW, &host));
            assert!(failed_start(&install, NEW, &host));
            assert_eq!(read(&install.exe), "old program");
        }
    }

    #[test]
    fn a_program_for_windows_comes_out_of_its_zip() {
        for (programs, outcome) in [(0, None), (1, Some(Outcome::Updated)), (2, None)] {
            let folder = Folder::new(&format!("zip-{programs}"));
            let install = installed(&folder);
            // The bytes of the zip itself are no program: the test fails when they are put in place.
            let mut host = Fake::new(list(NEW, b"zip", "windows").replace("argos-app\n", "Argos-windows.zip\n"));
            (host.package, host.bundles) = (b"zip".to_vec(), programs);
            let got = update(&install, Some(OLD), "windows", &host, NOW);
            assert!(outcome.as_ref().map_or(matches!(got, Outcome::Failed(_)), |o| *o == got), "{programs}: {got:?}");
            assert_eq!(read(&install.exe), if programs == 1 { "new program" } else { "old program" });
            assert!(!beside(&install, ".new").exists());
            assert!(!beside(&install, ".download.unpack").exists());
        }
    }

    #[test]
    fn a_mac_with_an_intel_chip_has_its_own_lines() {
        let folder = Folder::new("intel");
        let install = installed_bundle(&folder);
        let host = Fake::new(list(NEW, NEW_BYTES, "macos"));
        assert_eq!(update(&install, Some(OLD), "macos-intel", &host, NOW), Outcome::NoPackage);
        let host = Fake::new(list(NEW, NEW_BYTES, "macos-intel"));
        assert_eq!(update(&install, Some(OLD), "macos-intel", &host, NOW), Outcome::Updated);
        assert_eq!(read(&install.exe), "new program");
        assert_eq!(unit_of(&install.exe, "macos-intel"), install.unit);
    }

    #[test]
    fn a_bundle_that_is_not_signed_or_not_alone_changes_nothing() {
        for (bundles, signed) in [(1, false), (0, true), (2, true)] {
            let folder = Folder::new(&format!("bad-bundle-{bundles}"));
            let install = installed_bundle(&folder);
            let mut host = Fake::new(list(NEW, NEW_BYTES, "macos"));
            (host.bundles, host.signed) = (bundles, signed);
            assert!(matches!(update(&install, Some(OLD), "macos", &host, NOW), Outcome::Failed(_)));
            assert_eq!(read(&install.exe), "old program");
            assert!(!beside(&install, ".new").exists());
            assert!(!beside(&install, ".download.unpack").exists());
        }
    }

    #[test]
    fn a_folder_that_cannot_be_written_changes_nothing() {
        let folder = Folder::new("unwritable");
        let exe = folder.0.join("missing").join("argos-app");
        let install = Install::at(exe, &folder.0.join("settings").join("autosave.json"));
        let host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::NotWritable);
        assert_eq!(host.calls.get(), 0, "nothing is read from the network");

        // A writable folder that macOS runs from (a quarantine copy): only the name of the folder refuses it.
        let quarantine = folder.0.join("AppTranslocation");
        fs::create_dir_all(&quarantine).unwrap();
        let exe = quarantine.join("argos-app");
        fs::write(&exe, b"old program").unwrap();
        let translocated = Install::at(exe, &folder.0.join("settings").join("autosave.json"));
        assert_eq!(update(&translocated, Some(OLD), "linux", &host, NOW), Outcome::NotWritable);
        assert_eq!(host.calls.get(), 0, "nothing is read from the network");
        assert!(unit_is_old(&translocated));
    }

    #[test]
    fn a_frame_ends_the_trial_even_when_the_old_copy_cannot_be_removed() {
        let folder = Folder::new("locked-old");
        let install = installed(&folder);
        let mut host = Fake::newer();
        assert_eq!(run(&install, &host), Outcome::Updated);
        let old = with_suffix(&install.unit, ".old");
        // Windows: an old window still runs the old copy, so it cannot be removed.
        host.locked = Some(old.clone());
        frame_drawn(&install, Some(NEW), &host);
        assert_eq!(trial_of(&install), None);
        assert_eq!(read(&old), "old program", "the copy is still there");
        for _ in 0..3 {
            assert!(!failed_start(&install, NEW, &host));
        }
        assert!(State::load(&install.state).bad.is_empty(), "a good version is not marked bad");
        assert_eq!(read(&install.unit), "new program");
    }

    #[test]
    fn a_trial_of_an_older_build_does_not_block_a_new_update() {
        let folder = Folder::new("stale-trial");
        let install = installed(&folder);
        save_trial(&install, &install.unit, OLD - 1, 1);
        let host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::Updated);
        assert_eq!(read(&install.unit), "new program");

        // The new version is on the disk and waits for its first start: a still newer one has to wait for that.
        let host = Fake::new(list(NEW + 1, NEW_BYTES, "linux"));
        assert_eq!(run(&install, &host), Outcome::Restart);
        assert_eq!(trial_of(&install), Some((NEW, 0)));

        // The user puts the old program back by hand: the trial says nothing about it.
        fs::write(&install.unit, b"old program").unwrap();
        assert_eq!(run(&install, &Fake::newer()), Outcome::Updated);
    }

    #[test]
    fn a_second_update_at_the_same_time_is_refused() {
        let folder = Folder::new("busy");
        let install = installed(&folder);
        let _held = lock(&install.lock).unwrap().expect("the first lock is free");
        let host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::Busy);
        assert_eq!(host.calls.get(), 0);
        assert!(unit_is_old(&install));
    }

    #[test]
    fn two_starts_without_a_frame_bring_the_old_program_back_and_skip_the_new_build() {
        let folder = Folder::new("trial");
        let install = installed(&folder);
        let host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::Updated);

        assert!(!failed_start(&install, NEW, &host), "first start");
        assert!(!failed_start(&install, NEW, &host), "second start, no frame");
        assert!(failed_start(&install, NEW, &host), "the start after two without a frame");
        assert!(unit_is_old(&install));
        assert_eq!(read(&with_suffix(&install.unit, ".failed-202612260000")), "new program");
        let state = State::load(&install.state);
        assert!(state.trials.is_empty());
        assert_eq!(state.bad, vec![NEW]);

        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::Skipped, "the build is skipped");
        frame_drawn(&install, Some(OLD), &host);
        assert!(!with_suffix(&install.unit, ".failed-202612260000").exists(), "the failed copy is cleaned up");
    }

    #[test]
    fn a_start_without_a_trial_opens_the_window() {
        let folder = Folder::new("plain-start");
        let install = installed(&folder);
        let host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        assert!(matches!(at_start(&install, Some(OLD), &host), Start::Continue(None)));
        assert!(matches!(at_start(&install, None, &host), Start::Continue(None)));
        assert_eq!(trial_of(&install), None);
    }

    #[test]
    fn a_source_build_does_nothing() {
        let folder = Folder::new("source");
        let install = installed(&folder);
        let host = Fake::new(list(NEW, NEW_BYTES, "linux"));
        assert_eq!(update(&install, None, "linux", &host, NOW), Outcome::BuiltFromSource);
        assert_eq!(host.calls.get(), 0, "no network");
        assert!(unit_is_old(&install));
        assert!(!install.state.exists(), "no state is written");
    }

    #[test]
    fn the_check_at_start_is_due_a_day_after_the_last_one() {
        let folder = Folder::new("due");
        let install = installed(&folder);
        assert!(check_due(&install, Some(OLD), NOW), "never checked");
        assert!(!check_due(&install, None, NOW), "a source build never checks");
        let host = Fake::new(list(OLD, NEW_BYTES, "linux"));
        assert_eq!(update(&install, Some(OLD), "linux", &host, NOW), Outcome::UpToDate);
        assert!(!check_due(&install, Some(OLD), NOW + DAY_SECS - 1));
        assert!(check_due(&install, Some(OLD), NOW + DAY_SECS));
        assert!(check_due(&install, Some(OLD), NOW - 5), "the clock went back");
        set_check_at_start(&install, false).unwrap();
        assert!(!install.check_at_start());
        assert!(!check_due(&install, Some(OLD), NOW + DAY_SECS));
    }

    #[test]
    fn the_version_line_names_the_build() {
        assert_eq!(version_text(Some(NEW)), format!("argos {} build {NEW}", env!("CARGO_PKG_VERSION")));
        assert_eq!(build_in_version(&version_text(Some(NEW))), Some(NEW));
        assert_eq!(build_in_version(&version_text(None)), None);
        assert_eq!(build_in_version("argos 0.1.0 build 0"), None);
        assert_eq!(build_in_version("argos 0.1.0 build"), None);
    }

    #[test]
    fn every_outcome_has_a_message() {
        for o in [
            Outcome::Off,
            Outcome::BuiltFromSource,
            Outcome::UpToDate,
            Outcome::Updated,
            Outcome::Restart,
            Outcome::Skipped,
            Outcome::NoPackage,
            Outcome::NotWritable,
            Outcome::Busy,
            Outcome::Offline("no route".into()),
            Outcome::Failed("disk full".into()),
            Outcome::Stranded("a.old".into(), "a".into()),
        ] {
            let (title, text) = o.message();
            assert!(!title.is_empty() && !text.is_empty());
        }
        let (_, text) = Outcome::Failed("disk full".into()).message();
        assert!(text.contains("disk full") && !text.contains("online"), "{text}");
    }
}

# ADR 0015: Installer that builds from source, and a launcher that keeps it up to date

Status: accepted (2026-12-01). The Linux build of the install and update path was tested end to end; the
Windows and macOS paths have not been run on those systems yet.

## Context

Using Argos meant installing Rust, opening a terminal in a clone and running `cargo run --release -p
argos-app` each time. The people who should use it are lab members, not Rust developers. The owner pushes
to `main` almost every day and wants every user to get those pushes.

Constraints from the repository:

- The repository is private. A download from it needs the user's GitHub sign-in. Git does this well (Git
  Credential Manager on Windows, the keychain on macOS); release assets and raw files need a token.
- GitHub Actions minutes are limited (`ci.yml` already avoids Windows runners). macOS minutes count ten
  times. A release build for macOS and Windows on every push would use most of the monthly allowance.
- `argos-app` needs the Windows SDK resource compiler (`crates/app/build.rs`) and, on macOS, the Command
  Line Tools. The Linux desktop app came later (T740, 2026-12-22).
- The app keeps its own data in `%LOCALAPPDATA%\Argos`, `~/Library/Application Support/Argos` and
  `~/.local/share/argos` (`crates/io/src/recovery.rs`). Uninstalling must not touch them.

## Decision

1. **Build on the user's computer from a managed clone.** `installer/install.ps1` (Windows PowerShell 5.1)
   and `installer/install.sh` (macOS and Linux, bash 3.2) install the missing tools after asking, keep a
   shallow clone in an install folder of their own, build the four binaries in release mode and install
   them with Start menu, Applications or menu entries. Every push reaches every installed copy, with no
   release and no Actions minutes. Git's own credential handling covers the private repository.
2. **Updates run the newest installer.** Any copy of a script runs stage 1 only: lock, fetch, check out.
   Stage 2 (build, install, shortcuts) always runs from the fresh checkout. A push can therefore change
   how Argos is built or installed, and installed copies follow it. The contract that must stay stable
   for old copies is listed in `installer/README.md`.
3. **A small launcher, `crates/launcher`** (`argos-launcher`, standard library only, plus `windows-sys`
   for one error dialog). Shortcuts start it. It starts a background update when one is due, then runs
   `argos-app`. It is a compiled program, not a script, for two reasons:
   - On Windows it is a GUI-subsystem program, so no console window flashes. It starts PowerShell with
     `CREATE_NO_WINDOW` and below-normal priority. Script launchers either flash a console or depend on
     VBScript, which Windows is retiring.
   - On macOS it is the bundle's executable and `exec`s the app, so the Dock sees one bundled process.
4. **Updates never stop a running Argos.** Programs are replaced by rename: on Windows the running `.exe`
   is moved aside, which Windows allows. The new version is used at the next start. A commit that fails
   to build is skipped until a newer one arrives, and the installed version stays.

## Alternatives considered

- **Prebuilt releases from GitHub Actions.** Installing would be faster, with no 5 GB of build tools.
  But macOS minutes cost ten times as much, so this works only for occasional tagged releases, not daily
  pushes. Downloads from a private repository need a token in every installer, and unsigned downloads
  meet SmartScreen and Gatekeeper warnings that local builds avoid. This remains possible later, for
  example as a `release` channel in `settings.conf` if the repository becomes public.
- **Update checks inside `argos-app`.** The app crate is under heavy parallel development; keeping
  updates out of it avoids conflicts, and a broken app build cannot break the updater. The one thing in
  the app is Help > Check for Updates... (until 2026-12-31; the finished app now updates itself, `crates/app/src/updater.rs`): it runs
  `argos-launcher --update-now` on a thread and shows the outcome, so the update logic stays in the
  launcher and the installer.
- **Scheduled tasks or launch agents for updates.** These would work even when Argos is started some
  other way. But there would be three platform schedulers to maintain, and builds would run when Argos is
  not being used.
- **Following the user's own clone.** Resetting a working copy could destroy local work, so the installer
  owns its clone and resets it freely.

## Consequences

- When a push adds, renames or removes a binary or package that users need, update the lists at the top
  of both scripts (`PACKAGES`/`BINARIES`, `$script:Packages`/`$script:Binaries`) in the same push.
- A push that breaks the release build on a platform only delays updates there. `logs/update.log` and
  `install.* --status` show why.
- Taskbar pins on Windows must be made from the Start menu entry. A pin made from a running window
  starts `argos-app` directly, and the app then gets no update checks. Giving the app an
  AppUserModelID with relaunch properties would fix this, as a change to the app.
- Double-clicking a data file in Finder still does not open it (the app does not handle Apple Events).
  On Windows, `.argos` projects open in Argos.

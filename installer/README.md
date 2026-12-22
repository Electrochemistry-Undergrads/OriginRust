# Sheaf installer and launcher

The installer puts Sheaf on a computer like any other app: a Start menu entry on Windows, an app in
Applications on macOS, and a menu entry on Linux. It also keeps Sheaf up to date. Each time Sheaf starts,
the launcher checks GitHub for new commits. If there are any, it rebuilds Sheaf in the background, and the
next start uses the new version.

Sheaf is built on the user's own computer from the repository, so every push to `main` reaches every
installed copy. No release has to be made, and no GitHub Actions minutes are used.

## Install

You need a GitHub account that can open the repository (it is private), an internet connection and about
5 GB of free disk space. The first install takes 10 to 40 minutes, depending on what the computer is
missing. Later updates take a few minutes and run in the background.

### Windows 10 or 11

1. On the repository page on GitHub, click **Code > Download ZIP**, and unzip it (or `git clone` it).
2. Open the `installer` folder and double-click **`Install Sheaf.cmd`**. If Windows warns about a file
   from the internet, click **More info > Run anyway** or **Run**.
3. The installer lists what it needs (Git, the Visual Studio C++ Build Tools, Rust) and asks once before
   installing them. Windows asks for administrator permission for the Build Tools and for Git. When Git
   asks you to sign in to GitHub, use the account that can open the repository.
4. When it finishes, Sheaf starts. Find it later in the Start menu, or with the **Sheaf** icon on the
   desktop. To keep it on the taskbar, right-click **Sheaf** in the Start menu and choose
   **Pin to taskbar**. Pin that entry, not the window of a running Sheaf: the running window bypasses
   the launcher, so Sheaf started from it is not checked for updates.

From PowerShell, the same install is `powershell -ExecutionPolicy Bypass -File installer\install.ps1`.

### macOS 11 or later

1. Download the repository as a ZIP from GitHub and unzip it (or `git clone` it).
2. Open **Terminal** (Cmd+Space, type Terminal) and run, with the path of the folder you unzipped:

   ```bash
   bash ~/Downloads/OriginRust-main/installer/install.sh
   ```

   Or double-click **`Install Sheaf.command`** in the `installer` folder. If macOS refuses to open it,
   use the Terminal command instead.
3. macOS may ask to install the Command Line Developer Tools: click **Install** and wait. The installer
   then installs Rust and builds Sheaf.
4. Sheaf appears in your `Applications` folder (the one in your home folder). Find it with Spotlight
   (Cmd+Space, type Sheaf) or Launchpad, and drag it to the Dock to keep it there.

Signing in to GitHub on macOS: Git asks for a user name and a password. The password is a
[personal access token](https://github.com/settings/personal-access-tokens/new) with read access to the
repository's contents, not your GitHub password. macOS remembers it in the keychain. If you have the
GitHub CLI (`gh auth login`) or Git Credential Manager installed, Git uses them instead.

### Linux

```bash
bash OriginRust/installer/install.sh
```

The command-line program (`sheaf`) and the MCP server (`sheaf-mcp`) are installed, and the desktop app
with a menu entry when it builds. The app works on X11 and Wayland, checked in virtual sessions; nobody has
used it on a GNOME or KDE desktop yet (task T740). If the
app does not build, the installer installs the other programs and says so. You need `git`, `curl`, a C compiler and `pkg-config`
(`sudo apt install git curl build-essential pkg-config` on Debian and Ubuntu); the installer tells you
what is missing.

The app uses the file window of your desktop: `xdg-desktop-portal` with the backend of the desktop (GNOME and KDE
install them), or `zenity`. Printing uses the `lp` command of CUPS (`cups-client` on Debian and Ubuntu).

## Use

| | Windows | macOS | Linux |
|---|---|---|---|
| Start Sheaf | Start menu or desktop: **Sheaf** | Applications: **Sheaf** | Menu: **Sheaf** |
| Update now | Help > **Check for Updates...** in Sheaf, or Start menu: **Update Sheaf** | `"$HOME/Library/Application Support/Sheaf/Installation/install.sh" --update` | `~/.local/share/sheaf/installation/install.sh --update` |
| Uninstall | Settings > Apps > **Sheaf** | `... install.sh --uninstall` | `... install.sh --uninstall` |
| Command line | `sheaf`, `sheaf-mcp` (on `PATH`) | `~/.local/bin/sheaf`, `~/.local/bin/sheaf-mcp` | the same |

Running the installer again repairs the installation and updates it.

**Updates.** When Sheaf starts and the last check is more than an hour old, the launcher starts a check
in the background at low priority. If the branch has new commits, it rebuilds and replaces the installed
programs, which is safe while Sheaf is open, and shows a notification. Restart Sheaf to use the new
version. A commit that does not build is skipped until a newer commit arrives, and Sheaf keeps the
version it had. **Help > Check for Updates...** in the app does the same check at once and tells you
what happened (up to date, updated, did not build, or could not run); it runs `sheaf-launcher --update-now`
(exit codes 0, 10, 11, 12, 13, 14, see `crates/launcher`). What happened is in `logs/update.log` in the install folder; `install.sh --status`
or `install.ps1 -Status` shows a summary.

**Settings.** `settings.conf` in the install folder:

```ini
# Check for updates when Sheaf starts: on or off.
auto_update = on
# Hours between update checks; 0 checks at every start.
check_hours = 1
# The branch of the repository to follow.
branch = main
```

`--branch NAME` and `--auto-update on|off` (Windows: `-Branch NAME`, `-AutoUpdate on|off`) change them
from the command line.

**Use with AI assistants.** The installed MCP server has a fixed path, so it survives updates:

```bash
# Windows (sheaf-mcp is on PATH)
claude mcp add sheaf -- sheaf-mcp --root C:\path\to\my\data
# macOS
claude mcp add sheaf -- ~/Applications/Sheaf.app/Contents/MacOS/sheaf-mcp --root /path/to/my/data
```

**Uninstalling** removes the programs, shortcuts, the downloaded source and its build files. It keeps
Sheaf's own settings and recovery files, your projects and data, and the tools the installer added (Git,
Rust, the Build Tools), which you can remove separately.

## How it works (for maintainers)

### Pieces

| File | Role |
|---|---|
| `installer/install.ps1` | Windows installer, updater and uninstaller (Windows PowerShell 5.1). |
| `installer/Install Sheaf.cmd` | Double-click wrapper for `install.ps1`. |
| `installer/install.sh` | macOS and Linux installer, updater and uninstaller (bash 3.2). |
| `installer/Install Sheaf.command` | macOS double-click wrapper for `install.sh`. |
| `crates/launcher` | `sheaf-launcher`: starts `sheaf-app` and, when due, the background update. |
| `installer/tests/smoke.sh` | End-to-end test of `install.sh` and the launcher in a temporary folder. |

### Folders

| | Windows | macOS | Linux |
|---|---|---|---|
| Install folder (`HOME` below) | `%LOCALAPPDATA%\Programs\Sheaf` | `~/Library/Application Support/Sheaf/Installation` | `${XDG_DATA_HOME:-~/.local/share}/sheaf/installation` |
| Programs | `HOME\bin` | `~/Applications/Sheaf.app/Contents/MacOS` | `HOME/bin` |

The environment variable `SHEAF_HOME` (or `--home DIR`, `-InstallDir DIR`) chooses another install
folder, and on macOS `SHEAF_APP_DIR` another folder for `Sheaf.app`; both are for testing. Without them,
a script that sits in an install folder (next to `state/` and `source/`, as `HOME/install.*` does) uses
that folder, so the launcher's background updates of such an installation stay in it. The install
folder is not the app's own data folder (`%LOCALAPPDATA%\Sheaf`, `~/Library/Application Support/Sheaf`,
`~/.local/share/sheaf`, which hold the recovery files), so uninstalling never touches the user's data.

Inside `HOME`:

| Path | Contents |
|---|---|
| `source/` | Shallow clone of the repository, owned by the installer (it is reset to the branch on every update; never edit it). `source/target/` is the build cache that keeps updates fast. |
| `install.sh` or `install.ps1` | A copy of the newest installer script. The launcher, the Update shortcut and Uninstall run this copy, so they work even if `source/` is damaged. |
| `settings.conf` | User settings (above). Written once with the defaults and then left to the user. |
| `state/installed.txt` | `key=value` lines: `commit`, `branch`, `version`, `date` (UTC, ISO 8601) and `subject` of the installed build. |
| `state/last-check` | Touched when a check starts; the launcher reads its modification time. |
| `state/failed-commit` | The commit whose build failed. Background updates skip it until a newer commit arrives. |
| `state/app-bundle` | macOS: the path of the `Sheaf.app` that was installed. |
| `update.lock/` | Exists while an install or update runs; holds `pid`. Older than 6 hours, or with a dead `pid`, it is stale and removed. |
| `logs/update.log` | Output of background updates, trimmed when it passes 1 MB. |
| `sheaf.ico` (Windows) | Icon for the shortcuts and the Apps list. |

### The launcher

`sheaf-launcher` sits next to `sheaf-app` and is what the shortcuts start. It:

1. finds `HOME`: `SHEAF_HOME` if set; else the parent of its own folder if that holds `source/` (the
   Windows and Linux layout); else the platform default;
2. starts a background update if all of these hold: `auto_update` is on in `settings.conf`;
   `HOME/install.sh` (or `.ps1`) exists; `state/last-check` is missing or older than `check_hours`; and
   `SHEAF_NO_UPDATE_CHECK` is not set. It does not look at `update.lock`: a running update touched
   `last-check` when it started, and only the installer can tell that a lock's process has died (after a
   crash or a restart), so it decides. The update runs as
   `install.ps1 -Update -Background` through `powershell.exe` with no window and below-normal priority on
   Windows, and as `nice -n 10 bash install.sh --update --background` in its own process group on macOS
   and Linux;
3. runs `sheaf-app` with all of its own arguments. On macOS and Linux it replaces itself with the app
   (`exec`), so macOS sees the bundle's own process and the Dock shows one Sheaf. On Windows it starts the
   app and exits. It is built for the Windows GUI subsystem, so no console window opens.

If `sheaf-app` is missing, it shows an error dialog. It has no options of its own.

### Installer flags

| `install.sh` | `install.ps1` | Meaning |
|---|---|---|
| (none) | (none) | Install, or update and repair; asks before installing prerequisites; starts Sheaf at the end. |
| `--update` | `-Update` | Fetch and, if there is a new commit (or `--force`), rebuild and reinstall. Does not start Sheaf. |
| `--background` | `-Background` | With `--update`: no questions, output to `logs/update.log`, notification when an update was installed. Installs no prerequisites, except `rustup update` when Rust is older than the workspace's `rust-version`. Exits quietly if another update holds the lock. |
| `--uninstall` | `-Uninstall` | Remove the installation (see above). |
| `--status` | `-Status` | Print the installed commit, folders, settings, last check and the end of the log. |
| `--branch NAME` | `-Branch NAME` | Follow another branch (saved in `settings.conf`). |
| `--repo URL` | `-Repo URL` | Clone from another URL (saved as the clone's `origin`). |
| `--auto-update on\|off` | `-AutoUpdate on\|off` | Save the setting. Given alone, with Sheaf installed, it only saves. |
| `--force` | `-Force` | Rebuild even when the installed commit is current. |
| `--yes` | `-Yes` | Install missing prerequisites without asking. |
| `--no-launch` | `-NoLaunch` | Do not start Sheaf at the end. |
| `--no-path` | `-NoPath` | Do not put `sheaf` and `sheaf-mcp` on `PATH`. |
| | `-NoDesktopShortcut` | Do not create the desktop shortcut. |
| | `-PauseAtEnd` | Wait for Enter before closing (used by the shortcuts and the Apps list). |
| `--home DIR` | `-InstallDir DIR` | Install folder. |
| `--stage2` | `-Stage2` | Internal, see below. |

### Two stages: updates run the newest installer

Any copy of the script (from a ZIP, `HOME`, or an old clone) runs **stage 1**: take the lock, touch
`state/last-check`, make sure Git is there, clone `source/` (`git clone --depth 1 --branch BRANCH`) or
fetch the branch (`git fetch --depth 1 origin BRANCH`), and move `source/` to it
(`git checkout --force -B BRANCH FETCH_HEAD`, then `git clean -fdq`, which leaves the ignored `target/`
alone). In background mode it stops here when the commit is already installed or is the known failing
one. Otherwise it runs **stage 2** from the fresh checkout, `source/installer/install.* --stage2` with the
same options, and releases the lock when it returns.

Stage 2 is therefore always the newest script. It checks the build tools, builds when needed, replaces
the programs, sets up shortcuts and other integration (every time, so a later push can add some), copies
itself to `HOME`, and writes `state/installed.txt`.

**Keep these stable**, because old copies of stage 1 and old launchers stay in the field:

- the `--stage2` / `-Stage2` handover with the options in the table above (new options are fine; a new
  stage 2 must accept every option an old stage 1 may pass);
- the launcher's call (`--update --background`, `-Update -Background`, with no install folder: the
  script finds it from its own location) and the files it reads (`settings.conf` keys `auto_update` and
  `check_hours`, `state/last-check`, `HOME/install.*`);
- the folder layout and file names above.

### Build and install

Stage 2 builds `cargo build --release -p sheaf-app -p sheaf-cli -p sheaf-mcp -p sheaf-launcher` with
`CARGO_TARGET_DIR=HOME/source/target`, then copies `sheaf-app`, `sheaf`, `sheaf-mcp` and
`sheaf-launcher` to the programs folder. On Linux the desktop app is built in a separate step and is
optional: when it does not build, the other programs are still installed. When a push adds or renames a binary or package, update the lists in both
scripts.

Replacing programs that are running: on Windows a running `.exe` cannot be overwritten or deleted but can
be renamed, so each file is copied to `NAME.new`, the old file is renamed to `NAME.old-N`, and `NAME.new`
takes its place; leftover `*.old-*` files are deleted at the next install. On macOS and Linux a
`rename` over the old file is atomic and the running process keeps the old file. On macOS the files are
replaced inside the existing bundle (so the Dock keeps its reference), `Info.plist` and the icon are
rewritten, and the bundle is signed again ad hoc.

Background Git never prompts: `GIT_TERMINAL_PROMPT=0`, `GCM_INTERACTIVE=never` and
`GIT_SSH_COMMAND="ssh -o BatchMode=yes"`. A fetch that needs a new sign-in fails and is logged; the
**Update Sheaf** shortcut or `install.sh --update` signs in again.

### Testing a change to the installer

On macOS or Linux, `bash installer/tests/smoke.sh` installs this checkout (uncommitted changes
included) into a temporary home folder and checks the installed files, the launcher, a background
update, a commit that does not build, the lock, turning updates off and uninstalling. The first build
takes as long as a real install. It never touches the real installation.

To try things by hand, install a test copy from a local commit:

```bash
SHEAF_HOME=/tmp/sheaf-test SHEAF_APP_DIR=/tmp/sheaf-test/apps \
  bash installer/install.sh --repo "$PWD" --branch "$(git branch --show-current)" --no-launch --no-path --yes
```

Commit something, then `--update` with the same variables picks it up. On Windows use
`-InstallDir $env:TEMP\sheaf-test -Repo $PWD -NoDesktopShortcut -NoPath -NoLaunch`; that still writes
the Start menu shortcuts, the Apps entry and the `.sheaf` association for the test copy, so run
`-Uninstall` with the same `-InstallDir` afterwards.

# Autosave, recovery, backups and unsaved copies (T28, T787)

## 1. Purpose

An unsaved or modified project is written every few minutes to a recovery file that is not the
user's own file. After a crash (or a power cut, or a kill) the next start offers to open what was
recovered. A normal save never reads or depends on the recovery file, and a clean exit removes it.
The mechanism is in `crates/io/src/recovery.rs` (files, locks, settings) and, for the timer and the
dialogs, in `crates/app`.

Two more safety nets (T787) are in section 8: the version on disk is kept before a save replaces it, and a
project the user chose not to save is kept for a week.

## 2. Origin facts (not measured)

Nothing here was measured. OriginLab's help states (paraphrased; pages
[Opening, Closing and Backing Up the Origin Project File](https://docs.originlab.com/origin-help/opj-open-close-backup/),
[The (Options) Open/Close Tab](https://docs.originlab.com/origin-help/options-dialog-openclose-tab/),
[Is there an auto save feature for projects?](https://docs.originlab.com/quick-help/autosave-project/) and
the system variables `@USM`, `@USKT`, `@ASKH`, `@PBO`):

| Feature | Origin's default | What it does |
|---|---|---|
| Backup project before saving | on | the file as it was at the last save is copied to the Project Backup folder under the project's name; one backup per name, also for projects of one name in two folders; never cleaned up |
| Autosave project every xx minute(s) | on, 12 minutes | a modified project, named or not, is written to a temporary file in the Autosave folder; a normal save and exit deletes it; after a crash it is kept 12 hours (`@ASKH`) |
| Autosave Unsaved Project | on | when the user answers No to saving, the project is written to the Unsaved folder as `UNTITLED` or under its own name, if it is smaller than 20 MB (`@USM`); one file per name, the last one stays; kept 7 days (`@USKT`); deleted when that project is saved |

The three folders open from Help > Open Folder (Autosave, Project Backup, Unsaved Projects) and are listed on the
System Path tab of Options. The folders for backups and unsaved projects came with Origin 2018; before that there was one
`BACKUP` file in the User Files Folder. The help contradicts itself on backups in two points:

- **Age.** The System Path page says they are kept 7 days; the first two pages above both say they are not cleaned up by
  themselves. Argos never removes them.
- **File name.** The first page above says `projectName.opj(u)`; the
  [FAQ on damaged files](https://docs.originlab.com/quick-help/recover-damaged-opj/) says a backup is named like
  `MyProject-1234567.opju`. Argos uses the project's own file name.

Not measured: what Origin offers at the start after a crash, the name of a backup file, whether a backup of an earlier day is
kept beside the newest one (the Open/Close page says a later save "on the same day" replaces it, the other pages speak of one
file per name; Argos keeps one per name), and the exact texts of the menu entries (the help writes both "Project Backup" and
"Project Backup Folder").

## 3. Settings and folders

| Choice | Value |
|---|---|
| Autosave | on, as Origin documents |
| Interval | 12 minutes, as Origin documents (10 before T787; a settings file that names a number keeps it). Settable from 1 to 120, Argos's choice (a value outside is brought into the range) |
| Age limit | recovery files older than 30 days are dropped at start-up. Argos's choice: Origin's 12 hours is shorter, and the work of a crash before a weekend would be gone |
| Format | always the native `.argos` project, never `.opj`: a recovery must store everything, including what the `.opj` writer cannot (`project-file-format.md`, ADR 0008) |
| Place | a folder of Argos's own, never beside the user's project and never the user's file itself |

### 3.1 Folders (from environment variables only)

| System | Recovery folder | Settings file |
|---|---|---|
| Windows | `%LOCALAPPDATA%\Argos\Recovery` | `%APPDATA%\Argos\autosave.json` |
| macOS | `$HOME/Library/Application Support/Argos/Recovery` | `$HOME/Library/Application Support/Argos/autosave.json` |
| Other Unix | `$XDG_DATA_HOME/argos/recovery`, else `$HOME/.local/share/argos/recovery` | `$XDG_CONFIG_HOME/argos/autosave.json`, else `$HOME/.config/argos/autosave.json` |

An XDG variable counts only when it is set to an absolute path. When the variables are missing there
is no folder, and the app runs without recovery. The command line of the app has `--recovery-dir DIR`
to use another folder and `--no-recovery` for none (tests and scripts).

The backups and the unsaved copies (section 8) go to `Backup` and `Unsaved` beside the recovery folder (`backup` and
`unsaved` on other Unix systems); with `--recovery-dir DIR` they are inside `DIR`, and `--no-recovery` keeps neither.

The settings file is `{"enabled": true, "minutes": 12, "backup": true, "unsaved": true}`. A missing or damaged file gives the
defaults; a missing key keeps its default.

### 3.2 Files of one running instance

Each running app instance has a session id `<pid>-<unix seconds>-<n>` (`n` counts the sessions of
one process, so two sessions in one process never share an id). It owns, in the recovery folder:

| File | Content |
|---|---|
| `<id>.lock` | An empty file that the instance holds under an exclusive operating system file lock for as long as it runs. |
| `<id>.argos` | The project as of the last autosave, written to a temporary file (`.<name>.<pid>.tmp`) and renamed, so a crash never leaves half a project. |
| `<id>.json` | The sidecar, written after the project file. |

The sidecar has `original` (the path the project was opened from or last saved to, or `null` for a
project never saved), `saved_at` (seconds since 1970), `argos_version` (the version that wrote it)
and `pid` (for the user's information only). A missing or damaged sidecar does not hide a recovery:
it is listed without those facts (the dialog then says "Untitled" and uses the file's time).

### 3.3 Why a lock, not a process id

Process ids are reused, so "is process 4711 running" can be answered yes for a program that is not
Argos, and a recovery would then never be offered. The operating system releases a file lock when
its process ends, however it ends, and never confuses two processes. A recovery belongs to a gone
instance when its lock file is missing or can be locked. A lock that cannot be opened or tested
counts as held: files of a possibly live instance are never listed, discarded or pruned. A live
instance's own files are never offered to itself.

### 3.4 What touches which file

- `Session::save` writes the project and sidecar. `Session::clear` removes them (the project has
  become clean) and the session goes on. `Session::finish` (clean exit) removes the project, the
  sidecar and the lock.
- Dropping a `Session` without `finish` only releases the lock and keeps the files, so a panic, which
  unwinds, leaves the recovery behind as a crash does.
- Only regular files in the recovery folder are listed, deleted or opened. A link is never followed
  and never written through; a folder or a name that is not exactly `<id>.argos` with an id of three runs of digits
  (`<pid>-<unix seconds>-<n>`) is ignored, so a user's own `thesis.argos` or `config.json` in a
  mis-set recovery folder is never listed, offered or deleted; so are temporary files that do not
  have the shape `.<id>.argos.<pid>.tmp` or `.<id>.json.<pid>.tmp`.
- `prune(dir, max_age, now)` discards the recoveries of gone instances whose project file is older
  than `max_age`, and removes leftovers older than that (a lock or sidecar without a project file,
  a temporary file). The age is the project file's modification time. Files of live instances are
  never pruned, nor is a file Argos is started with.

## 4. Start-up dialog (built by the app part)

At start-up, when the app has a recovery folder: prune (30 days), list the orphans, start the
instance's own session (if that fails, say so in the Messages log and run without autosave). If
orphans exist, a modal dialog names the newest one (the original's file name, or "Untitled", and the
time it was saved) and says how many there are when there are several. Buttons:

- **Recover** opens the recovered project as a new, modified document that has no file name, so
  Save asks for one (the original's name and folder are suggested). If the current document is
  modified, the usual question about unsaved changes comes first. The recovered project is written
  to this instance's own recovery first, and only then is the orphan discarded, so the work is never
  held by nothing.
- **Discard** removes the newest recovery; if there are more, the next one is offered. After
  **Recover** the others are kept and offered at the next start (the Messages log says how many).
- **Later** keeps all of them; they are offered again at the next start.

With several orphans the buttons act on the newest. The dialog waits while the question about
unsaved changes is open. A recovery that cannot be read says so in the
Messages log and stays in the folder.

## 5. Timer (built by the app part)

While a session exists, autosave is on, the document is modified and its revision differs from the
last autosaved revision, the project is written when the interval has passed since the later of the
last autosave and the moment the project first became modified. The write works on a snapshot (a
clone with the current window places), takes no undo step and does not change the modified flag, and
runs on a worker thread, one write at a time, so a large project does not freeze the window. An
error is written once to the Messages log, not on every tick. The app asks for a repaint when the
interval will have passed, so the timer fires while the app is idle.

When the document becomes clean (a normal save, New, Open, or undo/redo back to the saved
content checkpoint), the recovery files are cleared once any write in flight has finished (the window does not wait for it:
the clear is retried while the worker is pending, and after a failed removal too). A clean exit joins the worker and
calls `finish`; quitting after choosing to discard the changes is a clean exit too. If the program
is ended while changes are unsaved and nobody was asked (for example by the system), the changes are
written one last time and the session is dropped without `finish`, so the next start offers them.

The interval and the switch are in Tools > Autosave... and in Tools > Options > Open/Close (OK applies at once and
writes the settings file). The command line has `--show autosave`, `--show options` and
`--show options:locations` to open these windows for a screenshot. A recovered
project that came from an Origin `.opj` file keeps its `.bak` copy when it is saved over that file.

## 6. Tests that guard it

`crates/io/src/recovery/tests.rs`:

- the folders for each system and the XDG rules; settings defaults, round trip, missing, damaged and
  partial files, and the clamp to 1 to 120 minutes;
- project and sidecar round trip (the loaded project equals the saved one); never `.opj`; a later
  save replaces the earlier one; saving from a worker thread;
- two live sessions in one folder do not see each other, and cannot be discarded or pruned; an
  abandoned session is listed; a dropped session and a panic keep their files;
- a project file with no lock file is listed; a damaged project file is listed, fails to load
  cleanly and can be discarded; a damaged or missing sidecar still lists the recovery; newest first;
  temporary files, unrelated files (also ones named like a project or a sidecar, which prune keeps),
  folders and links are ignored (links are never followed);
- discard, clear and finish remove exactly the right files; prune drops old orphans and keeps young
  and live ones, and removes old leftovers.

`crates/app/src/app/ui_tests/autosave.rs` (app part): a modified project produces a recovery file
after the interval with an injected clock and not before; a clean exit removes it; a normal save
clears it; a planted orphan shows the dialog at start-up; Recover loads its data, leaves the
document modified and discards the orphan only after the instance's own copy exists; Discard removes
it; Later keeps it; autosave off writes nothing; tests never use the user's real folders.


## 7. Saved content checkpoints (T28 follow-up)

`Document` tracks a content-state identity separately from its redraw revision. Successful edits
receive fresh identities; undo and redo restore the identity of their snapshots. A successful normal
save records the current identity. Returning to that identity clears the modified flag, so the title,
close prompt and recovery cleanup agree. Redoing an unsaved change marks it modified again.

View-only adjustments still update the redraw revision without changing the content identity.
No-op and failed edits do not create a new identity. Saving establishes a boundary for merged edits,
so a later preview or drag cannot erase the saved checkpoint. Discarded redo branches and truncated
history never reuse an old identity. A recovered project explicitly has no saved checkpoint until it
is saved, even if the user edits it and undoes that edit.

A cleanup that is waiting for an autosave worker schedules another repaint rather than relying on
new input. A late worker therefore cannot leave a recovery copy behind after undo restores the saved
state. The app keeps the disk write off the UI thread.

## 8. Backups and unsaved copies (T787)

The files are in `crates/io/src/safety_copies.rs`, the window part in `crates/app/src/app/safety_nets.rs`. Both nets are on by
default, as in Origin, and are switched in Tools > Options > Open/Close. They do not depend on the autosave switch.

### 8.1 Project Backup

- Before Save, Save As or Save Project without Data writes over a project file, the version on disk is copied, byte for
  byte, to the backup folder under the same file name. An older backup of that name is replaced.
- An `.opj` takes its companion `.opj.argos` along. The file dates come along too, so the rule of ADR 0008 (a companion older
  than its `.opj` is not used) gives the same answer in the backup folder. When there is no companion any more, the one of the
  older backup is removed, if Argos wrote it.
- All copies are complete before the first one replaces an older backup. A link in the backup folder is replaced, never
  written through. The copy is not readable for anyone who may not read the project.
- A backup that fails is a warning in the Messages Log. The save goes on.
- A project opened from a backup and saved over the file it came from does not replace that backup: the save may fail, and
  then the backup is the only good version. The version on disk is copied beside it as `<name> (2)` (or the next free number;
  a second try with the same bytes makes no second copy). The save after that uses the plain name again.
- The `.bak` copy of an Origin file that Argos only partly reads stays as it was: it is made once, beside the file.
- Backups are never removed by Argos. They carry no mark, so a file of the user in the backup folder is replaced as a backup of
  that name would be. File choosers do not start there.

### 8.2 Unsaved Projects

- "Don't save" writes the modified project before New, Open, Open Sample Project, Duplicate Project without Data, Recover or
  Quit replaces it: as `<name>.argos` for a project that has or had a file (an opened Origin project too), else as
  `UNTITLED.argos`. The copy is always in the native format, as the recovery files are.
- One file per name: the last one stays. Three exceptions keep work from being lost:
  - Only a copy (the key `unsaved` below) is ever written over. When a file of the user has that name in the folder, for example
    because the user saved a project there, the copy is called `<name> (2).argos`, or takes the next number. A later copy of
    the same named project replaces the numbered one.
  - When the user is just opening the copy that would be replaced, the new one gets a number in the same way.
  - A project that was opened from a copy goes back to that copy.
- The file must be smaller than 20 MB (20 x 1024 x 1024 bytes, the size of the written file). A project whose numbers and
  texts take more than ten times that in memory is not compressed to find out. The Messages Log says when nothing was kept.
- The manifest of a copy has the key `unsaved` with the file the project belongs to (`project-file-format.md`). Only a file with
  this key is ever removed: at start-up when it is older than 7 days, or when that project is saved. The copy of a project of the
  same name in another folder stays. A copy Argos is started with (command line, file manager) is opened first and not removed at
  that start.
- When the copy cannot be written the Messages Log says so and the answer "Don't save" is carried out.

### 8.3 Opening a copy

A file opened from the backup folder or the unsaved folder has no file name: Save asks for one and starts in the folder the
project came from, when that is known, never in Argos's own folder. This differs from Origin, which offers its backup folder
([FAQ](https://docs.originlab.com/quick-help/onedrive-file-corrupted-project-backup/)); a save must not destroy the backup
it was opened from. Such a file is not listed under Recent Projects. Saving removes the unsaved copy the project was opened from.

A recovery file (section 3.2) opened from the Autosave folder is treated in the same way, with the file its sidecar names. The
project counts as modified, as after Recover, because Argos may remove the file. Saving it removes the recovery file; until then
it stays and is offered at the next start. When Argos is started with such a file, the question of section 4 leaves it out. Any
other project in that folder is the user's own (`--recovery-dir` can name any folder) and opens as an ordinary file.

A copy the user moved or copied to another folder is an ordinary file: it keeps its name, Save writes to it, and Argos never
removes it.

### 8.4 Help > Open Folder

Autosave, Project Backup and Unsaved Projects open the folder in the file manager (Explorer, Finder, `xdg-open`). A folder that
does not exist yet is made. When no file manager can be started a message names the folder. The entries are grey in a run
without recovery. An AI assistant attached to the app (`mcp.md`) can write into none of the three folders.

### 8.5 Not built

- `Last-AutoSave`, the last autosave of a project closed without saving: the unsaved copy holds newer data.
- The question about switching autosave off for a project above 20 MB (`@ASC`): Argos writes on a worker thread.
- The reminder about a large backup folder (`@BFS`), moving the folders, and the system variables.
- Backups for files the command line and the MCP server write. The help speaks of saving by hand.

### 8.6 Tests that guard it

`crates/io/src/safety_copies/tests.rs`: the bytes and the date of a backup, replacement, one name in two folders, companions, failures,
links, file rights, equal data in an unsaved copy, the size limit, removal and pruning with a given clock, a file of the user in
the way of a copy, a backup that is being restored.
`crates/app/src/app/ui_tests/safety_nets.rs`: "Don't save" on New, Open and Quit, saving and reopening,
a copy moved elsewhere, the exceptions of 8.2, opening a backup and a recovery file, restoring a damaged project, the switches in Options, a run without folders, the menu, and the
start-up clean-up (also when Argos is started with an old copy). Every test has its own folders.

# T787: Backup before saving, copies of unsaved projects, Help > Open Folder

**Status:** done 2026-12-23, from OriginLab's help, **not measured**.
**Size:** M.
**Spec:** `docs/spec/autosave.md` (sections 2, 3 and 8), `docs/spec/gui-look.md` ("Options"),
`docs/spec/project-file-format.md` (manifest key `unsaved`).

## Goal

Origin has three recovery features. Argos had one, the autosave ([T28](T28-autosave-recovery.md)), with an interval of its
own. A project the user chose not to save, or a good file that a later save replaced, could not be brought back.

## Origin facts

From the pages "Opening, Closing and Backing Up the Origin Project File", "The (Options) Open/Close Tab" (with its picture),
"The (Options) System Path Tab", the FAQs on autosave, on damaged projects and on OneDrive, and the list of system variables:

- Autosave is on, every 12 minutes, for named and unnamed projects.
- Backup project before saving is on. The previous version goes to the Project Backup folder under the project's name, one
  backup per name.
- Autosave Unsaved Project is on. After the answer No the project goes to the Unsaved folder, as `UNTITLED` or under its name,
  if it is smaller than 20 MB. One file per name, kept 7 days, deleted when the project is saved.
- The pages disagree on backups. Age: 7 days (System Path tab) or never cleaned up (the first two pages). File name:
  `projectName.opj(u)` (the first page) or one like `MyProject-1234567.opju` (the FAQ on damaged projects). Argos keeps them for
  good, under the project's own name.
- Help > Open Folder opens the Autosave, Project Backup and Unsaved Projects folders.

## What it does now

- The default interval is 12 minutes. A settings file that names a number keeps it.
- A save copies the version on disk to the backup folder first (with the companion of an `.opj`). A failed backup is a warning;
  the save goes on.
- "Don't save" writes the project to the unsaved folder first. A copy is marked in its manifest, so that only copies are
  ever removed.
- Tools > Options > Open/Close has the three switches in Origin's order. File Locations lists the folders.
- Help > Open Folder has the three entries, grey in a run with `--no-recovery`.
- `--recovery-dir DIR` puts the two new folders inside `DIR`. An attached AI assistant can write into none of the folders.

## Where Argos differs on purpose

- Recovery files of a crash are kept 30 days, not 12 hours. The dialog at the next start stays.
- A project opened from the backup or unsaved folder, or from a recovery file in the Autosave folder, has no file name, so
  Save cannot write over the copy. A copy the user moved to a folder of their own is an ordinary file and is never removed.
- A copy never replaces a file of the user that lies in the unsaved folder under the same name; it gets a number.
- Restoring a project from its backup keeps that backup: the damaged file is kept beside it as `<name> (2)`.
- Argos does not remove an old copy or recovery file it is started with.
- Opening the unsaved `UNTITLED` while another unnamed project is open, and not saving that one, would replace the file that is
  being opened. The second copy is called `UNTITLED (2)`.
- Saving a project leaves the unsaved copy of a project of the same name in another folder alone.
- Copies are always `.argos` files.

## Also changed

New Project and Open Sample Project now forget the Origin file that was open before. Autosave named that file as the origin
of the new project.

## How it was checked

- `crates/io/src/safety_copies/tests.rs` and `crates/app/src/app/ui_tests/safety_nets.rs`, listed in section 8.6 of the spec. No test uses
  the user's folders.
- Pictures of both tabs of the Options window and of the Help menu, beside the picture of Open/Close in the help.

## Not measured

- What Origin offers at the start after a crash.
- The name of a backup file.
- The exact texts of the Open Folder entries ("Project Backup" or "Project Backup Folder"; the help has both).
- Whether a backup of an earlier day stays beside the newest one (one page speaks of saves "on the same day").
- Whether Origin compares 20 MB with the file or with the project in memory. Argos takes the file.

## What is left

- `Last-AutoSave`, the question for projects above 20 MB (`@ASC`), the reminder about many backups (`@BFS`: old backups stay until
  the user deletes them), moving the folders.
- The other controls of Open/Close: what closing a window does, the prompt when a sheet is deleted, Start New Project.
- Files written by the command line and the MCP server get no backup.

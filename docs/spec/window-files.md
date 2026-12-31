# Window files: Save Window As, `.argosbook` and `.argosgraph` (T54)

The mechanism is in `crates/io/src/window_file.rs` (files), `crates/core/src/extract.rs`
(`Project::extract_window`) and `Project::append_windows` in `crates/core/src/project.rs`; the lists of
Recent Books and Recent Graphs are in `crates/io/src/recent.rs` (`recent-files.md`). The menus and
clicks are built by the app part (`crates/app`).

## 1. Purpose

File > Save Window As... writes the active window to a file of its own: a workbook as
`<name>.argosbook`, a graph as `<name>.argosgraph` together with the workbooks its plots read and the matrix books of its
contour, heat map and surface plots, so the graph opens with its data. A window's comments (Window
Properties) and, for a graph, its view mode (Print, Page, Window or Draft View) are saved with it (T821). Opening such a file (File > Open, drag and drop, command line, Recent Books,
Recent Graphs) adds its windows to the open project, as File > Append does, and renames them on name
clashes. It never replaces the project.

## 2. Origin facts

**Not measured** (no Origin on the machine that wrote this). From Origin's public documentation,
paraphrased: Save Window As saves the active window as a window file (`.ogw` or `.ogwu` for a workbook,
`.ogg` or `.oggu` for a graph); opening one adds the window to the open project; Recent Books and Recent
Graphs list those files. Origin's window files are Origin's own binary format. Argos neither reads nor
writes them (clean-room rule; `.opj` is the only Origin format Argos writes). Save Template As (style
without data) is a separate feature (T18) and stays greyed.

To measure later on Windows with `tools/origin-ref` (files and screenshots to `re-workspace/scratch/t54/`):

1. Whether a graph file carries its data or only links to the books by name (save a graph, delete or
   rename the book, open the file in a fresh project).
2. Whether a graph file also brings the books of plots that read other books through formulas.
3. The dialog: default folder, default file name (window short name or long name), file type list, and the
   extension added when none is typed; whether an existing file asks before replacing.
4. How a name clash is resolved on opening (renamed `Book2`, asks, replaces) and whether the renamed window
   keeps its long name.
5. Where the opened window goes: the active folder or the root; whether it is shown at once and in which
   place and size; whether it is a change that asks to save the project on closing.
6. What happens to formulas that read another book, and to analysis results that recalculate, in a saved
   window.
7. Whether Recent Books and Recent Graphs list files that were saved, opened, or both; their length and
   order (T38 measured Recent Books for projects: same form as Recent Projects).
8. Whether a window file opened twice makes two windows.

Attempt on 2026-11-15 (Windows, Origin 2016, `re-workspace/scratch/t54`, local only): from a script,
`save -i` (Save Window As) waited on a dialog both for a graph (`graph1.ogg`) and for a workbook
(`book1.ogw`), so no window file was written and the questions above stay open; they need the window
driven through File > Save Window As with `tools/origin-ref/origin-dialog.ps1` (the T30 probe of 2026-11-14
did get `save -i` to write a `.ogw` once, with a file name that had another extension).

**Measured 2026-12-14 (T732, Origin 2016, `tools/origin-ref/window-files-suite1.lines.txt` and `-suite2`, raw output
`re-workspace/scratch/t732/wf1.out.txt`, `wf2.out.txt`).** This time `save -i %WORK%g1.ogg` and `save -i %WORK%b1.ogw`
wrote the files from a script (15.9 and 8.7 kB) and `doc -a file` opened them:

- Question 1, data: a graph file carries the plotted data itself, not the workbook. With every workbook deleted,
  opening the graph file made `Graph1` and no workbook; its plot read a loose dataset `Book1_B` (the source column's
  dataset name) and still had its plot. Opening it again made `Graph2` reading `Book1A_B` (a renamed copy). With the
  source book still open, the opened graph read its own copy too (`Book1A_B`), not the open book.
- Question 4, name clashes: a workbook file opened next to `Book1` became `Book2`, a second time `Book3`; a graph file
  next to `Graph1` became `Graph2`, then `Graph3`: the smallest free name of the kind, without asking. The long name
  stays ("My data", "My graph").
- Question 8: a file opened twice makes two windows.

- Question 6, formulas (T733, `tools/origin-ref/window-files-suite3.lines.txt`, raw output
  `re-workspace/scratch/t732/wf5.out.txt`): a workbook with `csetvalue ... formula:="col(A)*2" recalc:=1` (values 2, 4,
  6) and `formula:="[Book2]Sheet1!col(A)*2" recalc:=1` was saved, both books deleted and the file opened: the
  workbook came back with both formula texts (`wks.col3.formula$`, `wks.col2.formula$`) and its values. Origin 2016's
  column formula did not evaluate the cross-book reference at all (the column stayed empty when it was set), so what
  such a formula does after opening could not be compared. Whether the opened formula still recalculates was not
  settled (a change of column A by script did not update column C before the next probe line).

Questions 2, 3, 5 and 7 stay open (the dialog, folders, recent lists).

Argos has no loose datasets, so its graph file holds the source workbooks whole (table below); the names and the
second copy follow Origin.

## 3. Argos's choices (labelled as such; renames and opening twice as measured in T732)

| Choice | Value |
|---|---|
| Format | the `.argos` ZIP archive (`project-file-format.md`) of a small project, with the manifest key `"window": "workbook"` or `"graph"` |
| Extensions | `.argosbook` (workbook), `.argosgraph` (graph and the workbooks and matrix books it reads); matched in any letter case |
| What a workbook file holds | the workbook, all its sheets, columns, labels, cell formats, notes and conditional formats |
| What a graph file holds | the graph and each workbook that holds a column the graph reads (plot X, Y, errors, labels, size and colour columns, offsets, tick-label columns; whatever `Graph::remap_columns` visits), each once, whole (not only the plotted columns); and each matrix book that a layer's contour, heat map or surface reads (`FieldSource::Matrix`), whole |
| Comments and view mode | the comments of the graph and of each saved workbook or matrix book, and the graph's view mode (not measured: Argos's choice); opening keeps them with the new ids |
| Other workbooks | a workbook or matrix book the graph does not read is not saved |
| Ids | window and column ids are kept as in the project; opening shifts them past the open project's ids |
| Folders | flattened: the file has no folders and no window places; windows that were in folders are saved without them |
| Project settings | page setup, mask colour, hide masked and masking switch are not saved (the columns keep their own mask state) |
| Formulas that read a book outside the file | `[Book2]Sheet1!col(A)` where `Book2` is not one of the saved workbooks (by short or long name): the formula, its Recalculate mode, row range and state are removed from the column; its values stay; a note is made per column (Origin 2016 keeps the formula text, T733; Argos drops it because it would fail at the next recalculation) |
| Formulas that read a book inside the file | kept (a graph file holds all the source books, so formulas between them stay) |
| Analysis results that recalculate | no link is kept (as File > Append keeps none): the lock marks on the result columns are cleared, the values stay, one note says how many links touched the saved columns. Links that lie wholly inside the saved window could be kept; they are not, because a link's tool options hold column ids of several kinds |
| Opening | the windows are added with `Project::append_windows`: ids moved past the open project's, names that are taken replaced by free `Book<n>` / `Graph<n>` names (smallest free number), column ids fresh, graphs keep plotting their own columns |
| Where opened windows go | the root folder of the open project, no new folder (File > Append makes a folder named after the file; one window does not need one) |
| Formulas after a rename | a renamed book is followed: `[Book1]` in the formulas of the opened workbooks becomes `[Book3]` when `Book1` was renamed to `Book3` (the same fix applies to File > Append, which dropped these references before) |
| Opening twice | two copies, the second renamed (as Origin, T732; long names kept) |
| Never a project | `project_file::load` and `open_project` refuse a window file (`IoError::IsAWindowFile`); `window_file::load_window` refuses a project (`IoError::NotAWindowFile`); `is_project_file` is false for a window file, also one renamed to `.argos` |
| Writing | to a temporary file next to the target, renamed over it (as a project); a failed save leaves the old file |
| Unknown marker, version 99, damaged archive, missing data member | an error that names the file and the member; nothing is added to the project |
| Undo | opening is one undo step (app part) |

## 4. API (`argos-io`, `argos-core`)

- `argos_io::window_file::{BOOK_EXTENSION, GRAPH_EXTENSION}`, `WindowFileKind { Book, Graph }` with
  `extension()`, `marker()`, `from_marker()`, `from_extension(path)`, `of_window(&Window)`.
- `is_window_file(path)`: the extension names a window file, or a `.argos` file carries the manifest key
  (reads only the manifest). `window_file_kind(path)`: the kind in the manifest, whatever the name.
  `default_extension(path, kind)`: the name is kept when it already ends in the extension of `kind`; any other
  name gets that extension added after it (`keep.argos` becomes `keep.argos.argosgraph`). The app's Save Window As uses it.
- `save_window(&Project, WindowId, &Path) -> Result<SavedWindow { kind, windows, notes }, IoError>`.
- `load_window(&Path) -> Result<WindowFile { kind, project, primary }, IoError>`: `project` is appended with
  `Project::append_windows`; `primary` is the position of the saved window in `project.windows` (the first
  graph of a graph file).
- `Project::extract_window(id) -> Result<WindowExtract { project, primary, notes }, ProjectError>`; it keeps the
  comments and view modes of the windows it keeps.
- `Project::append_windows(other) -> (new ids, dropped links)`; `Project::append` is unchanged except that
  appended formulas follow renamed books.
- `argos_io::recent`: `RecentList.books` and `.graphs`, `push_window(kind, path)`, `clear_books`,
  `clear_graphs`, `record_window(file, kind, path)`; `remove` and `forget` act on all four lists.

## 5. App part (`crates/app`)

- **Save Window As...** (`Cmd::SaveWindowAs`, `Action::SaveWindowAs(WindowId)`): enabled in the File menu of a
  workbook and of a graph (`Save &Window As...`); acts on the active window. Save Template As and Save
  Workbook As Analysis Template stay greyed. The chooser is filtered to the window's own extension (title
  "Save workbook as" or "Save graph as"); the starting name is the window's short name with the
  extension (Argos's choice: the short name is always a valid file name; the long name is not), in the
  project's folder (`ArgosApp::folder`). `save_window_to` writes the file: a name whose extension is not the
  kind's (any case) gets the kind's extension appended (`x.argos` becomes `x.argos.argosgraph`), so a
  project file or a file of the other kind is never written over by a mistyped name. Afterwards the status
  line says how many windows were written, the file goes to the top of Recent Books or Recent Graphs, and
  the dropped formulas and links are listed in the Messages log and in a window "Notes about the saved
  window". Saving changes neither the project, its name nor its saved state.
- **Opening** (`ArgosApp::append_window_file`): File > Open (the chooser's first filter lists projects and
  window files), a drop, the command line, Recent Books, Recent Graphs and File > Append all route a file
  for which `is_window_file` is true there, before the project check. The windows are added with
  `Project::append_windows` in one undo step "Open window file" (undo removes all of them, redo brings them
  back), the saved window comes to the front (the graph of a graph file; its books are open behind it),
  the status line says how many windows were added, and the file goes to Recent Books or Recent Graphs. A
  window file never replaces the project and never asks about unsaved changes. When a drop or the command
  line has a project and window files, the project opens first and the window files are added to it (after
  the question about unsaved changes, if it is asked; when the project cannot be opened the window files
  are not added). File > Open shows the chooser first and asks about unsaved changes only when the chosen
  file is a project, so a window file chosen there asks nothing, as with a drop or Recent Books.
- **Renames** are listed in the window "Notes about the opened window file" and in the Messages log, one
  line per window: `Book1 is renamed Book2, because the project already has a window of that name.` A
  damaged, cut or foreign file shows "Could not open the window file" with the reason and adds nothing.
- **Tests:** `crates/app/src/app/ui_tests/save_window.rs`: the menu (Save Window As enabled in both kinds, Save
  Template As grey); a graph saved, a new project, the file opened: the book comes with it and the plots read
  the same numbers; a workbook round trip; a name clash renames and says so, and each copy plots its own
  columns; one undo step and redo; a window file never replaces the project; a command line and a drop;
  project and window file together; saving lists the file in the right recent list and the file; a click on
  an entry opens it; a missing or wrong-kind entry is reported and removed; Clear; a damaged file; the
  extension rules and an existing project file never written over; a formula outside the window dropped
  with a note. Not tested: the native file choosers (they cannot run in the test harness).

## 6. Tests that guard it

`crates/core/src/extract.rs`: a workbook alone; a graph with the books it reads once and not the others;
a formula outside dropped with a note and its values kept; formulas inside or on the own sheet kept;
analysis marks and links dropped with a note; an unknown window.
`crates/core/src/project.rs`: `append_windows` makes no folder; renamed books followed in formulas; the
one-pass rename.
`crates/io/src/window_file/tests.rs`: workbook round trip (text, NaN, infinity, units); graph with two
source books opened into a project with clashing names, same plotted data; formula outside dropped; garbage,
cut and absent files; unknown marker, no window of the kind, missing project member, newer version,
foreign format, missing column data; window file never taken for a project and the reverse (also renamed
to `.argos`); extension case; default extension; atomic replace and failed save; opening twice.
`crates/io/src/recent/tests.rs`: books and graphs lists (order, repeat, cap, round trip, an older file
without them, remove and clear, damaged entries).

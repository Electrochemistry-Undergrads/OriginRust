# Project file format (`.argos`), version 1

**Summary.** A project file is a ZIP archive. It holds one JSON file that describes every window
(workbooks with their column labels, graphs with their styles), and one small data file per column.
Anyone can unzip a project and read it with a text editor or a few lines of Python. The format has a
version number so later versions of the application can still read old files.

## Archive members

| Path | Content |
|---|---|
| `manifest.json` | `{"format": "argos-project", "version": 1, "app": "<app version that wrote the file>", "functions": 1}` |
| `project.json` | The project description: the JSON form of the `Project` type of the `argos-core` crate (windows in creation order, folder tree, next free identifier). Column *data* is not in this file. |
| `data/<column id>.f64` | Numeric column: the values as consecutive 8-byte IEEE-754 doubles, little-endian, no header. A missing value is NaN. The number of rows is the file size divided by 8. |
| `data/<column id>.txt.json` | Text column: a JSON array of strings, one per row. A missing value is the empty string. |

`<column id>` is the decimal column identifier used in `project.json` (field `id` of a column).
Every column has exactly one data member; an empty numeric column has a zero-length `.f64` member.

Members are stored with DEFLATE compression. `manifest.json` is the first member so that a reader
can check the format without reading the rest.

## Matrix windows (optional)

`project.json` windows may also be `{"type": "matrix", "id", "name", "long_name", "sheets": [...], "active_sheet"}`
(a matrix book; see `matrices.md`). Each sheet is `{"name", "data_id", "rows", "cols", "x_from", "x_to",
"y_from", "y_to"}` plus the optional label objects `x`, `y` and `z` (`long_name`, `units`, `comments`, each
omitted when empty). The sheet's numbers are the archive member `data/m<data_id>.f64`: `rows * cols`
IEEE-754 doubles, little-endian, row by row, a missing value is NaN. `data_id` shares the identifier counter with
windows and columns. A reader checks that the member has exactly `rows * cols` values and names the sheet when
it does not; a matrix without a data member is an error. A file with no matrix window has no `data/m*.f64`
member, so files written before matrix windows existed read as before and the format version stays 1 (a reader
that does not know matrices would fail on the unknown window type, so a file with matrices should be opened
with a version of Argos that has them).

## Heat maps and contour plots (optional key of a graph layer)

A layer of a graph in `project.json` may carry `field`: `{"source": {"kind": "matrix", "window", "sheet"} or
{"kind": "xyz", "x", "y", "z"} (column ids), "kind": "contour" or "cells", "fill", "lines", "labels",
"palette" (`rainbow`, `blue_white_red`, `gray`), "levels": {"min", "max" (optional), "major", "minor"}, "line",
"label_font", "scale": {"visible", "title" (optional), "font", "title_font"}}`. A layer without `field` is an
ordinary layer, so older files read as before.

## Companion file of an `.opj` (optional manifest key)

`manifest.json` may carry `"companion": true`. Argos sets it only on the file it writes as
`<name>.opj.argos` beside an Origin project `<name>.opj` that could not hold the whole project
(see `docs/adr/0008-opj-default-with-companion.md`). A reader that does not know the key ignores it,
so the format version stays 1. The key tells Argos that it wrote the file itself: only such a file
is opened in place of the `.opj`, and only such a file is deleted when a later save to the `.opj`
loses nothing. A project the user saved as `<name>.argos` never has the key and is never deleted.

## Window files (optional manifest key)

`manifest.json` may carry `"window": "workbook"` or `"graph"`. Argos sets it on the file that File > Save
Window As writes (`.argosbook`, `.argosgraph`): the archive of a small project that holds one window (and,
for a graph, the workbooks and matrix books it reads). Such a file is never opened as a project (it is appended; see
`window-files.md`). A reader that does not know the key ignores it, so the format version stays 1.

## Copies of unsaved projects (optional manifest key)

`manifest.json` may carry `"unsaved": "<path>"`. Argos sets it on the copy of a project the user did not save
(`autosave.md`, section 8.2). The value is the file the project belongs to, empty for a project without one. Only a file with
this key is removed as an unsaved copy. A reader that does not know the key ignores it, so the format version stays 1.

## Meaning of the functions (optional manifest key)

`manifest.json` carries `"functions": 1` since T785, when `mod` and `rmod` took Origin's meaning
(`expression-language.md` 3.1). In a file without the key (or with 0) `mod(` is read as `rmod(` and `rmod(` as
`rmod2(` in the formulas of columns, Before Formula Scripts, cells, row filters, conditional formats, tick labels
and formula axes, so that they give the results they had. This also holds for window and template files and for the
companion of an `.opj`: it is the whole project as the older Argos calculated it, whoever typed the formulas. An older
Argos ignores the key, so the format version stays 1.

An `.opj` has no such mark. Read without a companion, its `mod` and `rmod` mean what they mean in Origin. For an `.opj`
that an Argos from before T785 saved without needing a companion, this changes the results of these two functions when
the formulas are next calculated; the stored values stay until then.

## Window places (optional key of `project.json`)

`project.json` may carry `window_places`: a list, bottom of the stacking order first, of
`{"window": <window id>, "x", "y", "width", "height", "state"}`. `x` and `y` are the window's
top-left corner relative to the top-left corner of the desktop app's workspace, and `width` and
`height` its size in its normal (not maximised) state, all in screen points. `state` is `normal`,
`minimised`, `maximised` or `hidden` (closed, listed in the project explorer only); a missing
`state` means `normal`. The topmost shown window is the active one. The key is absent when no window
was ever shown; windows that are not listed are placed by the cascade. It is view state: the app
writes it when saving, never as an undo step, and an older reader ignores it, so the format version
stays 1. The `.opj` writer does not store it yet, so a project reopened from an `.opj` without a
companion gets the cascade.

## Results Log (optional key of `project.json`, T825)

`project.json` may carry `results_log`: a list of `{"title": <text>, "lines": [<text>, ...]}`, the reports of
the Results Log in their order (the oldest first). It is written only when the log has reports, so a project
saved with an empty log is the same file as before. Argos fills it when a project is saved (File > Save
Project, Save Project As, autosave and the recovery copies), and when the project is opened or recovered the
reports come back into the log, without a time (the log shows none for them). New, Open of another project,
Sample and Duplicate without Data empty the log. Save Project without Data leaves it out, since the reports
hold values. The key is not an undo step and does not mark the project as changed: a report alone does not
ask to be saved (Argos's choice; not measured in Origin). File > Append and window files ignore it. The `.opj`
written by Argos has no place for the log (Argos writes no Origin results log block), so the key appears only
in a companion file, when one is written. An older reader ignores the key, so the format version stays 1.

## Reading rules

1. Read `manifest.json`. If `format` is not `argos-project`, the file is not a project. If `version`
   is greater than the newest version the reader knows, refuse with a message that names both
   versions. Unknown JSON fields anywhere are ignored, so a newer minor revision can add fields.
2. Read `project.json`, then attach each column's data member. A column with no data member is an
   error that names the column.
3. After loading, make sure the "next free identifier" is larger than every identifier in use.

## Writing rules

Write to a temporary file in the same folder, then rename it over the target, so a crash while
saving never leaves a half-written project. JSON is pretty-printed (two-space indent) so that it is
readable and diffs are small.

Deflating the data members is most of the time of a save. With more than 4 MB of data, Argos (T426)
cuts the members, in order, into runs of about the same size, deflates each run on its own thread (at
most 8, one per processor) into an archive in memory, and copies the compressed members into the file
in the same order. The file is the same as one written member by member: the same members, order,
compression and contents. On 8 books of 32 columns of 50 000 rows (24 numeric, 4 text, 4 Text &
Numeric; a 76 MB file, `crates/io/tests/it/save_speed.rs`) a save went from 4.6 s to 1.15 s on the 8-core
test machine; loading takes 0.6 to 0.7 s.

## Projects without data (T77)

File > Save Project without Data... and File > Duplicate Project without Data use `Project::without_data()`.
Origin 2016 does not document the two items; the nearest documented feature is Clone Project
(`clrAllData`, mode 0: clear all data, keep windows and operations). [W]
(Origin help, X-Function `clrAllData`: https://www.originlab.com/doc/X-Function/ref/clrAllData) The rest is an UNMEASURED
Argos choice. Kept: windows and places, names, column labels, units, designations, number formats,
formulas, graphs. Removed: every value (a column keeps its storage kind), masks, cell notes, cell and
conditional formats, row filters, analysis marks and links, report comparison sources.
Save writes this copy to a file of the person's choice (`.opj` or `.argos`) and leaves the open
project, its file name and its unsaved state alone. Duplicate asks about unsaved changes, then the
copy replaces the open project as an unsaved UNTITLED project; the old file is not touched.

Matrix-cell correction (T77, 2026-12-08): the same Argos all-values policy includes every
matrix sheet. Numeric cells become the matrix model's missing values (NaN); books/sheets, names,
identifiers, active sheet, dimensions, coordinate ranges and X/Y/Z labels remain. A matrix-only
project is cleared too, and already blank matrices retain their shape. The original matrix buffers
remain unchanged. Saves use the existing `.argos`/`.opj` writers and Duplicate uses the same helper;
no new model field, file version or IO rule is introduced. This corrects a helper that previously
skipped matrix windows; it adds no Origin 2016 clearing-behaviour measurement.

## Compatibility promise

Version 1 files stay readable by all later versions. A change that old readers cannot ignore raises
`version`.

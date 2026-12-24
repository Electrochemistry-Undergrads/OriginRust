# Brief: worksheet cell menu, Insert Variables... (B6)

> Draft of 2026-12-23 for **T820**, claimed by `claude/admiring-cray-k6hgak`. Written from the code at f922e686 and Origin's public
> documentation; nothing was measured in Origin and the draft had no full second review. Use or ignore it, and
> delete this file when the task's own brief exists.

**Verdict:** build a smaller slice: fixed text only, no "Insert as Link". **Size:** S to M.
**Line numbers** are those of commit f922e686; find a place by its function name after T754 and T756 are merged. Before the Merge cells task, which changes `body_cell`.

## Goal

Right-click a data cell > Insert Variables...: pick a fact about the project, workbook, sheet, column or imported file, or a named cell's value, and put it into the cell. It saves typing a file name or path by hand and getting it wrong.

## Evidence

Pages were read as web search extracts. docs.originlab.com itself could not be opened from here (host outside the session's allowed network). Not measured.

- docs.originlab.com/origin-help/insvariable-dialog/ : right-click a cell > Insert Variables; the window has an Info list (workbook information, the import's user variables, and Active Window Name, Project Path, Project Name) and a part for the sheet's or column's name or index; the tick **Insert as Link** makes the cell follow the variable; without it the cell gets a fixed text or value.
- The tutorial on adding objects to a worksheet does this on an empty cell with a value from USER.VARIABLES.
- docs.originlab.com/labtalk/ref/link-notations/ : linked cells hold `var://`, `str://` or `cell://` texts.

**Unknown:** which text a link puts into a data cell; whether the link tick is on at first; what happens to a filled cell; the exact names of the entries.

**What Argos has to offer** (checked in the code):

| Origin's source | In Argos |
|---|---|
| Project and LabTalk variables | none. Tools > System Variables is grey (B13) |
| Import header variables (USER.VARIABLES) | none. `ImportSource` (worksheet.rs:460) keeps only path, importer and settings; header facts go to comments or user rows |
| Window, project, sheet and column names, import file | yes |
| A value with a name | named cells (`named.rs`, T396) |

So the first slice is the fixed-text half, which is documented and useful alone. The link half waits: it would need a third kind of linked cell beside cell links and cell formulas, following rows, sorting, renames and Save As, and the text Origin writes is unknown. A user who wants a cell that follows another cell or a formula has Paste Link and `=...` cell formulas today.

## What the user sees

Window **Insert Variables**, for the clicked cell (named in the title: `Insert Variables - [Book1]Sheet1!B3`):

- A list with two columns, Name and Value, in groups. Entries without a value are not listed.
  - **Project:** Project Name, Project Path (both only once the project is saved).
  - **Workbook:** Short Name, Long Name, Comments (the window's, `Project::window_comments`, project.rs:122).
  - **Sheet:** Sheet Name, Sheet Index, Comments (worksheet.rs:34). **Column:** Short Name, Long Name, Units, Column Index (from 1).
  - **Imported File:** File Name, File Path, Importer (only with `Workbook::source`).
  - **Names:** each named single cell of the workbook that holds a value. Ranges and blocks are not listed.
- Below: `The cell gets this text as it is now. It does not change later.`
- When the cell is filled: `Replaces: <its text>`.
- **Insert** (off until an entry is chosen; double click on an entry does the same) and **Cancel**. Insert closes the window. One undo step, "Insert Variable".

The entry is grey, with the reason, when the column is calculated: from a formula (`is_locked()`, the test of `Action::SetCell`, app.rs:3311) or by a recalculating analysis (`column.analysis.is_some()`; typing does not test that today, but the next recalculation would overwrite the text).

When the column holds only numbers and the chosen entry is a text, the window adds: `Column B holds only numbers and will also hold text. Graphs that take point colours from it may change.` (See rule 1.)

All names of groups and entries, the single-choice list and the replacing of a filled cell are Argos's choices.

## The value must arrive intact

**What the list shows is what the cell gets.** Rules, in one new core function `Project::insert_cell_value(column, row, &Inserted) -> Result<(), String>` in the new module `crates/core/src/insert_variable.rs`:

1. **Text into a Numeric column.** `Column::set_cell_text` (column.rs:598) would store a missing value and return false: a filled cell would be emptied, and many imported columns are Numeric. So first make the column Text & Numeric (`ColumnData::mixed(numbers, BTreeMap::new())`, column.rs:117) with the same numbers. Every number keeps its bits; plots, fits and statistics read a text cell as missing. Status: `Column B now also holds text`. One thing does change: point colours taken from a column count a Numeric column as colour numbers and a Text & Numeric one as categories (`point_style.rs:72`). That is why the window says so before.
2. **Text that reads as a number.** `set_cell_text` would turn a sheet called `007` into 7, `1e5` into 100000, and `nan` or `inf` into no number at all. Therefore: if the text is exactly how Argos writes a finite number (`t.parse::<f64>()` gives a finite `x` and `x.to_string() == t`) and the column is not a date or time column, store the number; otherwise store the text itself. In a Text & Numeric column write `texts` (and NaN in `numbers`) directly, since `set_cell_text` cannot keep such a text. In a Text column it is always text.
3. **Numbers** (sheet and column index, a named number) are written with all digits through `cell_links::write` (cell_links.rs:47, `pub(crate)`). In a date or time column a number would show as a date: write the index as text there.
4. **A named cell in a date or time column** is listed with its shown text. It goes as a number only into another date or time column, else as that text; a bare day number would mean nothing to the user.
5. A text is never sent through `Action::SetCell`: a long name that begins with `=` must not become a cell formula.
6. Line breaks (comments) stay in the text; the grid shows them as it does for pasted text. The list shows the first line with an ellipsis, the tooltip all of it.
7. A cell link or cell formula on the cell ends (`drop_cell_link`, `drop_cell_formula`, as app.rs:3328). Notes, formats and masks stay.
8. If the column is gone when Insert is pressed, nothing changes and a message says so. A row past the end is fine: the column grows with missing values, as when typing.
9. Named cell: read text with `data.text_cell` (for a Text column the string itself), else the number. Do not use `named_value` (named.rs:114): it gives "missing" for text.

## Files

No new field. The result is an ordinary cell value, so `.argos`, `.opj`, `.xlsx`, copy, print, sort and older versions of Argos need nothing. One caution for the spec: Project Path and File Path write a folder name of this computer into the data, which goes along when the project is shared. The user sees the text before inserting it.

## Code places

- `crates/core/src/insert_variable.rs` (new): `Inserted::{Text, Number}`, `pub fn entries(project, project_path: Option<&Path>, column) -> Vec<Entry { group, name, value }>`, the writer.
- `crates/app/src/dialogs/insert_variable.rs` (new), pattern `dialogs/name_cell.rs`; registered at `dialogs/mod.rs:77`. Buttons with `push_button`.
- `crates/app/src/app/insert_variable.rs` (new): open, show, apply.
- `actions.rs:533`: `Action::InsertVariable { column, row }` beside `DefineName`; field, start value, action and call in `app.rs:341`, `583`, `2589`, `9758`. **Do not copy `name_cell` further than that: it is missing in two lists.** The new field must also be cleared in `reset_views` (~1190) and named in `dialog_open` (8791), as T756 does for its window. Otherwise the window survives opening another project, and Insert would write into whatever column has the same id there.
- The entries are built from the project as it is in each frame the window is open, not once at the start. The project's path is `ArgosApp::path` (app.rs:231); a recovered project has none.
- File Name: the part after the last `/` or `\`, because a project can come from another system (`Path::file_name` knows only its own separator).
- `menus.rs:199` new `Cmd::InsertVariable { column, row }`; `2949` the grey entry becomes an item and the separator stays; `3879` resolve. `cell_menu_for` has seven arguments and needs the calculated state of the column too: put the cell's flags into a small struct. Its only other caller is in the tests.

## Interactions

- **Selection of several cells:** only the clicked cell is changed; the title names it.
- **Row filter:** not applied again, as when typing. **Formulas, links, graphs:** updated in the same undo step by `Document::edit`.
- **Merged cells** (if that task is merged first): the menu acts on the top-left cell, so nothing lands under a merge.
- **Renaming or moving the file later:** the text stays, as the window says.

## Tests

**Core:** a text into a Numeric column keeps every other number bit for bit, also in a date column, whose dates look the same; `007`, `1e5`, `nan` and `inf` arrive as those texts and `2024` as a number; an index in a date column does not show as a date; a Windows path gives its file name; the same into Mixed and Text columns; a row past the end; a text beginning with `=` stays text and makes no formula; a linked and a formula cell lose their link; a named text cell, a named number with 17 digits; no project path, no import source: no entries.

**UI** (`crates/app/src/app/ui_tests/insert_variable.rs`): right-click > Insert Variables..., choose File Name, Insert: the cell shows it, undo gives the old value and column type back; a filled cell shows "Replaces"; Cancel and an unchanged project; grey on a formula column; opening another project closes the window.

## Order of work

Core with tests; window; menu; UI tests; one screenshot; section "Insert Variables" in `docs/spec/workbook-model.md` that says the link half is missing; task brief.

## Left out, and what would settle it

- **Insert as Link.** In Origin: insert Project Name and a column name with the tick on, then read the cell with `cell(3,2)$` and after a double click; rename the column; save, close and open. Note whether the tick is on at first.
- Variables from import headers: needs importers to keep them on the workbook first.
- Project variables (B13). The Insert Variables of Set Column Values. Label cells.

## Corrections after review

- A text that looks like a number was to be stored "as when typed". That changes what the user saw in the list (`007`, `1e5`) and loses `nan` and `inf`. It is now stored as text unless the number reads back the same.
- Numbers into date columns and dates into ordinary columns were not covered: they would have shown as a wrong date or a bare day number.
- Making a column Text & Numeric is not free of side effects: point colours read from it change meaning. The window now says so.
- `Action::SetCell` tests only `is_locked()`, not analysis results; the brief said both.
- The window must be in `reset_views` and `dialog_open`; the pattern named (`name_cell`) is in neither.
- File names of paths from another system. A gone row was called an error; it is not.

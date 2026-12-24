# Brief: Merge cells (B6)

> Draft of 2026-12-23 for **T813**, claimed by `claude/sharp-wright-zdojq1`. Written from the code at f922e686 and Origin's public
> documentation; nothing was measured in Origin and the draft had no full second review. Use or ignore it, and
> delete this file when the task's own brief exists.

**Verdict:** build. **Size:** L (two commits: core and files first, then window and print).
**Line numbers** are those of commit f922e686. T754 and T756 both move code in `grid.rs`, `app.rs` and `menus.rs`; find a place by its function name after they are merged. T754 moves the wrap and float rules to `crates/core/src/cell_text.rs` and adds `PrintOp::CellText`; this brief assumes both are in.
**When:** after the row-height, Filter-row and Insert Variables tasks; never at the same time as Window > Split. All of them change `grid.rs`.

## Goal

Format > Merge cells (Ctrl+R on a workbook) shows a block of neighbouring data cells as one cell with the text of its top-left cell. No value is deleted or changed. The same command splits the block again.

## Evidence

From OriginLab's own pages, read as web search extracts (docs.originlab.com could not be opened). Nothing was measured in Origin, so the spec section must say "from Origin's documentation, not measured".

| Fact | Source |
|---|---|
| Ctrl+R = Merge Cells, on selected worksheet cells | docs.originlab.com/origin-help/hotkey-in-origin/ |
| Entry "Merge cells" in the Format menu of a workbook | `docs/spec/ui-command-map.md:117,595`, `docs/spec/gui-look.md:2154` |
| Only the top-left cell shows, the other cells keep their contents; editing the merged cell changes only the first; pressing again un-merges | docs.originlab.com/quick-help/customize-text-in-mergedcells/ (FAQ-474) |
| Since 2018b the Style toolbar's Merge cells button un-merges every merged cell in the selected range | docs.originlab.com/quick-help/worksheet-formatting/ (FAQ-473). That Ctrl+R does the same as the button is likely, not stated |
| Excel import does not keep merges in the data area | Argos's own measurement of Origin 2016: value in the first cell, the rest empty (`docs/spec/import-excel.md:54,152,316`) |

**Not documented, so Argos's choice:** when the item is grey; what sort, insert, delete, move, copy, paste, filter, hidden columns, frozen panes, printing and image export do with a merged block; what the user is told about covered values.

**To compare in Origin later:** the greyed state for one cell and for whole columns; inserting a row inside a block; sorting; what Copy of a merged cell puts on the clipboard; whether a hidden first column un-merges the view.

## What the user sees

- **Merge:** select two or more data cells, Format > Merge cells or Ctrl+R. The block is drawn as one cell with the first cell's text, format, note, picture and so on. Status: `Merged 6 cells; 5 other values stay in the sheet, hidden under the first` (the second half only when there are any).
- **Un-merge:** the same command when the selection touches at least one merged cell. All merged cells it touches are split and the covered values show again. The entry keeps its one name; it is not ticked. After un-merging the former block is the selection.
- **Covered contents are never a secret:** a merged cell that covers something has a small mark in its lower right corner. Resting the pointer there shows `5 values are hidden under this cell. They still count in plots, statistics and formulas. Merge cells again shows them.` Argos's own look. "Something" is a value, text, note, cell formula, cell link, graph, sparkline, picture or arrow in a covered cell. (Graphs, pictures, sparklines and arrows do not move when rows are inserted, so one can end up under a block without the user putting it there.)
- **Grey:** nothing selected, one ordinary cell, a label cell, whole columns, whole rows, the whole sheet. Reason: `Select two or more data cells next to each other`.
- **Ctrl+R in a graph stays Rescale** (menus.rs 2372, 3150, 3397): `shortcuts` (app.rs:8673) only reads the active window kind's menus. While a cell editor or another text field has the keyboard, Ctrl+R does nothing (`works_while_typing` stays false).
- One undo step each: "Merge cells", "Unmerge cells".

## Data model (new module `crates/core/src/merged_cells.rs`)

```rust
pub struct MergedCells { pub columns: Vec<ColumnId>, pub row: usize, pub last_row: usize }  // 0-based, inclusive
```

`Worksheet::merged_cells: Vec<MergedCells>` with `#[serde(default, skip_serializing_if = "Vec::is_empty")]`, beside `cell_formulas` (worksheet.rs:115) and in `Worksheet::new`. `crates/io/src/batch.rs:153` (Re-Import, replace sheet) builds the struct literally: write `Vec::new()`, as it does for notes and cell formats.

`columns` are ids in sheet order. **A record shows as merged only while all of the following hold; otherwise its cells show one by one, with every value visible:**

1. its columns still stand side by side in the recorded order, nothing between them (hidden columns of the block itself are allowed). Another order would put another value on top without the user asking for it;
2. it covers at least two cells, and no earlier record in the list has one of them (damaged files);
3. its first column is not hidden and its first row is not filtered out. Without this a filtered block would show the value of a row that is not there.

`MergeIndex::new(&Worksheet)` applies the rules and holds the blocks per column, sorted by row. Its answers: `block_at(col, row) -> Option<&Block { cols: Range<usize>, rows: Range<usize>, hidden: usize }>` by binary search; `covered(col, row)`; `grow(cols, rows)` (enlarges a rectangle until it cuts no block; repeat until it does not change); `any_in(cols, rows)`. `hidden` counts the covered contents once, when the index is made, never per frame: a block may have 100 000 rows. An empty list must cost nothing.

`merge_cells(cols, rows)` first **removes every record that shares a cell with the range, also one that rule 1 or 3 keeps from showing**. Otherwise rule 2 would silently ignore the new block. If the new record would not show (first column hidden), change nothing and return the reason. `unmerge_cells(cols, rows) -> usize` removes the shown blocks it touches.

**Old and new files.** `.argos` stays FORMAT_VERSION 1 and the project structs accept unknown fields. An old project opens without merges. An older Argos shows every cell and value and drops the merges when it saves; no value is lost.

### Hooks

All in `notes.rs`, each **before** the function's early return for "no notes", next to the `formulas_*` call:

- `remap_note_columns`: new ids replace old; a deleted column leaves the block; a block with one cell left goes.
- `notes_insert_rows(columns, at, count)`: `at <= row` moves the block, `row < at <= last_row` enlarges it. `notes_delete_rows`: shrinks, moves up, or removes it. If the edit reaches the block (`at <= last_row`, `rows.start <= last_row`) and `columns` holds only some of its columns, the record goes.
- `notes_reorder_rows(columns, order, rows)`: leave a block alone when none of its columns move **or `order` keeps each of its rows in place** (a sort restricted to other rows passes the whole order). Otherwise keep it only if all its columns are reordered and its rows are next to each other in the same order afterwards; a dropped row or partial columns remove the record. Build the inverse order once, not per block.

Sort Columns and Reverse Order call the hook column by column (`analysis.rs:4802`, `sheetops.rs:434`), so a block of several columns whose rows move always goes there. That is right for Sort Columns, and accepted for Reverse.

Callers: `sheetops.rs:214,247,393,434`, `analysis.rs:4759,4802,4861`. One path does **not** go through `remap_note_columns`: `duplicate_sheet_without_data` (sheet_tab.rs:246). Clear the merges there, as in `without_data.rs`. `book_template.rs` and `clear_sheet` keep them. Copy Columns, Mirror Sheet and Filter to a new sheet build new sheets and carry none.

## Selection: change one place, not ten

Many functions read `Sel::Cells { anchor, end }` directly: `target`, `cell_rows`, `cond_range`, `sel_span`, `cell_look`, `freeze_counts`, `step_in_block` (grid.rs), `formula_block` (formula_bar.rs:30), `worksheet_selection` (live/context.rs:172), `follow_formula_pick` (app.rs:8040). So the grown rectangle must be what `sel` holds:

- `select_cells` (grid.rs:358) replaces a covered corner by its block's top-left cell. If both corners are then the same cell, that cell is the selection (`anchor == end`, as for any single cell). Otherwise it grows the rectangle and stores its corners in `sel`, keeps the cell where the user started in `active`, and stores the two cells the user pointed at in a new field `BookUi::pointed: Option<((usize, usize), (usize, usize))>`. `selected` takes the grown columns.
- Extending uses `pointed` in place of `sel`: Shift+click and dragging in `body_cell` (2674, 2682), `origin(extend)` and `extend` in `handle_keys` (3665, 3734). So a selection can shrink again. Dragging compares the slice's top-left cell with `pointed.1`, not with `sel`. `reveal_target` follows `pointed.1` while the active cell is the starting cell. Every other change of `sel` clears `pointed`.
- `repair` (435): when the selection cuts a block or is a covered cell (after Undo, Redo or an edit), call `select_cells` again. Only then: it resets the active cell, and Tab through a block of cells edits on every step.
- Keep the index in `BookUi`, keyed by revision and sheet like `fmt_cache`, refreshed at the start of `show` and of `handle_keys`. Calls from `app.rs` between two frames may see an old one; `repair` corrects that.
- Keys: moves right or down start from the far edge of the block, in `handle_keys` **and in the end of `edit_cell` (3370)**. Without the second, Enter in the editor of a merged A1:A3 goes to A2, which is A1 again, and the user is stuck. `step_in_block` skips covered cells (loop with a stop after one round).

## Code places

- `actions.rs`: `CellOp::ToggleMerge`. `menus.rs:2702`: `keyed("Merge cells", ctrl(Key::R), Cmd::MergeCells)`; `resolve`; new `MenuContext::merge: bool` filled in `book_ctx` (grid.rs) and `menu_context` (app.rs); the other two literals (`graph_view.rs:2133`, `menus.rs:5188`) get `false`.
- New `crates/app/src/app/merge_cells.rs`: the action and its messages. New `crates/app/src/merged_view.rs`: rectangle of a block, one slice, the mark.
- `cell_op` (app.rs:4861): Insert and Delete on a single merged cell take the block's full columns and rows.
- `clipboard.rs` `paste_table` and `CellOp::PasteLink`: see Paste. Put `merges_removed` in `PasteReport`.
- Find (`dialogs/find.rs`, app.rs:9836, 9880): `search` starts from `active_cell`, and a hit on a covered cell selects the block's first cell. **Find Next would then find the same covered cell for ever, and Replace would change the first cell instead of the found one.** Keep the last hit in the dialog (`FindDialog::hit: Option<(cell found, cell selected)>`); start and replace from the found cell while the selected one is still the active cell. Say `The match is in B4, hidden under the merged cell A3`. `go_to_found` (app.rs:6473, notes) needs only the message.
- `dialogs/worksheet_fonts/resize_cells.rs` `plan`: leave all cells of merged blocks out.
- `excel/write.rs:149` `write_sheet`; `opj/write/mod.rs` counter (~224), count (~531), warning (~1049); `sheet_print.rs` `draw_page`.

### Drawing: slices

Each visible cell of a block draws the whole block, clipped to its own rectangle: fill, text, objects, selection frame and mark of the top-left cell, laid out in the block's rectangle. No grid line inside the block. Every slice reacts to the mouse as the top-left cell (selection, double click, menu, tooltip); its egui id stays its own. This keeps the virtualised rows, frozen panes and hidden columns working, because no cell draws outside itself.

- `body_cell` needs the row geometry, which it does not have now. Replace its argument `overlay: bool` by a small `&CellPlace { overlay, heights: &RowHeights, shown: Option<&[usize]> }` and pass it at all four calls (two in the table, two in `frozen_overlay`). Block rectangle: widths from `column_px` of its shown columns; heights from `heights.offset` of its shown rows (binary search in `shown`); both relative to the slice's own cell.
- Use a child ui with its own clip and report only the part inside the cell to the table, as the floating text does (`ui.expand_to_include_rect(... .intersect(rect))`). A larger child would widen the column.
- Only the block's first visible slice gives its text to a screen reader; the others paint without a label. egui caches the text layout, so no cache of Argos's own is needed.
- `covers_float` (grid) and the `filled` closure of `float_room` (print) also stop at a block; text inside a block does not float.
- The editor opens in the block's first visible slice and is as wide as the visible part of the block from there.

Vertical place of the text: middle of the block, as in a tall row. Not measured.

### Print and pictures (`crates/core/src/sheet_print/merged.rs`, called from `draw_page`)

On each page a block is the box of its printed cells on that page. After the page's grid lines (they run across the whole page) put a fill over the box, white or the cell's own, and its four border lines; skip its cells in the fill and text loops; put the text into the box on the page that holds the first cell, as `PrintOp::Text` or `CellText`. Centring within the page's part needs no clipping. If the first cell is not among the printed cells (an image of a selection asked for by another program), its cells print one by one.

## What happens in each existing feature

| Feature | Behaviour |
|---|---|
| Typing, F2, Formula Bar, note, Copy, Cut, Clear, Format Cells, Mask on one merged cell | act on the top-left cell only (documented for editing). Cut and Clear say how much stays covered |
| Selecting a range | grows until it cuts no block |
| Copy, statistics in the status bar, Fill Column With, Mask, Cut, Clear, formats on a range | all cells of the range, covered ones too. The message of Copy, Cut and Clear names the number of covered values. Ctrl+Enter in the editor (`CellOp::Fill`) and Fill Block leave covered cells alone |
| Paste, Paste Transpose, Paste Link | when a pasted cell would be covered, that record is removed in the same undo step, also one that does not show at the moment (its rows are filtered, say), and the status says so. Pasting one value on a merged cell keeps the merge. The clipboard never carries merges |
| Insert / Delete (cells or rows) | on one merged cell they act on its full size, so its columns stay in line; Delete says how many covered values went with it. If only some of the block's columns move (a formula column is left alone), the block is un-merged; the status says so |
| Sort, Reverse | see Hooks. The status says how many blocks were un-merged (compare the number of records before and after) |
| Insert, move, swap, hide columns; row filter | the rules under Data model: shown one by one while they do not fit, merged again when they do |
| Set Column Values, imports into the sheet, Replace All, analysis results, Copy Columns, command line and MCP edits | write into covered cells as into any cell; the mark appears |
| Plots, fits, statistics, formulas, `Sheet1!B3`, cell links, named cells, text and CSV export | unchanged: they read the cells |
| Conditional formats, manual formats | the top-left cell's look is drawn. Formats of covered cells are kept and return on un-merge |
| Page Break Preview | lines stay where the pages break, also through a block |
| .xlsx export | for each shown block `merge_range` with empty text first (it refuses one cell and overlaps, which the index excludes), then all values as ordinary cells, so a program reading the file gets every value. Warning in the export report with their number. How Excel itself shows such a file was not tried |
| .xlsx import; .opj and .opju import | unchanged: values, no merges |
| .opj export | values only; new save warning `N sheet(s) have merged cells, which the project file written here does not hold; every value is written.` The `.opj.argos` companion keeps them |
| Re-Import into the sheet | drops merges, as it drops cell formats and notes |
| Duplicate, Append Project, Save Window As | merges follow the new column ids through the hook |
| Undo, Redo | snapshot of the project; nothing extra |

## Order of work

1. `merged_cells.rs`, field, index, hooks, unit tests.
2. Paste rule, `.xlsx` and `.opj` writers, their tests. Commit.
3. Selection and keys, command, menu. Drawing. Find.
4. Print and pictures. Look once at a screenshot of the grid with frozen panes, and at one exported PDF page.
5. Spec section "Merged cells" in `docs/spec/workbook-model.md`, brief in `docs/tasks/`.

## Tests

**Core:** merge keeps every value bit for bit; overlap, 1x1 and missing columns in a file are ignored; a new merge over a record that does not show replaces it; `grow` with two staggered blocks; insert above, inside, below; delete part, all, first row; partial columns un-merge; a sort that keeps, one that breaks, and one of other rows that leaves a block alone; swapped columns show one by one and swapping back merges again; hidden first column and filtered first row; ids after Duplicate and Append; none after Duplicate Without Data; JSON without the field opens, and a sheet without merges writes no field; the index over a 100 000-row block is built once per revision.

**IO:** `.xlsx` written with a merge and read back has all values in place; `.opj` save gives the warning and all values.

**UI** (`crates/app/src/app/ui_tests/merge_cells.rs`): Ctrl+R merges and again un-merges, one undo step each; grey for one cell, a label and a column; Ctrl+R in a graph still rescales; a click on the last cell of a block selects the first, typing changes only it, Enter then leaves the block downwards; Right from a block goes to the column behind it; Shift+arrows grow and shrink over a block; paste over a covered cell un-merges and says so; Delete on a merged cell keeps the neighbouring columns aligned; Find Next goes on after a covered hit and Replace changes the found cell; covered text is not on the screen, and is after un-merge; column widths are the same before and after a merge; with frozen panes and a hidden middle column the block is still one.

**Print:** a page has the first text once and no covered text; a block across two pages shows no covered value on the second.

## Left out

Merging label cells; Origin's dynamic merging of equal neighbours; whole columns; a Style toolbar button; merges in `.opj` and from `.xlsx`; an MCP or command line command.

## Corrections after review

- Selection: the grown rectangle is now stored by `select_cells`, because at least ten functions in four files read the corners directly and the first list missed `cell_rows`, the Formula Bar's Fill Block, the live context and the formula pick.
- Find Next would have looped on a covered hit and Replace would have overwritten the visible cell. Now specified.
- Enter and Tab at the end of editing would have stayed in the block. Now specified.
- A new merge over a record hidden by the filter would have been ignored; a paste under one would have been covered later. Both now remove the record.
- `body_cell` has no row geometry; the first brief said none was needed.
- Duplicate Sheet Without Data does not use the id hook; merges are cleared there.
- Sorting other rows passes the whole order to the hook and must not un-merge.
- Swapped columns no longer count as merged, so a swap cannot put another value on top unasked.
- Covered notes, pictures, graphs and formulas count for the mark, not only values. The count is made once per revision.
- Contradiction about Fill removed. Print simplified: no clipping, text in the page's part of the block. Own text cache dropped, egui has one.
- Evidence: un-merging a range since 2018b is documented for the toolbar button, not for the key.

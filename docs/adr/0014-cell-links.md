# ADR 0014: Cell links (Paste Link) as per-cell references kept in step by the document

Status: accepted (2026-11-20, Windows). Task T211 (B5).

## Context

Origin's Edit > Paste Link, Paste Link Transpose and Remove Links (and the same items on a data cell and
a column header) make worksheet cells that show other cells: a linked cell follows its source when the
source changes. PLAN.md (B5) asked for a decision on the link model before building, because Argos had
no cell that "shows another cell": every value lives in its column's data, and formulas exist only per
column (Set Column Values). Origin's own storage (cell formulas such as `=[Book1]Sheet1!B2`) and its
exact paste rules could not be measured (Origin COM was unavailable on 2026-11-20).

Facts from the code:

- Plots, analysis, export and formulas read `Column::data` only. A link that lives only in the display
  would leave all of them seeing the old value.
- `Document::edit` already brings derived data up to date inside the undo step of every edit
  (`recalculate_since` for formula columns, `update_analysis_links` for recalculating analyses).
- Column ids are unique in the project, and every operation that gives columns new ids or deletes them
  goes through `Worksheet::remap_note_columns` (also used by T194, T200, T202 and T205 for cell objects).

## Decision

1. A link is a record on the target sheet: `CellLink { column, row, source, source_row }`, at most one per
   cell, saved with the sheet (`cell_links`, serde-default, absent when empty). The source is any cell of
   the project, named by its column id and row.
2. The value is copied, not computed on read: `Project::refresh_cell_links` writes each source cell's
   value into its target cell (numbers exactly, text as text, a missing source as an empty cell), only
   where it differs. `Document::edit` runs it before the formula and analysis recalculation, and again
   after them when those changed a source, all inside the same undo step. Everything that reads column
   data therefore sees linked values, and Undo restores source and links together.
3. Paste Link links the block last copied in Argos (Copy, not Cut) cell by cell, from the clicked cell
   down and right; Paste Link Transpose swaps rows and columns. Cells that would fall right of the
   sheet's last column are left out (with a message). Remove Links drops the links of the selected cells
   (or whole selected columns from the column header) and keeps their values. Typing into a linked cell
   replaces its value and drops its link.
4. Links follow column re-ids and deletions through `remap_note_columns` (a deleted target or source
   column drops the link). Workbook templates drop links. `.opj` and other exports write the values only.

5. (2026-12-23) Links follow rows. The target row moves where notes and cell formulas move
   (`notes_insert_rows`, `notes_delete_rows`, `notes_reorder_rows`). Those functions also note the move on
   the sheet (`row_moves`, never saved), because the source can be on any sheet; `Document` takes the moves
   after each edit and moves the source rows before the links are refreshed. A link whose source is gone, or
   whose cell the edit wrote, ends. Before this a link kept its row number and wrote over the value of
   whichever row came to stand there.

6. (2026-12-24, T821) Everything that follows an edit runs in one place, `Project::follow_edit` (`settle.rs`): linked
   cells, cell formulas, calculated columns, mirrors and recalculating analyses are worked out in turn until nothing
   changes. The links of a chain are followed to their first source, so one round settles a chain of any length. When a few
   rounds do not settle it (a chain that comes back to the same columns row after row, or a circle), `solve.rs` works out
   the cells one by one, each after the cells it reads. The cells of a circle keep the values they had before
   the edit and the rest goes on from them; where circles share cells, the first one found keeps its values and the
   others are worked out from them. Where the columns read one another in a circle through a formula, the cells are
   worked out that way even when the rounds agree, for they can agree on other values than the ones before the edit. A
   formula names the first cell it lacks and runs again when that has its value, and the functions of a whole column
   (running sums, statistics) go on where they stopped (`Host::in_turn` in `argos-expr`), so a long column is read
   once and a circle that is found is one. The command line calls the same function after `analyze`.
7. (2026-12-24, T821) A cell takes its value from one thing: a link ends the cell's formula, a formula ends its link, and
   whatever else writes into the cell ends both. A project saved before that can have a cell with both; opening it drops
   the link. Re-Import ends only what stands in cells the file fills; opening a book that keeps its data out of the
   project file ends nothing.

## Consequences

- No new value kinds or lazy evaluation: links cost two passes over the links per edit (nothing when a
  project has none; about 0.1 s for 100,000 links; 0.5 s for 50,000 that form circles through a function of a calculated
  column of 100,000 rows, timed in an optimized build on 2026-12-24).
- A chain of links is right after the edit that changed its source, and a circle ends at once with its values kept
  (until 2026-12-24 a long chain needed more edits, and a circle copied values around at each one).
- Paste Link of the graph window (Origin's link of a picture) is not part of this and stays grey.
  (2026-12-22, T756: a graph's Paste Link now links text and tables to worksheet cells. It needs no record of
  this kind: the label's own text names the cell, graphing.md 17.11b. The linked picture is still not done.)

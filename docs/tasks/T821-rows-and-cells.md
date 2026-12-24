# T821: What stands in cells follows its rows and its writer

**Status:** done 2026-12-24, **not measured** (nothing here was tried in Origin; every rule is Argos's choice). Four
older faults of worksheet rows and cells, found by the review of the linked cells (T211, T756):

- Graphs, sparklines, pictures and arrows in cells move with their rows (insert, delete, sort, reverse, filter in place).
- Whatever writes into a formula cell ends its formula and stays: Paste, Fill, Clear, Cut, Replace, Set Column Values,
  Clear Worksheet, Re-Import and the rest. Before, only typing and a pasted block did.
- A chain of linked cells is right after the same edit, also through calculated columns, mirrors and cell formulas; a
  circle of links keeps its values.
- Sorting or filtering a mirror away from its source is refused with a message that names the source sheet; so is sorting
  by a calculated column whose rows would stay.

**Size:** M. **Source:** review of T211 and T756.
**Spec:** `docs/spec/workbook-model.md` 13g-1 (mirrors), 13j ("Rows that move"), 13j0 and 13u;
[ADR 0014](../adr/0014-cell-links.md), decisions 6 and 7.

## How

- `cell_rows.rs`: one place moves everything that stands in a cell; every command that moves rows goes through
  `notes_insert_rows`, `notes_delete_rows` or `notes_reorder_rows`.
- `cell_writes.rs`: `Worksheet::cells_written` for commands that write; after each edit the document also compares each
  formula cell with the value its formula had put there. That value is not saved, so files are as before.
- `settle.rs`, `solve.rs`: `Project::follow_edit` works out everything that follows an edit. `Document` calls it inside the
  undo step, and `argos analyze` before it saves a project.
- `Project::columns_that_move` (`sheetops.rs`): what a sort or filter moves, for the window, the command line and the MCP
  server.

## Tests

`cell_rows::tests`, `cell_writes::tests`, `settle::tests` and two in `copy_columns::tests` (core); `ui_tests::rows_and_cells`
(app); `analyze_manip` (command line); `executor` (MCP server).

## Left

- A comparison with Origin itself.
- Re-Import keeps no cell formulas of an Excel file, as it keeps no column formulas: the values are the file's.
- A calculated column that reads another sheet stays when the sheet is sorted or filtered, so its rows then stand beside
  other rows of the user's columns, as its formula says; nothing tells the user so.

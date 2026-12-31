# T821: What stands in cells follows its rows and its writer

**Status:** done 2026-12-26, **not measured** (nothing here was tried in Origin; every rule is Argos's choice). Four
older faults of worksheet rows and cells, found by the review of the linked cells (T211, T756):

- Graphs, sparklines, pictures and arrows in cells move with their rows (insert, delete, sort, reverse, filter in place).
- Whatever writes into a formula cell ends its formula and stays: Paste, Fill, Clear, Cut, Replace, Set Column Values,
  Clear Worksheet, Re-Import and the rest. Before, only typing and a pasted block did. Re-Import ends only what stands in
  cells the file fills, and says how many.
- A chain of linked cells is right after the same edit, also through calculated columns, mirrors and cell formulas; a
  circle of links or formulas keeps its values (where circles share cells, enough of them to open all).
- A book that keeps its data out of the project file keeps its links and formulas on opening.
- Each cell with `=rnd()` or `=grnd()` has random numbers of its own.
- In a Text & Numeric column a linked number written as text counts as that number (`5`, `2.50`), whatever the column's
  format, also one with an exponent (`1E15`, `1e5`); a text that looks like a code (`007`, `nan`) stays the same text.
  Turning such a column into a Numeric one reads its texts as numbers, as for a Text column.
- Masking or unmasking a cell and Disable Masking reach calculated columns, mirrors and analyses at once, only where
  a cell of the data changes between a value and missing. A saved mirror of a masked source opens with the same values.
- Appended, duplicated and templated windows keep their mirrors, linked cells, named cells and graphs on their own
  columns (13g-1, "New ids"); appended ones also their comments and view modes.
- Sorting or filtering a mirror away from its source is refused with a message that names the source sheet; so is sorting
  by a calculated column whose rows would stay.
- Leftovers of the window and template work, done 2026-12-31 (not measured; Argos's choices): Save Window As keeps the
  matrix book of a contour, heat map or surface graph, the window comments and the graph's view mode; graph templates
  refuse vector, stock, Piper, Sankey-family, contour and heat map plots (and a template saved before that, on plotting),
  and drop the slicer, browser and slope annotations.

**Size:** M. **Source:** review of T211 and T756.
**Spec:** `docs/spec/workbook-model.md` 13g-1 (mirrors), 13j ("Rows that move"), 13j0 and 13u;
[ADR 0014](../adr/0014-cell-links.md), decisions 6 and 7.

## How

- `cell_rows.rs`: one place moves everything that stands in a cell; every command that moves rows goes through
  `notes_insert_rows`, `notes_delete_rows` or `notes_reorder_rows`.
- `cell_writes.rs`: `Worksheet::cells_written` for commands that write; after each edit the document also compares each
  formula cell with the value its formula had put there. That value is not saved, so files are as before.
- `settle.rs`, `solve.rs`: `Project::follow_edit` works out everything that follows an edit. `Document` calls it inside the
  undo step, and `argos analyze` before it saves a project. `Host::in_turn` (`argos-expr`) lets the functions of a whole
  column go on where they stopped.
- `Expr::row_reads` (`argos-expr`), `Project::row_sources`: the columns a formula reads row by row, which decide whether
  its values belong to rows.
- `Project::fill_book_data` and `settle_read_books`: the data of a book read again on opening.
- `Project::columns_that_move` (`sheetops.rs`): what a sort or filter moves, for the window, the command line and the MCP
  server.

## Tests

`cell_rows::tests`, `cell_writes::tests`, `settle::tests`, and some in `cell_formula`, `cell_links`, `column`,
`copy_columns` and `reimport` (core); `rows` and `tests_in_turn` (expr); two in `project_file::tests` (io);
`renumber` (core, `tests/it`); `ui_tests::rows_and_cells` (app); `analyze_manip` (command line); `executor` (MCP server).

## With the comparisons with Origin

The branch was merged on 2026-12-25 with the comparison runs of `origin-pool`. Nothing they measured concerns links, cell
formulas or what stands in cells, so those rules stay Argos's choice. Where they measured something that this task had
decided or built on, the measurement holds:

- Re-Import keeps the formula of a column that does not recalculate (this task had left it to go, as before), and masks
  and links end only in the columns that the file fills, a wider Excel file's new columns among them.
- Copy Columns to with Copy Data off empties the destination column, so its links and cell formulas end.
- `lookup` compares texts and takes the largest key not above the one looked up, so a cell needs the whole key column;
  a link from the key column to the result is a circle. `sum` adds plainly, `diff` has one value less than its rows, and
  the functions of a column take calculations (`sum(col(A)*2)`), which `solve.rs` works out row by row too.

## Left

- A comparison with Origin itself.
- Re-Import takes no cell formulas from an Excel file: the values are the file's.
- Opening a book that keeps its data out of the project file does not say when the file grew over a cell formula or
  link (a total below the data): the formula stays in place of the file's value until the next Re-Import. The project
  keeps neither the data nor its length, so a warning could not tell this from a formula the user put over a value.
- Sorting a column whose formula fills only some rows sorts the user's own values below them too, and the formula then
  writes over what comes to stand in its rows. It did so before this task.
- A calculated column that reads another sheet stays when the sheet is sorted or filtered, so its rows then stand beside
  other rows of the user's columns, as its formula says; nothing tells the user so.
- A function that works its columns out as a whole (`movavg`, `sort`, `interp`, `countif` and the others of T808) reads
  all of its columns' cells, as `rank` does. A link from one row of its result to another row of the column it reads is
  therefore taken for a circle and keeps its value.
- Older faults found on the way, not part of this task: a masked cell in a circle loses its value when it is unmasked.
- `shift(col(A)*rnd(), -2)` draws other random numbers cell by cell than normally, because its rows are worked out of order.
- Cell by cell, `lookup` takes a statistic as its option but no arithmetic on one (`-min(col(B))` is refused as a whole
  number). Arithmetic on a statistic as an argument of a column function is worked out for every row: slow, same values.
  `ss(col(A), col(B)[i])` counts as belonging to B's rows, and `ismasked(i, col(B)[3:6])` to none.

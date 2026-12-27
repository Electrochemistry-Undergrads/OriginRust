# T811: Pivot Table: Others, extra values and the user parameter position

**Status:** done 2026-12-25, not measured (nothing here was run in Origin).
**Size:** M. **Source:** the rows of `wpivot` left out by T124 and T276. **Spec:** `docs/spec/workbook-model.md` 13n.

## Goal

The last three parts of Origin's `wpivot` window: Combine Smaller Values, the Row and Column Source Extra Values, and
Put Column Info. to User Defined Parameters.

## Origin facts

OriginLab's wpivot reference (x-function/ref/wpivot), Pivot Table page (origin-help/wks-pivot-table) and Pivot Table
tutorial (tutorials/pivot-table), texts and pictures:

- `dir` None, Column or Row; `vmode` percent of grand total, percent of the reference row/column, top N of the total,
  top N of the reference; `refrow`, `threshold`, `label` (default "Others"). Only one side can be combined.
- The combined column is last and its label stands where the column labels go. Empty cells are 0.
- Extra values are separated by `|`, several sources joined by `_` (the dialog's own text). Categories missing from the
  data show 0 for count and sum, missing for min and max.
- The tutorial (30 percent, three categories, one above it) keeps Bikes and "Other Smaller Items". With the data
  filtered to Bikes alone there is no such column. With "Accessories|Clothing" as extra values both stay listed and the
  Others column stays, empty (zeros).
- `pos` 3 writes the column information into a user parameter row; `udlabel` (G, L, C, U or a name) names that row.

## What it does now

- Window (Worksheet > Pivot Table...): Combine Direction, Mode, Reference Row or Column, Percent or Top N, label; both
  Extra Values boxes; Column Info Position "User Defined Parameters" with From Column and, for a custom one, its name.
  Nothing in the window is greyed any more.
- `argos analyze pivot` with every option; MCP `analyze` with `tool: "pivot"`. Before this there was no command.
- Small is decided on totals over all records of the category (as T276 measured for totals), and the Others column
  applies the method to the records combined, so a Mean is the mean of those records.
- `crates/core/src/pivot.rs` `build` now returns an error for a rule it cannot apply.
- A Mean, Minimum or Maximum over no data is missing, not infinite.

At the threshold the pages disagree: the wpivot reference merges totals "less than" the percent (an equal one stays),
the Pivot Table page and the tutorial list those "exceeding" it (an equal one would be merged). Argos follows the
reference.

Argos's own choices (the pages say nothing): ties of Top N by label; a category without a value is small in the percent
modes, ranks last in Top N and sorts last; percent of a zero total is refused, also a Sum or Mean whose values cancel
to rounding noise; the `udlabel` reading (it names the row, the row holds the column keys) and its default, the column
source's Long Name. The command line and MCP refuse an option the chosen settings would not use.

## How it was checked

- `crates/core/tests/it/pivot_combine.rs`: 40 tables (five methods, four modes, rows and columns) against pandas with the
  merge done by relabelling the records (`tools/pivot-combine-ref.py`).
- `crates/core/src/pivot.rs`: the tutorial's structure with our numbers, extra values, ties and threshold, refusals,
  several row sources and the parameter row.
- `crates/cli/tests/it/analyze.rs` (every option, negative labels, refusals), `crates/app/src/app/ui_tests/cond_format.rs` (typing into the window) and a test of the
  MCP call in `crates/mcp/src/tools.rs`. Looked at screenshots of the window and of a result sheet.

## Left

- Several column sources (`col` takes more than one column in Origin).
- Plots of the result inside the sheet, and recalculation (the pivot table is not linked to its source).

## Not measured

The threshold at equality, ties of Top N, the empty Others column next to extra values, what `udlabel` puts where, and
whether Origin judges a Mean table by the records' means or the cells'.

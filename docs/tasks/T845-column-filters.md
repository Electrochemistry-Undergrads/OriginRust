# T845: A data filter for each worksheet column: numbers, dates and texts, several at once

**Status:** claimed 2026-12-31 (cloud session, `claude/brave-mccarthy-duh05r`; taken over after 48 hours without edits).

Size: M

## Goal

Each worksheet column can have its own data filter, chosen in a window without writing a formula: numbers (equals, less, greater, between, top or bottom N), dates (equals, before, after, between) and texts (tick the entries to show).
The rows that pass **every** filter show. The formula filter of today (T10) stays and works together with them.

## Origin facts (not measured)

Page: docs.originlab.com/origin-help/wks-datafilter/
- [documented] A filter belongs to a column. Its icon's menu has for numbers: Equals, Less Than, Greater Than, Between, Top 10, Bottom 10 (by items or percent), Custom Filter; for dates: Equals, Before, After, Between, Custom Filter;
  for Text, Month and Day of Week columns: a list of the entries with their count and a tick for each.
- [documented] Simple filters take a second condition with And or Or. Enable Filter switches one column's filter off and keeps it. Clear Filter removes it.
- [documented] Edited data is filtered again only by Reapply. The Filter label row shows the condition, for a text filter the entries shown (at most 50 characters), a disabled one with "off" before it.
- [documented] Hidden rows are left out of plots and analysis by default (Ignore Hidden Rows).

**Argos's choices**
- Filters of several columns, and the formula filter, are joined by And (the page does not say how Origin joins them).
- A missing value passes no number or date condition (as T687 measured for `wxt`). In a text filter the empty cell is an entry "(empty)".
- Top N keeps every row that ties with the N-th value. N percent = that share of the values, rounded up, at least 1.
- A date typed without a clock means the whole day: Equals is that day, After is later than its end, Before is earlier than its start, Between includes the last day.
- Texts are compared exactly, upper and lower case differ. An entry that appears later in the data is hidden until it is ticked.
- Masked cells are filtered by their values like others.

## What the code has

- `crates/core/src/rowfilter.rs`: `RowFilter {condition, enabled, keep}` in `Worksheet::filter` (`worksheet.rs`); `Project::{set_row_filter, reapply_row_filter, remove_row_filter}`; `Worksheet::filter_row_text(position)` (the Filter label row).
  Grid, plots, analysis, printing and copying read only `sheet.filter` and its `keep`. **Leave `RowFilter` as it is** (about 15 places build it field by field) and leave all these readers alone.
- `Worksheet::remap_note_columns` / `remap_cell_graph_columns` (`worksheet.rs`): every new numbering and every deletion of columns goes through it. `sheet_tab.rs` (~282, copy of a sheet without data) calls the `remap_*` of formats itself.
- `without_data.rs` sets `sheet.filter = None`. `sort_*` in `sheetops.rs` / `analysis.rs` and row insert/delete call `reapply_row_filter`.
- `crates/app/src/dialogs/row_filter.rs` (`RowFilterDialog`, "Worksheet Filter": formula and presets), `menus.rs` `filter_menu`, `app.rs` ~3845 `Action::{RowFilterDialog, ToggleRowFilter, ReapplyRowFilter}`.
- `argos_core::datetime::parse` reads dates; `Column::shown_text(row)` is the text of a cell; `NumberFormat::meaning()` says what a column's numbers are.

## Steps

1. **core**, new file `column_filter.rs`:
   ```rust
   pub struct ColumnFilter { pub column: ColumnId, pub enabled: bool, pub test: ColumnTest }
   pub enum ColumnTest { Compare { days: bool, first: Part, second: Option<(Join, Part)> }, Top { n: f64, percent: bool, bottom: bool }, Entries(Vec<String>) }
   pub enum Part { Equals(f64), Less(f64), Greater(f64), Between(f64, f64) } // Between includes both ends
   ```
   `Join`: And, Or. `days`: the values are whole days, so v stands for v up to, not including, v + 1 (Equals: v ≤ x < v+1; Less: x < v; Greater: x ≥ v+1; Between a, b: a ≤ x < b+1).
   For a date typed with a clock `days` is false; if one of the values has a clock, all are taken as instants. The window reopens from these stored values.
   `ColumnFilter::keep(&Column, rows) -> Vec<bool>`, `text(&Column) -> String` (for the Filter row: `> 5`, `2 ≤ x ≤ 6`, `Top 3`, the entries joined by ", " and cut at 50 characters).
   `Entries` compares `shown_text`, so Month and Day of Week columns work.
2. **core.** `Worksheet::column_filters: Vec<ColumnFilter>` with `#[serde(default, skip_serializing_if = "Vec::is_empty")]`, at most one per column. One function in `rowfilter.rs` works out `sheet.filter.keep` = formula condition And every enabled column filter; `set_row_filter` and `reapply_row_filter` use it.
   With column filters and no formula, `filter` is a `RowFilter` with an empty `condition`; when the last of both goes, `filter` is `None`. An empty condition is never given to the formula reader (`set_row_filter` and the condition's part of `reapply_row_filter`); typed by the user it is refused as today.
   Setting a column filter turns the sheet's filter on and shows the Filter row when there was none, as `set_row_filter` does. "Enable/Disable Filter" still switches all of the sheet's filters. `remove_row_filter` takes away the formula and keeps the column filters.
   New `Project::set_column_filter(book, sheet, ColumnFilter) -> Result<usize /*rows shown*/, AnalysisError>` and `remove_column_filter`. Hook the remapping (also in `sheet_tab.rs`), `without_data`.
3. **core.** `filter_row_text`: a column's own filter under that column, `(OFF)` before it when it or the sheet's filter is off; the formula's text as today; both: joined by "; ". With an empty condition nothing, also no `(OFF)`, may appear under the first column because of it.
4. **app**, new `dialogs/column_filter.rs`, window "Data Filter - A(X)": what it offers follows the column (number; date or time; text, month, weekday; Text & Numeric gives a choice between numbers and entries).
   Numbers and dates: Formula Type (the names above), Value or From/To, second condition None/And/Or. Top/Bottom: number, Items/Percent. Texts: a list with Entry, Count, tick, Select All, Clear All. Box "Enable Filter". Buttons Remove, OK, Cancel. A line "N of M rows show" for the present choice.
   Open it by Column > Filter > "Column Filter..." (also in the column's right-click menu) for one selected column, and by a double-click on the column's Filter label cell. The other three menu entries stay; "Add or Remove Filter" must open with its usual start text when the condition is empty.
5. **docs:** workbook-model.md 13 (new paragraph; take "one filter per sheet" out), parity row "Row filter", task row and brief. The `.opj` writer's note about dropped filters already covers these (`filters_dropped` looks at `filter.is_some()`): add a test.

## Refusals (red line in the window, nothing changes, no undo step)

A value that is not a number or date; From above To; N not above 0, percent above 100, N items not whole; no entry ticked ("no row would show; tick at least one entry"); more than 10,000 different entries ("use a formula filter"). A filter that hides every row for another reason is allowed, as today.
There is no CLI or MCP command: the formula filter has none for hiding either. `argos analyze filter` and MCP `filter_sheet` (they remove or copy rows) stay as they are.

## Reference numbers (worked out by hand, Top 3 and Bottom 3 also with pandas)

A = 4, 9, 1, --, 7, 9, 3, 6, 2, 8 (rows 1 to 10):

| filter | rows shown |
|---|---|
| > 5 | 2, 5, 6, 8, 10 |
| 2 ≤ x ≤ 6 | 1, 7, 8, 9 |
| < 2 or > 8 | 2, 3, 6 |
| Top 3 | 2, 6, 10 |
| Top 1 | 2, 6 |
| Bottom 3 | 3, 7, 9 |
| Top 20 % (9 values, 1.8 up to 2) | 2, 6 |

With B = a, b, a, b, a, b, a, "", b, a: A > 5 And entries {a} give 5, 10; A off gives 1, 3, 5, 7, 10.
Dates 2026-11-10 23:00, 2026-11-11 00:00, 2026-11-11 18:00, 2026-11-12 00:00: Equals 2026-11-11 gives rows 2, 3; After 2026-11-11 gives 4; Before gives 1.

## Tests (each fails without the change)

- core: the tables; two filters, one off; with a formula filter too; removing in both orders; sort and row insertion keep it right; deleting the column drops its filter and the rows come back; Duplicate Window, sheet copy and appending a project carry the filter to the *new* column ids; a plot and column statistics skip the rows (`shown_values`, `values_of`).
- Saving: a round trip; a sheet without column filters writes no `column_filters`; a file with the old `filter` alone loads and filters as before.
- Window, with real clicks: menu > choose "Greater Than", type 5, OK, the grid lacks row 1, one Undo brings it back; tick list; a refusal stays open; double-click on the Filter cell opens it with the present values.

## Must stay unchanged

Everything of a sheet without column filters: file text, Filter row, menus' names, `RowFilter`, the measured comparisons with missing values.

## Left out

The filter icon in the column head with its colours and the "needs reapply" mark, x-expressions per column, Before Condition Script, saved filters, Copy and Paste Filter, writing filters to `.opj`, categorical ticks closing up.

## Files, and what it must not run beside

core `column_filter.rs` (new), `rowfilter.rs`, `worksheet.rs`, `sheet_tab.rs`, `without_data.rs`, `lib.rs`; app `dialogs/column_filter.rs` (new), `dialogs/row_filter.rs`, `actions.rs`, `app.rs`, `menus.rs`, `grid.rs` (only the double-click on the Filter cell).
Not beside T813 and T814 (grid, worksheet) and "Letters in open menus". T842 also edits `core/column.rs`, which this task only reads.

## Done when

The tests pass, a picture shows the window over a filtered sheet, the docs rows are changed.

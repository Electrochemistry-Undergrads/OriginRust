# Brief: worksheet corner menu, Filter and Parameters (B6)

> Filter is already built (T92, workbook-model 13i). Do not build it again; only Parameters remains.

> Draft of 2026-12-23 for **T816**, claimed by `claude/relaxed-shannon-2v6slz`. Written from the code at f922e686 and Origin's public
> documentation; nothing was measured in Origin and the draft had no full second review. Use or ignore it, and
> delete this file when the task's own brief exists.

**Verdict:** build a smaller slice. **Filter:** build (S). **Parameters:** stays grey until it is measured.
**Line numbers** are those of commit f922e686. T754 and T756 move code in `grid.rs`; find a place by its function name. Do it before the Merge cells task.

## Goal

View > Filter in the menu of the worksheet's corner shows a label row with the sheet's filter condition, so that the user sees that rows are hidden and why. Today nothing in the grid's head says so.

## Evidence

Pages were read as web search extracts. docs.originlab.com itself could not be opened from here (host outside the session's allowed network).

**Measured (Origin 2016)**
- Order of the View submenu, and that Parameters and Filter are not ticked on a new sheet: `docs/spec/workbook-model.md` 13i (T92).
- Origin has built-in rows P1 to P10 apart from the user's rows: `docs/spec/matrices.md:145` (T726), `docs/spec/import-excel.md:91` (T715).

**Documented**
- Filter row: label character `F`, read only, shown when a column gets a filter, holds the condition; a double click on it edits the filter; `wks.labels(+EF)` and `(-F)` show and hide it (docs.originlab.com/origin-help/wks-datafilter/, /labtalk/ref/column-label-row-characters/).
- Parameters: built-in rows for extra facts such as temperature, off at first, editable, cannot be renamed, `P n`. The user's own rows are `D n` and have a separate show/hide button (origin-help/wksheaderrow-datasupportdisplay/, quick-help/customize-headerrow/).

**Unknown:** the exact text Origin writes in a Filter cell; the row's place in the grid; whether the row can stand empty; everything listed under Parameters below.

## Filter

### What the user sees

- The menu entry Filter is live and ticked while the row shows.
- **Automatic at first:** the row shows as soon as the sheet has a filter and goes with it, as the Sampling Interval row does. Switching it by hand fixes it on or off for that sheet. Old projects with a filter show the row when opened: that is the documented behaviour and hides nothing.
- The row stands after Sparklines and before Categories (Argos's choice). Title: `Filter`.
- Argos has one filter per sheet with a free condition; Origin has one per column. So the condition stands in every shown column whose cells it reads, for example `col(B) > 1.5` under B. If it reads none, or only hidden ones, it stands in the first shown column. It is therefore visible whenever the row is.
- A switched-off filter shows `(off) col(B) > 1.5`. Tooltip: the full condition and, when on, `37 of 120 rows are hidden`.
- Double click on any cell of the row opens the Worksheet Filter window (Column > Filter > Add or Remove Filter) with the present condition and the presets of that column. Copy copies the text. Cut, Clear and Paste change nothing and say `Change the condition in Column > Filter > Add or Remove Filter`. Typing, F2 and Backspace do nothing, as in the other read-only rows.
- Hiding the row does not switch the filter off.
- One undo step, "Worksheet view", as for the other switches.

### Data and files

- `SheetView::filter_row: Option<bool>` (sheet_view.rs:158, next to `sampling_interval`), serde default, not written when `None`.
- `ViewSwitch::Filter` with name `Filter`. `slot()` (sheet_view.rs:247) returns `None` for it as well, so `shows_view_switch` and `toggle_view_switch` (:276, :285), which treat "no slot" as Sampling Interval, need a `match` on the switch. **This is the trap of the task:** without it, Filter would toggle the Sampling Interval row.
- `LabelKind::Filter` in `cellformat.rs`, so the row can have a fill and font. An older Argos cannot read an unknown enum value: a project in which the user formatted that row would not open there. Therefore **do not offer formatting on this row** and do not add the kind to `FormatTarget`: `format_target` (grid.rs:819) refuses the row with a reason. `label_kind` (grid.rs:902) and `worksheet_layout.rs:64` still need a value; add the enum variant, and test that no saved file contains it.
- Old projects open. An older Argos ignores `filter_row` and shows no such row.
- `.opj`: the row numbers in `opj/grid_style.rs:26-31` have no known number for Filter; do not guess one. Any non-default view already gives a save warning (`opj/write/mod.rs:531`, text at 1051); it lists hidden rows only, so extend it with "or fix the Filter row on or off". An automatic row gives no view warning; the filter itself already has one (`filters_dropped`).

### Code places

- New `crates/core/src/filter_label.rs`: the text and the columns it stands under. Read the columns with `Expr::parse` and `data_columns()` (`crates/expr/src/ast.rs:430`) resolved as `formula.rs:114` `SheetHost::find` does (make a small `pub(crate)` helper there next to `eval_on_sheet`, :292), plus `cell_reads()`. A condition that no longer parses, or names a renamed column, falls to the first shown column. Return the whole answer at once (`filter_label() -> Option<FilterLabel { text, columns: Vec<ColumnId> }>`), so the condition is parsed once and not once per column. Keep it in `BookUi` by revision and sheet, like `fmt_cache`; Copy and Resize Cells may compute it anew.
- `actions.rs`: `LabelRow::Filter`. The compiler then lists the matches: `grid.rs:882` `label_rows`, `902` `label_kind`, `916` `row_title`, `929` `label_text`, `worksheet_layout.rs:64`, `live/context.rs:189` (`"filter"`), `app.rs:3352` `SetLabel` (nothing), 4861 `cell_op`.
- `label_text(column, row)` does not know the sheet and returns an empty text for Filter. `label_cell` (grid.rs:2172) takes the text from the cache, `cell_op` (app.rs:4891) from the core function. `resize_cells.rs:156`: leave the row out when fitting widths; a long condition would make a column very wide.
- Edit > Select... (T756) has a fixed list of label rows; leave Filter out of it.
- `grid.rs:2232` double click: `Action::RowFilterDialog { book, column: Some(column.id) }`. `2241` and `2262`: add to the read-only rows. Make one `LabelRow::is_read_only()` for both.
- `menus.rs:3509`: `switch(V::Filter)`. The View tab of Worksheet Properties (`dialogs/worksheet_fonts.rs:330-346`) edits the header, grid and page-break switches only, so Filter does not go there.
- `sheet_print.rs:60` has its own list of rows: leave Filter out. Print and pictures do not change.

### Interactions

| Feature | Behaviour |
|---|---|
| Reapply, Enable/Disable, Remove Filter | text or row changes in the same step |
| Hidden, moved, deleted, renamed columns | text placed again at the next revision. A renamed column no longer matches the condition (as today); the row then shows it under the first shown column |
| Selection on the row when it goes | `repair` (grid.rs:435) already clears it |
| Frozen panes, column width | as every label row; long text is clipped, tooltip has it all |
| Templates, Duplicate | the view is copied already. Duplicate Without Data drops the filter, so an automatic row goes with it |
| Masks, sort, plots, analysis | not touched: the row only reads the condition. After a sort the filter is applied again, as now |
| Format Cells, fonts and colours on a cell of the row | grey or a message with the reason, through `format_target`; its four callers already handle an error |
| MCP context | reports the selected label row as `{"kind": "filter"}` |
| Extra row changes where the data starts on screen | only on sheets with a filter; UI tests that click at fixed heights on such sheets may need new positions, not goldens |

### Tests

**Core:** automatic, fixed on, fixed off; toggling Filter leaves Sampling Interval as it was, and the other way round; JSON default and round trip; condition on one, two, hidden, no and renamed columns; no saved JSON contains the label kind.

**UI** (in `ui_tests/corner_menu.rs`): setting a filter shows the row under the right column; the menu entry is ticked, hides the row, rows stay filtered, undo brings it back; double click opens the window with the condition; typing and Clear leave the filter as it was, Copy gives the text; a disabled filter says `(off)`. `ui_tests.rs:3976` `the_corner_menu_lists_origins_view_switches` passes unchanged; add "Filter" to its list and check that it is enabled.

### Order of work

Core switch and label text with tests; `LabelRow::Filter` through the compiler's list; menu; UI tests; one screenshot; spec 13i (it lists Filter as grey) and the task brief.

## Parameters: stays grey

Origin's item is about its **built-in** rows P1, P2, ... Argos only has the user's named rows, which always show. Two shortcuts are wrong:
- Letting the item hide the user's rows: Origin has a different button for those, and data would vanish from view under a wrong name.
- Adding P rows by guess: the number of rows, their titles and where importers put values become part of the file format and are hard to change later.

**What to measure in Origin (about ten minutes):**
1. New sheet, corner > View > Parameters: how many rows appear, with which titles? Read `wks.labels()$` before and after.
2. Set `col(A)[P1]$="a"` and `col(B)[P3]$="c"`, switch the item off and on: one row, P1 to P3, or only P1 and P3?
3. Add a user row (`wks.UserParam1=1`) and repeat: does the item touch it?
4. With P1 and P3 filled and only one of them shown: is the item ticked?
5. After an import with `para1`, `para2`: do the rows show by themselves?
6. Save as `.opju`: which number stands for the row in the grid settings (`opj/grid_style.rs` knows 0, 1, 2, 14, 145, 146)?

With the answers it is an M task: `Column.system_params`, one `LabelRow` with a number, `P n` in formulas, and the places that already name the gap (`matrices.md:145`, `import-excel.md:91`).

## Left out

Parameters; one filter per column; Origin's filter mark in the column head; a printed Filter row; formatting of the row.

## Corrections after review

- Double click on the Filter cell to edit the filter, the read-only `F` row and its appearing with the first filter were found again in the public search extracts; the exact cell text was not.
- One function per column would have parsed the condition once per column and frame; now one result per revision.
- Typing cannot give a message where the brief wanted it (`start_editing_label` has no way to send one); it now behaves as in the other read-only rows.
- Fitting column widths to a long condition is left out.
- The existing corner menu test does not fail; the brief said it would.
- The `.opj` view warning speaks only of hidden rows; its text and when it appears are now exact.
- Edit > Select... of T756 has its own row list and was not mentioned.
- Parameters: verdict confirmed. The public pages say that the built-in rows are off at first, cannot be renamed, and are named Parameters, Parameters 2 and so on; how many the corner item shows is still unknown, so the six checks stay.

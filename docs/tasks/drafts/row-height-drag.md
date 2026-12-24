# Brief: drag the border of a row number to set the row height, double-click to fit

> Draft of 2026-12-23 for **T819**, claimed by `claude/admiring-cray-k6hgak`. Written from the code at f922e686 and Origin's public
> documentation; nothing was measured in Origin and the draft had no full second review. Use or ignore it, and
> delete this file when the task's own brief exists.

Verdict: **build**. Size M. Do this first of the "windows" group: it is the smallest change to grid.rs and
the split panes then draw it too. Line numbers are of commit f922e686; T754 and T756 move them. Function
names are authoritative, find code by name.

## Goal

A row gets its own height with the mouse, without the Worksheet Properties window. This closes the "Left"
line of T753 ("A direct way to set one row's height").

## What the user sees

- The pointer over the bottom edge of a row number becomes a vertical resize cursor. Dragging shows a dark
  line across the grid where the row will end, with the height in pixels beside the pointer. Releasing sets
  the height: one undo step, "Row height". Escape during the drag cancels it.
- A press on the edge without moving changes nothing, not even the selection.
- When the dragged row is one of several selected rows (or the whole sheet is selected), all selected rows
  that are shown get that height. Otherwise only the dragged row does.
- A double click on the edge fits the row, or all selected rows, to its text: one undo step, "Fit row height".
  Wrapped text gets all its lines at the column's present width. No column width changes.
- A row cannot be dragged lower than one line of its own largest font (see Limits).
- The edge is not there while Fit Sheet to Window is on (all rows then share the window's height), and not
  when the row header is hidden.

## Evidence

Documented by OriginLab (read as web search extracts on 2026-12-23; the pages could not be fetched here):
- Dragging a row header's border changes the height, of a single row at a time.
  https://docs.originlab.com/origin-help/arrange-wks/
- With more than one whole row selected (even rows that are not adjacent), dragging the bottom edge of the
  selection resizes all of them. FAQ-475, https://www.originlab.com/doc/Quick-Help/Resize-MultiColRow-WH
- Worksheet Properties > Miscellaneous > Resize Cells to Fit Content; -1 is automatic. Already built (T59, T753).
Reported, not documented:
- A double click on the lower border of a row number fits that row; `wrowheight -1` only resets it to the
  default. OriginLab forum, a user of Origin 9.1, https://my.originlab.com/forum/topic.asp?TOPIC_ID=22077
Unknown, so Argos's own choices, "not measured": that the edge of **every** selected row works, not only the
last one's; the preview line and readout; the smallest height; what a double click does with several rows
selected; whether the height is one undo step; rows a filter hides; whether label rows can be dragged.

## Data model and file format

No new field. The height goes into `Worksheet::row_sizes` (core worksheet.rs, runs of equal heights in grid
pixels), which Resize Cells to Fit Content writes today. Update that field's doc comment. So:
- Old projects open unchanged. An older Argos that knows `row_sizes` (T59) shows the heights; one that does
  not ignores the key and shows usual heights, no data is touched.
- Duplicate sheet and window, templates and Save Window As copy the whole sheet and carry the field.
  Re-import and Auto Refresh change the columns in place and keep it. Import with "replace sheet" takes the
  new sheet's (none) and so drops it, as it drops frozen panes; one undo step, unchanged here.
- `.xlsx` export writes no row heights today and still does not (Left out).

**Fix 1 with this task: a silent loss that exists today.** The `.opj` writer counts only `font_row_sizes` as
lost (io opj/write/mod.rs, `cell_formats_dropped`), so a sheet whose only extra is `row_sizes` is saved to
`.opj` without a warning and, if nothing else is lost, without a companion file: the heights are gone after
reopening. Add its own counter `row_heights_dropped` beside `frozen_dropped` (declaration, count and warning)
with its own sentence. Do not reuse the "retained font-grown" sentence (feature_tests.rs,
`retained_font_row_heights_alone_have_a_legacy_opj_loss_warning`, checks that it is absent).

**Fix 2: text that disappears on paper.** Print, PDF and worksheet images leave a cell's text and the row number
out **entirely** when an explicit row is lower than its font (`fits` in core sheet_print.rs `draw_page`), while
the grid shows it clipped. The minimum below prevents that only at the moment of the drag: a larger font given to
the row later, or a sort that moves larger text into it (formats move with the rows, heights do not), would still
make values vanish. So split the rule: rows made low by All Rows Height or by a saved Fit Sheet to Window
(`fixed_height`) stay as they are (a test in sheet_print.rs checks the omission at 10 %); for a row that is low
only through `row_sizes`, draw the text and the row number as `PrintOp::CellText` with `rich: false, wrap:
false` (T754), which is clipped to the cell. A core test and a plot test each.

**Fix 3: heights that stay behind.** `insert_rows` and `delete_rows` (core sheetops.rs) shift the heights only when
**every** column moved; a locked column (formula with recalculation) does not count as moved, so on a sheet with one
Set Column Values column the heights stay while the data moves. Shift them when every column either moved or is in
`columns` and locked, and at least one moved. Partial-column edits still leave them (existing test).

New in core worksheet_row_sizes.rs: `RowSizes::set_runs(&mut self, runs: &[(Range<usize>, Option<NonZeroU16>)])`,
runs sorted and not overlapping, `None` = no explicit height; **one merge pass**. Do not call `replace` per run:
it rebuilds the whole list each time, and a filter that hides every other row of 100,000 gives 50,000 runs.

## Limits

- Smallest height when dragging, per row: the smaller of (a) the height its fonts need and (b) the height it has
  now. (a) = `RowHeights::new(...)` as in `Layout::new`, without `font_row_sizes`, All Rows Height and
  `row_sizes`; keep it as `Layout::font_rows`, projected with `display` like `rows`. So a drag never makes text
  vanish, and a row that is already lower (All Rows Height, Fit, Resize Cells with Max Height) does not jump up.
  With several rows, each is held at its own minimum. Origin may allow lower rows: "not measured".
- Largest height by dragging: 4000 px. Fit is limited only by the field (65535 px), like Resize Cells.
- Heights are whole pixels (`round` for a drag, `ceil` for a fit).

## Code

New module `crates/app/src/row_resize.rs` (register in main.rs), under 350 lines:
- `pub struct RowDrag { sheet: usize, revision: u64, row: usize, grab: f32, height: f32 }`, held in `BookUi` as
  `row_resize: Option<RowDrag>`; `clear_selection` drops it. `grab` = pointer y minus the row's bottom at the press.
- `edge(ui, rect, row, state)`: the lowest 4 px of the row number cell (a third of the row when it is lower than
  12 px), `Sense::click_and_drag()`, `CursorIcon::ResizeVertical`, own id `("row_edge", r)`. Registered after the
  cell's own response so that it is on top. Give it the row number's context menu (and its `secondary_clicked`
  selection), or right-click stops working on those pixels. `drag_started_by(Primary)` creates the `RowDrag`,
  `double_clicked()` fits.
- **The drag lives in `BookUi`, not in the widget's response.** The row can scroll out of the drawn rows, and egui
  reports `drag_stopped` on Escape too. In `grid::show`, before the table: if the sheet or `doc.revision()` differs,
  drop the drag; if Escape is pressed, `consume_key` it and drop the drag (before any cell editor sees it: Escape
  would otherwise also discard text being typed in a cell); if the primary button is up, take the drag and push the
  action; else height = pointer y - `grab` - top of the row, with the top from `row_heights.offset(shown index)`,
  the scroll offset and the head (frozen rows: without the scroll offset), so wheel scrolling meanwhile is right.
- `preview(ui, state, body)`: the line and readout, painted after the table and the frozen overlay.
- `target_rows(state, sheet, row)`: the shown rows: `Sel::Rows` that holds the row, or `Sel::All`
  (0..`grid::shown_rows`), else the row alone.
- The action carries the finished fields, so app.rs needs no fonts or layout:
  `Action::SetRowSizes { book, sheet, sizes: RowSizes, font_sizes: RowSizes, label: &'static str }`. Push it only
  when one of them differs. Handler: one line in app.rs calling `crates/app/src/app/row_height.rs` (like
  no_data.rs), `doc.apply(label, ..)`.

New module `crates/app/src/row_fit.rs`: move `TextMeasure` (resize_cells.rs) here and add
`fitted_height(ctx, sheet, formats, columns, row, width_px) -> f32`. **Share only `TextMeasure`,
`grid::wrapped_height` and the 2 px margin** with `ResizeCells`; leave the loop of `ResizeCells::plan` alone: it
finds column widths and heights in one pass and wraps at the *new* width, so it cannot use a per-row function without
measuring every cell twice. cell_wrap.rs and worksheet_fonts.rs tests must pass unchanged. After T754 `wraps` is
`argos_core::cell_text::wraps`. For the wrap width use the drawn width (`BookUi::drawn_widths`) minus
2 * `WRAP_MARGIN`.

Fit rule, per shown row: needed = largest measured text height + 2 px over the visible columns, only cells inside the
column's length and data range; height = max(needed, `font_rows` height). When the sheet has no All Rows Height and
no saved fitted row height and `needed` is not larger than the font height, **remove** the explicit height, so that the
row follows its fonts again; else store it. In both cases also remove the row's `font_row_sizes` entry (the retained
height after a smaller font), or a fitted row would stay high. An empty row is therefore reset. Measure rows up to
the last value only; all rows below are one run. Fitting a selected sheet of 100,000 rows measures every cell once,
as Resize Cells does.

Hooks in grid.rs, a few lines each:
- `row_header_cell`: call `row_resize::edge` after its `ui.interact`, when `!state.fit_to_window`. It serves scrolling
  rows, frozen rows without frozen columns and the frozen overlay (four calls). While an edge is dragged the row
  number's own `drag_started` does not fire, so `row_drag` stays false; assert it in a test.
- `show`: the drag step above beside the end of the other drags ("The primary button was released"), `preview` after
  `frozen_dividers`.
- The reveal in `show`: a row higher than the view makes "top" and "bottom" take turns. Use
  `(bottom - view).min(top)` in the second branch, so that the top of a very high row stays in view.

## Interactions

| With | What happens |
|---|---|
| Frozen rows | Same edge. `show` already drops frozen rows that no longer leave three rows to scroll |
| Filter | Only shown rows change; hidden rows keep their height. Heights stay with the row number, not the position on screen |
| Insert / delete rows | Heights move with whole rows (Fix 3); not when only some columns shift (existing) |
| Sort | Heights stay at the row number, as after Resize Cells today. Wrapped text in a lower row ends in "…"; larger type is clipped on screen and, with Fix 2, on paper. Not changed here |
| Font size changed later | An explicit height stays (existing); a double click fits it |
| Changing All Rows Height, turning Fit Sheet to Window on | Clear `row_sizes` (existing, worksheet_fonts.rs, two places). A new Standard font does not |
| Fit Sheet to Window turned off | Saved fitted sizes stay and an explicit row overrides them (existing, `Layout::new`) |
| Print, PDF, images, layout page | Use `row_sizes` already; page breaks move, Page Break Preview Lines follow (rebuilt per revision) |
| Cell or label being edited | A drag may start; editing goes on and nothing typed is lost, Escape cancels only the drag. A click on the edge ends editing and stores the text, as a click elsewhere |
| Masks, formulas, cell links, cell graphs | None; pictures and graphs in cells grow with the row, a fit ignores them |
| Command line, AI link | No operation for it; whole-sheet copies carry the field |
| Undo / redo | One step each; a release at the old height makes no step. An undo during a drag ends the drag |

## Step order

1. Fixes 1 to 3 with their tests. 2. Move `TextMeasure`, run the old tests. 3. Drag. 4. Double click.
5. Several rows. 6. Docs: T-brief, gui-look.md (new part "Row height with the mouse"; correct T754's sentence about
print), T753 "Left" line. Tell the lead that `docs/tasks/README.md` needs a row; no greyed item goes away. No new
shortcut.

## Tests (`ui_tests/row_height_drag.rs`; each must fail without the feature)

- Drag row 3's edge down 20 px: only row 3 is 36 px, rows below move by 20, data unchanged, one undo restores.
- Press and release on the edge: no undo step, selection as before. Escape during a drag: no step, and the text
  typed in an open cell editor is still there.
- Rows 2 to 4 selected, drag row 3: all three; row 6 dragged with that selection: only row 6.
- Dragging far up stops at the minimum for a usual row and for a 20 pt row; a row at 50 % All Rows Height does not
  jump when the drag begins.
- A 24 px row given a 20 pt font afterwards: its number is still in `SheetTable`'s operations and in the SVG.
- Double click on a wrapped cell's row shows every line; column widths unchanged. Double click on a row
  without long text removes the explicit height, and a later larger font still grows it. A row that went from 20 pt
  back to 9 pt loses its retained height.
- With a filter on, a drag over selected rows leaves hidden rows' heights alone.
- Wheel during a drag, and the row scrolled out of view at release: the height is the one last shown.
- Frozen row and frozen column overlay: the edge works in both.
- Dragging over row numbers from their middle still selects rows. Right click on the edge opens the row menu.
- Fit Sheet to Window: no edge, no action.
- Save and open `.argos`: the height stays. `.opj` of a sheet with only `row_sizes`: a warning and a companion.
- Core: `set_runs` equals single `replace` calls on small lists, keeps runs compact for a million rows and handles
  50,000 alternating runs in well under a second; insert and delete with a locked column.

## Left out

Label rows (their height comes from their fonts and there is nowhere to store one), hiding a row by dragging it to
nothing, rows that are not adjacent (Argos selects one range of rows), a Row Height command or menu, moving heights
with a sort, row heights in `.xlsx`. To measure in Origin: smallest height, the preview, double click with several
rows, label rows, whether sorting carries heights.

## Corrections after review

- Added Fix 2: the brief said a drag can never make data vanish on paper; a later larger font or a sort still could.
- Added Fix 3: heights did not follow inserted and deleted rows on a sheet with a recalculating formula column.
- The drag is kept in `BookUi`, not read from the widget: egui reports the end of a drag on Escape too, and Escape
  would also have thrown away text typed in a cell.
- `ResizeCells` keeps its loop; only the text measure is shared (the planned common function could not give the
  same results without measuring twice).
- One merge pass instead of one `replace` per run (slow on filtered sheets).
- Fit also clears the retained font height, and its result with All Rows Height or a saved fit is now defined.
- One action with the finished sizes instead of two actions whose handlers would have needed fonts.
- Minimum height: never above the present height, so no jump at the start. The rule for selected rows other than the last
  is now labelled Argos's choice. "Replace sheet" imports drop heights: stated.

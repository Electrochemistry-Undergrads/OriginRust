# Brief: Window > Split [Workbook]

> Draft of 2026-12-23 for **T814**, claimed by `claude/sharp-wright-zdojq1`. Written from the code at f922e686 and Origin's public
> documentation; nothing was measured in Origin and the draft had no full second review. Use or ignore it, and
> delete this file when the task's own brief exists.

Verdict: **build**. Size L. Do it after the row-height brief, with no other task in grid.rs at the same
time: it cuts `grid::show` in two. Line numbers are of f922e686; T754, T756 and the row-height task move them,
so start from the branch where all are merged. Function names are authoritative.

**Gate.** The refactor commit (step 1) must pass every existing UI test without a changed line in any test. If it
does not after a reasonable try, stop and report; do not go on with a behaviour change in the same commit. It can be
merged on its own.

## Goal

Two or four views of the same worksheet in one window, each with its own scroll position, so that far-apart
rows or columns can be read and edited side by side.

## What the user sees

- Select a cell, Window > Split: a horizontal and a vertical divider at the cell's top left corner, four
  panes. A cell in the sheet's first column that is not hidden gives only the horizontal divider, one in the first
  row the filter shows only the vertical one. Selected rows give the horizontal one, selected columns the vertical
  one. A block counts as its top left cell, as for Freeze Panes.
- While the sheet is split the menu item reads **Remove Split** and takes both dividers away, whatever is selected.
  The window goes on showing what the active pane showed.
- Each pane scrolls with the wheel, keys and scroll bars. The panes beside each other share their rows, the
  panes above each other share their columns; so the panes above and below scroll separately up and down, those
  left and right separately sideways.
- Column heads and label rows stand in the upper panes, row numbers in the left ones.
- A divider can be dragged; it stops at the nearest row or column border on release. Dragged to the edge
  or out of the sheet it is removed.
- There is one selection and one cell editor. The pane clicked last is the active one: keys, Go To, Edit > Select...
  and find results scroll that pane only.
- Splitting is one undo step ("Split panes", "Move split", "Remove split"), saved with the sheet.
- The item is grey, with the reason as its tooltip, when the sheet is **not** split and: the sheet is a graph or Notes
  sheet; nothing is selected, or the first cell, a label cell or the whole sheet is (nothing to split at); panes are
  frozen ("Unfreeze the panes first"); Fit Sheet to Window is on (nothing scrolls).

## Evidence

Documented by OriginLab (web search extracts, 2026-12-23, checked again in review; the pages could not be fetched):
"Splitting Worksheet into Panels using Dividers", https://docs.originlab.com/origin-help/split-wks/ (also
https://www.originlab.com/doc/Origin-Help/Split-Wks), and the User Guide,
https://docs.originlab.com/user-guide/worksheets-columns/ :
- Window: Split with a cell highlighted divides a worksheet or matrix sheet in 4 panels at that cell; a selected
  row or column gives one divider; a cell in the first column or row gives only one.
- The user scrolls within each panel while rows or columns in the others stay in view.
- Dividers can be dragged to another row or column, and also made by dragging from the bottom end of the vertical or
  the right end of the horizontal scroll bar.
- Window: Remove Split removes it; so does dragging a divider out of the sheet. Not in a matrix's image mode.
Seen in Origin 2016: the item's place in the Window menu, after Duplicate (gui-look.md, "Window menu").
Not documented, so Argos's choices, "not measured": which panes scroll together, where heads stand, split with
frozen panes, the item for the first cell or no selection, a block, undo, saving, the look of the dividers, the
active pane.

## Data model and file format

New `crates/core/src/pane_split.rs`:
`#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PaneSplit { pub width: Option<NonZeroU16>, pub height: Option<NonZeroU16> }` (grid pixels of the **cell
area** of the left and upper pane, without row numbers and heads; both `None` = no split; each field
`#[serde(default, skip_serializing_if = "Option::is_none")]`), and in `Worksheet` beside `frozen`
`#[serde(default, skip_serializing_if = "PaneSplit::is_none")] pub split: PaneSplit`.
- Like `frozen` in `Worksheet::new`, in the `.opj` writer (counter, count, own warning sentence; the companion keeps it)
  and in workbook templates (the clone carries it; name it in book_template.rs's list).
- **Unlike `frozen`** in io/src/batch.rs, `ImportMode::ReplaceSheet`: keep the destination's `split`, as `view` is kept.
  It is a place in the window and says nothing about the data.
- Old projects: no key, no split. An older Argos ignores the key ("Unknown JSON fields are ignored",
  project-file-format.md), opens one view and drops the key when it saves. No format version change.
- Scroll positions are not saved. A reopened split shows the start in the first panes and goes on from
  there in the second, so no cell is shown twice at first.
- Only the drawing clamps the split to the window: a pane keeps at least 60 px of cells. A window too small
  for that shows one view; the saved value is not changed.
- A file or another program may hold `frozen` **and** `split`. Then the frozen panes are drawn and the split waits.
  Both commands must still be able to take their own setting away (see Menu), or the user is stuck.

## Design

`BookUi` keeps one selection, one editor, one set of caches. Scroll fields exist per row group and column group.
New module `crates/app/src/grid/panes.rs` (declare `mod panes;` in grid.rs):

    pub(super) struct Pane { index: u8, head: bool, row_head: bool, col: usize, row: usize, active: bool, rect: Rect }
    pub(super) struct Panes { sheet: usize, active: u8, editor: u8, h: [Axis; 2], v: [Axis; 2], drawn: bool,
        drag: Option<Divider> }

`Axis` = offset, content and view size, and the position to set.

1. **Refactor first, no change of behaviour (own commit).** Cut `grid::show` where the body is known (after
   `Action::UpdateWorksheetViewport` is pushed and `row_heights` is chosen) into
   - `show`: caches, tabs, graph/Notes sheets, gap, width bookkeeping, layout, minimum rows and fit from the
     **whole** body height, end of drags on button release, keyboard focus (`ui.interact(body, grid, ..)`, once for
     the whole body), then
   - `draw_pane(ui, pane, ...)`: everything from the frozen split to the end.
   With no split there is one pane that is the whole body.
2. **Loading a pane.** Before drawing: put its `h_offset`, `v_offset`, `v_set` in the live fields; after: store
   them back. Draw the active pane last: at the end the live fields (`h_offset`, `v_offset`, `page_rows`,
   `h_content`, `h_view`, `reveal*`) hold the active pane's values, which `handle_keys` and `scroll_offsets` read.
3. **Shared offsets.** In a split always pass `vertical_scroll_offset(v)`, as the horizontal area already does, and
   **before** the calls for reveal and `v_set`, which must win; read the offset back after the table. A pane drawn
   later in the frame uses the new one; when a later pane changed it, `request_repaint`. The left panes hide their
   vertical bar.
4. **Heads.** `header_height = 0` for lower panes and `row_header_width = 0` for right panes. Guard the header
   closures and the "+" add-column target.
5. **Widths.** egui's table keeps its own dragged widths per id, so four tables would disagree. In a split all
   columns are `TableColumn::exact(column_px)` with `resizable(false)`, and `frozen_resize`, generalised to
   write `col_px` without the frozen cap, is the drag strip in both upper panes, only for columns without a set width
   (`column.width.is_none()`), as today. When the split comes or goes call `table.reset()` as
   `scale_changed` does, so the table starts from `col_px`. Test it: this is where widths get lost.
6. **One editor, in the pane where editing began.** `Panes::editor` is set when `editing` or `editing_label` starts
   (the active pane; for a label the upper pane of its column group). `body_cell` opens `edit_cell`, and `label_cell`
   its editor, only in that pane; the others show the stored text. **Do not tie the editor to the active pane:** a
   press in another pane makes that one active in the same frame, the open editor would no longer be drawn, would
   never see that it lost the keyboard, would not store the typed text, and `handle_keys` refuses every key while
   `editing` is set. If the editor's pane is no longer there (window too small, split removed by undo), move the
   editor to pane 0 and focus it again.
7. **Reveal.** Only the active pane sets `reveal_rect` and scrolls for `state.reveal`; the other panes leave both
   alone. `reveal` is decremented once per frame.
8. **Drags over cells.** `drag_pointer` clamps the pointer into the cells. In a split exactly one pane may
   see the pointer: the one it is in, else the one where the drag began. For the others `BookUi::pointer` must return
   `None`, or two panes set the selection in turn. Edge scrolling belongs to the pane where the drag began and works
   only when the pointer is outside the whole body, not when it has crossed a divider.
9. **Ids.** Draw each pane in a child ui with `id_salt(("pane", index))`; cells, heads and tables derive theirs.
   Pane 0 without a split keeps today's id.
10. **Speed.** The grid calls `body_cell` for every column of a drawn row, also those scrolled out sideways. A vertical
    divider doubles that. In a split skip `body_cell` for a cell outside the clip rectangle unless it is the reveal
    target (`reveal_rect` needs it) or holds the editor; text that floats in from the left stops at the pane's edge
    (accepted). Without a split nothing changes. Check a sheet of 300 columns by 100,000 rows by hand once.
11. **Scroll bar beside the tabs.** `h_scroll_bar`: with a vertical divider two bars, one per column group, each
    writing its own `Axis`. It is drawn before the body.
12. **Dividers** (panes.rs): 5 px strips, a 3 px dark line in `FREEZE_LINE_COLOR`, resize cursors. The drag is kept in
    `Panes::drag`, ends on button release, Escape drops it (read the key and consume it; egui reports the end of a
    drag on Escape too). On release `Action::SetSplit { book, sheet, split, label }`, snapped to the nearest border of
    what the first pane shows; no action when nothing changed.
13. **Where to split**: x = left edge of the column minus `h_offset`, y = `row_heights.offset(shown
    index)` minus `v_offset`. When the cell is out of view, divide in the middle and start the second pane at the
    cell. Otherwise the second pane starts where the first ends, so nothing jumps.

**Menu.** menus.rs `window_menu`: `grey("Sp&lit")` becomes `item("Sp&lit", Cmd::Split)`. `MenuContext` gets
`split: SplitItem` (`Off(&'static str)`, `Split`, `Remove`; `Remove` whenever `sheet.split` is set), filled in app.rs
`menu_context` by one function of panes.rs. The struct is written out in four places: app.rs, grid.rs `book_ctx`,
graph_view.rs `graph_context` and the test `commands_say_what_is_missing_when_they_cannot_run` in menus.rs; use
`Off(NEED_BOOK)` in the last three. The label changes to "Remove Split" in `show_entries` like "Enable Masking".
`resolve` returns the reason as `Err`. `Action::SplitPanes(WindowId)`; handler in a new
`crates/app/src/app/split_panes.rs`. No shortcut (Origin documents none).
**Freeze.** `Action::FreezePanes` refuses to *freeze* a split sheet ("Remove the split first", as its other refusals); it
always *unfreezes*.

## Interactions

| With | What happens |
|---|---|
| Filter, hidden columns, sort, insert, delete | All panes draw the same sheet; the divider is a place in the window and stays |
| Selection over a divider | One block; Copy, Fill, formats, statistics use `BookUi::target`, unchanged |
| Enter, Tab, arrows, Page Up/Down | In the active pane |
| Go To, Select..., Find, notes, "go to source" | Scroll the active pane |
| Fit Sheet to Window turned on later | One view; the split returns when it is turned off; Remove Split works meanwhile |
| Row-height drag | Edge in the left panes; the line runs across all panes |
| Page Break Preview Lines, conditional formats, floating text, pictures in cells | Per cell; `view_right` and `frozen_clip_x` are set per pane |
| Auto Add Rows | From the whole window height, never per pane, or the sheet would change its row number |
| Print, export, images | Never see the split |
| Duplicate sheet or window, templates, Save Window As | The split goes along with the sheet |
| Import with "replace sheet", re-import, recalculation, AI link | The split stays |
| Switching sheets | The other sheet's own split; second offsets start again |

## Step order

Refactor commit; core field, `.opj` note and import; two panes with a horizontal divider; vertical; four; divider drag;
menu; docs (gui-look.md beside "Frozen panes"; T-brief). Lines for the lead: remove `B6` Split from
greyed-items.md and run `tools/greyed-count.py`; the "no Split" remark in feature-parity.md's Window menu row.

## Tests (`ui_tests/split_panes.rs`, with `wide_file`, `wheel`, `rect_of` from frozen_panes.rs)

- Split at D8: four panes, each cell of the first view shown once; menu says Remove Split; undo and redo.
- Rows, columns, a block, first row, first column (also with column A hidden), first cell, no selection, label cell,
  frozen, fitted: right dividers or grey with its reason.
- A sheet with both `frozen` and `split` set: Unfreeze works and Remove Split works.
- Wheel in the lower pane moves only the lower rows; left and right show the same rows; sideways likewise.
- Edit a cell visible in two panes: one text field, the typed text once, both show the new value.
- **Type in a cell of one pane, then click a cell in another: the text is stored and the keyboard works on.** The same
  for a label, and with the split removed by undo while editing.
- Edit Long Name with the keyboard after working in a lower pane.
- Drag from the upper to the lower pane selects the block and does not flicker over ten frames.
- Arrow keys and Go To move only the active pane. Page Down uses its height.
- Column width dragged in the right pane is the same in all panes and after Remove Split.
- Divider drag snaps; Escape cancels it; dragged out it goes; a tiny window shows one view and the split comes back
  when larger.
- `.argos` round trip; a project without a split writes no `split` key. Import with replace sheet keeps it.
- `.opj`: warning and companion. Row number of a new sheet is the same with and without a split.
- Whole `ui_tests` for frozen_panes, cell_wrap, row_height_drag, go_to, column widths and drags unchanged after the
  refactor.

## Left out

Matrix windows (Origin has Split there too; Argos's matrix window is a table of its own and its Window menu does not
show the item), making a divider by dragging from the end of a scroll bar, saved scroll positions, split together
with frozen panes, fitting a column by a double click on its border inside a split. To measure: linked scrolling of the
four panels, heads in each panel, saving, the first cell.

## Corrections after review

- The editor stays in the pane where editing began. The brief tied it to the active pane; a click in another pane would
  have lost the typed text and blocked the keyboard.
- Frozen and split both set: each command can always remove its own setting. As written, each was refused because of
  the other.
- Import with "replace sheet" keeps the split; the brief said both "like `frozen`" (which is dropped) and "none".
- Added the order of the scroll offset calls, the pane that scrolls at the edge, and Escape for divider drags.
- Added the speed rule: every column is drawn per row, so a vertical divider doubles the work on wide sheets.
- "First shown column" and blocks are now defined; the menus.rs test literal is named; a gate for the refactor.
- The documented single divider for the first row or column and the scroll-bar handles were confirmed by search.

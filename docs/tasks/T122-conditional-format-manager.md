# T122: Conditional Formatting > Conditional Format Manager...

**Status:** Manager shipped on 2026-11-17 from Origin's documentation. On 2026-11-30, double-click
to type a replacement range with one undo step was added (gui-look.md "Conditional Format Manager").
Row dragging was added on 2026-12-08, following Origin's current Manager documentation: drag a
left-hand grip to move the complete format to another row in one undo step. Selecting the range on the
worksheet was added on 2026-12-22 (cloud session), which completes the task.
**Size:** M. **Source:** greyed inventory package B7 (T35 leftover, after T120 and T121).
**Spec:** `docs/spec/gui-look.md` "Conditional formatting" (a new subsection).

## Goal

A window that lists the conditional formats of the active worksheet, top rule first, where each
can be renamed, its rule edited in the window that made it, moved up or down, or removed.

## Origin facts (docs.originlab.com/origin-help/conditional-format, not measured: Origin 2016 has none)

- Worksheet: Conditional Formatting: Conditional Format Manager lists all conditional formats in the
  active worksheet. **Name**: double-click to rename. **Range**: reselect or type a new range.
  **Rule**: an Edit Rule button reopens the rule's dialog. **Move Up**/**Move Down** (or drag a
  row) reorder; **Remove** deletes the selected format. A new format goes to the top; the upper
  format wins where ranges overlap.

## Steps

1. App: new `dialogs/cond_manager.rs` (list, rename, Edit Rule, Move Up/Down, Remove), edit mode
   of `dialogs/cond_format.rs` that replaces the rule in place; menu item and action; UI tests.
2. Spec subsection, inventory, index.

## Done when

The item opens the window. Rename, rule edit, typed range edit, reorder and remove each work with
undo. Fmt, strict Clippy and the full tests pass.

## Row dragging (2026-12-08)

The grip follows the documented blank area to the left of a format name. Sheaf inserts the moved
format at the dropped row, preserves the order of intervening formats, and keeps the moved format
selected. Escape, an outside drop, the same row, or a document edit during dragging makes no
additional project/history change. Grips are disabled during name/range editing. These cancellation
and stale-index guards are Sheaf policies; no Origin 2016 measurement is claimed.

Three App UI regressions cover long moves in both directions, selection, complete project
undo/redo, cancellation and a concurrent reorder. The first regression was run before implementation
and failed at the missing drag grip. Formatting, strict App/all-target Clippy, all 31 App
conditional-format tests, the greyed inventory and the diff check pass. The full workspace gate
and local-main integration remain pending.

A representative worksheet PNG check also passes: three positive values under
overlapping red and blue highlight rules export red before the first rule moves
below the second, then blue afterward. The 105 by 75 pixel canvas retains its
dimensions and all worksheet data; 7,718 red fill pixels become blue. The result
was inspected. This checks exported rule priority alongside the actual UI drag
regressions; it adds no native measurement.

## Range from the worksheet (2026-12-22)

While a Range cell is being edited, a new selection on the format's sheet becomes the range in the editor; Enter
applies it and Escape discards it (gui-look.md "Conditional Format Manager"). `app.rs` `pick_cond_range` compares
the selection with the one of the frame before, so the selection made before the edit is not taken. Tests:
`a_selection_on_the_worksheet_becomes_the_range_being_edited`,
`a_selection_replaces_an_invalid_typed_range_and_escape_still_discards_it`.
`a_clicked_cell_is_applied_by_enter_and_the_editor_keeps_the_keyboard` uses real presses and releases: a release on a
cell takes the keyboard from a text box, which tests that set the selection directly do not show. Set Column Values
(T423) picks references in the same way and was not checked for this.

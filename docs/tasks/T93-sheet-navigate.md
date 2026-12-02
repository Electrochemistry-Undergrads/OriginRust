# T93: Sheet tab Navigate...

**Status:** the Actions menu was measured in Origin 2016 on 2026-12-02 and matched (workbook-model 13h):
Origin's item order, Move Before as a list of the sheets, Move to Begin (no Move to Behind), greying of
moves that change nothing, copies after the last sheet named as Origin's (Data gives Data1), the
active sheet kept by Duplicate, Delete's warning and deleting the workbook with every sheet, and a
right-click that keeps the selection. The tab's Duplicate also adds its copy last.
Sheet listing and activation landed 2026-11-16 (workbook-model 13h). The Comments
column now shows the worksheet's saved T90 comments with full text on hover. The Actions
menu and row right-click (Activate, Duplicate, Duplicate without Data, Clear all Data, Delete, Move
Before/Behind/to End, Set Current Order) with Ctrl/Shift multi-select landed 2026-11-19 as T180; Move to
New Book, Duplicate to New Book and Exclude from Plotting dialogs as T184, Move to another workbook as T191. Formatting, strict workspace Clippy, Nextest (4,517 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.

Apply Reorder previews header sorting before committing the displayed worksheet order.
It records one undo step and keeps the active worksheet. Workbook model 13h records
the archived control, documented behavior and Sheaf's sorting rules.
Formatting, strict workspace Clippy, Nextest (4,552 passed and
8 skipped), doc tests, inventory and eight Python tooling tests passed.
The desktop launch showed the fixture tabs. The native input harness could not open
the tab context menu. The App UI test exercised that menu, the preview, applying,
reloading the saved order and undo.

**Size:** S. **Source:** greyed inventory package B6 (the sheet tab's Navigate...).
**Spec:** `docs/spec/workbook-model.md` (with the sheet tab section 13h).

## Goal

Navigate... on a sheet tab lists the workbook's sheets and activates the one picked, as Origin 2016's.

## Origin facts

Measure in Origin 2016: what Navigate... shows (a list or a window, the names it uses, the order) and how
a sheet is picked.

## Done when

The item is enabled and behaves as measured, fmt/clippy/tests pass, inventory and spec updated.

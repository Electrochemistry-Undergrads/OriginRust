# T98: Re-Import Directly and Re-Import...

**Status:** done. Both commands shipped 2026-11-16 (Claude Windows "t30-origin", workbook-model.md 13l);
ASCII, CH Instruments and Excel reader options saved and reused since 2026-11-29. Since 2026-12-23
Re-Import... opens the reader's window (text, CH Instruments, Excel) on the recorded file as Origin does, and
both commands follow Origin's measured rules for columns, sheets and formulas (13l), including deleted
columns, deleted and moved sheets and narrower Excel files. Selected Range Only is for Origin's structure-only
imports, which Argos does not have; for text and Excel books it equals Re-Import Directly.
**Known:** Origin writes over a user's column added after a deletion or swapped to the front, where Argos
refuses (13l). Not measured: other importers, deselecting sheets in the Re-Import window.
**Size:** S. **Source:** greyed inventory package B12 (File > Import > Re-Import Directly (Ctrl+4) and
Re-Import... with a workbook active).
**Spec:** `docs/spec/workbook-model.md` (a new section).

## Goal

Read a workbook's source file again (`Workbook::source`: path and importer) and replace its data, as
Origin 2016's `reimport` (`dialog:=direct` or `options`), keeping the columns (and so the graphs that
plot them) when the file still has them.

## Origin facts

Measure in Origin 2016 with `reimport`: what happens to the book's values, column names and labels, row
count, added or removed columns, the graphs of the book, and a missing source file.

## Done when

Both items are enabled and behave as measured (fixtures), one undo step, fmt/clippy/tests pass, inventory
and spec updated.

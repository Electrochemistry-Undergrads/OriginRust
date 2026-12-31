# T202: Insert Images from Files into a data cell (B6 slice)

**Status:** done 2026-11-20 (Claude Windows "claude:1"), **not measured**; formats added 2026-12-31. A data cell's
right-click Insert Images from Files... puts one picture in the cell (PNG, JPEG, GIF or BMP; kept in the project as
PNG); Remove Image takes it out.
**Size:** S. **Source:** greyed inventory package B6 (Worksheet data cell: Insert Images from Files...).
**Spec:** `docs/spec/workbook-model.md` 13i, "Pictures in cells".

## Left

- Print/export and `.opj`. A cell keeps one picture: several files at once are not offered (the dialog takes one file).
- Measure Origin's dialog and sizing.

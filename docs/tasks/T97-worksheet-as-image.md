# T97: Export > Worksheet as Image...

**Status:** implemented for the active worksheet. The original PNG, PDF and SVG
exports are joined by JPEG, TIFF, BMP, GIF, TGA, PCX and PSD (13k.1), and by EPS
and EMF (13k.2). Export Area gained Whole and Selection on 2026-11-29 (13k.3).
Select Sheet(s) Sheets in Book with Overwrite Existing (Auto Rename, Replace, Skip) was measured and
added on 2026-12-08 (13k.4). Remaining work covers Visible area, AI, CGM, DXF and WMF, sheets in folder
or project, size controls, and the effect of Begin/End on Origin exports.
**Size:** S. **Source:** greyed inventory package B12 (File > Export > Worksheet as Image... with a workbook
active).
**Spec:** `docs/spec/workbook-model.md` (a new section).

## Goal

Export the active worksheet as a picture file, as Origin 2016's Worksheet as Image (X-Function `expWks`),
reusing the worksheet drawing of printing (`sheaf_plot::render_sheet_raster` and the PDF/EMF paths).

## Origin facts

Measure in Origin 2016: `expWks`'s options and defaults (image types, which part of the sheet: whole sheet
or selection, label rows, file name and folder), and what the picture holds.

## Done when

The item is enabled and exports as measured (a test reads the written file), fmt/clippy/tests pass,
inventory and spec updated.

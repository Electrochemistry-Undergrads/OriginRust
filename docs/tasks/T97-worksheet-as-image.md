# T97: Export > Worksheet as Image...

**Status:** implemented (13k.1 to 13k.5). PNG, JPEG, TIFF, BMP, GIF, TGA, PCX, PSD, PDF, EPS, EMF and SVG; since
2026-12-22 the window is laid out as Origin's `expWks`: Select Sheet(s) with all six choices, File Name(s), Path,
Overwrite Existing with Ask, Export Area Visible / Whole / Selection, Image Size and Image Settings, and cells outside
a column's Begin/End range are left blank. Label rows the sheet hides are left out (2026-12-23).
Open: AI, CGM, DXF and WMF; Clip Border Width; JPG's 0 to 255 compression;
TIF CMYK/YCbCr; the EPS and PDF options; Rescaling Height in Origin is not measured; the picture's own layout still
differs from Origin's (no border, no spare rows, label text not centred).
**Size:** S. **Source:** greyed inventory package B12 (File > Export > Worksheet as Image... with a workbook
active).
**Spec:** `docs/spec/workbook-model.md` (a new section).

## Goal

Export the active worksheet as a picture file, as Origin 2016's Worksheet as Image (X-Function `expWks`),
reusing the worksheet drawing of printing (`argos_plot::render_sheet_raster` and the PDF/EMF paths).

## Origin facts

Measure in Origin 2016: `expWks`'s options and defaults (image types, which part of the sheet: whole sheet
or selection, label rows, file name and folder), and what the picture holds.

## Done when

The item is enabled and exports as measured (a test reads the written file), fmt/clippy/tests pass,
inventory and spec updated.

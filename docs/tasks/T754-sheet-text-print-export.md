# T754: Rich Text, Float and Wrap Text in print and worksheet image export (B5 slice)

**Status:** done 2026-12-22, **not measured** (Argos's own rules; how Origin prints such cells is unknown).
Printing a worksheet (Print Preview, printer, PDF) and exporting it as an image (every format, whole sheet
or selection, and a worksheet on a layout page) now show the three switches of Set Data Style as the grid
does: label markup as styled text ([T208](T208-cell-rich-text.md)), text in as many lines as the row is
high ([T753](T753-cell-wrap-text.md)), and text that runs on over the empty cells to its right
([T214](T214-cell-float.md)). What does not fit ends in "…". Until now all three were one plain line,
cut without a mark.
**Size:** S. **Source:** the "Left" lists of T208, T214 and T753.
**Spec:** `docs/spec/gui-look.md` (Set Data Style).

## Done

- One set of rules for screen, print and pictures: `argos_core::cell_text` (where lines end, when a cell
  wraps or floats, how far it floats) knows no fonts. The grid asks it with egui's widths, the export with
  its own.
- Row heights, pages and everything about cells without a switch are unchanged.
- At the last column of a page a floating text ends in "…" and is not continued on the next page.
- EPS writes "…" as itself. It was a full stop, which made "-5…" read "-5.".

## Left

- A cell **without** any of the switches is still cut without a mark in print and pictures: "-5 to 5" in a
  narrow column prints "-5", where the grid shows "…". Changing it changes existing output, so it needs a
  decision.
- Measure Origin: the print of wrapped, floating and rich text cells, and floating text at the edge of a
  page.

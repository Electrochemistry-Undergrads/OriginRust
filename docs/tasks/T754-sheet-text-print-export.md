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
- Row heights are unchanged.
- Text that does not fit ends in "…" in **every** cell, head, label and row number of a print or picture. Until
  now it was cut without a mark, also in a column of the usual width: 1.23456E-10 printed as "1.23456E-1". A
  sheet where everything fits comes out as before.
- Row numbers from 100,000 on are printed whole (a wider column of row numbers).
- Text in a column wider or a row higher than the page is marked at the page's edge, and the other cells of
  such a row are on the page.
- At the last column of a page a floating text ends in "…" and is not continued on the next page.
- EPS writes "…" as itself. It was a full stop, which made "-5…" read "-5.".
- Ideographs in a font that lacks them no longer overlap in EMF, for graphs as well.
- Several blanks in a row keep their width in SVG, PNG and PDF, for graphs as well.

## Left

- The names of label rows ("Long Name", "Comments") do not fit the 30 pt column of row numbers and print as
  "Lon…". A wider column would change every page with labels.
- Origin documents that it rounds a number too wide for its cell and then shows "###"
  (`workbook-model.md`). Argos shows "…" on screen, in print and in pictures.
- A row higher than the page is not continued on the next page.
- Measure Origin: the print of wrapped, floating and rich text cells, and floating text at the edge of a
  page.

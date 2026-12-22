# T753: Set Data Style > Wrap Text (B5 slice)

**Status:** done 2026-12-22, **not measured** (built from OriginLab's documentation). A data cell's Set
Data Style > Wrap Text turns a cell-format switch on or off for the selected cells; text too wide for its
cell then goes on in further lines of the same cell, as many as the row is high. Resize Cells to Fit
Content gives such rows the height of their lines at the column's width.
Text that does not show whole ends in "…". Float ([T214](T214-cell-float.md)), which until now set its switch
without a visible effect, runs on over its empty neighbours.
**Size:** S. **Source:** greyed inventory package B5 (Set Data Style: Wrap Text).
**Spec:** `docs/spec/gui-look.md` (Set Data Style).

## Left

- Wrapped lines in print and worksheet image export (they keep one line, as for Rich Text and Float).
- Reading `wrapText` from `.xlsx`: the Excel import reads no cell formats at all. Export writes it.
- Wrap Text for column label rows and as a worksheet default (Worksheet Properties > Format).
- A direct way to set one row's height (dragging the row's border); a wrapped row grows only through
  Worksheet Properties.
- Measure Origin: Wrap Text and Float both on, a row lower than its text, and wrapped number cells.

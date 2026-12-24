# T214: Set Data Style > Float (B5 slice)

**Status:** done 2026-11-20 (Claude Windows "claude:1"), **not measured**. A data cell's Set Data Style >
Float turns a cell-format switch on or off for the selected cells; left-aligned text too wide for its
cell then runs on over the empty cells to its right (since [T59](T59-worksheet-cell-formatting.md), centred and
right-aligned text too). Until 2026-12-22 the switch was stored but the text was still cut
at its own cell; [T753](T753-cell-wrap-text.md) repaired that and tests what is drawn.
**Size:** S. **Source:** greyed inventory package B5 (Set Data Style: Float).
**Spec:** `docs/spec/gui-look.md` (Set Data Style).

## Left

- Grid lines under the floating text are still drawn where the cell has no fill, on screen and in print. (Float in
  print and image export: [T754](T754-sheet-text-print-export.md).)
- Measuring Origin's float rules (right-aligned text, numbers).

# T139: Gadgets > Intersect

**Status:** done 2026-11-18 (Claude Windows "t30-origin", graphing "Intersect gadget"); measured in part
2026-12-07: Origin's settings dialog (ROI Box, Options, Output To), its default rectangle and output sheet name
were read and Sheaf's rectangle ROI and label size follow them. Left: the crossing values, touching points,
stacked plots and the result sheet's cells (Origin's COM server stopped starting during the run), the settings
dialog and `[Intersect]Result` output in Sheaf.
**Size:** S. **Source:** greyed inventory package B9 (Gadgets > Intersect...).
**Spec:** `docs/spec/graphing.md` ("Intersect gadget").

## Done when

The menu item opens the gadget, it marks and labels the crossings inside its range live, the inventory no
longer lists the item, and fmt, strict Clippy and the full tests pass.

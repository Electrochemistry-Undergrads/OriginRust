# T146: Gadgets > Cluster

**Status:** done 2026-11-19 (Claude Windows "t30-origin", graphing "Cluster gadget"); measured against Origin and
matched 2026-12-11 (window with the statistics table, Copy Data, Mask and Unmask, the report sheet). Left: the
Preferences box, Create Categories, the circular ROI, the toolbar. Clear Data and Delete Worksheet Rows are done
(Argos's choice, spec "Cluster gadget"; the points the table does not see are never changed).
**Size:** S. **Source:** greyed inventory package B9 (Gadgets > Cluster...).
**Spec:** `docs/spec/graphing.md` ("Cluster gadget").

## Done when

The menu item opens a rectangle on the active plot, the points inside are marked and counted live as it
is dragged or resized, the inventory no longer lists it, and fmt, strict Clippy and the full tests pass.

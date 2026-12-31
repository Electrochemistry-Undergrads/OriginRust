# T140: Gadgets > Quick Peaks

**Status:** done 2026-11-18 (Claude Windows "t30-origin", graphing "Quick Peaks gadget"); measured and matched
2026-12-07 (Origin's gadget run through `addtool_quickpeaks`, its menu, Preferences pages and New Output sheet read).
Change Data and Fix ROI Position were done with T142 on 2026-12-31 (and Expand already worked here).
Left: the Preferences window and the menu items that are greyed (Tag Peaks, Fit Peaks, Subtract Baseline, the
other New Output kinds, themes), the 2nd derivative baseline's anchors (they differ a little from Origin's near the
range ends).
**Size:** S. **Source:** greyed inventory package B9 (Gadgets > Quick Peaks...).
**Spec:** `docs/spec/graphing.md` ("Quick Peaks gadget").

## Done when

The menu item opens the gadget, it marks and labels the peaks inside its range live, the inventory no
longer lists the item, and fmt, strict Clippy and the full tests pass.

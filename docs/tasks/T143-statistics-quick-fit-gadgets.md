# T143: Gadgets > Statistics and Quick Fit

**Status:** done 2026-11-18 (Claude Windows "t30-origin", graphing "Statistics and Quick Fit gadgets"); measured
2026-12-08 against Origin (default range 20 % to 70 %, labels, mean line, fit line, menus and dialogs; the numbers are
pinned by tests). Added later: Statistics New Output (the Results Log table), Change Data and Fix ROI Position in both
gadgets, and Quick Fit's Change Function for the polynomial orders 1 to 7 (the labels of the higher orders and the table
layout are Argos's choice, not measured in Origin). Left: the nonlinear Quick Fit functions, both gadgets' settings
dialogs, Quick Fit's New Output and output text, Tag Lines, themes and Preferences. Differentiate, Interpolate and
Vertical Cursor stay with T101.
**Size:** S. **Source:** greyed inventory package B9 (Gadgets > Statistics..., Quick Fit...).
**Spec:** `docs/spec/graphing.md` ("Statistics and Quick Fit gadgets").

## Done when

Both menu items open their gadget, the numbers follow the range live, the inventory no longer lists them,
and fmt, strict Clippy and the full tests pass.

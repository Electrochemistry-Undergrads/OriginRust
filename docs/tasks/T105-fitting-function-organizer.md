# T105: Fitting Function Organizer

**Status:** Built-in function browsing shipped 2026-11-16 (Claude Windows "t30-origin",
fitting.md "Fitting Function Organizer"). Sample Curve and browsing saved user definitions
added 2026-11-29. The preview uses the built-in model's Simulate Curve defaults. The User
Defined category browses the Builder's profile folder. Organizer New / Save and the typeset
equation remain open.
**Size:** S. **Source:** greyed inventory package B13 (Tools > Fitting Function Organizer... (F9)).
**Spec:** `docs/spec/fitting.md` (a new section).

## Goal

Tools > Fitting Function Organizer (F9) shows the fit functions Sheaf has, by category, with each
function's formula, parameters and derived parameters, as Origin 2016's organizer browses its library.
Adding and editing user functions (Origin's Fitting Function Builder and the organizer's New / Save) is
not part of this slice.

## Origin facts

Measure in Origin 2016: the organizer window (tree of categories and functions, the fields shown for a
function, the buttons).

## Done when

The item is enabled and shows the built-in library as measured, fmt/clippy/tests pass, inventory and
spec updated.

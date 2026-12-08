# T105: Fitting Function Organizer

**Status:** Built-in function browsing shipped 2026-11-16 (Claude Windows "t30-origin",
fitting.md "Fitting Function Organizer"). Sample Curve and browsing saved user definitions
added 2026-11-29. The preview uses the built-in model's Simulate Curve defaults. The User
Defined category browses the Builder's profile folder. New Function / Save creation is
implemented in the 2026-12-08 follow-up below; editing existing definitions and the typeset
equation remain open. Full integration checks and local merge of this follow-up are pending.
**Size:** S. **Source:** greyed inventory package B13 (Tools > Fitting Function Organizer... (F9)).
**Spec:** `docs/spec/fitting.md` (a new section).

## Goal

Tools > Fitting Function Organizer (F9) shows the fit functions Sheaf has, by category, with each
function's formula, parameters and derived parameters, as Origin 2016's organizer browses its library.
The original slice only browsed definitions. New-function creation is covered by the follow-up;
editing existing user functions remains open.

## New-function creation follow-up (2026-12-08)

`codex/lab-t105-organizer-new` adds New Function and a draft Save/Cancel in the Organizer.
It reuses the F8 Builder's fields and checked expression/FDF writer. Save creates a new file
in the configured folder and selects its reloaded definition; existing files require a new
name. Invalid drafts and Cancel write nothing. The project and its history stay unchanged.
The documented control contract and explicit Sheaf draft/collision policies are in fitting.md;
there is no fresh Native2016 measurement.

Only `dialogs/fit_organizer.rs`, shared field widgets in `fit_builder.rs`, and the existing
Organizer UI-test module change in App. No Core, IO, model, parent dispatch or test registry
changes. The new creation/cancel/collision/reopen regression fails at the missing entry on
unchanged production. It and the invalid-draft/recovery regression pass with all nine focused
Organizer/Builder tests. Format, strict App/all-target Clippy, inventory 52 and whitespace
checks pass. Full workspace Nextest/doc tests and local-main integration remain pending.

## Origin facts

Measure in Origin 2016: the organizer window (tree of categories and functions, the fields shown for a
function, the buttons).

## Done when

The item is enabled and shows the built-in library as measured, fmt/clippy/tests pass, inventory and
spec updated.

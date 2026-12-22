# T742: Edit imported fit definitions in place

**Status:** done 2026-12-22 (cloud session, no Origin). T105 leftover "general imported-definition editing".
**Size:** S. **Spec:** `docs/spec/fitting.md` "Fitting Function Organizer".

## Goal

Edit Function in Tools > Fitting Function Organizer also works for `.FDF` files that Sheaf did not write, and loses
nothing the file holds.

## Origin facts

Origin's documentation says a user function can be changed and saved in the Organizer; the file format is
`docs/spec/fdf-format.md`. Nothing was measured for this task.

## Where

- `crates/fit/src/fdf/edit.rs`: `edit_fdf` writes the changed description, initial values and formula into the file's
  own text and reads the result back.
- `crates/app/src/dialogs/fit_organizer/in_place.rs`: the draft of an imported definition.

## Done when

An edit changes only its own text; bounds, comments, constraints, derived parameters, start code and line ends stay
byte for byte; a change that cannot be written that way is refused with a reason. Fmt, Clippy and the full tests pass.

## Don't

- Rename, add or remove parameters of such a file: its other parts use the names.
- Edit files whose formula code cannot be read; they stay for browsing.

## Tests

- `fdf::edit::tests` (seven), `fdf::write_tests` and `organizer_edits_an_imported_definition_inside_its_own_text`.

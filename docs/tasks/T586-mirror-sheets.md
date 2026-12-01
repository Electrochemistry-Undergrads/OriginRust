# T586: Mirror sheets and the mirror relationship

**Status:** done 2026-11-30 (Claude Windows "claude:2"), partly: Sheaf's own design (Origin 2026b not run).
origin-2026-2027-gaps "Mirror Columns and sheets", T435 Left. The sheet tab gains Mirror Sheet (a new last sheet
whose columns mirror every column of the sheet); Column Properties shows a column's source and its mirrors, with
Stop Mirroring; the formula-row lock of a mirror says it is one.
**Size:** S. **Spec:** `docs/spec/workbook-model.md` 13g-1.

## Tests

- `copy_columns::tests::a_mirror_sheet_follows_every_column_of_its_source`,
  `an_empty_sheet_cannot_be_mirrored` (core).
- `ui_tests::sheet_tab::mirror_sheet_follows_and_column_properties_shows_the_relationship` (app).

## Left

- A single stored copy; a sheet mirror that also takes columns added to its source later; Go To buttons from the
  Mirror box to the source or a mirror.

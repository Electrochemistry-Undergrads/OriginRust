# T615: Mirror sheets take new columns; mirrors follow renames; Go To

**Status:** done 2026-12-01 (Claude Windows "claude:2"). T586 Left (gaps doc "Mirror Columns and sheets"). A
sheet made by Mirror Sheet takes mirrors of columns added to its source later, in the source's column order;
every mirror follows renames of its source book, sheet and column (`Project::sync_mirrors`, run by `Document`
after each edit, before the recalculation); Column Properties' Mirror box has Go To Source and a Go To for each
mirror. Sheaf's own design (Origin 2026b not run).
**Size:** S. **Spec:** `docs/spec/workbook-model.md` 13g-1.

## Tests

- `copy_columns::tests::a_mirror_sheet_takes_new_source_columns_and_follows_renames`,
  `copy_columns_mirrors_do_not_take_new_columns` (core).
- `ui_tests::sheet_tab::mirror_sheet_follows_and_column_properties_shows_the_relationship` (app; Go To Source).

## Left

- A single stored copy; removing a mirror when its source column is deleted (it now keeps a broken formula).

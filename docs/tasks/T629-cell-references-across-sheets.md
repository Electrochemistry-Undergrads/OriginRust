# T629: Cell formula references across sheets and column edits

**Status:** done 2026-12-02 (Claude Windows "claude:3", workbook-model 13u "Across sheets and column edits"). Left
item of T491; spreadsheet behaviour, Sheaf's own (Origin 2016 has no cell formulas to measure).
**Size:** S. **Source:** origin-2026-2027-gaps.md, "Cell formulas and Formula Bar": references from other sheets and
moved columns.

## What it does

- Inserting or deleting rows (the app's Insert/Delete on cells or rows goes through `Workbook::insert_rows` /
  `delete_rows`) rewrites the book's other sheets' references that name the sheet (`Sheet1!B3`, ranges), as T491 does
  for the sheet's own.
- References name columns by short name, so moved columns need nothing. Column Properties' short name change and a
  sheet rename rewrite every reference of the book (`Project::rename_column_references`,
  `rename_sheet_references`); deleting a column (`delete_columns`) turns its references into `#REF!`
  (`Project::break_column_references`). A new name a reference cannot spell gives `#REF!`.

## Left

- Filling into a chosen range (Fill Right: T630), A1 references to other workbooks, a formula-cell marker, cell formulas in
  `.opj` files.

## Tests

- `crates/core/src/cell_formula.rs`: `references_from_other_sheets_and_to_renamed_or_deleted_columns_follow`.
- `crates/app/src/app/ui_tests/notes_window.rs`:
  `another_sheets_cell_formula_follows_inserted_rows_and_breaks_on_a_deleted_column`.

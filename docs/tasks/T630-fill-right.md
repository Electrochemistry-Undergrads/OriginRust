# T630: Cell formula Fill Right

**Status:** done 2026-12-03 (Claude Windows "claude:3", workbook-model 13u "Fill Right"). Left item of T629;
spreadsheet behaviour, Argos's own (Origin 2016 has no cell formulas to measure).
**Size:** S.

## What it does

The Formula Bar has Fill Right next to Fill Down: the current cell's formula is copied to the same row of every column
on its right, each copy's relative column references moved along the sheet's column order by its distance (`$`
before the letters holds the column; past the last column a reference becomes `#REF!`). One undo step, "Fill Right".

## Left

- Filling into a chosen range, A1 references to other workbooks, cell formulas in `.opj` (formula-cell marker: T631).

## Tests

- `crates/core/src/cell_formula.rs`: `fill_right_moves_relative_columns_along_the_sheet`.
- `crates/app/src/app/ui_tests/notes_window.rs`: the Formula Bar test clicks Fill Right.

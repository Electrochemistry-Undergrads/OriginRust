# T631: A marker on cell-formula cells

**Status:** done 2026-12-03 (Claude Windows "claude:3", workbook-model 13u "Formula marker"). Left item of T630;
Sheaf's own look (Origin 2016 has no cell formulas).
**Size:** S.

## What it does

The worksheet grid draws a small blue triangle in the upper-left corner of every cell that holds a cell formula (a
note's red tab stays in the upper right) and shows `=formula` when the pointer rests on the cell, unless the cell has
a note, whose popup wins.

## Left

- Filling into a chosen range, cell formulas in `.opj` files (A1 references to other workbooks: T632).

## Tests

- `crates/app/src/grid.rs`: `a_formula_cell_shows_its_formula_on_hover` (the hover text of a formula cell only).

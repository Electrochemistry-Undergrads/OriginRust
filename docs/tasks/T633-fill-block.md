# T633: Cell formula Fill Block

**Status:** done 2026-12-03 (Claude Windows "claude:3", workbook-model 13u "Fill Block"). Left item of T632;
spreadsheet behaviour, Sheaf's own (Origin 2016 has no cell formulas).
**Size:** S.

## What it does

With a block of cells selected whose top-left cell holds a cell formula, the Formula Bar shows Fill Block: the formula
is copied to every other cell of the block, each copy's relative rows and columns moved by its distance (Fill Down
and Fill Right together; `$` holds a row or column). One undo step.

## Left

- References to other books that follow that book's edits; cell formulas in `.opj` files.

## Tests

- `crates/core/src/cell_formula.rs`: `fill_block_moves_rows_and_columns_by_distance`.
- `crates/app/src/app/ui_tests/notes_window.rs`: the Formula Bar test selects B1:B2 and clicks Fill Block.

# T632: Cell formula references to other workbooks

**Status:** done 2026-12-03 (Claude Windows "claude:3", workbook-model 13u "Other workbooks"). Left item of T631;
spreadsheet behaviour, Sheaf's own (Origin 2016 has no cell formulas).
**Size:** S.

## What it does

A cell formula may read `[Book2]Sheet1!B3` or `[Book2]Sheet1!A1:A5`, a sheet of another workbook named by its short
name in any case; it becomes the column formula's `[Book2]Sheet1!col(B)[3]`. Unknown books, sheets or columns leave
the text as typed. Row moves, renames and Fill Right in this book never touch such a reference.

## Left

- Following the other book's inserted/deleted rows and renames; cell formulas in `.opj` (filling into a chosen range: T633).

## Tests

- `crates/core/src/cell_formula.rs`: `a_cell_formula_reads_another_workbook` (a cell, a range, lower-case book name,
  unknown book, and that this book's row moves and renames leave it alone).

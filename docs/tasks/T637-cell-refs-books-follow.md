# T637: References to other books follow that book's edits

**Status:** done 2026-12-03 (Claude Windows "claude:3", workbook-model 13u "Other workbooks"). Left item of T632;
spreadsheet behaviour, Argos's own (Origin 2016 has no cell formulas).
**Size:** S.

## What it does

Cell formula references to another workbook (`[Book2]Sheet1!B3`, ranges) follow that book's inserted and deleted rows
(the app's Insert/Delete now go through `Project::insert_rows` / `delete_rows`), its column renames
(`rename_column_references`), sheet renames (`rename_sheet_references`), deleted columns (`break_column_references`,
`#REF!`) and the book's own rename (`rename_window`).

## Left

- Cell formulas in `.opj` files.

## Tests

- `crates/core/src/cell_formula.rs`: `references_to_another_book_follow_its_edits`.

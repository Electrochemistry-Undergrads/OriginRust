# T846: Append Worksheets: several sheets become one, side by side or one below the other

**Status:** claimed 2026-12-31 (cloud session, `claude/brave-mccarthy-duh05r`; taken over after 48 hours without edits).

Size: M (small)

## Goal

Worksheet > Append Worksheet...: several sheets of the project become one new sheet, side by side (new columns) or one below the other (new rows), with a column or label row that names the source. Also `argos analyze append` and MCP `append_sheets`.
Use: runs or days that were imported as separate sheets or books become one table.

## Origin facts (not measured)

Pages: docs.originlab.com/origin-help/append-worksheet/ and /x-function/ref/wappend/
- [documented] Append by: Column (0, the default) adds new columns, Row (1) adds new rows. The order of the list is the order of the result.
- [documented] By rows: sheets go below the longest column, gaps are missing values. "Append to End of Each Column" (off by default) puts each column's data right after that column's end and allows no identifier.
- [documented] Dataset Identifier: None, Range, Book Name, Sheet Name (the default of `wAppend`), Index, Sheet Label. By columns it goes to a label row "Source"; by rows to a column with the long name "Source", last, or first with "Insert Identifier Before Data" (off by default).
- [documented] Index is `start:increment`; automatic is 1:1.
- [documented] Range: Entire Worksheet, or Specified Columns, among them Common Columns (those present in all sheets). Cell formats and graphs in cells are lost.

**Argos's choices**
- By rows, column k of each sheet goes below column k of the first. With "Match columns by name" columns with the same long name (else the same short name), upper and lower case alike, go together, and a name that only later sheets have becomes a new column at the end. "Common columns only" keeps the names that all sheets have.
- Labels, designation and number format come from the first sheet that has the column. If a later column holds another kind of number (a date below plain numbers, see `NumberFormat::meaning`), a note names it; the numbers are not changed.
- Masked cells stay masked. Rows hidden by a filter are taken too (the window says so when there are any). Formulas are not copied: the values are.
- Sheet Label is `Worksheet::long_name`, or the sheet name when it is empty.
- The new sheet stands in the first sheet's book, named `Append1`, `Append2`, ...

## What the code has

- `crates/core/src/reshape.rs`: `cells(&Column)`, `data_of(&[Cell])`, `Project::push_sheet(book, base, columns)`, `new_column`, `transpose`, `stack_columns`: same style of command (one new sheet, `Result<usize, AnalysisError>`). `cells` and `data_of` are private: make them `pub(crate)`.
- `Column::{params, mask, with_labels, designation, format}` (`column.rs`): `params` are the named label rows, so "Source" goes there.
- `crates/app/src/dialogs/reshape.rs` (window of the reshaping commands; one book, one sheet), `app.rs` ~10171 (`ReshapeOutcome::Done(sheet)` opens the new sheet), `menus.rs` `worksheet_menu`.
- CLI and jobs: `AnalyzeTool::Sort`/`Filter` in `ops/src/args.rs`, their structs in `args/tool.rs`, `Job` and `run_job_to` in `ops/src/analyze.rs`, `cli_analyze.rs` ~2817 (`whole_sheet_only`). MCP: `sort_sheet` in `mcp/src/{schemas,tools,exec}.rs`.

## Steps

1. **core**, new file `append_sheets.rs`: `AppendSpec {sheets: Vec<(WindowId, usize)>, by: ByColumn | ByRow, end_of_column, match_names, common_only, identifier, index: (f64, f64), identifier_first}` and `Project::append_sheets(&AppendSpec) -> Result<(usize, Vec<String>), AnalysisError>`.
   By columns: copies with new ids and short names A, B, ...; by rows as above. The same sheet may stand in the list twice. Range identifier: `[Book1]Sheet1`.
2. **ops, CLI.** `argos analyze append INPUT --sheets "Sheet1,Sheet2"` (all sheets of the book without it; `[Book2]Sheet1` for another book) `--by column|row --end-of-column --match-names --common-only --identifier none|range|book|sheet|index|label --index 0:0.5 --identifier-first`. `--save` and `--export` work as with `sort`.
3. **MCP** `append_sheets` with the same names (`sheets` is an array); undo label in `exec.rs`; the tool list in `mcp/tests/it/stdio.rs`.
4. **app**, new `dialogs/append_sheets.rs`: left all sheets of the project, right the chosen ones with Add, Remove, Move Up, Move Down; it opens with all sheets of the active book. The options below; what does not apply is grey. OK makes the sheet, shows it and puts the notes in the status line. Menu: Worksheet, after "Unstack Columns...", for a workbook window.
5. **docs:** workbook-model.md (new short section), parity row "Worksheet operations", ui-command-map.md, mcp.md, xfunction-index.md (`wAppend`), task row and brief.

## Refusals (the same text in the red line of the window, as CLI error and MCP error)

Fewer than two sheets; a sheet that does not exist (its name); sheets without columns; `--end-of-column` with an identifier, with by column or with `--common-only`; no common column; an index that is not `number:number`; a result above 5,000,000 rows or 10,000 columns. In the window options that exclude each other are grey instead.

## Reference (by hand)

S1: A = 1, 2, 3; B = 10, 20 (long names Time, Signal). S2: A = 4, 5; B = 40, 50; C = x, y (long names Signal, Time, Note).

- By row: A = 1, 2, 3, 4, 5; B = 10, 20, --, 40, 50; C = --, --, --, x, y; Source = S1 ×3, S2 ×2.
- End of each column: B = 10, 20, 40, 50; C = x, y; no Source.
- Match names: Time = 1, 2, 3, 40, 50; Signal = 10, 20, --, 4, 5; Note = --, --, --, x, y. Common only: without Note.
- By column: A to E with the label row Source = S1, S1, S2, S2, S2; index `0:0.5` gives 0, 0, 0.5, 0.5, 0.5.

## Tests (each fails without the change)

- core: the four results above; masks; a text column below a number column gives Text & Numeric; order of the list; two books; each refusal; the sources stay unchanged, one undo step takes the sheet away.
- CLI: `--by row --export`, and one refusal. MCP: one call, one refusal, one undo.
- Window with real clicks: move a sheet up, choose Row, OK, the new sheet is shown with the rows in that order; with one sheet OK shows the refusal and the window stays.

## Must stay unchanged

The other reshaping commands and their window. No change in `reshape.rs` but the two visibilities (and `push_sheet`, `new_column` if needed).

## Left out

Recalculate, sheets chosen by folder, choosing single columns by hand, output to an existing sheet, cell formats, joining by a key column (own task).

## Files, and what it must not run beside

core `append_sheets.rs` (new), `reshape.rs`, `lib.rs`; ops `args.rs`, `args/tool.rs`, `analyze.rs`, `cli_analyze.rs`; mcp `schemas.rs`, `tools.rs`, `exec.rs`; app `dialogs/append_sheets.rs` (new), `actions.rs`, `app.rs`, `menus.rs`.
Not beside "Join Two Sheets" (same places; this one first). T841 (`args.rs`, `cli_analyze.rs`) and T842 (`args.rs`, `mcp/{schemas,tools}.rs`) touch the same files in other places: small merges. To run beside both, build step 1 and 4 first and steps 2 and 3 after them.

## Done when

The tests pass, the docs rows are changed, and `argos analyze append` on a project with two sheets writes the table above.

# T847: Join Two Sheets by Column: rows that agree in key columns come together

**Status:** claimed 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`).

Size: M

## Goal

Worksheet > Join Two Sheets by Column...: the rows of two sheets that agree in one or more key columns (sample name, date, number) come together in one new sheet. Also `argos analyze join` and MCP `join_sheets`.
Use: a table of sample properties and a table of results, matched by sample name instead of by hand.

## Origin facts (not measured)

Pages: docs.originlab.com/origin-help/join-worksheets-bycol/ and /x-function/ref/wjoincols/
- [documented] Matching Columns: conditions such as `w1.A=w2.A`; with several, all must hold.
- [documented] Drop Non-matches, for each sheet: off, its rows without a partner stay and the other sheet's columns are missing there; on, they go.
- [documented] Drop Multiples, for each sheet: rows with the same key become one by First Row (default), Last Row, Max, Min, Average or Sum.
- [documented] Match with All Combinations (`combine`, default 1): every pair of rows with that key; 0 "omits combinations and fills missing values".
- [documented] Merge Matched Columns as One (default 1): one key column, first. Consider Missing Value (default 0): rows with a missing key are dropped; 1: missing is a group of its own.
- [documented] Sort Output: by the matching columns ascending or descending; preserve the order of a sheet (default, w1); by a chosen column ascending or descending.
- [documented] Dataset Identifier None (default), Range, Book Name, Sheet Name, Index, Sheet Label in a label row "Source"; the merged key says "Merged".

**Argos's choices**
- Drop Non-matches is off for both at the start (the page gives no default).
- Preserve w1 order: each row of w1 with its partners in the order of w2, then the rows of w2 without a partner in their order. Preserve w2: the same with the sheets exchanged. Columns: keys, other columns of w1, other columns of w2, in each case.
- Without All Combinations the first row of a key in w1 goes with the first in w2, the second with the second; what is left over stays with the other side missing.
- Keys: a number equals the same number exactly (0 and -0 alike, no tolerance), a text the same text, upper and lower case differ, blanks at both ends do not count; a number never equals a text. With several keys a row with one missing key is dropped unless missing values are considered.
- Average and Sum leave text cells empty; all methods but First and Last skip missing values, and give missing when nothing is left. Max and Min of texts: empty.
- Sheet Label is `Worksheet::long_name`, or the sheet name when it is empty.
- Masked cells keep their mask when the row is copied as it is; rows merged by Max, Min, Average or Sum leave masked cells out. Filtered (hidden) rows take part. Values are copied, not formulas. New sheet `Join1` in the book of w1.

## What the code has

- `crates/core/src/reshape.rs`: `cells`, `data_of`, `push_sheet`, `new_column` (see `stack_columns` for the form: one new sheet, `Result<usize, AnalysisError>`). Private ones become `pub(crate)`.
- `Column::{params, mask, with_labels, designation, format}`; "Source" goes to `params`.
- Window and menu: `dialogs/reshape.rs`, `app.rs` ~10171, `menus.rs` `worksheet_menu`. CLI: `AnalyzeTool::Sort` in `ops/src/args.rs`, `args/tool.rs`, `Job` + `run_job_to` in `ops/src/analyze.rs`, `cli_analyze.rs` ~2817. MCP: `sort_sheet` in `mcp/src/{schemas,tools,exec}.rs`.
- No join exists (checked: nothing named `wjoin` or `join_sheets` in the code). If the task "Append Worksheet" is already merged, take its sheet names (`[Book2]Sheet1`), its identifier type and its limits.

## Steps

1. **core**, new file `join_sheets.rs`: `JoinSpec {left, right: (WindowId, usize), keys: Vec<(ColumnId, ColumnId)>, columns: Option<(Vec<ColumnId>, Vec<ColumnId>)>, drop_unmatched: (bool, bool), merge: (Option<MergeBy>, Option<MergeBy>), all_combinations, merge_keys, missing_is_key, sort: Sort, identifier, index}`.
   First a pure function on key rows, `fn pairs(left: &[Key], right: &[Key], ..) -> Vec<(Option<usize>, Option<usize>)>` with a hash map (never compare every row with every row), then the columns from the pairs. **Count the pairs before making them.** Then `Project::join_sheets(&JoinSpec) -> Result<usize, AnalysisError>`.
2. **ops, CLI.** `argos analyze join INPUT --sheet S1 --with S2 --on "A=A,Date=Day"` (one name = the same name in both; long or short names) `--drop-unmatched none|left|right|both --merge-left first|last|max|min|average|sum --merge-right ... --no-combinations --keep-both-keys --missing-as-key --sort left|right|key|key-desc|"col:NAME"|"col-desc:NAME" --identifier ...`.
3. **MCP** `join_sheets` with the same names; undo label; tool list in `mcp/tests/it/stdio.rs`.
4. **app**, new `dialogs/join_sheets.rs`: two sheet lists, two column lists with ticks (all on), a table of matching columns with Add and Remove (starts with the first pair of equal names, else empty), the options, a line "N rows, M columns" worked out when something changes. Menu: Worksheet, after "Unstack Columns..." (after Append Worksheet if it is there).
5. **docs:** workbook-model.md (new section), parity row "Worksheet operations" (no join any more), ui-command-map.md, mcp.md, xfunction-index.md (add a row `wjoincols`; the index has only `wjoinbycol` and `wjoinbylabel`), task row and brief.

## Refusals (the same text in the window, CLI and MCP; nothing is made)

No matching column; a sheet or column that does not exist (its name); the same sheet twice; an empty result ("no row of S1 matches S2") ; more than 5,000,000 rows ("the keys repeat too often: N rows; merge repeated rows first").

## Reference (pandas `merge`; the order of the rows by the rule above)

w1: A = 3, 1, 2, 2, --, 5; B = 30, 10, 20, 21, 40, 50. w2: A = 2, 4, 2, 3, --; C = 200, 400, 201, 300, 500. Key A = A.

| options | rows (A, B, C) |
|---|---|
| defaults | (3,30,300) (1,10,--) (2,20,200) (2,20,201) (2,21,200) (2,21,201) (5,50,--) (4,--,400) |
| drop both | (3,30,300) (2,20,200) (2,20,201) (2,21,200) (2,21,201) |
| drop right only | the defaults without (4,--,400) |
| no combinations | (3,30,300) (1,10,--) (2,20,200) (2,21,201) (5,50,--) (4,--,400) |
| drop both, merge both by average | (3,30,300) (2,20.5,200.5); sum (2,41,401); last and max (2,21,201); first and min (2,20,200) |
| missing as key, drop both | the rows of "drop both" and (--,40,500) at the end |
| key ascending | (1..) (2..)×4 (3..) (4..) (5..); stable |
| order of w2, drop both | (2,20,200) (2,21,200) (2,20,201) (2,21,201) (3,30,300) |

## Tests (each fails without the change)

- core: the table; two keys, a text key with blanks and a different case; number 2 against text "2"; both keys kept; labels, formats and masks; 100,000 × 100,000 different keys in the test's normal time; a million repeated keys on both sides is refused **without** filling memory; sources unchanged; one undo step.
- CLI: `--on A --drop-unmatched both --export`, an unknown column. MCP: one call, one refusal.
- Window with real clicks: add a matching pair, OK, the new sheet shows; without a pair OK shows the refusal and the window stays.

## Must stay unchanged

The other worksheet commands and their numbers.

## Left out

Recalculate, more than two sheets at once (`wjoinbycol`), the SQL query mode, a tolerance for numbers, matching by label rows (`wjoinbylabel`), cell formats.

## Files, and what it must not run beside

core `join_sheets.rs` (new), `reshape.rs`, `lib.rs`; ops `args.rs`, `args/tool.rs`, `analyze.rs`, `cli_analyze.rs`; mcp `schemas.rs`, `tools.rs`, `exec.rs`; app `dialogs/join_sheets.rs` (new), `actions.rs`, `app.rs`, `menus.rs`.
After "Append Worksheet", never beside it. T841 and T842 touch `args.rs`, `cli_analyze.rs` and the MCP files in other places: small merges, or steps 2 and 3 after them.

## Done when

The tests pass, the docs rows are changed, and the CLI gives the table's first line.

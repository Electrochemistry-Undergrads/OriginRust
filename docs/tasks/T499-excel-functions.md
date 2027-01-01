# T499: IF, comparisons and more functions in Excel cell formulas

**Status:** done 2026-11-27 (Claude Windows "claude:3", import-excel "Other formulas kept as cell formulas",
workbook-model 13u "Pasted formulas"). Left item of T464 (claude:work's, paused).
**Size:** S. **Source:** T464 "Left": other Excel functions (IF ...).

## What it does

Excel cell formulas imported from `.xlsx` and spreadsheet formulas pasted as text read the comparisons `= <> < > <=
>=` and IF, MEDIAN, STDEV(.S/.P), STDEVP, VAR(.S), POWER, TRUNC and SIGN (import also INT and MOD with Excel's
meaning). A pasted formula's commas inside parentheses no longer split the pasted text. COUNT of a range (one column,
one row or more), AND, OR and NOT (T464's Left) are read in the same change: `count(range,1)`, `&&`, `||` and `!`, in
the Excel import and in pasted formulas (`spreadsheet_calls` in `crates/core/src/cell_formula.rs`). A COUNT of a single
cell, or a formula with such a call, stays as it is (a pasted one as text). A COUNT over a
column with TRUE or FALSE cells is refused, because Argos keeps those as 1 and 0 and Excel's COUNT skips them; so is one over dates that were imported as text.
Argos's own `count(range, option)` and `count(col(A))` can still be pasted.

## Tests

- `crates/io/src/excel/formulas.rs`: `cell_formulas_read_comparisons_and_more_functions`.
- `crates/core/src/cell_formula.rs`: `pasted_spreadsheet_formulas_become_cell_formulas`,
  `argos_own_count_calls_paste_as_cell_formulas`.
- `crates/core/src/clipboard.rs`: `a_pasted_formula_keeps_the_commas_of_its_arguments`.

## Left

- Text functions and `&`, VLOOKUP and the other lookups, TRUE/FALSE.

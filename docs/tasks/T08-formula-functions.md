# T08: Missing Set Column Values functions in `argos-expr`

**Status:** groups 1–5 implemented (`04a8a80`, `d8d1416`), including text-valued formulas,
local `now()`/`today()`, measured running `sum` and row-counting `count`, and `cell()` dependencies.
Further completed: `substitute(s,new,find[,n])$`, optional `$` on text functions, built-in column
headers `G/L/U/C/O` with separate metadata dependencies, `char`/`code`, explicit `format`
compatibility, formatting columns, and direct-column Text defaults that follow format edits.
Reference sources, unmeasured edge choices and regressions are in expression-language.md section 3.
Parameter label rows added on branch `codex/formula-parameter-labels` (2026-11-14): named text
reads, explicit `value(...$)` conversion, `Dn` aliases in Argos's displayed row order, Auto/Manual
recalculation, undo and project save/reopen. Scalar reads and conversions measured in Origin;
the existing alphabetical row order and remaining name-syntax limits are documented in the spec.
Validation on Windows, Rust 1.99.1, after merging `0b9bd4e`: formatting, strict all-target
workspace Clippy and the full workspace suite pass (1,929 passed, two ignored; 13 new regressions).
Cross-sheet/book `col()` references (group 6) added on branch `codex/formula-cross-sheet`:
named/positional sheets, project-wide dependency order and cycles, remote metadata and parameter
rows, Manual/Auto/None, source removal/rebinding, Undo/Redo and native/companion persistence.
Origin 2016 range-variable vectors measured; direct qualified formula syntax and recalculation
rules are documented Argos extensions, with published Origin range notation as their basis.
Workbook-title lookup is measured in Origin; short-name precedence and ambiguous-title refusal
are explicit Argos rules. Final validation on integrated `d04e909` plus this change: formatting,
strict workspace/all-target Clippy and all workspace tests pass (2,047 passed, three existing
ignored; 17 new regressions: core 12, expression 4, I/O 1).
String-expression `%(...)` added on branch `codex/formula-string-substitution`: interpolation
inside quoted strings, standalone numeric conversion, TAB/CRLF and literal `%%(`, with existing
column/metadata dependencies, recalculation modes, undo and native/companion persistence.
Scalar strings, numeric conversion and escaping measured in Origin 2016; per-row formulas
and the narrower conversion-only data boundary are documented Argos choices.
Validation on integrated `0666218` plus this change and the Windows XDG test-fixture repair:
formatting, strict workspace/all-target Clippy and the full workspace suite pass
(2,128 passed, three existing ignored; 12 new expression/core/I/O regressions).
Default formatting follow-up (`codex/formula-format-defaults`): explicit empty Text/Format
formats use the measured fresh `@SD=14` precision, distinct from omitted/`"*"` formats;
source column formatting still governs omitted direct-column Text. Precision, dynamic format
arguments, recalculation and Undo are covered; expression-language.md section 3 records the
Origin probes and limits.
Static worksheet-cell follow-up (`codex/formula-worksheet-substitution`):
`%([Book]Sheet,column,row[,format])` supports fixed qualified selectors and numeric row
expressions, with measured 15-digit defaults, column-display `W`, explicit formats and text
preservation. Expression/core/I/O regressions cover selectors, dependencies, recalculation,
cycles, Undo and native/companion reopen; expression-language.md section 3 records the
Origin scalar probes and the existing no-generated-code boundary.
**Left:** active-sheet/book-only and graph/dataset `%()` substitution, session/range-variable
substitution and generated expression text; user-configurable global/`@SD` formatting settings.
**Size:** M. **Branch:** `expr-funcs2`. **Model:** Sonnet.
**Detail:** audit E "Missing" (formula functions). **Spec:** `docs/spec/expression-language.md`.

## Where

- Function table: `crates/expr/src/funcs.rs` (search the table near the top; `round` is handled
  before the table; `col()`/`wcol()` in `crates/expr/src/parser.rs`).
- Evaluation: `crates/expr/src/eval.rs`; tests in `crates/expr/src/tests.rs`.
- Date numbers: Origin epoch, Julian day 2440587 = 1970-01-01 (`crates/core/src/datetime.rs`).

## Missing (do in this order; each its own commit)

1. Statistics over a column: `cumsum`, `diff`, `shift`, `rank`, `stddevp`, `sem`.
2. Date/time: `date(...)`, `time(...)`, `now()`, `today()`, `year`, `month`, `day`, `weekday`.
3. Random: `rnd`, `grnd` (seeded per evaluation for reproducible tests).
4. String functions and `col(A)$` text access (needs text values in the evaluator; check how text
   cells are represented in `crates/core/src/column.rs` first).
5. `cell(r,c)`, `lookup`, `distance`, `fact`.
6. Cross-sheet and cross-book references `[Book]Sheet!col(A)`; `%()` substitution. These touch
   recalculation dependencies (only same-sheet inputs today); leave for last.

## Origin facts

Get reference values for each function with `tools/origin-ref/run-labtalk.ps1`: a sheet with known
inputs, `col(B)=f(col(A))`, dump the result. Remember `log` is base 10 in LabTalk (LESSONS).
Edge cases to measure: missing inputs, `diff` length (does Origin put the missing value first or
last?), `rank` ties.

## Done when

Each function matches Origin on its fixture to 1e-12 (or exactly for integers/strings); listed in
expression-language.md; checks pass.

**2026-12-23:** every function of `argos-expr` was swept against Origin (3917 column formulas, 371 of them `known` differences,
`tools/origin-ref/cases/expr_*.json`, test `crates/expr/tests/origin_cases.rs`) and the differences
fixed; the rules are in expression-language.md section 3 ("Measured sweep"), including which joins and
comparisons of texts give an empty column (`expr_joins.json`). `%()` is now substituted
once per column, as Origin does. Left, with the reason: the cases marked `known` (mostly corrections
that belong to T785, T786, T808 and T809); the `%()` forms that address columns by number, `@` options,
book-only and dataset notation; session variables and running substituted text as code, which need a
scripting runtime.


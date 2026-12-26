# T808: column functions for formulas

Status: done. Size: L.

## Goal

Formulas over columns: statistics, lookup, moving and conditional functions, and the optional arguments of `count`,
`median`, `diff`, `rank` and `lookup`.

## Origin facts

OriginLab's function pages (`docs.originlab.com/labtalk/ref/<name>-func/`), the quantile methods of the descriptive
statistics page, and the measured cases of suite `expr_stats`. The measured cases win over the pages: `count(vd, 4)`
is -1, `lookup` with two or three arguments is unchanged, `diff(vd, col)` is empty.

## How it was checked

`crates/expr/tests/it/column_functions.rs`: numbers printed on the pages, numpy and scipy for the rest; the zero cases of
`geomean` and `harmean` follow the column statistics. A core test sets `diff(vd, 3)`, `ismasked` over a masked range
(the page's example) and `lookup` over keys with a text or an empty cell. The measured
cases `median-arity2` and `count-arity2` now pass. A test looks up 100 000 values in one pass. Core tests: the
columns of a `countif` condition recalculate; masked cells count as missing; conditions and `lookup` options on a
text column. MCP test: `set_column_values` with `sumif` and `movavg`. UI test: Set Column Values, Function menu,
"Moving and grouped". The menu was also looked at in a screenshot.

## What it does now

See "Column functions (T808)" in `docs/spec/expression-language.md`. The value looked up by `index`, `list`,
`table`, `interp` and `forecast` may be a column, and the result is then a column. Set Column Values lists them under "Column
statistics", "Moving and grouped" and "Lookup and order". The CLI has no column-formula command, so none was added.

## Choices not measured in Origin

An option written as a number the function cannot do (`median(vd, 9)`, `diff(vd, 9)`, `ave(vd, 0)`) is refused with the
reason, also where Origin would give an empty column. `count(vd, 4)` stays -1 without a message: that is the measured
value, and Origin showed no message (`count-arity2`). Options that come from data are not refused.

Missing values in sorts (last), `mode` ties (smallest), the rows before an `emovavg` or `mmovavg` starts, `peaks`
(the largest of its window and `minht` above one end), conditions with missing values in other columns, `mbe`'s sign,
`sumproduct` of columns whose lengths differ only by missing cells at the end, the row of `diff(vd, 3)`'s total,
a bare word after a comparison sign in a condition being a column (from the page's `=F`), so a text there is quoted.
Also ours: what follows the sign and is no expression is a text only if it is plain words, else it is refused unless it
is in single quotes.

## Left

- `QCD2`, `QCD3`, `QCD4`, `modes`, `derivativexy`, `integratexy`, `join`.
- `ss` with a text such as `"i*2"` as the reference, or with `x` (the X value of each element) in it.
- A quoted text inside the condition's quotes, as the page's `"=="F""` (write `"=='F'"`); text comparisons as columns of
  `sumproduct` (`col(D)=="n/a"`); the further arguments of `dropNA`.
- `interp` methods other than linear; the fast/robust `method` argument of the moving functions is ignored.
- `unique`, `sort` and `dropNA` of text columns (numbers only); `lookup` returning texts; an empty `vref` argument.
- Named blocks of several columns are not taken by the new functions.
- Masking a cell does not by itself recalculate a formula column (unchanged; true of `mean` too).

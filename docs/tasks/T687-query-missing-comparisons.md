# T687: Row filter and worksheet query conditions with missing values as Origin 2016

**Status:** done 2026-12-12 (Claude Windows "claude:gmail", `docs/spec/workbook-model.md` Column > Filter). Measured
in Origin 2016 with `wxt` (`re-workspace/scratch/t685` p6, p7; local only). Follows T685.
**Size:** S.

## What it does

T685 made a column formula compare a missing value as -1.23456789e-300 (Origin's stored missing number), so a row
filter `col(A) < mean(col(A))` began to keep gap rows. Origin's Worksheet Query does not: an ordered comparison with a
missing operand is false there. Row filters, `filter_sheet` and `analyze filter --where` now evaluate their condition
with that rule (`Host::query_comparisons`); `==`, `||` and the rest are unchanged.

## Tests

- `crates/core/src/rowfilter.rs` (`comparisons_with_missing_values_are_false_as_in_origins_worksheet_query`, seven
  conditions with Origin's kept-row counts).

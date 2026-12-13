# T692: Review fixes for T689 (constant-data autoscale) and T687 (query comparisons)

**Status:** done 2026-12-12 (Claude Windows "claude:gmail", `docs/spec/graphing.md` section 4). Follows T689; found
by an independent review of the merged change.
**Size:** XS.

## What it does

- `autorange::constant_range` returns `None` where the measured rule gives no usable range (near -10, beyond about
  1.6e308); the caller keeps its older widening.
- Custom Formula axes keep the older widening for constant data, so `ln(x)` axes over a constant 0.5 keep the formula.
- `log_range` stays finite for extreme constants (1e280, 1e-300, the largest double, subnormal values) and measures
  the span with logarithms, so data whose ratio passes the largest double no longer count as constant (this crashed
  in a debug build and hung in a release build).
- The `.opj` writer's `nice_range` stores the same limits as the plot for constant data, linear and log.
- T687: an ordered comparison of two numbers follows the query rule in a row filter even when a `?:` branch may be
  text; the row filter's "Not missing" preset is `!isna(col)` (`col == col` kept every row, since a missing value
  equals itself); a misplaced doc comment in `funcs.rs`.

## Tests

- `crates/core/tests/origin_axis_range_more.rs` (`constant_data_edge_cases_keep_a_usable_range`),
  `crates/plot/tests/constant_axes.rs`, `crates/io/src/opj/write/graph_tests.rs` (`nice_ranges_have_round_limits`),
  `crates/core/src/rowfilter.rs` (`comparisons_with_missing_values_are_false_as_in_origins_worksheet_query`).

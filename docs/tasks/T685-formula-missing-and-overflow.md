# T685: Formula comparisons with missing values, overflow and 0^0 as Origin 2016

**Status:** done 2026-12-11 (Claude Windows "claude:gmail", `docs/spec/expression-language.md` 5). Measured in Origin
2016 with `csetvalue` (`re-workspace/scratch/t685`, local only). Picked from the spec survey of 2026-12-11.
**Size:** S.

## What it does

- Ordered comparisons read a missing operand as Origin's stored missing number, -1.23456789e-300 (a gap is below 0
  and above -5); Sheaf answered 0 for every ordered comparison with a gap.
- Every infinite result is missing (`exp(1000)`, `2^1024`, `1e300*1e300`, statistics and running functions that
  overflow); Sheaf kept infinity.

## Left

- `!` gives a missing cell for every input in Origin 2016's column formulas; Sheaf keeps a working `!`.
- `0^0` is missing in Origin's column formulas; Sheaf keeps 1 because fit functions (Origin C there) share the engine.
- Origin's band of large finite values that become missing (about 1.65e307 up), the flush of values below about
  1e-306 and the literal `1e308` read as 0 are not copied.

## Tests

- `crates/expr/src/tests.rs` (`missing_values_propagate`).

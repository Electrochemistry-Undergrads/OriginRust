# T685: Formula comparisons with missing values, overflow and 0^0 as Origin 2016

**Status:** done 2026-12-11 (Claude Windows "claude:gmail", `docs/spec/expression-language.md` 5). Measured in Origin
2016 with `csetvalue` (`re-workspace/scratch/t685`, local only). Picked from the spec survey of 2026-12-11.
**Size:** S.

## What it does

- Ordered comparisons read a missing operand as Origin's stored missing number, -1.23456789e-300 (a gap is below 0
  and above -5); Argos answered 0 for every ordered comparison with a gap.
- Every infinite result is missing (`exp(1000)`, `2^1024`, `1e300*1e300`, statistics and running functions that
  overflow); Argos kept infinity.
- `0^0` is missing in a worksheet formula, 1 in a fitting function (below).
- `==`/`!=` against a number read a gap as -1.23456789e-300 too.

## Left

- `!` gives a missing cell for every input in Origin 2016's column formulas; Argos keeps a working `!`.
- Origin's band of large finite values that become missing (about 1.65e307 up), the flush of values below about
  1e-306 and the literal `1e308` read as 0 are not copied.

## Tests

- `crates/expr/src/tests.rs` (`missing_values_propagate`).

## Fitting functions

Measured 2026-12-12 with `nlf_Weibull3`: fitting functions give `0^0 = 1` (Origin compiles them), so `w2 = 1` gives
`exp(-x)`, while a worksheet formula `0^0` stays missing. The fit crate's formula host asks for that rule
(`Host::fitting_power`); without it the library function Weibull3 had no value at its starting parameters.

# T710: Integrate's i2 with a row range, and too few points, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` section 1). Measured with
`integ1` (`re-workspace/scratch/t707`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

- With a row range, `i2` is the range's last row whatever its gaps (Argos gave `i1 + valid points - 1`, the rule
  that holds without a row range).
- One valid point: Origin's `integ1` fails, as Argos gives no result; no valid point: Origin reports zeros, Argos
  still gives no result.

## Tests

- `crates/calc/tests/origin_integrate.rs` (`i2_is_the_last_row_of_a_row_range_whatever_its_gaps`).

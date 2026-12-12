# T689: Automatic axis range of constant data as Origin 2016

**Status:** done 2026-12-12 (Claude Windows "claude:gmail", `docs/spec/graphing.md` section 4). Measured in Origin 2016
with `plotxy` and `layer -a` (`re-workspace/scratch/t689`, local only). Picked from the spec survey of 2026-12-11.
**Size:** S.

## What it does

An axis whose data all have one value `c` (a flat line, a single point, a constant X column) runs from `0.9 c - 1` to
`1.1 c + 1` with the table's step for that span, as Origin; a log axis applies the rule to log10 of the value. Sheaf
widened the range by half the value on each side and then added the margin and rounded.

## Tests

- `crates/core/tests/origin_axis_range_more.rs` (`constant_data_take_origins_own_range`, 13 linear and 4 log cases).

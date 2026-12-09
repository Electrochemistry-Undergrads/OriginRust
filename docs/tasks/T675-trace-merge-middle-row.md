# T675: Trace Interpolation merges runs as Origin 2016 does

**Status:** done 2026-12-08 (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` 16). Measured in Origin 2016
(`re-workspace/scratch/t675`, local only).
**Size:** S.

## What it does

Before interpolating, Origin's `interp1trace` merges neighbouring points with the same X, then with the same Y, within
1e-8 of the column's range. Measured: the tolerance compares each point with the previous one (a run chains), and the
merged point takes the equal coordinate from the run's middle row (`(n - 1) / 2`, rounded down) and the mean of the
other. Sheaf took the mean of both, which differed when the values were near-equal rather than equal.

## Tests

- `crates/calc/src/trace.rs` (`a_merged_run_keeps_its_middle_row_value_as_origin_2016_does`, Origin's values).

# T711: Level crossing indices in a row range, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` section 14). Measured with
`levelcrossing` (`re-workspace/scratch/t708`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

The `X Indices` output counts rows within the chosen row range, from 1, as Origin's `xindex` (Sheaf gave rows of the
sheet).

## Tests

- `crates/calc/src/levelcross.rs` (`rows_count_within_the_given_range`), `crates/core/src/analysis.rs`
  (`level_crossing_writes_origins_crossing_column_beside_the_input`).

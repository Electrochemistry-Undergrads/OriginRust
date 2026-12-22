# T684: K-means iteration limit as Origin 2016

**Status:** done 2026-12-09 (Claude Windows "claude:gmail", `docs/spec/statistics.md` 18.1). Measured in Origin 2016
with `kmeans` (`re-workspace/scratch/t683` p2, local only).
**Size:** XS.

## What it does

Origin's `iter` refuses 0 and 1 and gives the same report for 2, 3, 10 and 100; Argos now refuses an iteration limit
below 2 (calc error, window minimum 2). The earlier note that `iter:=1` gave the default's result was a leftover read.

## Tests

- `crates/calc/src/kmeans.rs` (`missing_rows_are_left_out_and_errors`).

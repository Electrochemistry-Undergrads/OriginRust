# T683: K-means with missing values as Origin 2016

**Status:** done 2026-12-09 (Claude Windows "claude:gmail", `docs/spec/statistics.md` 18.3a). Measured in Origin 2016
with `kmeans` (`re-workspace/scratch/t683`, local only).
**Size:** S.

## What it does

A case with a missing number in any variable is left out (as Sheaf already did); the report's N per variable is now the
number of cases used, as Origin, and the missing count each variable's own blank cells. More clusters than distinct
cases is refused, as before.

## Tests

- `crates/calc/tests/origin_kmeans.rs` (`a_case_with_a_missing_number_is_left_out`), `crates/calc/src/kmeans.rs`.

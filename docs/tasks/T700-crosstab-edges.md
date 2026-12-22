# T700: Cross tabulation edge cases, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/statistics.md` section 15). Measured in Origin
2016 with `crosstab` (`re-workspace/scratch/t700`, local only; report cells read at 17 digits). From the spec survey of
2026-12-11.
**Size:** XS.

## What it does

- Odds ratio: an empty `a` or `d` gives 0 with limits 0 and 0 (Argos gave `--`); an empty `b` or `c` stays `--`.
- Kappa below 0: Prob>z is the tail beyond |Z| (Argos gave the upper tail, near 1); `sig` sets the kappa limits.
- Bowker: df counts every off-diagonal pair, also the empty ones (Argos dropped them).

## Tests

- `crates/calc/tests/origin_crosstab.rs` (`empty_cells_negative_kappa_and_bowker_pairs_match_origin`).

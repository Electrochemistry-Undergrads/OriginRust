# T699: Peak finding's automatic height threshold, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` section 7). Measured in
Origin 2016 with `pkfind` (`re-workspace/scratch/t699`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

- Confirms the automatic threshold (no `value`) is 20 % of the largest `|y|`, not of the largest `y`.
- A height of 0 that the user gives keeps every peak, as `pkfind value:=0` does; Argos used the automatic 20 %
  threshold for it. `PeakFilter::at_least` maps a given height; `PeakFilter::Height(0.0)` keeps meaning automatic, so
  saved settings read as before.

## Tests

- `crates/calc/tests/origin_peaks.rs`
  (`the_automatic_height_threshold_is_a_fifth_of_the_largest_magnitude_and_a_given_zero_keeps_all`).

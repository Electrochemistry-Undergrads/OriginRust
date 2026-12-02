# T620: Western blot Tukey-Kramer comparisons of every pair of groups

**Status:** done 2026-12-01 (Claude Windows "claude:3", statistics 54). Western Blot Quantification adds Tukey-Kramer
comparisons of the mean fold changes of every pair of groups (difference, simultaneous interval, adjusted Prob from
the studentized range of `sheaf_calc::anova`), as notes and columns after the lanes. Checked against
`scipy.stats.tukey_hsd` (`tools/western-ref.py`). Not measured in Origin.
**Size:** S. **Spec:** statistics 54. **Source:** T593 Left.

## Left

- (A test on log fold changes: T621.)

## Tests

- `crates/calc/src/western.rs`: `three_groups_match_scipy` (the three pairs: difference, interval, Prob).
- `crates/core/src/analysis/western.rs`: two groups (the Tukey note).

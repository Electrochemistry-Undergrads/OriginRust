# T621: Western blot statistics on log2 fold changes

**Status:** done 2026-12-01 (Claude Windows "claude:3", statistics 54). Western Blot Quantification has the option
`Log2 fold changes (geometric means)` (`--log2`): fold changes are normalized to the control's geometric-mean ratio
and every statistic (group intervals, Welch, ANOVA, Dunnett, Tukey) runs on their log2. Means and intervals are shown
on the fold scale, Tukey's pairs as ratios of geometric means, and the graph draws interval ends instead of SEM bars.
Checked against scipy on the log2 scale (`tools/western-ref.py`). Not measured in Origin.
**Size:** S. **Spec:** statistics 54. **Source:** T620 Left.

## Left

- Nothing planned.

## Tests

- `crates/calc/src/western.rs`: `log2_fold_changes_match_scipy` (group means/intervals, Welch, ANOVA, Tukey ratios).
- `crates/core/src/analysis/western.rs`: two groups on log2 (geometric means 1 and 2, the Tukey ratio, the graph).
- `crates/cli/tests/analyze.rs`: `western_blot_runs_from_the_command_line` (`--log2`).

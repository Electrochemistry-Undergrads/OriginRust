# T593: Western blot quantification across groups (one-way ANOVA, Dunnett)

**Status:** done 2026-11-30 (Claude Windows "claude:3", statistics 54). Western Blot Quantification (T584) adds the
one-way ANOVA of the lanes' fold changes (F and its probability, in a note) and Dunnett's many-to-one test of each
group against the control with the pooled variance (Prob (Dunnett) column), next to the per-group Welch tests.
Checked against `scipy.stats.f_oneway` and `scipy.stats.dunnett` (`tools/western-ref.py`). Not measured in Origin.
**Size:** S. **Spec:** statistics 54. **Source:** T584 Left.

## Left

- A test on log fold changes. (Tukey's all-pairs comparisons: T620.)

## Tests

- `crates/calc/src/western.rs`: `three_groups_match_scipy` (ANOVA and Dunnett).
- `crates/core/src/analysis/western.rs`: two groups (Dunnett as the pooled t test, F(1, 4)).
- `crates/cli/tests/analyze.rs`: `western_blot_runs_from_the_command_line` (the ANOVA note).

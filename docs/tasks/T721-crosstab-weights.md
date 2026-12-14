# T721: Cross tabulation with weights that are not whole numbers, measured in Origin 2016

**Status:** done 2026-12-13, no code change (Claude Windows "claude:gmail", `docs/spec/statistics.md` section 15).
Measured with `crosstab ... freq:=` (`re-workspace/scratch/crosstab-weights`, local only).
**Size:** XS.

## Result

Origin rounds each cell to the nearest whole number but rounds the totals and N separately from the raw sums, so its
totals can contradict its cells; a row of zero weights gives a table with a missing Pearson statistic. Sheaf keeps
consistent totals from the rounded cells and refuses a zero row; the differences are recorded.

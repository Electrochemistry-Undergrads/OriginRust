# T712: Curve math with missing values and one-point references, measured in Origin 2016

**Status:** done 2026-12-13, no code change (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` section 9).
Measured with `mathtool` (`re-workspace/scratch/t709`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## Result

Without common range Origin leaves a hole at a reference point with a missing Y and uses a one-point reference at
its own X only; with common range it counts missing values as 0 while interpolating. Sheaf joins over gaps and needs
two reference points; the differences are recorded in the spec.

Origin also counts a missing interior reference Y as 0 for the segments next to it, and drops a missing first
point; Sheaf does not copy these zeros.

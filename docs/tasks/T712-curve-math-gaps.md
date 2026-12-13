# T712: Curve math with missing values and one-point references, measured in Origin 2016

**Status:** done 2026-12-13, no code change (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` section 9).
Measured with `mathtool` (`re-workspace/scratch/t709`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## Result

Without common range Origin leaves a hole at a reference point with a missing Y and uses a one-point reference at
its own X only; with common range it counts missing values as 0 while interpolating. Sheaf joins over gaps and needs
two reference points; the differences are recorded in the spec.

## Left

- A data X between a valid and a missing reference point (does Origin's hole cover the segments next to it?), then
  decide whether to copy the holes.

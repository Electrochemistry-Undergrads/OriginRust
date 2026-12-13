# T716: Linear fits of a y that does not vary, measured in Origin 2016

**Status:** done 2026-12-13, no code change (Claude Windows "claude:gmail", `docs/spec/fitting-linear.md`). Measured
with `fitlr`, `nlfit` (Line) and `fitpoly` on y = 5 at x 1..6 (`re-workspace/scratch/t716`, local only).
**Size:** XS.

## Result

Origin leaves r, R-square and adjusted R-square missing for `fitlr` and the nonlinear fit, as Sheaf does; only
`fitpoly` reports r = 0.

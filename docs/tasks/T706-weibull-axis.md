# T706: Weibull probability axis limits and increment, 15 ranges measured in Origin 2016

**Status:** done 2026-12-13, no code change (Claude Windows "claude:gmail", `docs/spec/graphing.md` section 4). Measured
with `plotxy`, `layer.y.type=10` and `layer -a` (`re-workspace/scratch/t706`, local only). From the spec survey of
2026-12-11.
**Size:** XS.

## Result

The table of 15 ranges is in the spec. Origin's limit list reaches 0.0001 and 99.99 (Argos's stops at 0.001 and
99.9), and no simple rule reproduces every default `inc`; Argos's thresholds match 12 of 15.

## Left

- Read the tick labels of a 0.0001..0.1 and a 10..99.99 axis (which entries are major) before extending
  `WEIBULL_TICKS`, and find the `inc` rule (more ranges around limits ending at 10 and 50).

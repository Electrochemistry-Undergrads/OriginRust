# T717: Kaplan-Meier quartile limits when the quartile is not reached, measured in Origin 2016

**Status:** done 2026-12-13 (Claude Windows "claude:gmail", `docs/spec/statistics.md` section 20). Measured with
`kaplanmeier` (`re-workspace/scratch/t715`, local only). From the spec survey of 2026-12-11.
**Size:** XS.

## What it does

A quartile whose estimate is never reached gets no limits; Argos gave its lower limit where the lower limit of `S`
reached the level.

## Tests

- `crates/calc/src/survival.rs` (`a_quartile_that_is_not_reached_has_no_limits`).

# T697: Differentiate, smooth and normalize rules left unknown, measured in Origin 2016

**Status:** done 2026-12-12 (Claude Windows "claude:gmail", `docs/spec/analysis-tools.md` sections 2, 3 and 4).
Measured in Origin 2016 with one LabTalk script (`re-workspace/scratch/t697`, local only). From the spec survey of
2026-12-11.
**Size:** XS.

## What it does

- Smoothing derivative: the outer half windows are multiplied by `order!` (Sheaf doubled only order 2); the default
  window of 21 points is now measured.
- Percentile smoothing: element `ceil(m p / 100)` confirmed where `m p / 100` is a whole number (no code change).
- Normalize by mode: the smallest of tied values confirmed (no code change).

## Tests

- `crates/calc/tests/origin_differentiate.rs` (`higher_order_smoothing_derivatives_multiply_the_outer_half_windows_by_order_factorial`,
  `the_default_window_of_a_smoothing_derivative_is_21_points`), `crates/calc/tests/origin_smooth.rs`
  (`percentile_takes_element_ceil_m_p_over_100_when_that_is_a_whole_number`), `crates/calc/tests/origin_normalize.rs`
  (`mode_with_tied_counts_divides_by_the_smallest_tied_value`).

# T503: Time scales of the proportional-hazards test

**Status:** done 2026-11-27 (Claude Windows "claude:3", statistics 52). Left item of T458 (claude:gmail's); R's
`cox.zph` transforms, not measured in Origin. Residual graphs of the scaled Schoenfeld residuals added 2027-01-01
(Claude, branch small-p2): `--ph-graph`, the window's checkbox.
**Size:** S. **Source:** T458 "Left".

## What it does

Cox Proportional Hazards' "Test proportional hazards" can test against the rank of the failure times (as before),
one minus the left-continuous Kaplan-Meier estimate (R's default), the time itself or its logarithm; CLI `analyze cox
--ph-test --ph-transform rank|km|identity|log`.

## Tests

- `crates/calc/src/cox.rs`: `the_ph_test_takes_rs_time_transforms`, `scaled_schoenfeld_slope_is_the_test_and_its_mean_the_coefficient`,
  `least_squares_line_is_the_line_or_none`.
- `crates/calc/tests/it/cox_scaled.rs` (lifelines 0.30.3 residuals and statistics); `cox_redundant.rs`
  (`scaled_residuals_agree_with_the_test_on_years_and_their_powers`).
- `crates/core/src/analysis/lifedist.rs`: the KM note; `cox_schoenfeld_graphs_one_per_covariate` (the values and the plots),
  `cox_schoenfeld_graphs_need_finite_values_on_the_time_scale`.
- CLI `cox` test (`--ph-transform km`, `--ph-graph`).
- `crates/app/src/app/ui_tests.rs`: `the_cox_window_draws_the_scaled_schoenfeld_residuals`.

## Left

- The exact score form of R 3.0's cox.zph; a smoothed curve through the scaled residuals (R draws a spline).

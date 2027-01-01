# T532: Residuals of Life Data Regression

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", statistics 48); the probability plot of the Cox-Snell residuals added (`--residual-plot`, statistics 48). T515's "Left" (residual plots): Life Data
Regression writes the standardized and Cox-Snell residuals of each case with its censoring flag ("Standardized and
Cox-Snell residuals", `argos analyze lifereg --residuals`). Not measured in Origin.
**Size:** S. **Spec:** statistics 48.

## Left

- Residuals of failure windows.

## Tests

- `crates/calc/src/lifereg.rs`: `weibull_cox_snell_residuals_add_up_to_the_failures`.
- `crates/core/src/analysis/lifedist.rs`: `life_regression_writes_residuals`, `life_regression_plots_the_cox_snell_residuals`, `the_cox_snell_plot_positions_match_a_hand_calculation`, `a_cox_snell_plot_without_a_failure_is_a_note_not_a_panic`, `the_residual_plot_follows_the_percentile_graph_and_skips_windows`.
- `crates/cli/tests/analyze.rs`: `life_data_regression_runs_from_the_command_line` (`--residuals`, `--residual-plot`).

# T532: Residuals of Life Data Regression

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", statistics 48). T515's "Left" (residual plots): Life Data
Regression writes the standardized and Cox-Snell residuals of each case with its censoring flag ("Standardized and
Cox-Snell residuals", `argos analyze lifereg --residuals`). Not measured in Origin.
**Size:** S. **Spec:** statistics 48.

## Left

- Residual plots (a probability plot of the Cox-Snell residuals); residuals of failure windows.

## Tests

- `crates/calc/src/lifereg.rs`: `weibull_cox_snell_residuals_add_up_to_the_failures`.
- `crates/core/src/analysis/lifedist.rs`: `life_regression_writes_residuals`.
- `crates/cli/tests/analyze.rs`: `life_data_regression_runs_from_the_command_line` (`--residuals`).

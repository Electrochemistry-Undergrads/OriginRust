# T515: Life data regression with arbitrary censoring

**Status:** done 2026-11-28 (Claude Windows "claude:gmail", statistics 48). T391's "Left" (Origin 2026b regression
with life data): Statistics > Survival Analysis > Life Data Regression... ("Failure windows") and `argos analyze lifereg
--windows` take covariates with start and end columns, so rows may be exact, right-, left- or interval-censored. Not
measured in Origin.
**Size:** S. **Spec:** statistics 48.

## Left

- A frequency of windows per covariate setting (factor covariates are T516, residuals T532).

## Tests

- `crates/calc/tests/lifereg_interval_reference.rs`: 60 rows, three distributions, against scipy
  (`tools/lifereg-interval-ref.py`).
- `crates/core/src/analysis/lifedist.rs`: `life_regression_with_failure_windows`.
- `crates/cli/tests/analyze.rs`: `life_data_regression_runs_from_the_command_line` (`--windows`).

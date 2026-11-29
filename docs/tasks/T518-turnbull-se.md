# T518: Standard errors and confidence limits of the Turnbull estimate

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 53). T409's "Left": Statistics > Survival
Analysis > Nonparametric Analysis (Arbitrary Censoring)... and `sheaf analyze turnbull` give each interval's
probability and survival a standard error from the observed information (intervals with no probability held at
zero; Greenwood's with exact and right-censored rows), survival limits at a chosen level clipped to 0..1, and an
optional dotted band on the survival graph. Not measured in Origin.
**Size:** S. **Spec:** statistics 53.

## Left

- Bootstrap or likelihood-ratio limits, which behave better near 0 and 1; comparing groups.

## Tests

- `crates/calc/tests/turnbull_reference.rs`: the standard errors of both cases against numpy/scipy
  (`tools/turnbull-ref.py`).
- `crates/calc/src/turnbull.rs`: `exact_and_right_censored_standard_errors_are_greenwood`,
  `intervals_without_probability_are_held_at_zero`.
- `crates/core/src/analysis/lifedist.rs`: `a_turnbull_estimate_has_standard_errors_and_limits`.
- `crates/cli/tests/analyze.rs`: `turnbull_estimate_runs_from_the_command_line` (`--confidence`, `--band`).
- `crates/app/src/app/ui_tests.rs`: `the_survival_menu_makes_a_turnbull_estimate`.

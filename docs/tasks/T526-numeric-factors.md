# T526: Numeric covariates taken as factors

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 48). T524's "Left": Life Data Regression and Cox
take named numeric covariates as factors ("Numeric covariates as factors", `--as-factor COL,...`), one indicator per
value, with the reference levels of T524. Not measured in Origin.
**Size:** S. **Spec:** statistics 48 (and 52).

## Left

- Interactions are T527.

## Tests

- `crates/core/src/analysis/lifedist.rs`: `text_covariates_become_indicator_columns` (codes 1, 2, 3 against hand-made
  indicators, with a reference, the refusal).
- `crates/cli/tests/analyze.rs`: `a_text_covariate_takes_a_chosen_reference_level` (`--as-factor`).
- `crates/app/src/app/ui_tests.rs`: the Cox and Life Data Regression dialogs show the field.

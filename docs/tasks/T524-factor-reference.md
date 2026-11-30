# T524: Chosen reference levels of text covariates

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 48). T516's "Left": Life Data Regression and Cox
Proportional Hazards take reference levels of their text covariates ("Reference levels of text covariates",
`--reference LEVEL,...`), and a note names each text covariate's baseline. Not measured in Origin.
**Size:** S. **Spec:** statistics 48 (and 52).

## Left

- Interactions; numeric columns treated as factors on request.

## Tests

- `crates/core/src/analysis/lifedist.rs`: `text_covariates_become_indicator_columns` (a chosen reference against
  hand-made indicators, the note, the refusal).
- `crates/cli/tests/analyze.rs`: `a_text_covariate_takes_a_chosen_reference_level`.
- `crates/app/src/app/ui_tests.rs`: the Cox and Life Data Regression dialogs show the field.

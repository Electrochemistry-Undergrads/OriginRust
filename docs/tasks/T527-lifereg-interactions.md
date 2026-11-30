# T527: Interaction terms in Life Data Regression and Cox

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 48). T526's "Left": Life Data Regression and Cox
take interaction terms `A*B` of two covariates ("Interactions", `--interaction A*B`): the products of their design
columns (numeric, text or numeric-as-factor). Not measured in Origin.
**Size:** S. **Spec:** statistics 48 (and 52).

## Left

- Three-way interactions; centring the covariates of an interaction.

## Tests

- `crates/core/src/analysis/lifedist.rs`: `text_covariates_become_indicator_columns` (a factor-by-numeric interaction
  against hand-made products, Cox, the refusals).
- `crates/cli/tests/analyze.rs`: `a_text_covariate_takes_a_chosen_reference_level` (`--interaction`).
- `crates/app/src/app/ui_tests.rs`: the Cox and Life Data Regression dialogs show the field.

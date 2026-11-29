# T516: Text (factor) covariates in life data regression and Cox

**Status:** done 2026-11-28 (Claude Windows "claude:gmail", statistics 48 and 52). T391/T408's "Left": a text
covariate column in Life Data Regression or Cox Proportional Hazards (menu, `sheaf analyze lifereg` and `cox`) becomes
indicator columns for its levels after the first. Not measured in Origin.
**Size:** S. **Spec:** statistics 48, 52.

## Left

- A chosen reference level, interactions, numeric columns treated as factors on request.

## Tests

- `crates/core/src/analysis/lifedist.rs`: `text_covariates_become_indicator_columns` (both tools equal hand-made 0/1
  columns).

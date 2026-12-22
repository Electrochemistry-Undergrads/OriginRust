# T528: Exponential smoothing with estimated initial states

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 42). T513's "Left" (Origin 2024b Time Series
Analysis app): Statistics > Exponential Smoothing Forecast ("Initial states: Estimated") and `argos analyze forecast
--initial estimated` fit the initial level, trend and seasonals of the additive models by least squares with the
constants, and the automatic model's AIC counts them. Not measured in Origin.
**Size:** S. **Spec:** statistics 42.

## Left

- Multiplicative errors (the multiplicative season with estimated states and the damped one in the automatic model
  are T529).

## Tests

- `crates/calc/tests/expsmooth_init_reference.rs`: four cases with given constants and three with fitted ones against
  numpy and statsmodels (`tools/expsmooth-init-ref.py`).
- `crates/calc/src/expsmooth.rs`: `estimated_initial_states_never_fit_worse_and_an_exact_line_is_found`.
- `crates/core/src/analysis/expsmooth.rs`: `fixed_simple_smoothing_and_the_forecast_columns` (the note).
- `crates/cli/tests/analyze.rs`: the forecast test (`--initial estimated`, the refusal).

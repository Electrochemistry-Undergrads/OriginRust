# T513: Exponential smoothing with an automatic model

**Status:** done 2026-11-28 (Claude Windows "claude:gmail", statistics 42). T374/T427's "Left": Statistics >
Exponential Smoothing Forecast... ("Choose the model by AIC") and `sheaf analyze forecast --model auto` fit every model
the series allows (simple, Holt, damped Holt, additive, damped additive and multiplicative Holt-Winters with the period)
and keep the smallest AIC. Not measured in Origin.
**Size:** S. **Spec:** statistics 42.

## Left

- Multiplicative errors (estimated initial states are T528, the damped multiplicative season in the automatic model T529).

## Tests

- `crates/calc/src/expsmooth.rs`: `the_automatic_model_follows_the_shape_of_the_series` (flat: simple; trend: Holt;
  seasonal: Holt-Winters; the choice has the smallest AIC listed).
- `crates/cli/tests/analyze.rs`: `exponential_smoothing_forecast_runs_from_the_command_line` (`--model auto`).

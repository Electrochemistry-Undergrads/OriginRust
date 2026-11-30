# T529: Estimated initial states for multiplicative Holt-Winters

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", statistics 42). T528's "Left": the multiplicative season
takes estimated initial states too (Levenberg-Marquardt from the heuristic ones, seasonals averaging 1), and the
automatic model keeps it with estimated states and also tries the damped multiplicative season. Not measured in
Origin.
**Size:** S. **Spec:** statistics 42.

## Left

- Multiplicative errors (ETS M models).

## Tests

- `crates/calc/tests/expsmooth_init_reference.rs`: the multiplicative case with given and fitted constants against
  scipy's `least_squares` and statsmodels (`tools/expsmooth-init-ref.py`).
- `crates/calc/src/expsmooth.rs`: `estimated_initial_states_never_fit_worse_and_an_exact_line_is_found`.
- `crates/cli/tests/analyze.rs`: the forecast test (`--model multiplicative --initial estimated`).

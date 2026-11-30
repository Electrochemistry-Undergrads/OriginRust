# T530: Log-log confidence limits of the Turnbull survival

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", statistics 53). T518's "Left": the Turnbull estimate's
survival limits can be log-log ones ("Limits: Log-log", `sheaf analyze turnbull --limits loglog`), which stay inside
(0, 1). Not measured in Origin.
**Size:** S. **Spec:** statistics 53.

## Left

- Bootstrap or likelihood-ratio limits; comparing groups.

## Tests

- `crates/calc/tests/turnbull_reference.rs`: the log-log limits of both cases against numpy (`tools/turnbull-ref.py`).
- `crates/calc/src/turnbull.rs`: `exact_and_right_censored_standard_errors_are_greenwood`.
- `crates/core/src/analysis/lifedist.rs`: `a_turnbull_estimate_has_standard_errors_and_limits`.
- `crates/cli/tests/analyze.rs`: `turnbull_estimate_runs_from_the_command_line` (`--limits loglog`).

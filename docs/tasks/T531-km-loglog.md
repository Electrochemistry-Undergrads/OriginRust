# T531: Log-log limits of the Kaplan-Meier curve

**Status:** done 2026-11-30 (Claude Windows "claude:gmail", statistics 20). Statistics > Survival Analysis >
Kaplan-Meier Estimator ("Log-log limits of the curve") and `argos analyze kaplan-meier --band --loglog` draw and write
log-log limits of the survival curve, which stay inside (0, 1); the default stays Origin's linear limits, and the
quartile limits are unchanged. Argos's option, not in Origin 2016.
**Size:** S. **Spec:** statistics 20.

## Left

- Log (arcsine) limits; log-log limits of the quartiles.

## Tests

- `crates/core/src/analysis/survival.rs`: `log_log_limits_of_the_curve_stay_inside_zero_and_one`.
- `crates/cli/tests/analyze.rs`: the Kaplan-Meier test (`--band --loglog`).

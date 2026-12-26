# T830: Cox regression no longer stops short without a word

**Status:** done 2026-12-26 (cloud session). With covariates nearly but not exactly redundant (a year, its square and
its cube; a start and an end time in microseconds) Newton's method could stop far from the maximum and report that
iterate. Such data are now fitted on covariates made orthogonal within the strata; what still cannot be trusted is
refused with advice. Fits without this trouble keep their numbers to the last bit, and the measured Origin cases their
results (statistics 52, "Covariates close to redundant", with counts before and after).
**Size:** S. **Source:** "Left" of `docs/tasks/T822-cox-speed.md`. **Spec:** statistics 52.

## Left

- **Life regression** (`argos_calc::lifereg`) has the same fault and is not fixed. With a year, its square and its cube
  (300 sets of 100 cases) against the fit in centred powers: Weibull and exponential wrong in 300 sets (log-likelihood
  off by up to 23), lognormal in 290 (up to 1.0), none refused or warned. A year and its square, two times in
  microseconds and ordinary data were right. `argos-calc` has no logistic or probit regression.
- Argos still refuses data that a 45-digit fit answers: 173 of the 300 sets of shares, 55 of the time sets and 27 of
  the pairs (the checks of T822 at `b = 0`, or a second fit that does not end at the maximum; the sweep did not count
  which).
- Where one case alone is left in a risk set with a weight no double holds (a far-out value), its residual and the
  proportional-hazards test are missing (older than this task).
- With values far from the rest and no covariate close to the others, an iteration that does not end at the maximum is
  still reported without a warning when the second fit does not end there either; 300 such sets showed no wrong number
  among the 244 with a reference fit (44 had none).

## Tests

- `crates/calc/tests/it/cox_redundant.rs`: year, square and cube against centred powers, and start and end in Unix
  microseconds against start and duration (20 sets each, at both stopping rules); strata at levels far apart; the
  refusal and its advice.

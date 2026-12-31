# T830: Cox regression no longer stops short without a word

**Status:** done 2026-12-26 (cloud session). With covariates nearly but not exactly redundant (a year, its square and
its cube; a start and an end time in microseconds) Newton's method could stop far from the maximum and report that
iterate; with values far from the rest Origin's stopping rule could settle there too, on a step the halving had cut
short. Such data are now fitted on covariates made orthogonal within the strata, the rule settles only where the next
step promises little as well, and what still cannot be trusted is refused with advice. Fits without this trouble keep
their numbers to the last bit, and the measured Origin cases their results (statistics 52, "Covariates close to
redundant", with counts before and after). The life regression (`argos_calc::lifereg`, statistics 48) had the same
fault and is fixed the same way (`crates/calc/tests/it/lifereg_redundant.rs`).
**Size:** S. **Source:** "Left" of `docs/tasks/T822-cox-speed.md`. **Spec:** statistics 52.

## Left

- `argos-calc` has no logistic or probit regression.
- Argos still refuses data that a 45-digit fit answers: 173 of the 300 sets of shares, 55 of the time sets and 27 of
  the pairs (the checks of T822 at `b = 0`, or a second fit that does not end at the maximum; the sweep did not count
  which).
- Where one case alone is left in a risk set with a weight no double holds (a far-out value), its residual and the
  proportional-hazards test are missing (older than this task).
- **For the owner to decide**: with values far from the rest the likelihood can have a long flat shelf, and Origin's
  stopping rule ends on it. Argos keeps Origin's numbers there (measured case `far_big056`), without a warning, in 6 to
  14 of 100 random far-value sets more than 0.1 in log-likelihood below the maximum. Newton's method goes on past the
  rule anyway, so a line in the report ("the maximum is X higher") would cost no time.
- The 600 far-value sets once compared with Origin (statistics 52) were not compared again; by random sets of that kind
  about 1 in 100 now goes on past the iterate that Origin reports.
- At tolerance 0, which the application never uses, Newton's method may stop on such a shelf or a long shallow ridge:
  0.01 to 2 in log-likelihood below the maximum in about 1 of 100 sets with far values beside near copies.
- The second fit after a plain run without an iterate has no test: no case is known that rounding does not decide.

## Tests

- `crates/calc/tests/it/lifereg_redundant.rs`: a year, its square and its cube for Weibull, exponential and lognormal (20 sets
  each) against centred powers, log-likelihood, cube and median with limits; a covariate that is a sum of two others is
  refused (5 sets).
- `crates/calc/tests/it/cox_redundant.rs`: year, square and cube against centred powers, and start and end in Unix
  microseconds against start and duration (20 sets each, at both stopping rules); strata at levels far apart; the
  refusal and its advice; five sets with far values beside near copies: two refused, one that the stopping rule ended
  5.36 below the maximum, one 0.18 below it, one with a small but sound pivot.

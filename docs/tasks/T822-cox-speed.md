# T822: Cox regression quick on large tables

**Status:** done 2026-12-25 (cloud session). Cox regression took time with the square of the rows or worse (the
Kaplan-Meier estimate before each failure walked the whole table again for every earlier failure time; the risk-set
sums were rebuilt for every failure). Every part is now one pass over the sorted cases, and the numbers are the same up
to rounding (statistics 52, "Large tables"). The same report path was slow with many strata or groups (a free column
name was searched for every result column, and every added plot recoloured all of them); both are fixed. The
Turnbull standard errors are summed in blocks instead of row by row.
**Size:** S. **Source:** `docs/tasks/origin-comparison-open-points.md`. **Spec:** statistics 52.

Times in a release build on a shared 4-core machine, 5 covariates, distinct times, 30 % censored:

| Rows | Fit before | Fit after | Report before | Report after |
|---|---|---|---|---|
| 1,000 | 0.20 s | 0.012 s | 0.23 s | 0.004 s |
| 10,000 | 127 s | 0.074 s | not run (21.9 s at 5,000) | 0.038 s |
| 100,000 | not run | 0.53 s | not run | 0.40 s |

The fit is `argos_calc::cox`; the report is the whole analysis in `argos-core` with 4 strata in the table and the
default settings (no strata used). With half as many strata as rows and every output on, the report takes 0.005 s at
1,000 rows (before: 3.7 s), 0.05 s at 10,000 and 0.52 s at 100,000.

Kaplan-Meier, log-rank, Weibull and life-regression routines of `argos-calc` showed no square cost in the rows (at
10,000 rows: 1 ms, 1 ms, 10 ms, 28 ms).

A fault older than this task, found in its review and fixed here: with three or more covariates, two that were
redundant but for the rounding of their stored values were fitted with meaningless numbers instead of refused
(statistics 52, "How Argos tells redundancy").

## Left

- Turnbull with many distinct intervals still takes seconds (its iteration, up to 200,000 steps; 7 s on 10,000 rows of
  inspection windows).
- The log-rank test of hundreds of groups costs the square of the groups at every event time (the Kaplan-Meier report
  with 500 groups takes about a second).
- A copy of a covariate that carries more rounding than its stored value shows (`(a + 1e6) - 1e6`) is fitted beside a
  third covariate in tables below about 200 rows: the stored values really differ, so the test cannot see it.
- The sentence of statistics 52 on 600 data sets with far-out values was measured before the second redundancy test. A new
  sweep of 12,000 sets found nothing against it.
- Older than this task: with covariates that are nearly but not exactly redundant (a year, its square and its cube,
  2000 to 2024), Newton's method can stop because no step raises the likelihood, far from the maximum, and the iterate
  is reported without a warning (likelihood-ratio statistic near 0 or negative). A task of its own: refuse when the
  iteration stalls with a large gradient, or fit on orthogonalized covariates (T830).

## Tests

- `crates/calc/tests/it/cox_large.rs`: 100,000 rows in one stratum and in 50,000 within two minutes each; survival,
  residuals and the Kaplan-Meier estimate of 300 rows against every risk set summed anew.
- `crates/calc/src/cox.rs`: a covariate typed again with an offset is refused beside a third one, also when the strata
  shift it.
- `crates/calc/tests/it/cox_large.rs`: start and end times in Unix seconds beside age are fitted and agree with start and
  duration (1,000 and 100,000 rows); a shared placeholder value in two covariates of one row is fitted.
- `crates/core/src/worksheet.rs`: the next free short name among other names and up to three letters.

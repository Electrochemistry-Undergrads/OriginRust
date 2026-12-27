# T797: Survival and ROC to Origin's published options

**Status:** done 2026-12-25.
**Size:** L.

## Goal

Origin's published pages describe a rule for the ROC cut-point, several censoring values and more plots for
Kaplan-Meier, and a Weibull Fit tool. Argos had none of these.

## Origin facts

From OriginLab's published pages. None of these was measured, except where it says so.

- ROC algorithm: the optimal cut-point is where sensitivity and specificity are closest to equal (`min |1 - x - y|`).
  The ROC dialog page has "Speed Mode" (bounds of 100 equal intervals) and a box that marks the cut-point.
- Kaplan-Meier dialog and tutorial: "Censoring Value(s)" (the tutorial uses 0 and 2), plots of 1 - S, hazard and
  log survival, and pairwise comparisons. The tutorial's hazard graph is the cumulative hazard, -ln S.
- Weibull Fit tutorial: a table of Intercept, Scale, Weibull Scale and Weibull Shape with errors and limits.
- Cox covariance and correlation matrices are in Origin's `phm_Cox` report (measured, suite `cox`).

## What it does now

- ROC: the best cut-off is by default the one where sensitivity is closest to specificity. Youden's index, Argos's
  rule until now, is a choice. The cut-point can be marked on the graph. Speed Mode is a choice.
  `--cutpoint`, `--mark-cutpoint`, `--speed`.
- Kaplan-Meier: a list of censoring values. Optional columns and graphs of 1 - S, -ln S and ln S. Pairwise tests for
  three or more groups, with no correction for multiplicity (a note says so).
  `--censor 0,2 --one-minus --hazard --log-survival --pairwise`.
- Kaplan-Meier standard error of the mean: the factor D / (D - 1) now also applies when events and censored cases are
  tied at the largest time. See below.
- Weibull Fit is new: Statistics > Survival Analysis > Weibull Fit, `argos analyze weibull-fit`, MCP `analyze` with
  `weibull_fit`. Maximum likelihood for right-censored times; survival plot with limits, hazard plot, covariance
  matrix, frequency column.
- Edge cases: equal ROC test values give no best cut-off (a note says why). A pair of groups without variance has
  missing values, and pairs are made for at most 64 groups. The Weibull fit (also in Distribution Overview) takes
  failures tied at one time when a case is censored later.
- A life-distribution fit refused for too few failures (Weibull Fit, Distribution Fit, Life Distribution) says how
  many are needed: 1 for the exponential, 2 otherwise.
- Cox: the report sheet has the covariance and correlation matrices.
- Spec `statistics.md` sections 19, 20 (with the new 20.5) and 52.

Old scripts get other numbers in two places: the ROC "Best cut-off" (use `--cutpoint youden` for the old one) and the
Kaplan-Meier mean error in the tie case above.

## How it was checked

- Kaplan-Meier tutorial: the 30 cases were read off its report picture (scratch only). Argos gives the printed
  survival and errors, quartiles with limits, means 32.02222 (SE 4.53441) and 46.4 (SE 5.26463), log-rank 4.73554,
  Breslow 4.91804 and Tarone-Ware 4.89582. The hazard graph ends at 1.86 and 0.68 as the tutorial's.
- The second mean error was 4.80592 before this task: group 2 has an event and six censored cases at time 60, and its
  curve does not reach 0. No measured Origin case has that tie, so the measured cases do not change.
- Pairwise tests of three groups (75 random cases): all nine statistics agree with lifelines.
- ROC cut-point: agrees with a direct scan of all cut-offs; by eye the two red points of the tutorial's picture are
  those of this rule, not Youden's.
- Weibull: estimates, covariance and log-likelihood against scipy. The script, for times 3, 5, 8, 12, 15+, 21, 30+,
  34, 40+, 55: maximise `sum(z - e^z - ln s)` over events and `sum(-e^z)` over censored cases,
  `z = (ln t - mu) / s`, by Nelder-Mead; covariance is the inverse of the negative finite-difference Hessian
  (step 1e-4).
- The tutorial's table follows the relations Argos uses, to the rounding of its printed inputs: intercept 4.19593
  (SE 0.05884) gives Weibull Scale 66.415 (59.181 to 74.534); scale 0.49495 (SE 0.0481) gives limits 0.40911 to
  0.59880 and shape 2.0204 (1.6700 to 2.4443). Its data are not public.
- Tests in calc, core, ops, mcp and the CLI's `analyze` tests; app tests that click the new controls.

## Not measured

- Speed Mode's treatment of a value on a bound.
- Origin's pairwise comparisons, the columns of its extra Kaplan-Meier plots, and the factor of the mean error at a
  tie (taken from the tutorial).
- Weibull Fit: all of it. That the printed log-likelihood is of ln t is inferred from its size.

## Left

- Weibull Fit's least-squares method (no published formula), its probability plot and percentile lines, and the X
  minimum and maximum of its plots.
- ROC: several state ranges, comparing curves, partial area.

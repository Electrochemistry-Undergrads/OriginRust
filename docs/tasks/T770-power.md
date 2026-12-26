# T770: Power and sample size: published formulas, Poisson rates, estimation, power curve

**Status:** done 2026-12-23. **Size:** M. **Spec:** statistics 12, 12.1, 12.2.

## Goal

The powers of the proportion and variance tests were Argos's own ([T415](T415-power-proportions-variances.md)), the power tool had
no Poisson rates, no actual power, no list of alternatives, no curve, and Sample Size for Estimation was missing.

## Origin facts

From OriginLab's published help (the newest Origin). Nothing here was run in Origin.

- Formulas: the pages `pss-one-prop-algorithm`, `pss-two-prop-algorithm`, `pss-one-var-algorithm`, `pss-two-var-algorithm`,
  `pss-one-poissonrate-algorithm`, `pss-two-poissonrate-algorithm` under docs.originlab.com/origin-help.
- Dialogs: the `...-dialog` pages next to them and `sample-size-estimation-dialog`.
- Numbers: the result sheets pictured in the tutorial docs.originlab.com/tutorials/power-samplesize.

| Printed there | Origin | Argos |
|---|---|---|
| one proportion, 0.05 against 0.02, greater, powers 0.8 and 0.9 | 191 (0.80116), 289 (0.90033) | same |
| two proportions, 0.3 and 0.15, greater, 0.8 | 95 (0.80082) | same (before: 93) |
| one variance, 0.02 against 0.04, two-sided, 0.8 and 0.9 | 38 (0.80667), 48 (0.90211) | same |
| two variances, 0.75 and 1, two-sided, sizes 40 and 50, Levene | 0.12877, 0.15164 | same |
| the same, F test | 0.14226, 0.16783 | same |
| one rate, 8 against 5, greater, 0.8, 0.9, 0.95 | 5 (0.85799), 6 (0.90281), 8 (0.9554) | same |
| two rates, 12 and 8, greater, 0.8 | 8 (0.81191) | same |
| estimation of a mean, standard deviation 200, margin 25, 95 % | 249 | same |

- The one-variance run is two-sided ("Not Equal" in the picture). That settles the doubt of the scouting report.
- In the Levene formula the ratio is that of the standard deviations, while the dialog takes variances.

## What it does now

- **Two proportions:** the pooled test is the default. The unpooled one stays as an option (`--unpooled`). `--pooled` is still
  accepted, for this test only. A stored request without the field means the unpooled test, as when it was stored.
- **Two variances:** Levene's and the F test, a box each, both on; a column and a curve for each.
- **Poisson rates:** one and two samples, with exposures.
- **Alternative Hypothesis:** Not Equal, Greater Than or Less Than for the proportion, variance and rate tests. A sample size for
  the wrong side is refused.
- **The table:** Target Power, Sample Size, Actual Power; or Sample Size, Power. Several alternatives give a block of rows each.
- **Power Curve:** a sheet with the points and a graph for each method, for every test but the ANOVA.
- **Sample Size for Estimation:** six parameters, both directions, two-sided or a bound.
- Statistics > Power and Sample Size, `argos analyze power`, `argos analyze estimation-size`, and both as MCP `analyze` tools.
  The command line has `--save` for the project with the curves.
- The powers of the t tests and the ANOVA were measured and did not change below 10 000 degrees of freedom. Above that the Student
  quantile is right now: the library's gave 1.83 for 1.96 at 1e7 and did not end at 1e8. The ANOVA too: for a sum of squares of
  1e-5 its size is 963 470 (before: 963 162), and for 1e-7 the search ends. A t test whose effect is too small for 1e9
  observations says that, no longer "the effect is zero".

## How it was checked

- `crates/calc/tests/it/origin_doc_power.rs`: the table above at the printed digits; scipy for further powers (1e-10), sample sizes
  (exact), margins (1e-9); large samples, refusals, small second groups. Reference: `tools/power-estimation-ref.py`.
- `crates/core/src/analysis/power.rs`: columns, alternatives, stored requests, options of another test, the curves of all tests.
- Large samples against scipy: Poisson margins for expected counts up to 1e15, proportion bounds of 50 to 55 % and F test
  powers for 1e7 observations; ANOVA powers and sizes up to 5e8 per group against mpmath. The library's distributions gave
  wrong margins and powers there, or did not end.
- 688 random runs of `argos analyze` (margins of samples up to 1e7, F test powers) against scipy: no difference but two, where
  mpmath shows that scipy is off (points of 1e-6 at 9e6 and 1.6e9 degrees of freedom).
- Command line, MCP and window tests (`crates/app/src/app/ui_tests/power.rs`).
- The curves were compared by eye with the pictures of the tutorial.

## Not measured

- For estimation OriginLab prints no formula. The exact intervals are Argos's choice; only the mean has a printed number.
- Origin's smallest sample size, and what it reports for a power that the smallest sample already reaches, for the wrong side and
  for sizes that are not whole numbers.
- Where Origin ends its curves.

## Left

- The box with the assumptions (hypothesis, null value, alpha) beside Origin's power curve is not drawn; the notes have them.
- Alpha is not a column of the table (Origin prints it in some of its tables).
- No list of sizes or powers from a worksheet column, no report sheet in the layout of Origin.
- A one-sided t test has no named side: the measured power does not depend on it.

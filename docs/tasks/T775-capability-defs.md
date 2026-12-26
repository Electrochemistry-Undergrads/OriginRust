# T775: Process Capability follows OriginLab's published definitions

**Status:** done 2026-12-24; the binomial and Poisson analyses are left (see below).
**Size:** M.

## Goal

Process Capability (T365 and later) was Argos's own work: Origin 2016 has no such window. OriginLab publishes the whole
algorithm of its Statistical Process Control app. Where Argos differed, it now follows that page.

## Origin facts

- docs.originlab.com/app/algorithm-ca ("Algorithm for Capability Analysis"): the estimates of the deviations, the degrees
  of freedom, all indices, Z values and intervals.
- docs.originlab.com/app/algorithm-dt ("Algorithm for Data Transformation"): how the Box-Cox lambda is found.
- docs.originlab.com/app/tutorial-ca, tutorial-dt and tutorial-po: report pictures with printed numbers.

They describe the current app, not Origin 2016. `docs/spec/statistics.md`, section 36, has the formulas.

## What was different

- **Cpm** used the sample deviation (n - 1) and was empty with one limit. It is now the mean square about the target
  (divisor n), the nearer limit when the target is not in the middle, and defined with one limit.
- **The default within deviation of subgroups** was R bar / d2. The printed tables come from the pooled deviation over c4,
  so that is the default now. R bar is still there.
- **Degrees of freedom** of the within intervals: 0.9 (n - 1) for R bar, the printed factor for S bar, the number of
  moving ranges. They were Patnaik's (about 0.6 (n - 1) for moving ranges). The old ones are gone.
- **Box-Cox**: lambda was the most likely one. It is now the one with the least deviation, rounded to a multiple of 0.5
  unless that is switched off, and the scale is `x^lambda`.
- **Lognormal and Weibull**: only the percentile (ISO) method. The Z-score method is new and the default.
- `d2` has three decimals (1.128), which the printed Z.Bench of 5.084 needs.

## What it does now

- New numbers on the sheet: Z.LSL, Z.USL and Z.Bench (within and overall) with their limits, CCpk, the P value of "mean =
  target", the limits of all expected parts per million, and the deviation between subgroups.
- New choices in the window and on the command line: median moving range, mean squared successive difference, the length
  of the moving range, the unbiasing constants, a known mean and within sigma, the tolerance (6), the between/within
  analysis, the method of the lognormal and Weibull models, and rounding of lambda.
- One-sided bounds also give the upper bounds of the parts per million; the bound of a single limit is exact (noncentral
  t distribution).
- The graph also shows the target and the curve of the within deviation (normal model).
- Results that are already in a project are plain sheets and stay as they are. The same command gives other numbers than
  before for the cases listed above.

## How it was checked

- `tools/capability-definitions-ref.py` has the page's formulas a second time in numpy and scipy;
  `crates/calc/tests/it/capability_definitions_reference.rs` compares every number of every option (1e-9; fitted models 1e-7
  to 1e-8). It takes the place of seven older scripts and tests for the old definitions.
- The tutorials' sample project was opened with Argos and the printed tables were compared. Every printed digit of six
  data sets agrees. In the seventh, the Weibull fit, only the parts per million differ (1411.976 printed, 1411.436 here):
  the maximum of the likelihood is found a little differently. The table is in the spec; the data are not in the repository.
- The exact bound of a single limit was also compared with `scipy.stats.nct` for 2 to 150 values, levels from just above
  50 % to 99.99 % and limits on either side of the mean (1e-9). A bound above the Z itself, which happens with the mean
  beyond the limit and a level near 50 %, was wrong in the first version.
- Command line and window tests; pictures of the window and the graph.
- A known mean or within sigma is dropped when another model is chosen in the window; the command line refuses the pair.

## Not measured

- Which method is the default for lognormal and Weibull. The tutorial prints 0.995, and both methods round to that.
- Whether the capability window rounds lambda by default. The Data Transformation tutorial does.
- The constant c4' (the page only names it), and what is done with unequal subgroups in two places: the size used for the
  S bar factor (rounded mean here) and for the between deviation (harmonic mean here).
- The one-sided bounds are not in any picture.

## Left

- Binomial and Poisson capability analysis. Their formulas are on the same page.
- The "Boundary" boxes of the limits, and given parameters for Weibull and lognormal. The page has no formulas for them.
- Other nonnormal distributions, and Yeo-Johnson.
- Origin picks the Johnson transformation with another search (Chou, Polansky and Mason).
- The confidence limits of the Box-Cox lambda.

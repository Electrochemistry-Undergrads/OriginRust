# T799: Residual analysis and residual plots of fits

**Status:** done 2026-12-24.
**Size:** L.

## Goal

After a fit, look at the residuals the way Origin offers it: transformed residuals, outliers, a lack-of-fit test and the
six residual plots. And the AIC of Compare Models and Rank Models for large samples.

## Origin facts

From OriginLab's published pages; nothing was measured in Origin. The pages are named in
[fitting-residuals.md](../spec/fitting-residuals.md).

- Standardized, studentized and studentized deleted residuals, R value, Root-MSE, norm of residuals, the lack-of-fit
  table, the limit 2 for outliers, the percentiles `(i - 3/8) / (n + 1/4)`: formulas on the pages.
- Leverages, Cook's Distance and Atkinson's T: names only. Argos uses the usual definitions.
- AIC: from 40 points per parameter on, without the small-sample term (origin-help/postfit-comparefitfunc). Argos always
  added it. The 24 measured pairs have at most 6.7 points per parameter, so none of them speaks against the page.

## How it was checked

- `crates/fit/tests/it/residuals.rs`: statsmodels for a line, a fixed intercept, weights, a parabola and two variables;
  analytic derivatives for a nonlinear and a global fit; the lack-of-fit test with `anova_lm`
  (`tools/fit-residuals-ref.py`).
- The tutorial with a linear fit and an outlier (tutorials/linear-fitting) shows the data, the regular and the standardized
  residuals in its pictures. The input was typed from the picture, for a comparison in numpy only. All 10 values that can
  be read agree with the 5 decimals printed: the largest difference is 5e-6 for the regular and 4e-6 for the standardized
  residuals. Row 6: -4.47705 and -2.54889. With `n - 1` or `n` in place of `n - 2` the standardized ones are off by 0.14
  or more.
- AIC: `crates/fit/src/compare.rs` tests both sides of 40 points per parameter; the measured pairs still pass.
- `crates/core/tests/it/fit_residuals.rs` (sheets, graphs, weights, global fits, ROUT, saving), a command-line test, an MCP
  test, and `crates/app/src/app/ui_tests/fit_residuals.rs` (the controls of both windows, one undo step).
- The six plots, and the seven of a regression with two variables, were drawn with the command line and looked at.

## What it does now

- The Fit window has a page Residual Plots, and more ticks under Quantities and Residual Analysis on the page Advanced.
  Multiple Linear Regression has the same. Everything is off by default, so the reports are what they were.
- Columns beside the data, rows in the statistics sheet, the sheets `FitOutliers<n>` and `FitResidual<n>`, and a graph with
  a panel for each plot, or a graph for each plot.
- `argos fit --residuals ... --outliers --lack-of-fit --more-statistics --residual-plots ... --residual-type ...
  --residual-figure ...`; `residual_analysis` in the MCP tool `fit`.
- Compare Models and Rank Models say AIC instead of AICc, and leave the small-sample term out from 40 points per
  parameter on. With fewer points the numbers are the same as before.
- `argos fit --regress` now prints the warnings of the report, and `--rows` works with it (it was ignored without a word);
  `--x-range` is refused there.

## Found in the review

- Leverages dropped a parameter whose own part of the design was below 1e-8 without a word. On years as X the leverages of
  a cubic summed to 3 instead of 4, and an outlier was missed. Now the powers of X are taken about their mean, linear
  parameters are differentiated over a long step, and the limit follows the error of the derivatives. Checked in
  scratch against 60-digit arithmetic (mpmath): Cubic, `poly:4` with a fixed intercept, two variables that differ by
  1e-8, and Poly4 on 1990..2019 and 40..42 agree to 4e-6 or better. What cannot be told apart is left empty with a warning.
- "No outliers" was reported when the studentized residuals were not defined.
- The lack-of-fit test printed a sum of squares of 4e-25 for means that lie on the line. It is 0 now.

## Left

- Residuals of surface fits (the contour plot of the residuals), of implicit fits and of fits with X errors beyond the
  regular ones.
- Marking the outliers in the fitted curve, and X intercept.
- Only Origin can answer: the layout of its tables and plots, which ticks are on at first, the transformed residuals of a
  weighted fit, its formulas of Cook's distance and Atkinson's T, and the reference line and bins it draws.

# Residual analysis of fits

T799. Written on 2026-12-24 from OriginLab's published pages, not measured in Origin. Pages: "Residual Plot Analysis"
(origin-help/residual-plot-analysis), "Algorithms (Linear Regression)" (origin-help/lr-algorithm, equations 27 to 37 and the
sections Lack of fit table, Outliers and Residual Plots), the same sections of the polynomial and multiple regression
pages, the Quantities and Diagnostics tabs of the Linear Fit window (origin-help/lr-dialog), the Residual Plots page of
NLFit (origin-help/nlfit-dialog-settingstab), and the tutorial with a linear fit and an outlier (tutorials/linear-fitting).

## What Origin's pages say

With `r_i` the residual, `s^2` the residual sum of squares over its degrees of freedom, `h_i` the leverage (diagonal of
`F (F'F)^-1 F'`, `F` the derivatives by the free parameters; for a linear model the design matrix), `n` points and `p`
parameters:

| Name | Formula |
|---|---|
| Regular | `r_i` |
| Standardized | `r_i / s` |
| Studentized (internally) | `RI_i = r_i / (s sqrt(1 - h_i))` |
| Studentized Deleted (externally) | `RE_i = RI_i sqrt((n - p - 1) / (n - p - RI_i^2))` |
| R value, Root-MSE (SD), Norm of residuals | `sqrt(R^2)`, `s`, `sqrt(RSS)` |

- **Outliers**: the points with a studentized residual beyond 2, as a table.
- **Lack of fit** (repeated X values): `LFSS = sum (mean y_i - fitted)^2` with `c - p` degrees of freedom, `PESS = sum (y_ij
  - mean y_i)^2` with `n - c`, `c` distinct X values; F is the ratio of the mean squares. The page writes `c - 2`, and
  `c - 1` with a fixed intercept.
- **Leverages, Cook's Distance, Atkinson's T**: named, without formulas.
- **Six plots** of one chosen type of residual: against the independent variable (a graph for each variable), histogram,
  against the predicted value, against the order of the data, lag plot (`r_i` against `r_(i-1)`), and normal probability
  plot with the percentiles `(i - 3/8) / (n + 1/4)` of the ordered residuals.
- Orthogonal distance regression has one residual scatter plot only.

## What Argos does

`argos_fit::residuals` (the numbers), `argos_core::fitting::residuals` (where they go), `FitRequest::residuals` and
`MultiRegRequest::residuals`. Everything is off by default, so the measured report sheets are unchanged.

- **Leverages** come from an orthogonal basis of the design matrix, not from `(F'F)^-1`, and the powers of X are taken about
  the mean of X, also with a fixed intercept. So a far origin (years), another unit or a high order keeps the digits.
- **Nonlinear fits** use numeric derivatives at the result. A parameter in which the model is linear is differentiated
  over a long step, which gives all digits; the others over a short one. The difference between two steps is taken as
  the error of a derivative.
- **Parameters that depend on each other**: when the own part of a parameter is less than 1000 times that error (1e-12 of
  its size for the straight line, polynomials and multiple regression), the numbers cannot tell a superfluous parameter
  from a badly determined one. Then the leverages, the studentized forms, Cook's distance, Atkinson's T and the outlier
  list are left empty, with a warning. The standardized residuals stay.
- **Cook's distance** is `RI^2 h / (p (1 - h))`, **Atkinson's T** `|RE| sqrt((n - p) / p * h / (1 - h))` (the usual
  definitions; the pages give none).
- **Weights** (Argos's rule; the pages give the unweighted form only): `r_i` becomes `sqrt(w_i) r_i` in every quantity but
  the regular residual, `h_i` is that of the weighted fit, and the means and sums of the lack-of-fit test are weighted.
- **Global fit**: the leverages of the one fit of all datasets, in which a shared parameter counts once. No lack-of-fit
  test.
- **ROUT**: the points it left out are no part of the analysis.
- **Not defined, and empty**: everything but the regular residual without degrees of freedom left, or when the residuals
  are only rounding; the studentized forms of a point with leverage 1 (the curve goes through it); the deleted form when
  the other points lie on the curve. Where no studentized residual is defined there is no outlier list and no row
  Outliers (MCP: `null`); an empty list means that the test was made and found none. The lack-of-fit test needs a repeated X, more distinct X values than parameters and
  scatter between the repeats; means that lie on the curve but for rounding give a sum of squares of 0. The report gives the reason as a warning.
- **Straight line with X errors** and **orthogonal distance regression** (T764): regular residuals, their plots and the three statistics only. **Surface fits**,
  implicit fits, Compare Models, Rank Models and Best Subsets have none of it.

Where the results go:

- the chosen residuals and influence measures: columns after the residual column;
- R value, Root-MSE, norm, the lack-of-fit test and the number and rows of the outliers: rows of the statistics sheet;
- the outliers: sheet `FitOutliers<n>` (row, X, Y, fitted, regular, standardized, studentized); none for an empty list;
- the plots: a graph with up to three panels beside each other, or a graph for each plot, and the sheet
  `FitResidual<n>` with the plotted values. The scatter plots have a line at residual 0. The normal probability plot has
  Percentiles on a probability axis and the line of the normal distribution with the mean and standard deviation of the
  residuals, as the picture on Origin's page shows.

All of it is part of the one undo step of the fit. Like the other results of a fit, it does not follow later changes of
the data.

Window: Analysis > Fitting > (any curve fit): the statistics, tests and columns are on the Advanced page (groups Quantities
and Residual Analysis), the plots on the page Residual Plots. Multiple Linear Regression has three groups that open
with a click. What a kind of fit cannot have is greyed and says why.

Command line: `argos fit FILE --residuals standardized,studentized,deleted,leverage,cook,atkinson --outliers --lack-of-fit
--more-statistics --residual-plots independent,histogram,predicted,order,lag,normal|all --residual-type KIND
--separate-residual-plots --residual-figure FIGURE`, with `--regress` too (there `--rows` chooses the rows; `--x-range` is
refused, because a regression has several X columns). MCP: `residual_analysis` of the tool `fit`.

## Checks

- `crates/fit/tests/it/residuals.rs` against statsmodels (`tools/fit-residuals-ref.py`; OLSInfluence and anova_lm): line, fixed
  intercept, weights, parabola, two variables, a nonlinear fit and a global fit with a shared parameter (analytic
  derivatives), the lack-of-fit test, and the same data on a far origin and another scale. A cubic and a quartic with a
  fixed intercept over the years 2000 to 2014, and two variables that differ by 1e-8: relative 1e-5 or better, and the
  leverages sum to the number of parameters.
- OriginLab's tutorial prints the regular and standardized residuals of a line through 11 points: they come out with
  the 5 decimals printed there, so `s` is taken with `n - 2` degrees of freedom. The input is Origin's sample file and is
  not in the repository.

## Not measured

- The layout, names and order of Origin's tables, plots and sheets, and which ticks are on at first.
- Transformed residuals of weighted fits.
- The formulas of Cook's distance and Atkinson's T.
- The ends of the reference line, and the bins of the histogram (Argos's automatic bins).

## Not offered

- Marking the outliers in the fitted curve, X intercept, the residual contour plot of a surface fit.

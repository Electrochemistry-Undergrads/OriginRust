# T778 Discriminant analysis

Status: done, not measured in Origin 2016. Size: L.

## Goal
Origin's Statistics > Multivariate Analysis > Discriminant Analysis (X-function `discrim`): linear and quadratic
discriminant analysis, canonical analysis, cross-validation, test data.

## Origin facts (published help, newest version)
- origin-help/discanalysis-algorithm, discanalysis-dialog, discanalysis-result, x-function/ref/discrimpro,
  tutorials/discriminant-analysis (with its pictures).
- Defaults: equal priors, linear, canonical on, cross-validation off; descriptive statistics, posterior
  probabilities, canonical scores, classification summary and canonical score plot on, the rest off.
- The tutorial's tables: rows "1 to 2" in Wilks' Lambda, sheets "Discrim1" and "Training Result1", a `*` after the
  group of a misclassified row, groups in the order they first appear, score plot in black, red and green.
- The algorithm page has slips (constant of a discriminant function without -1/2, means without 1/n, undefined d in
  the atypicality index). NAG `g03dc` gives the right forms.
- Origin's sign rule gives its printed coefficients with R the upper Cholesky factor of the pooled covariance.

## How it was checked
Fisher's iris data: the tutorial's printed coefficients, eigenvalues, Wilks' Lambda, chi-square, posteriors of row
84 and classification counts are reproduced. ANOVA, covariance test, leave-one-out, quadratic posteriors and
atypicality indices against numpy and scipy (`crates/calc/tests/discriminant_reference.rs`). CLI and UI tests.

## What it does now
Menu, window, `argos analyze discriminant`, MCP `analyze` tool `discriminant`. Spec: statistics.md section 56.
The chosen columns are the variables and, last, the group. With nothing selected the window takes every Y and Label
column, so an X column such as the first column of an imported table has to be selected.

## Left
- Classification Fit Plot.
- The window has no separate Group for Training Data box as Origin's has: the last chosen column is the group.
- Not measured: sheet layout; priors in the constants of the linear discriminant functions; priors in
  cross-validation; group distances with the quadratic function; behaviour for singular matrices.
- Settings are not stored with the results (no Recalculate), as for the other table-making tools.

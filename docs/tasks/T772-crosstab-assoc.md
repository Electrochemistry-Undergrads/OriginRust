# T772: Cross tabulation: measures of association, one table for each layer, Tarone's test, table input

**Status:** done 2026-12-24.
**Size:** M.

## Goal

Origin's cross tabulation has a branch Measures of Association (phi, Cramer's V, contingency coefficient, gamma,
Kendall's tau, Somers' D, lambda, uncertainty coefficient) that Argos did not have. With a layer variable Origin makes
every table and test for each layer and for the total; Argos made the total only.

## Origin facts

Nothing was measured for this task. The facts are from OriginLab's published pages, which describe the newest Origin:

- `origin-help/crosstabs-algorithm`: the formulas and standard errors.
- `origin-help/crosstab-dialog`, `x-function/ref/details-of-treenodes-in-crosstab`: the boxes, the second input layout,
  the defaults (no measure is on).
- `origin-help/crosstab-results`: ln(common odds ratio) with its error and limits, Tarone's test.
- `tutorials/crosstab`: an example with a layer. Its pictures print the counts, the percentages, the chi-square tests and
  three measures for each layer and the total.

The algorithm page has mistakes. A printed number or the mathematics decided:

| Page | Used | Decided by |
|---|---|---|
| Cramer's V divides by `N min(R, C)` | `N (min(R, C) - 1)` | the tutorial prints 0.35096; the page's formula gives 0.28656 |
| symmetric uncertainty error with `1/N` | `N` | the page's own two other formulas, the delta method |
| Tarone with the sum of squares | the square of the sum | Tarone 1985, statsmodels |
| variance of ln(common odds ratio), two denominators not squared | squared, as before | R |

The page's errors of gamma, tau-b, Somers' D and the uncertainty coefficient hold for variables that are not associated.
For gamma of the table [[12, 5, 2], [3, 9, 8]] the page gives 0.1913, the error at the table is 0.1489.

## What it does now

- **Measures:** a value, SE (the page's formula) and Asymptotic SE (for confidence limits) of each chosen measure.
- **Layers:** the counts, cells, tests and measures of each layer and then of the total, with a column Layer.
- **Cochran-Mantel-Haenszel:** also ln(common odds ratio) with its error and limits, and Tarone's test.
- **Contribution to Chi-Square** of each cell, as an option.
- **Contingency Table input:** a row factor and one column of counts for each level.
- The window has Origin's tabs Input, Statistics and Tests.
- All in the window (Statistics > Descriptive Statistics > Cross Tabulation...), on the command line (`--association`,
  `--contribution`, `--contingency`) and in MCP, which takes its options from the command line.
- A report without a layer and without the new options has the same columns and numbers as before. With a layer the
  sheet has more rows, and the total is no longer the first table.
- The layer variable may have more than 1000 levels, as before (matched pairs have a layer for every pair). New is that
  the layers count towards the limit of 250000 cells: at most 62499 layers of a 2 x 2 table.
  The notes and the summary show the first 20 layers and the total; the sheet has all.
- Fisher's exact test is left out, with a note, where more than 5 million tables have the same margins. Counts of
  billions made it ask for more memory than the computer has.
- One message and two texts of the window had long runs of spaces inside a sentence; fixed.

## How it was checked

- The tutorial's two layers and total: Pearson, likelihood ratio, phi, V and contingency coefficient, 15 numbers, all
  printed digits, and the four printed p-values above 0.0001. Row, column and total percentages of the first cells too.
- `tools/crosstab-assoc-ref.py`: ten tables (2 x 2 to 4 x 3, zero cells, a falling order, 2.8 million cases, a nearly
  independent one). Values from the definitions with 40 digits, compared with scipy (`somersd`, `contingency.association`);
  the page's errors; the other errors by numeric differentiation, not by a formula. Argos agrees to 1e-11.
- 60 random tables (2 x 2 to 6 x 6, zeros and ties) through the command line against the same reference: 5e-15 (not kept).
- Breslow-Day, Tarone and the error of ln(odds ratio) against statsmodels.
- 1200 matched pairs as 1200 layers: the Cochran-Mantel-Haenszel test is McNemar's test, the odds ratio and its error
  are those of the pairs that differ. Agrees to 1e-12.
- The numbers measured in Origin 2016 (`crates/calc/tests/it/origin_crosstab.rs`) pass unchanged.

## Not measured

- Whether Origin prints the page's error under the name SE.
- The error of lambda where a largest count is tied. Argos takes the tied count in the largest level of the predicted
  variable, otherwise the first.
- Whether a level without a case in a layer stays in that layer's tests in Origin. In Argos it does not.
- The default of Contribution to Chi-Square (off here).

## Left

- The mosaic plot, the graphical summary and the diagnostic report of Origin's Output tab.
- An order of the levels chosen by the user. Text levels go by letters, which matters for gamma, tau and Somers' D; a
  note shows the order used. Numbers as levels, or the contingency table input for the column variable, avoid it.

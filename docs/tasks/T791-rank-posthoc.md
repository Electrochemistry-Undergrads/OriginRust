# T791: indexed input and pairwise comparisons of the nonparametric tests

Status: done (2026-12-25). Not measured in Origin.
Size: M.

## Goal

Origin's dialogs of the rank tests take Indexed or Raw data and have a "Multiple Comparisons" group. Argos took raw
columns only and listed no pairs.

## Origin facts (published help)

- `origin-help/nonparatest-kwanova-dialog`, `nonparatest-median-dialog`: Indexed (group column, data column) or Raw;
  Dunn's Test with its own significance level; Paired Comparison Plot.
- `origin-help/nonparatest-friedman-dialog`: indexed Data, Factor and Subject ranges, balanced design; Dunn's Test and
  the Wilcoxon-Nemenyi-McDonald-Thompson Test.
- `origin-help/nonparatest-mw-test-dialog`, `nonparatest-kstest2-dialog`: indexed input.
- The help prints no formula and no result table of either comparison, and does not name Dunn's p adjustment.
- `tutorials/nonparametricstatisticsoverview`: a mileage table of four makers, chi-square 12.59645, DF 3, p 0.0056.

## How it was checked

- The tutorial's table, raw and indexed, gives 12.59645, 3, 0.0056.
- Dunn's z and p with and without ties against the definition written out in numpy; Bonferroni and Holm against
  statsmodels `multipletests`; Nemenyi against `scipy.stats.studentized_range` with infinite degrees of freedom.
- Indexed and raw runs give the same numbers (core tests). The committed Origin cases of these tests are unchanged.
- CLI, MCP parity and app click tests. The window and the plot were looked at in screenshots.

## What it does now

- Mann-Whitney, two-sample Kolmogorov-Smirnov, Kruskal-Wallis, median test and Friedman take indexed data (window
  radio buttons, `--indexed`).
- Start of the window: a selected text column is the factor. For Friedman, one pair of columns must cross like a factor
  and a subject; the factor is the one with fewer levels. With as many levels in both, or two such pairs, it starts Raw.
- Kruskal-Wallis and the median test: Dunn's test (`--dunn`). Friedman: Dunn and Nemenyi (`--nemenyi`).
- Adjustment of Dunn's p: Bonferroni (default), Holm or none (`--adjust`). This is Argos's choice.
- Friedman's comparisons make no tie correction, like its statistic.
- A report with comparisons offers the Multiple Comparisons Plot (`--comparison-plot`).
- Friedman's note now says "blocks" where it said "rows".

The rules are in `docs/spec/statistics.md`, section 8.1.

## Left

- Not measured: Origin's p adjustment, tie handling, report layout and Paired Comparison Plot.
- The plot draws the groups' numbers (means by default), not mean ranks.
- As before, these tools have no Recalculate link.
- Noted, not changed: the CSV import reads a text cell "Infinity" or "NaN" in a column of names as a number, so a
  group of that name shows as "inf".

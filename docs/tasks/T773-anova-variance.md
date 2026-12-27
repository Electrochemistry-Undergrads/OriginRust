# T773: One-way and two-way ANOVA: equal variance tests, Welch's ANOVA, effect size, power, indexed input

**Status:** done 2026-12-24. **Size:** L. **Spec:** statistics 2.1 to 2.4, 7.

## Goal

Origin's one-way and two-way ANOVA windows have whole tabs that Argos lacked: Tests for Equal Variance and Power Analysis. The
one-way window also has Effect Size, "Equal Variance Assumed" and the Indexed input. Only the three-way ANOVA
([T81](T81-partial-correlation-anova3-rmanova.md)) had Levene's test and power.

## Origin facts

From OriginLab's published help (the newest Origin). Nothing here was run in Origin.

- Formulas of the equal variance tests and the power: `onewayanova-algorithm`, `twowayanova-algorithm` under
  docs.originlab.com/origin-help.
- Boxes and tabs: `onewayanova-dialog`, `twowayanova-dialog`. Welch's ANOVA, Games-Howell and the effect sizes are named there,
  without formulas.
- Numbers: the pictures of docs.originlab.com/tutorials/1wayanova (four groups of 20) and of docs.originlab.com/app/effect-size-for-anova
  (two factors, 24 numbers).

| Printed there | Origin | Argos |
|---|---|---|
| Levene, absolute deviations, from its sums of squares | F 0.34578, p 0.79229 | same |
| ANOVA table from the means and the error sum of squares | F 12.86214 | same |
| Tukey: differences, SEM, q, Prob, limits of six pairs | 5 decimals | same |
| Actual Power, alpha 0.05, sample size 80 | 0.99976 | same |
| partial eta-squared, omega-squared, partial omega-squared from eta-squared 0.20009 | 0.30504, 0.17334, 0.24477 | same |
| the same from 0.34406 | 0.43012, 0.29182, 0.35301 | same |

- "Sample Size" in the power table is the number of all observations. The Power and Sample Size tool counts per group.
- The data of both pages are Origin sample files; the tests use the printed means and sums of squares.

## What it does now

- **Tests for equal variance** (both ANOVAs): Levene on absolute and squared deviations, Brown-Forsythe, with a level of their
  own. The groups of the two-way ANOVA are its cells.
- **Effect size:** one-way eta-squared, Cohen's f, omega-squared; two-way eta-squared and omega-squared with their partial forms.
- **Power:** actual and for hypothetical total sizes; two-way for A, B and A*B.
- **Equal Variance Assumed** (one-way, on). Off: Welch's test in the place of the ANOVA table and the Games-Howell comparison. The
  Multiple Comparisons Plot works with it. The power is refused there, because it belongs to the other test.
- **Indexed input** (one-way): a factor column (text or numbers) and a data column. The window starts on it when the chosen columns
  are a text and a number column (in either order: the text is the factor), or one number column in a sheet with a text column;
  before, such a window could only fail.
- Everything new is off by default. The columns of an old report are the same, and nothing about a project file changed.
- Command line and MCP: `analyze anova --indexed --unequal`, and for `anova` and `anova2` `--levene`, `--levene-squared`,
  `--brown-forsythe`, `--variance-alpha`, `--effect-size`, `--power`, `--power-sizes`, `--power-alpha`.
- The studentized range had lost digits for degrees of freedom with a fraction (Welch's pairs) below 10: fixed, whole numbers are
  computed as before.

## How it was checked

- `crates/calc/tests/it/origin_doc_anova.rs`: the numbers of the table above.
- `crates/calc/tests/it/anova_variance_reference.rs` (`tools/anova-variance-ref.py`): mpmath with 60 digits, scipy, statsmodels and
  pingouin; the data in eight units and levels, missing values, constant groups, two values per group, equal means.
- Games-Howell prints 0 for two groups with equal means beside other groups, and keeps a real difference of 0.1 at a level of
  1.7e12. Checked with exact fractions through the command line. The pooled comparisons (Tukey and the others) still can print
  a difference near 1e-13 there, as before this task.
- The three-way ANOVA now uses the same Levene and power code; its measured Origin numbers (`origin_t81.rs`) pass unchanged.
- `crates/core/tests/it/anova_extras.rs`: the sheets, indexed against raw data, masked cells, the plot.
- Command line, MCP and window tests (`crates/app/src/app/ui_tests/anova_extras.rs`) and a picture of the window.

## Not measured in Origin

- Cohen's f: the page gives no formula and calls it a "mean difference metric". Argos takes `sqrt(SS model / SS error)`.
- The titles and columns of the Welch and Games-Howell tables, and whether Origin prints q or t there.
- The "sample size" of the A*B power. The three-way report was measured to print N times the number of factors of a term; Argos uses
  N for every term of the two-way ANOVA.
- What Origin prints where a test does not exist (two numbers per group, no variation).

## What is left

- Grouping letters, the summary, diagnostic and residual graphs.
- Origin's newest one-way window asks for a difference of interest and gives the differences or sample sizes for wanted powers, with
  a power curve. Argos has the older form (actual and hypothetical power), which the tutorial shows.
- The Equal Variance Test tool (Bartlett, Bonett, F) of Origin's menu; `homogeneity.rs` is ready for it.
- The Holm methods stay one-way only: the two-way numbers of Origin were not checked.

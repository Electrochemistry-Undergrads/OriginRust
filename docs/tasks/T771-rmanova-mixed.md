# T771: Two-way repeated measures ANOVA: means comparisons, multivariate tests, mixed design

**Status:** done 2026-12-25.
**Size:** L.

## Goal

Finish the two-way repeated measures ANOVA: the means comparisons, the multivariate tests, and a between-subjects factor
(the "Repeat" box of Origin's dialog). The one-way tool does not change.

## Origin facts

- OriginLab help "Algorithms (Repeated Measures ANOVA)": the mixed design (E, H, type III, Mauchly with N - k,
  Huynh-Feldt).
- Help "The Two-Way Repeated Measure ANOVA Dialog Box": Repeat box per factor, Interaction Comparison Type.
- Tutorial "Two Way Repeated Measures ANOVA" (pictures): multivariate table per effect; comparisons with one pooled error
  mean square (the three error sums of squares over the three DFs, 0.010944), the DF of the effect's own error, and a
  Bonferroni factor of 15 for the cells of a 3 x 2 design. The text does not say this; the printed standard errors do.
- Measured in Origin before this task (statistics.md 15.4): the same pooled mean square and DF for the comparisons of A
  and B with Interactions on and off; with them off the A*B sum of squares and DF are pooled too. Origin also offers
  Dunnett in the two-way design.
- Tutorial "Two-Way Mixed-Design ANOVA" (pictures): within comparisons use the within error alone; level means of the
  repeated factor have the pooled within-group variance.

## How it was checked

- No run of Origin. The tutorials' sample files are not used.
- `crates/calc/tests/it/origin_doc_rmanova.rs`: data built to have the printed means and sums of squares give the printed
  SS, F, p, standard errors and limits of both tutorials. Unequal groups against `statsmodels` (`mv_test`) and numpy least
  squares, balanced groups against `pingouin.mixed_anova`.
- The printed multivariate tests of the two-way tutorial (drug, dose, drug*dose) on the same data, with the error
  covariance chosen to give the printed Pillai trace; F, DF and Wilks follow.
- Core, CLI and window tests. The window was looked at with `--screenshot`.

## What it does now

- The two-way report has multivariate tests for A, B and A*B.
- Means comparisons of A, of B and, with the interaction, of each factor within the other. Dunnett of A and of B, each
  against its control (`--control`, `--control-b`; "Control Level of Factor A/B" in the window), with the SE and DF of
  statistics.md 15.4; not with the mixed design. Off by default in the window and the CLI.
- "Factor A: Repeat" and "Factor B: Repeat" in the window, `--between a|b` in the CLI (MCP runs the CLI's analysis).
  Unequal group sizes are allowed.
- `--cell-comparison b-within-a|a-within-b|both`.

The rules, with the choices that are Argos's own, are in `docs/spec/statistics.md` section 26.

## Left

- Raw data layout, grouping letters table, plots.
- Dunnett of the cells of the two-way design: not compared (Argos's choice, statistics.md 26).
- The CLI lists no descriptive statistics of the A*B cells (the window does).
- Not measured: the cell comparisons, Dunnett's control rule and the exclusion of the cells in the two-way design, Holm in
  the two-way design, Interactions off in the mixed design and in the F
  tests of the all-within design, standard errors with unequal groups, F approximations of the interaction with three or
  more groups and levels.

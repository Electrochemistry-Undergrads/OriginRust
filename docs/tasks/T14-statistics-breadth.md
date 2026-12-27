# T14: Statistics breadth

**Status:** items 1 to 4 done, merged (`c44a1a6`) (measured against Origin, `statistics.md` section 10); item 5: Holm and power analysis merged (`d724c40`, measured against Origin's library), Dunnett added from the textbook definition (calc `dunnett`, one-way ANOVA, `--control`), checked against scipy 1.18.1 only because Origin's library gives no Dunnett statistic or p-value; item 6: 2D binning and discrete frequency done (`twoDBinning`, `discfreqs` measured, statistics.md 13, 14), cross tabulation done and checked against scipy `chi2_contingency` and `fisher_exact`, not Origin (`statistics.md` section 15, with its list of unmeasured Origin details: report layout, level order, percent definitions, Fisher rule, filtered rows, level limit). Distribution fit (normal, lognormal, exponential, gamma, Weibull by maximum likelihood with log-likelihood, AIC, BIC, KS and Anderson-Darling), Probability Plot and Q-Q Plot (a new graph and result sheet) done on `stats-dist` and merged, checked against scipy 1.18.1 only (`statistics.md` section 16; Origin's families, parameterizations, plotting positions and axis scales are unmeasured); that branch's own power and sample size code was dropped for the measured one of `d724c40`. Item 6 Origin checks done 2026-11-30 (branch `stats-origin`, measured on Origin 2016 on 2026-11-15, raw runs in `re-workspace/scratch/stats-origin/m2/`): cross tabulation (statistics.md 15.2: `--` level for blank and masked cells, case merging, level order, residuals, odds ratio and relative risks with Woolf limits, linear association, kappa and Bowker, and Origin's frequency column, branch `crosstab-freq`), Dunnett and the one-way comparison tables (15.1: Origin's independent one-way ANOVA has no Dunnett, Argos's matches its repeated-measures Dunnett), Distribution Fit (16.1: Origin's parameter names and order, n - 1 sigma, 95 % limits, K-S, K-S modified and Anderson-Darling with decisions, refusal of data a family cannot take); the probability and Q-Q plots were measured separately by T308 and T311. Done 2026-12-23 (branch `op-tests2`, suites `crosstab`, `crosstab_cmh`, `dunnett`, `distfit`, `distfit_sweep`, `distfit_edge`): Origin's small-expected-count footnote, CMH against Origin with Breslow-Day and Tarone's arithmetic (empty statistics with p 0 or 1 and rounding-decided values included), up to 1001 levels, the K-S modified and A-D p-values of all five families (every knot determined from Origin's output), and fits of equal and nearly equal numbers. Not reproduced: Fisher's two-sided p where Origin leaves a mirror table of equal probability out (156 of 595 tables of the suite; Argos is textbook; an earlier commit matched them by translating disassembled library arithmetic, which awaits an owner or lead decision), the Weibull tests of equal numbers whose logarithms keep a rounding residue, Weibull results of nearly constant data, the gamma shape of numbers with a coefficient of variation below about 3e-5 (last bits, up to 1.6e-4 relative), gamma limits just short of the rank cut (3e-7 to 7e-6 relative; the gamma itself is fitted at any spread, and its limits come from a pseudo-inverse as Origin's), CMH with a one-case layer or no variance (statistics.md 15.2, 16.1). Done 2026-12-24 (branch `op-dunnett-rm`, suite `rmdunnett`, statistics.md 15.4): Dunnett in the one-way repeated measures ANOVA, compared with Origin without a window. Left: what 15.3 and 16.4 still list (mosaic plot, report layouts) and, of the two-way means comparisons (built by T771), Dunnett. **Size:** M. **Branch:** `stats-breadth`, then `stats-compare` and `stats-dist` (merged with main's measured versions of Holm, 2D binning and power, which won where both existed). **Model:** Sonnet.
**Detail:** audit D "Missing", "Partial". **Spec:** `docs/spec/statistics.md`.

## Today

- Descriptive statistics table shows N, Missing, Mean, SD, SEM, Sum, Min, Q1, Median, Q3, Max
  (`crates/core/src/analysis.rs`, search the column list near "Q3"), although
  `crates/calc/src/stats.rs` also computes variance, skewness, kurtosis, CV, IQR. No confidence limits.
- Tests present: t-tests, one-/two-way ANOVA, Mann-Whitney, Wilcoxon, Kruskal-Wallis, correlation
  (Pearson, Spearman, Kendall), frequency counts, five normality tests (`crates/calc/src/`).

## Items, in order

1. Descriptive table: add the computed columns as Origin's Statistics on Columns options (variance,
   skewness, kurtosis, CV, IQR, confidence limits of the mean); Origin's defaults decide which show.
2. Statistics on Rows (menu greyed).
3. Outlier tests Grubbs and Dixon.
4. Friedman, sign test, median test, two-sample KS.
5. Holm and Dunnett comparisons for ANOVA (done: Holm measured; Dunnett scipy-checked for independent groups, measured for repeated measures).
6. Cross tabulation, 2D binning, distribution fit, probability and Q-Q plot, power analysis (all done; the
   distribution fit and plots are scipy-checked, not Origin).
   (PCA, k-means, ROC, survival: backlog T18.)

## Method

For each: reference numbers from Origin via `tools/origin-ref/` (see `stats2-*.lines.txt`,
`stats2-make-fixture.py` and `stats2-ref.c` for the pattern), fixture in `crates/calc/tests/`,
tolerance 1e-9 unless Origin prints fewer digits.

## Done when

Each item matches its Origin fixture, appears in the Statistics menu and `argos analyze`; checks pass.

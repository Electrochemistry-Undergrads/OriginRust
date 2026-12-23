# T762: Rounding noise in the remaining F tables

**Status:** done 2026-12-23 (cloud session, no Origin). Left: what Origin prints for the undefined cases; iterative fits.
**Size:** M. **Spec:** `docs/spec/statistics.md` sections 18.3c, 54 and 55.1, `docs/spec/fitting-linear.md` ("Exact data"),
`docs/spec/fitting.md` section 11.

## Goal

No F, t, p, r or R-square is a quotient of two roundings, and no real spread is taken for rounding, in any tool outside the
ANOVAs of T761.

## Origin facts

- On a perfect line Origin gives standard errors of exactly 0 and r = 1 (`fitting-linear.md`).
- y constant: `fitlr` leaves r empty, the nonlinear Line fit R-square and adjusted R-square; RSS 0 (T716).
- Correlation: no p at r = 1 or -1, nothing for a constant column.
- Its k-means and western blot output without error is not measured (it has no western blot tool in 2016).

## What was wrong

- **Western blot.** Lanes with equal ratios and a common mean printed F = 1 with p = 0.46, and Dunnett and Tukey numbers of the same
  kind. Groups that differ gave a q near 1E15, and Tukey's integral took hours: the program hung.
- **K-means.** A constant variable had F(2, 5) = 10.8 with p = 0.015; one that is equal within the clusters had no F and no p.
- **Paired t-test.** Differences of 0.1 against a hypothesis of 0.1: t = -3.3, p = 0.005.
- **Columns constant but for the last digit.** Correlation, ACF with Ljung-Box, Grubbs (p = 3.8), normality, capability (Cp 3E15),
  change points and ADF gave numbers. ACF and Grubbs did so for a plain column of 0.1.
- **Exact lines.** Slope, square and further variables with random p; constant y with R-square -3.3; models compared by F of two
  roundings; best subsets with every variable; ROUT that missed an outlier 5 units off a line.
- **Effects, stability, partial correlation.** The same with exact effects, batches on one line and a control that gives a variable.
- **Found when the work was resumed.** Skewness 1.32 of a column that is constant but for the last digit; quantile regression
  (p = 8E-187) and ARIMA (z = 4E16) of such a column; a centre of exactly 0 of a circle through exact points with a random p; in the
  Quick Fit gadget a slope and R-square of rounding for a constant.
- **A real spread called zero.** Trendlines and fits took a spread of 1 at 1E12 for a constant.

## What it does now

- `util::flat`, `spread` and `spread_at` judge the spread of a column by the limit of T761. `spread_at` takes the level of the
  numbers a difference or a ratio comes from. `anova::sums_of_squares` and `f_probability` serve the one-way ANOVA, the
  western blot and k-means.
- `crates/fit/src/rounding.rs` is the same limit for weighted fits, with the rounding of x. Linear solutions take a second pass
  over the residuals.
- Descriptive statistics, binned scatter, quantile regression, ARIMA, circle and ellipse fits and the two gadgets follow the same rule.
- Partial correlation eliminates the controls one after the other. One that the others give adds nothing. It was refused when the
  numbers were exact, and used with the same result when they were rounded; now the result always comes.
- Undefined values are empty. Notes in the western blot and k-means; errors with a reason in the tests that need a spread.

## How checked

- Five random sweeps through the commands, the last round without an unexplained difference:
  - 1724 runs on data without error (35 cases: western blot, k-means, t-test, outliers, normality, correlation, variance test, ACF,
    stationarity, change points, capability, PCA, stability, qPCR, effects, split plot, all linear fits, comparison, ROUT; units
    1E-12 to 1E12, constants that differ in the last place, missing bands, lanes near the background): no p other than 0, 1 or empty.
  - 880 runs with a real spread of about 5 on a level of 1E6, 1E9 or 1E12 against the same data without the level, and scipy's
    ANOVA, Tukey, t, correlation and regression. The differences left are those named under Left.
  - 1920 and 420 runs on ordinary data against the build before the change: the same to 1E-9 except the multiple regression and best
    subsets of variables in very different units, where a solution in exact fractions shows the new coefficients within
    9E-7 and the old ones up to 6E-2 off, and one warning that is worded anew.
  - 300 circles and ellipses through exact and noisy points.
- Tests: `crates/calc/tests/rounding_limits.rs`, `crates/fit/tests/exact_data.rs` (`tools/rounding-ref.py`), the notes in the core
  tests of `western.rs` and `multivariate.rs`, the gadgets in `stats_fit_gadgets.rs`. All tests against Origin pass unchanged.

## Left

- A nonlinear curve, some ARIMA models, exponential smoothing, Cox and life data end their iteration before the last digits. A parameter
  that is 0 in exact data can still have a random p there.
- Values that should be equal but come from a longer calculation may differ by more than two units in the last place; then
  the numbers as stored decide.
- Ranks (Wilcoxon, Mann-Whitney): differences that should be equal but differ in the last place are not tied. Coherence of a
  constant signal at the other frequencies is a quotient of roundings.
- On a level of 1E12 a mean is itself rounded to 1E-4: the difference of two sample means, cluster distances, Lilliefors' D, Cpk
  and a shelf life carry that (relative 1E-5 for a spread of 5).
- Origin's output for the undefined cases: not measured.

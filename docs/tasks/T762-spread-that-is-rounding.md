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
- **A real spread called zero.** Trendlines and fits took a spread of 1 at 1E12 for a constant.

## What it does now

- `util::flat`, `spread` and `spread_at` judge the spread of a column by the limit of T761. `spread_at` takes the level of the
  numbers a difference or a ratio comes from. `anova::sums_of_squares` and `f_probability` serve the one-way ANOVA, the
  western blot and k-means.
- `crates/fit/src/rounding.rs` is the same limit for weighted fits, with the rounding of x. Linear solutions take a second pass
  over the residuals.
- Undefined values are empty. Notes in the western blot and k-means; errors with a reason in the tests that need a spread.

## How checked

CHECKS

## Left

- A nonlinear curve, ARIMA, exponential smoothing, Cox and life data end their iteration before the last digits. A parameter
  that is 0 in exact data can still have a random p there.
- Values that should be equal but come from a longer calculation may differ by more than two units in the last place; then
  the numbers as stored decide.
- Origin's output for the undefined cases: not measured.

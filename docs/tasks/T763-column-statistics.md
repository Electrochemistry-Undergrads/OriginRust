# T763: Every quantity of Statistics on Columns, weights and the variance divisor

**Status:** done 2026-12-23 (cloud session). Measured 2026-12-24 through Origin's statistics functions, not the dialog;
what that changed is in analysis-tools 8 ("Measured").
**Size:** M. **Spec:** analysis-tools 8, statistics (Statistics on Rows).

## Goal

Statistics > Descriptive Statistics > Statistics on Columns offers every moment and quantile that Origin documents for it,
a weighting range with Origin's three weight methods, and the five variance divisors. Statistics on Rows offers the same
quantities. What is written by default does not change.

## Origin facts

From the documentation pages The Statistics on Columns Dialog Box and The Statistics on Rows Dialog Box (linked in the spec):

- Mode: the smallest on a tie. Geometric mean and SD ignore the weights. Geometric mean (measured, `colstats_all`,
  `rowstats_all`): a single value is itself, else 0 with a value of 0, else `exp(mean(ln |x|))`, missing with an odd
  number of negative values. Harmonic mean: missing with a negative value, 0 with
  a value or a weight of 0. MAD without the factor 1.4826. Robust CV: `MAD / norminv(0.75) / median`.
- SE of mean `s / sqrt(sum of weights)`, but the confidence limits of the mean with `s / sqrt(n)`.
- Divisors DF `n - 1`, N `n`, WDF `W - 1`, WS `W`, WVR `W - sum w^2 / W`. Skewness and kurtosis are missing with WDF and WS.
- Percentiles: "Empirical Distribution with Averaging" is one of six rules, the only one with weights, and the rule measured
  earlier for Argos's quartiles.

Silent in the documentation: the index on a tie, the geometric mean with values at or below 0, missing or negative weights. The spec lists the
choices made.

## What it does now

- New result columns: uncorrected and corrected sum of squares, mean absolute deviation, SD times 2 and 3, geometric mean and
  SD, mode, sum of weights, harmonic mean, index of minimum and maximum, range, median absolute deviation, robust CV.
- Weight Method (Direct, Instrumental, Statistical), Weighting Range (one column for all inputs or one for each) and Variance
  Divisor of Moment.
- Window, `argos analyze stats --add ... --weights ... --weight-method ... --divisor ...`, `argos analyze rowstats --add ...`,
  MCP `statistics` (`add`, `weights`, `weight_method`, `divisor`) and `rowstats`.
- Units: squared for the variance and the sums of squares (`(mA/cm2)^2`), none for CV, geometric SD and the indexes. With
  weights that carry a unit, the numbers of their size show none (the SD only where the divisor does not cancel it).
- Notes under the result: the weights, the divisor, values at or below 0, the first row of the index.

## What changed in existing numbers

- A percentile at a whole position whose product is not whole in binary (P7 or P95 of 100 values, P29 or P57 of 200) took one
  value; the documented rule averages two, as it already did for the quartiles. This also moves such percentiles of box charts
  (whiskers) and ridgelines.
- Skewness and kurtosis of values far from 0 or nearly equal: the old numbers were up to 2e-5 off (63 cells of the comparison
  below), the new ones are within 1e-14 of mpmath in the same cells.
- The variance of Statistics on Columns has a unit now, and two-sample variance units are written `(mA/cm2)^2` instead of
  `mA/cm2^2`.

## How it was checked

- 750 random files (2602 columns, 93,188 numbers) through `argos analyze stats --add every` against mpmath with 60 digits:
  1 to 100 values, units 1e-12 to 1e12, levels to 1e10, ties, constants, zeros, negatives, missing values and weights, weights
  from 1e-10 to 1e9, all methods, divisors, levels and row ranges. None is off by more than 1e-11, relative to the size of the
  data for the mean, the sum, the limits, the IQR, the MAD and the robust CV.
- The build before the change on 150 files (186,476 cells of `stats`, `stats --all` with percentiles, and `rowstats`): the same to
  1e-9 but for the changes named above. The new row quantities against numpy and scipy in the same run.
- `crates/calc/tests/colstats_reference.rs` (90 cases by `tools/colstats-ref.py`, with values of 1e200 for the products),
  `crates/core/tests/descriptive_statistics.rs`, and one test each in the CLI and MCP crates and two in the app. The comparisons
  with Origin (`origin_stats.rs`, T264, T126) pass unchanged.

## Left

- Not measured in Origin: the dialog itself, the index on a tie, weighted data with WVR.
- Extreme Values, the other five interpolation rules, grouping columns, Combined as Single Dataset, the histogram and box
  chart of the report. Statistics on Rows: confidence limits, percentiles, the divisor N, grouping rows.
- Column Statistics of Data Sets (T618) has no options and keeps its table.
- Sums of squares beyond 1e308 overflow; the geometric and harmonic means do not.

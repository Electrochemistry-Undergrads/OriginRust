# T748: Check the maths without Origin

**Status:** done 2026-12-22 (cloud session, branch `claude/admiring-keller-x39lkp`). Left: the same tools in Origin
itself (see "Not covered"). The automatic starting values followed in [T749](T749-start-values-any-unit.md).
**Size:** M.

The commits of this task carry the number T746, which another task claimed at the same time.

## Goal

Many tools carry "not measured" in the specs: they were never compared with Origin. Origin runs only on the owner's
Windows computer, which a cloud session cannot reach. The owner asked on 2026-12-22 to check the maths by other means
until then.

## Origin facts

None. No number here comes from Origin.

## How it was checked

Each tool was run on synthetic data and compared with scipy 1.18, statsmodels 0.15, numpy, mpmath (up to 60 digits), the
NIST StRD certified values, or a calculation from the definition. Then the same data were moved far from zero, put in
very small and very large units, shuffled, made constant or cut to the smallest size: the answers must follow by a
known rule.

| Area | Checked | Tests |
| --- | --- | --- |
| Signals | Fourier transforms, coherence, deconvolution, envelopes, wavelets, filters, baselines, rise time, level crossings, integration: no wrong number on complete data | `crates/calc/tests/independent_signal.rs` |
| Tests and ANOVA | three-way and repeated-measures ANOVA, partial correlation, Anderson-Darling, Poisson rates, Cochran-Mantel-Haenszel | `independent_tests_anova.rs` |
| Quality and life data | simulation, survival, control chart constants, stem and leaf, binned scatter, mixture designs, descriptive statistics | `independent_quality.rs` |
| Offsets, units, constant data | regression of life data, Cox, unit roots, ARIMA, change points, Box-Cox, quantile regression, stability | `independent_offsets.rs` |
| Fits | NIST sets, York, bands, peaks, comparison, best subsets, library functions, implicit fits | `crates/fit/tests/independent_fits.rs` |
| Formulas and matrices | cell functions, matrix inverse, resizing, image filters, gridding | `crates/core/tests/independent_formulas_matrices.rs` |

## Defects found and fixed

**Data far from zero, or in very small or large units**

- Curve fits: standard errors, and sometimes the parameters, of a narrow peak or a sine at a large X (a time in seconds,
  a mass of 10000) were wrong. The step of the numeric derivative is now checked and changed (`fit/src/derivative.rs`).
- Circle and ellipse fits stopped too early in units such as 1e-9 m, and lost digits far from zero.
- Best subsets, life-data regression, Cox regression, quantile regression, the ADF and KPSS tests, stability studies and
  change points: wrong standard errors, wrong splits or a refusal, for a covariate such as a calendar year or a series on
  a high level.
- ARIMA standard errors were missing for small units. Box-Cox capability refused values near 50000.

**Data without spread**

- The mean of equal values such as 0.1 was not exactly that value. Variances of 1e-34 then gave t, F and r values from
  rounding noise: correlation and PCA of constant columns, t-tests, ANOVA, capability, change points, Cox.

**Other**

- Repeated-measures ANOVA: no Greenhouse-Geisser and Huynh-Feldt corrections with few subjects.
- Survival: the rank tests counted other cases than the estimate and wrong degrees of freedom when a group is never at
  risk.
- Very small p-values came out as 0 (`1 - cdf`); the Anderson-Darling p rose again far from normality.
- GaussMod was 0 or wrong for a small `t0`. `gamma`, `beta`, `j0` and `j1` lost digits for some arguments.
- Binned scatter and stem and leaf put a value on an edge into the wrong bin; a tiny leaf unit made millions of stems.
- Rise time failed on a missing point inside the step. Bilinear matrix resizing spread a missing
  cell to points where it has no weight.

- Quantile regression refused or left blank many data sets with tied or grouped values. It now ends with an exact walk to
  the optimum (600 random data sets against every possible line, and scipy's linear programme).
- Exact ARIMA of a series with a trend ended at a mean of millions. Life-data regression gave up when one censored case
  had a far-out covariate.

A fit that ends with R-Square below 0 now gives a warning.

## Not covered

- **Origin's own conventions**, windows, defaults and layouts: which formula Origin takes where several are right, what it
  prints for an undefined value. "Not measured" stays in the specs for these.
- Automatic starting values in other units or far from zero: done in [T749](T749-start-values-any-unit.md).

The other problems found here are fixed: circles and ellipses near a line ([T758](T758-implicit-fits-near-a-line.md)),
stability studies with dates ([T759](T759-stability-dates.md)), the Box-Cox curve ([T760](T760-boxcox-curve.md)) and
Levene's test with two values per cell ([T761](T761-levene-pairs.md)).

## Done when

The `independent_*` tests pass, and the comparisons with Origin made earlier pass unchanged.

## Compared with Origin afterwards (2026-12-23, branch `op-unmeasured`)

- Measured and, where they differed, fixed: custom percentiles (`ocmath_percentiles`), the linear fit with X error
  (errors scaled only above 1) and linear/polynomial fits without degrees of freedom, Cox regression (Origin's
  stopping rule; separated data told by an exact test, far-out covariate values and fewer failures than covariates
  answered), the two-point X-error fit's standard errors, linear and
  polynomial fits held at a value that does worse than the total (Origin leaves R-square, the model sum of squares and
  F blank). Measured, agreeing: the other library options of linear and polynomial fits, `kstest` and
  `lillietest` to n = 3000.
- Recorded for T802: the IIR filter (band order and forward-backward ends differ).
- What Origin 2016 cannot measure: the table at the end of `docs/spec/statistics.md`.
- Still open: `weibullfit` against the life-data tools, STFT windows and scaling, deconvolution options, confidence
  limits of nonlinear fits, repeated-measures Dunnett beyond the measured designs, Kendall p with listwise deletion,
  the PCA, k-means and Distribution Fit options listed under "Not measured" in `statistics.md`, and Average Curves'
  B-Spline and Custom X (T804).

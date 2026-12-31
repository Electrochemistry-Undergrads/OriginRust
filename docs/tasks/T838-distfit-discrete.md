# T838: Distribution Fit: Binomial and Poisson, Descriptive Statistics and Quantiles tables

**Status:** done 2026-12-27 (cloud session, `claude/sleepy-brown-d0b0im`), not measured in Origin.
**Size:** M.

## Goal

Statistics > Descriptive Statistics > Distribution Fit also (a) fits the discrete families Binomial and Poisson
and (b) writes a Descriptive Statistics table and a Quantiles table for each input column (for every run,
continuous or discrete). Same in the app, `argos analyze distfit` and MCP.

## Origin facts

From OriginLab's published help (none of this is measured):
- "The Distribution Fit Dialog Box" (docs.originlab.com/origin-help/distfit-dialog/): "Distribution Type" is
  continuous or discrete. Continuous: Normal, LogNormal, Weibull, Exponential, Gamma. Discrete: Binomial, Poisson.
- Same page, "Basic Statistics": Quantiles = minimum, Q1, median, Q3, maximum, interquartile range (Q3 - Q1),
  range (max - min). Moments = N, N missing, mean, SD, SE of mean, lower and upper 95% CI of the mean.
- X-Function page "distfit (Pro)" (docs.originlab.com/x-function/ref/distfit-pro/): `type` 0 continuous, 1 discrete;
  `dist.bino`, `dist.poi`; `sample` = sample size of the Binomial, default "10"; probability plot only for continuous.
- "Algorithms (Distribution Fit)" (docs.originlab.com/origin-help/distribution-fit-algorithm/):
  - Binomial: x successes of sample size n, p = x/n; 95 % limits (Wilson), z the 0.975 normal quantile:
    `(p + z^2/(2n) -/+ z sqrt(p (1-p)/n + z^2/(4 n^2))) / (1 + z^2/n)`.
  - Poisson: lambda = mean of the data; limits printed there as `lambda -/+ z sqrt(lambda)`.

Measured (docs/spec/statistics.md 16.1, from a local file): Origin's report for a continuous fit has a descriptive
table with N, Missing, mean, SD, SEM, the 95 % limits of the mean, minimum, quartiles, median, maximum. No numbers
of it are in the repository, and nothing about the discrete families was measured.

Argos's choices (write them into the spec as such):
- Each value of a column is a number of successes out of `N` trials (N = sample size, one value for the whole run,
  default 10). Pooled over the m values: `p = sum x / (m N)`; in the Wilson formula `n = m N`.
- Poisson limits are `lambda -/+ z sqrt(lambda / m)`. The help leaves out `/m`; as printed it covers 100 % of
  simulated samples (m = 12, lambda 3), with `/m` 93 %. The two agree for one value. The same page also has a wrong
  lognormal formula, so it is not followed here. Lower limit is not clipped at 0.
- `SD of Estimate`: Binomial `sqrt(p (1-p) / (m N))`, Poisson `sqrt(lambda / m)`.
- Parameter names `Probability p` and `Mean lambda`; family names `Binomial`, `Poisson`.
- Values must be whole numbers >= 0, and <= N for the Binomial. Otherwise the whole run is refused (as for the
  continuous families). All zeros is allowed (p or lambda 0).
- No goodness-of-fit rows for discrete families: the help does not say how Origin tests them. Add one note:
  "Goodness-of-fit tests are not made for discrete distributions."
- Continuous and discrete families cannot be mixed in one run.
- Extras as for the continuous ones: log-likelihood, AIC, BIC with k = 1 (N is given, not fitted), n = m.
- The window starts with Data type Continuous; under Discrete both families are ticked, sample size 10.
- Quartiles use Argos's Origin rule (`quantile_origin`); CI of the mean uses Student's t (as Statistics on Columns).

## Where

- New `crates/calc/src/distfit_discrete.rs` (+ `pub mod` and re-export in `calc/src/lib.rs`, near line 39 and 150):
  `enum DiscreteFamily { Binomial, Poisson }` with `ALL`, `name()`, `param_name()`;
  `fit_discrete(family, data: &[f64], sample_size: u32) -> Result<DiscreteFit, DiscreteError>` returning
  `n` (= m), `estimate`, `lower`, `upper`, `se`, `log_likelihood`, `aic`, `bic`. Ignore NaN. `statrs` is already a
  dependency (ln_gamma / ln_factorial). At p = 0 or 1 use 0 * ln 0 = 0. Clamp Binomial limits to [0, 1].
  Do NOT add variants to `calc::Family`: probability plots, histogram curves and capability use it.
- `crates/core/src/analysis/dist.rs`: `DistFitSpec` (line ~170) gets `discrete: Vec<DiscreteFamily>` and
  `sample_size: u32` (default empty and 10). Non-empty `discrete` means a discrete run; `families` is then ignored.
  `dist_fit` (line ~222) builds the parameter and criteria rows; the goodness-of-fit columns are left out in a
  discrete run. Re-export `DiscreteFamily` as `DistDiscreteFamily` beside `DistFamily` (core/src/analysis.rs:64).
  Fix the existing `DistFitSpec { families }` constructions with `..Default::default()`.
- Descriptive and Quantiles tables, same function: `calc::stats(inp.ys())` (calc/src/stats.rs) gives n, missing,
  mean, sd, sem, min, q1, median, q3, max, iqr; `calc::mean_confidence_limits(&s, 0.95)` the limits; range = max-min.
  Append to `on_sheet` AFTER the existing columns, one row per input column, `label_column`/`number_column`,
  without the "Argos extra" comment. Long names (must differ from the existing "N" and "Data"):
  `Data (statistics)`, `N total` (count of numbers), `Missing`, `Mean`, `Standard Deviation`, `SE of Mean`,
  `Lower 95% CI of Mean`, `Upper 95% CI of Mean`, then `Data (quantiles)`, `Minimum`, `1st Quartile`, `Median`,
  `3rd Quartile`, `Maximum`, `Interquartile Range`, `Range`. Also one note per input with these numbers, so that
  the command line prints them.
- CLI/MCP: `crates/ops/src/args/tool.rs:1815` `struct Distfit`: `--family` gets its own `ValueEnum` in
  `ops/src/args.rs` (the five of `FamilyArg` plus `binomial`, `poisson`; `FamilyArg` stays for probplot/qqplot);
  `--sample-size N` (u32, at least 1, default 10). `ops/src/cli_analyze.rs:1630`: split into families/discrete;
  mixing them is an error that says so; `--sample-size` without binomial is ignored. MCP follows the clap args.
- Window: `crates/app/src/dialogs/dist_options.rs`: radio "Continuous" / "Discrete"; Discrete shows checkboxes
  Binomial, Poisson and (when Binomial is ticked) "Sample size" DragValue (1..=1000000). Hide the text about
  thresholds in discrete mode and write one line: values are counts.
- Docs: statistics.md 16.1 (new paragraph with the choices above), remove the built items from 16.4, the sentence
  "which Argos does not make" at the end of 16.1; feature-parity.md row "Normality, outlier tests, distribution
  fit"; mcp.md only if it lists the options.

## Steps

1. calc module with its tests. 2. core spec and tables. 3. CLI. 4. window. 5. docs. Run
`python3 tools/check.py test distfit` while working.

## Tests and reference numbers

Computed with scipy 1.18 / statsmodels (`proportion_confint(method="wilson")`, `poisson.logpmf`, `binom.logpmf`,
`numpy.quantile(method="averaged_inverted_cdf")`, `t.ppf`). z = 1.959963984540054. Compare to 1e-9 relative.

A, Binomial, N = 10, data `3 5 2 4 6 3 4 5 2 6` (m = 10):
p = 0.4, lower 0.3094012864, upper 0.4979974132, SD of Estimate 0.04898979486,
logL -17.66556994, AIC 37.33113988, BIC 37.63372497.

B, Poisson, data `2 4 3 5 1 0 3 2 6 4 3 3` (m = 12):
lambda = 3, lower 2.020018008, upper 3.979981992, SD of Estimate 0.5,
logL -22.72614046, AIC 47.45228092, BIC 47.93718757.

C, edges: Binomial `0 0 0`, N = 5: p 0, lower 0, upper 0.2038833009 (computed 0.203883301), SD 0, logL 0.
Binomial `5 5`, N = 5: p 1, lower 0.7224672001, upper 1. Binomial `7`, N = 20: p 0.35, limits 0.1811918241,
0.5671457233, SD 0.106653645, logL -1.690641534. Poisson `7`: lambda 7, limits 1.814422718, 12.18557728,
SD 2.645751311. Poisson `0 0 0`: everything 0, logL 0.

Tables of data A: N 10, Missing 0, mean 4, SD 1.490711985, SEM 0.4714045208, CI 2.933608887 to 5.066391113,
min 2, Q1 3, median 4, Q3 5, max 6, IQR 2, range 4.
Data B: N 12, mean 3, SD 1.651445648, SEM 0.4767312946, CI 1.950721495 to 4.049278505,
min 0, Q1 2, median 3, Q3 4, max 6, IQR 2, range 6.

Also test: refusals (2.5, -1, value above N, empty column); a missing value counts in `Missing`; a continuous run
has the new tables; core test of a discrete sheet (no `Test` column); CLI test `--family binomial,poisson
--sample-size 10` and the error for `--family normal,poisson`; UI test beside
`the_descriptive_menu_fits_distributions` (app/src/app/ui_tests.rs:5931) choosing Discrete (data must be counts).
Put calc tests in `crates/calc/tests/it/distfit_discrete.rs` with a `mod` line in `main.rs`.

## Done when

The numbers above are reproduced; app, CLI and MCP offer the discrete families; every run writes both tables;
existing distfit tests (including `origin_distfit.rs` and the case files) pass unchanged; docs updated; a picture
of the window in both modes was looked at.

## Don't

- Do not change any continuous estimate, p-value or the order of existing columns.
- Do not loosen or delete a test. Do not write "measured" about anything from the help pages.
- Do not invent goodness-of-fit tests or plots for the discrete families.

## Left out

- Mean test (t or z) and chi-square variance test inside this window: optional in Origin, and the same tests are
  already under Statistics > Hypothesis Testing. A later task.
- Grouping range, box chart / histogram / CDF / probability plots inside this tool, significance level, More
  Moments (variance, sum, skewness, ...), choice of which tables to output.
- Goodness of fit for discrete families: unknown.

## Not measured

Everything about the discrete fit (layout, names, several values per column, Poisson limits, tests, refusals) and
the layout and names of the two new tables. An Origin run of `distfit ... type:=1 dist.bino:=1 dist.poi:=1` would
settle it.

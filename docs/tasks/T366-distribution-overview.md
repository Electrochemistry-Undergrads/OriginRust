# T366: Distribution Overview plot (right-censored life data)

**Status:** done 2026-11-22 (Claude Windows "claude:gmail", statistics 37). HANDOFF C (Origin 2026b "Distribution
Overview plot for right-censored data"): Statistics > Survival Analysis > Distribution Overview Plot... and `argos
analyze lifedist` fit a Weibull, lognormal, exponential or normal distribution by maximum likelihood to time and censor
columns, write the parameters, log-likelihood, AIC, mean and median, and draw four graphs: a probability plot with the
modified Kaplan-Meier points, the density, the survival with the Kaplan-Meier points, and the hazard. Not measured in
Origin.
**Size:** S. **Spec:** statistics 37.

Also fixed here: the graphs of the change point (T346), Manhattan (T362), autocorrelation (T363), rare event chart
(T364) and process capability (T365) tools plotted table columns instead of their own data; their tests now check the
plotted columns.

## Left

- Arbitrary (interval, left) censoring, a frequency column, more distributions (gamma, log-logistic,
  three-parameter forms), several groups, regression with life data.
- Weibull and lognormal limits against scipy (`tools/lifedata-ref.py`) are not added yet.

## Confidence limits on the probability plot (design 052)

- `crates/calc/src/lifedata.rs`: `percentile_limits` - the exponential limits against the closed form, the limits enclose
  `quantile(p)` and widen at 99 %, the normal median limits against `mean -+ z s_ml / sqrt(n)`.
- `crates/core/src/analysis/lifedist.rs`: `the_probability_plot_can_draw_the_confidence_limits_of_the_percentiles`.
- `crates/cli/tests/it/analyze.rs`: `distribution_overview_confidence_limits_of_the_percentiles_from_the_command_line`.

## Tests

- `crates/calc/tests/lifedata_reference.rs`: two censored samples, four distributions, against scipy
  (`tools/lifedata-ref.py`), plus the plotting positions.
- `crates/calc/src/lifedata.rs`: exponential, uncensored normal and Weibull identities, positions, refusals.
- `crates/core/src/analysis/lifedist.rs`: a missing time, the exponential fit, the four graphs and their columns.
- `crates/cli/tests/analyze.rs`: `distribution_overview_runs_from_the_command_line`.
- `crates/app/src/app/ui_tests.rs`: `the_survival_menu_makes_a_distribution_overview`.

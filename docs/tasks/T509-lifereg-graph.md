# T509: Percentile lives against a covariate

**Status:** done 2026-11-27 (Claude Windows "claude:3", statistics 48 "Graph"). Left item of T437 (claude:gmail's); not
measured in Origin. The covariate drawn against can be chosen (`--graph-against`, the window's box) since 2027-01-01
(Claude, branch small-p2).
**Size:** S. **Source:** T437 "Left".

## What it does

Statistics > Survival Analysis > Life Data Regression... can draw the chosen percentile lives against the first
covariate over its range, or the one named with `--graph-against` (the window's box beside the checkbox; the others at
their means), with their intervals dotted, on a log Y axis; CLI `analyze lifereg --graph`. Off by default.

## Tests

- `crates/core/src/analysis/lifedist.rs`: `life_regression_percentiles_at_the_means_and_at_given_values` (the graph),
  `life_regression_graph_against_a_chosen_covariate` (the chosen covariate, its errors).
- `crates/core/src/analysis/lifedist.rs`: `life_regression_graph_against_with_no_rows_says_there_are_too_few`.
- `crates/cli/tests/it/analyze.rs`: `life_data_regression_runs_from_the_command_line` (`--graph`, `--graph-against`).
- `crates/app/src/app/ui_tests.rs`: `the_life_regression_window_graphs_against_the_covariate_named_in_its_box`.

## Left

- Nothing: interval-censored regression, factor covariates and residual plots were built later (T515, T516 and T526, T532).

# T347: Best Subset Selection

**Status:** done 2026-11-21 (Claude Windows "claude:2"); forced predictors and a largest size added 2027-01-01
(Claude, branch small-p2). Argos's own (Origin's 2025b Pro app not run).
HANDOFF C / origin-2026-2027-gaps "Best Subset Selection". Every subset of up to 15 candidate predictors is
regressed with an intercept on the common complete rows and scored by R-square, adjusted R-square,
Mallows Cp, AIC and BIC; the table with the preferred subsets marked goes to a new sheet.
**Size:** M. **Spec:** `docs/spec/fitting.md` 12a.

## Tests

- `subset::tests` (fit, including the forced and largest-size limits), `best_subsets::every_subset_goes_to_a_new_sheet_with_the_preferred_ones_marked`
  and `forced_predictors_and_a_largest_size_limit_the_sheet` (core), `best_subsets_ranks_every_subset_of_the_regressors`
  and `best_subsets_can_force_a_predictor_and_limit_the_size` (cli).

## Left

- The best m per size only; compare with Origin Pro's app. The window's two new controls have no automated test yet.

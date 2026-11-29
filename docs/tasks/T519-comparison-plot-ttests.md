# T519: Multiple Comparisons Plot from paired and one-sample t-tests

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 23). T64's "Left" (Origin 2027): the report of a
paired t-test makes a Multiple Comparisons Plot (the pairs the test used, one bracket, the pairs joined in the scatter
type) and the report of a one-sample t-test a Significance Plot (a mark over each column, a dashed line at the
hypothesized mean), from the report sheet's button, Statistics > Multiple Comparisons Plot..., `sheaf analyze ttest
--comparison-plot` and MCP. Not measured in Origin.
**Size:** S. **Spec:** statistics 23.

## Left

- Picking and editing marks; Origin measurements (two-way ANOVA is T520).

## Tests

- `crates/core/tests/comparison_plot.rs`: `a_paired_t_test_gives_one_bracket_and_joins_the_pairs`,
  `a_one_sample_t_test_gives_a_significance_plot`.
- `crates/plot/src/brackets.rs`: `a_one_sample_mark_is_a_label_over_its_group_without_a_line`.
- `crates/cli/tests/analyze.rs`: `ttest_comparison_plot_and_the_refusals`.
- `crates/app/src/app/ui_tests/comparison_plot.rs`: `a_one_sample_report_offers_the_significance_plot`.

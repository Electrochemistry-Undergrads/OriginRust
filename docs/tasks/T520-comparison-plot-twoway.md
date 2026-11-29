# T520: Multiple Comparisons Plot from the two-way ANOVA

**Status:** done 2026-11-29 (Claude Windows "claude:gmail", statistics 23). T64's last "Left" (Origin 2027): the report
of a two-way ANOVA with a means comparison makes a Multiple Comparisons Plot of factor A's levels, factor B's levels or
the cells (with the interaction), with the brackets of that factor's comparison rows, from the report sheet's button
(dialog "Factor"), `sheaf analyze anova2 --comparison-plot --factor a|b|cells` and MCP. Not measured in Origin.
**Size:** S. **Spec:** statistics 23.

## Left

- Grouped plots (one factor on the axis, the other as colours) with brackets inside each group; the three-way ANOVA.

## Tests

- `crates/core/tests/comparison_plot.rs`: `a_two_way_anova_plots_each_factor_with_its_rows_of_the_comparison`.
- `crates/cli/tests/analyze.rs`: `anova2_comparison_plot_of_a_chosen_factor`.
- `crates/app/src/app/ui_tests/comparison_plot.rs`: `a_two_way_report_plots_the_chosen_factor`.

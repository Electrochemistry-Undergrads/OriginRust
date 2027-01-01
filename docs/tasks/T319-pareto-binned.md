# T319: Pareto Chart - Binned Data

**Status:** done 2026-11-21 (Claude Windows "claude:fe4b", graphing 14.29). Measured Origin 2016's `plot_paretobin`.
It sorts the categories by their counts, most first and equal counts in sheet order, writes them to a sheet
ParetoBinN (Data, Count, Cumulative Frequency) and draws the raw-data Pareto chart from it. In Argos, Plot > Statistics
> Pareto with a category and a count column selected does the same (`Project::plot_pareto_binned`), and Plot >
Statistics > Pareto Chart - Binned Data (its own menu item, beside Pareto) does the same with those two columns.
**Size:** S. **Follows:** T83, T316. **Spec:** graphing 14.29.

Combine Smaller Values (off at first; By Percent or By Count, the smaller categories into one last bar "Other") is
built in the window of the menu item (graphing 14.29, `Project::plot_pareto_binned_with`).

## Left

- Recalculate (Auto) of the binned chart, and a command line or MCP form of it.

## Tests

- `crates/plot/src/grouped_tests.rs`: `a_binned_pareto_sorts_the_counts_into_a_new_sheet_as_origin`,
  `a_binned_pareto_combines_the_smaller_percents_into_other_last`, `a_combined_other_is_named_other_2_when_a_category_is_called_other`,
  `a_binned_pareto_combine_counts_negative_values_and_refuses_bad_thresholds`.
- `crates/app/src/app/ui_tests/grouped_indexed.rs`: `pareto_chart_binned_data_window_combines_smaller_values_into_other_and_cancel_makes_nothing`.

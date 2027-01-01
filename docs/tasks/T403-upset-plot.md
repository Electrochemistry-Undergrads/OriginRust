# T403: UpSet plots

**Status:** done 2026-11-23 (Claude Windows "claude:1", graphing 14.35), not measured (Origin 2027 feature).
Plot > Categorical > UpSet Plot and `argos plot -t upset [-y SET ...]`: membership columns (0/1, or text flags) as
sets; exclusive intersection sizes as bars over a dot matrix, set sizes as bars beside the set names.
`PlotKind::UpSet`, `argos_calc::upset`, `argos_core::project::flag_columns`.
**Size:** S. **Source:** HANDOFF C, origin-2026-2027-gaps "Hexbin, binned scatter and UpSet plots".

## Tests

- `crates/calc/src/upset.rs`: exclusive intersections and their order, short rows, the 40-intersection limit.
- `crates/plot/src/upset.rs`: names, sizes, counts and dots in the SVG; numeric and text flags.
- `crates/plot/src/upset.rs`: `the_bars_have_count_axes_with_round_ticks`, `without_axes_the_plot_is_as_before`,
  `count_ticks_are_whole_numbers_about_four_apart`, `narrow_set_names_keep_the_two_zeros_apart`,
  `a_plot_too_small_for_the_set_axis_leaves_it_out`, `labels_that_do_not_fit_keep_only_the_first`.
- `crates/core/src/graph_style.rs`: `upset_axes_are_off_in_an_old_file_and_saved_only_when_on`, `upset_lists_are_off_in_an_old_file_and_saved_only_when_on`.
- `crates/calc/src/upset.rs`: `lists_of_members_count_like_the_flag_table_of_the_same_sets`.
- `crates/plot/src/upset.rs`: `lists_of_members_give_the_counts_of_the_flag_table_without_a_setting`, `a_masked_row_of_one_list_leaves_out_only_that_set_member`, `flags_and_numbers_keep_today_s_reading`.
- `crates/cli/tests/it/sankey.rs`: `an_upset_plot_reads_lists_of_members_and_upset_input_chooses`.
- `crates/cli/tests/it/sankey.rs`: `an_upset_plot_takes_the_flag_columns_or_the_named_ones` (also `--upset-no-axes`).
- `crates/app/src/app/ui_tests.rs`: `plot_categorical_upset_plot_uses_the_selected_columns_or_the_flag_columns`.
- `crates/app/src/app/ui_tests.rs`: `an_upset_plots_details_have_an_intersections_tab_for_order_limit_and_colours` (Axes for the Bars, OK, Undo).

## Left

- (List-style input is built, T403 claude:b3, graphing 14.35. Sort and limit choices, Plot Details: T507; colours by
  degree: T511; colours by set: T512.)

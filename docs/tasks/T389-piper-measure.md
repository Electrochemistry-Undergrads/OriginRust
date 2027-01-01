# T389: Measure the Piper diagram against Origin 2016

**Status:** done 2026-11-23 (Claude Windows "claude:work", graphing 39). Origin 2016's `plotpiper` takes the six
columns in Argos's order (Ca, Mg, Na+K, Cl, SO4, CO3+HCO3), places the corners as Argos does, and draws gray grids
every 20 % with dotted ones between. Each side is labelled 0 to 100 toward its end corner and titled with the
column names ("D+E", "A+B" on the diamond), and each sample gets the next symbol and colour. Argos now draws the
same grids, labels, titles and sample symbols, and drops its corner labels.
**Size:** S. **Follows:** T117. **Spec:** graphing 39.

## Left

- Total Dissolved Solids column; Origin's three separate layers. Sample ID and a legend entry per sample are done
  (graphing 39, not measured in Origin: the legend's size and place are Argos's own).

## Tests

- `crates/plot/src/piper_plot.rs`: `the_legend_names_each_drawn_sample_right_of_the_frame`, `without_a_name_column_there_is_no_sample_legend`, `without_a_name_column_the_ordinary_legend_still_draws`, `a_long_sample_name_keeps_the_legend_on_the_page`, `a_very_long_name_is_cut_to_what_fits_without_measuring_it_again_and_again`.
- `crates/core/src/piper.rs`: `the_sample_names_column_is_saved_and_old_specs_load_without_it`, `a_named_plot_lists_its_samples_and_remapping_moves_the_name_column`, `only_a_named_piper_plot_replaces_the_legend_text`.
- `crates/app/src/app/ui_tests/piper.rs`: `a_piper_diagram_takes_one_text_column_of_names_in_one_undo_step`, `two_text_columns_make_no_piper_diagram_and_a_warning`, `deleting_the_name_column_takes_the_names_off_and_undo_brings_them_back`.
- `crates/cli/tests/it/plot_by_group.rs`: `a_piper_diagram_names_its_samples_by_the_group_text_column`, `a_piper_diagram_without_numbers_or_with_a_right_axis_is_refused_and_writes_no_file`.

- `crates/plot/src/piper_plot.rs`: `each_sample_is_drawn_three_times_on_equal_x_and_y_units` (colours, labels, titles).
- `crates/core/src/piper.rs`: `the_plot_takes_six_columns_in_order`.

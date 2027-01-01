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
  `count_ticks_are_whole_numbers_about_four_apart`.
- `crates/cli/tests/it/sankey.rs`: `an_upset_plot_takes_the_flag_columns_or_the_named_ones` (also `--upset-no-axes`).
- `crates/app/src/app/ui_tests.rs`: `plot_categorical_upset_plot_uses_the_selected_columns_or_the_flag_columns`.

## Left

- List-style input. (Sort and limit choices, Plot Details: T507; colours by degree: T511;
  colours by set: T512.)

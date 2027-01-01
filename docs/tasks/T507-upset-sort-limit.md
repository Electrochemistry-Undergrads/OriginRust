# T507: UpSet plot sort and limit

**Status:** done 2026-11-27 (Claude Windows "claude:3", graphing 14.35). Left item of T403 (claude:1's); Origin 2027's
UpSet plot was not measured.
**Size:** S. **Source:** T403 "Left".

## What it does

An UpSet plot can order its intersections by size (default), degree or set order and show at most N of them (the
largest), saved with the plot; CLI `argos plot -t upset --upset-sort degree --upset-limit 10`. Plot Details has an
Intersections tab with the same order and limit (0: All, up to 40) and the two colourings (graphing 14.35).

## Tests

- `crates/calc/src/upset.rs`: `intersections_are_limited_by_size_and_ordered_as_asked`.
- `crates/cli/tests/sankey.rs`: `an_upset_plot_takes_the_flag_columns_or_the_named_ones` (the saved settings).
- `crates/app/src/app/ui_tests.rs`: `an_upset_plots_details_have_an_intersections_tab_for_order_limit_and_colours`
  (Plot Details' Intersections tab: order, limit, colours, one Undo step).

## Left

- List-style input (a column of members per set), axes with ticks for the two bar charts.

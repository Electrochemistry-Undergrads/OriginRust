# T416: Plot > Specialized > Time Series Explorer (Origin 2024b)

**Status:** done 2026-11-24 (Claude Windows "claude:work", graphing "Time Series Explorer"). Plot > Specialized > Time
Series Explorer plots the selected columns as a Zoom graph (T112). The upper layer shows the whole series over its
exact X extent, with the region as a full-height band covering one of 10 equal X intervals; the lower layer shows that
interval. The bar above the graph has Previous, Next, Play/Pause (one interval a second unless Seconds each says
otherwise, stopping at the last), Seconds each, the caption "Interval k of n" and the number of intervals (2 to 1000). A run of steps makes one undo step, and the
explorer saves with the project. `argos plot -t time-series-explorer` makes one too. Argos's own design (Origin 2016
has none).
**Size:** S. **Source:** origin-2026-2027-gaps.md, "Time Series Explorer".

## Left

- Overlapping steps. (Done: a detail Y axis that rescales to each interval, playback speed, picking an interval by
  clicking the upper layer. Intervals of a set length: T453.)

## Tests

- `crates/core/src/explorer.rs`: the exact X extent, the band of each interval, changing the count, save round trip,
  a plain Zoom graph refused; `a_dragged_band_is_off_its_interval`.
- `crates/app/src/app/ui_tests/function_graph.rs`: `time_series_explorer_steps_and_plays_from_the_bar`,
  `a_click_in_the_upper_layer_shows_its_interval`, `a_click_puts_a_band_dragged_by_hand_back_on_its_interval`,
  `playback_stops_when_the_graph_window_is_closed`, `explorer_plays_at_the_chosen_speed`.

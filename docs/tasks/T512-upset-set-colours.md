# T512: UpSet plot colours by set

**Status:** done 2026-11-27 (Claude Windows "claude:3", graphing 14.35). Left item of T403 (claude:1's); Origin 2027's
UpSet plot was not measured.
**Size:** S. **Source:** T403 "Left".

## What it does

An UpSet plot can colour each set's size bar and its member dots from the layer palette (set order); saved with the
plot; CLI `argos plot -t upset --upset-color-sets`. It combines with the colours by degree (T511) of the intersection
bars.

## Tests

- `crates/plot/src/upset.rs`: `the_svg_has_the_set_names_the_counts_and_a_dot_per_set_and_intersection`.
- `crates/cli/tests/sankey.rs`: `an_upset_plot_takes_the_flag_columns_or_the_named_ones` (saved).

## Left

- List-style input, axes for the bar charts. (Plot Details' Intersections tab has the choices: T507.)

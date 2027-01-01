# T511: UpSet plot colours by degree

**Status:** done 2026-11-27 (Claude Windows "claude:3", graphing 14.35). Left item of T403 (claude:1's); Origin 2027's
UpSet plot was not measured.
**Size:** S. **Source:** T403 "Left".

## What it does

An UpSet plot can colour each intersection (its bar, member dots and line) by its degree, the number of sets it joins,
from the layer palette; saved with the plot; CLI `argos plot -t upset --upset-color-degree`.

## Tests

- `crates/plot/src/upset.rs`: `the_svg_has_the_set_names_the_counts_and_a_dot_per_set_and_intersection`.
- `crates/cli/tests/sankey.rs`: `an_upset_plot_takes_the_flag_columns_or_the_named_ones` (saved).

## Left

- Nothing: the colours by set are T512, and Plot Details' Intersections tab has the choices (T507).

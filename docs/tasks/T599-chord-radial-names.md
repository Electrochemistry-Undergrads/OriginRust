# T599: Chord Diagram names along the radius

**Status:** done 2026-12-01 (Claude Windows "claude:1", graphing 14.34), not measured. A chord diagram can write its
node names along the radius instead of level (`SankeyStyle::chord_radial_names`, saved with the plot): reading
outward on the right half, inward on the left half so that none is upside down, the middle of the text on the
radius through the arc's middle. Set by `argos plot -t chord --chord-radial-names` or "Names along the radius" on
the Plot Details Ring tab (which T598 added as Ticks).
**Size:** S. **Source:** T402 and T595 "Left" (label rotation).

## Tests

- `crates/plot/src/chord.rs`: `radial_names_are_rotated_along_the_radius`.
- `crates/cli/tests/sankey.rs`: `a_chord_diagram_takes_its_ends_and_an_optional_weight` (the flag, saved).
- `crates/app/src/app/ui_tests.rs`: `plot_categorical_chord_diagram_joins_the_sheets_first_two_text_columns` (the
  Ring tab, OK and Undo).

## Left

- Origin's own label options (position, font per label). Arrow heads: T600.

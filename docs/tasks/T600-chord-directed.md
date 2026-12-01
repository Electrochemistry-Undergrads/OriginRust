# T600: Chord Diagram arrow tips

**Status:** done 2026-12-01 (Claude Windows "claude:1", graphing 14.34), not measured. A directed chord diagram
ends each ribbon in an arrow tip at its target: the sides stop 0.08 of the ring's inner radius (at most 12 pt)
short of the ring and meet on it at the middle of the ribbon's part of the target's arc. It reuses the network
plot's `SankeyStyle::directed` (T510): `sheaf plot -t chord --directed`, or "Arrow tips at the targets" on the Plot
Details Ring tab.
**Size:** S. **Source:** T402 "Left" (directed arrow heads).

## Tests

- `crates/plot/src/chord.rs`: `a_directed_ribbon_ends_in_a_tip_at_the_middle_of_its_target_part`.
- `crates/cli/tests/sankey.rs`: `a_chord_diagram_takes_its_ends_and_an_optional_weight` (`--directed`, saved).
- `crates/app/src/app/ui_tests.rs`: `plot_categorical_chord_diagram_joins_the_sheets_first_two_text_columns` (the
  Ring tab switch).

## Left

- Origin's own direction options, if any (not measured).

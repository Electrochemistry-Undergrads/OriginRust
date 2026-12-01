# T598: Chord Diagram ticks off

**Status:** done 2026-12-01 (Claude Windows "claude:1", graphing 14.34), not measured. A chord diagram can leave out
the ticks and values round its ring (T595): `SankeyStyle::chord_no_ticks`, saved with the plot, set by
`sheaf plot -t chord --chord-no-ticks` (also with `--matrix`). Without them the names sit 4 pt outside the ring,
which grows into the room the values took. Plot Details has a Ticks tab (named Ring since T599) for a chord plot with "Ticks and values
round the ring".
**Size:** S. **Source:** T595 "Left".

## Tests

- `crates/plot/src/chord.rs`: `ticks_can_be_turned_off_and_the_ring_grows_into_their_room`.
- `crates/app/src/app/ui_tests.rs`: `plot_categorical_chord_diagram_joins_the_sheets_first_two_text_columns` (the
  Ticks tab, OK and Undo).
- `crates/cli/tests/sankey.rs`: `a_chord_diagram_takes_its_ends_and_an_optional_weight` (the flag, saved, also from a
  flow matrix).

## Left

- The tick style (length, colour, font), Origin's own Chord Diagram Plot Details tabs.

# T598: Chord Diagram ticks off

**Status:** done 2026-12-01 (Claude Windows "claude:1", graphing 14.34), not measured. A chord diagram can leave out
the ticks and values round its ring (T595): `SankeyStyle::chord_no_ticks`, saved with the plot, set by
`sheaf plot -t chord --chord-no-ticks` (also with `--matrix`). Without them the names sit 4 pt outside the ring,
which grows into the room the values took.
**Size:** S. **Source:** T595 "Left".

## Tests

- `crates/plot/src/chord.rs`: `ticks_can_be_turned_off_and_the_ring_grows_into_their_room`.
- `crates/cli/tests/sankey.rs`: `a_chord_diagram_takes_its_ends_and_an_optional_weight` (the flag, saved, also from a
  flow matrix).

## Left

- A switch in the app (no chord settings dialog exists yet), the tick style (Plot Details).

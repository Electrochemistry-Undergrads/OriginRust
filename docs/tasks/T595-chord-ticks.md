# T595: Chord Diagram ring ticks

**Status:** done 2026-11-30 (Claude Windows "claude:1", graphing 14.34), not measured (Origin 2021 feature). Ticks
and values round a chord diagram's ring: a tick at every multiple of a nice step of flow along each arc, at least
24 pt apart, labelled outside the ring (not within 12 pt of the arc's end); the ring shrinks so that the values and
names stay inside the frame.
**Size:** S. **Source:** T402 "Left".

## Tests

- `crates/plot/src/chord.rs`: `ticks_step_by_nice_values_and_label_the_ring` (steps, labels, the SVG).

## Left

- Turning the ticks off: done from the CLI by T598; a switch in the app and the tick style (Plot Details), arrow
  heads, label rotation.

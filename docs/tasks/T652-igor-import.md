# T652: Import Igor Pro waves and experiments

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-igor.md`). From Origin 2016's importer
list (IgorPro, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::igor` reads Igor binary waves (versions 1, 2, 3 and 5, either byte order) and the waves of packed
experiments as Origin 2016's IgorPro filter laid out hand-made files: one sheet Sheet1, a Y column per
one-dimensional wave named after it, values as stored, the wave's X scaling as the sampling interval.
Version 5 text waves (T652, 2027-01-01) are read as Label columns of text, one row per string.

## Left

- Multi-dimensional waves (Origin opens them as matrices), two-dimensional text waves, complex waves, notes and units.

## Tests

- `crates/io/src/igor.rs` (10 tests, five of them for text waves), `crates/cli/tests/it/import_igor.rs` (a number wave
  and a text wave).

# T663: Import Axon ABF files (pCLAMP)

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-abf.md`). From Origin 2016's importer
list (pCLAMP, `docs/spec/ui-command-map.md` B3).
**Size:** M.

## What it does

`argos_io::abf` reads ABF 1.x and 2.x files as Origin 2016's pCLAMP filter laid out its own samples: one sheet with a
column per channel (gap-free) or per channel and sweep (Ch0Ep1, "<name> #ep1"), scaled to the channel's units in
single precision, each with its sweep start and interval in ms as the sampling interval.

## Left

- Stimulus and math columns, tags, the time column, sweep and channel choice; pCLAMP files older than ABF.

## Tests

- `crates/io/src/abf/tests.rs` (5 tests), `crates/cli/tests/import_abf.rs`.

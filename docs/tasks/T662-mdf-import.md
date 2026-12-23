# T662: Import ETAS INCA / ASAM MDF 3 files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-mdf.md`). From Origin 2016's importer
list (ETAS INCA MDF, `docs/spec/ui-command-map.md` B3).
**Size:** M.

## What it does

`argos_io::mdf` reads MDF 2.x and 3.x measurement files as Origin 2016's MDF filter laid out its own INCA sample: one
sheet with every channel of every data group (the time channel as X), long names, units, user parameters, the CC
conversions applied and text tables as text. It also reads what Origin does not: later 3.x versions, big-endian
files, unsorted data groups and two record IDs.

## Left

- Date/time and text-formula conversions, MDF 4, a sheet per data group, channel selection.

## Tests

- `crates/io/src/mdf/tests.rs` (5 tests), `crates/cli/tests/import_mdf.rs`.

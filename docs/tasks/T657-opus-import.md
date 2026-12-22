# T657: Import Bruker OPUS spectra

**Status:** done 2026-12-07 (Claude Windows "claude:work", `docs/spec/import-opus.md`). From Origin 2016's importer
list (BRUKER OPUS, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::opus` reads Bruker OPUS files (recognised by their first bytes) as Origin 2016's BRUKER OPUS filter laid
out hand-made files: one sheet named after the file and per spectrum an X column from FXV to LXV with DXU's unit name
and a Y column named after the data type, with DYU's unit name, the channel as comment and CSF applied.

## Left

- Parameter blocks as metadata, 3-D series files, peak tables.

## Tests

- `crates/io/src/opus.rs` (4 tests), `crates/cli/tests/import_opus.rs`.

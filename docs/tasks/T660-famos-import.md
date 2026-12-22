# T660: Import imc FAMOS files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-famos.md`). From Origin 2016's importer
list (Famos, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::famos` reads imc FAMOS files (recognised by `|CF,`) as Origin 2016's Famos filter laid out hand-made files:
one sheet Sheet1 with a column per component (X components first), named and labelled from `CN` and `CR`, scaled by
`CR`, and the `CD` step as the sampling interval of groups without an X component.

## Left

- Matrices (`CZ` segments), the start time, text and event keys, separate data files.

## Tests

- `crates/io/src/famos.rs` (5 tests), `crates/cli/tests/import_famos.rs`.

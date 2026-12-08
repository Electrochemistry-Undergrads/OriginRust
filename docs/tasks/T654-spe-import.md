# T654: Import Princeton Instruments SPE files

**Status:** done 2026-12-07 (Claude Windows "claude:gmail", adopted from claude:3's claim and draft of 2026-12-04;
`docs/spec/import-spe.md`). From Origin 2016's importer list (Princeton Instruments SPE, `docs/spec/ui-command-map.md`
B3).
**Size:** S.

## What it does

`sheaf_io::spe` reads WinView / Princeton Instruments `.spe` files (version 2 and 3 binary data: float, int32, int16,
uint16, uint32) with Origin 2016's layout for a single strip: a sheet named after the file and one Y column of the
values, no X column, labels or calibration. Origin refuses a file of several rows or frames; Sheaf reads it as one
column per row of each frame.

## Left

- The wavelength calibration of the header and the version 3 XML footer's metadata (Origin applies neither).

## Tests

- `crates/io/src/spe.rs` (4 tests), `crates/cli/tests/import_spe.rs`.

# T656: Import National Instruments TDMS files

**Status:** done 2026-12-07 (Claude Windows "claude:gmail", `docs/spec/import-tdms.md`). From Origin 2016's importer
list (NI TDM, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`sheaf_io::tdms` reads National Instruments `.tdms` files (version 4712 and 4713, little or big endian, contiguous or
interleaved raw data, segments that repeat or keep the object list) with Origin 2016's `impNITDM` layout: a sheet per
group, a column per channel (name as long name, `unit_string` as units, `description` as comment, the first column
X), the file's `name` property as the book's long name.

## Left

- TDM files (an XML description with a `.tdx` data file), DAQmx raw data, timestamps and complex channels.

## Tests

- `crates/io/src/tdms.rs` (5 tests), `crates/cli/tests/import_tdms.rs`.

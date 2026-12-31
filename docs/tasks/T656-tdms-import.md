# T656: Import National Instruments TDMS files

**Status:** done 2026-12-07 (Claude Windows "claude:gmail", `docs/spec/import-tdms.md`). From Origin 2016's importer
list (NI TDM, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::tdms` reads National Instruments `.tdms` files (version 4712 and 4713, little or big endian, contiguous or
interleaved raw data, segments that repeat or keep the object list) with Origin 2016's `impNITDM` layout: a sheet per
group, a column per channel (name as long name, `unit_string` as units, `description` as comment, the first column
X), the file's `name` property as the book's long name. Time stamp channels (0x44) are date-time columns (UTC);
complex channels are left out with a warning, their bytes stepped over. A channel of unknown size with values is an
error when values of other channels follow it or are interleaved with it; as the last one with values it is left out
with a warning and only the first chunk of its segment is read.

## Left

- TDM files (an XML description with a `.tdx` data file), DAQmx raw data, complex channels and extended floats.

## Tests

- `crates/io/src/tdms.rs` (17 tests, the time stamp and complex ones included), `crates/cli/tests/it/import_tdms.rs`.

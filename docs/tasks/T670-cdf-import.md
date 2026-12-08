# T670: Import NASA CDF files

**Status:** done 2026-12-08 (Claude Windows "claude:gmail", `docs/spec/import-cdf.md`). From Origin 2016's importer
list (CDF, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`sheaf_io::cdf` reads version 3 CDF files (single file, uncompressed, any IEEE encoding, rVariables and zVariables of
the numeric and character types) with Origin 2016's `impCDF` layout: one sheet named after the last variable, a
column per variable (its name as long name and comment, the `UNITS` entry as units, the first column X), the file's
path as the book's long name.

## Left

- Compressed files and variables, multi-file sets, VAX encodings, CDF 2.x files and variables with dimensions (left
  out with a warning; Origin's handling not measured).

## Tests

- `crates/io/src/cdf.rs` (3 tests on `crates/io/tests/fixtures/cdf_probe_*.cdf`), `crates/cli/tests/import_cdf.rs`.

# T670: Import NASA CDF files

**Status:** done 2026-12-08 (Claude Windows "claude:gmail", `docs/spec/import-cdf.md`). From Origin 2016's importer
list (CDF, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::cdf` reads version 3 CDF files (single file, uncompressed or compressed with GZIP or zero run-length, whole or per variable, any IEEE encoding, rVariables and zVariables of
the numeric and character types) with Origin 2016's `impCDF` layout: one sheet named after the last variable, a
column per variable (its name as long name and comment, the `UNITS` entry as units, the first column X), the file's
path as the book's long name.

## Left

- Huffman and adaptive Huffman compression (refused by name), multi-file sets, VAX encodings and CDF 2.x files.

## Tests

- `crates/io/src/cdf.rs` (4 tests on `crates/io/tests/fixtures/cdf_probe_*.cdf`; 7 more for compression: whole and per-variable GZIP and run-length, Huffman, cut and hostile blocks, offsets and loops, zlib), `crates/cli/tests/import_cdf.rs`.

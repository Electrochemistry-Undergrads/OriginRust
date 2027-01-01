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
- To check with a real file: the DimVarys flags of a zVariable are ignored, so a dimension that does not vary counts
  with its full size (seen in the code only).
- A damaged file that announces up to 50 million records can still take much memory or time.

## Tests

- `crates/io/src/cdf.rs`, on `crates/io/tests/fixtures/cdf_probe_*.cdf` and changed copies of them: the plain files;
  compression (whole and per-variable GZIP and run-length, zlib, Huffman, cut blocks, wrong sizes); damaged indexes
  (offsets outside the file, loops, blocks outside the variable's records, holding more than its records or used
  twice, entries far past the records, texts that share bytes); damaged dimension counts and sizes of zVariables and
  rVariables, the highest record number.
- `crates/cli/tests/import_cdf.rs`.

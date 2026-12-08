# T669: Import SAS data sets

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-sas.md`); not measured. From Origin 2016's
importer list (SAS, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`sheaf_io::sas` reads uncompressed `.sas7bdat` data sets (32 and 64-bit, either byte order, data and mix pages) as
Origin 2016's reader does: one sheet named after the file, a Text & Numeric column per SAS column with its name as
long name and its label as comment, date, time and datetime formats as Origin's day numbers.

## Left

- Compressed (RLE, RDC) data sets, deleted rows, encodings; measuring against Origin.

## Tests

- `crates/io/src/sas/tests.rs` (3 tests), `crates/cli/tests/import_sas.rs`.

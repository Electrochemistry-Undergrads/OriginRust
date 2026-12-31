# T669: Import SAS data sets

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-sas.md`); not measured. From Origin 2016's
importer list (SAS, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::sas` reads `.sas7bdat` data sets, uncompressed and compressed (RLE, RDC; the second added later, not checked
against a real SAS file), 32 and 64-bit, either byte order, data and mix pages, as
Origin 2016's reader does: one sheet named after the file, a Text & Numeric column per SAS column with its name as
long name and its label as comment, date, time and datetime formats as Origin's day numbers.

## Left

- Deleted rows, encodings. (Measured in T686.) Compressed (RLE, RDC) data sets are read but not checked against a real SAS file.
  The RDC control bits are read as SAS writes them (0 literal, 1 command), as the tests now assume; not checked against a real file.

## Tests

- `crates/io/src/sas/tests.rs` (10 tests, including the RLE and RDC round trips, each command of both decoders and damaged
  input), `crates/cli/tests/import_sas.rs`.

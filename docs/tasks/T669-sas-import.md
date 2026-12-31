# T669: Import SAS data sets

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-sas.md`); not measured. From Origin 2016's
importer list (SAS, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::sas` reads `.sas7bdat` data sets, uncompressed and compressed (RLE, RDC; added later), 32 and 64-bit, either
byte order, data and mix pages, as Origin 2016's reader does: one sheet named after the file, a Text & Numeric column
per SAS column with its name as long name and its label as comment, date, time and datetime formats as Origin's day
numbers.

## Left

- Deleted rows, encodings. (Measured in T686.)
- Checked on 2026-12-31 (`docs/spec/import-sas.md`, section 4): 23 real files, 10 of them compressed (5 RLE, 5 RDC, 32
  and 64-bit, both byte orders, 10 rows and 100 columns each), give the same values as pandas 3.1.2. Not checked against
  a real file: compressed rows on more than one page, plain rows in a compressed file, seven of the RLE commands (0, 1,
  2, 4, 5, 7, 11) and RDC commands 10 to 13.

## Tests

- `crates/io/src/sas/tests.rs` (including the RLE and RDC round trips, each command of both decoders, big-endian files
  and damaged input), `crates/cli/tests/it/import_sas.rs`.

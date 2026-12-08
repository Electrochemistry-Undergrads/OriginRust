# T671: Import nCode / Somat SIE files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-sie.md`); not measured in Origin, checked
against the metadata of Origin's 12 SIE samples. From Origin 2016's importer list (Somat SIE,
`docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`sheaf_io::sie` reads SIE blocks, the XML metadata stream, channels with base inheritance and transforms, and runs the
file's decoder programs (read, loop, set with expressions, sample) over each data block; the workbook is Origin's: a
sheet per test, a column per channel dimension with label, units and parameter rows.

## Left

- Measure against Origin; Origin's channel choice and channel-tag rows.

## Tests

- `crates/io/src/sie/tests.rs` (3 tests), `crates/cli/tests/import_sie.rs`.

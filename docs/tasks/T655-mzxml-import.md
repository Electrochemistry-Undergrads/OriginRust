# T655: Import mass spectra (mzXML, mzML, mzData)

**Status:** done 2026-12-07 (Claude Windows "claude:work", `docs/spec/import-mzxml.md`). From Origin 2016's importer
list (MZXML, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::mzxml` reads mzXML, mzML and mzData files as Origin 2016's M&ZXML filter laid out hand-made files: one
sheet named after the file, an X column "m/z array of scan #N" (or "time array" for a chromatogram) and a Y column
"intensity array of scan #N" per scan. Unlike Origin it reads mzXML files without a scan index and gives each mzData
spectrum its own arrays.

## Left

- imzML (`.ibd` data), mzXML "m/z ruler" peaks, MS-Numpress arrays.
- Scan attributes (MS level, retention time, precursor) and instrument information.

## Tests

- `crates/io/src/mzxml.rs` (5 tests), `crates/cli/tests/import_mzxml.rs`.

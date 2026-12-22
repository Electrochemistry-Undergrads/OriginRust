# T661: Import KaleidaGraph data files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-kgraph.md`). From Origin 2016's importer
list (KaleidaGraph, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::kgraph` reads KaleidaGraph `.qda` and `.qpc` data files as Origin 2016's KaleidaGraph filter laid out
hand-made files: one sheet named after the file with a column per KaleidaGraph column (A as X), named after it, with
text columns and dates as day numbers.

## Left

- Mask, widths and number formats; KaleidaGraph plot files.

## Tests

- `crates/io/src/kgraph.rs` (3 tests), `crates/cli/tests/import_kgraph.rs`.

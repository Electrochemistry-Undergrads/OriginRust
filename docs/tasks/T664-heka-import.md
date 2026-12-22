# T664: Import HEKA PatchMaster files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-heka.md`). From Origin 2016's importer
list (HEKA, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::heka` reads PatchMaster bundles (`DAT2`, pulse tree version 9) as Origin 2016's HEKA filter names things:
one book with a sheet per series ("1_IV"), a column per trace of each sweep ("IV", "IV_2" ...) with the trace's unit
and label, values raw × scaler − zero and the trace's X start and interval as the sampling interval.

## Left

- Pulse v8 trees, `DAT1` bundles with separate files, the stimulus tree, leak traces, Origin's options.

## Tests

- `crates/io/src/heka/tests.rs` (3 tests), `crates/cli/tests/import_heka.rs`.

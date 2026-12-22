# T668: Import SigmaPlot notebooks

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-jnb.md`); not measured. From Origin 2016's
importer list (SigmaPlot JNB, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::cfb` reads OLE compound files; `argos_io::jnb` reads each `JNBContents` worksheet stream of a SigmaPlot
notebook as Origin 2016's reader does: a sheet per worksheet named from its summary, Text & Numeric columns up to the
highest column index, A as X, NAME records as long names.

## Left

- (Measured in T686 on hand-written notebooks.) Graphs and other notebook items, worksheet formats.

## Tests

- `crates/io/src/cfb.rs` (1 test), `crates/io/src/jnb/tests.rs` (3 tests), `crates/cli/tests/import_jnb.rs`.

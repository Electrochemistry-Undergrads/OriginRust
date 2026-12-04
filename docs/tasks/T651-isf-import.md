# T651: Import Tektronix ISF waveforms

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-isf.md`). From Origin 2016's importer list
(Tektronix ISF, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`sheaf_io::isf` reads Tektronix `.isf` waveforms with Origin 2016's layout (a sheet named after the file, an X
column `XZERO + i * XINCR` in `XUNIT`, a Y column in `YUNIT` with `WFID` as comment) and the preamble's values
(`BYT_OR`, `BN_FMT` RI/RP/FP, binary or ASCII curves). Origin 2016 reads the curve one byte early and always
little-endian, so its values are wrong; the spec records both.

## Left

- Multi-source curves and envelope (`PT_FMT ENV`) waveforms.

## Tests

- `crates/io/src/isf.rs` (3 tests), `crates/cli/tests/import_isf.rs`.

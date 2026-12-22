# T646: Import JCAMP-DX spectra

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-jcamp.md`). From the feature-parity row
"Other importers" (JCAMP-DX).
**Size:** S.

## What it does

`argos_io::jcamp` reads JCAMP-DX files (`.jdx`, `.dx`, `.jcm`, any extension starting `##TITLE=` with a
`##JCAMP-DX=` record): `##XYDATA=(X++(Y..Y))` in plain and compressed (SQZ, DIF, DUP, with the Y check) form,
`##XYPOINTS=` and `##PEAK TABLE=`, `##XFACTOR=`/`##YFACTOR=`, `##FIRSTX=`/`##LASTX=`, units, and compound files.
As Origin 2016's JCAMP filter did on hand-made files: one sheet named after the file, an X and a Y column per data
block, units from `##XUNITS=`/`##YUNITS=`. The ordinary import detects it (CLI `argos import`, File > Import, whose
chooser lists the extensions, drag and drop).

## Left

- `##NTUPLES=` (multi-dimensional NMR and MS) data.

## Tests

- `crates/io/src/jcamp.rs` (7 tests), `crates/cli/tests/import_jcamp.rs`.

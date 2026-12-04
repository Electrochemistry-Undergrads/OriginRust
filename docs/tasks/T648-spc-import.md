# T648: Import Thermo Galactic SPC spectra

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-spc.md`). From the feature-parity row
"Other importers" (SPC).
**Size:** S.

## What it does

`sheaf_io::spc` reads new-format SPC files (`.spc`, `.cgm`): float and integer Y with exponents, evenly spaced or
given X, several subfiles and an X per subfile. As Origin 2016's Thermo SPC filter laid out hand-made files: one
sheet named after the file, Y columns named by the Y type code with the path as comment, a sampling interval named
by the X type for evenly spaced X (else an X column, or X and Y pairs), and each subfile's Z value in the Parameters
row. The type names are Origin's, measured for every code.

## Left

- Old-format and big-endian SPC files, the log block, text axis labels.

## Tests

- `crates/io/src/spc.rs` (5 tests), `crates/cli/tests/import_spc.rs`.

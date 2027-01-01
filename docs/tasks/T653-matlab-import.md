# T653: Import MATLAB MAT-files

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-matlab.md`). From Origin 2016's importer
list (Matlab, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::matlab` reads level 4 and level 5 MAT-files (level 4: 20-byte matrix headers, sparse triplets; level 5: plain or zlib-compressed elements, either byte order) as Origin 2016's
Matlab filter laid out scipy-written files: one sheet Sheet1, each variable in file order adding a column per matrix
column named `<variable> <j>`, character codes for text, the real part of complex arrays, the first column X.

## Left

- Cells, structures, objects, sparse and 3-D arrays; MATLAB 7.3 (HDF5) sparse and complex arrays.
- Level 4: the limit of 50 million values and 100000 columns over the whole file is Argos's choice (not measured); a matrix past it is left out with a warning.

## Tests

- `crates/io/src/matlab.rs` (all level 4 tests), `crates/cli/tests/import_matlab.rs`.

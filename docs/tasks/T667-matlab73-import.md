# T667: Import MATLAB 7.3 MAT-files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-matlab.md` section 4); not measured.
Follows T653 (left: MATLAB 7.3) and T665 (HDF5).
**Size:** S.

## What it does

A `.mat` file whose header says MATLAB 7.3 and whose body is HDF5 goes through the T665 reader: the root group's
numeric, logical and char datasets (by `MATLAB_class`) are variables, transposed back from HDF5's [c, r] to MATLAB's
r x c, and laid out as T653 lays out level 5 files.

## Left

- Sparse, complex, cell and structure arrays. (Measured in T686: Origin 2016 imports no 7.3 data by default.)

## Tests

- `crates/io/src/matlab.rs` (`tests73`), with the HDF5 test writer shared from `crates/io/src/hdf5/test_writer.rs`.

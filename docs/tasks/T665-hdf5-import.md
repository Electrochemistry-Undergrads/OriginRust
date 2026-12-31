# T665: Import HDF5 files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-hdf5.md`); layout from Origin's source,
not measured (a hung Origin blocked probes). From Origin 2016's importer list (HDF5, `docs/spec/ui-command-map.md` B3)
and the parity gap "no HDF5".
**Size:** M.

**Leftover (2026-12-31):** enum datasets (h5py booleans) and enum members of compound datasets read as `value:name`
text (`argos_io::hdf5`); a whole-file Re-Import of a book pairs its sheets by name when the file gained or lost one
(`crates/core/src/reimport.rs`), and the unticked columns stay with their sheet; a dataset the file lost is emptied and
reported. Done; not measured beyond Origin's `value:name` in `docs/spec/import-hdf5.md`.

## What it does

`argos_io::hdf5` reads HDF5 files without the HDF5 library (superblocks 0-3, symbol-table and link-message groups,
compact, contiguous and chunked datasets with deflate, shuffle and Fletcher-32, integer, float and string types) into
one book with a sheet per dataset in Origin's order, named and commented as Origin names its columns.

## Left

- (Measured in T686.) dense groups, other chunk indexes and filters, array and reference datatypes, matrices
  for 2-D data, NetCDF-4 and MATLAB 7.3 on top of this reader. NetCDF-4 enumeration and compound variables are left out
  with a warning (T665, see `docs/spec/import-netcdf.md`).
- Re-Import pairs sheets by the dataset's own name, not its path: with `/a/x` and `/b/x` (sheets x and x2), a file that lost
  `/a/x` puts `/b/x` in sheet x and empties x2.

## Tests

- `crates/io/src/hdf5/tests.rs` (3 tests, and the enum tests of T665), `crates/cli/tests/import_hdf5.rs`,
  `crates/core/src/reimport.rs` (sheets paired by name).

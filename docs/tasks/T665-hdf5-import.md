# T665: Import HDF5 files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-hdf5.md`); layout from Origin's source,
not measured (a hung Origin blocked probes). From Origin 2016's importer list (HDF5, `docs/spec/ui-command-map.md` B3)
and the parity gap "no HDF5".
**Size:** M.

## What it does

`sheaf_io::hdf5` reads HDF5 files without the HDF5 library (superblocks 0-3, symbol-table and link-message groups,
compact, contiguous and chunked datasets with deflate, shuffle and Fletcher-32, integer, float and string types) into
one book with a sheet per dataset in Origin's order, named and commented as Origin names its columns.

## Left

- Measure against Origin when it runs again; dense groups, other chunk indexes and filters, compound types, matrices
  for 2-D data, NetCDF-4 and MATLAB 7.3 on top of this reader.

## Tests

- `crates/io/src/hdf5/tests.rs` (3 tests), `crates/cli/tests/import_hdf5.rs`.

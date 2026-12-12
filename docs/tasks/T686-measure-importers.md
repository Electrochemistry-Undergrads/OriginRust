# T686: Measure the HDF5, NetCDF-4, MATLAB 7.3, SigmaPlot, SAS and SIE imports in Origin 2016

**Status:** done 2026-12-12 (Claude Windows "claude:work"; `docs/spec/import-hdf5.md`, `import-netcdf.md` section 4,
`import-matlab.md` section 4, `import-jnb.md`, `import-sas.md`, `import-sie.md`). Follows T665 to T672, written from
Origin's source while Origin could not run.
**Size:** M.

## What it does

Each importer was run against Origin 2016 on hand-written files (and Origin's 12 SIE samples) with the LabTalk runner
(`impHDF5`, `impNetCDF`, `impMatlab`, `impFile` for SigmaPlot, `impSAS`, `impSIE`); scripts, files and outputs are in
`re-workspace/scratch/t685-imports`. Where Origin's layout is a plain choice, Sheaf now follows it:

- HDF5: the first column X; compound members named "dataset->member"; datasets of more dimensions first (3-D before
  2-D). Origin's HDF5 1.8.6 needs B-tree nodes written at full size.
- HDF5 and NetCDF-4: version 2 object headers read as the HDF5 library writes them (the chunk size counts the messages
  only); files written by the netCDF library failed before. Origin 2016 imports no NetCDF-4 file at all.
- SIE: tests in id order; a cut sheet name keeps the whole name as long name.
- SAS: the first column X.
- SigmaPlot: notebook sections in the compound file's name order.
- MATLAB 7.3: Origin imports nothing by default (only a variable list with its hierarchical option); Sheaf keeps the
  level 5 layout.

Where Origin loses data (text cells that end a column, missing dates as -2147483648 s, zero padding, refused files)
the specs record Origin's behaviour and Sheaf keeps reading.

## Tests

- `crates/io/src/hdf5/tests.rs` (`datasets_of_more_dimensions_come_first`, compound names and designations),
  `netcdf4/tests.rs` (`files_the_netcdf_library_wrote`, fixtures `tests/fixtures/netcdf4_lib_a.nc`, `_b.nc`),
  `sie/tests.rs` (`tests_in_id_order_and_long_sheet_names`), `sas/tests.rs` (designations), `jnb/tests.rs`
  (`sections_in_the_compound_files_name_order`), `cfb.rs`.

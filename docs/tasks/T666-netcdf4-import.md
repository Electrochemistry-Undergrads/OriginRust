# T666: Import NetCDF-4 files

**Status:** done 2026-12-08 (Claude Windows "claude:work", `docs/spec/import-netcdf.md` section 4); not measured (a hung
Origin blocked probes). Parity gap "no NetCDF-4".
**Size:** S.

## What it does

A `.nc` file holding HDF5 goes through the T665 reader: the root group's datasets in creation order are the variables,
dimension scales and `DIMENSION_LIST` references give each variable its dimension, and the classic NetCDF layout of
T649 follows. Dense link storage (fractal heap and version 2 B-tree name index) is read for groups of many variables.

## Left

- Dense attribute storage, user-defined types. (Measured in T686: Origin 2016 imports no NetCDF-4 file.) Variables in groups: done (T666 groups, `docs/spec/import-netcdf.md` section 4; the layout is Argos's choice, with a file written by the netCDF package as the check).

## Tests

- `crates/io/src/netcdf4/tests.rs`, `crates/core/src/reimport.rs` (pairs on Re-Import), the classic tests in `crates/io/src/netcdf.rs`.

# T649: Import classic NetCDF files

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-netcdf.md`). From the feature-parity row
"Other importers" (NetCDF).
**Size:** S.

## What it does

`sheaf_io::netcdf` reads classic NetCDF files (CDF-1, CDF-2, CDF-5) as Origin 2016's NetCDF filter laid out nine
hand-made ones: one sheet of the one-dimensional variables, grouped by dimension (last-defined first) and in
definition order, coordinate variables as X, long name the variable's name, units the `units` attribute or `None`,
the `long_name` attribute as comment, stored values (bytes unsigned, fill values empty), the sheet named after the
last variable. NetCDF-4 (HDF5) files are refused with that reason.

## Left

- Multi-dimensional variables and NetCDF-4.

## Tests

- `crates/io/src/netcdf.rs` (5 tests), `crates/cli/tests/import_netcdf.rs`.

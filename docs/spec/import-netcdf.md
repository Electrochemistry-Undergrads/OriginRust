# Importing classic NetCDF files

T649. Origin 2016 has a NetCDF filter (`Filters/NetCDF.oif`, X-Function `ImpNetCDF`, `*.nc`). Sheaf reads classic
NetCDF files (CDF-1, the 64-bit-offset CDF-2 and the 64-bit-data CDF-5), recognised by their `CDF` header (any
extension), through the ordinary import (`sheaf import FILE`, File > Import, whose chooser lists `.nc` among the data
files, drag and drop; `sheaf_io::netcdf`). A NetCDF-4 file (HDF5 inside) named `.nc` is refused with that reason. The
reading follows the public classic format; the workbook is the one Origin 2016 gave nine hand-made files (2026-12-04,
written with scipy's `netcdf_file`, read in hidden Origin through `tools/origin-ref/run-labtalk-lines.ps1`,
`impNetCDF fname:=...`).

## 1. File

Big-endian: `CDF` and the version byte, the record count (`0xFFFFFFFF` streaming: as many records as the file
holds), the dimension list (name and length, 0 for the unlimited record dimension), the global attributes and the
variable list (name, dimension ids, attributes, type, size and data offset; counts are 8 bytes in CDF-5, offsets 8
bytes in CDF-2 and CDF-5). Names and values are padded to 4 bytes. A variable that does not use the record dimension
is stored in one piece; record variables are interleaved record by record, each padded to 4 bytes unless there is
only one. Types: byte, char, short, int, float, double, and in CDF-5 ubyte, ushort, uint, int64 and uint64.

## 2. Workbook (as Origin 2016)

| | Origin 2016 (measured) | Sheaf |
|---|---|---|
| Sheets | one | the same |
| Variables imported | the one-dimensional ones; a 3-D variable was left out | the same; the others are listed in a warning |
| Column order | grouped by dimension, the last-defined dimension first (`b(e), a(d)` with `d` defined first gave b, a), and in definition order within a dimension (`c, b, a` stayed c, b, a) | the same |
| Designation | a variable named as its dimension (a coordinate variable) is X, the others Y | the same |
| Long name | the variable's name (not its `long_name` attribute) | the same |
| Units | the `units` attribute; `None` when there is none | the same |
| Comments | the `long_name` attribute | the same |
| Character variable | one text cell (`abc`) | the same |
| Values | stored values: `scale_factor` and `add_offset` not applied, `_FillValue` cells empty, bytes unsigned (-2 gave 254) | the same |
| Sheet name | the last column's variable | the same (31 characters at most) |
| Book | long name the file's full path | the same |

The import's header facts are the global attributes and the variables not imported.

## 3. Not done

- Variables of no or several dimensions (Origin's default import leaves them out too; a matrix of a 2-D variable
  would be Sheaf's own).
- NetCDF-4 / HDF5 files.
- Origin's import options (choosing variables, partial import).

## Tests

- `crates/io/src/netcdf.rs`: a coordinate and a data variable, records with dimensions, text and a skipped 3-D
  variable, unsigned bytes and fill values, the 64-bit forms with definition order, refused files.
- `crates/cli/tests/import_netcdf.rs`: `sheaf import` of a two-variable file.

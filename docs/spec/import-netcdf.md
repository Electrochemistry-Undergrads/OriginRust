# Importing classic NetCDF files

T649. Origin 2016 has a NetCDF filter (`Filters/NetCDF.oif`, X-Function `ImpNetCDF`, `*.nc`). Argos reads classic
NetCDF files (CDF-1, the 64-bit-offset CDF-2 and the 64-bit-data CDF-5), recognised by their `CDF` header (any
extension), through the ordinary import (`argos import FILE`, File > Import, whose chooser lists `.nc` among the data
files, drag and drop; `argos_io::netcdf`). A NetCDF-4 file (HDF5 inside) named `.nc` is read as section 4 says. The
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

| | Origin 2016 (measured) | Argos |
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
  would be Argos's own).
- NetCDF-4: attributes in dense storage, user-defined types; enumeration variables (boolean variables) are left out
  with a warning (T665, Argos's choice: a Re-Import fills by position, so they stay out), and so are compound
  variables. Variables in groups are read (T666, below).
- Origin's import options (choosing variables, partial import).

## 4. NetCDF-4 files (T666)

A NetCDF-4 file is HDF5 (read by `argos_io::hdf5::format`, T665). Its root group's datasets, in link creation order
(the definition order), are the variables. A dimension is a dataset marked `CLASS = "DIMENSION_SCALE"` with its id in
`_Netcdf4Dimid`; a dimension without a variable of its name has a `NAME` starting "This is a netCDF dimension but not a
netCDF variable" and is not a variable. A variable names its dimensions in `DIMENSION_LIST` (references to the dimension
scales, in the global heap); a coordinate variable is its own dimension scale. Links held densely (a fractal heap with a
version 2 B-tree name index, as the library stores more than 8 links) are read.

The workbook is the classic one of section 2: the
one-dimensional variables grouped by dimension, the last-defined first, in definition order within one; coordinate
variables X; long name, `units` (or `None`), `long_name` as comment, `_FillValue` empty; the sheet named after the last
column's variable (a compound variable, left out, is not one); the global attributes (those not starting with `_`) as header facts.

Variables in groups (T666, Argos's choice; Origin 2016 imports no NetCDF-4 file, so nothing is measured): the groups
are walked from the root in link creation order, a group before its subgroups. Each group with one-dimensional
variables gets one sheet after the root's (the root's sheet first, and the root's sheet is not made when the root
has none). A group's sheet is named after its path without the first "/", "/" written as "_" (`/g1/sub` becomes
`g1_sub`), at most 28 characters, and a number is added when the name is taken (ignoring case: `x/y` is `x_y`, then
`x_y2`). A variable of a group has the long name of its path ("/a/T"); its dimensions are those of the whole file, so
a variable of a subgroup can use a dimension of its parent group; when that dimension's coordinate is in a parent
group, a copy of it is put in front of the group's block as X. Dimensions are matched by the `DIMENSION_LIST`
address, and a variable without that list is matched to a dimension of its own group or of a parent group with the
same length, never to one of another group. A parent group's coordinate is copied in only when it is one-dimensional (a
two-dimensional one, such as a CF station name, is not). The global attributes are followed by each group's attributes as
"/a: title" and, for each group sheet, "Sheet a_deep" = "/a/deep". Groups without a variable of their own or below
them are named in one warning ("groups without variables that can be read: ..."). A group linked from two places is
read once (a link back to an ancestor ends there); a dataset linked twice is a variable of each place, decoded once. A
group whose own variables are all left out (compound ones) has no sheet. A damaged
or huge file gives warnings, never a failure: a subgroup that cannot be read is named with its path and the import
goes on; groups nested deeper than 32 levels or with a path of more than 2,000 characters are not read, and the walk ends
at 100,000 links (groups and datasets, each link counted). The size of the file's own variables has no limit together
(each has the HDF5 reader's, 100,000,000 values). Only copies are limited, to 20,000,000 values in the file: a dataset
linked again counts in full, and a parent's coordinate counts what it is longer than the group's own variables on it; a
copy past that is left out, with one warning (Argos's choices, not measured). A Re-Import of a book with more than one
sheet pairs the root's sheet, which can only be the first, with the file's root sheet whatever its name, since the root's
name is one of its variables, which the file may change; a group's sheet is paired only with a group sheet of the same name (a lost group's sheet stays empty,
and no other sheet is given to it); a book of one sheet is read as before (Argos's choices, not measured).

Measured on 2026-12-12 (T686, `re-workspace/scratch/t685-imports/netcdf4`): Origin 2016 **cannot import NetCDF-4
files**. Its own `netcdf.dll` (4.0.1 over HDF5 1.8.6, called through ctypes) wrote seven files (coordinates, fill
values, every numeric type, char, 2-D and scalar variables, an unlimited dimension, 12 variables, the classic model)
and opens them, but `impNetCDF` returns false on each and leaves an empty book; the classic file next to them imports.
Argos reads all seven, with the values the library reports; so the layout above is Argos's choice, Origin's classic
one.

## Tests

- `crates/io/src/netcdf.rs`: a coordinate and a data variable, records with dimensions, text and a skipped 3-D
  variable, unsigned bytes and fill values, the 64-bit forms with definition order, refused files.
- `crates/cli/tests/it/import_netcdf.rs`: `argos import` of a two-variable file.
- `crates/io/src/netcdf4/tests.rs`: NetCDF-4 files with compact creation-ordered links and with dense links in a
  fractal heap (coordinate, a dimension without a variable, fill values, units and long names), empty groups and 2-D
  variables left out, a broken file; two files written by the netCDF library itself (`tests/fixtures/netcdf4_lib_*.nc`).
  Groups: sheet names, a parent group's coordinate as X, a group that links to itself, 40 groups in each other, the
  limits of links, copied values and path length, large files without copies, a group of only compound variables, and
  Re-Import with a group's only variable unticked. `tests/fixtures/netcdf4_groups.nc` was written by the Python package
  netCDF4 1.7.6; the sheets, labels, attributes and values Argos reads are compared with those the package reads back.
- `crates/core/src/reimport.rs`: the pairs of root and group sheets on Re-Import.

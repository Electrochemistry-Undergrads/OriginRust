# Importing HDF5 files

T665. Origin 2016 has an HDF5 filter (`Filters/HDF5.oif`, X-Function `impHDF5`, `*.h5; *.he5; *.hdf5`, "file version up
to 1.8.2"; its Origin C in `OriginC/OriginLab/HDF5MANAGER.H`, on the HDF5 library). Argos reads HDF5 files through the
ordinary import (`argos import FILE`, File > Import, whose chooser lists `.h5`, `.hdf5` and `.he5`, drag and drop;
`argos_io::hdf5`), recognised by the HDF5 signature at 0 or after a user block (512, 1024 ... bytes). The reading
follows the HDF5 file format specification (no HDF5 library). The layout was measured in Origin 2016 on 2026-12-12
(T686, `impHDF5 fname:=...` on hand-written files, `re-workspace/scratch/t685-imports/hdf5`). Origin's HDF5 library
(1.8.6) needs B-tree nodes written at their full size (2K entries), or it reads past the end of the file and the import
fails; Argos reads both.

## 1. File

- **Superblock** 0 or 1 (sizes of offsets and lengths, base address, the root group's symbol table entry) or 2 and 3
  (the root object header address).
- **Object headers** version 1 and 2 (`OHDR`, whose chunk size counts the messages, the checksum after them), with
  continuation blocks (`OCHK` for version 2); checksums are not checked.
- **Groups**: symbol tables (a version 1 B-tree of `SNOD` nodes and a local heap of names) or link messages (hard
  links; soft and external links are skipped). Groups whose links sit in a fractal heap (dense storage) are refused with
  a warning.
- **Datasets**: dataspace versions 1 and 2 (scalar, simple); datatypes integer (1, 2, 4, 8 bytes, signed or not, either
  byte order), float (4, 8 bytes), enumerations over an integer base (T665), fixed-length and variable-length (global heap) strings; data layout versions 1 to 4:
  compact, contiguous, chunked with a version 1 B-tree (layouts 1 to 3), a single chunk, implicit or non-paged fixed
  array index (layout 4); the deflate, shuffle and Fletcher-32 filters.
- **Attributes** versions 1 to 3 whose value is text or one number.

## 2. Workbook

| | Origin 2016 (measured, T686) | Argos |
|---|---|---|
| Datasets read | all | the same |
| Order | datasets of more dimensions first (3-D before 2-D, a 1 x N dataset counts as 2-D); within each group its own datasets, then its subgroups, in name order | the same |
| Books | a book per dataset, in a project folder named after the file (subfolders per group) | one book, long name the file name, a sheet per dataset named after it (a number added to repeated names; datasets that hold an enumeration are numbered after the others, so a Re-Import keeps each sheet's name: T665, Argos's choice) |
| 1-D | one column, designation X, long name the dataset's name, comment `Member of "/g1/x"` | the same |
| Numeric scalar | an empty column | one row with the value |
| Units | none (`units` and `long_name` attributes are not used) | the `units` attribute |
| 2-D and more, numeric | a matrix (rows the next-to-last dimension, columns the last; a matrix object per index of the leading dimensions) | a column per index of the last dimension ("m 1", "m 2" ...), rows the other dimensions in order |
| Strings | a text column (fixed or variable length); a variable-length scalar string gives nothing | a text column |
| Compound (record) types | a column per member, long name "dataset->member", nested "dataset->parent->member", the first column X | the same (T672, T686) |
| Enum types (h5py booleans, enum members of compound types) | `value:name` text; a value no member has: not measured | the same (T665); a value no member has is the bare number, and a data set that would bring the file's `value:name` texts over 256 MB is left out with a warning (Argos's choices) |
| Reference, array types | paths, text | left out with a warning |

## 3. Not done

- Dense (fractal heap) groups and attributes, extensible-array and version 2 B-tree chunk indexes, paged fixed arrays,
  filters other than deflate, shuffle and Fletcher-32 (szip, n-bit, scale-offset).
- Array and reference datatypes, compound members that are arrays, matrices for 2-D datasets, images (`CLASS="IMAGE"`), NetCDF-4 and MATLAB 7.3 files
  (both are HDF5; the NetCDF and MATLAB importers still refuse them).

## Tests

- `crates/io/src/hdf5/tests.rs`: an "earliest" file (superblock 0, symbol-table groups, contiguous, compact and chunked
  data with shuffle and deflate, fixed strings, a text attribute); a "latest" file (superblock 2, version 2 object
  headers, link messages, a layout 4 single filtered chunk, a variable-length string attribute); a user block, repeated
  names, refusals.
- `crates/io/src/hdf5/tests.rs` (T672): compound datasets of datatype versions 1 and 3, with number, string and
  nested record members.
- `crates/io/src/hdf5/tests.rs` (T686): Origin's dataset order by rank and first-column designation.
- `crates/io/src/hdf5/tests.rs` (T665): enum datasets of datatype versions 1 and 3, an enum member between numbers of a
  compound (the members after it are read), damaged enum types (warnings, no panic).
- `crates/io/src/hdf5/tests.rs` (T665): two datasets of one leaf name, the enum one first, keep their sheet names; damaged
  enum types of a different size, and a member name repeated over many values, give warnings.
- `crates/core/src/reimport.rs` (T665): a Re-Import of the whole file pairs each sheet by name when the file gained a
  sheet before others, so no data goes into another sheet; a fresh sheet goes to one entry only when names repeat;
  a dataset the file lost is emptied and reported, not filled from another one.
- `crates/io/src/hdf5/tests.rs` (T665): the limit of the enum texts holds for the whole file; a Re-Import leaves out the
  unticked columns of their own sheet when an enum dataset comes before it.
- `crates/cli/tests/it/import_hdf5.rs`: `argos import` of an HDF5 file.

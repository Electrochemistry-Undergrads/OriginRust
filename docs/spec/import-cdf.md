# Importing NASA CDF files

T670. Origin 2016 has a CDF filter (X-Function `impCDF`, `*.cdf`, "file version up to 3.0"). Argos reads version 3
CDF files, recognised by their magic number (any extension), through the ordinary import (`argos import FILE`, File >
Import, whose chooser lists `.cdf` among the data files, drag and drop; `argos_io::cdf`). The workbook is the one
Origin 2016 gave two hand-made files (2026-12-08, `tools/origin-ref/run-labtalk-lines.ps1`, `impCDF fname:=...`;
files written from the published CDF Internal Format Description by `crates/io/tests/fixtures/cdf_probe_make.py`, kept as
`crates/io/tests/fixtures/cdf_probe_a.cdf` and `cdf_probe_b.cdf`).

## 1. File

Magic numbers `CDF30001` and `0000FFFF` (uncompressed), then internal records, each with an 8-byte size and a 4-byte
type and big-endian fields: the CDF descriptor (data encoding, single-file flag), the global descriptor (heads of the
rVariable, zVariable and attribute lists, the rVariables' dimensions), one variable descriptor per variable (data type,
element count, last record, record variance, number, name, dimensions, head of its index records), index records
(first and last record of each entry and the offset of a values record or of a further index record) and values
records, attribute descriptors (scope, name) with their entries. Values follow the encoding: little-endian for the
IBM PC, DEC and ARM-little encodings, big-endian for network, Sun, SGi, IBM RS, PPC, HP, NeXT and ARM-big. Types:
8- to 64-bit integers, 4- and 8-byte floats, EPOCH (milliseconds) and TT2000 as numbers, EPOCH16 as picoseconds folded
into seconds, CHAR and UCHAR as text. Records an index does not cover are missing. Compressed files or variables,
multi-file sets and VAX encodings are refused with the reason.

## 2. Workbook (as Origin 2016)

- A new book whose long name is the file's path (Origin: `C:\...\a.cdf`), one sheet named after the **last**
  variable (`count`, `y`).
- One column per variable in file order (rVariables, then zVariables): the variable's name as long name and as
  comment, its `UNITS` entry as units (`s`, `V`); `FIELDNAM` is not used. The first column is X, the others Y; each
  column has its variable's own number of records (`count` 3 rows next to 4).
- A variable with dimensions is one column of its values in stored order: `vec` of 3 values a record over 2 records
  gave 6 rows, 1 to 6 (`cdf_probe_c.cdf`).
- The import notes list the variables with their record counts and types.

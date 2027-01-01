# Importing NASA CDF files

T670. Origin 2016 has a CDF filter (X-Function `impCDF`, `*.cdf`, "file version up to 3.0"). Argos reads version 3
CDF files, recognised by their magic number (any extension), through the ordinary import (`argos import FILE`, File >
Import, whose chooser lists `.cdf` among the data files, drag and drop; `argos_io::cdf`). The workbook is the one
Origin 2016 gave two hand-made files (2026-12-08, `tools/origin-ref/run-labtalk-lines.ps1`, `impCDF fname:=...`;
files written from the published CDF Internal Format Description by `crates/io/tests/fixtures/cdf_probe_make.py`, kept as
`crates/io/tests/fixtures/cdf_probe_a.cdf` and `cdf_probe_b.cdf`).

## 1. File

Magic numbers `CDF30001` and `0000FFFF` (uncompressed) or `CCCC0001` (compressed as a whole), then internal records,
each with an 8-byte size and a 4-byte
type and big-endian fields: the CDF descriptor (data encoding, single-file flag), the global descriptor (heads of the
rVariable, zVariable and attribute lists, the rVariables' dimensions), one variable descriptor per variable (data type,
element count, last record, record variance, number, name, dimensions, head of its index records), index records
(first and last record of each entry and the offset of a values record or of a further index record) and values
records, attribute descriptors (scope, name) with their entries. Values follow the encoding: little-endian for the
IBM PC, DEC and ARM-little encodings, big-endian for network, Sun, SGi, IBM RS, PPC, HP, NeXT and ARM-big. Types:
8- to 64-bit integers, 4- and 8-byte floats, EPOCH (milliseconds) and TT2000 as numbers, EPOCH16 as picoseconds folded
into seconds, CHAR and UCHAR as text. Records an index does not cover are missing.

Compression (T670): a file compressed as a whole (its CCR record after the magic numbers, unpacked first and then read
as the plain file) and variables compressed per block (CVVR records, flag 4 of the variable, its CPR) are read for
GZIP (kind 5; gzip or zlib data) and zero run-length (kind 1: a 0 and a count c stand for c + 1 zeros). Huffman and
adaptive Huffman (kinds 2 and 3) are refused by name. A block that unpacks to other than its announced size, a cut
block, an offset outside the file and an index record met twice (a loop) are refused with the reason, never read past
their bounds. The index is walked and each block is unpacked as it is met. Before a compressed block is unpacked, it is
refused as a damaged index if its records lie outside the variable's, if the variable's blocks up to this one would
hold more than all its records, or if the block was used before; so never more than the variable's own size is
unpacked. These three checks are for compressed blocks only: of an uncompressed index entry, the records outside the
variable are skipped. A compressed file or block that announces more than 400 MB is refused too.

Dimensions: a count below 0 or above 10 (the format's limit), a size that is not positive (for an rVariable: of a
dimension that varies) and a product that overflows are refused as damaged, before that variable's values are read. So
is a variable that brings the file's values to more than 50 million. Uncompressed texts that together are longer than
the file (index entries that share their bytes) are refused as a damaged index.

Multi-file sets and VAX encodings are refused with the reason. A whole file compressed
by cdflib 1.3.17 (GZIP, 300 records of two double columns) reads to the same values as its plain twin, exported by
argos as CSV and compared with cdflib's reading (equal to 15 significant digits). Files with GZIP per variable
(cdflib's default) in both byte orders, with several blocks and sparse records, import to the same CSV as their
uncompressed twins and to the values given to cdflib (the records left out are missing in both). Only zero run-length is
checked solely against the encoder of the tests, because cdflib does not write it.

## 2. Workbook (as Origin 2016)

- A new book whose long name is the file's path (Origin: `C:\...\a.cdf`), one sheet named after the **last**
  variable (`count`, `y`).
- One column per variable in file order (rVariables, then zVariables): the variable's name as long name and as
  comment, its `UNITS` entry as units (`s`, `V`); `FIELDNAM` is not used. The first column is X, the others Y; each
  column has its variable's own number of records (`count` 3 rows next to 4).
- A variable with dimensions is one column of its values in stored order: `vec` of 3 values a record over 2 records
  gave 6 rows, 1 to 6 (`cdf_probe_c.cdf`).
- The import notes list the variables with their record counts and types.

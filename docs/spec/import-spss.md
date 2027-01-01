# Importing SPSS system files

T659. Origin 2016 has an SPSS filter (X-Function `impSPSS`, `*.sav`). Argos reads SPSS system files, recognised by
their header (`$FL2`, or `$FL3` when zlib-compressed, any extension), through the ordinary import (`argos import FILE`,
File > Import, whose chooser lists `.sav` and `.zsav` among the data files, drag and drop; `argos_io::sav`). The workbook is the one Origin 2016 gave three
hand-made files (2026-12-08, `tools/origin-ref/run-labtalk-lines.ps1`, `impSPSS fname:=...`; files written from the
published system-file layout by `re-workspace/scratch/t659/make_sav.py`, local only).

## 1. File

A 176-byte header (`$FL2`, product, layout code 2, whose byte order gives the file's, the case size in 8-byte units,
the compression 0, 1 or 2, the case count, the bias, date, time and a 64-byte file label), dictionary records (2 a
variable: width 0 for numbers or the string's bytes, an optional label, missing values, the name, and one continuation
record per further 8 bytes of a string; 3 and 4 value labels; 6 documents; 7 extensions), the terminator 999, then the
cases. Uncompressed cases are 8-byte units (numbers, or text padded with spaces); compressed cases are blocks of eight
codes: 1 to 251 the number `code - bias`, 253 an 8-byte unit stored after the block, 254 eight spaces, 255 the
system-missing value, 252 the end of the data, 0 nothing. Origin decoded a block exactly this way. A file that ends early keeps its whole cases with a warning (uncompressed and bytecode files only).

zlib-compressed files (`$FL3`, compression 2; `.zsav`, T659) have the same header and dictionary. After the dictionary
come three 8-byte integers in the file's byte order: the zlib header's offset, the trailer's offset and the trailer's
length. The trailer holds the bias, a zero, the block size, the block count and, per block, the plain offset, the file
offset, the plain size and the packed size. Each block inflates to exactly its plain size (else the file is refused as
damaged); the blocks joined are the bytecode stream above. Offsets and sizes outside the file, and more than 50 million
values, are refused, and so are blocks that together are longer than the file (entries naming the same bytes
again). Argos reads the zlib header's offset only to skip it: its contents are not checked (not measured
against Origin). A cut `.zsav` is refused: its trailer is at the end of the file, so the blocks cannot be found
(`the compressed cases are cut short or damaged`). Argos's choice, not measured against Origin.

## 2. Workbook (as Origin 2016)

- A new book with the file's name as long name (`a.sav`; Origin also names the book and gives the path as its
  comments), one sheet named after the file's stem (`a`).
- One column per variable, in order. Its long name is the variable's label (`Time in s`); a variable without a label
  has no long name: Origin shows the SPSS name (`VOLT`) nowhere, and ignores the long-names extension record. The
  import notes list the names.
- The first column is X, the others Y. A string variable is a text column; Origin kept the spaces that pad a value to
  its 8 bytes (`alpha   `), Argos drops trailing spaces.
- The system-missing value is an empty (missing) cell.
- A string longer than 255 bytes is stored as segments: extension record 7, subtype 14, names each long string with its
  true width (`LONGS=00300`). A string of width W takes `ceil(W / 252)` segments, in a row, as SPSS writes them (the
  files of readstat's writer: 300 bytes are a 255 and a 48 segment, 510 bytes a 255, a 255 and a 6 segment). The text
  of a segment is its first 255 bytes (the 256th is padding) or its width; the joined text is cut to W. Argos makes
  one text column of the segments, named by its first segment (`LONGS`), with the first segment's label, and lists
  only the first names in the import notes. If the segments are missing, the variable is read alone with a warning.
  Origin's handling is not measured; the 252 rule and the 255-byte segments come from readstat's output. The book's
  `layout` records `joined` when a string was joined and `variables` when none was. Both have one column for each
  variable, so a file whose string has grown past 255 bytes, or shrunk, re-imports into the same columns. A book
  without a `layout` was saved when each segment was a column: re-importing a file with very long strings into it is
  refused (`import the file again`), other files re-import as before and give it a `layout`.

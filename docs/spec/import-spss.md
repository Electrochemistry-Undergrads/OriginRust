# Importing SPSS system files

T659. Origin 2016 has an SPSS filter (X-Function `impSPSS`, `*.sav`). Argos reads SPSS system files, recognised by
their header (`$FL2`, any extension), through the ordinary import (`argos import FILE`, File > Import, whose chooser
lists `.sav` among the data files, drag and drop; `argos_io::sav`). The workbook is the one Origin 2016 gave three
hand-made files (2026-12-08, `tools/origin-ref/run-labtalk-lines.ps1`, `impSPSS fname:=...`; files written from the
published system-file layout by `re-workspace/scratch/t659/make_sav.py`, local only).

## 1. File

A 176-byte header (`$FL2`, product, layout code 2, whose byte order gives the file's, the case size in 8-byte units,
the compression 0 or 1, the case count, the bias, date, time and a 64-byte file label), dictionary records (2 a
variable: width 0 for numbers or the string's bytes, an optional label, missing values, the name, and one continuation
record per further 8 bytes of a string; 3 and 4 value labels; 6 documents; 7 extensions), the terminator 999, then the
cases. Uncompressed cases are 8-byte units (numbers, or text padded with spaces); compressed cases are blocks of eight
codes: 1 to 251 the number `code - bias`, 253 an 8-byte unit stored after the block, 254 eight spaces, 255 the
system-missing value, 252 the end of the data, 0 nothing. Origin decoded a block exactly this way. zlib-compressed
files (`$FL3`) are refused; a file that ends early keeps its whole cases with a warning.

## 2. Workbook (as Origin 2016)

- A new book with the file's name as long name (`a.sav`; Origin also names the book and gives the path as its
  comments), one sheet named after the file's stem (`a`).
- One column per variable, in order. Its long name is the variable's label (`Time in s`); a variable without a label
  has no long name: Origin shows the SPSS name (`VOLT`) nowhere, and ignores the long-names extension record. The
  import notes list the names.
- The first column is X, the others Y. A string variable is a text column; Origin kept the spaces that pad a value to
  its 8 bytes (`alpha   `), Argos drops trailing spaces.
- The system-missing value is an empty (missing) cell.

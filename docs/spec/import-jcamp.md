# Importing JCAMP-DX spectra

T646. Origin 2016 has a JCAMP filter (`Filters/JCAMP.oif`, X-Function `impJCAMP`, file types
`*.dx;*.dx1;*.jdx;*.jcm`). Argos reads the same files, recognised by a first record `##TITLE=` followed by a
`##JCAMP-DX=` record (any extension), through the ordinary import (`argos import FILE`, File > Import, whose chooser
lists `.jdx`, `.dx` and `.jcm` among the data files, drag and drop; `argos_io::jcamp`). The reading follows the
public JCAMP-DX standard; the layout is the one Origin 2016 gave three hand-made files (2026-12-04, hidden Origin
through `tools/origin-ref/run-labtalk-lines.ps1`, `newbook; impJCAMP fname:=...`).

## 1. Records

A file is a list of labelled records `##LABEL=value`; the lines after a record that do not start with `##` belong to
it (data lines, or more text). Text after `$$` is a comment. Labels compare without case, spaces, `-`, `/` or `_`.
A block runs from `##TITLE=` to `##END=`; a compound file (`##BLOCKS=`) nests data blocks in a link block. A file
that ends inside a block is read with a warning.

## 2. Data

- `##XYDATA=(X++(Y..Y))` (any letter in place of Y): each line holds an X and then Y values at equal X steps, plain
  (AFFN: numbers separated by spaces, commas or their own sign, `?` for a missing value, exponents as `1.5E+03`) or
  compressed (ASDF):
  - SQZ: `@` is 0, `A`-`I` are 1-9 and `a`-`i` are -1 to -9 as the sign and first digit of a value;
  - DIF: `%` is 0, `J`-`R` 1-9 and `j`-`r` -1 to -9 as the start of a difference from the value before;
  - DUP: `S`-`Z` are 1-8 and `s` 9 as the start of a count of how many times the value (or the difference) before
    occurs.

  After a line that ends in DIF form, the next line starts with the last Y again (the Y check): it is compared and
  dropped, with a warning when it differs. X runs evenly from `##FIRSTX=` to `##LASTX=` over the values read (both
  already in X units); without them, each line's X times `##XFACTOR=` starts that line and the points inside step by
  `##DELTAX=` or by the step to the next line. Y values are multiplied by `##YFACTOR=`. A count that differs from
  `##NPOINTS=` gives a warning.
- `##XYPOINTS=(XY..XY)` and `##PEAK TABLE=(XY..XY)` (or `(XYW..XYW)`, `(XYM..XYM)`): groups of plain numbers
  separated by commas, semicolons or spaces; X times `##XFACTOR=`, Y times `##YFACTOR=`. Origin 2016 refuses a peak
  table (`impJCAMP` fails on one); Argos reads it, the third value in a column named Width or Multiplicity.
- `##NTUPLES=` blocks (multi-dimensional NMR and MS data; T646): each `##PAGE=` with its `##DATA TABLE=` is read.
  The table is `(X++(Y..Y))` with the ASDF forms above, or `(XY..XY)` (peaks, MS scans). The names of the variables
  come from `##SYMBOL=` (the table's letters are looked up there, ignoring case), `##VAR_NAME=`, `##UNITS=`,
  `##FACTOR=` (multiplies the page's values; a factor of 0 or a non-number gives a warning and 1), `##FIRST=`,
  `##LAST=` (the X range of an `(X++...)` table; without them the lines' X values are used) and `##VAR_DIM=` (the
  number of points or pairs, its entry for the X variable: another number in the data gives a warning). A list after a
  `##PAGE=` and before its table holds for that page only. A page whose X values equal those of the page before adds
  only its Y column (the real and imaginary parts of an FID). A page with an unknown form or symbol, or a value that is
  not a number, is skipped with a warning naming the block and the page; a block with no table warns.
  Limits: 10 000 pages and 50 million points for all the NTUPLES blocks of the file (the page that would pass one, and
  all pages after it, also those of later blocks, are not read, with a warning), and 1000 entries in a list and 1000
  characters in an entry or a `##PAGE=` value (the rest is cut off with a warning).
  The NTUPLES columns are added after the columns of the file's other blocks, so a book read before the block was
  understood keeps its columns in place on Re-Import. A book records whether each column is an X or a Y, where an
  NTUPLES block starts and which pages were skipped. Re-Import refuses, with a message, a file that no longer has the
  same up to the book's last column (a page's X values changed, a page or a block is gone, or a page is skipped that
  was not, or the reverse; a page skipped after the last column moves none and does not count), as it refuses an EDF
  book with other gaps (`reimport.rs`, `same_columns`); what a file has beyond the book's last column is not read. A
  book saved before this was recorded is read as before. Not measured in Origin; the columns, the limits and the refusal
  are Argos's own.

## 3. Workbook (as Origin 2016)

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Sheets | one, named after the file without its extension | the same (31 characters at most) |
| Columns | X and Y for each data block, side by side (a two-block file gave X Y X Y) | the same; the columns of the NTUPLES blocks come after those of the other blocks, one X and one Y per page, or only a Y when the page's X values equal the page before (not measured, see section 2) |
| Units | `##XUNITS=` on X, `##YUNITS=` on Y | the same; an NTUPLES page's X and Y columns take the `##UNITS=` entry of their symbol (not measured) |
| Long names, comments | none | none, but a peak table's third column is named Width or Multiplicity, and an NTUPLES page's X and Y columns take the `##VAR_NAME=` entry of their symbol as long name and its Y column the `##PAGE=` value as comment (not measured) |
| Values | the compressed test file (SQZ, DIF with Y checks, `##YFACTOR= 0.5`) gave X 1..6, Y 0, 0.5 ... 2.5 | the same |
| Book | long name the file name | the same |

The text records of every block (`TITLE`, `DATA TYPE`, `ORIGIN`, `OWNER` ...) come back as the import's header
facts.

## 4. Not done

- `##DATA TABLE=` tables of other forms than `(X++(Y..Y))` and `(XY..XY)`, which are skipped with a warning.
- `##DATA TABLE=` in compound NMR files outside an `##NTUPLES=` block.
- Origin's import options (partial import, skipping points).

## Tests

- `crates/io/src/jcamp.rs`: plain data with factors and units, the ASDF forms and the Y check, X from the lines,
  peak tables and XYPOINTS, a compound file, NTUPLES pages (FID with real and imaginary pages, MS scans, page-level
  lists, an unknown symbol, damaged blocks that warn and do not panic, the limits, the column order),
  Re-Import of files whose pages changed, files that cannot be read.
- `crates/cli/tests/it/import_jcamp.rs`: `argos import` of the compressed file Origin was given, with Origin's values.

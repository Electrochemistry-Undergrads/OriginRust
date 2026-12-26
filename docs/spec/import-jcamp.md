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
- `##NTUPLES=` blocks (multi-dimensional NMR and MS data) are not read; the import says so.

## 3. Workbook (as Origin 2016)

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Sheets | one, named after the file without its extension | the same (31 characters at most) |
| Columns | X and Y for each data block, side by side (a two-block file gave X Y X Y) | the same |
| Units | `##XUNITS=` on X, `##YUNITS=` on Y | the same |
| Long names, comments | none | none (a peak table's third column is named Width or Multiplicity) |
| Values | the compressed test file (SQZ, DIF with Y checks, `##YFACTOR= 0.5`) gave X 1..6, Y 0, 0.5 ... 2.5 | the same |
| Book | long name the file name | the same |

The text records of every block (`TITLE`, `DATA TYPE`, `ORIGIN`, `OWNER` ...) come back as the import's header
facts.

## 4. Not done

- `##NTUPLES=` data, and `##DATA TABLE=` in compound NMR files.
- Origin's import options (partial import, skipping points).

## Tests

- `crates/io/src/jcamp.rs`: plain data with factors and units, the ASDF forms and the Y check, X from the lines,
  peak tables and XYPOINTS, a compound file, files that cannot be read.
- `crates/cli/tests/it/import_jcamp.rs`: `argos import` of the compressed file Origin was given, with Origin's values.

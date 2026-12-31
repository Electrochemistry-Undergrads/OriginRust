# Importing SAS data sets

T669. Origin 2016 has a SAS filter (`Filters/SAS.oif`, X-Function `impSAS`, `*.sas7bdat`; its reader is the Origin C
file `OriginC/OriginLab/ImportFiles_SAS.cpp`). Argos reads SAS data sets through the ordinary import (`argos import
FILE`, File > Import, whose chooser lists `.sas7bdat`, drag and drop; `argos_io::sas`), recognised by "SAS FILE" at
byte 84. SAS publishes no description of the format; Origin's reader, with the community description of sas7bdat for
what it skips, is the description followed here. Measured in Origin 2016 on 2026-12-12 (T686, `impSAS fname:=...`
on 26 hand-written data sets, `re-workspace/scratch/t685-imports/sas`): every value Argos reads equals Origin's except
where the table below says otherwise.

## 1. File

- **Header**: "SAS FILE" at 84; byte 32 = 0x33 marks a 64-bit file (8-byte words, page count of 8 bytes); byte 35 =
  0x33 shifts the next fields by 4; byte 37 is 1 for little-endian (0 big-endian, which Origin refuses and Argos reads).
  The header length, page size and page count follow at 196, 200 and 204 (after the shift).
- **Pages**: after the header, each the page size. The page type sits at 32 (64-bit) or 16: 0 meta, 256 data, 512 and
  640 mix; then the data row count (+2) and the subheader count (+4), then a pointer table (offset, length, compression
  and type; 24 or 12 bytes each). A pointer with compression 4 is a row of a compressed data set, and so is one with
  compression 0 and type 1 whose first bytes are neither one of the signatures below nor FEFFFFFF (column list) or
  00FCFFFF (subheader counts), both of which are ignored. In little-endian 64-bit files that test takes all 8 bytes of
  the signature (then 00000000 after F7F7F7F7 and F6F6F6F6, FFFFFFFF after the others), so a plain row that starts with
  the number 0.9999999999999999 is a row; in 32-bit files the two cannot be told apart, and such a row is missing with a
  warning about the row count. Compression 1 is a truncated subheader, skipped. A row shorter than the row length is
  unpacked to it by RLE (text "SASYZCRL") or RDC ("SASYZCR2"). A row that does not unpack to exactly that length, or input left over after a full row, is an error;
  so are columns that are together wider than the row. Against damaged files the import is refused when the packed rows
  unpack to more than 2056 times the file's size (the most RLE can give), or when their cells (8 bytes for each column,
  and for each text that is not blank its characters without the padding and 80 bytes more, about what it takes in
  memory) take more than 1024 times the file's size up to 2 GiB, or 64 times where that is more. A page of a compressed
  file that holds packed rows gives no raw rows, whatever its kind and counts say; if rows are then missing, the warning
  about the row count says so. (No real file with both on a page is known: in those of section 4 the packed rows are on
  meta pages.)
- **Subheaders**, told apart by their first word. Big-endian files hold its bytes the other way round: FFFFFFFD for
  FDFFFFFF, FFFFFBFE for FEFBFFFF and so on, after FFFFFFFF in 64-bit files, where F7F7F7F7 and F6F6F6F6 come first and
  FFFFFBFE follows. As the first 4 bytes of little-endian files: F7F7F7F7 row size (row length at 5, total rows at 6 and
  rows on a mix page at 15 words); F6F6F6F6 column size (column count at 1 word); FDFFFFFF column text; FFFFFFFF column
  names (from 16 or 12: subheader index, offset after the signature and length, 8 bytes each); FCFFFFFF column
  attributes (from 16 or 12 bytes in: data offset, width, type at 14 or 10: 1 number, 2 text); FEFBFFFF format and label
  (text references at 46 and 52, or 34 and 40), one per column in order.
- **Rows** follow the pointer table on data pages and the subheaders, aligned to 8, on mix pages (as many as the row
  size subheader says a mix page holds, never beyond the total). A number narrower than 8 bytes holds the high bytes of
  a little-endian double; text is padded with spaces.

## 2. Workbook

| | Origin 2016 (measured, T686) | Argos |
|---|---|---|
| Book, sheet | book and sheet named after the file (stem), book long name the file name, comment the path | sheet named after the file, book long name the file name |
| Columns | one per SAS column, Text & Numeric, the first X; long name the column name (padding trimmed), comment its label (padding kept) | the same (label padding trimmed) |
| Text cells | the raw bytes, padding kept ("alpha   ") | trailing spaces trimmed; a text of digits stays text, as in Origin |
| DATE, MMDDYY, DDMMYY, YYMMDD, IS8601DA, WEEKDATE | date: days + 2436934 (1960-01-01) | the same |
| HHMM, TIME | time: seconds as a fraction of a day, cut to whole seconds toward 0 (3661.9 s gives 3661 s) | the same, fractions of a second kept |
| DATETIME | date and time: seconds / 86400 + 2436934 (whole seconds) | the same, fractions kept |
| Missing values | empty in plain numbers; in DATE, TIME and DATETIME columns the missing value turned into the 32-bit integer minimum (-2147483648 s: -24855.13 days, 1891-12-13) | empty cells |
| Format names | only exact upper-case names ("DATE " or "time" leave plain numbers) | upper-cased and trimmed |
| Big-endian files, fewer format/label entries than columns | the import fails (an empty book) | read |
| Compressed (RLE, RDC) | the compression mark ignored: compressed rows are not read (named, empty columns), rows on plain data pages are | read: RLE and RDC rows unpacked (T669); a damaged row, or one with input left over, is an error naming it |
| Mix page rows | always the mix page's capacity, so a short last page repeats rows | never past the total row count |

## 3. Not done

- Deleted-row bitmaps, encodings other than Latin-1 (text is read byte for byte).
- A real file with a page that holds both packed and raw rows, and the RLE and RDC commands that section 4 names as not
  met, are only tested with hand-made data.
- Origin's import options (partial import).

## 4. Checked against real files

On 2026-12-31 every value Argos reads was compared with what pandas 3.1.2 reads from the same file, numbers exactly
(dates after the change of origin; every missing value as missing) and texts without their padding, and the column
names. No difference in 23 real files (33,429 values). They are the test data of the source archives of pandas 0.18.1
(19 files), odo 0.5.0 (1) and sas7bdat_converter 4.0.1 (3) on PyPI; none is in this repository.

- Compressed: 10 of them (all from pandas), each of 10 rows and 100 columns (75 of numbers, two of these dates, and 25
  of text), 10,000 values together. RLE: `test2` and `test5` (32-bit little-endian), `test9` (64-bit little-endian),
  `test12` (32-bit big-endian), `test15` (64-bit big-endian). RDC: `test3` and `test6`, `test8`, `test11`, `test14` in
  the same order. All their rows are packed (pointer compression 4) and on one meta page.
- Commands met in these rows: RLE 6, 8, 9, 10, 12, 13, 14 and 15 (not 0, 1, 2, 4, 5, 7 and 11); RDC literals and
  commands 0 to 9, 14 and 15 (not 10 to 13, which are read as 3 to 9 are).
- Real big-endian files were refused before this check (their signatures were read the wrong way round).
- Not checked against a real file: compressed files with rows on more than one page, rows kept plain in a compressed
  file, deleted rows, TIME and DATETIME formats in a compressed file.

## Tests

- `crates/io/src/sas/tests.rs`: a 64-bit data set with a meta page and a data page, a 32-bit one on a mix page (numbers
  of 8 and 4 bytes, text, DATE and TIME formats, a label), refusals of a non-SAS file; RLE and RDC files whose rows are
  packed (round trip, through the unpackers' commands and damaged input); a column list subheader among packed rows is
  not a row; a plain row that starts like a signature is one; big-endian files, plain and packed; hostile files (rows of
  text, short texts or blanks that share their packed bytes, overlapping columns) are refused, and wide blank rows of
  more than 1024 times the file's size are read; a data or mix page with packed rows gives no raw rows.
- `crates/cli/tests/it/import_sas.rs`: `argos import` of a data set.

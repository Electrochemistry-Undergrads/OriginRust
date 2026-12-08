# Importing SAS data sets

T669. Origin 2016 has a SAS filter (`Filters/SAS.oif`, X-Function `impSAS`, `*.sas7bdat`; its reader is the Origin C
file `OriginC/OriginLab/ImportFiles_SAS.cpp`). Sheaf reads SAS data sets through the ordinary import (`sheaf import
FILE`, File > Import, whose chooser lists `.sas7bdat`, drag and drop; `sheaf_io::sas`), recognised by "SAS FILE" at
byte 84. SAS publishes no description of the format; Origin's reader, with the community description of sas7bdat for
what it skips, is the description followed here. **Not measured**: no SAS here to write data sets, and a hung Origin
blocked probes on 2026-12-08.

## 1. File

- **Header**: "SAS FILE" at 84; byte 32 = 0x33 marks a 64-bit file (8-byte words, page count of 8 bytes); byte 35 =
  0x33 shifts the next fields by 4; byte 37 is 1 for little-endian (0 big-endian, which Origin refuses and Sheaf reads).
  The header length, page size and page count follow at 196, 200 and 204 (after the shift).
- **Pages**: after the header, each the page size. The page type sits at 32 (64-bit) or 16: 0 meta, 256 data, 512 and
  640 mix; then the data row count (+2) and the subheader count (+4), then a pointer table (offset, length, compression
  and type; 24 or 12 bytes each).
- **Subheaders**, told apart by their first 4 bytes: F7F7F7F7 row size (row length at 5, total rows at 6 and rows on a
  mix page at 15 words); F6F6F6F6 column size (column count at 1 word); FDFFFFFF column text; FFFFFFFF column names
  (from 16 or 12: subheader index, offset after the signature and length, 8 bytes each); FCFFFFFF column attributes
  (from 16 or 12 bytes in: data offset, width, type at 14 or 10: 1 number, 2 text); FEFBFFFF format and label (text
  references at 46 and 52, or 34 and 40), one per column in order.
- **Rows** follow the pointer table on data pages and the subheaders, aligned to 8, on mix pages (as many as the row
  size subheader says a mix page holds, never beyond the total). A number narrower than 8 bytes holds the high bytes of
  a little-endian double; text is padded with spaces.

## 2. Workbook

| | Origin 2016 (from its source) | Sheaf |
|---|---|---|
| Book, sheet | renamed after the file (the filter's rename options), comment with the path | sheet named after the file, book long name the file name |
| Columns | one per SAS column, Text & Numeric; long name the column name, comment its label | the same |
| Text cells | the raw bytes, padding kept | trailing spaces trimmed |
| DATE, MMDDYY, DDMMYY, YYMMDD, IS8601DA, WEEKDATE | date: days + 2436934 (1960-01-01) | the same |
| HHMM, TIME | time: seconds as a fraction of a day (whole seconds) | the same, fractions of a second kept |
| DATETIME | date and time: seconds / 86400 + 2436934 (whole seconds) | the same, fractions kept |
| Missing values | SAS's NaN patterns stored as is | empty cells |
| Compressed (RLE, RDC) | columns named but empty | refused with that reason |
| Mix page rows | always the mix page's capacity, so a short last page repeats rows | never past the total row count |

## 3. Not done

- Compressed data sets, deleted-row bitmaps, encodings other than Latin-1 (text is read byte for byte).
- Origin's import options (partial import).

## Tests

- `crates/io/src/sas/tests.rs`: a 64-bit data set with a meta page and a data page, a 32-bit one on a mix page (numbers
  of 8 and 4 bytes, text, DATE and TIME formats, a label), refusals including a compressed set.
- `crates/cli/tests/import_sas.rs`: `sheaf import` of a data set.

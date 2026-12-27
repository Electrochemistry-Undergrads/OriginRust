# Importing KaleidaGraph data files

T661. Origin 2016 has a KaleidaGraph filter (`Filters/KaleidaGraph.oif`, X-Function `impKG`, `*.qda`, designations
XY; its reader is the Origin C file `OriginC/OriginLab/kgraph.C`, shipped as source). Argos reads KaleidaGraph data
files through the ordinary import (`argos import FILE`, File > Import, whose chooser lists `.qda` and `.qpc`, drag and
drop; `argos_io::kgraph`), tried on those extensions (the file has no signature). The workbook is the one Origin 2016
gave hand-made files (2026-12-08, hidden Origin through `tools/origin-ref/run-labtalk-lines.ps1`,
`impKG fname:=...`; the files and probe scripts are in `re-workspace/scratch/t661`, not committed).

## 1. File

Big-endian throughout.

- **Header**: the version (int16 at 0) and the number of columns (int16 at 2; 1 to 1000).
- **Columns at 512**: the row count of each column (int32 for versions above 8, else int16), then each column's
  type (int16: 0 float, 1 text, 2 date, 3 double, 4 long), then 40 bytes per column (skipped).
- **Each column in turn**: the values (float32, float64 or int32; text as 6 bytes per row, then a 51-byte cell per
  row, 21-byte before version 12; dates as float32 days from 1899-12-30 before version 8, else float64 seconds from
  1904-01-01), a 2-byte mask per row except for text, 8 format bytes (bit 2 of the last marks a time) and the
  128-byte column name.

Origin refuses files under 1000 bytes; Argos reads any file whose columns are complete.

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Book | named after the file (a), long name the file name (a.qpc) | long name the file name |
| Sheet | one, named after the file | the same |
| Columns | one per KaleidaGraph column, short names A, B ...; A is X and the rest Y | the same |
| Long names | the column names (Time, Value, Count, Label, When) | the same |
| Numbers | float, double and long as stored (1.5, 2.5, -3; 10.25; 7, -8, 9) | the same |
| Text | a text column (alpha, beta, gamma) | the same |
| Dates | day numbers: seconds / 86400 + 2416480 (version 12: 2416480, 2416846.5) or days + 2415018 (version 5: 2415018, 2415019.25), shown as long dates ("Friday, January 1, 1904") | the same |
| Time bit | a time format only (00:00:00.00, 06:00:00.00) | date and time |
| Units, comments | none | the same |

## 3. Not done

- The mask, column widths and number formats of the format bytes; KaleidaGraph plot files.
- Origin's import options.

## Tests

- `crates/io/src/kgraph.rs`: a version 12 file as Origin laid it out, a version 5 file with 2-byte counts, float
  days and the time bit, refusals.
- `crates/cli/tests/it/import_kgraph.rs`: `argos import` of a `.qda` file.

# Importing Ivium potentiostat files

T741. Origin 2026 has an Ivium connector. Its workbook layout is not documented, so this reader is Argos's own and not
measured in Origin. The file layout is known from the behaviour of published open-source readers and one public
impedance sample. Time-domain files have not been tried with a real file; the tests use files written to the layout
below. Argos reads Ivium native files (`.idf`, `.ids`, in any letter case) that have a `primary_data` line, through the
ordinary import (`argos import FILE`, File > Import, drag and drop; `argos_io::ivium`). Other `.idf` files are read as
before.

## 1. Layout read

- **Text**: Latin-1, LF or CRLF, with NUL bytes in places. Control characters other than tab are dropped and lines are
  trimmed.
- **Keys**: `Key=value` lines (`starttime`, `Method`, `Technique`, `Title` and others). Each data set keeps the latest
  value of each key seen since the data set before it, so a set with no `Title` does not take the earlier one.
- **Data set**: a line `primary_data`, then the column count, the row count N and N rows of numbers separated by spaces
  or tabs. An `.ids` file may hold several.
- **Columns**: with a `Method` that starts with `impedance`, Z', Z'' (as stored, negative for a capacitive response)
  and frequency. With any other method, time (s), current (A) and potential (V).

## 2. What it makes

One workbook (long name: the file name) with a sheet per data set, named by its `Title` (else the file's name without
extension, else "Data n"). A name has at most 31 characters, brackets and parentheses become `_`, and repeated names
get `_2`, `_3`.

| Method | A (X) | B (Y) | C (Y) |
| --- | --- | --- | --- |
| impedance | Z' (ohm) | Z'' (ohm) | Frequency (Hz) |
| voltammetry or sweep | Potential (V) | Current (A) | Time (s) |
| any other | Time (s) | Current (A) | Potential (V) |

No columns are computed (no -Z''). The import summary gives the first set's method, technique, title and start time,
and the number of data sets if there are several.

A set with a column count other than 3 gets columns "Column 1", "Column 2" and so on (the first X), with a warning. A
set with fewer rows than it says keeps what is there, with a warning. A bad cell is a missing value, with one warning
per set. A set with no rows is skipped with a warning; a file with no rows at all is refused. At most 50 million rows
of a set are read.

## 3. Not read

The `osc_data` blocks (raw oscillation data; the import warns), the other keys, and writing Ivium files.

## 4. Tests

- `crates/io/src/ivium.rs`: impedance with NUL bytes; voltammetry with CRLF and the column order of other methods; two
  sets with one title; short sets and bad rows; large row counts, empty sets and other column counts; `osc_data`.
- `crates/cli/tests/it/import_ivium.rs`: `argos import` of an `.ids` saved and loaded back; an `.idf` without data sets.

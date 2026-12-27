# Importing imc FAMOS files

T660. Origin 2016 has a Famos filter (`Filters/Famos.oif`, X-Function `impFamos`, `*.dat; *.raw`; its reader is the
Origin C file `OriginC/OriginLab/famosFile.c`, shipped as source). Argos reads FAMOS files through the ordinary import
(`argos import FILE`, File > Import, whose chooser lists `.dat` and `.raw`, drag and drop; `argos_io::famos`),
recognised by their first key `|CF,`. The workbook is the one Origin 2016 gave hand-made files (2026-12-08, hidden
Origin through `tools/origin-ref/run-labtalk-lines.ps1`, `impFamos fname:=...`; the files and probe scripts are in
`re-workspace/scratch/t660`, not committed).

## 1. File

A run of keys `|XX,version,length,parameters;`, `length` counting the parameter bytes; numbers are text and a text
parameter is its length, a comma and the characters. `CF` must be version 2 or later.

| Key | Parameters used |
|---|---|
| `CG` | starts a group: number of components, field type (1 real; 2 and 3 XY, component 2 the X; 4 real and imaginary; 5 magnitude and phase; 6 magnitude in dB and phase) |
| `CD` | dx, the X unit and (version 2) x0 and the pretrigger switch; the group's before its first `CC`, else the component's |
| `CC` | starts a component (its index) |
| `CP` | buffer reference, bytes per value, number format (1 uint8, 2 int8, 3 uint16, 4 int16, 5 uint32, 6 int32, 7 float32, 0 and 8 float64, 11 2-byte digital, 13 uint48), significant bits, offset and interval bytes (every bytes + interval bytes from offset) |
| `Cb` | per buffer: reference, `CS` index, offset in the `CS`, length, offset of the first sample, filled bytes (a ring buffer when more than the room after the first sample), x0 |
| `CR` | transformation (1 = raw * factor + offset), factor, offset, unit |
| `CN` | name, comment |
| `CS` | the raw data (little-endian) after its index |
| `CZ` | a segment length above 0 makes the group a matrix |

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Book | named after the file (a), long name the file name (a.dat) | long name the file name |
| Sheet | one, Sheet1 (the filter does not rename it); every group in it | the same |
| Columns | per group its X component first, then the others in file order; short names A, B ... | the same |
| Labels | long name the `CN` name ("Ch1"), comment the `CN` comment ("first channel"), units the `CR` unit ("V") | the same |
| Complex groups | " - real part", " - imaginary part", " - magnitude", " - phase", " - magnitude in dB" after the name; the second part takes the first's `CN` | the same |
| Values | int16 10, -20, 300, 4 with factor 0.5 and offset 1 gave 6, -9, 151, 3; float32 and float64 as stored; uint8 255 | the same |
| Implicit X | the group's columns get a sampling interval: dx and unit from `CD` (0.001 s; 0.5 min), x0 from `CD` version 2 (0.25) or the buffer (`CD` version 1: 5) | the same |
| XY group | an X column ("Way", mm) before the Y ("Force", N), no sampling interval | the same |
| One channel | the default book's empty column B stays (2 columns) | no empty column |
| Unknown key | the import fails | skipped |
| Significant bits | masked without sign extension | masked and sign-extended for signed formats |
| Matrix group | a matrix book | left out with a warning |

Origin also writes the file name and the `NT` date into a "ColumnInfo" tree of each column; Argos's import fact is
the list of channels.

## 3. Not done

- Matrices (`CZ` segments), the `NT` start time, text and event keys (`CT`, `CI`, `NE`), data in separate files and
  the imc record and ASCII time number formats.
- Origin's import options.

## Tests

- `crates/io/src/famos.rs`: a scaled int16 channel as Origin laid it out, a float channel and an XY group, x0 from the
  buffer, complex parts, significant bits and an unknown key, refusals.
- `crates/cli/tests/it/import_famos.rs`: `argos import` of a FAMOS file.

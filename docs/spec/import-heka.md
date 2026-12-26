# Importing HEKA PatchMaster files

T664. Origin 2016 has a HEKA filter (`Filters/HEKA.oif`, X-Function `impHEKA`, `*.dat`; its Origin C in
`OriginC/OriginLab/hekaFile.cpp`, with the parsing in native code). Argos reads PatchMaster bundle files (`DAT2`, pulse
tree version 9) through the ordinary import (`argos import FILE`, File > Import, drag and drop; `argos_io::heka`),
recognised by their first bytes. The workbook follows what Origin 2016 gave a hand-made bundle (2026-12-08, hidden
Origin through `tools/origin-ref/run-labtalk-lines.ps1`, `impHEKA fname:=...`; files and probe scripts in
`re-workspace/scratch/t664`, not committed).

## 1. File

- **Bundle header** (256 bytes): `DAT2`; byte 52 is 1 for little-endian (0 big-endian); at 64 twelve 16-byte items
  (start, length, extension such as `.pul`, `.pgf`, `.dat`).
- **Pulse tree** (the `.pul` item): `eerT` (`Tree` when byte-swapped), the number of levels (5) and each level's record
  size, then the records depth first, each followed by its number of children (int32). Root: version (9) at 0.
  Group: label at 4. Series: label at 4. Sweep. Trace: label 4, data offset 40 (from the file start), points 44, data
  kind 64 (bit 0: little-endian samples), data format 70 (0 int16, 1 int32, 2 float32, 3 float64), scaler 72, zero 88,
  Y unit 96, X interval 104, X start 112, X unit 120.

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Books | by default a project folder named after the file with a book per group, long name "1_Exp1"; "single book" mode: one book, a sheet per group | one book, long name the file name |
| Sheets | a sheet per series, "1_IV", "2_Ramp" (series number in its group and label) | the same; with several groups "<group>_<series>_<label>" |
| Columns | a column per trace of each sweep in turn; long name the series label then "IV_2", "IV_3", "IV_4" (by column); units the trace's Y unit; comment the trace label (Imon, Vmon) | the same |
| Values | raw × scaler − zero (100 × 0.001 = 0.1; 5 × 0.5 − 1 = 1.5) | the same |
| X | each column's sampling interval: the trace's X start and interval (0.01, 0.002) | the same, with its X unit |
| Data format | every trace read as int16 | int16, int32, float32 or float64 as the trace says |
| One trace | the default book's empty column B stays | no empty column |

## 3. Not done

- Pulse trees of other versions (Pulse v8), bundles that keep the tree in separate `.pul` files (`DAT1`), the
  stimulus tree (`.pgf`), leak traces and Origin's options (series choice, X column, leak handling).

## Tests

- `crates/io/src/heka/tests.rs`: series laid out as Origin's a.dat, several groups with float32 and big-endian int32
  traces and a byte-swapped tree, refusals.
- `crates/cli/tests/it/import_heka.rs`: `argos import` of a bundle.

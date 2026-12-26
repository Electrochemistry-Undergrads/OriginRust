# Importing Igor Pro waves and experiments

T652. Origin 2016 has an IgorPro filter (`Filters/Igorpro.oif`, X-Function `impIgorPro`, `*.pxp;*.ibw`). Argos reads
Igor binary waves (`.ibw`, `.bwav`) and packed experiments (`.pxp`) through the ordinary import (`argos import FILE`,
File > Import, whose chooser lists `.ibw` and `.pxp` among the data files, drag and drop; `argos_io::igor`), tried on
those extensions (the first bytes alone are too weak to recognise them). The reading follows WaveMetrics' public
binary-wave layout; the workbook is the one Origin 2016 gave hand-made files (2026-12-04, hidden Origin through
`tools/origin-ref/run-labtalk-lines.ps1`, `impIgorPro fname:=...`).

## 1. File

- **Binary wave**: the version in the first two bytes (1, 2, 3 or 5; read either way round, which gives the byte
  order), a bin header (8, 16, 20 or 64 bytes), a wave header and the data.
  - Versions 1-3: a 110-byte wave header with the type at 0, the name at 6 (20 bytes), the point count at 42, the
    X step at 48 and start at 56 (doubles); the data follows it. Origin read a hand-made version 2 wave this way
    (3.5, -1, named old, start 100, step 2).
  - Version 5: a 320-byte wave header with the point count at 12, type at 16, name at 28 (32 bytes), the four
    dimension sizes at 68, steps at 84 and starts at 116; the data follows it.
  - Types: 2 float, 4 double, 8, 0x10, 0x20 and 0x80 integers of 1, 2, 4 and 8 bytes, 0x40 added for unsigned,
    1 added for complex, 0 text.
- **Packed experiment**: records of a type (2 bytes; 0x8000 marks a superseded record), a version (2 bytes) and a
  length (4 bytes), then the record; a type-3 record holds a binary wave. Other records (history, procedures,
  variables, data folders) are skipped, and waves in data folders are read as if at the top.

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Book | a new book with the default name and no long name | the same |
| Sheet | one, named Sheet1 | the same |
| Waves | a Y column per one-dimensional wave, named after the wave (a packed experiment of volts and counts gave two columns) | the same |
| Values | as stored (int16 7, -7, 300; uint8 1, 200, 255; big-endian int32 70000, -3) | the same |
| X | the wave's scaling as a sampling interval (start 10, step 0.5) | the same |
| Units, comments | none (the wave's units are not used) | the same |
| 2-D wave | a matrix book named after the wave | left out with a warning (a matrix would follow Origin) |

The import's header fact is the list of waves read.

## 3. Not done

- Waves of several dimensions (Origin's matrices), text and complex waves, wave notes and units.
- Origin's import options.

## Tests

- `crates/io/src/igor.rs`: a wave as Origin read it, integer types and big-endian, a version 2 wave, a packed
  experiment with a 2-D wave left out, waves that are not read.
- `crates/cli/tests/it/import_igor.rs`: `argos import` of a version 5 wave.

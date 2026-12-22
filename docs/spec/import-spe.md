# Importing Princeton Instruments SPE files

T654. Origin 2016 has a Princeton Instruments SPE filter (X-Function `impSPE`, `*.spe`). Argos reads `.spe` files
through the ordinary import (`argos import FILE`, File > Import, whose chooser lists `.spe` among the data files,
drag and drop; `argos_io::spe`), chosen by the extension as Origin's filter is. The workbook is the one Origin 2016
gave four hand-made files (claude:3's files of 2026-12-04, measured again on 2026-12-07 through
`tools/origin-ref/run-labtalk-lines.ps1`, `impSPE fname:=...`; `re-workspace/scratch/t654`, local only).

## 1. File

A 4100-byte little-endian header, then the data. Read from the header: the width `xdim` (u16 at byte 42), the data
type (i16 at 108: 0 float, 1 int32, 2 int16, 3 uint16, 8 uint32), the height `ydim` (u16 at 656), the frame count
(i32 at 1446) and the version (float at 1992). The data follows frame by frame, row by row, `xdim` values a row. A
version 3 file has an XML footer after the data, which is not read. A file shorter than the header, of another data
type, of width 0 or without data is refused with the reason; a file cut short keeps the whole rows it holds, with a
warning.

## 2. Workbook (as Origin 2016)

- A new book named after the file (Origin: short name the file's stem, long name the file name, the full path as the
  book's comments; Argos keeps the file name as the long name and the path as the import source), one sheet named
  after the file's stem.
- One Y column of the strip's values (`1.5, -2, 4.25, 8` for a float strip; `7, 300, 65535` uint16; `70000, -3, 9`
  int32), with no X column, long name, units or comments. Origin's sheet also has an empty column B from its default
  book; Argos does not add it.
- The header's wavelength calibration (polynomial coefficients) is not applied: Origin gave the same columns for files
  with and without it.
- A file of several rows or frames (2 x 2, 2 frames): Origin's `impSPE` refuses it. Argos reads one column per row of
  each frame, long names `Frame f Row r` (Argos's rule).
- The import notes list the width, height, frames, data type and version.

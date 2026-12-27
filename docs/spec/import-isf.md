# Importing Tektronix ISF waveforms

T651. Origin 2016 has a Tektronix ISF filter (`Filters/ISF.oif`, X-Function `impISF`, `*.isf`). Argos reads ISF
waveforms, recognised by a preamble naming the point count and byte width followed by `CURVE` (any extension),
through the ordinary import (`argos import FILE`, File > Import, whose chooser lists `.isf` among the data files,
drag and drop; `argos_io::isf`). The workbook is the one Origin 2016 gave three hand-made files (2026-12-04, hidden
Origin through `tools/origin-ref/run-labtalk-lines.ps1`, `impISF fname:=...`); the values follow the Tektronix
preamble, not Origin (below).

## 1. File

An ASCII preamble of `KEY value` items separated by `;` (a `;` inside quotes belongs to the value), keys in long or
short form (`BYT_NR` or `BYT_N`) with an optional header prefix (`:WFMPRE:`): `BYT_NR` bytes per point, `BN_FMT`
`RI` signed, `RP` unsigned or `FP` floating point, `BYT_OR` `MSB` (the default) or `LSB`, `ENCDG` `BIN` or `ASCII`,
`NR_PT`, `WFID`, `XINCR`, `XZERO`, `XUNIT`, `YMULT`, `YZERO`, `YOFF`, `YUNIT`. Then `:CURVE` and the points: a
binary block `#<n><length><bytes>` (`#0`: to the end of the file), or numbers separated by commas with `ENCDG
ASCII`. A point is `(raw - YOFF) * YMULT + YZERO`. A curve shorter than `NR_PT` is read with a warning; points after
`NR_PT` are dropped.

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Sheet | one, named after the file without its extension | the same (31 characters at most) |
| Columns | X and Y, no long names | the same |
| X | `XZERO + i * XINCR`, `PT_OFF` left out (`PT_OFF 1` still started at `XZERO`), units `XUNIT` | the same |
| Y | units `YUNIT`, comment `WFID` | the same |
| Values | read from one byte early (the block length's last digit) and always little-endian: 16-bit big-endian 10, 110, -90, 32767 with `YOFF 10`, `YMULT 0.01`, `YZERO 0.5` gave 0.96, 0.5, -1.06, 327.18; 8-bit 1, -2, 127 gave 0.204, 0.004, -0.008 | as the preamble says: 0.5, 1.5, -0.5, 328.07 and 0.004, -0.008, 0.508 |
| Book | long name the file name | the same |

The import's header facts are the preamble's items.

## 3. Not done

- Several waveforms in one file (`CURVE` of more than one source) and `PT_FMT ENV` envelope pairs.

## Tests

- `crates/io/src/isf.rs`: a 16-bit big-endian waveform with Origin's layout, short keys, bytes, little-endian,
  unsigned, floats and ASCII curves, short curves and refused files.
- `crates/cli/tests/it/import_isf.rs`: `argos import` of a three-point waveform.

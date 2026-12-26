# Importing Thermo Galactic SPC spectra

T648. Origin 2016 has a Thermo SPC filter (`Filters/SPC.oif`, X-Function `ImpSPC`, `*.spc;*.cgm`). Argos reads the
same files through the ordinary import (`argos import FILE`, File > Import, whose chooser lists `.spc` among the data
files, drag and drop; `argos_io::spc`), trying the reader on files named `.spc` or `.cgm` (the format's first bytes
alone are too weak to recognise it: a zip file's `PK` has the same version byte). The reading follows the public
Galactic "new" layout; the workbook is the one Origin 2016 gave hand-made files (2026-12-04, hidden Origin through
`tools/origin-ref/run-labtalk-lines.ps1`, `newbook; impSPC fname:=...`).

## 1. File

- **Header** (512 bytes, little-endian): flags (byte 0: `TSPREC` 0x01 16-bit Y, `TMULTI` 0x04 several subfiles,
  `TXYXYS` 0x40 an X per subfile, `TXVALS` 0x80 X values given), version (byte 1, 0x4B; 0x4C big-endian and 0x4D old
  format are refused), the Y exponent (byte 3, -128 for float Y), the points (4), first and last X (8 and 16,
  doubles), the subfiles (24), the X, Y and Z type codes (28-30), a comment (88, 130 bytes).
- With `TXVALS` alone, the X values (float32, one per point) follow the header.
- Each subfile: a 32-byte header (its exponent at 1, Z value at 4 as float32, points at 16 under `TXYXYS`), then its
  X values under `TXYXYS`, then its Y values: float32 when the exponent is -128, else 32-bit integers times
  2^exponent / 2^32 (16-bit times 2^exponent / 2^16 under `TSPREC`).
- A single spectrum takes the file's exponent: Origin gave 2^24 with file exponent 0 and subfile exponent 8 as
  0.00390625. A subfile of a multi-file spectrum takes its own: Origin gave 1, 3 and 256, 768 for file exponent 0 with subfiles 8
  and 16, and 1/256, 3/256 and 1, 3 for file exponent 8 with subfiles 0 and 8 (T713).
- A file that ends inside the data is refused; a multi-file spectrum cut short keeps the subfiles read, with a
  warning.

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Sheet | one, named after the file without its extension | the same (31 characters at most) |
| Evenly spaced X | no X column; every Y column has a sampling interval from the first X in steps of (last - first) / (points - 1), named by the X type (100, 100, Wavenumber, cm-1) | the same |
| X values given | an X column named by the X type, then the Y columns | the same |
| X per subfile | X and Y pairs, each as long as its subfile (2 and 3 points) | the same |
| Subfiles | one Y column each | the same |
| Y names | the Y type's name and units | the same |
| Comments | the file's path on the Y columns | the same |
| Parameters row | a multi-file spectrum with one X: each subfile's Z value (5, 7.5) | the same; also for X-per-subfile files (Origin gave 0 and 1, then 2.5 and 0, there) |

Origin's names for the type codes (measured, each code once):

- X: 0 Arbitrary, 1 Wavenumber (cm-1), 2 Microns, 3 Nanometers, 4 Seconds, 5 Minutes, 6 Hertz, 7 Kilohertz,
  8 Megahertz, 9 Mass (M/z), 10 Parts per Million, 11 Days, 12 Years, 13 Raman Shift (cm-1), 14 eV, 15 Arbitrary,
  16 Diode Number, 17 Channel, 18 Degrees, 19-21 Temperature (F, C, K), 22 Data Points, 23 Milliseconds,
  24 Microseconds, 25 Nanoseconds, 26 Gigahertz, 27 Centimeters, 28 Meters, 29 Millimeters, 30 Hours,
  255 Double Igram; others Arbitrary.
- Y: 0 Arbitrary, 1 Interferogram, 2 Absorbance, 3 Kubelka-Munk, 4 Counts, 5 Volts, 6 Degrees, 7 Milliamps,
  8 Millimeters, 9 Millivolts, 10 Log (1/R), 11 Percent, 12 Intensity, 13 Relative Intensity, 14 Energy,
  15 Arbitrary, 16 Decibel, 17 Abundance, 18 Relative Abundance, 19-21 Temperature (F, C, K), 22 Index of Refraction,
  23 Extinction Coeff., 24 Real, 25 Imaginary, 26 Complex, 128 Transmission, 129 Reflectance, 130 Single Beam,
  131 Emission; others Arbitrary.

The import's header facts are the subfiles, the X and Y types and the header's comment.

## 3. Not done

- Old-format (0x4D) and big-endian (0x4C) files, the log block, the XYXY directory, text axis labels (`TALABS`).
- Origin's import options (partial import, skipping points).

## Tests

- `crates/io/src/spc.rs`: an even spectrum, integer Y with the file exponent, given X, several subfiles with Z and
  X per subfile, type names and refused files.
- `crates/cli/tests/it/import_spc.rs`: `argos import` of the even spectrum.

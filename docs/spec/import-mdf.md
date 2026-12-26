# Importing ETAS INCA / ASAM MDF 3 files

T662. Origin 2016 has an ETAS INCA MDF filter (`Filters/MDF.oif`, X-Function `impMDF`, `*.dat; *.mdf`, "supports INCA
5.4 (file version 3.0)"; its reader is the Origin C file `OriginC/OriginLab/MDFFile.c`, shipped as source, with the
byte decoding and formulas in native code). Argos reads MDF 2.x and 3.x files through the ordinary import
(`argos import FILE`, File > Import, whose chooser lists `.dat` and `.mdf`, drag and drop; `argos_io::mdf`), recognised
by their ID block (`MDF     `). The bytes are read as the ASAM MDF 3.3 specification says. The workbook is the one
Origin 2016 gave its own sample (`Samples/Import and Export/ETAS INCA MDF/ZZP164_..._151554.dat`: 24 data groups, 53
channels; 2026-12-08, hidden Origin through `tools/origin-ref/run-labtalk-lines.ps1`, `impMDF fname:=...`; probe
scripts in `re-workspace/scratch/t662`, not committed). Argos's import of that sample matched Origin's 53 columns (names,
units, designations, text and values).

## 1. File

- **ID block** (0-63): `MDF     `, the version text ("3.00"), the program, the byte order (u16 at 24: 0 little-endian),
  the float format and the version number (u16 at 28).
- **HD** at 64: the first DG link (68) and the number of DGs (80).
- **DG**: next DG (4), first CG (8), data block (16), number of CGs (20), number of record IDs (22).
- **CG**: next CG (4), first CN (8), record ID (16), number of channels (18), record size (20), records (22).
- **CN**: next CN (4), CC (8), comment TX (20), channel type (24; 1 = time), short name (26, 32 bytes), description
  (58, 128 bytes), first bit (186), bits (188), data type (190: 0 unsigned, 1 signed, 2 float, 3 double, 7 string,
  8 bytes, 9-12 big-endian and 13-16 little-endian versions), sample rate (210), long name TX (218), display name TX
  (222), additional byte offset (226).
- **CC**: unit (22, 20 bytes), formula (42), number of parameters or pairs (44), parameters from 46.
- **Records**: one after the other in the DG's data block; with record IDs a leading ID byte (and a trailing one
  with two). A DG of several CGs is unsorted: each record's ID says its CG.

## 2. Workbook

| | Origin 2016 (measured on its sample) | Argos |
|---|---|---|
| Book | named after the file (s), long name the file name (s.dat), comments the path | long name the file name |
| Sheet | one, named after the file, holding every channel of every data group | the same |
| Order | CN order: a group's value channels, then its Time | the same |
| Designations | the time channel (type 1) X, the others Y | the same |
| Long name | the long-name TX ("V_D6N32@@_@50_3A10.Svt_Hold_Crnt_A_BU(s)"), else the short name | the same |
| Units, comments | units from the CC ("km", "s", "deg.C"); comment the CN comment TX (empty in the sample) | the same |
| User parameters | Sample Rate, Bits Number, Signal Description, Display Identifier | the same |
| Values | the channel's bits converted: float32 as stored (10475, 21.92999), 1-bit and 8-bit packed channels | the same |
| Conversions | linear, tabular (with and without interpolation), polynomial, exponential, logarithmic, rational; ±infinity missing | the same |
| Text table (11) | a text column ("ON (high)"); no match gives "Unknow Value" | text; no match gives the number |
| String channel | a Text & Numeric column ($EVENT_COMMENTS: "Date: 27-02-2006 Time: 15:15:54 Start trigger") | a text column |
| Empty group | left out | the same |
| Versions | 2.00 to 3.00 only | 2.x and 3.x; 4.x refused |
| Byte order, byte offset | ignored | used |
| Several CGs in a DG | only the first read | all, by record ID |
| Two record IDs | refused | read |
| Text range table (12) | not applied | applied |

## 3. Not done

- Date and time conversions (132, 133), text formulas (10) and VAX floats: raw values with a warning.
- MDF 4 files, Origin's "Import with Data Group" (a sheet per group), channel selection and the raw-data column.

## Tests

- `crates/io/src/mdf/tests.rs`: channels laid out as Origin's sample, packed bits with a text table, a string and
  linear conversions, tabular, polynomial, rational and range conversions, unsorted records with IDs and an empty
  group, refusals.
- `crates/cli/tests/it/import_mdf.rs`: `argos import` of an MDF file.

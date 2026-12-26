# Importing Bruker OPUS spectra

T657. Origin 2016 has a BRUKER OPUS filter (X-Function `impBRUKER`, any extension; its reader is the Origin C class in
`OriginC/OriginLab/IWBRUKER.CPP`, shipped as source). Argos reads OPUS files through the ordinary import
(`argos import FILE`, File > Import, whose chooser lists `.0` and `.1` among the data files, drag and drop;
`argos_io::opus`), recognised by their first four bytes whatever the extension. The workbook is the one Origin 2016
gave hand-made files (2026-12-07, hidden Origin through `tools/origin-ref/run-labtalk-lines.ps1`,
`impBRUKER fname:=...`; the files and probe scripts are in `re-workspace/scratch/t657`, not committed).

## 1. File

Little-endian throughout.

- **Header**: the bytes 0A 0A FE FE, a version (double at 4), the directory's offset (int32 at 12), its capacity
  (16) and its number of entries (20).
- **Directory**: 12-byte entries of the block type (uint32), the length in 4-byte words and the offset in bytes.
  The type packs the data kind into bits 0-1 (real, imaginary part, amplitude), the channel into bits 2-3 (sample,
  reference, ratio), the parameter kind into bits 4-9 (1 data status parameters; instrument, acquisition, FT, plot,
  processing, GC, library search, communication and sample origin parameters) and the data type into bits 10-16.
  Common types: absorbance 0x100F with its data status block 0x101F, sample single channel 0x0407 (0x0417),
  sample interferogram 0x0807 (0x0817), transmittance 0x140F (0x141F).
- **Parameters**: a 3-letter name and NUL, a type (int16: 0 int32, 1 double, 2 text, 3 and 4 enumerations held as
  text), a size in 16-bit words and the value, up to END.
- **Spectrum**: a data block of float32 values paired with the data status block whose type is 16 more. Its NPT,
  FXV and LXV are required; CSF scales Y; DXU and DYU name the units.

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Book | named after the file (a), long name the file name (a.0), comments the path | long name the file name |
| Sheet | one, named after the file | the same |
| Spectra | an X and a Y column per data status block in directory order (b.0: single channel, then transmittance), short names A, B ... | the same |
| X | FXV to LXV in NPT even steps (4000, 3999, 3998, 3997; 2.5, 13.75, 25) | the same |
| X units | DXU's name: WN "Wavenumber cm-1", MI "Micron", NM "Nanometers", LGW "log Wavenumber", MIN "Minutes", PNT "Points", EV "eV", MM "Millimeters", CM "Centimeters", MIS "msec", MUS "usec"; empty for another code | the same |
| Y | the floats times CSF (CSF 2: 2, 4, 6) | the same |
| Y long name | the data type: "Absorbance Spectrum", "Transmittance Spectrum", "Spectrum, Undefined Y-units" ... (20 names) | the same |
| Y units | DYU's name: AB "Absorbance Units", TR "Transmittance [%]", CS "Single Channel" ...; ABS gave "Absorbance" plus a tab | the same, without stray tabs |
| Y comment | the channel: "Sample Data", "Reference Data", "Ratio Data" | the same |
| Padded block | every float of the block (NPT 3 in 4 words gave 4 Y values, the last 99, under 3 X values) | NPT values |
| Other blocks | parameter blocks (instrument, sample ...) add nothing | the same |

Origin also keeps the parsed parameters as the sheet's "OPUSFile" and "OPUSSpectrum" trees; Argos's import fact is
the list of spectra read.

## 3. Not done

- The parameter blocks as metadata (instrument, acquisition, sample), 3-D (series) files, peak tables and other
  extended blocks.
- Origin's import options.

## Tests

- `crates/io/src/opus.rs`: an absorbance spectrum as Origin laid it out, two spectra scaled by CSF, padding, unknown
  units and trimmed names, refusals.
- `crates/cli/tests/it/import_opus.rs`: `argos import` of an OPUS file.

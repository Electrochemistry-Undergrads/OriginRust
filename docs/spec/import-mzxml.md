# Importing mass spectra (mzXML, mzML, mzData)

T655. Origin 2016 has an M&ZXML filter (X-Function `impMZXML`, "mzData, mzXML, mzML, imzML"; its reader is the
Origin C class in `OriginC/OriginLab/omzXML.h`, shipped as source). Argos reads mzXML, mzML (also wrapped in
`indexedmzML`) and mzData files through the ordinary import (`argos import FILE`, File > Import, whose chooser lists
`.mzXML`, `.mzML` and `.mzData` among the data files, drag and drop; `argos_io::mzxml`), tried on those extensions and
on files whose first 4 KB name one of the root elements. The workbook is the one Origin 2016 gave hand-made files
(2026-12-07, hidden Origin through `tools/origin-ref/run-labtalk-lines.ps1`, `impMZXML fname:=...`; the files and
probe scripts are in `re-workspace/scratch/t655`, not committed).

## 1. File

All three formats are XML with base64-encoded binary arrays.

- **mzXML**: an `msRun` of `scan` elements (`num`, `peaksCount`); MS/MS scans may sit inside their parent scan. Each
  scan has one `peaks` element of interleaved m/z and intensity pairs: `precision` 32 (default) or 64, `byteOrder`
  "network" (big-endian, the only order the schema allows), `compressionType` "zlib" or "none", `contentType` (or the
  older `pairOrder`) "m/z-int". `peaksCount` limits the pairs read.
- **mzML**: a `run` with a `spectrumList` of `spectrum` elements, or (without spectra) a `chromatogramList`; numbered
  by `index` (`scanNumber` in files before version 1.1). Each `binaryDataArray` says through its `cvParam`s, or the
  `referenceableParamGroup` it refers to, what it holds (MS:1000514 m/z, MS:1000515 intensity, MS:1000595 time), the
  number type (MS:1000521 32-bit float, MS:1000523 64-bit float; Argos also reads MS:1000519 and MS:1000522, 32 and
  64-bit integers, which Origin reads as floats) and the compression (MS:1000574 zlib); the data is little-endian.
  `defaultArrayLength` (or the array's `arrayLength`) limits the values read.
- **mzData**: a `spectrumList` of `spectrum` elements numbered by `id`, each with an `mzArrayBinary` and an
  `intenArrayBinary` holding one `data` element (`precision`, `endian`, `length`).

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Book | named after the file (ai), long name the file name (ai.mzXML), comments the path | long name the file name |
| Sheet | one, named after the file | the same |
| Columns | per scan an X then a Y column, short names A, B, C ... | the same |
| Long names | "m/z array of scan #1", "intensity array of scan #1"; a chromatogram's X "time array of scan #0" | the same |
| Scan numbers | mzXML `num`; mzML `index`, so the first spectrum is #0 | the same |
| Units, comments | none | the same |
| Values | as stored: 32 and 64-bit, zlib-compressed or not (100.25, 150.5, 200.75 with 10.5, 20, 5.25) | the same |
| Nested scans | an MS/MS scan inside its parent comes after it (ci.mzXML: scans 1, 2, 3) | the same |
| mzXML without `index` | nothing imported (Origin lists the scans from the index's `offset` ids; a file without one gave 0 columns) | every scan in document order |
| mzData | every spectrum given the first spectrum's arrays (g.mzData: scan #2 repeated scan #1's 3 values) | each spectrum's own arrays |

Origin also keeps the file's instrument and processing information as the sheet's "MZXML Information" tree; Argos's
import facts are the format and the number of scans.

## 3. Not done

- imzML (the arrays are in a separate `.ibd` file) and mzXML "m/z ruler" peaks are refused with a message;
  MS-Numpress-compressed mzML arrays are skipped with a warning.
- The scan attributes (MS level, retention time, precursor) and the instrument information.
- Origin's import options.

## Tests

- `crates/io/src/mzxml.rs`: mzXML scans as Origin laid them out, nested MS/MS scans and 32-bit peaks, indexed mzML
  spectra and a chromatogram, mzData spectra each with their own arrays, refusals.
- `crates/cli/tests/it/import_mzxml.rs`: `argos import` of an mzXML file.

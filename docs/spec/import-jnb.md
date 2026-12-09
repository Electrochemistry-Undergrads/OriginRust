# Importing SigmaPlot notebooks

T668. Origin 2016 has a SigmaPlot filter (`Filters/JNB.oif`, X-Function `impJNB`, `*.jnb`; its reader is the Origin C
file `OriginC/OriginLab/readjnb.C`, with the compound file opened by `oDcFL.dll`). Sheaf reads SigmaPlot notebooks
through the ordinary import (`sheaf import FILE`, File > Import, whose chooser lists `.jnb`, drag and drop;
`sheaf_io::jnb`), recognised by the extension or by a compound file holding a `JNBContents` stream. The notebook is an
OLE compound file, read by `sheaf_io::cfb` (the `[MS-CFB]` layout: FAT, mini FAT and directory). SigmaPlot's worksheet
stream has no public description; Origin's reader is the description followed here. **Not measured**: no SigmaPlot
here to write notebooks, and a hung Origin blocked probes on 2026-12-08.

## 1. File

- **Compound file**: each worksheet is a `JNBContents` stream in a section storage, next to a `JNBSummaryInformation`
  stream whose text holds the worksheet's name before "Worksheet" (Origin drops the character before "Worksheet" and
  the first character, then trims).
- **Worksheet stream** (little-endian): byte 0 is 0 for a worksheet (anything else is text and is not read); a 40-byte
  header: 360704; the bytes left (the logical end is that plus 8); 28674; 16; "JSDataWorksheet"; a version word at 32
  (8324, or 8334 for SigmaPlot 11 and later); a flag at 34 (3, 4, 5 or 8); a type size at 36 (16 or 12; type 8 is not
  read, as in Origin). The highest column index sits at 48 (old files), 72 (new, type 16) or 68 (new, type 12); the
  metadata ends at 56, 80 or 76.
- **Records**: the first is found from the end of the metadata on a stride of 5 (old) or 4 (new) bytes by its marker
  (type 1 or 2, then 20 05 00). A record is a type byte, three bytes, the length of its body (i32) and the body; the
  next record starts after the body. Type 134 ends the stream.
- **DATA** (type 1): the column at 12, a block flag at 28, the last row index at 44; then a name slot (skipped; with
  block flag 16, 16 × (rows + 2) bytes are skipped instead) and a 16-byte slot per row whose last byte is a tag: 22 a
  float64 at the slot's start; 0 to 15 a short text of that length in the slot; 32 a long text (its length at 4, the
  text after the slot, ending at a NUL); 18, 21 and 255 an empty cell.
- **NAME** (type 2): a 256-byte name field at 16 and the column at 280.

## 2. Workbook

| | Origin 2016 (from its source) | Sheaf |
|---|---|---|
| Book | one per notebook, not renamed (the filter switches renaming off) | long name the file name |
| Sheets | one per `JNBContents`, named from the summary | the same ("Sheet1" ... without a summary; Origin fails) |
| Columns | up to the highest column index, A as X and the rest Y (the default book's designations) | the same |
| Cells | Text & Numeric: numbers, texts, empty cells | the same |
| Long names | from NAME records | the same |
| Units, comments | none | the same |
| Unknown cell tag | nothing consumed, so the rest of the column repeats that slot | the slot is skipped and the cell left empty |
| Version mix | one SigmaPlot 11 stream makes every later stream of the file read as SigmaPlot 11 | each stream by its own version word |

## 3. Not done

- Graphs, reports, equations and other notebook items; worksheet formats (dates, number formats, column widths).
- Type 8 worksheets (as Origin).

## Tests

- `crates/io/src/cfb.rs`: storages and streams, mini and regular sectors.
- `crates/io/src/jnb/tests.rs`: an old worksheet (numbers, empty cells, short and long texts, names, an empty column),
  SigmaPlot 11 worksheets in two sections (type 12 on the 4-byte stride, type 16), refusals.
- `crates/cli/tests/import_jnb.rs`: `sheaf import` of a notebook.

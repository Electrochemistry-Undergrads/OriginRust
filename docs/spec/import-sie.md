# Importing nCode / Somat SIE files

T671. Origin 2016 has a Somat SIE filter (`Filters/SIE.oif`, X-Function `impSIE`, `*.sie`; its Origin C
`OriginC/OriginLab/SomatSIE.C` on SoMat's libsie). Argos reads SIE files through the ordinary import (`argos import
FILE`, File > Import, whose chooser lists `.sie`, drag and drop; `argos_io::sie`), recognised by the block magic. The
file describes itself (decoder programs in its XML); Argos runs those programs itself (no libsie). Measured in Origin
2016 on 2026-12-12 (T686, `impSIE fname:=...`, `re-workspace/scratch/t685-imports/sie`): on Origin's 12 sample files
(`Samples/Import and Export/nCode Somat SIE`) every value Argos reads equals Origin's, and hand-made files settled the
test order, channel order, tags, messages and padding below.

## 1. File

- **Blocks**: size (u32, big-endian), group (u32), the magic 0x51EDA7A0, the payload, a checksum and the size again.
- **Metadata**: group 0's payloads joined are an XML stream (`<sie>` left open): `decoder`s, channels (`ch`) and
  `test`s. A channel has `dim`ensions with `core:label` and `core:units` tags, a `data` element naming a decoder and
  one of its variables, and an `xform` (a scale and offset, or `index_ch`/`index_dim`: the value is a row of another
  channel's dimension, as histogram bins). A test lists its recorded channels; each inherits a `base` channel and
  reads the blocks of its `group`. A test may appear again later with its stop time and sample counts.
- **Decoders**: `read` (8 to 64 bits, `uint`, `int` or `float`, `big` or `little`; or raw `octets`), `loop` (until the
  block's data ends, or `var` from `start` while below `end` by `increment`), `set` (`{expression}` of `$variables`,
  `+ - * / % & | ! << >>`, comparisons, hex numbers) and `sample` (a row of `v0`, `v1` ...). Each block of a group is
  run through the channel's decoder in turn.

## 2. Workbook

| | Origin 2016 (measured, T686) | Argos |
|---|---|---|
| Book | one per file, renamed by the filter's options | long name the file name |
| Sheets | one per test in test id order (whatever the file's order), "Test id 0_sequential.sie" numbered from 0; a name over 32 characters cut, the whole name as long name | the same, cut to 31 characters |
| Columns | for each test channel in the test's order, a column per dimension in index order; base and bin channels are not imported | the same |
| Long name, units | `core:label`, `core:units` | the same |
| X | a column labelled exactly "Time" (and the first column, the template's X) | the same |
| Parameters | "Channel Name" and each other dimension tag (namespace dropped up to the first colon; values over 100 characters empty; a repeated tag keeps its last value), rows in the order met | the same values; rows in name order (Argos keeps column parameters sorted) |
| Histograms, rainflow | flat columns: counts, then the lower and upper bound of each axis | the same |
| Messages | raw values as lowercase hexadecimal text in a text-and-numeric column (so "414243" or "1e10" become numbers, an empty message a missing value), over 252 bytes "Raw data too long, Not supported" | hexadecimal text of any length, kept as text |
| Column length | padded with zeros to `core:output_samples` (for a histogram the input count: 76000 rows for 27 bins) | the decoded rows |
| A message column of a multi-channel test | written to the first columns (a bug) | its own column |

## 3. Not done

- Origin's options (channel choice, channel tags as parameter rows); checksums are not checked.

## Tests

- `crates/io/src/sie/tests.rs`: a time history over two blocks, messages with variable-length fields, a histogram with
  bin lookups, two tests, expressions, refusals.
- `crates/cli/tests/it/import_sie.rs`: `argos import` of an SIE file.

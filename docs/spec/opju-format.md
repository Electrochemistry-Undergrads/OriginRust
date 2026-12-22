# The Origin Unicode project format (`.opju`)

Status: complete for reading. The reader is `crates/io/src/opju/`. This text replaces the first study of
2026-11 (made from 19 gallery projects), which had taken the record headers for a tag language and could not
read all numbers.

Sources: 199 openly licensed `.opju` files of about 60 data sets on Zenodo, saved by Origin 2018 and later
by many people. Every one of them is read by this grammar to its last byte. No file is part of the repository
and no text of them is quoted. Origin itself was not at hand, so what the files *mean* was checked in other ways:

- each data set states the length of its values, and the decoder ends exactly there in every one of them;
- 104 columns that hold a formula were computed again from their source columns, all equal to 1e-9;
- the files hold pictures of their windows drawn by Origin (section 8), which were compared with ours.

Tags as in `opj-format.md`: **[obs]** seen everywhere, **[inferred]**, **[unknown]**.

## 1. Overview

An `.opju` file holds the **same records as an `.opj` file** (`opj-format.md`), in the same order: data sets,
windows with layers, annotations, columns and axis blocks, parameters, notes, folder tree, attributes. Offsets
inside a record are the same. Four things differ:

1. the framing: a size is a number of variable length, and most records are run-length coded;
2. the values of the data sets are compressed;
3. long names, sheet names, texts and storages were taken out of the records into blocks of their own;
4. all text is UTF-8. (Window short names were ASCII everywhere.)

So the reader unpacks the file into the structures of the `.opj` reader and runs the same code on them
(`opj::build`). Whatever is said in `opj-format.md` about the meaning of a byte holds here.

```
"CPYUA <version> <build>\n"
plain block                      keywords and version of the project
"PrvwOPJU" u64                   size of the part with the pictures; 0 when there are none
classic block                    the version record of the .opj file (Origin version, f64 at 0x1B)
empty block
data sets ...                    section 4, ends with an end mark
windows ...                      section 5, ends with an end mark
tail                             section 6
```

## 2. Blocks

*Number*: 7 bits a byte, low bits first, the high bit set on every byte but the last.

| Name | Bytes |
|---|---|
| plain | number n, n bytes, `0A`; an empty one is only `00` |
| record | `80`, number n, n bytes of run-length code (no newline); an empty one is only `00` |
| LZ4 | `81`, number (unpacked size), number (packed size), the LZ4 block (no newline). When both sizes are equal the bytes are stored as they are |
| classic | u32 size, `0A`, the bytes, `0A` (the framing of `.opj`) |
| empty | `00 00 00 00 0A` (a classic block of size 0) |
| end mark | `00` and an empty block: an empty record that ends a list |

**Run-length code.** `b` < `80`: the next `b` bytes as they are. `80 | n`: n + 3 zeros. `C0 | n`: n + 3 times
the next byte.

LZ4 is the standard block format without a frame.

## 3. Which block where

A plain block of 129 bytes starts with the byte of an LZ4 block (`81 01`). The position in the grammar says which one it
is; only the second block of an annotation can be either (take LZ4 when the unpacked size is 16 or more and
the block unpacks to exactly that size).

## 4. Data sets

```
record      the 147-byte header of opj-format.md section 3 (type u16 0x16, rows 0x19, first and last
            used row 0x1D and 0x21, cell size 0x3D, flags 0x3F, name 0x58)
plain       empty, or u64 24, u64 length of the values, u64 check value [unknown]
values
plain       storage; holds the text pool of form 04
plain       [unknown]
plain       the mask block of the .opj file, run-length coded
plain       [unknown]
```

The length can be missing: the plain block is empty, or its last 16 bytes are all `22`. The values are there all the
same and have to be read to find their end.

**Values** start with a form byte (`04`: texts are in the pool, `05`: texts are in place) and the number of rows.

- *Text-or-number columns* (type bit `0x100`): sections until all rows are there, then `CE FA`.
  A section starts with a u16: `0000` one number, `0001` one text, `FFFF` a number (how many cells), a byte
  (`00` numbers, `01` texts) and the cells as runs.
- *Text columns* (low type byte `2x`): the texts, one a row.
- *Functions and virtual matrices* (low type byte `60` and up): rows × cell size bytes as they are.
- *Numbers* (everything else, cell size 8; 16 for complex numbers): the cells as runs.

**Runs.** A number c: when it is even, c/2 cells with the one value that follows; when it is odd, (c + 1)/2
different cells. Different texts follow each other. Different numbers are *predicted* (below), but a run of one
number is written whole.

**A text** is a number and its UTF-8 bytes (form 05), or a number (form 04): 0 for the empty text, otherwise
the position in the pool, counted from 1. The pool is the entry `_MSER_STRINGS_PSET` of the storage behind the
values: `01`, then entries of: number (2 × name length − 1), name, two type bytes, number n, `00`, and n bytes: u32
unpacked size and an LZ4 block. The unpacked entry is a 24-byte head and the texts, NUL-terminated.

**A number written whole:** `65` no value (the missing value of `.opj`), `64` zero, `9n + 8` the highest n bytes of
the double (the others are zero).

**Predicted numbers.** One byte: the binary logarithm of the table size (`0C` in every file). Then for every two
values a byte with two codes (the first value in the low half) and the bytes of both. Bits 0 to 2 of a code: k, for
k + (k ≥ 4 ? 1 : 0) bytes; bit 3: which predictor. The bytes, low first, are exclusive-or'ed with the prediction:

```
bit 3 clear   values[a]                    a = ((a << 6) ^ (v >> 48)) & mask   after each value v
bit 3 set     steps[b] + last value        b = ((b << 2) ^ (d >> 40)) & mask   after each step d = v - last
```

on the bits of the doubles as u64, with both tables updated after every value. (This is the published FPC scheme for
doubles with other shifts.) For complex numbers the parts follow each other in one run of twice the length.

Not seen in any file: numbers of 1, 2 or 4 bytes. The reader names such columns in a warning and reads the others.

## 5. Windows

Repeated until the end mark:

```
plain       picture (PNG) of the window BEFORE this one; empty for the first
record      window header, 195 bytes; empty: the end (the picture in front of it belongs to the last window)
plain       label: long name CR LF comments NUL
plain       storage
plain       [unknown], newer versions
layers, each:
  record    layer header (361 to 409 bytes; the sheet name at 0xD2 is empty)
  name      number, bytes, 0A: the newline is there even when the size is 0
  plain     [unknown]
  plain     storage
  annotations until an end mark, each:
    record  header (133 to 161 bytes, name at 0x46)
    plain   storage
    block 1 a record, or 00 and a classic block (kind 6: formulas, long names, matrix coordinates)
    block 2 an empty, LZ4 or plain block
    plain   block 3, run-length coded
    plain   storage
    plain   [unknown]
  columns until an end mark, each:
    record  the 515 or 519-byte column or curve record
    plain   storage
    plain   note (long name CR LF units CR LF comments NUL), run-length coded; binary for curves
    plain   [unknown]
  records until an end mark (0 to 3 of 45 bytes) [unknown]
  three times: axis records until an end mark (X, Y, Z: 0 or 6 records)
  plain     settings, run-length coded; the second colour of a background (opj-format.md 14.1)
end mark
```

The storage of a layer has the axis settings `_cart_object` (opj-format.md 14.2), that of a column its custom format, that of a curve the
names of the columns that give colours and sizes (14.5, 14.7).

Annotations have no groups. The style block of a text object is 103 or 111 bytes long (102 in Origin 2016), with
the same offsets.

## 6. The tail

```
plain                    empty
parameters               name 0A, f64, 0A; ends with 00 0A and an empty block
notes until an end mark  plain picture, record (80 to 104 bytes), plain name, text
plain                    empty
u32 0A                   size of the tree
record                   the 16-byte tree mark
root folder
plain plain              empty
picture table            only when the size behind "PrvwOPJU" is not 0:
                         u32 n, u64 0, u32 16 n, n times (u64 position, u64 size)
plain                    attributes, run-length coded
```

The text of a note is a plain block, or a classic block that holds a u32 (the unpacked size) and an LZ4 block.

A **folder** is a record (32 bytes, two dates), an empty plain block, a classic block with the name, then three lists, each
starting with twice its length as a number: properties (two plain blocks each), windows (an empty plain block, an
8-byte record as in `.opj`, an empty plain block) and folders.

The **attributes** unpack to u32 8, 8 bytes, then the attribute records of `.opj` without the newlines
(u32 `0x1000`, u32 index, u32 size, 16 bytes, the body). Record 2 is the table of recalculating formulas, record 3 the
blocks of worksheet cells that heat maps and axis labels use (opj-format.md 14.9).

A few files have some bytes more behind the attributes [unknown].

## 7. What the reader does

`opju/coding.rs` blocks and codings, `data.rs` data sets, `windows.rs`, `tail.rs`; then `opj::build`, the same function
as for an `.opj` file. Values are unpacked one column at a time. Damage is handled as for `.opj`: what stands before the
damaged place is kept and a warning says what is missing. Every length is checked before it is used, runs of equal cells
have a limit (50 million cells and 8 for each byte of the file), and no block unpacks to more than 256 MB.

**Tests.** `opju/testutil.rs` packs the `.opj` files of the writer's tests as `.opju` files, and every round trip of those tests
asserts that both imports are equal: values, labels, formulas with their mode, masks, widths, formats, graphs, matrices,
notes, comments and folders. `opju::tests` has the forms that this packing does not make, and the damage sweep.
`ARGOS_OPJU_SAMPLES=<folder> cargo test -p argos-io every_sample -- --ignored` reads a folder of real files.
`cargo run -p argos-io --example opju_dump -- <file or folder>` prints what is read from either format.

## 8. The pictures

Origin keeps a small picture (200 pixels) of every window that was open. A graph's picture shows how Origin drew it,
fonts, colours and hidden objects included. This is the best check of the graph reader when no Origin is at hand;
`opj-format.md` section 14 lists what was learned from it.

## 9. What a writer would need

Everything above can be written, except: the check value of a data set (written as `22` bytes by Origin itself in some
files, so it may be optional), and the new settings blocks, which can be empty. Not tried; a save to `.opju` is refused,
and Origin 2018 and later open the `.opj` that Argos writes.

# Importing National Instruments TDMS files

T656. Origin 2016 has an NI TDM filter (X-Function `impNITDM`, `*.tdm` and `*.tdms`). Argos reads TDMS files,
recognised by their first segment (`TDSm`, any extension), through the ordinary import (`argos import FILE`, File >
Import, whose chooser lists `.tdms` among the data files, drag and drop; `argos_io::tdms`). The workbook is the one
Origin 2016 gave three hand-made files (2026-12-07, `tools/origin-ref/run-labtalk-lines.ps1`, `impNITDM fname:=...`;
files written from NI's published TDMS format by `re-workspace/scratch/t656/make_tdms.py`, local only).

## 1. File

A chain of segments. A segment's 28-byte lead-in holds `TDSm`, a table-of-contents mask (metadata, new object list,
raw data, interleaved, big endian, DAQmx), the version (4712 or 4713), the length of the rest of the segment and the
offset of its raw data. The metadata lists objects (`/`, `/'group'`, `/'group'/'channel'`), each with a raw-data index
(none, the same as before, or data type, dimension, values per chunk and, for strings, their bytes) and properties.
The raw data holds the listed channels' values channel after channel, or interleaved, repeated in whole chunks. A
segment without a new object list keeps the previous one; values of later segments are added to a channel's earlier
ones. Data types read: 8- to 64-bit integers, single and double floats, booleans, strings and time stamps (0x44).
DAQmx raw data is refused. A time stamp is a LabVIEW time stamp (16 bytes: a 2^-64 s fraction, then whole seconds
since 1904-01-01 UTC; a big endian file keeps the seconds first) and becomes a date-time column with no zone shift.
Complex channels (0x08000C, 0x10000D) and extended floats leave their channel out with a warning; a complex channel's
bytes are stepped over, so the channels after it read right. An extended float (or another type of unknown size)
with values is an error (`whose size is not known`) when a channel after it in its segment has values too, or when
any other channel of an interleaved segment has, since their bytes cannot be found. As the last channel with values
of a contiguous segment it is left out with a warning, and only the first chunk of that segment is read (a second
warning says so): where a second chunk starts is not known. A channel with no values occupies no bytes, also in
interleaved data.

## 2. Workbook (as Origin 2016)

- A new book with Argos's next book name (Origin: Book1, Book2, ...); its long name is the file's `name` property
  (`probe`), else the file's name without its extension (`c`).
- One sheet per group, in file order, named after the group (`Measured`, `G1`, `G2`).
- One column per channel, in file order: the channel's name as long name, `unit_string` as units, `description` as
  comment; the first column of each sheet is X, the others Y (also a sheet of a single channel: X). A string channel
  is a text column; a time stamp channel is a date-time column (UTC, no zone shift). Each column has its channel's own length (`ints` 3 rows next to `short` 2).
- The values are the stored ones: `wf_start_offset` and `wf_increment` are not applied as a sampling interval
  (Origin's column kept X increment 1).
- Group properties (`description`) are not shown.
- The import notes list the groups and their channel counts.

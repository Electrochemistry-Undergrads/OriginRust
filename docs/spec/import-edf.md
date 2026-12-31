# Importing EDF and BDF recordings

T650. Origin 2016 has an EDF filter (`Filters/EDF.oif`, X-Function `ImpEDF`, `*.edf;*.bdf;*.rec;*.hyp`). Argos reads
EDF (16-bit) and BDF (24-bit) recordings, recognised by their version field (`0` or `\xFFBIOSEMI`) and a header size
of 256 bytes per signal plus 256 (any extension), through the ordinary import (`argos import FILE`, File > Import,
whose chooser lists `.edf`, `.bdf` and `.rec` among the data files, drag and drop; `argos_io::edf`). The reading
follows the public European Data Format; the workbook is the one Origin 2016 gave hand-made files (2026-12-04,
hidden Origin through `tools/origin-ref/run-labtalk-lines.ps1`, `impEDF fname:=...`).

## 1. File

A 256-byte ASCII header: version, patient, recording, start date `dd.mm.yy` (years 85-99 are 1985-1999, 00-84
2000-2084) and time `hh.mm.ss`, header size, a reserved field (`EDF+C` or `EDF+D` in EDF+), the number of data
records (-1 or a count larger than the file: as many as the file holds, with a warning), the record duration in
seconds and the number of signals. Then 256 bytes per signal, each field for all signals in turn: label (16),
transducer (80), physical dimension (8), physical minimum and maximum, digital minimum and maximum (8 each),
prefiltering (80), samples per record (8), reserved (32). Each data record holds every signal's samples in turn,
little-endian 16-bit (EDF) or 24-bit (BDF) integers.

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Sheet | one, named after the file without its extension | the same (31 characters at most) |
| Columns | a Y column per signal, as long as its samples (2 and 4 per record gave 4 and 8 rows) | the same |
| Long name, units | the label; the physical dimension (Origin keeps its padding: `uV` plus six spaces) | the label; the dimension without padding |
| Comment | the rate, samples per record / duration: `2 Hz`, `4 Hz` | the same |
| Values | `(d - trunc((dmax + dmin) / 2)) * (pmax - pmin) / (dmax - dmin) + (pmax + pmin) / 2`: EEG -100..100 over -2048..2047 gave 0, 99.97558, -100.02442, 50.01221 (the standard's `(d - dmin) * gain + pmin` would add 0.0244) | the same |
| X | a sampling interval on each column: from the start as a date number (2461378.4309 for 2026-12-04 10:20:30), in steps of the whole duration / (samples - 1) in days (2 s / 3, 2 s / 7, 0.5 s / 2), taken as ((start + duration) - start) / (samples - 1) on the date numbers, so it carries their rounding (7.71600753e-6 rather than 7.71604938e-6 days for 2 s / 3), named by the label, units the dimension | the same, to the last digit |
| EDF+ | refused (`impEDF` fails on a reserved field starting `EDF+`) | read; the timed annotations of `EDF Annotations` (BDF+: `BDF Annotations`) become a second sheet `Annotations` (below); EDF+D gaps give a Time column (see below) |
| Book | long name the file name | the same |

The import's header facts are the patient, recording, start, data records, record duration, with annotations their count, and the format.

### Annotations (EDF+ and BDF+)

Each record of an `EDF Annotations` (or `BDF Annotations`) signal holds time-stamped annotations (TALs): entries
ended by byte 0x00, each a time stamp `+onset`, optionally 0x15 and the duration in seconds, then texts, each ended by
0x14. The first entry of a record with no text is the time-keeping entry; its onset is the record's start, used by
the EDF+D gaps. Every non-empty text becomes an annotation, and the sheet `Annotations` (`Annotations2` when the
signals' sheet has that name) has, sorted by onset: Onset (X, units `s`), Duration (Y, units `s`, missing where the
entry has none), Text (Y, text). A file with only annotations, such as a hypnogram with a record duration of 0, opens
with that sheet alone. The header gets an `Annotations` count before `Format`. Damaged entries (a bad time stamp or
duration, or no end mark) are left out or read as far as they go, with a warning; each damaged entry counts once. Origin has no such sheet: the
layout is Argos's own, not measured in Origin.


### EDF+D gaps

In an EDF+D or BDF+D recording the time of each record is its time-keeping entry (the record's start, from the first
annotation signal). When a record starts other than the first record's start plus its number times the record duration (by more than
1 microsecond), the recording has gaps: each signal with a new samples-per-record count gets a Time column before its data (X,
long name `Time`, date numbers shown as time with milliseconds, `HmsMs`), the value of sample k of record r being the
start of record r plus k times the duration over the samples per record (the start of the file as a date number, as
the sampling intervals). The data columns then have no sampling interval, and the import warns that the times are in
a Time column. A record without its own start continues from the record before. Gaps are found only when the first
record has a readable start; otherwise the import warns as before, whatever the other records hold. A re-import of a
book whose recording now has gaps, or no longer has them, or has its Time columns in other places because the sampling
rates changed, is refused with a message, as its columns would not line up with the file's (Argos's choice, not
measured in Origin). So is a re-import where the first sheet would change from signals to annotations or back, because the file now
holds only annotations or no longer does; annotations that appear or vanish beside the signals refuse nothing. The kinds of
the columns (time, signal, annotation) are noted at the import (`layout` of the book's source in the project file), so
changing a designation refuses nothing, and noted before the unticked columns of the import window are left out, so
those hide no change. A book saved before this was noted counts as one without Time columns. Without gaps nothing changes: the sampling intervals, no warning. Argos's own
layout, not measured in Origin.

## 3. Not done

- Origin's import options (partial import, skipping points).

## Tests

- `crates/io/src/edf.rs`: two signals as Origin read them, BDF and half-second records, EDF+ and BDF+ annotations as a
  sheet (and an annotation-only file), TAL entries and damaged files, EDF+D gaps (true times; no gap keeps the
  intervals), re-imports refused for another layout (also with unticked columns, and signals against annotations), short files.
- `crates/cli/tests/it/import_edf.rs`: `argos import` of a one-signal recording.

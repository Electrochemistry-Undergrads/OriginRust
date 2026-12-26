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
| EDF+ | refused (`impEDF` fails on a reserved field starting `EDF+`) | read; `EDF Annotations` signals left out; EDF+D gaps are not kept (a warning) |
| Book | long name the file name | the same |

The import's header facts are the patient, recording, start, data records, record duration and format.

## 3. Not done

- EDF+ annotations (the text of the annotation signal) and the gaps of EDF+D recordings.
- Origin's import options (partial import, skipping points).

## Tests

- `crates/io/src/edf.rs`: two signals as Origin read them, BDF and half-second records, EDF+ annotations left out,
  short files.
- `crates/cli/tests/it/import_edf.rs`: `argos import` of a one-signal recording.

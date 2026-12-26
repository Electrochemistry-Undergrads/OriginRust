# Importing WAV sound files

T647. Origin 2016 has a Sound (WAV) filter (`Filters/WAV.oif`, X-Function `ImpWAV`, `*.wav`). Argos reads WAV files,
recognised by their `RIFF` ... `WAVE` header (any extension), through the ordinary import (`argos import FILE`,
File > Import, whose chooser lists `.wav` among the data files, drag and drop; `argos_io::wav`). The layout is the
one Origin 2016 gave hand-made files (2026-12-04, hidden Origin through `tools/origin-ref/run-labtalk-lines.ps1`,
`newbook; impWAV fname:=...`).

## 1. File

RIFF: `RIFF`, a size, `WAVE`, then chunks, each an id, a little-endian size and the bytes, padded to an even length;
other chunks (`LIST` ...) are skipped. `fmt ` holds the format tag (1 integer PCM, 3 IEEE float, 0xFFFE extensible,
whose sub-format's first two bytes give the tag), the channels, the sample rate, the block size and the bits per
sample. `data` holds the frames, one sample per channel each, little-endian. A data chunk longer than the file is read
to the end with a warning; bytes after the last whole frame are dropped with a warning.

## 2. Workbook

| | Origin 2016 (measured) | Argos |
|---|---|---|
| Sheet | one, named after the file without its extension | the same (31 characters at most) |
| Columns | one Y column per channel, no X column | the same |
| Long names | the file name without extension for one channel; `name-Left` and `name-Right` for two | the same; `name-Channel n` for more |
| Comments | the file's full path | the same |
| Values | the samples as stored: 16-bit stereo gave 0, 1000, 32767, -32768 ...; 8-bit 128, 0, 255, 192 (unsigned); 32-bit 1, -2147483648 | the same; 24-bit as signed integers, float as stored |
| X | a sampling interval on every column: initial 0, increment 1/rate (0.000125 at 8000 Hz), X name Time, units second | the same (Argos's sampling interval, `docs/spec/workbook-model.md`) |
| Refused | 24-bit PCM, float, extensible and more than two channels (`impWAV` fails) | read |

The import's header facts are the channels, the sample rate and the sample form.

## 3. Not done

- Compressed WAV forms (ADPCM, mu-law, A-law): refused with the format tag named.
- Origin's import options (partial import, skipping points).

## Tests

- `crates/io/src/wav.rs`: 16-bit stereo as Origin read it, 8 and 32-bit with a LIST chunk, 24-bit, float and three
  channels, the extensible header, a trailing partial frame and refused forms.
- `crates/cli/tests/it/import_wav.rs`: `argos import` of a stereo file.

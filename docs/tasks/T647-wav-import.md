# T647: Import WAV sound files

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-wav.md`). From the feature-parity row
"Other importers" (WAV).
**Size:** S.

## What it does

`argos_io::wav` reads WAV files as Origin 2016's Sound (WAV) filter laid out hand-made ones: one sheet named after
the file, a Y column per channel with the raw samples (`name`, or `name-Left` and `name-Right`), the path as comment
and a sampling interval of 1/rate named Time in second. It also reads 24-bit, float, extensible and multi-channel
files, which Origin refuses, and A-law and mu-law files (format tags 6 and 7, 8-bit codes decoded by the G.711 rule to
16-bit values; the sample form is named A-law or mu-law in the import's facts). The ordinary import detects it (CLI `argos import`, File > Import, drag and drop).

## Left

- Compressed WAV forms (ADPCM).

## Tests

- `crates/io/src/wav.rs` (4 tests), `crates/cli/tests/import_wav.rs`.

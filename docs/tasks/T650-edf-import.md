# T650: Import EDF and BDF recordings

**Status:** done 2026-12-04 (Claude Windows "claude:3", `docs/spec/import-edf.md`); EDF+ and BDF+ annotations and EDF+D gaps done 2026-12-31. From Origin 2016's importer list
(EDF/BDF, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::edf` reads EDF and BDF recordings as Origin 2016's EDF filter laid out hand-made ones: one sheet named
after the file, a Y column per signal (label, dimension, rate as comment), Origin's sample scaling, and a sampling
interval from the recording's start as a date number in steps of the whole duration / (samples - 1). EDF+ and BDF+
files, which Origin refuses, are read; their timed annotations become a sheet `Annotations` (onset, duration, text),
a file with only annotations opens with that sheet, and EDF+D recordings with gaps get a Time column with the true times.

## Left

- None.

## Tests

- `crates/io/src/edf.rs` (12 tests), `crates/cli/tests/import_edf.rs`.

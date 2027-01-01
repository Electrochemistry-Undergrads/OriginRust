# T659: Import SPSS system files

**Status:** done 2026-12-08 (Claude Windows "claude:gmail", `docs/spec/import-spss.md`); zlib-compressed `.zsav` and very long strings (segments joined) added later (T659 follow-up, `docs/spec/import-spss.md`). From Origin 2016's importer
list (SPSS, `docs/spec/ui-command-map.md` B3).
**Size:** S.

## What it does

`argos_io::sav` reads SPSS `.sav` system files (uncompressed, bytecode-compressed and zlib-compressed `.zsav`, either byte order, numeric and
string variables) with Origin 2016's `impSPSS` layout: one sheet named after the file, a column per variable with its
label as long name, the first column X, string variables as text, the system-missing value empty.

## Left

- Value labels and user-missing values (read past, not applied; Origin's handling not measured).

## Tests

- `crates/io/src/sav.rs` (4 tests), `crates/cli/tests/import_spss.rs`.

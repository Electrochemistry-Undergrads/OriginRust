# T19: Import dialogs and Column Properties as Origin

**Status:** item 1 (ASCII import) done (merged 2026-11-13): multi-character and fixed-width delimiters, Data Import Options (rename columns, short-name line, rename sheet and book, apply the new range to plots), Origin's mode names, Apply button; added: Other as a set of characters with optional consecutive-run combining, separate Multiple Characters mode, custom-delimiter multiline fields and CLI equivalents; added: row/column first-last ranges and repeating read/skip patterns in the API, CLI and shared Partial Import controls, plus all-files-except-first batch scope; file-name trimming done 2026-11-15 (Origin's measured rules, Trim Filename From/To in the import window; the book long name keeps the extension, owner's decision; import-ascii.md); CLI flags for the trimming (`--trim-sheet-name`, `--trim-book-name`) and import themes carrying them done; left: custom range lists. Item 3 (Column Properties) done (merged 2026-11-13): Format list Numeric/Text/Text & Numeric/Time/Date/Month/Day of Week, Engineering, Engineering SI and Decimal:1000 displays, 19 date and 14 time patterns, 18-character short-name limit; Column Width already supports per-column widths; 13-character book short-name rule measured and enforced 2026-11-15 (workbook-model.md, Short Name in the window's Properties); left: label-row options. (Err designation: not needed, Origin's Plot Designation list has X Error and Y Error separately, as Argos; measured 2026-11-13, workbook-model.md.) Item 2: Origin's wizard pages measured (2026-11-13, import-ascii.md 16) and Argos's wizard given its seven pages in Origin's order and titles; left: the controls of those pages Argos does not offer (subheader lines, variable extraction, saved filters, text qualifier, custom range lists).
Text & Numeric columns exist since `text-numeric` (merged 2026-11-13;
`ColumnData::Mixed`). **Size:** M. **Branch:** `import-dialogs`. **Model:** Sonnet.
**Detail:** audit B "Column Properties", "Import Wizard", "ASCII import"; E "Partial" (import).
**Spec:** `docs/spec/import-ascii.md`, `docs/spec/gui-look.md`, `docs/spec/workbook-model.md`.

## Items

1. **ASCII import** (`crates/app/src/dialogs/import.rs`, `crates/io/src/ascii.rs`): add
   multi-character delimiters and Fixed width; "Data Import Options" (rename columns from header,
   rename sheet, apply new range to plots); mode labels as Origin ("New books", "Replace existing
   data"; Argos's are in `crates/io/src/batch.rs`); an Apply button. Column ranges/patterns optional.
2. **Import Wizard** (`crates/app/src/dialogs/import_wizard.rs`): first page already matches. Filter
   drop-down adds CH Instruments and Delimited Text (Origin shows `<None>` with no file chosen);
   Target Window "Worksheet" is always enabled; file-name naming options reduced to two ticks. Pages
   2-6 were never seen: get them, then build.
3. **Column Properties** (`crates/app/src/dialogs/column_props.rs`, formats in
   `crates/core/src/format.rs`): display types Text & Numeric (Origin's default), Month, Day of
   Week; Engineering and decimal-with-commas formats; more date patterns (7 against about 20) and
   time patterns (3 against 14); Column Width (per column, already enabled); label-row options; name length limits as
   Origin (13-character book, 18-character column: both measured and done). Origin shows X Error
   and Y Error as separate designations (measured), as Argos does.

## Done when

Each item done or noted with the reason; screenshots via `--show import:FILE` and `--show column`;
format fixtures against Origin's display of the same numbers; checks pass.

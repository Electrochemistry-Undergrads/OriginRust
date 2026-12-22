# T743: Read `.opju` projects with the same result as `.opj` ones

**Status:** done 2026-12-22 (cloud session, branch `claude/sharp-tesla-vxnz7a`).
**Size:** L.

## Goal

The owner's request of 2026-12-22: importing a project from `.opj` and from `.opju` gives exactly the same result, with the
formatting of all graphs and tables, also for columns that are made by a formula.

## What was there

`crates/io/src/opju/` searched the file for things that looked like columns and windows. It read workbooks only (no
long names, units, roles, formulas, graphs, matrices, notes, folders) and lost values in some columns.

## What was done

- The format was studied again on 199 openly licensed files (Zenodo): it is the `.opj` format with other framing,
  compressed values and UTF-8 text. `docs/spec/opju-format.md` is the full grammar.
- `crates/io/src/opju/` was rewritten: it unpacks the file into the structures of the `.opj` reader
  (`DataSetInfo`, `Window`, `Tail`), and `opj::build` makes the import for both. There is one code path for what the
  records mean, so the two formats cannot drift apart.
- Fixed for both formats on the way (opj-format.md section 14): hidden titles and texts were drawn; error bars could go to the
  wrong plot or get lost; X error bars, their sides and cap widths were not read; curves whose workbook is not in the file
  were dropped; formulas behind an analysis in the recalculation table lost their mode; formulas over "row 1 to the last" were
  taken for scripts.
- Tests: every round trip of the `.opj` writer's tests also packs the file as `.opju` and asserts an equal import.

## Checked

- 199 of 199 files are read to their last byte, without a damage warning.
- All 3,772 columns have the values that a second, separate decoder gives.
- 104 formula columns were computed again from their sources: all equal.
- The pictures that Origin keeps in the files were compared with exported graphs; what differs is a gap of the graph reader for both
  formats and is the task T744.

## Not checked, and limits

- Origin was not at hand. No project was at hand in both formats, so "the same as `.opj`" rests on the shared code and the packed tests.
- Columns of 1, 2 or 4-byte numbers were in no file: such a column is named in a warning.
- Writing `.opju` stays refused.

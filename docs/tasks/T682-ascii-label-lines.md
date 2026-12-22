# T682: ASCII label lines of other widths as Origin 2016

**Status:** done 2026-12-09 (Claude Windows "claude:gmail", `docs/spec/import-ascii.md` 4.1). Measured in Origin 2016
with `impasc` (`re-workspace/scratch/t681`, `s01`..`s07`, `c01`..`c03`; local only). Follows T681.
**Size:** S.

## What it does

The long-name, units and comments lines of a text file are the run of header lines with more than one field just
above the data, whatever their field count, or every header line when none has more than one field (Argos required
exactly the data's field count, so `x y` above three columns, `Comment only` or a lone `title` named nothing).

## Left

- Origin starts the block at the first multi-field header line even further up; Argos does not, so that a CH
  Instruments date line does not become the long names.

## Tests

- `crates/io/src/ascii.rs`: `header_lines_of_other_widths_name_the_columns_as_origin_2016_does`.

# T681: ASCII header and data-start detection as Origin 2016

**Status:** done 2026-12-08 (Claude Windows "claude:gmail", `docs/spec/import-ascii.md` 4.1). Measured in Origin 2016
with `impasc` on 35 crafted files (`re-workspace/scratch/t681`, local only).
**Size:** S.

## What it does

- The data start moves up to the first line whose cells fit the data columns (field count, numbers in number columns,
  no text there), as Origin: a first line of numbers is data, and text lines after the first data line stay data rows.
- The automatic delimiter takes a tab, comma or semicolon that splits the last four or more lines alike, before the
  vote that let header lines of words choose blanks (a CH Instruments-style `0.1, 1e-6` file read as text).

## Left

- Files where Origin's own guess is worse keep Argos's result (listed in 4.1).

## Tests

- `crates/io/src/ascii.rs`: `headers_and_data_start_as_origin_2016_detects_them`,
  `icp_oes_export_is_detected_without_any_option` (now Origin's one header line).
